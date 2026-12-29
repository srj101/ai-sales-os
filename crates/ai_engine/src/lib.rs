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
    if text.contains("unsubscribe") || text.contains("remove me") || text.contains("stop emailing") {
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
