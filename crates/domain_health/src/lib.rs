use database::{Database, EmailRepo};
use domain::{new_id, now_iso, DnsCheck, DomainRecord, DomainResult};

pub fn evaluate_dns_records(mx_found: bool, spf_found: bool, dkim_found: bool, dmarc_found: bool) -> &'static str {
    if mx_found && spf_found && dkim_found && dmarc_found {
        "healthy"
    } else if !mx_found || !dkim_found || !spf_found {
        "action_required"
    } else {
        "partial"
    }
}

pub struct DomainHealthService {
    repo: EmailRepo,
}

impl DomainHealthService {
    pub fn new(db: Database) -> Self {
        Self {
            repo: EmailRepo::new(db),
        }
    }

    pub async fn add_domain(&self, domain_name: &str) -> DomainResult<DomainRecord> {
        self.repo.add_domain(domain_name).await
    }

    pub async fn list_domains(&self) -> DomainResult<Vec<DomainRecord>> {
        self.repo.list_domains().await
    }

    pub async fn check_domain_dns(&self, domain_id: &str, domain_name: &str, dkim_selector: &str) -> DomainResult<Vec<DnsCheck>> {
        let now = now_iso();
        let resolver = hickory_resolver::TokioAsyncResolver::tokio_from_system_conf().ok();

        let (mx_ok, mx_obs) = if let Some(ref r) = resolver {
            match r.mx_lookup(domain_name).await {
                Ok(ans) => {
                    let vals: Vec<String> = ans.iter().map(|m| m.exchange().to_string()).collect();
                    (!vals.is_empty(), Some(vals.join(", ")))
                }
                Err(_) => (false, None),
            }
        } else {
            (false, None)
        };

        let lookup_txt = |name: String| async {
            let r = resolver.as_ref()?;
            r.txt_lookup(name).await.ok().map(|ans| {
                ans.iter()
                    .map(|t| t.to_string())
                    .collect::<Vec<_>>()
                    .join(" | ")
            })
        };

        let spf_txt = lookup_txt(domain_name.to_string()).await;
        let spf_ok = spf_txt
            .as_deref()
            .map(|t| t.to_ascii_lowercase().contains("v=spf1"))
            .unwrap_or(false);

        let dkim_name = format!("{dkim_selector}._domainkey.{domain_name}");
        let dkim_txt = lookup_txt(dkim_name.clone()).await;
        let dkim_ok = dkim_txt
            .as_deref()
            .map(|t| t.to_ascii_lowercase().contains("v=dkim1"))
            .unwrap_or(false);

        let dmarc_name = format!("_dmarc.{domain_name}");
        let dmarc_txt = lookup_txt(dmarc_name.clone()).await;
        let dmarc_ok = dmarc_txt
            .as_deref()
            .map(|t| t.to_ascii_lowercase().contains("v=dmarc1"))
            .unwrap_or(false);

        let checks = vec![
            DnsCheck {
                id: new_id(),
                domain_id: domain_id.into(),
                record_type: "MX".into(),
                record_name: Some(domain_name.into()),
                expected_value: Some("Mail exchanger record".into()),
                observed_value: mx_obs,
                status: if mx_ok { "pass" } else { "fail" }.into(),
                checked_at: now.clone(),
            },
            DnsCheck {
                id: new_id(),
                domain_id: domain_id.into(),
                record_type: "SPF".into(),
                record_name: Some(domain_name.into()),
                expected_value: Some("v=spf1 ...".into()),
                observed_value: spf_txt,
                status: if spf_ok { "pass" } else { "fail" }.into(),
                checked_at: now.clone(),
            },
            DnsCheck {
                id: new_id(),
                domain_id: domain_id.into(),
                record_type: "DKIM".into(),
                record_name: Some(dkim_name),
                expected_value: Some("v=DKIM1; ...".into()),
                observed_value: dkim_txt,
                status: if dkim_ok { "pass" } else { "fail" }.into(),
                checked_at: now.clone(),
            },
            DnsCheck {
                id: new_id(),
                domain_id: domain_id.into(),
                record_type: "DMARC".into(),
                record_name: Some(dmarc_name),
                expected_value: Some("v=DMARC1; p=quarantine|reject".into()),
                observed_value: dmarc_txt,
                status: if dmarc_ok { "pass" } else { "warn" }.into(),
                checked_at: now,
            },
        ];

        for c in &checks {
            self.repo.save_dns_check(c).await?;
        }
        let status = evaluate_dns_records(mx_ok, spf_ok, dkim_ok, dmarc_ok);
        self.repo.update_domain_status(domain_id, status).await?;
        Ok(checks)
    }

    pub async fn get_health(&self, domain_id: &str) -> DomainResult<Vec<DnsCheck>> {
        self.repo.list_dns_checks(domain_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_missing_dkim_or_spf() {
        assert_eq!(evaluate_dns_records(true, true, true, true), "healthy");
        assert_eq!(evaluate_dns_records(true, true, false, true), "action_required");
        assert_eq!(evaluate_dns_records(true, false, true, true), "action_required");
        assert_eq!(evaluate_dns_records(true, true, true, false), "partial");
    }
}
