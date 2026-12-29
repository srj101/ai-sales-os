use async_trait::async_trait;
use domain::{DiscoveredCompany, DiscoveryProvider, DiscoveryRequest, DomainError, DomainResult};

/// Permitted Google Custom Search JSON API adapter (requires Keychain API key + Search Engine ID `cx`).
pub struct GoogleSearchCseProvider {
    api_key: String,
    search_engine_id: String,
    client: reqwest::Client,
}

impl GoogleSearchCseProvider {
    pub fn new(api_key: String, search_engine_id: String) -> Self {
        Self {
            api_key,
            search_engine_id,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl DiscoveryProvider for GoogleSearchCseProvider {
    fn name(&self) -> &str {
        "google_custom_search"
    }

    async fn discover(&self, request: DiscoveryRequest) -> DomainResult<Vec<DiscoveredCompany>> {
        if self.api_key.trim().is_empty() || self.search_engine_id.trim().is_empty() {
            return Err(DomainError::Validation(
                "Google Custom Search requires both API key and search_engine_id (cx)".into(),
            ));
        }
        let q = match request.location {
            Some(loc) => format!("{} {}", request.query, loc),
            None => request.query,
        };
        let resp = self
            .client
            .get("https://www.googleapis.com/customsearch/v1")
            .query(&[
                ("key", self.api_key.as_str()),
                ("cx", self.search_engine_id.as_str()),
                ("q", q.as_str()),
                ("num", &request.limit.clamp(1, 10).to_string()),
            ])
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("google cse failed: {e}")))?;
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| DomainError::Provider(format!("google cse json error: {e}")))?;
        Ok(parse_search_items(&body["items"], "google_custom_search", "title", "link", "snippet"))
    }
}

/// Permitted Brave Web Search API adapter (requires Keychain API key).
pub struct BraveSearchProvider {
    api_key: String,
    client: reqwest::Client,
}

impl BraveSearchProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl DiscoveryProvider for BraveSearchProvider {
    fn name(&self) -> &str {
        "brave_search"
    }

    async fn discover(&self, request: DiscoveryRequest) -> DomainResult<Vec<DiscoveredCompany>> {
        if self.api_key.trim().is_empty() {
            return Err(DomainError::Validation("Brave Search API key is required".into()));
        }
        let q = match request.location {
            Some(loc) => format!("{} {}", request.query, loc),
            None => request.query,
        };
        let resp = self
            .client
            .get("https://api.search.brave.com/res/v1/web/search")
            .header("X-Subscription-Token", &self.api_key)
            .query(&[("q", q.as_str()), ("count", &request.limit.clamp(1, 20).to_string())])
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("brave search failed: {e}")))?;
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| DomainError::Provider(format!("brave search json error: {e}")))?;
        Ok(parse_search_items(&body["web"]["results"], "brave_search", "title", "url", "description"))
    }
}

/// Permitted Serper.dev Google Search & Maps JSON API adapter (requires Keychain API key).
pub struct SerperSearchProvider {
    api_key: String,
    client: reqwest::Client,
}

impl SerperSearchProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl DiscoveryProvider for SerperSearchProvider {
    fn name(&self) -> &str {
        "serper_search"
    }

    async fn discover(&self, request: DiscoveryRequest) -> DomainResult<Vec<DiscoveredCompany>> {
        if self.api_key.trim().is_empty() {
            return Err(DomainError::Validation("Serper API key is required".into()));
        }
        let q = match request.location {
            Some(loc) => format!("{} {}", request.query, loc),
            None => request.query,
        };
        let resp = self
            .client
            .post("https://google.serper.dev/search")
            .header("X-API-KEY", &self.api_key)
            .json(&serde_json::json!({ "q": q, "num": request.limit.clamp(1, 20) }))
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("serper search failed: {e}")))?;
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| DomainError::Provider(format!("serper json error: {e}")))?;
        Ok(parse_search_items(&body["organic"], "serper_search", "title", "link", "snippet"))
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DiscoveredDecisionMaker {
    pub full_name: String,
    pub job_title: String,
    pub linkedin_url: String,
    pub source_snippet: Option<String>,
}

