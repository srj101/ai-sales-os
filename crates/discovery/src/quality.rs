use domain::{normalize_domain, DiscoveredCompany};
use serde::{Deserialize, Serialize};

/// Domains that represent social platforms, aggregators, or generic directories rather than
/// a prospect company's own canonical website.
const JUNK_OR_PLATFORM_DOMAINS: &[&str] = &[
    "facebook.com",
    "instagram.com",
    "tiktok.com",
    "twitter.com",
    "x.com",
    "youtube.com",
    "youtu.be",
    "reddit.com",
    "wikipedia.org",
    "yelp.com",
    "pinterest.com",
    "amazon.com",
    "ebay.com",
    "glassdoor.com",
    "indeed.com",
    "linkedin.com",
    "clutch.co",
    "g2.com",
    "capterra.com",
    "crunchbase.com",
    "zoominfo.com",
    "apollo.io",
    "medium.com",
    "substack.com",
    "github.com",
];

const SPAM_KEYWORDS: &[&str] = &[
    "casino",
    "gambling",
    "betting",
    "payday loan",
    "adult content",
    "xxx",
    "crypto pump",
    "get rich quick",
    "essay writing service",
    "embassy",
    "consulate",
    "botschaft",
    "ministry of",
    "coworking",
    "the 10 best",
    "top 10 ",
    "top 20 ",
    "best software development companies",
    "best web development companies",
    "best ai companies",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeadQualityPolicy {
    pub min_score: f64,
    pub require_website: bool,
    pub preferred_industries: Vec<String>,
    pub target_countries: Vec<String>,
}

impl Default for LeadQualityPolicy {
    fn default() -> Self {
        Self {
            min_score: 40.0,
            require_website: true,
            preferred_industries: vec![],
            target_countries: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeadQualityAssessment {
    pub score: f64,
    pub accepted: bool,
    pub reasons: Vec<String>,
}

fn is_platform_or_junk_domain(domain: &str) -> bool {
    if domain.ends_with(".gov")
        || domain.contains(".gov.")
        || domain.ends_with(".edu")
        || domain.contains(".edu.")
        || domain.ends_with(".mil")
        || domain.ends_with(".int")
        || domain.contains(".ac.")
    {
        return true;
    }
    JUNK_OR_PLATFORM_DOMAINS
        .iter()
        .any(|d| domain == *d || domain.ends_with(&format!(".{d}")))
}

/// Evaluates a discovered company record against ICP and anti-spam quality rules.
/// Scores range `0.0..=100.0`; rejected records return `accepted = false` with explicit reasons.
pub fn score_lead_quality(rec: &DiscoveredCompany, policy: &LeadQualityPolicy) -> LeadQualityAssessment {
    let mut score = 0.0f64;
    let mut reasons = Vec::new();

    if rec.name.trim().len() < 2 {
        return LeadQualityAssessment {
            score: 0.0,
            accepted: false,
            reasons: vec!["company name too short".into()],
        };
    }

    let combined_text = format!(
        "{} {} {}",
        rec.name,
        rec.description.as_deref().unwrap_or(""),
        rec.industry.as_deref().unwrap_or("")
    )
    .to_ascii_lowercase();

    for bad in SPAM_KEYWORDS {
        if combined_text.contains(bad) {
            return LeadQualityAssessment {
                score: 0.0,
                accepted: false,
                reasons: vec![format!("blocked keyword: '{bad}'")],
            };
        }
    }

    let domain = rec.website.as_deref().and_then(normalize_domain);
    match domain {
        Some(ref dom) if is_platform_or_junk_domain(dom) => {
            return LeadQualityAssessment {
                score: 0.0,
                accepted: false,
                reasons: vec![format!("platform/directory domain excluded: '{dom}'")],
            };
        }
        Some(_) => {
            score += 30.0;
            reasons.push("valid company domain".into());
        }
        None => {
            if policy.require_website {
                return LeadQualityAssessment {
                    score: 0.0,
                    accepted: false,
                    reasons: vec!["missing valid company website".into()],
                };
            }
            reasons.push("no website (-30)".into());
        }
    }

    if rec.description.as_deref().map(|s| s.trim().len() >= 20).unwrap_or(false) {
        score += 15.0;
        reasons.push("substantive description".into());
    }

    if let Some(ref ind) = rec.industry.as_deref().map(|s| s.trim().to_ascii_lowercase()) {
        if !ind.is_empty() {
            score += 15.0;
            if policy
                .preferred_industries
                .iter()
                .any(|p| ind.contains(&p.to_ascii_lowercase()))
            {
                score += 10.0;
                reasons.push("matches preferred industry".into());
            }
        }
    }

    if let Some(ref c) = rec.country.as_deref().map(|s| s.trim().to_ascii_lowercase()) {
        if !c.is_empty() {
            score += 15.0;
            if policy
                .target_countries
                .iter()
                .any(|t| c.as_str() == t.to_ascii_lowercase())
            {
                score += 10.0;
                reasons.push("matches target country".into());
            }
        }
    }

    if rec.employee_range.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false) {
        score += 10.0;
        reasons.push("company size known".into());
    }

    if rec.evidence_json.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false) {
        score += 10.0;
        reasons.push("source evidence attached".into());
    }

    let capped = score.clamp(0.0, 100.0);
    let accepted = capped >= policy.min_score;
    if !accepted {
        reasons.push(format!("score {capped:.0} below minimum {:.0}", policy.min_score));
    }
    LeadQualityAssessment {
        score: capped,
        accepted,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_social_aggregator_and_spam_leads() {
        let policy = LeadQualityPolicy::default();
        let social = DiscoveredCompany {
            name: "Some Agency".into(),
            website: Some("https://www.linkedin.com/company/some-agency".into()),
            description: Some("Software consulting team".into()),
            industry: Some("Software".into()),
            country: Some("US".into()),
            city: None,
            employee_range: None,
            source_url: None,
            source_type: "google_search".into(),
            evidence_json: None,
        };
        assert!(!score_lead_quality(&social, &policy).accepted);

        let spam = DiscoveredCompany {
            name: "Lucky Casino Hub".into(),
            website: Some("https://lucky-hub.example".into()),
            description: Some("Best online casino bonuses".into()),
            industry: None,
            country: None,
            city: None,
            employee_range: None,
            source_url: None,
            source_type: "google_search".into(),
            evidence_json: None,
        };
        assert!(!score_lead_quality(&spam, &policy).accepted);
    }

    #[test]
    fn scores_high_quality_icp_lead_strongly() {
        let policy = LeadQualityPolicy {
            min_score: 50.0,
            require_website: true,
            preferred_industries: vec!["saas".into(), "logistics".into()],
            target_countries: vec!["us".into()],
        };
        let good = DiscoveredCompany {
            name: "Northstar Logistics".into(),
            website: Some("https://northstar.example".into()),
            description: Some("B2B freight forwarding and automated warehouse routing platform.".into()),
            industry: Some("Logistics SaaS".into()),
            country: Some("US".into()),
            city: Some("Austin".into()),
            employee_range: Some("50-200".into()),
            source_url: Some("https://places.example/1".into()),
            source_type: "google_places".into(),
            evidence_json: Some("{\"rating\":4.8}".into()),
        };
        let result = score_lead_quality(&good, &policy);
        assert!(result.accepted);
        assert!(result.score >= 90.0);
    }
}
