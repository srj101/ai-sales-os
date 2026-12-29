pub mod extract;
pub mod playwright;
pub mod politeness;

pub use extract::*;
pub use playwright::*;
pub use politeness::*;

use domain::{DomainError, DomainResult};
use scraper::{Html, Selector};
use security::validate_public_url;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrawledPage {
    pub url: String,
    pub title: Option<String>,
    pub meta_description: Option<String>,
    pub text_content: String,
    pub emails_found: Vec<String>,
    pub phones_found: Vec<String>,
    pub tech_signals: Vec<String>,
    pub growth_signals: Vec<String>,
    pub decision_makers: Vec<(String, String)>,
    #[serde(default)]
    pub linkedin_profiles: Vec<String>,
    pub subpage_urls: Vec<String>,
    pub links: Vec<String>,
}

/// Memory-bounded, SSRF-safe HTTP fetcher and HTML text extractor.
pub struct WebCrawler {
    client: reqwest::Client,
    max_body_bytes: usize,
}

impl WebCrawler {
    pub fn new(timeout_secs: u64, max_body_bytes: usize) -> DomainResult<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("AISalesOS-ResearchBot/0.1 (local-first desktop)")
            .build()
            .map_err(|e| DomainError::Provider(format!("http client init failed: {e}")))?;
        Ok(Self {
            client,
            max_body_bytes,
        })
    }

    pub fn default_mac() -> DomainResult<Self> {
        Self::new(15, 2 * 1024 * 1024) // 15s timeout, 2 MB max body
    }

    /// Fetches a URL politely while respecting `robots.txt`, per-host rate limits with jitter,
    /// HTTP 429/403 cooldowns (`Retry-After`), and SSRF validation on every redirect hop.
    pub async fn fetch_page(&self, raw_url: &str) -> DomainResult<CrawledPage> {
        let mut current = validate_public_url(raw_url)?;
        let limiter = PoliteLimiter::global();

        for _hop in 0..=5 {
            let host = current.host_str().unwrap_or("").to_string();
            limiter.ensure_not_cooling_down(&host).await?;

            // Respect cached robots.txt (fetch once per host per hour).
            let rules = match limiter.get_cached_robots(&host).await {
                Some(r) => r,
                None => {
                    let robots_url = format!("{}://{}/robots.txt", current.scheme(), host);
                    let fetched = match self.client.get(&robots_url).send().await {
                        Ok(r) if r.status().is_success() => {
                            let body = r.text().await.unwrap_or_default();
                            parse_robots_disallow(&body)
                        }
                        _ => vec![],
                    };
                    limiter.set_cached_robots(&host, fetched.clone()).await;
                    fetched
                }
            };
            if is_path_disallowed(&current, &rules) {
                return Err(DomainError::Security(format!(
                    "path disallowed by robots.txt on {host}"
                )));
            }

            // Enforce polite per-host gap (2.5s + random 250-850ms jitter).
            limiter.wait_turn(&host, Duration::from_millis(2500)).await?;

            let resp = self
                .client
                .get(current.clone())
                .send()
                .await
                .map_err(|e| DomainError::Provider(format!("fetch failed for {current}: {e}")))?;

            let code = resp.status().as_u16();
            if code == 429 || code == 403 {
                let retry_after = resp
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok());
                limiter.record_block(&host, code, retry_after).await;
                return Err(DomainError::Provider(format!(
                    "HTTP {code} from {host} — backing off respectfully to avoid blocking"
                )));
            }

            if resp.status().is_redirection() {
                let loc = resp
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| DomainError::Provider("redirect missing location header".into()))?;
                let next = current
                    .join(loc)
                    .map_err(|e| DomainError::Security(format!("invalid redirect '{loc}': {e}")))?;
                current = validate_public_url(next.as_str())?;
                continue;
            }

            if !resp.status().is_success() {
                return Err(DomainError::Provider(format!(
                    "HTTP {} fetching {}",
                    resp.status(),
                    current
                )));
            }

            let bytes = resp
                .bytes()
                .await
                .map_err(|e| DomainError::Provider(format!("body read error: {e}")))?;
            if bytes.len() > self.max_body_bytes {
                return Err(DomainError::Security(format!(
                    "response exceeds max size of {} bytes",
                    self.max_body_bytes
                )));
            }
            let html = String::from_utf8_lossy(&bytes);
            return Ok(extract_html(current.as_str(), &html));
        }
        Err(DomainError::Security("too many redirects".into()))
    }
}

pub fn extract_html(url: &str, html: &str) -> CrawledPage {
    let doc = Html::parse_document(html);
    let title_sel = Selector::parse("title").unwrap();
    let meta_sel = Selector::parse("meta[name='description']").unwrap();
    let link_sel = Selector::parse("a[href]").unwrap();
    let body_sel = Selector::parse("body").unwrap();

    let title = doc
        .select(&title_sel)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty());

    let meta_description = doc
        .select(&meta_sel)
        .next()
        .and_then(|el| el.value().attr("content"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut emails_found = Vec::new();
    let mut links = Vec::new();
    for el in doc.select(&link_sel) {
        if let Some(href) = el.value().attr("href") {
            if let Some(addr) = href.strip_prefix("mailto:") {
                let clean = addr.split('?').next().unwrap_or("").trim().to_ascii_lowercase();
                if !clean.is_empty() && !emails_found.contains(&clean) {
                    emails_found.push(clean);
                }
            } else if (href.starts_with("http://") || href.starts_with("https://"))
                && links.len() < 50
            {
                links.push(href.to_string());
            }
        }
    }

    let text_content = doc
        .select(&body_sel)
        .next()
        .map(|body| {
            body.text()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();

    let emails_found = extract_clean_emails(&text_content, &emails_found);
    let phones_found = extract_clean_phones(html, &text_content);
    let (tech_signals, growth_signals) = detect_tech_and_growth(html, &text_content);
    let mut decision_makers = extract_json_ld_people(html);
    for person in extract_dom_people(&doc)
        .into_iter()
        .chain(extract_prose_people(&text_content))
    {
        if !decision_makers
            .iter()
            .any(|(existing, _)| existing.eq_ignore_ascii_case(&person.0))
        {
            decision_makers.push(person);
        }
    }
    decision_makers.truncate(12);
    let linkedin_profiles = extract_public_linkedin_profiles(&links);
    let subpage_urls = pick_relevant_subpages(url, &links);

    CrawledPage {
        url: url.to_string(),
        title,
        meta_description,
        text_content,
        emails_found,
        phones_found,
        tech_signals,
        growth_signals,
        decision_makers,
        linkedin_profiles,
        subpage_urls,
        links,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_title_description_links_and_mailto() {
        let html = r#"
        <html>
          <head>
            <title>Acme Automation</title>
            <meta name="description" content="Workflow automation software.">
          </head>
          <body>
            <h1>Welcome</h1>
            <p>We are hiring operations leads.</p>
            <a href="mailto:hello@acme.com">Email us</a>
            <a href="https://acme.com/careers">Careers</a>
          </body>
        </html>"#;
        let page = extract_html("https://acme.com", html);
        assert_eq!(page.title.as_deref(), Some("Acme Automation"));
        assert_eq!(
            page.meta_description.as_deref(),
            Some("Workflow automation software.")
        );
        assert_eq!(page.emails_found, vec!["hello@acme.com"]);
        assert_eq!(page.links, vec!["https://acme.com/careers"]);
        assert!(page.text_content.contains("hiring operations leads"));
    }
}
