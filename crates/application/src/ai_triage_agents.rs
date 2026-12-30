use crate::build_enrichment_config;
use ai_engine::OpenAiCompatibleProvider;
use company_intelligence::ExternalEnrichmentConfig;
use database::Database;
use domain::{new_id, now_iso, LlmProvider, LlmRequest, SecretStore};
use notifications::{events, EventBus};
use serde_json::{json, Value};
use sqlx::Row;
use std::sync::Arc;
use std::time::Duration;

const GIANT_OR_BAD_NAMES: &[&str] = &[
    "state farm",
    "twilio",
    "zendesk",
    "google",
    "microsoft",
    "amazon",
    "apple inc",
    "meta platforms",
    "salesforce",
    "oracle",
    "ibm",
    "sap ",
    "adobe",
    "nvidia",
    "stripe",
    "shopify",
    "uber",
    "airbnb",
    "campaign office",
    "for supervisor",
    "for congress",
    "for senate",
    "for mayor",
    "ministry of",
    "city of ",
    "county of ",
    "department of ",
    "university of ",
    "red cross",
    "wikimedia",
];

fn is_obvious_non_buyer(name: &str) -> bool {
    let nl = name.trim().to_ascii_lowercase();
    GIANT_OR_BAD_NAMES.iter().any(|bad| nl.contains(bad))
}

fn sanitize_contact_triage_verdict(
    raw_verdict: &str,
    domain_match: bool,
    is_role: bool,
) -> &'static str {
    match raw_verdict.trim().to_ascii_uppercase().as_str() {
        "PROMOTE" if domain_match && !is_role => "PROMOTE",
        "PROMOTE" if !domain_match => "JUNK",
        "PROMOTE" => "REVIEW",
        "JUNK" => "JUNK",
        _ => "REVIEW",
    }
}

async fn run_json_llm(
    cfg: &ExternalEnrichmentConfig,
    system_prompt: &str,
    user_prompt: &str,
) -> Option<(Value, String)> {
    if let Some((provider_name, base_url, api_key, model)) = cfg.cloud_llm.as_ref() {
        let client = OpenAiCompatibleProvider::new(
            provider_name,
            base_url.clone(),
            Some(api_key.clone()),
            model,
        );
        if let Ok(Ok(resp)) = tokio::time::timeout(
            Duration::from_secs(20),
            client.generate(LlmRequest {
                system_prompt: system_prompt.into(),
                user_prompt: user_prompt.into(),
                model: Some(model.clone()),
                temperature: Some(0.05),
                max_tokens: Some(900),
                expect_json: true,
            }),
        )
        .await
        {
            if let Ok(val) = serde_json::from_str::<Value>(resp.content.trim()) {
                return Some((val, format!("cloud:{model}")));
            }
        }
    }
    if cfg.allow_local_ollama {
        if let Some(o_model) = company_intelligence::detect_local_ollama_model().await {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(45))
                .build()
                .ok()?;
            let resp = client
                .post("http://127.0.0.1:11434/api/generate")
                .json(&json!({
                    "model": o_model,
                    "prompt": format!("{system_prompt}\n\n{user_prompt}"),
                    "stream": false,
                    "format": "json",
                    "options": { "temperature": 0.05 }
                }))
                .send()
                .await
                .ok()?;
            let body: Value = resp.json().await.ok()?;
            if let Some(raw) = body["response"].as_str() {
                if let Ok(val) = serde_json::from_str::<Value>(raw.trim()) {
                    return Some((val, format!("ollama:{o_model}")));
                }
            }
        }
    }
    None
}