/// Uses the permitted Serper Google Search JSON API to discover public CEO/Founder/CTO profiles
/// indexed in search results (reads API metadata only — never scrapes LinkedIn directly).
pub async fn discover_decision_makers_via_serper(
    api_key: &str,
    company_name: &str,
    domain: Option<&str>,
    limit: usize,
) -> DomainResult<Vec<DiscoveredDecisionMaker>> {
    if api_key.trim().is_empty() || company_name.trim().is_empty() {
        return Ok(vec![]);
    }
    let clean_co = company_name
        .split(['|', '—', '–', ','])
        .next()
        .unwrap_or(company_name)
        .trim();
    let domain_hint = domain
        .map(|d| format!(" OR \"{d}\""))
        .unwrap_or_default();
    let query = format!(
        "(\"{clean_co}\"{domain_hint}) (CEO OR Founder OR \"Co-Founder\" OR CTO OR \"Managing Director\" OR Owner) site:linkedin.com/in"
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| DomainError::Provider(format!("http client error: {e}")))?;
    let resp = client
        .post("https://google.serper.dev/search")
        .header("X-API-KEY", api_key.trim())
        .json(&serde_json::json!({ "q": query, "num": limit.clamp(1, 8) }))
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("serper people search failed: {e}")))?;
    if !resp.status().is_success() {
        return Ok(vec![]);
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("serper people json error: {e}")))?;

    Ok(parse_linkedin_search_results(&body["organic"], Some(clean_co), domain))
}

const COMPANY_STOPWORDS: &[&str] = &[
    "the", "and", "for", "with", "inc", "llc", "ltd", "gmbh", "corp", "corporation",
    "company", "group", "holdings", "labs", "lab", "tech", "technologies", "technology",
    "software", "solutions", "services", "service", "studio", "studios", "digital",
    "global", "agency", "consulting", "systems", "platform", "media", "ventures",
    "partners", "co", "io", "ai", "hq",
];

const IRRELEVANT_TITLE_TERMS: &[&str] = &[
    "student at", "intern at", "former ", "retired", "open to work", "seeking new",
    "looking for opportunities", "looking for a role",
];

fn has_word_boundary(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|c: char| !c.is_alphanumeric())
        .any(|tok| tok == needle)
}

/// Verifies a public LinkedIn search snippet genuinely belongs to the target company
/// (blocks broad single-word false matches such as matching "Arch" to unrelated companies).
pub fn matches_company_relevance(
    title: &str,
    snippet: &str,
    link: &str,
    company_name: Option<&str>,
    domain: Option<&str>,
) -> bool {
    let Some(co_raw) = company_name else {
        return true;
    };
    let haystack = format!("{title} {snippet} {link}").to_ascii_lowercase();

    // Strongest match: exact domain root label (e.g. "archescrow" or "archescrow.com")
    if let Some(d) = domain {
        let dl = d.trim().to_ascii_lowercase();
        let root = dl.split('.').next().unwrap_or("");
        if dl.len() >= 5 && haystack.contains(&dl) {
            return true;
        }
        if root.len() >= 6 && haystack.contains(root) {
            return true;
        }
    }

    let sig_words: Vec<String> = co_raw
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 3 && !COMPANY_STOPWORDS.contains(w))
        .map(str::to_string)
        .collect();

    if sig_words.is_empty() {
        let exact = co_raw.trim().to_ascii_lowercase();
        return exact.len() >= 3 && haystack.contains(&exact);
    }

    if sig_words.len() == 1 {
        return has_word_boundary(&haystack, &sig_words[0]);
    }

    // Multi-word company name: require at least 2 distinct significant words OR exact full name phrase
    let exact_phrase = sig_words.join(" ");
    if haystack.contains(&exact_phrase) {
        return true;
    }
    let matched = sig_words
        .iter()
        .filter(|w| has_word_boundary(&haystack, w))
        .count();
    matched >= 2
}

