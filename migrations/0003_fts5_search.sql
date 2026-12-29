-- AI Sales OS: SQLite FTS5 Full-Text Search

CREATE VIRTUAL TABLE IF NOT EXISTS companies_fts USING fts5(
    company_id UNINDEXED,
    name,
    primary_domain,
    description,
    industry,
    city,
    country
);

CREATE TRIGGER IF NOT EXISTS trg_companies_fts_insert
AFTER INSERT ON companies BEGIN
    INSERT INTO companies_fts(company_id, name, primary_domain, description, industry, city, country)
    VALUES (new.id, new.name, COALESCE(new.primary_domain, ''), COALESCE(new.description, ''),
            COALESCE(new.industry, ''), COALESCE(new.city, ''), COALESCE(new.country, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_companies_fts_update
AFTER UPDATE ON companies BEGIN
    DELETE FROM companies_fts WHERE company_id = old.id;
    INSERT INTO companies_fts(company_id, name, primary_domain, description, industry, city, country)
    VALUES (new.id, new.name, COALESCE(new.primary_domain, ''), COALESCE(new.description, ''),
            COALESCE(new.industry, ''), COALESCE(new.city, ''), COALESCE(new.country, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_companies_fts_delete
AFTER DELETE ON companies BEGIN
    DELETE FROM companies_fts WHERE company_id = old.id;
END;

CREATE VIRTUAL TABLE IF NOT EXISTS contacts_fts USING fts5(
    contact_id UNINDEXED,
    full_name,
    job_title,
    email
);

CREATE TRIGGER IF NOT EXISTS trg_contacts_fts_insert
AFTER INSERT ON contacts BEGIN
    INSERT INTO contacts_fts(contact_id, full_name, job_title, email)
    VALUES (new.id, COALESCE(new.full_name, ''), COALESCE(new.job_title, ''), COALESCE(new.email, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_contacts_fts_delete
AFTER DELETE ON contacts BEGIN
    DELETE FROM contacts_fts WHERE contact_id = old.id;
END;

CREATE VIRTUAL TABLE IF NOT EXISTS inbound_messages_fts USING fts5(
    message_id UNINDEXED,
    subject,
    sender,
    body_text
);

CREATE TRIGGER IF NOT EXISTS trg_inbound_fts_insert
AFTER INSERT ON inbound_messages BEGIN
    INSERT INTO inbound_messages_fts(message_id, subject, sender, body_text)
    VALUES (new.id, COALESCE(new.subject, ''), COALESCE(new.sender, ''), COALESCE(new.body_text, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_inbound_fts_delete
AFTER DELETE ON inbound_messages BEGIN
    DELETE FROM inbound_messages_fts WHERE message_id = old.id;
END;

CREATE VIRTUAL TABLE IF NOT EXISTS research_reports_fts USING fts5(
    report_id UNINDEXED,
    summary,
    business_model,
    technology_json,
    growth_signals_json
);

CREATE TRIGGER IF NOT EXISTS trg_research_fts_insert
AFTER INSERT ON research_reports BEGIN
    INSERT INTO research_reports_fts(report_id, summary, business_model, technology_json, growth_signals_json)
    VALUES (new.id, COALESCE(new.summary, ''), COALESCE(new.business_model, ''),
            COALESCE(new.technology_json, ''), COALESCE(new.growth_signals_json, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_research_fts_delete
AFTER DELETE ON research_reports BEGIN
    DELETE FROM research_reports_fts WHERE report_id = old.id;
END;
