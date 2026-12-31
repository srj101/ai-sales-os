pub mod community_sources;
pub mod free_sources;
pub mod markets;
pub mod quality;
pub mod search;
pub mod syntax_queries;

pub use community_sources::*;
pub use free_sources::*;
pub use markets::*;
pub use quality::*;
pub use search::*;
pub use syntax_queries::*;

use async_trait::async_trait;
use database::{CompanyRepo, Database};
use domain::{Company, DiscoveredCompany, DiscoveryProvider, DiscoveryRequest, DomainError, DomainResult};

pub struct DiscoveryService {
    company_repo: CompanyRepo,
}

impl DiscoveryService {
    pub fn new(db: Database) -> Self {
        Self {
            company_repo: CompanyRepo::new(db),
        }
    }

    /// Imports discovered records, deduplicating canonically by normalized domain or name.
    pub async fn ingest_batch(
        &self,
        records: &[DiscoveredCompany],
        source_id: Option<&str>,
    ) -> DomainResult<(Vec<Company>, usize, usize)> {
        let mut out = Vec::with_capacity(records.len());
        let mut created = 0usize;
        let mut deduplicated = 0usize;
        for rec in records {
            if rec.name.trim().is_empty() {
                continue;
            }
            let (company, is_new) = self.company_repo.upsert_discovered(rec, source_id).await?;
            if is_new {
                created += 1;
            } else {
                deduplicated += 1;
            }
            out.push(company);
        }
        Ok((out, created, deduplicated))
    }

    /// Quality-gated ingestion: scores every candidate against `policy`, rejects junk/social/spam
    /// domains before persistence, and stores the quality score on accepted companies.
    /// Returns `(accepted_companies, created, deduplicated, rejected_low_quality)`.
    pub async fn ingest_quality_batch(
        &self,
        records: &[DiscoveredCompany],
        source_id: Option<&str>,
        policy: &LeadQualityPolicy,
    ) -> DomainResult<(Vec<Company>, usize, usize, usize)> {
        let mut out = Vec::new();
        let mut created = 0usize;
        let mut deduplicated = 0usize;
        let mut rejected = 0usize;

        for rec in records {
            let qa = score_lead_quality(rec, policy);
            if !qa.accepted {
                rejected += 1;
                continue;
            }
            let (mut company, is_new) = self.company_repo.upsert_discovered(rec, source_id).await?;
            if company.lead_score < qa.score {
                let _ = self
                    .company_repo
                    .update_score(&company.id, qa.score, &company.source_status)
                    .await;
                company.lead_score = qa.score;
            }
            if is_new {
                created += 1;
            } else {
                deduplicated += 1;
            }
            out.push(company);
        }
        Ok((out, created, deduplicated, rejected))
    }

    /// Parses and imports a CSV string with headers: name,website,description,industry,country,city,employee_range.
    pub async fn import_csv(&self, csv_content: &str) -> DomainResult<(usize, usize)> {
        let mut reader = csv::ReaderBuilder::new()
            .flexible(true)
            .from_reader(csv_content.as_bytes());
        let headers = reader
            .headers()
            .map_err(|e| DomainError::Validation(format!("invalid csv header: {e}")))?
            .clone();

        let idx = |name: &str| {
            headers
                .iter()
                .position(|h| h.trim().eq_ignore_ascii_case(name))
        };
        let name_idx = idx("name")
            .ok_or_else(|| DomainError::Validation("csv missing required 'name' column".into()))?;

        let mut records = Vec::new();
        for row in reader.records() {
            let rec = row.map_err(|e| DomainError::Validation(format!("invalid csv row: {e}")))?;
            let get = |col: &str| {
                idx(col)
                    .and_then(|i| rec.get(i))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };
            let Some(name) = rec.get(name_idx).map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let raw_web = get("website").or_else(|| get("domain"));
            let website = raw_web.map(|w| {
                if w.starts_with("http://") || w.starts_with("https://") {
                    w
                } else {
                    format!("https://{w}")
                }
            });
            records.push(DiscoveredCompany {
                name: name.to_string(),
                source_url: website.clone(),
                website,
                description: get("description"),
                industry: get("industry"),
                country: get("country"),
                city: get("city"),
                employee_range: get("employee_range"),
                source_type: "csv_import".to_string(),
                evidence_json: None,
            });
        }
        let (_, created, dedup) = self.ingest_batch(&records, None).await?;
        Ok((created, dedup))
    }
}

/// Permitted Google Places API adapter stub (requires API key stored in Keychain).
pub struct GooglePlacesProvider {
    api_key: String,
    client: reqwest::Client,
}

impl GooglePlacesProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl DiscoveryProvider for GooglePlacesProvider {
    fn name(&self) -> &str {
        "google_places"
    }

    async fn discover(&self, request: DiscoveryRequest) -> DomainResult<Vec<DiscoveredCompany>> {
        if self.api_key.trim().is_empty() {
            return Err(DomainError::Validation("Google Places API key is not configured".into()));
        }
        let query = match request.location {
            Some(loc) => format!("{} in {}", request.query, loc),
            None => request.query,
        };
        let resp = self
            .client
            .post("https://places.googleapis.com/v1/places:searchText")
            .header("X-Goog-Api-Key", &self.api_key)
            .header(
                "X-Goog-FieldMask",
                "places.displayName,places.websiteUri,places.formattedAddress,places.primaryTypeDisplayName",
            )
            .json(&serde_json::json!({ "textQuery": query, "maxResultCount": request.limit.min(20) }))
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("google places request failed: {e}")))?;

        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| DomainError::Provider(format!("google places json error: {e}")))?;
        let places = body["places"].as_array().cloned().unwrap_or_default();
        Ok(places
            .into_iter()
            .filter_map(|p| {
                let name = p["displayName"]["text"].as_str()?.to_string();
                Some(DiscoveredCompany {
                    name,
                    website: p["websiteUri"].as_str().map(str::to_string),
                    description: None,
                    industry: p["primaryTypeDisplayName"]["text"].as_str().map(str::to_string),
                    country: None,
                    city: None,
                    employee_range: None,
                    source_url: p["websiteUri"].as_str().map(str::to_string),
                    source_type: "google_places".to_string(),
                    evidence_json: Some(p.to_string()),
                })
            })
            .collect())
    }
}

