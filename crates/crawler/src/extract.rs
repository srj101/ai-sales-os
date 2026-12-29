use regex::Regex;
use scraper::{Html, Selector};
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
    pub linkedin_profiles: Vec<String>,
}

const JUNK_EMAIL_PARTS: &[&str] = &[
    "example.com", "example.org", "sentry.io", "wixpress.com", "w3.org",
    "schema.org", "googleapis.com", ".png", ".jpg", ".jpeg", ".svg", ".webp",
    ".gif", ".css", ".js", "noreply@", "no-reply@", "donotreply@",
    "your@email.com", "@email.com", "@domain.com", "@company.com", "@website.com",
    "yourcompany.com", "googlegroups.com",
    "youremail@", "you@", "votre@", "john.doe@", "jane.doe@",
    "name@domain", "email@email", "you@your", "test@test", "user@domain",
    "john@doe", "jane@doe", ".int", "tempmail.", "mailinator.", "yopmail.",
    "u003e", "u003c", "u0022", "u0026", "u002f",
];

const GENERIC_EMAIL_PREFIXES: &[&str] = &[
    "info", "contact", "hello", "hi", "hey", "office", "admin", "support", "help",
    "sales", "enquiries", "enquiry", "inquiries", "inquiry", "team", "careers",
    "jobs", "hr", "recruiting", "billing", "accounts", "finance", "press", "media",
    "pr", "legal", "privacy", "security", "compliance", "abuse", "webmaster",
    "postmaster", "marketing", "partners", "partnership", "general", "mail",
    "service", "reception", "bookings", "orders", "feedback", "newsletter",
    "noreply", "no-reply", "donotreply",
];

const NON_PERSON_WORDS: &[&str] = &[
    "our", "the", "your", "team", "about", "contact", "read", "more", "learn",
    "privacy", "policy", "terms", "cookie", "company", "services", "products",
    "solutions", "pricing", "careers", "blog", "news", "home", "support", "help",
    "view", "all", "get", "started", "book", "demo", "free", "trial", "case",
    "study", "studies", "customers", "partners", "enterprise", "platform",
    "software", "digital", "global", "group", "labs", "inc", "llc", "ltd", "gmbh",
    "join", "follow", "meet", "leadership", "management", "board", "advisors",
    "united", "states", "kingdom", "new", "york", "san", "francisco", "london",
];

const LEADERSHIP_KEYWORDS: &[&str] = &[
    "co-founder", "cofounder", "founder", "chief executive", "chief technology",
    "chief operating", "chief financial", "chief marketing", "chief product",
    "ceo", "cto", "coo", "cfo", "cmo", "cpo", "cro",
    "managing director", "executive director", "geschäftsführer", "inhaber",
    "owner", "president", "managing partner", "general partner", "partner",
    "vp ", "vice president", "head of", "director of", "engineering director",
    "sales director", "operations director",
];

/// Returns true when an email is a shared/generic role mailbox (e.g. `info@`, `hello@`, `sales@`).
pub fn is_role_based_email(email: &str) -> bool {
    let local = email
        .split('@')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let base = local.split(['+', '-']).next().unwrap_or(&local);
    GENERIC_EMAIL_PREFIXES.contains(&local.as_str()) || GENERIC_EMAIL_PREFIXES.contains(&base)
}

/// Extracts clean emails and orders direct personal emails BEFORE generic/role inboxes.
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
        if !out.contains(&e) && out.len() < 20 {
            out.push(e);
        }
    };
    for m in mailto_emails {
        push_if_valid(m);
    }
    for cap in re.find_iter(text) {
        push_if_valid(cap.as_str());
    }
    // Always float personal/direct emails to the front ahead of info@/hello@/sales@
    out.sort_by_key(|e| is_role_based_email(e));
    out
}

