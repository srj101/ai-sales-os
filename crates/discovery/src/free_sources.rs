use crate::markets::MarketLocation;
use domain::{DiscoveredCompany, DomainError, DomainResult};
use regex::Regex;
use std::sync::OnceLock;
use std::time::Duration;

fn polite_client() -> DomainResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("AISalesOS/0.1.2 (+https://github.com/srj101/ai-sales-os)")
        .build()
        .map_err(|e| DomainError::Provider(format!("http client init failed: {e}")))
}

/// 100% FREE, zero-key OpenStreetMap Overpass API discovery for real commercial/B2B/tech businesses
/// with websites anywhere in the world, with mirror failover.
pub async fn discover_osm_overpass(
    market: &MarketLocation,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let radius_m = 15_000;
    let max_n = limit.clamp(1, 35);
    let query = format!(
        r#"[out:json][timeout:18];(
  node["office"~"it|software|company|consulting|marketing|advertising|financial|accountant|architect|insurance|estate_agent|logistics|lawyer|tax_advisor|telecommunication"]["name"]["website"](around:{radius_m},{lat},{lon});
  way["office"~"it|software|company|consulting|marketing|advertising|financial|accountant|architect|insurance|estate_agent|logistics|lawyer|tax_advisor|telecommunication"]["name"]["website"](around:{radius_m},{lat},{lon});
);out center tags {max_n};"#,
        lat = market.lat,
        lon = market.lon,
    );
    let client = polite_client()?;
    let endpoints = [
        "https://overpass-api.de/api/interpreter",
        "https://overpass.kumi.systems/api/interpreter",
    ];
    let mut last_err = String::new();
    for endpoint in endpoints {
        // Polite delay between Overpass API requests to prevent 429 throttling.
        tokio::time::sleep(Duration::from_millis(1200)).await;
        match client.post(endpoint).body(query.clone()).send().await {
            Ok(resp) if resp.status().as_u16() == 429 || resp.status().as_u16() == 403 => {
                last_err = format!("{endpoint} HTTP {} (backing off)", resp.status());
                break;
            }
            Ok(resp) if resp.status().is_success() => {
                if let Ok(body) = resp.json::<serde_json::Value>().await {
                    return Ok(parse_osm_elements(&body["elements"], market));
                }
                last_err = format!("{endpoint} invalid JSON");
            }
            Ok(resp) => last_err = format!("{endpoint} HTTP {}", resp.status()),
            Err(e) => last_err = format!("{endpoint} failed: {e}"),
        }
    }
    Err(DomainError::Provider(format!("overpass mirrors failed: {last_err}")))
}

pub fn parse_osm_elements(elements: &serde_json::Value, market: &MarketLocation) -> Vec<DiscoveredCompany> {
    elements
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|el| {
            let tags = el.get("tags")?;
            let name = tags.get("name")?.as_str()?.trim().to_string();
            let website = tags
                .get("website")
                .or_else(|| tags.get("contact:website"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string());
            let website = website?;
            let industry = tags
                .get("office")
                .or_else(|| tags.get("industry"))
                .and_then(|v| v.as_str())
                .map(|s| s.replace('_', " "));
            let description = tags
                .get("description")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| {
                    Some(format!(
                        "{} business located in {}",
                        industry.as_deref().unwrap_or("Commercial"),
                        market.display_label()
                    ))
                });
            Some(DiscoveredCompany {
                name,
                website: Some(website.clone()),
                description,
                industry,
                country: Some(market.country.clone()),
                city: Some(market.city.clone()),
                employee_range: None,
                source_url: Some(website),
                source_type: "osm_overpass".into(),
                evidence_json: Some(tags.to_string()),
            })
        })
        .collect()
}

/// 100% FREE, zero-key Hacker News Algolia Search API for startups actively building/launching/hiring.
pub async fn discover_hn_algolia(
    query: &str,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let client = polite_client()?;
    let resp = client
        .get("https://hn.algolia.com/api/v1/search_by_date")
        .query(&[
            ("query", format!("Show HN {query}").as_str()),
            ("tags", "story"),
            ("hitsPerPage", &limit.clamp(1, 30).to_string()),
        ])
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("hn algolia failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(DomainError::Provider(format!("hn algolia HTTP {}", resp.status())));
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("hn algolia json error: {e}")))?;
    Ok(parse_hn_hits(&body["hits"], query))
}

