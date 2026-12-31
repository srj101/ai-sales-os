use domain::{DiscoveredCompany, DomainError, DomainResult};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn url_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"https?://([a-zA-Z0-9.-]+\.[a-zA-Z]{2,})(/[^\s)"'<>]*)?"#)
            .expect("valid url regex")
    })
}

fn rotate_idx(len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as usize)
        .unwrap_or(0)
        % len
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
        "stackexchange.com",
        "lemmy.world",
        "bookface-images.s3.amazonaws.com",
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
        .timeout(Duration::from_secs(12))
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

/// Parses public Reddit listing JSON (`data.children[].data`) into real business leads.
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

/// Parses Serper organic search items into real business domains.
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

/// Parses YC OSS public JSON (`https://yc-oss.github.io/api/companies/all.json`)
/// into active funded B2B startups matching the rotated industry topic.
pub fn parse_yc_companies_json(items: &[Value], topic: &str, offset: usize, limit: usize) -> Vec<DiscoveredCompany> {
    let needle = topic.trim().to_ascii_lowercase();
    let mut matches: Vec<&Value> = items
        .iter()
        .filter(|c| {
            if c["status"].as_str() != Some("Active") {
                return false;
            }
            let web = c["website"].as_str().unwrap_or("").trim();
            if !web.starts_with("http") {
                return false;
            }
            if needle.is_empty() {
                return true;
            }
            let hay = format!(
                "{} {} {} {}",
                c["name"].as_str().unwrap_or(""),
                c["one_liner"].as_str().unwrap_or(""),
                c["industry"].as_str().unwrap_or(""),
                c["long_description"].as_str().unwrap_or(""),
            )
            .to_ascii_lowercase();
            needle.split_whitespace().any(|w| w.len() >= 3 && hay.contains(w))
        })
        .collect();
    if matches.is_empty() {
        matches = items
            .iter()
            .filter(|c| {
                c["status"].as_str() == Some("Active")
                    && c["website"].as_str().unwrap_or("").starts_with("http")
            })
            .collect();
    }
    if matches.is_empty() {
        return Vec::new();
    }
    let start = offset % matches.len();
    let mut out = Vec::new();
    for i in 0..limit.min(matches.len()) {
        let c = matches[(start + i) % matches.len()];
        let name = c["name"].as_str().unwrap_or("").trim();
        let website = c["website"].as_str().unwrap_or("").trim();
        if name.is_empty() || website.is_empty() {
            continue;
        }
        let team_size = c["team_size"].as_u64().map(|n| n.to_string());
        let batch = c["batch"].as_str().unwrap_or("");
        let slug = c["slug"].as_str().unwrap_or("");
        let loc = c["all_locations"].as_str().map(str::to_string);
        let one_liner = c["one_liner"].as_str().unwrap_or("");
        out.push(DiscoveredCompany {
            name: name.to_string(),
            website: Some(website.to_string()),
            description: Some(format!("YC {batch} startup: {one_liner}")),
            industry: c["industry"].as_str().map(str::to_string).or_else(|| Some(topic.to_string())),
            country: loc.as_deref().and_then(|l| l.split(',').next_back()).map(|s| s.trim().to_string()),
            city: loc.as_deref().and_then(|l| l.split(',').next()).map(|s| s.trim().to_string()),
            employee_range: team_size,
            source_url: Some(format!("https://www.ycombinator.com/companies/{slug}")),
            source_type: "indiehackers_ph".into(),
            evidence_json: Some(
                json!({
                    "platform": "ycombinator",
                    "batch": batch,
                    "one_liner": one_liner,
                    "website": website,
                })
                .to_string(),
            ),
        });
    }
    out
}

/// Parses Lemmy public API search response (`posts[].post`).
pub fn parse_lemmy_posts(payload: &Value, source_type: &str, topic: &str) -> Vec<DiscoveredCompany> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let Some(posts) = payload["posts"].as_array() else {
        return out;
    };
    for entry in posts {
        let p = &entry["post"];
        let title = p["name"].as_str().unwrap_or("").trim();
        let body = p["body"].as_str().unwrap_or("").trim();
        let ext_url = p["url"].as_str().unwrap_or("").trim();
        let ap_id = p["ap_id"].as_str().unwrap_or("").trim();
        let combined = format!("{ext_url} {title} {body}");
        let Some((dom, website)) = extract_business_url_from_text(&combined) else {
            continue;
        };
        if !seen.insert(dom.clone()) {
            continue;
        }
        let snippet: String = if !body.is_empty() {
            body.chars().take(240).collect()
        } else {
            title.chars().take(240).collect()
        };
        out.push(DiscoveredCompany {
            name: company_name_from_domain(&dom),
            website: Some(website),
            description: Some(format!("Lemmy community intent lead: {title} — {snippet}")),
            industry: Some(topic.to_string()),
            country: None,
            city: None,
            employee_range: None,
            source_url: if ap_id.is_empty() { None } else { Some(ap_id.to_string()) },
            source_type: source_type.to_string(),
            evidence_json: Some(
                json!({ "platform": "lemmy", "thread_url": ap_id, "title": title }).to_string(),
            ),
        });
    }
    out
}