/// Runs one gentle, non-blocking cycle of BOTH background AI decision agents:
/// 1) AI Opportunity Approval Agent (approves strong SMB/startup/mid-size buyers, rejects giants/political/gov/charities)
/// 2) AI REVIEW Contact Triage Agent (promotes valid domain-matched catch-all executives, flags wrong-domain/junk)
pub async fn run_ai_triage_cycle(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
    bus: &EventBus,
) {
    let cfg = build_enrichment_config(db, secrets, true).await;
    let now = now_iso();

    // --- 1) AI Opportunity Approval Agent (top 8 un-triaged opportunities per cycle) ---
    let opp_rows = sqlx::query(
        "SELECT o.id, o.company_id, co.name, co.industry, co.employee_range, co.lead_score,
                substr(COALESCE(co.business_summary, co.description, ''), 1, 140) AS summary,
                (SELECT COUNT(*) FROM contacts ct WHERE ct.company_id = co.id AND (ct.email IS NOT NULL OR ct.linkedin_url IS NOT NULL)) AS reachable
         FROM opportunities o
         JOIN companies co ON co.id = o.company_id
         WHERE o.status IN ('qualified', 'needs_review')
           AND NOT EXISTS (
               SELECT 1 FROM audit_logs a
               WHERE a.action = 'ai_opportunity_triage' AND a.entity_id = o.id
           )
         ORDER BY co.lead_score DESC, reachable DESC
         LIMIT 12",
    )
    .fetch_all(db.pool())
    .await
    .unwrap_or_default();

    let mut llm_opps = Vec::new();
    for r in &opp_rows {
        let oid: String = r.get("id");
        let cid: String = r.get("company_id");
        let name: String = r.get("name");
        if is_obvious_non_buyer(&name) {
            let _ = sqlx::query("UPDATE opportunities SET status='rejected', updated_at=? WHERE id=?")
                .bind(&now)
                .bind(&oid)
                .execute(db.pool())
                .await;
            let _ = sqlx::query("UPDATE companies SET source_status='low_fit', updated_at=? WHERE id=?")
                .bind(&now)
                .bind(&cid)
                .execute(db.pool())
                .await;
            let _ = db
                .log_audit(
                    "ai_opportunity_triage",
                    Some("opportunity"),
                    Some(&oid),
                    Some(json!({ "verdict": "REJECT", "reason": "Enterprise giant / political / public-sector org", "model": "policy_filter" })),
                )
                .await;
        } else if llm_opps.len() < 8 {
            llm_opps.push(json!({
                "id": oid,
                "name": name,
                "industry": r.get::<Option<String>, _>("industry").unwrap_or_default(),
                "size": r.get::<Option<String>, _>("employee_range").unwrap_or_default(),
                "score": r.get::<f64, _>("lead_score").round(),
                "contacts": r.get::<i64, _>("reachable"),
                "summary": r.get::<String, _>("summary"),
            }));
        }
    }

    if !llm_opps.is_empty() {
        let prompt = format!(
            "You are an AI Sales Opportunity Approval Agent for a boutique AI automation & custom software studio. \
Decide for EACH company: \
APPROVE (real B2B SMB, startup, agency, or mid-size business likely to hire external AI/software/web help), \
REJECT (huge Fortune 500/public tech giant, political campaign, government, charity, museum, school, or consumer-only entity), \
or REVIEW (ambiguous/weak fit). \
Return strict JSON: {{\"decisions\":[{{\"id\":\"...\",\"verdict\":\"APPROVE|REVIEW|REJECT\",\"reason\":\"5-8 words\"}}]}}\n\n{}",
            serde_json::to_string(&llm_opps).unwrap_or_default()
        );
        if let Some((parsed, model_tag)) = run_json_llm(&cfg, "Return strict JSON only.", &prompt).await {
            if let Some(arr) = parsed["decisions"].as_array() {
                let mut approved = 0usize;
                let mut rejected = 0usize;
                for d in arr {
                    let Some(oid) = d["id"].as_str() else { continue };
                    let v = d["verdict"].as_str().unwrap_or("REVIEW").to_ascii_uppercase();
                    let reason = d["reason"].as_str().unwrap_or("").chars().take(100).collect::<String>();
                    let new_status = match v.as_str() {
                        "APPROVE" => {
                            approved += 1;
                            Some("approved")
                        }
                        "REJECT" => {
                            rejected += 1;
                            Some("rejected")
                        }
                        _ => None,
                    };
                    if let Some(st) = new_status {
                        let _ = sqlx::query("UPDATE opportunities SET status=?, updated_at=? WHERE id=?")
                            .bind(st)
                            .bind(&now)
                            .bind(oid)
                            .execute(db.pool())
                            .await;
                    }
                    let _ = db
                        .log_audit(
                            "ai_opportunity_triage",
                            Some("opportunity"),
                            Some(oid),
                            Some(json!({ "verdict": v, "reason": reason, "model": model_tag })),
                        )
                        .await;
                }
                bus.emit(
                    events::RESEARCH_PROGRESS,
                    json!({ "stage": "ai_opportunity_triage", "approved": approved, "rejected": rejected, "model": model_tag }),
                );
            }
        }
    }

    // --- 2) AI REVIEW Contact Triage Agent (top 8 un-triaged catch-all / role contacts per cycle) ---
    let ct_rows = sqlx::query(
        "SELECT ct.id, ct.full_name, ct.job_title, ct.email, ct.email_status,
                co.name AS company_name, co.primary_domain, co.lead_score
         FROM contacts ct
         JOIN companies co ON co.id = ct.company_id
         WHERE ct.email IS NOT NULL AND TRIM(ct.email) != ''
           AND ct.email_status IN ('verified', 'risky_catch_all')
           AND co.source_status != 'low_fit'
           AND NOT EXISTS (
               SELECT 1 FROM suppressions s WHERE s.email_normalized = LOWER(TRIM(COALESCE(ct.email, '')))
           )
           AND NOT EXISTS (
               SELECT 1 FROM audit_logs a WHERE a.action = 'ai_review_triage' AND a.entity_id = ct.id
           )
         ORDER BY co.lead_score DESC
         LIMIT 25",
    )
    .fetch_all(db.pool())
    .await
    .unwrap_or_default();

    let mut ct_items = Vec::new();
    let mut ct_meta = std::collections::HashMap::<String, (bool, bool, String)>::new();
    for r in &ct_rows {
        let cid: String = r.get("id");
        let email: String = r.get::<String, _>("email").trim().to_ascii_lowercase();
        let email_status: String = r.get("email_status");
        let is_role = crawler::is_role_based_email(&email);
        if email_status != "risky_catch_all" && !is_role {
            continue; // Already clean direct verified contact
        }
        let email_dom = email.split('@').nth(1).unwrap_or("");
        let pdom = r.get::<Option<String>, _>("primary_domain").unwrap_or_default().to_ascii_lowercase();
        let dom_match = !pdom.is_empty() && (email_dom == pdom || email_dom.ends_with(&format!(".{pdom}")));
        ct_meta.insert(cid.clone(), (dom_match, is_role, email.clone()));
        ct_items.push(json!({
            "id": cid,
            "company": r.get::<String, _>("company_name"),
            "domain": pdom,
            "score": r.get::<f64, _>("lead_score").round(),
            "name": r.get::<Option<String>, _>("full_name").unwrap_or_default(),
            "title": r.get::<Option<String>, _>("job_title").unwrap_or_default(),
            "email": email,
            "is_role": is_role,
            "domain_match": dom_match,
        }));
        if ct_items.len() >= 8 {
            break;
        }
    }

    if !ct_items.is_empty() {
        let prompt = format!(
            "You are an AI Sales Lead Triage Agent. Classify EACH contact:\n\
- PROMOTE: ONLY if domain_match is true AND is_role is false AND title looks like founder/CEO/CTO/VP/director/manager/owner/exec AND score >= 65.\n\
- JUNK: if domain_match is false (unrelated vendor/blog/event domain), OR virtualevents/abuse/security/privacy/noreply/legal.\n\
- REVIEW: generic company inboxes (hello@, info@, sales@, contact@) matching company domain.\n\
Return strict JSON: {{\"decisions\":[{{\"id\":\"...\",\"verdict\":\"PROMOTE|REVIEW|JUNK\",\"reason\":\"brief\"}}]}}\n\n{}",
            serde_json::to_string(&ct_items).unwrap_or_default()
        );
        if let Some((parsed, model_tag)) = run_json_llm(&cfg, "Return strict JSON only.", &prompt).await {
            if let Some(arr) = parsed["decisions"].as_array() {
                for d in arr {
                    let Some(cid) = d["id"].as_str() else { continue };
                    let Some(&(dom_match, is_role, ref em)) = ct_meta.get(cid) else { continue };
                    let raw_v = d["verdict"].as_str().unwrap_or("REVIEW");
                    let v = sanitize_contact_triage_verdict(raw_v, dom_match, is_role);
                    let reason = d["reason"].as_str().unwrap_or("").chars().take(120).collect::<String>();
                    let _ = db
                        .log_audit(
                            "ai_review_triage",
                            Some("contact"),
                            Some(cid),
                            Some(json!({ "verdict": v, "reason": reason, "model": model_tag, "email": em })),
                        )
                        .await;
                    let _ = new_id();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_obvious_non_buyers_and_never_promotes_mismatched_domains() {
        assert!(is_obvious_non_buyer("State Farm"));
        assert!(is_obvious_non_buyer("Darshini for D8 Campaign Office"));
        assert!(!is_obvious_non_buyer("Acme AI Labs"));

        assert_eq!(sanitize_contact_triage_verdict("PROMOTE", true, false), "PROMOTE");
        assert_eq!(sanitize_contact_triage_verdict("PROMOTE", false, false), "JUNK");
        assert_eq!(sanitize_contact_triage_verdict("PROMOTE", true, true), "REVIEW");
        assert_eq!(sanitize_contact_triage_verdict("JUNK", true, true), "JUNK");
    }
}