pub fn parse_linkedin_search_results(
    items: &serde_json::Value,
    company_name: Option<&str>,
    domain: Option<&str>,
) -> Vec<DiscoveredDecisionMaker> {
    items
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            let link = item["link"].as_str()?.trim().to_string();
            let link_lc = link.to_ascii_lowercase();
            if !link_lc.contains("linkedin.com/in/") {
                return None;
            }
            let raw_title = item["title"].as_str()?.trim();
            let snippet = item["snippet"].as_str().unwrap_or("");
            if !matches_company_relevance(raw_title, snippet, &link, company_name, domain) {
                return None;
            }

            // Typical LinkedIn SERP title: "Maya Lin - Co-Founder & CEO - Acme | LinkedIn"
            let without_brand = raw_title
                .split('|')
                .next()
                .unwrap_or(raw_title)
                .trim();
            let parts: Vec<&str> = without_brand
                .split(" - ")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            let full_name = (*parts.first()?).to_string();
            let word_count = full_name.split_whitespace().count();
            if !(2..=3).contains(&word_count) || full_name.len() > 48 {
                return None;
            }
            let job_title = parts
                .get(1)
                .map(|s| s.to_string())
                .unwrap_or_else(|| "Leadership".into());
            let title_lc = job_title.to_ascii_lowercase();
            if IRRELEVANT_TITLE_TERMS.iter().any(|bad| title_lc.contains(bad)) {
                return None;
            }
            let clean_link = link.split('?').next().unwrap_or(&link).trim_end_matches('/').to_string();
            Some(DiscoveredDecisionMaker {
                full_name,
                job_title,
                linkedin_url: clean_link,
                source_snippet: if snippet.is_empty() {
                    None
                } else {
                    Some(snippet.to_string())
                },
            })
        })
        .collect()
}

/// Searches public web snippets via Serper for real emails belonging strictly to `@<domain>`
/// (never guesses or fabricates addresses — reads only emails publicly indexed in search results).
pub async fn discover_public_emails_via_serper(
    api_key: &str,
    domain: &str,
    person_name: Option<&str>,
    limit: usize,
) -> DomainResult<Vec<String>> {
    let clean_dom = domain.trim().trim_start_matches("www.").to_ascii_lowercase();
    if api_key.trim().is_empty() || clean_dom.len() < 4 {
        return Ok(vec![]);
    }
    let query = match person_name {
        Some(name) if !name.trim().is_empty() => {
            format!("\"{}\" \"@{clean_dom}\"", name.trim())
        }
        _ => format!(
            "\"@{clean_dom}\" (CEO OR Founder OR \"Co-Founder\" OR CTO OR \"Managing Director\" OR \"Head of\" OR Director)"
        ),
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| DomainError::Provider(format!("http client error: {e}")))?;
    let resp = client
        .post("https://google.serper.dev/search")
        .header("X-API-KEY", api_key.trim())
        .json(&serde_json::json!({ "q": query, "num": limit.clamp(1, 8) }))
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("serper email search failed: {e}")))?;
    if !resp.status().is_success() {
        return Ok(vec![]);
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("serper email json error: {e}")))?;

    Ok(extract_domain_emails_from_serper(&body["organic"], &clean_dom))
}