/// Parses official StackExchange API response (`items[]`) for real cited business tools/domains.
pub fn parse_stackexchange_items(payload: &Value, source_type: &str, topic: &str) -> Vec<DiscoveredCompany> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let Some(items) = payload["items"].as_array() else {
        return out;
    };
    for it in items {
        let title = it["title"].as_str().unwrap_or("").trim();
        let link = it["link"].as_str().unwrap_or("").trim();
        let body = it["body"].as_str().unwrap_or("").trim();
        let combined = format!("{title} {body}");
        let Some((dom, website)) = extract_business_url_from_text(&combined) else {
            continue;
        };
        if !seen.insert(dom.clone()) {
            continue;
        }
        out.push(DiscoveredCompany {
            name: company_name_from_domain(&dom),
            website: Some(website),
            description: Some(format!("StackExchange intent lead: {title}")),
            industry: Some(topic.to_string()),
            country: None,
            city: None,
            employee_range: None,
            source_url: if link.is_empty() { None } else { Some(link.to_string()) },
            source_type: source_type.to_string(),
            evidence_json: Some(
                json!({ "platform": "stackexchange", "thread_url": link, "title": title }).to_string(),
            ),
        });
    }
    out
}

async fn fetch_hn_ask_intent(topic: &str, source_type: &str, limit: usize) -> Vec<DiscoveredCompany> {
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(12)).build() {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let resp = match client
        .get("https://hn.algolia.com/api/v1/search_by_date")
        .query(&[
            ("tags", "ask_hn"),
            ("query", topic),
            ("hitsPerPage", &limit.clamp(5, 25).to_string()),
        ])
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        _ => return Vec::new(),
    };
    let body: Value = resp.json().await.unwrap_or_default();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for h in body["hits"].as_array().cloned().unwrap_or_default() {
        let title = h["title"].as_str().unwrap_or("").trim();
        let story = h["story_text"].as_str().unwrap_or("").trim();
        let url_field = h["url"].as_str().unwrap_or("").trim();
        let id = h["objectID"].as_str().unwrap_or("");
        let combined = format!("{url_field} {title} {story}");
        let Some((dom, website)) = extract_business_url_from_text(&combined) else {
            continue;
        };
        if !seen.insert(dom.clone()) {
            continue;
        }
        let thread_url = format!("https://news.ycombinator.com/item?id={id}");
        out.push(DiscoveredCompany {
            name: company_name_from_domain(&dom),
            website: Some(website),
            description: Some(format!("Ask HN intent lead: {title}")),
            industry: Some(topic.to_string()),
            country: None,
            city: None,
            employee_range: None,
            source_url: Some(thread_url.clone()),
            source_type: source_type.to_string(),
            evidence_json: Some(
                json!({ "platform": "hacker_news_ask", "thread_url": thread_url, "title": title }).to_string(),
            ),
        });
    }
    out
}

async fn fetch_lemmy_intent(topic: &str, source_type: &str, limit: usize) -> Vec<DiscoveredCompany> {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("ai-sales-os/0.1 (public API discovery)")
        .build()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let resp = match client
        .get("https://lemmy.world/api/v3/search")
        .query(&[
            ("q", topic),
            ("type_", "Posts"),
            ("sort", "New"),
            ("limit", &limit.clamp(5, 25).to_string()),
        ])
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        _ => return Vec::new(),
    };
    let body: Value = resp.json().await.unwrap_or_default();
    parse_lemmy_posts(&body, source_type, topic)
}

/// Discovers community buying-intent leads without requiring paid API credits:
/// 1) Serper Google Search (only when configured AND funded)
/// 2) Best-effort Reddit public JSON (gracefully skipped on HTTP 403 / timeout — no dead-letter spam!)
/// 3) Zero-key public fallbacks: Lemmy API (`lemmy.world`) + HN Algolia `ask_hn` buyer-intent posts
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
        let q = format!("site:reddit.com/{} \"looking for\" {topic}", subs[rotate_idx(subs.len())]);
        if let Ok(items) = serper_search_raw(key, &q, limit.clamp(5, 10)).await {
            let parsed = parse_serper_community_items(&items, "reddit_intent", "Reddit", topic);
            if !parsed.is_empty() {
                return Ok(parsed);
            }
        }
    }

    // Best-effort direct Reddit JSON (never fails into dead_letter when ISP/Reddit blocks anonymous JSON).
    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("macOS:com.srj101.ai-sales-os:v0.1 (local lead discovery)")
        .build()
    {
        if let Ok(resp) = client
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
        {
            if resp.status().is_success() {
                if let Ok(body) = resp.json::<Value>().await {
                    let parsed = parse_reddit_listing(&body, topic);
                    if !parsed.is_empty() {
                        return Ok(parsed);
                    }
                }
            }
        }
    }

    // Clean zero-key public fallbacks (no proxies, no 403s, no dead-letter noise).
    let mut results = fetch_lemmy_intent(topic, "reddit_intent", limit).await;
    if results.len() < limit {
        results.extend(fetch_hn_ask_intent(topic, "reddit_intent", limit).await);
    }
    Ok(results)
}

