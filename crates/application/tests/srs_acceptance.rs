use application::AppServices;
use domain::{
    new_id, now_iso, Contact, DiscoveredCompany, EmailAccount, EmailThread, EvidenceClaim,
    EvidenceType, InboundMessage, OpportunityAssessment, ReplyCategory, SendOutcome,
};
use email_engine::MockEmailProvider;
use infrastructure::AppPaths;

fn temp_paths() -> (tempfile::TempDir, AppPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_root(dir.path().to_path_buf());
    paths.ensure_dirs().unwrap();
    (dir, paths)
}

#[tokio::test]
async fn srs_01_same_company_discovered_twice_yields_one_canonical_record() {
    let (_tmp, paths) = temp_paths();
    let app = AppServices::boot_in_memory(paths).await.unwrap();
    let batch = vec![
        DiscoveredCompany {
            name: "Northstar Logistics Inc.".into(),
            website: Some("https://www.northstar-logistics.example/about".into()),
            description: Some("B2B freight operations".into()),
            industry: Some("Logistics".into()),
            country: Some("US".into()),
            city: Some("Austin".into()),
            employee_range: None,
            source_url: Some("https://directory.example/1".into()),
            source_type: "directory".into(),
            evidence_json: None,
        },
        DiscoveredCompany {
            name: "Northstar Logistics".into(),
            website: Some("http://northstar-logistics.example".into()),
            description: None,
            industry: None,
            country: None,
            city: None,
            employee_range: Some("50-200".into()),
            source_url: Some("https://directory.example/2".into()),
            source_type: "csv_import".into(),
            evidence_json: None,
        },
    ];

    let (_, created, dedup) = app.discovery.ingest_batch(&batch, None).await.unwrap();
    assert_eq!(created, 1);
    assert_eq!(dedup, 1);
    let all = app.list_companies(20, 0).await.unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].primary_domain.as_deref(), Some("northstar-logistics.example"));
    assert_eq!(all[0].employee_range.as_deref(), Some("50-200"));

    // Verify FTS5 search finds the canonical company.
    let hits = app.search_companies("freight", 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    app.shutdown().await;
}

#[tokio::test]
async fn srs_02_compliance_blocks_unverified_suppressed_and_opt_in_jurisdictions() {
    let (_tmp, paths) = temp_paths();
    let app = AppServices::boot_in_memory(paths).await.unwrap();
    let (company, _) = app
        .company_repo
        .upsert_discovered(
            &DiscoveredCompany {
                name: "Maple AI".into(),
                website: Some("https://maple-ai.example".into()),
                description: None,
                industry: None,
                country: Some("Canada".into()),
                city: Some("Toronto".into()),
                employee_range: None,
                source_url: None,
                source_type: "manual".into(),
                evidence_json: None,
            },
            None,
        )
        .await
        .unwrap();

    let contact = app
        .contacts
        .add_contact(Contact {
            id: new_id(),
            company_id: company.id,
            first_name: Some("Ada".into()),
            last_name: Some("Lovelace".into()),
            full_name: Some("Ada Lovelace".into()),
            job_title: Some("CTO".into()),
            seniority: None,
            email: Some("ada@maple-ai.example".into()),
            email_status: Some("unverified".into()),
            phone: None,
            linkedin_url: None,
            country: Some("Canada".into()),
            created_at: now_iso(),
            updated_at: now_iso(),
        })
        .await
        .unwrap();

    // Unverified -> blocked
    let c1 = app.check_contact_eligibility(&contact.id, None).await.unwrap();
    assert_eq!(c1.result, "blocked");

    // Verified WITHOUT consent in CASL jurisdiction -> still blocked!
    app.contact_repo
        .record_verification(&contact.id, "ada@maple-ai.example", "verified", "test", None)
        .await
        .unwrap();
    let c2 = app.check_contact_eligibility(&contact.id, None).await.unwrap();
    assert_eq!(c2.result, "blocked");
    assert_eq!(c2.jurisdiction.as_deref(), Some("canada_casl"));

    // Documented consent -> eligible
    app.record_consent(
        Some(contact.id.clone()),
        "ada@maple-ai.example".into(),
        Some("canada_casl".into()),
        "express_consent".into(),
        "form submission #42".into(),
    )
    .await
    .unwrap();
    let c3 = app.check_contact_eligibility(&contact.id, None).await.unwrap();
    assert_eq!(c3.result, "eligible");

    // Suppression overrides even verified + consented!
    app.add_suppression("ada@maple-ai.example", "unsubscribe")
        .await
        .unwrap();
    let c4 = app.check_contact_eligibility(&contact.id, None).await.unwrap();
    assert_eq!(c4.result, "blocked");
    app.shutdown().await;
}

