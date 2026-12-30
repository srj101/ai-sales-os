use domain::{DiscoveredCompany, DomainError, DomainResult};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;

fn url_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"https?://([a-zA-Z0-9.-]+\.[a-zA-Z]{2,})(/[^\s)"'<>]*)?"#)
            .expect("valid url regex")
    })
}

fn is_ignored_community_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    let base = h.strip_prefix("www.").unwrap_or(&h);
    const IGNORED: &[&str] = &[
        "reddit.com",
        "old.reddit.com",
        "new.reddit.com",
        "redd.it",
        "preview.redd.it",
        "i.redd.it",
        "v.redd.it",
        "quora.com",
        "indiehackers.com",
        "producthunt.com",
        "news.ycombinator.com",
        "ycombinator.com",
        "youtube.com",
        "youtu.be",
        "imgur.com",
        "giphy.com",
        "twitter.com",
        "x.com",
        "facebook.com",
        "instagram.com",
        "tiktok.com",
        "linkedin.com",
        "medium.com",
        "substack.com",
        "github.com",
        "gitlab.com",
        "notion.so",
        "docs.google.com",
        "forms.gle",
        "drive.google.com",
        "calendly.com",
        "loom.com",
        "vimeo.com",
        "bit.ly",
        "t.co",
        "linktr.ee",
        "wikipedia.org",
        "amazon.com",
        "google.com",
        "apple.com",
        "play.google.com",
        "apps.apple.com",
        "fiverr.com",
        "upwork.com",
        "g2.com",
        "capterra.com",
        "clutch.co",
        "trustpilot.com",
        "stackoverflow.com",
    ];
    IGNORED
        .iter()
        .any(|bad| base == *bad || base.ends_with(&format!(".{bad}")))
}

fn extract_business_url_from_text(text: &str) -> Option<(String, String)> {
    for cap in url_regex().captures_iter(text) {
        let host = cap.get(1)?.as_str().to_ascii_lowercase();
        let clean_host = host.strip_prefix("www.").unwrap_or(&host).to_string();
        if clean_host.len() < 4 || is_ignored_community_host(&clean_host) {
            continue;
        }
        return Some((clean_host.clone(), format!("https://{clean_host}")));
    }
    None
}

fn company_name_from_domain(domain: &str) -> String {
    let root = domain.split('.').next().unwrap_or(domain);
    root.split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

async fn serper_search_raw(api_key: &str, query: &str, limit: usize) -> DomainResult<Vec<Value>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| DomainError::Provider(format!("http client init failed: {e}")))?;
    let resp = client
        .post("https://google.serper.dev/search")
        .header("X-API-KEY", api_key)
        .json(&json!({ "q": query, "num": limit.clamp(1, 10) }))
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("serper community search failed: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        let body_txt = resp.text().await.unwrap_or_default();
        return Err(DomainError::Provider(format!(
            "serper community search HTTP {status}: {}",
            &body_txt[..body_txt.len().min(160)]
        )));
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("serper community json error: {e}")))?;
    Ok(body["organic"].as_array().cloned().unwrap_or_default())
}

/// Parses public Reddit listing JSON (`data.children[].data`) into real business leads
/// carrying the original Reddit thread URL and buying-intent quote.
pub fn parse_reddit_listing(payload: &Value, topic: &str) -> Vec<DiscoveredCompany> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let Some(children) = payload["data"]["children"].as_array() else {
        return out;
    };
    for child in children {
        let data = &child["data"];
        let title = data["title"].as_str().unwrap_or("").trim();
        let selftext = data["selftext"].as_str().unwrap_or("").trim();
        let ext_url = data["url"].as_str().unwrap_or("").trim();
        let permalink = data["permalink"].as_str().unwrap_or("").trim();
        let subreddit = data["subreddit"].as_str().unwrap_or("reddit");
        let combined = format!("{ext_url} {title} {selftext}");
        let Some((dom, website)) = extract_business_url_from_text(&combined) else {
            continue;
        };
        if !seen.insert(dom.clone()) {
            continue;
        }
        let thread_url = if permalink.starts_with('/') {
            format!("https://www.reddit.com{permalink}")
        } else {
            ext_url.to_string()
        };
        let snippet: String = if !selftext.is_empty() {
            selftext.chars().take(240).collect()
        } else {
            title.chars().take(240).collect()
        };
        out.push(DiscoveredCompany {
            name: company_name_from_domain(&dom),
            website: Some(website),
            description: Some(format!("Reddit r/{subreddit} intent lead: {title} — {snippet}")),
            industry: Some(topic.to_string()),
            country: None,
            city: None,
            employee_range: None,
            source_url: Some(thread_url.clone()),
            source_type: "reddit_intent".into(),
            evidence_json: Some(
                json!({
                    "platform": "reddit",
                    "subreddit": subreddit,
                    "thread_url": thread_url,
                    "title": title,
                    "author": data["author"].as_str().unwrap_or(""),
                })
                .to_string(),
            ),
        });
    }
    out
}