pub fn extract_domain_emails_from_serper(items: &serde_json::Value, domain: &str) -> Vec<String> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r"(?i)\b[a-z0-9._%+\-]{1,64}@[a-z0-9.\-]{2,120}\.[a-z]{2,12}\b").unwrap()
    });
    let dom_lc = domain.trim().trim_start_matches("www.").to_ascii_lowercase();
    let suffix = format!("@{dom_lc}");
    let blocked_prefixes = [
        "noreply", "no-reply", "donotreply", "you", "your", "youremail",
        "john.doe", "jane.doe", "test", "example", "u003e", "u003c",
    ];
    let mut out = Vec::new();
    for item in items.as_array().cloned().unwrap_or_default() {
        let blob = format!(
            "{} {}",
            item["title"].as_str().unwrap_or(""),
            item["snippet"].as_str().unwrap_or("")
        );
        for cap in re.find_iter(&blob) {
            let em = cap.as_str().trim().trim_end_matches('.').to_ascii_lowercase();
            if !em.ends_with(&suffix) {
                continue;
            }
            let local = em.split('@').next().unwrap_or("");
            if local.len() < 2 || blocked_prefixes.iter().any(|b| local == *b || local.starts_with("u003")) {
                continue;
            }
            if !out.contains(&em) {
                out.push(em);
            }
        }
    }
    out
}

fn parse_search_items(
    value: &serde_json::Value,
    source_type: &str,
    title_key: &str,
    url_key: &str,
    desc_key: &str,
) -> Vec<DiscoveredCompany> {
    value
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            let raw_title = item[title_key].as_str()?.trim();
            let clean_name = raw_title
                .split(['|', '—', '–'])
                .next()
                .unwrap_or(raw_title)
                .trim()
                .to_string();
            let url = item[url_key].as_str()?.to_string();
            if clean_name.is_empty() {
                return None;
            }
            Some(DiscoveredCompany {
                name: clean_name,
                website: Some(url.clone()),
                description: item[desc_key].as_str().map(str::to_string),
                industry: None,
                country: None,
                city: None,
                employee_range: None,
                source_url: Some(url),
                source_type: source_type.to_string(),
                evidence_json: Some(item.to_string()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_linkedin_decision_makers_with_strict_company_relevance() {
        let organic = serde_json::json!([
            {
                "title": "Maya Lin - Co-Founder & CEO - Northstar Labs | LinkedIn",
                "link": "https://www.linkedin.com/in/maya-lin-demo?trk=123",
                "snippet": "Building workflow automation at Northstar Labs."
            },
            {
                "title": "Ryan Eisenman - Co-Founder and CEO at Arch Escrow | LinkedIn",
                "link": "https://www.linkedin.com/in/ryan-eisenman-21811246",
                "snippet": "Arch Escrow — modern escrow automation."
            },
            {
                "title": "Andy Florance - Founder and CEO of CoStar Group | LinkedIn",
                "link": "https://www.linkedin.com/in/andy-florance-ceo-costar-group",
                "snippet": "Leading CoStar Group real estate analytics (false match on word Arch)."
            },
            {
                "title": "Northstar Labs Company Page | LinkedIn",
                "link": "https://www.linkedin.com/company/northstar-labs",
                "snippet": "Company page should be skipped."
            }
        ]);
        let res = parse_linkedin_search_results(&organic, Some("Arch Escrow"), Some("archescrow.com"));
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].full_name, "Ryan Eisenman");
        assert_eq!(res[0].job_title, "Co-Founder and CEO at Arch Escrow");
        assert_eq!(res[0].linkedin_url, "https://www.linkedin.com/in/ryan-eisenman-21811246");

        let north = parse_linkedin_search_results(&organic, Some("Northstar Labs"), Some("northstarlabs.io"));
        assert_eq!(north.len(), 1);
        assert_eq!(north[0].full_name, "Maya Lin");
    }

    #[test]
    fn extracts_only_domain_matching_public_emails() {
        let organic = serde_json::json!([
            {
                "title": "Maya Lin Bio - Northstar",
                "snippet": "Contact Maya directly at maya.lin@northstar.io or press@otherdomain.com or noreply@northstar.io."
            },
            {
                "title": "Team Directory",
                "snippet": "CEO alex@northstar.io leads product. Ignore u003ealex@northstar.io."
            }
        ]);
        let found = extract_domain_emails_from_serper(&organic, "northstar.io");
        assert_eq!(found, vec!["maya.lin@northstar.io", "alex@northstar.io"]);
    }
}