#[tokio::test]
async fn srs_03_draft_approval_invalidation_global_pause_and_reconciliation() {
    let (_tmp, paths) = temp_paths();
    let app = AppServices::boot_in_memory(paths).await.unwrap();

    // Setup company, verified consented contact, and account (password stored in SecretStore, NOT SQLite)
    let (company, _) = app
        .company_repo
        .upsert_discovered(
            &DiscoveredCompany {
                name: "Orbit SaaS".into(),
                website: Some("https://orbit-saas.example".into()),
                description: None,
                industry: None,
                country: Some("US".into()),
                city: None,
                employee_range: None,
                source_url: None,
                source_type: "manual".into(),
                evidence_json: None,
            },
            None,
        )
        .await
        .unwrap();
    let contact = app
        .contacts
        .add_contact(Contact {
            id: new_id(),
            company_id: company.id,
            first_name: Some("Grace".into()),
            last_name: Some("Hopper".into()),
            full_name: Some("Grace Hopper".into()),
            job_title: Some("Founder".into()),
            seniority: None,
            email: Some("grace@orbit-saas.example".into()),
            email_status: Some("verified".into()),
            phone: None,
            linkedin_url: None,
            country: Some("US".into()),
            created_at: now_iso(),
            updated_at: now_iso(),
        })
        .await
        .unwrap();
    app.record_consent(
        Some(contact.id.clone()),
        "grace@orbit-saas.example".into(),
        Some("us_can_spam".into()),
        "opt_in".into(),
        "demo request".into(),
    )
    .await
    .unwrap();

    let account: EmailAccount = app
        .connect_smtp(
            "sales@myagency.example".into(),
            "smtp.myagency.example".into(),
            587,
            None,
            None,
            "super-secret-password".into(),
            Some(30),
        )
        .await
        .unwrap();
    assert!(account.keychain_reference.is_some());
    assert_eq!(
        app.secrets
            .get_secret(account.keychain_reference.as_deref().unwrap())
            .unwrap()
            .as_deref(),
        Some("super-secret-password")
    );

    let draft = app
        .email
        .create_draft(
            None,
            contact.id.clone(),
            account.id.clone(),
            "Workflow automation idea".into(),
            "Quick note based on your careers page.".into(),
            Some("<p>Quick note</p><script>bad()</script>".into()),
        )
        .await
        .unwrap();
    assert!(!draft.html_body.unwrap_or_default().contains("script"));

    let mock_ok = MockEmailProvider {
        outcome: SendOutcome::Accepted,
    };

    // Unapproved draft -> blocked
    assert!(app
        .email
        .send_approved_message(&draft.id, &mock_ok, false)
        .await
        .is_err());

    // Approve, then edit -> approval invalidated!
    app.approve_email_draft(&draft.id).await.unwrap();
    let edited = app
        .email
        .update_draft(&draft.id, "Changed subject", "Edited body", None)
        .await
        .unwrap();
    assert!(edited.approved_version_hash.is_none());
    assert!(app
        .email
        .send_approved_message(&draft.id, &mock_ok, false)
        .await
        .is_err());

    // Re-approve, test global pause -> blocked
    app.approve_email_draft(&draft.id).await.unwrap();
    assert!(app
        .email
        .send_approved_message(&draft.id, &mock_ok, true)
        .await
        .is_err());

    // Ambiguous timeout -> enters reconciliation_required and blocks blind retry
    let mock_timeout = MockEmailProvider {
        outcome: SendOutcome::AmbiguousTimeout,
    };
    let err = app
        .email
        .send_approved_message(&draft.id, &mock_timeout, false)
        .await
        .unwrap_err();
    assert!(matches!(err, domain::DomainError::ReconciliationRequired(_)));
    let err2 = app
        .email
        .send_approved_message(&draft.id, &mock_ok, false)
        .await
        .unwrap_err();
    assert!(matches!(err2, domain::DomainError::ReconciliationRequired(_)));

    // Reconcile as not sent -> approved send succeeds
    app.email
        .reconcile_message(&draft.id, false, None)
        .await
        .unwrap();
    let res = app
        .email
        .send_approved_message(&draft.id, &mock_ok, false)
        .await
        .unwrap();
    assert_eq!(res.status, SendOutcome::Accepted);
    app.shutdown().await;
}