pub fn parse_hn_hits(hits: &serde_json::Value, industry: &str) -> Vec<DiscoveredCompany> {
    static RE_SHOW: OnceLock<Regex> = OnceLock::new();
    let re = RE_SHOW.get_or_init(|| Regex::new(r"(?i)^show\s+hn:\s*").unwrap());
    hits.as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|h| {
            let url = h["url"].as_str()?.trim().to_string();
            if url.is_empty() {
                return None;
            }
            let raw_title = h["title"].as_str()?.trim();
            let stripped = re.replace(raw_title, "");
            let name = stripped
                .split(['–', '—', '-', ':', '|'])
                .next()
                .unwrap_or(&stripped)
                .trim()
                .to_string();
            if name.len() < 2 {
                return None;
            }
            Some(DiscoveredCompany {
                name,
                website: Some(url.clone()),
                description: Some(raw_title.to_string()),
                industry: Some(industry.to_string()),
                country: None,
                city: None,
                employee_range: None,
                source_url: Some(format!(
                    "https://news.ycombinator.com/item?id={}",
                    h["objectID"].as_str().unwrap_or("")
                )),
                source_type: "hn_algolia".into(),
                evidence_json: Some(serde_json::json!({ "points": h["points"], "created_at": h["created_at"] }).to_string()),
            })
        })
        .collect()
}

fn wikidata_country_qid(country_code: &str) -> &'static str {
    match country_code.trim().to_ascii_uppercase().as_str() {
        "US" | "UNITED STATES" => "Q30",
        "UK" | "GB" | "UNITED KINGDOM" => "Q145",
        "DE" | "GERMANY" => "Q183",
        "FR" | "FRANCE" => "Q142",
        "NL" | "NETHERLANDS" => "Q55",
        "CA" | "CANADA" => "Q16",
        "AU" | "AUSTRALIA" => "Q408",
        "NZ" | "NEW ZEALAND" => "Q664",
        "SG" | "SINGAPORE" => "Q334",
        "JP" | "JAPAN" => "Q17",
        "KR" | "SOUTH KOREA" => "Q884",
        "IN" | "INDIA" => "Q668",
        "AE" | "UNITED ARAB EMIRATES" => "Q878",
        "SA" | "SAUDI ARABIA" => "Q851",
        "QA" | "QATAR" => "Q846",
        "SE" | "SWEDEN" => "Q34",
        "NO" | "NORWAY" => "Q20",
        "DK" | "DENMARK" => "Q35",
        "FI" | "FINLAND" => "Q33",
        "CH" | "SWITZERLAND" => "Q39",
        "ES" | "SPAIN" => "Q29",
        "IT" | "ITALY" => "Q38",
        "PL" | "POLAND" => "Q36",
        "PT" | "PORTUGAL" => "Q45",
        "IE" | "IRELAND" => "Q27",
        "BE" | "BELGIUM" => "Q31",
        "AT" | "AUSTRIA" => "Q40",
        "MY" | "MALAYSIA" => "Q833",
        "ID" | "INDONESIA" => "Q252",
        "TH" | "THAILAND" => "Q869",
        "BD" | "BANGLADESH" => "Q902",
        "BR" | "BRAZIL" => "Q155",
        "MX" | "MEXICO" => "Q96",
        "AR" | "ARGENTINA" => "Q414",
        "CO" | "COLOMBIA" => "Q739",
        "CL" | "CHILE" => "Q298",
        _ => "Q30",
    }
}

/// 100% FREE, zero-key Wikidata SPARQL API using indexed country Q-IDs for sub-second responses.
pub async fn discover_wikidata_companies(
    country_code_or_label: &str,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let qid = wikidata_country_qid(country_code_or_label);
    let max_n = limit.clamp(1, 35);
    let sparql = format!(
        r#"SELECT DISTINCT ?companyLabel ?website WHERE {{
  ?company wdt:P31 wd:Q1058914;
           wdt:P17 wd:{qid};
           wdt:P856 ?website.
  SERVICE wikibase:label {{ bd:serviceParam wikibase:language "en". }}
}} LIMIT {max_n}"#
    );
    let client = polite_client()?;
    let resp = client
        .get("https://query.wikidata.org/sparql")
        .header("Accept", "application/sparql-results+json")
        .query(&[("query", sparql.as_str())])
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("wikidata sparql failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(DomainError::Provider(format!("wikidata HTTP {}", resp.status())));
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("wikidata json error: {e}")))?;
    Ok(parse_wikidata_bindings(&body["results"]["bindings"], country_code_or_label))
}

