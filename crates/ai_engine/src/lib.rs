use async_trait::async_trait;
use domain::{
    DomainError, DomainResult, EvidenceType, LlmProvider, LlmRequest, LlmResponse,
    OpportunityAssessment,
};
use security::validate_public_url;

/// Validates AI-generated opportunity claims: every opportunity MUST attach at least one
/// verified observation with a valid public source URL; otherwise it is flagged for human review.
pub fn validate_opportunity_evidence(assessment: &mut OpportunityAssessment) -> DomainResult<f64> {
    let mut verified_count = 0usize;
    let mut has_invalid_url = false;

    for claim in &mut assessment.evidence {
        if claim.observation.trim().is_empty() {
            claim.evidence_type = EvidenceType::AiHypothesis;
            continue;
        }
        if claim.evidence_type == EvidenceType::VerifiedObservation {
            if validate_public_url(&claim.url).is_ok() {
                verified_count += 1;
            } else {
                // Downgrade unverified/invalid URL claims so AI hallucinations cannot masquerade as fact.
                claim.evidence_type = EvidenceType::AiHypothesis;
                has_invalid_url = true;
            }
        }
    }

    if verified_count == 0 || has_invalid_url {
        assessment.requires_human_review = true;
        assessment.confidence = assessment.confidence.min(0.45);
        return Err(DomainError::Validation(
            "opportunity lacks verified public-source evidence".into(),
        ));
    }

    let score = (verified_count as f64 / 3.0).min(1.0);
    Ok(score)
}

/// OpenAI-compatible HTTP provider (works for OpenAI, OpenRouter, Groq, or optional local Ollama `/v1`).
pub struct OpenAiCompatibleProvider {
    provider_name: String,
    base_url: String,
    api_key: Option<String>,
    default_model: String,
    client: reqwest::Client,
}

