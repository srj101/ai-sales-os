use crate::build_enrichment_config;
use ai_engine::OpenAiCompatibleProvider;
use company_intelligence::ExternalEnrichmentConfig;
use crawler::WebCrawler;
use database::{ContactRepo, Database, EmailRepo, EnrichmentTarget};
use discovery::discover_public_emails_via_serper;
use domain::{new_id, now_iso, Contact, LlmProvider, LlmRequest, SecretStore};
use job_engine::{job_types, JobSupervisor};
use notifications::{events, EventBus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct AgentExtractedEmail {
    email: String,
    #[serde(default)]
    person_name: Option<String>,
    #[serde(default)]
    job_title: Option<String>,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct AgentAnalysis {
    #[serde(default)]
    emails: Vec<AgentExtractedEmail>,
    #[serde(default)]
    phone: Option<String>,
    #[serde(default)]
    pain_point: Option<String>,
    #[serde(default)]
    pitch_summary: Option<String>,
}

/// Fetches raw Serper organic snippets (title + url + snippet) for evidence-grounded AI extraction.
async fn serper_snippets(api_key: &str, query: &str, limit: usize) -> Vec<(String, String, String)> {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let resp = match client
        .post("https://google.serper.dev/search")
        .header("X-API-KEY", api_key)
        .json(&json!({ "q": query, "num": limit.clamp(1, 10) }))
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };
    let body: Value = resp.json().await.unwrap_or_default();
    let Some(items) = body["organic"].as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .map(|it| {
            (
                it["title"].as_str().unwrap_or("").to_string(),
                it["link"].as_str().unwrap_or("").to_string(),
                it["snippet"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

fn is_safe_public_email(email: &str) -> bool {
    let e = email.trim().to_ascii_lowercase();
    if !e.contains('@') || e.contains(' ') || e.len() > 160 {
        return false;
    }
    if e.contains("u003") || e.contains("u002") {
        return false;
    }
    let Some((local, dom)) = e.split_once('@') else {
        return false;
    };
    if local.is_empty() || !dom.contains('.') {
        return false;
    }
    if matches!(
        local,
        "noreply" | "no-reply" | "donotreply" | "your" | "you" | "youremail" | "example" | "test" | "john.doe" | "jane.doe" | "votre"
    ) {
        return false;
    }
    !matches!(
        dom,
        "example.com" | "example.org" | "yourcompany.com" | "mailinator.com" | "tempmail.io" | "yopmail.com" | "googlegroups.com"
    )
}

/// Strictly validates that every AI-extracted email appears VERBATIM inside fetched evidence text.
/// Zero invented, guessed, or hallucinated emails are allowed through.
fn verify_verbatim_analysis(raw: AgentAnalysis, evidence_lower: &str, primary_domain: &str) -> AgentAnalysis {
    let dom_lc = primary_domain.trim().to_ascii_lowercase();
    let mut verified_emails = Vec::new();
    for mut item in raw.emails {
        let em = item.email.trim().trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '@' && c != '.' && c != '-' && c != '_' && c != '+').to_ascii_lowercase();
        if !is_safe_public_email(&em) {
            continue;
        }
        if !evidence_lower.contains(&em) {
            tracing::warn!(email = %em, domain = %dom_lc, "enrichment agent dropped non-verbatim AI email");
            continue;
        }
        let email_dom = em.split('@').nth(1).unwrap_or("");
        if email_dom != dom_lc && !email_dom.ends_with(&format!(".{dom_lc}")) {
            continue;
        }
        item.email = em;
        verified_emails.push(item);
    }
    let evidence_digits: String = evidence_lower.chars().filter(|c| c.is_ascii_digit()).collect();
    let phone = raw.phone.and_then(|p| {
        let t = p.trim().to_string();
        let p_digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
        if p_digits.len() >= 7 && evidence_digits.contains(&p_digits) {
            Some(t)
        } else {
            None
        }
    });
    AgentAnalysis {
        emails: verified_emails,
        phone,
        pain_point: raw.pain_point.filter(|s| s.trim().len() >= 12),
        pitch_summary: raw.pitch_summary.filter(|s| s.trim().len() >= 12),
    }
}

fn parse_agent_json(raw: &str) -> Option<AgentAnalysis> {
    let trimmed = raw.trim();
    if let Ok(parsed) = serde_json::from_str::<AgentAnalysis>(trimmed) {
        return Some(parsed);
    }
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str::<AgentAnalysis>(&trimmed[start..=end]).ok()
}

async fn run_ai_analyst(
    cfg: &ExternalEnrichmentConfig,
    target: &EnrichmentTarget,
    evidence: &str,
) -> Option<(AgentAnalysis, String)> {
    if evidence.trim().len() < 40 {
        return None;
    }
    let system_prompt = "You are a strict B2B Contact Intelligence Analyst. \
Extract ONLY real facts present verbatim in the EVIDENCE text below. \
NEVER guess, construct, or invent email addresses (e.g. never invent first.last@domain). \
Prioritize CEO, Founder, CTO, VP, Director, Operations, Manager, and HR contacts. \
Return ONLY valid JSON matching: \
{\"emails\":[{\"email\":\"\",\"person_name\":\"\",\"job_title\":\"\",\"reason\":\"\"}],\"phone\":\"\",\"pain_point\":\"\",\"pitch_summary\":\"\"}";
    let user_prompt = format!(
        "Company: {} ({})\nCountry: {}\nExisting pain point: {}\n\nEVIDENCE:\n{}",
        target.company_name,
        target.primary_domain,
        target.country.as_deref().unwrap_or("unknown"),
        target.pain_point.as_deref().unwrap_or("missing"),
        &evidence[..evidence.len().min(5500)]
    );

    if let Some((provider_name, base_url, api_key, model)) = cfg.cloud_llm.as_ref() {
        let provider = OpenAiCompatibleProvider::new(
            provider_name,
            base_url.clone(),
            Some(api_key.clone()),
            model,
        );
        if let Ok(Ok(resp)) = tokio::time::timeout(
            Duration::from_secs(20),
            provider.generate(LlmRequest {
                system_prompt: system_prompt.into(),
                user_prompt: user_prompt.clone(),
                model: Some(model.clone()),
                temperature: Some(0.05),
                max_tokens: Some(480),
                expect_json: true,
            }),
        )
        .await
        {
            if let Some(parsed) = parse_agent_json(&resp.content) {
                return Some((parsed, format!("cloud:{model}")));
            }
        }
    }

    if cfg.allow_local_ollama {
        if let Some(o_model) = company_intelligence::detect_local_ollama_model().await {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(25))
                .build()
                .ok()?;
            let resp = client
                .post("http://127.0.0.1:11434/api/generate")
                .json(&json!({
                    "model": o_model,
                    "prompt": format!("{system_prompt}\n\n{user_prompt}"),
                    "stream": false,
                    "format": "json"
                }))
                .send()
                .await
                .ok()?;
            let body: Value = resp.json().await.ok()?;
            if let Some(raw) = body["response"].as_str() {
                if let Some(parsed) = parse_agent_json(raw) {
                    return Some((parsed, format!("ollama:{o_model}")));
                }
            }
        }
    }
    None
}

/// Runs one gentle, rate-limit-safe cycle of the Background AI Enrichment Agent.
/// Automatically revisits LinkedIn-only, Review, and Blocked/bounced companies up to 3 times
/// across distinct search angles (Direct Exec -> Team/HR/Impressum Pages -> Wider Web/Press).
pub async fn run_enrichment_agent_cycle(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
    sup: &JobSupervisor,
    bus: &EventBus,
) {
    let cfg = build_enrichment_config(db, secrets, true).await;
    let Some(serper_key) = cfg.serper_api_key.clone() else {
        return;
    };
    let ct_repo = ContactRepo::new(db.clone());
    let em_repo = EmailRepo::new(db.clone());
    let targets = match ct_repo.list_enrichment_agent_targets(2).await {
        Ok(t) => t,
        Err(_) => return,
    };
    if targets.is_empty() {
        return;
    }
    let crawler = WebCrawler::new(10, 750_000).ok();

    for target in targets {
        let angle = match target.attempt_number {
            1 => "exec_direct",
            2 => "team_hr_pages",
            _ => "wider_web_press",
        };
        let existing_contacts = ct_repo.list(Some(&target.company_id), 15).await.unwrap_or_default();
        let named_no_email: Vec<Contact> = existing_contacts
            .iter()
            .filter(|c| {
                c.email.as_deref().unwrap_or("").trim().is_empty()
                    && c.full_name.as_deref().unwrap_or("").split_whitespace().count() >= 2
            })
            .take(2)
            .cloned()
            .collect();

        let mut evidence_blocks: Vec<String> = Vec::new();
        let mut regex_emails: Vec<String> = Vec::new();
        let mut urls_to_crawl: Vec<String> = Vec::new();

        match target.attempt_number {
            1 => {
                if let Ok(found) = discover_public_emails_via_serper(&serper_key, &target.primary_domain, None, 6).await {
                    regex_emails.extend(found);
                }
                let q_exec = format!(
                    "\"@{}\" (CEO OR Founder OR CTO OR VP OR Director OR Head)",
                    target.primary_domain
                );
                for (title, link, snippet) in serper_snippets(&serper_key, &q_exec, 6).await {
                    evidence_blocks.push(format!("[{title}] {link}\n{snippet}"));
                    if link.contains(&target.primary_domain) {
                        urls_to_crawl.push(link);
                    }
                }
                for person in &named_no_email {
                    if let Some(ref pname) = person.full_name {
                        if let Ok(pe) = discover_public_emails_via_serper(&serper_key, &target.primary_domain, Some(pname), 3).await {
                            regex_emails.extend(pe);
                        }
                        let qp = format!("\"{pname}\" \"{}\" email", target.company_name);
                        for (title, link, snippet) in serper_snippets(&serper_key, &qp, 4).await {
                            evidence_blocks.push(format!("[{title}] {link}\n{snippet}"));
                        }
                    }
                }
            }
            2 => {
                let q_pages = format!(
                    "site:{} (team OR leadership OR about OR contact OR press OR impressum OR careers OR hr)",
                    target.primary_domain
                );
                for (title, link, snippet) in serper_snippets(&serper_key, &q_pages, 6).await {
                    evidence_blocks.push(format!("[{title}] {link}\n{snippet}"));
                    if urls_to_crawl.len() < 2 {
                        urls_to_crawl.push(link);
                    }
                }
            }
            _ => {
                let q_wide = format!(
                    "\"{}\" \"@{}\" (manager OR founder OR hr OR contact OR press)",
                    target.company_name, target.primary_domain
                );
                for (title, link, snippet) in serper_snippets(&serper_key, &q_wide, 6).await {
                    evidence_blocks.push(format!("[{title}] {link}\n{snippet}"));
                    if link.contains(&target.primary_domain) && urls_to_crawl.is_empty() {
                        urls_to_crawl.push(link);
                    }
                }
            }
        }

        // Safely crawl up to 2 permitted public company pages (respects SSRF, robots.txt & PoliteLimiter)
        if let Some(ref cr) = crawler {
            for u in urls_to_crawl.into_iter().take(2) {
                if let Ok(page) = cr.fetch_page(&u).await {
                    for em in page.emails_found {
                        let em_lc = em.to_ascii_lowercase();
                        if em_lc.ends_with(&format!("@{}", target.primary_domain.to_ascii_lowercase()))
                            && is_safe_public_email(&em_lc)
                        {
                            regex_emails.push(em_lc);
                        }
                    }
                    let excerpt: String = page.text_content.chars().take(1800).collect();
                    if excerpt.len() >= 40 {
                        evidence_blocks.push(format!("[PAGE] {u}\n{excerpt}"));
                    }
                }
            }
        }

        let evidence_text = evidence_blocks.join("\n---\n");
        let evidence_lower = evidence_text.to_ascii_lowercase();
        let mut ai_used = "regex_only".to_string();
        let mut candidates: Vec<AgentExtractedEmail> = Vec::new();
        let mut found_phone: Option<String> = None;
        let mut found_pain: Option<String> = None;
        let mut found_pitch: Option<String> = None;

        if let Some((raw_analysis, model_tag)) = run_ai_analyst(&cfg, &target, &evidence_text).await {
            ai_used = model_tag;
            let verified = verify_verbatim_analysis(raw_analysis, &evidence_lower, &target.primary_domain);
            found_phone = verified.phone;
            found_pain = verified.pain_point;
            found_pitch = verified.pitch_summary;
            candidates.extend(verified.emails);
        }

        for em in regex_emails {
            let em_lc = em.trim().to_ascii_lowercase();
            if is_safe_public_email(&em_lc) && !candidates.iter().any(|c| c.email == em_lc) {
                candidates.push(AgentExtractedEmail {
                    email: em_lc,
                    person_name: None,
                    job_title: None,
                    reason: Some(format!("Public web match ({angle})")),
                });
            }
        }

        let _ = ct_repo
            .update_company_missing_details(
                &target.company_id,
                found_phone.as_deref(),
                found_pain.as_deref(),
                found_pitch.as_deref(),
            )
            .await;

        let mut attached_count = 0usize;
        let mut new_contacts = 0usize;
        for cand in candidates {
            if em_repo
                .find_contact_id_by_email(&cand.email)
                .await
                .ok()
                .flatten()
                .is_some()
            {
                continue;
            }
            // Prefer non-role direct emails, skip generic role inboxes on attempts > 1
            if crawler::is_role_based_email(&cand.email) && target.attempt_number > 1 {
                continue;
            }
            let matched_person = named_no_email.iter().find(|p| {
                p.full_name
                    .as_deref()
                    .and_then(|n| crawler::match_email_to_person(n, std::slice::from_ref(&cand.email)))
                    .is_some()
            });
            let target_contact_id = if let Some(person) = matched_person {
                let _ = ct_repo.attach_email_if_missing(&person.id, &cand.email).await;
                let _ = ct_repo
                    .update_contact_missing_details(
                        &person.id,
                        cand.job_title.as_deref(),
                        found_phone.as_deref(),
                    )
                    .await;
                attached_count += 1;
                person.id.clone()
            } else {
                let nid = new_id();
                let ts = now_iso();
                let full_name = cand
                    .person_name
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| cand.email.split('@').next().unwrap_or("Contact").to_string());
                let title = cand
                    .job_title
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| {
                        if crawler::is_role_based_email(&cand.email) {
                            "Public Company Email".into()
                        } else {
                            "Public Executive Email".into()
                        }
                    });
                let new_ct = Contact {
                    id: nid.clone(),
                    company_id: target.company_id.clone(),
                    first_name: None,
                    last_name: None,
                    full_name: Some(full_name),
                    job_title: Some(title),
                    seniority: Some("individual".into()),
                    email: Some(cand.email.clone()),
                    email_status: Some("unverified".into()),
                    phone: found_phone.clone(),
                    linkedin_url: None,
                    country: target.country.clone(),
                    created_at: ts.clone(),
                    updated_at: ts,
                };
                if ct_repo.create(&new_ct).await.is_ok() {
                    new_contacts += 1;
                }
                nid
            };

            let v_idem = format!("verify:{target_contact_id}:{}", cand.email);
            let _ = sup
                .enqueue(
                    job_types::JOB_VERIFICATION,
                    json!({ "contact_id": target_contact_id, "email": cand.email }),
                    4,
                    3,
                    Some(&v_idem),
                )
                .await;
        }

        let _ = db
            .log_audit(
                "ai_enrichment_agent_ran",
                Some("company"),
                Some(&target.company_id),
                Some(json!({
                    "domain": target.primary_domain,
                    "attempt": target.attempt_number,
                    "angle": angle,
                    "ai_used": ai_used,
                    "attached": attached_count,
                    "new_contacts": new_contacts,
                })),
            )
            .await;

        bus.emit(
            events::RESEARCH_PROGRESS,
            json!({
                "stage": "ai_enrichment_agent",
                "company": target.company_name,
                "domain": target.primary_domain,
                "attempt": target.attempt_number,
                "angle": angle,
                "ai_used": ai_used,
                "found": attached_count + new_contacts,
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_hallucinated_emails_not_present_verbatim_in_evidence() {
        let evidence = "reach our founder jane doe at jane@acme.example or call +1 555 234 5678".to_string();
        let raw = AgentAnalysis {
            emails: vec![
                AgentExtractedEmail {
                    email: "jane@acme.example".into(),
                    person_name: Some("Jane Doe".into()),
                    job_title: Some("Founder".into()),
                    reason: None,
                },
                AgentExtractedEmail {
                    email: "ceo.guessed@acme.example".into(),
                    person_name: Some("Guessed Exec".into()),
                    job_title: Some("CEO".into()),
                    reason: None,
                },
                AgentExtractedEmail {
                    email: "other@unrelated.org".into(),
                    person_name: None,
                    job_title: None,
                    reason: None,
                },
            ],
            phone: Some("+1 555 234 5678".into()),
            pain_point: None,
            pitch_summary: None,
        };
        let verified = verify_verbatim_analysis(raw, &evidence, "acme.example");
        assert_eq!(verified.emails.len(), 1);
        assert_eq!(verified.emails[0].email, "jane@acme.example");
        assert_eq!(verified.phone.as_deref(), Some("+1 555 234 5678"));
    }
}