/// Parses Serper organic search items from Reddit / Quora / Indie Hackers / Product Hunt
/// extracting cited real business domains while keeping thread URL & intent snippet.
pub fn parse_serper_community_items(
    items: &[Value],
    source_type: &str,
    platform_label: &str,
    topic: &str,
) -> Vec<DiscoveredCompany> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for it in items {
        let title = it["title"].as_str().unwrap_or("").trim();
        let link = it["link"].as_str().unwrap_or("").trim();
        let snippet = it["snippet"].as_str().unwrap_or("").trim();
        let combined = format!("{link} {title} {snippet}");
        let Some((dom, website)) = extract_business_url_from_text(&combined) else {
            continue;
        };
        if !seen.insert(dom.clone()) {
            continue;
        }
        out.push(DiscoveredCompany {
            name: company_name_from_domain(&dom),
            website: Some(website),
            description: Some(format!("{platform_label} intent lead: {title} — {snippet}")),
            industry: Some(topic.to_string()),
            country: None,
            city: None,
            employee_range: None,
            source_url: if link.is_empty() {
                None
            } else {
                Some(link.to_string())
            },
            source_type: source_type.to_string(),
            evidence_json: Some(
                json!({
                    "platform": platform_label,
                    "thread_url": link,
                    "title": title,
                    "snippet": snippet,
                })
                .to_string(),
            ),
        });
    }
    out
}

/// Discovers high-intent business leads from Reddit (public subreddits like r/entrepreneur,
/// r/smallbusiness, r/startups, r/SaaS, r/automation, r/ecommerce).
/// Uses Serper Google Search when configured (avoids Reddit HTTP 429), falling back to
/// Reddit's public JSON search endpoint with a polite delay and User-Agent.
pub async fn discover_reddit_intent(
    query: &str,
    serper_api_key: Option<&str>,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let topic = if query.trim().is_empty() {
        "AI automation"
    } else {
        query.trim()
    };

    if let Some(key) = serper_api_key.filter(|s| !s.trim().is_empty()) {
        let subs = [
            "r/startups",
            "r/entrepreneur",
            "r/smallbusiness",
            "r/SaaS",
            "r/automation",
            "r/ecommerce",
        ];
        let sub_idx = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as usize)
            .unwrap_or(0)
            % subs.len();
        let q = format!("site:reddit.com/{} \"looking for\" {topic}", subs[sub_idx]);
        if let Ok(items) = serper_search_raw(key, &q, limit.clamp(5, 10)).await {
            let parsed = parse_serper_community_items(&items, "reddit_intent", "Reddit", topic);
            if !parsed.is_empty() {
                return Ok(parsed);
            }
        }
    }

    // Polite zero-key fallback: Reddit public subreddit JSON search
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(18))
        .user_agent("macOS:com.srj101.ai-sales-os:v0.1 (local lead discovery)")
        .build()
        .map_err(|e| DomainError::Provider(format!("http client init failed: {e}")))?;
    let resp = client
        .get("https://www.reddit.com/r/entrepreneur+smallbusiness+startups+SaaS+automation+ecommerce+forhire/search.json")
        .query(&[
            ("q", topic),
            ("restrict_sr", "1"),
            ("sort", "new"),
            ("t", "month"),
            ("limit", &limit.clamp(5, 25).to_string()),
        ])
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("reddit search failed: {e}")))?;
    let status = resp.status();
    if status.as_u16() == 429 || status.as_u16() == 403 {
        return Err(DomainError::Provider(format!(
            "reddit rate-limited (HTTP {status}); backing off or add Serper key in Settings"
        )));
    }
    if !status.is_success() {
        return Err(DomainError::Provider(format!("reddit HTTP {status}")));
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("reddit json error: {e}")))?;
    Ok(parse_reddit_listing(&body, topic))
}