impl OpenAiCompatibleProvider {
    pub fn new(
        provider_name: impl Into<String>,
        base_url: impl Into<String>,
        api_key: Option<String>,
        default_model: impl Into<String>,
    ) -> Self {
        Self {
            provider_name: provider_name.into(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key,
            default_model: default_model.into(),
            client: reqwest::Client::new(),
        }
    }

    pub fn ollama_local(default_model: impl Into<String>) -> Self {
        Self::new("ollama", "http://127.0.0.1:11434/v1", None, default_model)
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatibleProvider {
    fn name(&self) -> &str {
        &self.provider_name
    }

    async fn generate(&self, request: LlmRequest) -> DomainResult<LlmResponse> {
        let model = request.model.unwrap_or_else(|| self.default_model.clone());
        let mut req = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .json(&serde_json::json!({
                "model": model,
                "temperature": request.temperature.unwrap_or(0.2),
                "max_tokens": request.max_tokens.unwrap_or(1024),
                "messages": [
                    { "role": "system", "content": request.system_prompt },
                    { "role": "user", "content": request.user_prompt }
                ]
            }));
        if let Some(ref key) = self.api_key {
            req = req.bearer_auth(key);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("llm request failed: {e}")))?;
        let status = resp.status();
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| DomainError::Provider(format!("llm invalid json: {e}")))?;
        if !status.is_success() {
            return Err(DomainError::Provider(format!(
                "llm provider HTTP {}: {}",
                status, body
            )));
        }
        let content = body["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();
        Ok(LlmResponse {
            provider: self.provider_name.clone(),
            model,
            content,
            prompt_tokens: body["usage"]["prompt_tokens"].as_u64().map(|v| v as u32),
            completion_tokens: body["usage"]["completion_tokens"].as_u64().map(|v| v as u32),
        })
    }
}

/// Deterministic reply classifier usable offline without loading a local LLM.
pub fn classify_reply_heuristic(subject: &str, body: &str) -> (domain::ReplyCategory, f64) {
    let text = format!("{} {}", subject, body).to_ascii_lowercase();
    if text.contains("unsubscribe")
        || text.contains("opt out")
        || text.contains("opt-out")
        || text.contains("remove me")
        || text.contains("take me off")
        || text.contains("stop emailing")
        || text.contains("do not contact")
        || text.contains("don't contact")
        || text.contains("do not email")
        || text.contains("don't email")
        || text.trim() == "stop"
        || body.trim().eq_ignore_ascii_case("stop")
    {
        (domain::ReplyCategory::Unsubscribe, 0.95)
    } else if text.contains("undeliverable") || text.contains("delivery status notification") || text.contains("mailbox full") || text.contains("address not found") {
        (domain::ReplyCategory::Bounce, 0.92)
    } else if text.contains("out of office") || text.contains("auto-reply") || text.contains("on vacation") {
        (domain::ReplyCategory::OutOfOffice, 0.90)
    } else if text.contains("not interested") || text.contains("no thanks") || text.contains("not a fit") {
        (domain::ReplyCategory::NotInterested, 0.85)
    } else if text.contains("schedule a call") || text.contains("book a time") || text.contains("calendar") || text.contains("let's meet") {
        (domain::ReplyCategory::MeetingRequest, 0.88)
    } else if text.contains("pricing") || text.contains("how much") || text.contains("cost") || text.contains("budget") {
        (domain::ReplyCategory::PricingQuestion, 0.82)
    } else if text.contains("talk to my") || text.contains("reach out to") || text.contains("cc'ing") {
        (domain::ReplyCategory::Referral, 0.78)
    } else if text.contains("interested") || text.contains("tell me more") || text.contains("sounds good") {
        (domain::ReplyCategory::Interested, 0.80)
    } else if text.contains("api") || text.contains("integration") || text.contains("architecture") || text.contains("security") {
        (domain::ReplyCategory::TechnicalQuestion, 0.72)
    } else {
        (domain::ReplyCategory::Unknown, 0.40)
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GeneratedEmailDraft {
    pub subject: String,
    pub text_body: String,
    pub html_body: String,
    pub critic_notes: Vec<String>,
    pub used_provider: String,
}

/// Anti-hallucination & deliverability critic for AI-drafted outreach emails.
pub fn critique_email_draft(subject: &str, text_body: &str) -> Vec<String> {
    let mut notes = Vec::new();
    let lc = format!("{} {}", subject, text_body).to_ascii_lowercase();
    let words = text_body.split_whitespace().count();
    if words > 180 {
        notes.push(format!("Draft is {words} words — consider trimming under 140 words for cold outreach."));
    }
    if !lc.contains("unsubscribe") && !lc.contains("opt out") && !lc.contains("stop") && !lc.contains("no thanks") {
        notes.push("Missing a polite opt-out line (required for CAN-SPAM compliance).".into());
    }
    for risky in ["guaranteed roi", "100% guarantee", "save 80%", "triple your revenue", "risk-free", "act now", "free money"] {
        if lc.contains(risky) {
            notes.push(format!("Avoid unsubstantiated or spammy claim: \"{risky}\"."));
        }
    }
    if subject.len() > 78 {
        notes.push("Subject exceeds 78 characters and may truncate on mobile.".into());
    }
    notes
}

fn parse_email_json(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    let slice = if trimmed.starts_with('{') {
        trimmed
    } else {
        let s = trimmed.find('{')?;
        let e = trimmed.rfind('}')?;
        if e <= s { return None; }
        &trimmed[s..=e]
    };
    let val: serde_json::Value = serde_json::from_str(slice).ok()?;
    let subject = val["subject"].as_str()?.trim().to_string();
    let body = val["text_body"].as_str().or_else(|| val["body"].as_str())?.trim().to_string();
    if subject.is_empty() || body.is_empty() {
        return None;
    }
    Some((subject, body))
}

fn text_to_simple_html(text: &str) -> String {
    text.split("\n\n")
        .map(|p| {
            let escaped = p
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('\n', "<br/>");
            format!("<p>{escaped}</p>")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Generates a personalized, evidence-grounded B2B email draft via Cloud AI (Groq/OpenAI/xAI)
/// -> Local Ollama -> Deterministic synthesizer, followed by the Email Critic pass.
#[allow(clippy::too_many_arguments)]
pub async fn generate_outreach_draft(
    cloud_llm: Option<(&str, &str, &str, &str)>,
    allow_ollama: bool,
    agency_context: &str,
    recipient_name: &str,
    company_name: &str,
    pain_point: &str,
    pitch_summary: &str,
    buyer_reason: &str,
) -> GeneratedEmailDraft {
    let first_name = recipient_name
        .split_whitespace()
        .next()
        .unwrap_or("there");
    let prompt = format!(
        "Write a concise, genuine, human-sounding B2B cold email (75-130 words). \
Do NOT invent revenue, ROI percentages, past relationships, or unverified problems. \
Frame observations politely as ideas worth exploring. Include a short polite opt-out sentence at the end. \
Return ONLY valid JSON: {{\"subject\": \"...\", \"text_body\": \"...\"}}.\n\
Sender agency: {agency_context}\n\
Recipient first name: {first_name}\n\
Company: {company_name}\n\
Observation / hypothesis: {pain_point}\n\
Suggested angle: {pitch_summary}\n\
Evidence: {buyer_reason}"
    );

    let mut used = "deterministic".to_string();
    let mut pair: Option<(String, String)> = None;

    if let Some((pname, base_url, api_key, model)) = cloud_llm {
        let provider = OpenAiCompatibleProvider::new(pname, base_url, Some(api_key.to_string()), model);
        if let Ok(Ok(resp)) = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            provider.generate(LlmRequest {
                system_prompt: "You write concise, honest, zero-hype B2B sales emails. Return ONLY valid JSON with keys subject and text_body.".into(),
                user_prompt: prompt.clone(),
                model: Some(model.to_string()),
                temperature: Some(0.35),
                max_tokens: Some(450),
                expect_json: true,
            }),
        )
        .await
        {
            if let Some(p) = parse_email_json(&resp.content) {
                pair = Some(p);
                used = pname.to_string();
            }
        }
    }

    if pair.is_none() && allow_ollama {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .ok();
        if let Some(client) = client {
            if let Ok(tags_resp) = client.get("http://127.0.0.1:11434/api/tags").send().await {
                if let Ok(tags) = tags_resp.json::<serde_json::Value>().await {
                    if let Some(model) = tags["models"].as_array().and_then(|a| a.first()).and_then(|m| m["name"].as_str()) {
                        if let Ok(gen_resp) = client
                            .post("http://127.0.0.1:11434/api/generate")
                            .json(&serde_json::json!({
                                "model": model,
                                "prompt": prompt,
                                "stream": false,
                                "format": "json"
                            }))
                            .send()
                            .await
                        {
                            if let Ok(body) = gen_resp.json::<serde_json::Value>().await {
                                if let Some(raw) = body["response"].as_str() {
                                    if let Some(p) = parse_email_json(raw) {
                                        pair = Some(p);
                                        used = "ollama_local".into();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let (subject, text_body) = pair.unwrap_or_else(|| {
        (
            format!("Quick idea for {company_name}"),
            format!(
                "Hi {first_name},\n\n\
I came across {company_name} and noticed a potential opportunity around your workflow ({buyer_reason}).\n\n\
{pain_point} {pitch_summary}\n\n\
If helpful, I can share a brief 2-minute walkthrough tailored to {company_name}. No pressure either way — just reply \"stop\" if you prefer I don't follow up."
            ),
        )
    });

    let critic_notes = critique_email_draft(&subject, &text_body);
    let html_body = text_to_simple_html(&text_body);
    GeneratedEmailDraft {
        subject,
        text_body,
        html_body,
        critic_notes,
        used_provider: used,
    }
}

/// Generates a safe, human-reviewable reply draft for Unified Inbox conversations.
pub async fn generate_reply_draft(
    cloud_llm: Option<(&str, &str, &str, &str)>,
    allow_ollama: bool,
    agency_context: &str,
    inbound_subject: &str,
    inbound_body: &str,
    classification: &str,
) -> GeneratedEmailDraft {
    let prompt = format!(
        "Draft a concise, polite email reply (under 100 words) for human review. \
Never commit to exact pricing, binding deadlines, or legal terms — invite a brief call or confirm next steps. \
Return ONLY valid JSON: {{\"subject\": \"...\", \"text_body\": \"...\"}}.\n\
Our agency: {agency_context}\n\
Category: {classification}\n\
Original subject: {inbound_subject}\n\
Inbound message:\n{}",
        inbound_body.chars().take(1200).collect::<String>()
    );
    let mut used = "deterministic".to_string();
    let mut pair: Option<(String, String)> = None;
    if let Some((pname, base_url, api_key, model)) = cloud_llm {
        let provider = OpenAiCompatibleProvider::new(pname, base_url, Some(api_key.to_string()), model);
        if let Ok(Ok(resp)) = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            provider.generate(LlmRequest {
                system_prompt: "You draft helpful, non-committal B2B email replies for human review. Return ONLY valid JSON with keys subject and text_body.".into(),
                user_prompt: prompt.clone(),
                model: Some(model.to_string()),
                temperature: Some(0.3),
                max_tokens: Some(350),
                expect_json: true,
            }),
        )
        .await
        {
            if let Some(p) = parse_email_json(&resp.content) {
                pair = Some(p);
                used = pname.to_string();
            }
        }
    }
    if pair.is_none() && allow_ollama {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .ok();
        if let Some(client) = client {
            if let Ok(tags_resp) = client.get("http://127.0.0.1:11434/api/tags").send().await {
                if let Ok(tags) = tags_resp.json::<serde_json::Value>().await {
                    if let Some(model) = tags["models"].as_array().and_then(|a| a.first()).and_then(|m| m["name"].as_str()) {
                        if let Ok(gen_resp) = client
                            .post("http://127.0.0.1:11434/api/generate")
                            .json(&serde_json::json!({
                                "model": model,
                                "prompt": prompt,
                                "stream": false,
                                "format": "json"
                            }))
                            .send()
                            .await
                        {
                            if let Ok(body) = gen_resp.json::<serde_json::Value>().await {
                                if let Some(raw) = body["response"].as_str() {
                                    if let Some(p) = parse_email_json(raw) {
                                        pair = Some(p);
                                        used = "ollama_local".into();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let subj = if inbound_subject.to_ascii_lowercase().starts_with("re:") {
        inbound_subject.to_string()
    } else {
        format!("Re: {inbound_subject}")
    };
    let (subject, text_body) = pair.unwrap_or_else(|| {
        let body = match classification {
            "meeting_request" => "Thanks for getting back to me! I'd be glad to connect — what two times work best for you over the next couple of days?".to_string(),
            "pricing_question" => "Thanks for asking! Scope and pricing depend on your specific workflow needs — happy to share ballpark ranges after a quick 15-minute discovery chat. Does later this week work?".to_string(),
            "interested" => "Glad to hear it! Happy to send over a short walkthrough or jump on a brief call — whichever you prefer.".to_string(),
            _ => "Thanks for your reply! Let me know if you'd like to discuss specifics or have any questions I can clarify.".to_string(),
        };
        (subj, body)
    });
    GeneratedEmailDraft {
        critic_notes: vec![],
        html_body: text_to_simple_html(&text_body),
        subject,
        text_body,
        used_provider: used,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::EvidenceClaim;

    #[test]
    fn flags_invented_opportunity_without_verified_evidence() {
        let mut fake = OpportunityAssessment {
            service: "AI agents".into(),
            problem_hypothesis: "They probably have manual onboarding".into(),
            evidence: vec![EvidenceClaim {
                url: "http://127.0.0.1/internal".into(),
                observation: "guessed".into(),
                evidence_type: EvidenceType::VerifiedObservation,
            }],
            proposed_solution: "Build agents".into(),
            confidence: 0.9,
            requires_human_review: false,
        };
        assert!(validate_opportunity_evidence(&mut fake).is_err());
        assert!(fake.requires_human_review);
        assert_eq!(fake.evidence[0].evidence_type, EvidenceType::AiHypothesis);
    }

    #[test]
    fn accepts_opportunity_with_verified_public_evidence() {
        let mut real = OpportunityAssessment {
            service: "AI automation".into(),
            problem_hypothesis: "Onboarding workload may benefit from automation".into(),
            evidence: vec![EvidenceClaim {
                url: "https://example.com/careers".into(),
                observation: "Hiring 4 operations specialists".into(),
                evidence_type: EvidenceType::VerifiedObservation,
            }],
            proposed_solution: "Assess onboarding automation".into(),
            confidence: 0.75,
            requires_human_review: true,
        };
        let score = validate_opportunity_evidence(&mut real).unwrap();
        assert!(score > 0.0);
    }
}
