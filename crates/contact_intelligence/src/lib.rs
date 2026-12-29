use database::{ContactRepo, Database};
use domain::{Contact, DomainResult};

pub fn classify_seniority(title: &str) -> &'static str {
    let t = title.to_ascii_lowercase();
    let has_word = |needle: &str| {
        t.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == needle)
    };
    if t.contains("founder")
        || has_word("ceo")
        || has_word("cto")
        || has_word("coo")
        || has_word("cfo")
        || has_word("cmo")
        || has_word("chief")
        || has_word("owner")
    {
        "c_level"
    } else if has_word("vp") || t.contains("vice president") || t.contains("head of") {
        "vp"
    } else if has_word("director") {
        "director"
    } else if has_word("manager") || has_word("lead") {
        "manager"
    } else {
        "individual"
    }
}

pub struct ContactIntelligenceService {
    repo: ContactRepo,
}

impl ContactIntelligenceService {
    pub fn new(db: Database) -> Self {
        Self {
            repo: ContactRepo::new(db),
        }
    }

    pub async fn add_contact(&self, mut contact: Contact) -> DomainResult<Contact> {
        if contact.seniority.is_none() {
            if let Some(ref title) = contact.job_title {
                contact.seniority = Some(classify_seniority(title).to_string());
            }
        }
        self.repo.create(&contact).await
    }

    pub async fn list_contacts(&self, company_id: Option<&str>, limit: i64) -> DomainResult<Vec<Contact>> {
        self.repo.list(company_id, limit).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_decision_maker_seniority() {
        assert_eq!(classify_seniority("Co-Founder & CTO"), "c_level");
        assert_eq!(classify_seniority("Head of Operations"), "vp");
        assert_eq!(classify_seniority("Engineering Director"), "director");
        assert_eq!(classify_seniority("Product Manager"), "manager");
        assert_eq!(classify_seniority("Software Engineer"), "individual");
    }
}
