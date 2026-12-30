-- AI Sales OS: Composite indexes making Contacts / Curated Leads & Autopilot ~100x faster.
CREATE INDEX IF NOT EXISTS idx_email_verifications_contact_checked
ON email_verifications(contact_id, checked_at DESC);

CREATE INDEX IF NOT EXISTS idx_eligibility_checks_contact_checked
ON eligibility_checks(contact_id, checked_at DESC);

CREATE INDEX IF NOT EXISTS idx_audit_logs_action_entity_created
ON audit_logs(action, entity_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_contacts_updated_at
ON contacts(updated_at DESC);
