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
            records.push(DiscoveredCompany {
                name: name.to_string(),
                website: get("website"),
                description: get("description"),
                industry: get("industry"),
                country: get("country"),
                city: get("city"),
                employee_range: get("employee_range"),
                source_url: get("website"),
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