/// Discovers forum/Q&A buying-intent leads ZERO-KEY FIRST:
/// 1) Official StackExchange API (`softwarerecs`, `pm`, `founders`, `stackoverflow`)
/// 2) HN Algolia `ask_hn` buyer-intent posts
/// 3) Serper `site:quora.com` when a funded Serper key is available
pub async fn discover_quora_forums_intent(
    query: &str,
    serper_api_key: Option<&str>,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let topic = if query.trim().is_empty() {
        "automation"
    } else {
        query.trim()
    };

    if let Some(key) = serper_api_key.filter(|s| !s.trim().is_empty()) {
        let q = format!("site:quora.com recommend \"{topic}\"");
        if let Ok(items) = serper_search_raw(key, &q, limit.clamp(5, 10)).await {
            let parsed = parse_serper_community_items(&items, "quora_forums", "Quora/Forums", topic);
            if !parsed.is_empty() {
                return Ok(parsed);
            }
        }
    }

    let mut out = Vec::new();
    let sites = ["softwarerecs", "pm", "founders", "stackoverflow"];
    let site = sites[rotate_idx(sites.len())];
    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("ai-sales-os/0.1 (official StackExchange API)")
        .build()
    {
        if let Ok(resp) = client
            .get("https://api.stackexchange.com/2.3/search/advanced")
            .query(&[
                ("order", "desc"),
                ("sort", "creation"),
                ("q", topic),
                ("site", site),
                ("filter", "withbody"),
                ("pagesize", &limit.clamp(5, 20).to_string()),
            ])
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(body) = resp.json::<Value>().await {
                    out.extend(parse_stackexchange_items(&body, "quora_forums", topic));
                }
            }
        }
    }
    if out.len() < limit {
        out.extend(fetch_hn_ask_intent(topic, "quora_forums", limit).await);
    }
    Ok(out)
}

/// Discovers active funded startups ZERO-KEY FIRST:
/// 1) Official public YC OSS directory (`https://yc-oss.github.io/api/companies/all.json` — 4,359 active startups!)
/// 2) Falls back to Serper only if configured AND funded.
pub async fn discover_indiehackers_ph(
    query: &str,
    serper_api_key: Option<&str>,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let topic = if query.trim().is_empty() {
        "automation"
    } else {
        query.trim()
    };

    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("ai-sales-os/0.1 (public YC OSS directory)")
        .build()
    {
        if let Ok(resp) = client
            .get("https://yc-oss.github.io/api/companies/all.json")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(items) = resp.json::<Vec<Value>>().await {
                    let parsed = parse_yc_companies_json(&items, topic, rotate_idx(1000) * limit, limit.clamp(5, 25));
                    if !parsed.is_empty() {
                        return Ok(parsed);
                    }
                }
            }
        }
    }

    // Optional funded Serper fallback (only when YC OSS unavailable)
    if let Some(key) = serper_api_key.filter(|s| !s.trim().is_empty()) {
        let sites = [
            "site:indiehackers.com/product",
            "site:producthunt.com/products",
            "site:ycombinator.com/companies",
        ];
        let q = format!("{} {topic}", sites[rotate_idx(sites.len())]);
        if let Ok(items) = serper_search_raw(key, &q, limit.clamp(5, 10)).await {
            return Ok(parse_serper_community_items(
                &items,
                "indiehackers_ph",
                "StartupDirectory",
                topic,
            ));
        }
    }
    Ok(Vec::new())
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

    #[test]
    fn parses_yc_active_startups_matching_topic() {
        let items = vec![
            json!({
                "name": "ShipFlow",
                "slug": "shipflow",
                "website": "https://shipflow.io",
                "one_liner": "Fintech payments automation for SMBs",
                "industry": "Fintech",
                "all_locations": "Austin, TX, USA",
                "team_size": 18,
                "batch": "W24",
                "status": "Active"
            }),
            json!({
                "name": "DeadCo",
                "slug": "deadco",
                "website": "https://dead.io",
                "one_liner": "Old fintech tool",
                "status": "Inactive"
            }),
        ];
        let res = parse_yc_companies_json(&items, "fintech", 0, 10);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].name, "ShipFlow");
        assert_eq!(res[0].website.as_deref(), Some("https://shipflow.io"));
        assert_eq!(res[0].city.as_deref(), Some("Austin"));
    }

    #[test]
    fn parses_lemmy_and_stackexchange_business_domains() {
        let lemmy = json!({
            "posts": [{
                "post": {
                    "name": "Need automation help",
                    "body": "We use https://brightops.ai for workflows",
                    "ap_id": "https://lemmy.world/post/123"
                }
            }]
        });
        assert_eq!(parse_lemmy_posts(&lemmy, "reddit_intent", "ai").len(), 1);

        let se = json!({
            "items": [{
                "title": "Best automation tool?",
                "link": "https://softwarerecs.stackexchange.com/q/1",
                "body": "<p>Try <a href=\"https://opspilot.co\">OpsPilot</a></p>"
            }]
        });
        assert_eq!(parse_stackexchange_items(&se, "quora_forums", "ai").len(), 1);
    }
}