#[tokio::test]
async fn srs_04_reply_stops_sequence_and_unsubscribe_suppresses() {
    let (_tmp, paths) = temp_paths();
    let app = AppServices::boot_in_memory(paths).await.unwrap();

    let (company, _) = app
        .company_repo
        .upsert_discovered(
            &DiscoveredCompany {
                name: "Delta Corp".into(),
                website: Some("https://delta.example".into()),
                description: None,
                industry: None,
                country: Some("US".into()),
                city: None,
                employee_range: None,
                source_url: None,
                source_type: "manual".into(),
                evidence_json: None,
            },
            None,
        )
        .await
        .unwrap();
    let contact = app
        .contacts
        .add_contact(Contact {
            id: new_id(),
            company_id: company.id,
            first_name: None,
            last_name: None,
            full_name: Some("Alex".into()),
            job_title: Some("CEO".into()),
            seniority: None,
            email: Some("alex@delta.example".into()),
            email_status: Some("verified".into()),
            phone: None,
            linkedin_url: None,
            country: Some("US".into()),
            created_at: now_iso(),
            updated_at: now_iso(),
        })
        .await
        .unwrap();

    let camp = app.create_campaign("Q1 Outreach".into(), None).await.unwrap();
    let seq = app
        .sequences
        .create_sequence(&camp.id, "3-step follow-up")
        .await
        .unwrap();
    app.sequences
        .enroll_contact(&seq.id, &contact.id)
        .await
        .unwrap();

    let thread = EmailThread {
        id: new_id(),
        contact_id: Some(contact.id.clone()),
        provider_thread_id: Some("t-1".into()),
        subject: Some("Re: Quick idea".into()),
        last_message_at: Some(now_iso()),
        status: "open".into(),
    };
    let reply = InboundMessage {
        id: new_id(),
        thread_id: thread.id.clone(),
        provider_message_id: "m-1".into(),
        sender: Some("alex@delta.example".into()),
        recipient: Some("me@agency.example".into()),
        subject: Some("Re: Quick idea".into()),
        body_text: Some("Please unsubscribe and remove me from your list.".into()),
        body_html: None,
        received_at: now_iso(),
        classification: None,
        classification_confidence: None,
        requires_review: true,
    };

    let (cat, stopped) = app.inbox.ingest_reply(&thread, reply).await.unwrap();
    assert_eq!(cat, ReplyCategory::Unsubscribe);
    assert_eq!(stopped, 1);

    let enrollments = app.sequences.list_for_contact(&contact.id).await.unwrap();
    assert_eq!(enrollments[0].status, "stopped_unsubscribe");
    assert_eq!(app.list_suppressions(10).await.unwrap().len(), 1);
    app.shutdown().await;
}

#[tokio::test]
async fn srs_05_job_idempotency_and_crash_recovery_plus_evidence_check() {
    let (_tmp, paths) = temp_paths();
    let app = AppServices::boot_in_memory(paths).await.unwrap();

    let (j1, created1) = app
        .job_repo
        .enqueue("discovery", serde_json::json!({"q":"saas"}), 5, 3, Some("idem-1"))
        .await
        .unwrap();
    let (j2, created2) = app
        .job_repo
        .enqueue("discovery", serde_json::json!({"q":"saas"}), 5, 3, Some("idem-1"))
        .await
        .unwrap();
    assert!(created1);
    assert!(!created2);
    assert_eq!(j1.id, j2.id);

    // Simulate crash: job left in `running` with expired lease
    sqlx::query("UPDATE jobs SET status = 'running', lease_until = '2020-01-01T00:00:00Z' WHERE id = ?")
        .bind(&j1.id)
        .execute(app.db.pool())
        .await
        .unwrap();
    let recovered = app.job_repo.recover_unfinished().await.unwrap();
    assert_eq!(recovered, 1);
    assert_eq!(app.job_repo.get(&j1.id).await.unwrap().status, "queued");

    // Evidence validation flags hallucinated opportunity without valid URL
    let services = app.list_services().await.unwrap();
    assert_eq!(services.len(), 6);
    let (company, _) = app
        .company_repo
        .upsert_discovered(
            &DiscoveredCompany {
                name: "Beta AI".into(),
                website: Some("https://beta.example".into()),
                description: None,
                industry: None,
                country: None,
                city: None,
                employee_range: None,
                source_url: None,
                source_type: "manual".into(),
                evidence_json: None,
            },
            None,
        )
        .await
        .unwrap();
    let mut unverified = OpportunityAssessment {
        service: "AI Agents".into(),
        problem_hypothesis: "Guessed manual ops".into(),
        evidence: vec![EvidenceClaim {
            url: "http://169.254.169.254/latest/meta-data".into(),
            observation: "invalid".into(),
            evidence_type: EvidenceType::VerifiedObservation,
        }],
        proposed_solution: "Automation".into(),
        confidence: 0.9,
        requires_human_review: false,
    };
    let opp = app
        .opportunities
        .record_assessed_opportunity(&company.id, &services[0].id, "AI Ops", &mut unverified, &[])
        .await
        .unwrap();
    assert_eq!(opp.status, "needs_review");
    assert_eq!(opp.evidence_score, 0.0);
    app.shutdown().await;
}