/// SSRF-safe public JSON business directory feed provider.
/// Accepts either a top-level JSON array or `{ "companies": [...] }` / `{ "items": [...] }`.
pub struct PublicJsonFeedProvider {
    feed_url: String,
    client: reqwest::Client,
}

impl PublicJsonFeedProvider {
    pub fn new(feed_url: impl Into<String>) -> Self {
        Self {
            feed_url: feed_url.into(),
            client: reqwest::Client::new(),
        }
    }
}

pub fn parse_directory_json(body: &serde_json::Value, source_url: &str, limit: usize) -> Vec<DiscoveredCompany> {
    let arr = body
        .as_array()
        .or_else(|| body["companies"].as_array())
        .or_else(|| body["items"].as_array())
        .cloned()
        .unwrap_or_default();
    arr.into_iter()
        .filter_map(|item| {
            let name = item["name"].as_str()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            Some(DiscoveredCompany {
                name,
                website: item["website"].as_str().map(str::to_string),
                description: item["description"].as_str().map(str::to_string),
                industry: item["industry"].as_str().map(str::to_string),
                country: item["country"].as_str().map(str::to_string),
                city: item["city"].as_str().map(str::to_string),
                employee_range: item["employee_range"].as_str().map(str::to_string),
                source_url: Some(source_url.to_string()),
                source_type: "public_json_feed".to_string(),
                evidence_json: Some(item.to_string()),
            })
        })
        .take(limit)
        .collect()
}

#[async_trait]
impl DiscoveryProvider for PublicJsonFeedProvider {
    fn name(&self) -> &str {
        "public_json_feed"
    }

    async fn discover(&self, request: DiscoveryRequest) -> DomainResult<Vec<DiscoveredCompany>> {
        let validated = security::validate_public_url(&self.feed_url)?;
        let resp = self
            .client
            .get(validated.clone())
            .timeout(std::time::Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("directory feed fetch failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(DomainError::Provider(format!(
                "directory feed HTTP {}",
                resp.status()
            )));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| DomainError::Provider(format!("invalid directory feed json: {e}")))?;
        Ok(parse_directory_json(&body, validated.as_str(), request.limit.max(1)))
    }
}

/// Reads an `.xlsx`/`.xls` spreadsheet using `calamine` and maps columns to `DiscoveredCompany`.
pub fn parse_xlsx_companies(path: &std::path::Path) -> DomainResult<Vec<DiscoveredCompany>> {
    use calamine::{open_workbook_auto, Data, Reader};

    let mut workbook = open_workbook_auto(path)
        .map_err(|e| DomainError::Storage(format!("failed opening spreadsheet: {e}")))?;
    let sheet_names = workbook.sheet_names().to_owned();
    let Some(first_sheet) = sheet_names.first() else {
        return Ok(vec![]);
    };
    let range = workbook
        .worksheet_range(first_sheet)
        .map_err(|e| DomainError::Storage(format!("failed reading sheet '{first_sheet}': {e}")))?;

    let cell_to_str = |d: &Data| -> String {
        match d {
            Data::String(s) => s.trim().to_string(),
            Data::Float(f) => f.to_string(),
            Data::Int(i) => i.to_string(),
            Data::Bool(b) => b.to_string(),
            _ => String::new(),
        }
    };

    let mut rows = range.rows();
    let Some(header_row) = rows.next() else {
        return Ok(vec![]);
    };
    let headers: Vec<String> = header_row
        .iter()
        .map(|c| cell_to_str(c).to_ascii_lowercase())
        .collect();
    let find_col = |keys: &[&str]| headers.iter().position(|h| keys.iter().any(|k| h.contains(k)));
    let col_name = find_col(&["name", "company"]).unwrap_or(0);
    let col_web = find_col(&["website", "url", "domain"]);
    let col_desc = find_col(&["description", "summary", "notes"]);
    let col_ind = find_col(&["industry", "category"]);
    let col_country = find_col(&["country"]);
    let col_city = find_col(&["city"]);
    let col_size = find_col(&["employee", "size"]);

    let mut out = Vec::new();
    for row in rows {
        let name = row.get(col_name).map(cell_to_str).unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let get_opt = |col: Option<usize>| {
            col.and_then(|i| row.get(i))
                .map(cell_to_str)
                .filter(|s| !s.is_empty())
        };
        out.push(DiscoveredCompany {
            name,
            website: get_opt(col_web),
            description: get_opt(col_desc),
            industry: get_opt(col_ind),
            country: get_opt(col_country),
            city: get_opt(col_city),
            employee_range: get_opt(col_size),
            source_url: Some(path.display().to_string()),
            source_type: "xlsx_import".into(),
            evidence_json: None,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_directory_json_feed_and_respects_limit() {
        let payload = serde_json::json!({
            "companies": [
                { "name": "Apex Robotics", "website": "https://apex.example", "industry": "Robotics" },
                { "name": "Beacon Data", "website": "https://beacon.example", "country": "US" },
                { "name": "   " }
            ]
        });
        let list = parse_directory_json(&payload, "https://dir.example/feed.json", 2);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Apex Robotics");
        assert_eq!(list[1].country.as_deref(), Some("US"));
    }
}