/// Discovers high-intent leads from Quora & major business/tech forums via permitted Serper search.
pub async fn discover_quora_forums_intent(
    query: &str,
    serper_api_key: Option<&str>,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let key = serper_api_key
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            DomainError::Validation(
                "Quora & forums intent discovery requires a Serper API key in Settings".into(),
            )
        })?;
    let topic = if query.trim().is_empty() {
        "AI automation software"
    } else {
        query.trim()
    };
    // Free-tier Serper disallows parenthesized (site:a OR site:b) — rotate clean single-site queries.
    let sites = [
        "site:quora.com",
        "site:indiehackers.com",
        "site:stackoverflow.com",
    ];
    let idx = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as usize)
        .unwrap_or(0)
        % sites.len();
    let q = format!("{} recommend \"{topic}\"", sites[idx]);
    let items = serper_search_raw(key, &q, limit.clamp(5, 10)).await?;
    Ok(parse_serper_community_items(
        &items,
        "quora_forums",
        "Quora/Forums",
        topic,
    ))
}

/// Discovers growing startups & B2B companies from Indie Hackers, Product Hunt, Y Combinator
/// and Clutch public listings via permitted Serper search.
pub async fn discover_indiehackers_ph(
    query: &str,
    serper_api_key: Option<&str>,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let key = serper_api_key
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            DomainError::Validation(
                "Indie Hackers / Product Hunt discovery requires a Serper API key in Settings"
                    .into(),
            )
        })?;
    let topic = if query.trim().is_empty() {
        "B2B SaaS automation"
    } else {
        query.trim()
    };
    let sites = [
        "site:indiehackers.com/product",
        "site:producthunt.com/products",
        "site:ycombinator.com/companies",
    ];
    let idx = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as usize)
        .unwrap_or(0)
        % sites.len();
    let q = format!("{} {topic}", sites[idx]);
    let items = serper_search_raw(key, &q, limit.clamp(5, 10)).await?;
    Ok(parse_serper_community_items(
        &items,
        "indiehackers_ph",
        "StartupDirectory",
        topic,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reddit_posts_and_filters_social_hosts() {
        let payload = json!({
            "data": {
                "children": [
                    {
                        "data": {
                            "title": "Looking to automate ops at our startup",
                            "selftext": "We run https://acmeops.io and need help building AI agents. Demo video at https://youtube.com/watch?v=123",
                            "url": "https://www.reddit.com/r/startups/comments/abc",
                            "permalink": "/r/startups/comments/abc",
                            "subreddit": "startups",
                            "author": "founder_xyz"
                        }
                    },
                    {
                        "data": {
                            "title": "No company link here",
                            "selftext": "Check https://linktr.ee/someone and https://imgur.com/abc",
                            "url": "https://www.reddit.com/r/SaaS/comments/def",
                            "permalink": "/r/SaaS/comments/def",
                            "subreddit": "SaaS",
                            "author": "anon"
                        }
                    }
                ]
            }
        });
        let found = parse_reddit_listing(&payload, "AI agents");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].website.as_deref(), Some("https://acmeops.io"));
        assert_eq!(found[0].source_type, "reddit_intent");
        assert!(found[0].description.as_deref().unwrap_or("").contains("r/startups"));
    }

    #[test]
    fn parses_serper_quora_and_indiehackers_business_links() {
        let items = vec![
            json!({
                "title": "What AI automation tools do SaaS startups recommend? - Quora",
                "link": "https://www.quora.com/What-AI-tools",
                "snippet": "We tried https://flowstack.co for onboarding automation and loved it."
            }),
            json!({
                "title": "FlowStack on Product Hunt",
                "link": "https://www.producthunt.com/products/flowstack",
                "snippet": "See https://www.reddit.com/r/saas for discussion"
            }),
        ];
        let parsed = parse_serper_community_items(&items, "quora_forums", "Quora/Forums", "AI");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].website.as_deref(), Some("https://flowstack.co"));
    }
}