#[tokio::test]
async fn srs_06_database_backup_and_wal_mode() {
    let (_tmp, paths) = temp_paths();
    let db = database::Database::open_path(&paths.database_file).await.unwrap();
    assert!(db.is_wal_mode().await.unwrap());
    let backup_file = paths.backups_dir.join("test-backup.sqlite");
    db.backup_to(&backup_file).await.unwrap();
    assert!(backup_file.exists());
    assert!(std::fs::metadata(&backup_file).unwrap().len() > 0);
    db.checkpoint_and_close().await;
}

#[tokio::test]
async fn srs_07_full_workflow_composer_pkce_crm_tasks_and_health() {
    let (_tmp, paths) = temp_paths();
    let app = AppServices::boot_in_memory(paths).await.unwrap();

    // CSV import records a discovery run
    let (created, dedup) = app
        .import_companies_csv("name,website,industry,country\nZephyr AI,https://zephyr.example,AI,US\nZephyr AI,https://www.zephyr.example,AI,US\n")
        .await
        .unwrap();
    assert_eq!(created, 1);
    assert_eq!(dedup, 1);
    let runs = app.list_discovery_runs(10).await.unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].records_imported, 1);

    let company = app.list_companies(10, 0).await.unwrap().pop().unwrap();
    let contact = app
        .add_contact(
            company.id.clone(),
            "Maya Lin".into(),
            Some("Founder & CEO".into()),
            Some("maya@zephyr.example".into()),
            Some("US".into()),
        )
        .await
        .unwrap();
    assert_eq!(contact.seniority.as_deref(), Some("c_level"));

    // Template, merge fields, spam check, video thumbnail card
    let tpl = app
        .create_template(
            "Intro".into(),
            "Idea for {{company}}".into(),
            "Hi {{first_name}}, quick note about automation. Reply stop to unsubscribe.".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(tpl.name, "Intro");
    let mut vars = std::collections::HashMap::new();
    vars.insert("first_name".into(), "Maya".into());
    vars.insert("company".into(), "Zephyr AI".into());
    let rendered = app.preview_merge_fields(tpl.text_body.as_deref().unwrap(), &vars);
    assert!(rendered.contains("Hi Maya"));

    let check = app.check_draft_content("Idea for Zephyr AI", &rendered, None);
    assert!(check.has_opt_out_hint);
    assert!(check.score >= 85);

    let card = app.generate_video_card_html("Demo", "https://loom.com/share/1", "https://img.example/1.png");
    assert!(card.contains("https://loom.com/share/1"));

    // PKCE challenge generation for Gmail OAuth
    let pkce = app
        .start_gmail_oauth("client-123.apps.googleusercontent.com", "http://127.0.0.1:43210/cb", Some("me@agency.example"))
        .unwrap();
    assert!(pkce.auth_url.contains("S256"));

    // CRM deal stage transition rules (won is terminal)
    let deal = app
        .create_deal(company.id.clone(), Some(contact.id.clone()), "Automation Retainer".into(), Some(25000.0))
        .await
        .unwrap();
    let won = app.update_deal_stage(&deal.id, "won").await.unwrap();
    assert_eq!(won.stage, "won");
    assert!(app.update_deal_stage(&deal.id, "new_lead").await.is_err());

    // Tasks & notes
    let task = app.create_task("Send SOW".into()).await.unwrap();
    app.complete_task(&task.id).await.unwrap();
    assert_eq!(app.list_tasks().await.unwrap()[0].status, "completed");
    app.add_note("company".into(), company.id.clone(), "Strong fit".into()).await.unwrap();
    assert_eq!(app.list_notes("company", &company.id).await.unwrap().len(), 1);

    // Health includes macOS memory snapshot; backup succeeds on file-backed WAL database
    let health = app.get_system_health().await.unwrap();
    assert!(["normal", "warning", "critical"].contains(&health.memory_pressure.as_str()));
    let file_db = database::Database::open_path(&app.paths.database_file).await.unwrap();
    let backup_path = app.paths.backups_dir.join("wal-backup.sqlite");
    file_db.backup_to(&backup_path).await.unwrap();
    assert!(backup_path.exists());
    file_db.checkpoint_and_close().await;

    app.shutdown().await;
}

