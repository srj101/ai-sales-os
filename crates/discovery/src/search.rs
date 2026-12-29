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
