-- AI Sales OS: Index columns on email_events for 24/7 SendPulse webhook sync & per-client engagement tracking.
ALTER TABLE email_events ADD COLUMN contact_id TEXT REFERENCES contacts(id) ON DELETE SET NULL;
ALTER TABLE email_events ADD COLUMN email_normalized TEXT;
ALTER TABLE email_events ADD COLUMN remote_id INTEGER;

CREATE UNIQUE INDEX IF NOT EXISTS idx_email_events_remote_id
ON email_events(remote_id)
WHERE remote_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_email_events_email_norm
ON email_events(email_normalized);

CREATE INDEX IF NOT EXISTS idx_email_events_type
ON email_events(event_type);