/// Best-effort matching of a discovered person's name to a non-generic email address on the site.
pub fn match_email_to_person(person_name: &str, emails: &[String]) -> Option<String> {
    let parts: Vec<String> = person_name
        .to_ascii_lowercase()
        .split_whitespace()
        .map(|s| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>())
        .filter(|s| s.len() >= 2)
        .collect();
    let first = parts.first()?;
    let last = parts.last().filter(|_| parts.len() >= 2);
    let fi = first.chars().next()?;

    for email in emails {
        if is_role_based_email(email) {
            continue;
        }
        let local = email
            .split('@')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let compact: String = local.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if compact == *first || local.starts_with(&format!("{first}.")) || local.starts_with(&format!("{first}_")) {
            return Some(email.clone());
        }
        if let Some(l) = last {
            let candidates = [
                format!("{first}{l}"),
                format!("{first}.{l}"),
                format!("{first}_{l}"),
                format!("{first}-{l}"),
                format!("{fi}{l}"),
                format!("{fi}.{l}"),
                l.to_string(),
            ];
            if candidates.iter().any(|cand| local == *cand || compact == *cand) {
                return Some(email.clone());
            }
        }
    }
    None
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

/// Validates that a candidate string looks like a real 2–3 word human name.
pub fn looks_like_person_name(raw: &str) -> bool {
    let clean = raw.trim();
    if clean.len() < 5 || clean.len() > 48 {
        return false;
    }
    let words: Vec<&str> = clean.split_whitespace().collect();
    if !(2..=3).contains(&words.len()) {
        return false;
    }
    for w in &words {
        let mut chars = w.chars();
        let Some(first) = chars.next() else { return false };
        if !first.is_uppercase() {
            return false;
        }
        if !chars.all(|c| c.is_alphabetic() || c == '-' || c == '\'') {
            return false;
        }
        let lc = w.to_ascii_lowercase();
        if NON_PERSON_WORDS.contains(&lc.as_str()) {
            return false;
        }
    }
    true
}

fn contains_leadership_role(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > 90 {
        return None;
    }
    let lc = trimmed.to_ascii_lowercase();
    if LEADERSHIP_KEYWORDS.iter().any(|kw| {
        if kw.len() <= 3 && kw.trim().len() == 3 {
            lc.split(|c: char| !c.is_alphanumeric()).any(|tok| tok == kw.trim())
        } else {
            lc.contains(kw)
        }
    }) {
        Some(trimmed.to_string())
    } else {
        None
    }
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
                    if looks_like_person_name(name) {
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

/// Extracts real named decision-makers mentioned in prose (e.g. "Founded by Jane Doe",
/// "CEO: John Smith", "Geschäftsführer: Markus Weber", "Maya Lin, Co-Founder & CTO").
pub fn extract_prose_people(text: &str) -> Vec<(String, String)> {
    static RE_PREFIX: OnceLock<Regex> = OnceLock::new();
    static RE_SUFFIX: OnceLock<Regex> = OnceLock::new();
    static RE_FOUNDED: OnceLock<Regex> = OnceLock::new();

    let re_prefix = RE_PREFIX.get_or_init(|| {
        Regex::new(r"(?i)\b(co-?founder(?:\s*&\s*ceo|\s*&\s*cto)?|founder(?:\s*&\s*ceo)?|ceo|cto|coo|cfo|managing director|geschäftsführer|inhaber|owner|president)\s*[:\-–—]\s*([A-ZÄÖÜ][a-zäöüß'\-]+\s+[A-ZÄÖÜ][a-zäöüß'\-]+(?:\s+[A-ZÄÖÜ][a-zäöüß'\-]+)?)").unwrap()
    });
    let re_suffix = RE_SUFFIX.get_or_init(|| {
        Regex::new(r"\b([A-ZÄÖÜ][a-zäöüß'\-]+\s+[A-ZÄÖÜ][a-zäöüß'\-]+)\s*[,\-|–—]\s*((?i:co-?founder|founder|ceo|cto|coo|cfo|managing director|president|owner|head of [a-z]+|vp of [a-z]+|director of [a-z]+)(?:\s*(?:&|and|/)\s*(?i:ceo|cto|coo|cfo|founder|co-?founder|president))?)").unwrap()
    });
    let re_founded = RE_FOUNDED.get_or_init(|| {
        Regex::new(r"(?i)\b(?:co-?founded|founded|led)\s+by\s+([A-ZÄÖÜ][a-zäöüß'\-]+\s+[A-ZÄÖÜ][a-zäöüß'\-]+)").unwrap()
    });

    let mut out: Vec<(String, String)> = Vec::new();
    let mut push = |name: &str, title: &str| {
        let n = name.trim();
        let t = title.trim();
        if looks_like_person_name(n) && !out.iter().any(|(existing, _)| existing.eq_ignore_ascii_case(n)) && out.len() < 12 {
            out.push((n.to_string(), t.to_string()));
        }
    };

    for cap in re_prefix.captures_iter(text) {
        if let (Some(role), Some(name)) = (cap.get(1), cap.get(2)) {
            push(name.as_str(), role.as_str());
        }
    }
    for cap in re_suffix.captures_iter(text) {
        if let (Some(name), Some(role)) = (cap.get(1), cap.get(2)) {
            push(name.as_str(), role.as_str());
        }
    }
    for cap in re_founded.captures_iter(text) {
        if let Some(name) = cap.get(1) {
            push(name.as_str(), "Founder");
        }
    }
    out
}

/// Extracts team/leadership cards from parsed HTML (`h2/h3/h4/strong` name + nearby title element).
pub fn extract_dom_people(doc: &Html) -> Vec<(String, String)> {
    let heading_sel = Selector::parse("h2, h3, h4, h5, strong").unwrap();
    let mut out: Vec<(String, String)> = Vec::new();

    for el in doc.select(&heading_sel) {
        let name = el.text().collect::<String>();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if !looks_like_person_name(&name) {
            continue;
        }
        // Check immediate next sibling element first, then parent's children.
        let mut role_found: Option<String> = None;
        let mut sib = el.next_sibling();
        let mut hops = 0;
        while let Some(node) = sib {
            if hops >= 3 {
                break;
            }
            if let Some(child_el) = scraper::ElementRef::wrap(node) {
                let txt = child_el.text().collect::<String>();
                let clean = txt.split_whitespace().collect::<Vec<_>>().join(" ");
                if !clean.is_empty() && !clean.eq_ignore_ascii_case(&name) {
                    role_found = contains_leadership_role(&clean);
                    break;
                }
            }
            sib = node.next_sibling();
            hops += 1;
        }

        if let Some(title) = role_found {
            if !out.iter().any(|(existing, _)| existing.eq_ignore_ascii_case(&name)) {
                out.push((name, title));
            }
        }
        if out.len() >= 12 {
            break;
        }
    }
    out
}

/// Extracts public LinkedIn personal profile URLs (`linkedin.com/in/<slug>`) published on the company site.
pub fn extract_public_linkedin_profiles(links: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for link in links {
        let lc = link.to_ascii_lowercase();
        if lc.contains("linkedin.com/in/") {
            let clean = link.split('?').next().unwrap_or(link).trim_end_matches('/').to_string();
            if !out.contains(&clean) && out.len() < 10 {
                out.push(clean);
            }
        }
    }
    out
}

pub fn pick_relevant_subpages(base_url: &str, links: &[String]) -> Vec<String> {
    let Ok(base) = url::Url::parse(base_url) else { return vec![] };
    let Some(base_host) = base.host_str() else { return vec![] };

    // Prioritized: people/leadership/impressum FIRST, then general about/contact/careers.
    let priority_keywords: &[(&str, usize)] = &[
        ("leadership", 0),
        ("founders", 0),
        ("our-team", 0),
        ("team", 0),
        ("management", 0),
        ("people", 0),
        ("impressum", 0), // EU legal pages almost always list CEO / Managing Director!
        ("about", 1),
        ("who-we-are", 1),
        ("our-story", 1),
        ("company", 1),
        ("contact", 2),
        ("legal", 2),
        ("careers", 3),
        ("jobs", 3),
    ];

    let mut ranked: Vec<(usize, String)> = Vec::new();
    for link in links {
        let Ok(u) = base.join(link) else { continue };
        if u.host_str() != Some(base_host) {
            continue;
        }
        let path = u.path().to_ascii_lowercase();
        if path == "/" || path.is_empty() {
            continue;
        }
        if let Some((_, rank)) = priority_keywords.iter().find(|(k, _)| path.contains(k)) {
            let s = u.to_string();
            if !ranked.iter().any(|(_, existing)| existing == &s) {
                ranked.push((*rank, s));
            }
        }
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().take(5).map(|(_, u)| u).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_clean_emails_prioritizes_direct_and_matches_people() {
        let html = r#"
          <script src="https://cdn.shopify.com/x.js"></script>
          <a href="tel:+1-512-555-0199">Call</a>
          <script type="application/ld+json">
            {"@type":"Person","name":"Elena Vance","jobTitle":"COO"}
          </script>"#;
        let text = "Reach us at info@northstar.example or maya.lin@northstar.example or ignore@sentry.io. Founded by Maya Lin. We're hiring open positions! Call (512) 555-0199.";
        let emails = extract_clean_emails(text, &[]);
        // Personal email MUST come before info@!
        assert_eq!(emails, vec!["maya.lin@northstar.example", "info@northstar.example"]);
        assert!(is_role_based_email("info@northstar.example"));
        assert!(!is_role_based_email("maya.lin@northstar.example"));
        assert_eq!(
            match_email_to_person("Maya Lin", &emails).as_deref(),
            Some("maya.lin@northstar.example")
        );
        let phones = extract_clean_phones(html, text);
        assert!(!phones.is_empty());
        let (tech, growth) = detect_tech_and_growth(html, text);
        assert!(tech.contains(&"Shopify".to_string()));
        assert!(growth.contains(&"Actively hiring".to_string()));
        let people = extract_json_ld_people(html);
        assert_eq!(people[0], ("Elena Vance".into(), "COO".into()));
        let prose = extract_prose_people(text);
        assert_eq!(prose[0], ("Maya Lin".into(), "Founder".into()));
    }

    #[test]
    fn extracts_dom_leadership_cards_and_prioritizes_team_pages() {
        let html = r#"
          <div class="card"><h3>Marcus Weber</h3><p>Managing Director</p></div>
          <div class="card"><h3>Our Team</h3><p>Learn more</p></div>
        "#;
        let doc = Html::parse_document(html);
        let dom_people = extract_dom_people(&doc);
        assert_eq!(dom_people, vec![("Marcus Weber".into(), "Managing Director".into())]);

        let subpages = pick_relevant_subpages(
            "https://acme.de",
            &[
                "https://acme.de/careers".into(),
                "https://acme.de/contact".into(),
                "https://acme.de/impressum".into(),
                "https://acme.de/team".into(),
            ],
        );
        assert_eq!(subpages[0], "https://acme.de/impressum");
        assert_eq!(subpages[1], "https://acme.de/team");
    }
}
