use crate::{map_sqlx_err, Database};
use domain::{
    compute_draft_hash, new_id, now_iso, Campaign, CampaignTarget, DnsCheck, DomainError,
    DomainRecord, DomainResult, EmailAccount, EmailTemplate, EmailThread, InboundMessage,
    OutboundMessage, SendAttempt, Sequence, SequenceEnrollment, SequenceStep,
};
use sqlx::Row;

#[derive(Clone)]
pub struct EmailRepo {
    db: Database,
}

impl EmailRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn upsert_account(&self, account: &EmailAccount) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO email_accounts (
                id, email_address, provider_type, auth_type, keychain_reference,
                smtp_host, smtp_port, imap_host, imap_port, status, daily_limit,
                last_successful_send, last_sync_at, created_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(email_address) DO UPDATE SET
                keychain_reference = excluded.keychain_reference,
                smtp_host = excluded.smtp_host,
                smtp_port = excluded.smtp_port,
                imap_host = excluded.imap_host,
                imap_port = excluded.imap_port,
                status = excluded.status,
                daily_limit = excluded.daily_limit",
        )
        .bind(&account.id)
        .bind(&account.email_address)
        .bind(&account.provider_type)
        .bind(&account.auth_type)
        .bind(&account.keychain_reference)
        .bind(&account.smtp_host)
        .bind(account.smtp_port)
        .bind(&account.imap_host)
        .bind(account.imap_port)
        .bind(&account.status)
        .bind(account.daily_limit)
        .bind(&account.last_successful_send)
        .bind(&account.last_sync_at)
        .bind(&account.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_accounts(&self) -> DomainResult<Vec<EmailAccount>> {
        let rows = sqlx::query("SELECT * FROM email_accounts ORDER BY created_at DESC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows.iter().map(row_to_account).collect())
    }

    pub async fn get_account(&self, id: &str) -> DomainResult<EmailAccount> {
        let row = sqlx::query("SELECT * FROM email_accounts WHERE id = ?")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
            .ok_or_else(|| DomainError::NotFound {
                entity: "email_account".into(),
                id: id.into(),
            })?;
        Ok(row_to_account(&row))
    }

    pub async fn update_account_status(&self, id: &str, status: &str) -> DomainResult<()> {
        sqlx::query("UPDATE email_accounts SET status = ? WHERE id = ?")
            .bind(status)
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn delete_account(&self, id: &str) -> DomainResult<()> {
        sqlx::query("DELETE FROM email_accounts WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_outbound_messages(&self, limit: i64) -> DomainResult<Vec<OutboundMessage>> {
        let rows = sqlx::query("SELECT * FROM outbound_messages ORDER BY created_at DESC LIMIT ?")
            .bind(limit)
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows.iter().map(row_to_outbound).collect())
    }

    pub async fn create_template(&self, tpl: &EmailTemplate) -> DomainResult<EmailTemplate> {
        sqlx::query(
            "INSERT INTO email_templates (id, name, subject, html_body, text_body, version, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&tpl.id)
        .bind(&tpl.name)
        .bind(&tpl.subject)
        .bind(&tpl.html_body)
        .bind(&tpl.text_body)
        .bind(tpl.version)
        .bind(&tpl.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(tpl.clone())
    }

    pub async fn list_templates(&self) -> DomainResult<Vec<EmailTemplate>> {
        let rows = sqlx::query("SELECT * FROM email_templates ORDER BY created_at DESC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| EmailTemplate {
                id: r.get("id"),
                name: r.get("name"),
                subject: r.get("subject"),
                html_body: r.get("html_body"),
                text_body: r.get("text_body"),
                version: r.get("version"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn list_sequences(&self, campaign_id: Option<&str>) -> DomainResult<Vec<Sequence>> {
        let rows = if let Some(cid) = campaign_id {
            sqlx::query("SELECT * FROM sequences WHERE campaign_id = ? ORDER BY created_at DESC")
                .bind(cid)
                .fetch_all(self.db.pool())
                .await
                .map_err(map_sqlx_err)?
        } else {
            sqlx::query("SELECT * FROM sequences ORDER BY created_at DESC")
                .fetch_all(self.db.pool())
                .await
                .map_err(map_sqlx_err)?
        };
        Ok(rows
            .iter()
            .map(|r| Sequence {
                id: r.get("id"),
                campaign_id: r.get("campaign_id"),
                name: r.get("name"),
                active: r.get::<i64, _>("active") != 0,
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn list_sequence_steps(&self, sequence_id: &str) -> DomainResult<Vec<SequenceStep>> {
        let rows = sqlx::query(
            "SELECT * FROM sequence_steps WHERE sequence_id = ? ORDER BY step_order ASC",
        )
        .bind(sequence_id)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| SequenceStep {
                id: r.get("id"),
                sequence_id: r.get("sequence_id"),
                step_order: r.get("step_order"),
                action_type: r.get("action_type"),
                delay_seconds: r.get("delay_seconds"),
                configuration_json: r.get("configuration_json"),
            })
            .collect())
    }

    pub async fn set_sequence_active(&self, sequence_id: &str, active: bool) -> DomainResult<()> {
        sqlx::query("UPDATE sequences SET active = ? WHERE id = ?")
            .bind(active as i64)
            .bind(sequence_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn add_campaign_target(&self, campaign_id: &str, contact_id: &str) -> DomainResult<CampaignTarget> {
        let id = new_id();
        sqlx::query(
            "INSERT INTO campaign_targets (id, campaign_id, contact_id, status)
             VALUES (?, ?, ?, 'pending_review')
             ON CONFLICT(campaign_id, contact_id) DO NOTHING",
        )
        .bind(&id)
        .bind(campaign_id)
        .bind(contact_id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        let r = sqlx::query("SELECT * FROM campaign_targets WHERE campaign_id = ? AND contact_id = ?")
            .bind(campaign_id)
            .bind(contact_id)
            .fetch_one(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(CampaignTarget {
            id: r.get("id"),
            campaign_id: r.get("campaign_id"),
            contact_id: r.get("contact_id"),
            status: r.get("status"),
            approved_at: r.get("approved_at"),
        })
    }

    pub async fn find_contact_id_by_email(&self, email: &str) -> DomainResult<Option<String>> {
        let normalized = domain::normalize_email(email);
        sqlx::query_scalar("SELECT id FROM contacts WHERE LOWER(email) = ? LIMIT 1")
            .bind(normalized)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)
    }

    pub async fn find_contact_id_by_name(
        &self,
        company_id: &str,
        full_name: &str,
    ) -> DomainResult<Option<String>> {
        let normalized = full_name.trim().to_ascii_lowercase();
        sqlx::query_scalar(
            "SELECT id FROM contacts WHERE company_id = ? AND LOWER(TRIM(full_name)) = ? LIMIT 1",
        )
        .bind(company_id)
        .bind(normalized)
        .fetch_optional(self.db.pool())
        .await
        .map_err(map_sqlx_err)
    }

    pub async fn add_domain(&self, domain_name: &str) -> DomainResult<DomainRecord> {
        let id = new_id();
        let now = now_iso();
        let normalized = domain_name.trim().to_ascii_lowercase();
        sqlx::query(
            "INSERT INTO domains (id, domain_name, status, created_at) VALUES (?, ?, 'unchecked', ?)
             ON CONFLICT(domain_name) DO NOTHING",
        )
        .bind(&id)
        .bind(&normalized)
        .bind(&now)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        let row = sqlx::query("SELECT * FROM domains WHERE domain_name = ?")
            .bind(&normalized)
            .fetch_one(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(DomainRecord {
            id: row.get("id"),
            domain_name: row.get("domain_name"),
            status: row.get("status"),
            created_at: row.get("created_at"),
        })
    }

    pub async fn list_domains(&self) -> DomainResult<Vec<DomainRecord>> {
        let rows = sqlx::query("SELECT * FROM domains ORDER BY domain_name ASC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| DomainRecord {
                id: r.get("id"),
                domain_name: r.get("domain_name"),
                status: r.get("status"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn save_dns_check(&self, check: &DnsCheck) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO dns_checks (id, domain_id, record_type, record_name, expected_value, observed_value, status, checked_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&check.id)
        .bind(&check.domain_id)
        .bind(&check.record_type)
        .bind(&check.record_name)
        .bind(&check.expected_value)
        .bind(&check.observed_value)
        .bind(&check.status)
        .bind(&check.checked_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn update_domain_status(&self, id: &str, status: &str) -> DomainResult<()> {
        sqlx::query("UPDATE domains SET status = ? WHERE id = ?")
            .bind(status)
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_dns_checks(&self, domain_id: &str) -> DomainResult<Vec<DnsCheck>> {
        let rows = sqlx::query("SELECT * FROM dns_checks WHERE domain_id = ? ORDER BY checked_at DESC")
            .bind(domain_id)
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| DnsCheck {
                id: r.get("id"),
                domain_id: r.get("domain_id"),
                record_type: r.get("record_type"),
                record_name: r.get("record_name"),
                expected_value: r.get("expected_value"),
                observed_value: r.get("observed_value"),
                status: r.get("status"),
                checked_at: r.get("checked_at"),
            })
            .collect())
    }

    pub async fn create_campaign(&self, c: &Campaign) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO campaigns (id, name, status, service_id, sender_account_id, target_country, target_industry, settings_json, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&c.id)
        .bind(&c.name)
        .bind(&c.status)
        .bind(&c.service_id)
        .bind(&c.sender_account_id)
        .bind(&c.target_country)
        .bind(&c.target_industry)
        .bind(&c.settings_json)
        .bind(&c.created_at)
        .bind(&c.updated_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_campaigns(&self) -> DomainResult<Vec<Campaign>> {
        let rows = sqlx::query("SELECT * FROM campaigns ORDER BY updated_at DESC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| Campaign {
                id: r.get("id"),
                name: r.get("name"),
                status: r.get("status"),
                service_id: r.get("service_id"),
                sender_account_id: r.get("sender_account_id"),
                target_country: r.get("target_country"),
                target_industry: r.get("target_industry"),
                settings_json: r.get("settings_json"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect())
    }

    pub async fn update_campaign_status(&self, id: &str, status: &str) -> DomainResult<()> {
        sqlx::query("UPDATE campaigns SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status)
            .bind(now_iso())
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn create_outbound_draft(&self, msg: &OutboundMessage) -> DomainResult<OutboundMessage> {
        sqlx::query(
            "INSERT INTO outbound_messages (
                id, campaign_id, contact_id, account_id, subject, html_body, text_body,
                status, approved_version_hash, approved_at, scheduled_at, sent_at,
                provider_message_id, created_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&msg.id)
        .bind(&msg.campaign_id)
        .bind(&msg.contact_id)
        .bind(&msg.account_id)
        .bind(&msg.subject)
        .bind(&msg.html_body)
        .bind(&msg.text_body)
        .bind(&msg.status)
        .bind(&msg.approved_version_hash)
        .bind(&msg.approved_at)
        .bind(&msg.scheduled_at)
        .bind(&msg.sent_at)
        .bind(&msg.provider_message_id)
        .bind(&msg.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        self.get_outbound(&msg.id).await
    }

    pub async fn get_outbound(&self, id: &str) -> DomainResult<OutboundMessage> {
        let r = sqlx::query("SELECT * FROM outbound_messages WHERE id = ?")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
            .ok_or_else(|| DomainError::NotFound {
                entity: "outbound_message".into(),
                id: id.into(),
            })?;
        Ok(row_to_outbound(&r))
    }

    /// Updating draft content ALWAYS clears `approved_version_hash` and `approved_at`, forcing re-approval.
    pub async fn update_draft_content(
        &self,
        id: &str,
        subject: &str,
        text_body: &str,
        html_body: Option<&str>,
    ) -> DomainResult<OutboundMessage> {
        sqlx::query(
            "UPDATE outbound_messages
             SET subject = ?, text_body = ?, html_body = ?, status = 'draft',
                 approved_version_hash = NULL, approved_at = NULL
             WHERE id = ?",
        )
        .bind(subject)
        .bind(text_body)
        .bind(html_body)
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        self.get_outbound(id).await
    }

    pub async fn approve_draft(&self, id: &str) -> DomainResult<OutboundMessage> {
        let msg = self.get_outbound(id).await?;
        let hash = compute_draft_hash(
            msg.subject.as_deref().unwrap_or(""),
            msg.text_body.as_deref().unwrap_or(""),
            msg.html_body.as_deref().unwrap_or(""),
        );
        let now = now_iso();
        sqlx::query(
            "UPDATE outbound_messages
             SET approved_version_hash = ?, approved_at = ?, status = 'approved'
             WHERE id = ?",
        )
        .bind(&hash)
        .bind(&now)
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        self.get_outbound(id).await
    }

    pub async fn update_outbound_status(
        &self,
        id: &str,
        status: &str,
        provider_message_id: Option<&str>,
        sent_at: Option<&str>,
    ) -> DomainResult<()> {
        sqlx::query(
            "UPDATE outbound_messages
             SET status = ?, provider_message_id = COALESCE(?, provider_message_id), sent_at = COALESCE(?, sent_at)
             WHERE id = ?",
        )
        .bind(status)
        .bind(provider_message_id)
        .bind(sent_at)
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn next_send_attempt_number(&self, message_id: &str) -> DomainResult<i64> {
        let max_num: Option<i64> =
            sqlx::query_scalar("SELECT MAX(attempt_number) FROM send_attempts WHERE message_id = ?")
                .bind(message_id)
                .fetch_one(self.db.pool())
                .await
                .map_err(map_sqlx_err)?;
        Ok(max_num.unwrap_or(0) + 1)
    }

    pub async fn record_send_attempt(&self, attempt: &SendAttempt) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO send_attempts (id, message_id, attempt_number, status, started_at, completed_at, provider_response, error_message)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&attempt.id)
        .bind(&attempt.message_id)
        .bind(attempt.attempt_number)
        .bind(&attempt.status)
        .bind(&attempt.started_at)
        .bind(&attempt.completed_at)
        .bind(&attempt.provider_response)
        .bind(&attempt.error_message)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn finish_send_attempt(
        &self,
        id: &str,
        status: &str,
        provider_response: Option<&str>,
        error_message: Option<&str>,
    ) -> DomainResult<()> {
        sqlx::query(
            "UPDATE send_attempts
             SET status = ?, completed_at = ?, provider_response = ?, error_message = ?
             WHERE id = ?",
        )
        .bind(status)
        .bind(now_iso())
        .bind(provider_response)
        .bind(error_message)
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn create_sequence(&self, seq: &Sequence) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO sequences (id, campaign_id, name, active, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&seq.id)
        .bind(&seq.campaign_id)
        .bind(&seq.name)
        .bind(seq.active as i64)
        .bind(&seq.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn add_sequence_step(&self, step: &SequenceStep) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO sequence_steps (id, sequence_id, step_order, action_type, delay_seconds, configuration_json)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&step.id)
        .bind(&step.sequence_id)
        .bind(step.step_order)
        .bind(&step.action_type)
        .bind(step.delay_seconds)
        .bind(&step.configuration_json)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn enroll_in_sequence(&self, enrollment: &SequenceEnrollment) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO sequence_enrollments (id, sequence_id, contact_id, current_step, status, next_execution_at, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&enrollment.id)
        .bind(&enrollment.sequence_id)
        .bind(&enrollment.contact_id)
        .bind(enrollment.current_step)
        .bind(&enrollment.status)
        .bind(&enrollment.next_execution_at)
        .bind(&enrollment.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn stop_enrollments_for_contact(&self, contact_id: &str, reason: &str) -> DomainResult<u64> {
        let res = sqlx::query(
            "UPDATE sequence_enrollments SET status = ?, next_execution_at = NULL
             WHERE contact_id = ? AND status IN ('pending', 'active')",
        )
        .bind(reason)
        .bind(contact_id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(res.rows_affected())
    }

    pub async fn list_enrollments_for_contact(&self, contact_id: &str) -> DomainResult<Vec<SequenceEnrollment>> {
        let rows = sqlx::query("SELECT * FROM sequence_enrollments WHERE contact_id = ?")
            .bind(contact_id)
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| SequenceEnrollment {
                id: r.get("id"),
                sequence_id: r.get("sequence_id"),
                contact_id: r.get("contact_id"),
                current_step: r.get("current_step"),
                status: r.get("status"),
                next_execution_at: r.get("next_execution_at"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn list_due_enrollments(
        &self,
        now_iso: &str,
        limit: i64,
    ) -> DomainResult<Vec<SequenceEnrollment>> {
        let rows = sqlx::query(
            "SELECT e.* FROM sequence_enrollments e
             JOIN sequences s ON s.id = e.sequence_id
             WHERE s.active = 1
               AND e.status = 'active'
               AND e.next_execution_at IS NOT NULL
               AND e.next_execution_at <= ?
             ORDER BY e.next_execution_at ASC
             LIMIT ?",
        )
        .bind(now_iso)
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| SequenceEnrollment {
                id: r.get("id"),
                sequence_id: r.get("sequence_id"),
                contact_id: r.get("contact_id"),
                current_step: r.get("current_step"),
                status: r.get("status"),
                next_execution_at: r.get("next_execution_at"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn advance_enrollment(
        &self,
        id: &str,
        next_step: i64,
        status: &str,
        next_execution_at: Option<&str>,
    ) -> DomainResult<()> {
        sqlx::query(
            "UPDATE sequence_enrollments SET current_step = ?, status = ?, next_execution_at = ? WHERE id = ?",
        )
        .bind(next_step)
        .bind(status)
        .bind(next_execution_at)
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn delete_sequence_step(&self, step_id: &str) -> DomainResult<()> {
        sqlx::query("DELETE FROM sequence_steps WHERE id = ?")
            .bind(step_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn upsert_thread(&self, thread: &EmailThread) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO email_threads (id, contact_id, provider_thread_id, subject, last_message_at, status)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET last_message_at = excluded.last_message_at, status = excluded.status",
        )
        .bind(&thread.id)
        .bind(&thread.contact_id)
        .bind(&thread.provider_thread_id)
        .bind(&thread.subject)
        .bind(&thread.last_message_at)
        .bind(&thread.status)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn save_inbound(&self, msg: &InboundMessage) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO inbound_messages (
                id, thread_id, provider_message_id, sender, recipient, subject,
                body_text, body_html, received_at, classification, classification_confidence, requires_review
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(provider_message_id) DO NOTHING",
        )
        .bind(&msg.id)
        .bind(&msg.thread_id)
        .bind(&msg.provider_message_id)
        .bind(&msg.sender)
        .bind(&msg.recipient)
        .bind(&msg.subject)
        .bind(&msg.body_text)
        .bind(&msg.body_html)
        .bind(&msg.received_at)
        .bind(&msg.classification)
        .bind(msg.classification_confidence)
        .bind(msg.requires_review as i64)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_threads(&self, limit: i64) -> DomainResult<Vec<EmailThread>> {
        let rows = sqlx::query(
            "SELECT * FROM email_threads ORDER BY last_message_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| EmailThread {
                id: r.get("id"),
                contact_id: r.get("contact_id"),
                provider_thread_id: r.get("provider_thread_id"),
                subject: r.get("subject"),
                last_message_at: r.get("last_message_at"),
                status: r.get("status"),
            })
            .collect())
    }

    pub async fn list_thread_messages(&self, thread_id: &str) -> DomainResult<Vec<InboundMessage>> {
        let rows = sqlx::query(
            "SELECT * FROM inbound_messages WHERE thread_id = ? ORDER BY received_at ASC",
        )
        .bind(thread_id)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| InboundMessage {
                id: r.get("id"),
                thread_id: r.get("thread_id"),
                provider_message_id: r.get("provider_message_id"),
                sender: r.get("sender"),
                recipient: r.get("recipient"),
                subject: r.get("subject"),
                body_text: r.get("body_text"),
                body_html: r.get("body_html"),
                received_at: r.get("received_at"),
                classification: r.get("classification"),
                classification_confidence: r.get("classification_confidence"),
                requires_review: r.get::<i64, _>("requires_review") != 0,
            })
            .collect())
    }
}

fn row_to_account(r: &sqlx::sqlite::SqliteRow) -> EmailAccount {
    EmailAccount {
        id: r.get("id"),
        email_address: r.get("email_address"),
        provider_type: r.get("provider_type"),
        auth_type: r.get("auth_type"),
        keychain_reference: r.get("keychain_reference"),
        smtp_host: r.get("smtp_host"),
        smtp_port: r.get("smtp_port"),
        imap_host: r.get("imap_host"),
        imap_port: r.get("imap_port"),
        status: r.get("status"),
        daily_limit: r.get("daily_limit"),
        last_successful_send: r.get("last_successful_send"),
        last_sync_at: r.get("last_sync_at"),
        created_at: r.get("created_at"),
    }
}

fn row_to_outbound(r: &sqlx::sqlite::SqliteRow) -> OutboundMessage {
    OutboundMessage {
        id: r.get("id"),
        campaign_id: r.get("campaign_id"),
        contact_id: r.get("contact_id"),
        account_id: r.get("account_id"),
        subject: r.get("subject"),
        html_body: r.get("html_body"),
        text_body: r.get("text_body"),
        status: r.get("status"),
        approved_version_hash: r.get("approved_version_hash"),
        approved_at: r.get("approved_at"),
        scheduled_at: r.get("scheduled_at"),
        sent_at: r.get("sent_at"),
        provider_message_id: r.get("provider_message_id"),
        created_at: r.get("created_at"),
    }
}
