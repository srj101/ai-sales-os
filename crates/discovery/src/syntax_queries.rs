use std::time::{SystemTime, UNIX_EPOCH};

/// Rotates high-intent Boolean/operator search queries suitable for official search APIs
/// (Google Custom Search JSON API & Brave Search API) — zero CAPTCHAs, zero scraping hacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxQuery {
    pub angle: &'static str,
    pub query: String,
}

const REDDIT_SUBS: &[&str] = &[
    "r/startups",
    "r/entrepreneur",
    "r/smallbusiness",
    "r/SaaS",
    "r/automation",
    "r/ecommerce",
];

pub fn build_syntax_query(topic: &str, location: &str, seed: usize) -> SyntaxQuery {
    let clean_topic = topic.trim();
    let t = if clean_topic.is_empty() {
        "automation"
    } else {
        clean_topic
    };
    let loc = location.trim();
    let loc_part = if loc.is_empty() {
        String::new()
    } else {
        format!(" \"{loc}\"")
    };

    match seed % 5 {
        0 => {
            let sub = REDDIT_SUBS[(seed / 5) % REDDIT_SUBS.len()];
            SyntaxQuery {
                angle: "reddit_buyer_intent",
                query: format!("site:reddit.com/{sub} \"looking for\" \"{t}\" -forhire"),
            }
        }
        1 => SyntaxQuery {
            angle: "quora_recommendation",
            query: format!("site:quora.com \"recommend\" \"{t}\" software OR automation"),
        },
        2 => SyntaxQuery {
            angle: "linkedin_decision_maker",
            query: format!(
                "site:linkedin.com/in (\"CEO\" OR \"Founder\" OR \"COO\") \"{t}\"{loc_part}"
            ),
        },
        3 => SyntaxQuery {
            angle: "ops_hiring_pain",
            query: format!(
                "\"hiring\" (\"operations manager\" OR \"data entry\" OR \"workflow\") \"{t}\"{loc_part}"
            ),
        },
        _ => SyntaxQuery {
            angle: "startup_directory_launch",
            query: format!(
                "(site:indiehackers.com/product OR site:producthunt.com/products) \"{t}\""
            ),
        },
    }
}

pub fn next_syntax_query(topic: &str, location: &str) -> SyntaxQuery {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 30) as usize)
        .unwrap_or(0);
    build_syntax_query(topic, location, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_distinct_boolean_syntax_angles() {
        let q0 = build_syntax_query("logistics", "Austin TX", 0);
        let q1 = build_syntax_query("logistics", "Austin TX", 1);
        let q2 = build_syntax_query("logistics", "Austin TX", 2);
        let q3 = build_syntax_query("logistics", "Austin TX", 3);
        let q4 = build_syntax_query("logistics", "Austin TX", 4);

        assert_eq!(q0.angle, "reddit_buyer_intent");
        assert!(q0.query.contains("site:reddit.com/r/startups"));
        assert!(q0.query.contains("-forhire"));
        assert!(q1.query.contains("site:quora.com"));
        assert!(q2.query.contains("site:linkedin.com/in"));
        assert!(q2.query.contains("\"Austin TX\""));
        assert!(q3.query.contains("\"hiring\""));
        assert!(q4.query.contains("indiehackers.com/product"));
    }
}
