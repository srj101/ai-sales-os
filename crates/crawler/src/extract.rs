use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RichPageSignals {
    pub emails: Vec<String>,
    pub phones: Vec<String>,
    pub tech_signals: Vec<String>,
    pub growth_signals: Vec<String>,
    pub subpage_urls: Vec<String>,
    pub decision_makers: Vec<(String, String)>, // (name, job_title)
}

const JUNK_EMAIL_PARTS: &[&str] = &[
    "example.com", "example.org", "sentry.io", "wixpress.com", "w3.org",
    "schema.org", "googleapis.com", ".png", ".jpg", ".jpeg", ".svg", ".webp",
    ".gif", ".css", ".js", "noreply@", "no-reply@", "donotreply@",
];

pub fn extract_clean_emails(text: &str, mailto_emails: &[String]) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)\b[a-z0-9._%+\-]{1,64}@[a-z0-9.\-]{2,120}\.[a-z]{2,12}\b").unwrap()
    });
    let mut out = Vec::new();
    let mut push_if_valid = |raw: &str| {
        let e = raw.trim().trim_end_matches('.').to_ascii_lowercase();
        if e.len() > 120 || JUNK_EMAIL_PARTS.iter().any(|bad| e.contains(bad)) {
            return;
        }
        if !out.contains(&e) && out.len() < 15 {
            out.push(e);
        }
    };
    for m in mailto_emails {
        push_if_valid(m);
    }
    for cap in re.find_iter(text) {
        push_if_valid(cap.as_str());
    }
    out
}

pub fn extract_clean_phones(html: &str, text: &str) -> Vec<String> {
    static RE_TEL: OnceLock<Regex> = OnceLock::new();
    static RE_PHONE: OnceLock<Regex> = OnceLock::new();
    let re_tel = RE_TEL.get_or_init(|| Regex::new(r#"(?i)tel:\s*([+\d\(\)\-\s\.]{7,25})"#).unwrap());
    let re_phone = RE_PHONE.get_or_init(|| {
        Regex::new(r"(?:\+\d{1,3}[\s.\-]?)?(?:\(\d{2,4}\)[\s.\-]?|\d{2,4}[\s.\-])\d{3,4}[\s.\-]\d{3,4}").unwrap()
    });
    let mut out = Vec::new();
    let mut push = |raw: &str| {
        let clean = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        let digits = clean.chars().filter(|c| c.is_ascii_digit()).count();
        if (7..=15).contains(&digits) && !out.contains(&clean) && out.len() < 6 {
            out.push(clean);
        }
    };
    for cap in re_tel.captures_iter(html) {
        if let Some(m) = cap.get(1) {
            push(m.as_str());
        }
    }
    for cap in re_phone.find_iter(text) {
        push(cap.as_str());
    }
    out
}

pub fn detect_tech_and_growth(html: &str, text: &str) -> (Vec<String>, Vec<String>) {
    let h = html.to_ascii_lowercase();
    let t = text.to_ascii_lowercase();
    let mut tech = Vec::new();
    for (needle, label) in [
        ("wp-content", "WordPress"),
        ("cdn.shopify.com", "Shopify"),
        ("__next", "Next.js"),
        ("webflow", "Webflow"),
        ("hubspot", "HubSpot"),
        ("intercom", "Intercom"),
        ("zendesk", "Zendesk"),
        ("stripe.com", "Stripe"),
        ("calendly.com", "Calendly"),
        ("salesforce", "Salesforce"),
        ("googletagmanager", "Google Tag Manager"),
        ("segment.com", "Segment"),
    ] {
        if h.contains(needle) {
            tech.push(label.to_string());
        }
    }

    let mut growth = Vec::new();
    for (needle, label) in [
        ("we're hiring", "Actively hiring"),
        ("we are hiring", "Actively hiring"),
        ("open positions", "Open roles listed"),
        ("book a demo", "B2B demo-led motion"),
        ("request a demo", "B2B demo-led motion"),
        ("series a", "Series A funding mentioned"),
        ("series b", "Series B funding mentioned"),
        ("api documentation", "Developer API product"),
        ("pricing", "Self-serve or tiered pricing page"),
        ("case stud", "Publishes customer case studies"),
    ] {
        if t.contains(needle) && !growth.contains(&label.to_string()) {
            growth.push(label.to_string());
        }
    }
    (tech, growth)
}

pub fn extract_json_ld_people(html: &str) -> Vec<(String, String)> {
    static RE_LD: OnceLock<Regex> = OnceLock::new();
    let re = RE_LD.get_or_init(|| {
        Regex::new(r#"(?is)<script[^>]+type=["']application/ld\+json["'][^>]*>(.*?)</script>"#).unwrap()
    });
    let mut out = Vec::new();
    for cap in re.captures_iter(html) {
        let Some(raw) = cap.get(1).map(|m| m.as_str()) else { continue };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(raw.trim()) else { continue };
        collect_people(&val, &mut out);
    }
    out.truncate(10);
    out
}

fn collect_people(val: &serde_json::Value, out: &mut Vec<(String, String)>) {
    match val {
        serde_json::Value::Object(map) => {
            if map.get("@type").and_then(|v| v.as_str()) == Some("Person") {
                if let Some(name) = map.get("name").and_then(|v| v.as_str()) {
                    let title = map
                        .get("jobTitle")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Leadership");
                    if !name.trim().is_empty() {
                        out.push((name.trim().to_string(), title.trim().to_string()));
                    }
                }
            }
            for v in map.values() {
                collect_people(v, out);
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                collect_people(v, out);
            }
        }
        _ => {}
    }
}

pub fn pick_relevant_subpages(base_url: &str, links: &[String]) -> Vec<String> {
    let Ok(base) = url::Url::parse(base_url) else { return vec![] };
    let Some(base_host) = base.host_str() else { return vec![] };
    let keywords = ["contact", "about", "team", "careers", "jobs", "imprint", "legal", "company"];
    let mut out = Vec::new();
    for link in links {
        let Ok(u) = base.join(link) else { continue };
        if u.host_str() != Some(base_host) {
            continue;
        }
        let path = u.path().to_ascii_lowercase();
        if keywords.iter().any(|k| path.contains(k)) && !out.contains(&u.to_string()) {
            out.push(u.to_string());
        }
        if out.len() >= 3 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_clean_emails_phones_tech_and_people() {
        let html = r#"
          <script src="https://cdn.shopify.com/x.js"></script>
          <a href="tel:+1-512-555-0199">Call</a>
          <script type="application/ld+json">
            {"@type":"Person","name":"Elena Vance","jobTitle":"COO"}
          </script>"#;
        let text = "Reach us at hello@northstar.example or ignore@sentry.io. We're hiring open positions! Call (512) 555-0199.";
        let emails = extract_clean_emails(text, &[]);
        assert_eq!(emails, vec!["hello@northstar.example"]);
        let phones = extract_clean_phones(html, text);
        assert!(!phones.is_empty());
        let (tech, growth) = detect_tech_and_growth(html, text);
        assert!(tech.contains(&"Shopify".to_string()));
        assert!(growth.contains(&"Actively hiring".to_string()));
        let people = extract_json_ld_people(html);
        assert_eq!(people[0], ("Elena Vance".into(), "COO".into()));
    }
}