pub fn parse_wikidata_bindings(bindings: &serde_json::Value, fallback_country: &str) -> Vec<DiscoveredCompany> {
    bindings
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|b| {
            let name = b["companyLabel"]["value"].as_str()?.trim().to_string();
            let website = b["website"]["value"].as_str()?.trim().to_string();
            let country = b["countryLabel"]["value"]
                .as_str()
                .unwrap_or(fallback_country)
                .to_string();
            if name.starts_with('Q') && name[1..].chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            Some(DiscoveredCompany {
                name,
                website: Some(website.clone()),
                description: Some(format!("Software company registered in {country} (Wikidata).")),
                industry: Some("Software".into()),
                country: Some(country),
                city: None,
                employee_range: None,
                source_url: Some("https://www.wikidata.org".into()),
                source_type: "wikidata_companies".into(),
                evidence_json: Some(b.to_string()),
            })
        })
        .collect()
}

/// FREE public GitHub API organization search (optional Keychain token raises rate limits).
pub async fn discover_github_orgs(
    topic: &str,
    location: Option<&str>,
    token: Option<&str>,
    limit: usize,
) -> DomainResult<Vec<DiscoveredCompany>> {
    let q = match location {
        Some(loc) if !loc.is_empty() => format!("type:org {topic} location:{loc}"),
        _ => format!("type:org {topic}"),
    };
    let client = polite_client()?;
    let mut req = client
        .get("https://api.github.com/search/users")
        .header("Accept", "application/vnd.github+json")
        .query(&[("q", q.as_str()), ("per_page", &limit.clamp(1, 15).to_string())]);
    if let Some(tok) = token {
        if !tok.trim().is_empty() {
            req = req.bearer_auth(tok);
        }
    }
    let resp = req
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("github search failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(DomainError::Provider(format!("github API HTTP {}", resp.status())));
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("github json error: {e}")))?;
    let items = body["items"].as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    for item in items.into_iter().take(limit.min(6)) {
        // Space GitHub org detail calls politely to stay well below unauthenticated rate limits.
        tokio::time::sleep(Duration::from_millis(1200)).await;
        let Some(login) = item["login"].as_str() else { continue };
        let mut org_req = client
            .get(format!("https://api.github.com/orgs/{login}"))
            .header("Accept", "application/vnd.github+json");
        if let Some(tok) = token {
            if !tok.trim().is_empty() {
                org_req = org_req.bearer_auth(tok);
            }
        }
        let Ok(org_resp) = org_req.send().await else { continue };
        if org_resp.status().as_u16() == 403 || org_resp.status().as_u16() == 429 {
            // Stop immediately if GitHub signals rate limit / abuse detection.
            break;
        }
        if !org_resp.status().is_success() {
            continue;
        }
        let Ok(org) = org_resp.json::<serde_json::Value>().await else { continue };
        let Some(blog) = org["blog"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let website = if blog.starts_with("http") {
            blog.to_string()
        } else {
            format!("https://{blog}")
        };
        out.push(DiscoveredCompany {
            name: org["name"].as_str().unwrap_or(login).to_string(),
            website: Some(website),
            description: org["description"].as_str().map(str::to_string),
            industry: Some(topic.to_string()),
            country: org["location"].as_str().map(str::to_string),
            city: None,
            employee_range: None,
            source_url: Some(format!("https://github.com/{login}")),
            source_type: "github_orgs".into(),
            evidence_json: Some(serde_json::json!({ "public_repos": org["public_repos"], "followers": org["followers"] }).to_string()),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_osm_hn_and_wikidata_payloads() {
        let market = MarketLocation {
            region: "europe".into(),
            country: "DE".into(),
            state_or_province: "Berlin".into(),
            city: "Berlin".into(),
            lat: 52.52,
            lon: 13.405,
        };
        let osm = serde_json::json!([
            { "tags": { "name": "SpreeTech GmbH", "website": "https://spreetech.example", "office": "it" } }
        ]);
        assert_eq!(parse_osm_elements(&osm, &market).len(), 1);

        let hn = serde_json::json!([
            { "objectID": "1", "title": "Show HN: FlowPilot – AI workflow automation", "url": "https://flowpilot.example", "points": 42 }
        ]);
        let parsed_hn = parse_hn_hits(&hn, "AI");
        assert_eq!(parsed_hn[0].name, "FlowPilot");

        let wd = serde_json::json!([
            { "companyLabel": { "value": "NordicCloud" }, "website": { "value": "https://nordiccloud.example" }, "countryLabel": { "value": "Sweden" } }
        ]);
        assert_eq!(parse_wikidata_bindings(&wd, "Sweden").len(), 1);
    }
}