#[tokio::test]
async fn srs_08_continuous_discovery_sources_and_pause_control() {
    let (_tmp, paths) = temp_paths();
    let app = AppServices::boot_in_memory(paths).await.unwrap();

    // Save a discovery source with Keychain API key (never stored in SQLite config)
    let initial_sources = app.list_discovery_sources().await.unwrap();
    assert_eq!(initial_sources.len(), 7); // 4 zero-key + Reddit + Quora/Forums + IndieHackers/PH/YC auto-seeded!
    assert!(initial_sources.iter().any(|s| s.source_type == "reddit_intent"));

    let src = app
        .save_discovery_source(
            None,
            "Austin SaaS Places".into(),
            "google_places".into(),
            serde_json::json!({ "query": "software", "location": "Austin, US", "limit": 10 }).to_string(),
            Some("test-places-api-key".into()),
            true,
        )
        .await
        .unwrap();
    let listed = app.list_discovery_sources().await.unwrap();
    assert_eq!(listed.len(), 8);
    let saved = listed.iter().find(|s| s.id == src.id).unwrap();
    assert!(saved
        .configuration_json
        .as_deref()
        .unwrap()
        .contains("keychain_reference"));
    assert!(!saved
        .configuration_json
        .as_deref()
        .unwrap()
        .contains("test-places-api-key"));

    // Interval persists across calls
    assert_eq!(app.set_discovery_interval_secs(120).await.unwrap(), 120);
    assert_eq!(app.get_discovery_interval_secs(), 120);

    // Pause discovery independently without pausing sending or global supervisor
    app.supervisor.pause_discovery();
    let snap = app.get_worker_status().await.unwrap();
    assert!(snap.discovery_paused);
    assert!(!snap.global_paused);
    assert!(!snap.sending_paused);
    app.supervisor.resume_discovery();
    assert!(!app.get_worker_status().await.unwrap().discovery_paused);

    // Manual trigger queues durable jobs for all 8 enabled sources
    let queued = app.run_discovery_now().await.unwrap();
    assert_eq!(queued, 8);

    // Region filter updates cleanly
    let regions = app.set_discovery_regions(vec!["europe".into(), "apac".into()]).await.unwrap();
    assert_eq!(regions.len(), 2);
    let (next_m, _ind, _, _) = app.get_discovery_market_status();
    assert!(next_m.region == "europe" || next_m.region == "apac");

    app.toggle_discovery_source(&src.id, false).await.unwrap();
    assert!(!app.list_discovery_sources().await.unwrap().iter().find(|s| s.id == src.id).unwrap().enabled);
    app.delete_discovery_source(&src.id).await.unwrap();
    assert_eq!(app.list_discovery_sources().await.unwrap().len(), 7);

    // Quality gate rejects social/aggregator/spam leads and accepts strong ICP companies
    let mixed = vec![
        DiscoveredCompany {
            name: "LinkedIn Profile".into(),
            website: Some("https://www.linkedin.com/company/acme".into()),
            description: Some("Software".into()),
            industry: Some("SaaS".into()),
            country: Some("US".into()),
            city: None,
            employee_range: None,
            source_url: None,
            source_type: "google_custom_search".into(),
            evidence_json: None,
        },
        DiscoveredCompany {
            name: "Clearline Systems".into(),
            website: Some("https://clearline.example".into()),
            description: Some("B2B data pipelines and API automation for mid-market teams.".into()),
            industry: Some("Data Engineering".into()),
            country: Some("US".into()),
            city: Some("Denver".into()),
            employee_range: Some("50-150".into()),
            source_url: Some("https://search.example/clearline".into()),
            source_type: "brave_search".into(),
            evidence_json: Some("{\"rank\":1}".into()),
        },
    ];
    let policy = discovery::LeadQualityPolicy::default();
    let (accepted, created, _dedup, rejected) = app
        .discovery
        .ingest_quality_batch(&mixed, None, &policy)
        .await
        .unwrap();
    assert_eq!(created, 1);
    assert_eq!(rejected, 1);
    assert_eq!(accepted[0].name, "Clearline Systems");
    assert!(accepted[0].lead_score >= 80.0);

    app.shutdown().await;
}
