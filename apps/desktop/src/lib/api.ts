import { invoke } from "@tauri-apps/api/core";
import type {
  ActivityFeedItem,
  AgencyProfile,
  AiProviderConfig,
  Asset,
  AutopilotCandidate,
  AutopilotCycleResult,
  AutopilotStatus,
  Campaign,
  CampaignMetric,
  ClientEngagementRow,
  Company,
  ConfirmedMeetResult,
  Contact,
  ContactExportResult,
  ContentCheckResult,
  CuratedLead,
  DashboardSummary,
  Deal,
  DiscoveryMarketStatus,
  DiscoveryRun,
  DiscoverySource,
  DnsCheck,
  DomainRecord,
  EligibilityCheck,
  EmailAccount,
  EmailTemplate,
  EmailThread,
  EngagementOverview,
  EspSyncConfig,
  EspSyncResult,
  GeneratedEmailDraft,
  GoogleCalendarStatus,
  GoogleOAuthConfigStatus,
  InboundMessage,
  Job,
  Meeting,
  Note,
  OllamaStatus,
  Opportunity,
  OutboundMessage,
  OutreachAutopilotConfig,
  PipelineMetric,
  PkceChallenge,
  PostgresSyncResult,
  PostgresSyncStatus,
  ResearchEvidence,
  ResearchReport,
  Sequence,
  SequenceStep,
  SendPulseEventsSyncResult,
  ServiceOffering,
  Suppression,
  SystemHealth,
  Task,
  WebsiteSyncStatus,
  WorkerStatusSnapshot,
} from "./types";

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const EMPTY_SUMMARY: DashboardSummary = {
  new_leads: 0,
  companies_researched: 0,
  qualified_opportunities: 0,
  pending_approvals: 0,
  emails_sent: 0,
  replies_received: 0,
  positive_replies: 0,
  meetings_booked: 0,
  active_campaigns: 0,
  failed_jobs: 0,
  email_accounts_ready: 0,
  email_accounts_total: 0,
  suppressed_contacts: 0,
  global_paused: false,
  sending_paused: false,
};

const EMPTY_WORKERS: WorkerStatusSnapshot = {
  running: false,
  global_paused: false,
  sending_paused: false,
  discovery_paused: false,
  queued_count: 0,
  running_count: 0,
  retry_wait_count: 0,
  dead_letter_count: 0,
  paused_count: 0,
  completed_count: 0,
  concurrency: {
    discovery_concurrency: 2,
    crawl_concurrency: 4,
    research_concurrency: 3,
    contact_concurrency: 2,
    verification_concurrency: 2,
    ai_concurrency: 2,
    browser_concurrency: 1,
    send_concurrency: 1,
    inbox_concurrency: 2,
  },
};

const call = async <T>(cmd: string, args: Record<string, unknown> | undefined, fallback: T): Promise<T> => {
  if (!isTauri()) return fallback;
  return invoke<T>(cmd, args);
};

export const api = {
  getDashboardSummary: () => call("get_dashboard_summary", undefined, EMPTY_SUMMARY),
  getActivityFeed: (limit = 20) => call<ActivityFeedItem[]>("get_activity_feed", { limit }, []),
  getWorkerStatus: () => call("get_worker_status", undefined, EMPTY_WORKERS),
  getSystemHealth: () =>
    call<SystemHealth>("get_system_health", undefined, {
      database_ok: true,
      wal_mode: true,
      app_data_dir: "~/Library/Application Support/AISalesOS",
      memory_budget_gb: 16,
      memory_used_mb: 7200,
      memory_total_mb: 16384,
      memory_pressure: "normal",
      workers_running: false,
      global_paused: false,
      sending_paused: false,
      local_ai_enabled: false,
      playwright_available: false,
      uptime_seconds: 0,
    }),
  backupDatabaseNow: () => call<string>("backup_database_now", undefined, ""),
  listServices: () => call<ServiceOffering[]>("list_services", undefined, []),
  getCampaignMetrics: () => call<CampaignMetric[]>("get_campaign_metrics", undefined, []),
  getPipelineMetrics: () => call<PipelineMetric[]>("get_pipeline_metrics", undefined, []),

  // Discovery, Companies, Research, Opportunities
  importCompaniesCsv: (csvContent: string) =>
    call<[number, number]>("import_companies_csv", { csvContent }, [0, 0]),
  importCompaniesXlsx: (filePath: string) =>
    invoke<[number, number]>("import_companies_xlsx", { filePath }),
  listDiscoveryRuns: () => call<DiscoveryRun[]>("list_discovery_runs", { limit: 25 }, []),
  listDiscoverySources: () => call<DiscoverySource[]>("list_discovery_sources", undefined, []),
  saveDiscoverySource: (payload: {
    id?: string;
    name: string;
    sourceType: string;
    configurationJson: string;
    apiKey?: string;
    enabled: boolean;
  }) => invoke<DiscoverySource>("save_discovery_source", payload),
  toggleDiscoverySource: (id: string, enabled: boolean) =>
    invoke<void>("toggle_discovery_source", { id, enabled }),
  deleteDiscoverySource: (id: string) => invoke<void>("delete_discovery_source", { id }),
  runDiscoveryNow: () => invoke<number>("run_discovery_now"),
  getDiscoveryIntervalSecs: () => call<number>("get_discovery_interval_secs", undefined, 900),
  setDiscoveryIntervalSecs: (seconds: number) =>
    invoke<number>("set_discovery_interval_secs", { seconds }),
  getDiscoveryMarketStatus: () =>
    call<DiscoveryMarketStatus>("get_discovery_market_status", undefined, {
      next_market: {
        region: "north_america",
        country: "US",
        state_or_province: "California",
        city: "San Francisco",
        lat: 37.7749,
        lon: -122.4194,
      },
      next_industry: "software",
      regions: ["all"],
      cursor: 0,
    }),
  setDiscoveryRegions: (regions: string[]) =>
    invoke<string[]>("set_discovery_regions", { regions }),
  pauseDiscovery: () => (isTauri() ? invoke<void>("pause_discovery") : Promise.resolve()),
  resumeDiscovery: () => (isTauri() ? invoke<void>("resume_discovery") : Promise.resolve()),
  listCompanies: (limit = 50) => call<Company[]>("list_companies", { limit, offset: 0 }, []),
  searchCompanies: (query: string) => call<Company[]>("search_companies", { query, limit: 25 }, []),
  mergeCompanies: (canonicalId: string, duplicateId: string) =>
    invoke<Company>("merge_companies", { canonicalId, duplicateId }),
  startCompanyResearch: (companyId: string) =>
    call<string>("start_company_research", { companyId }, ""),
  getResearchReport: (companyId: string) =>
    call<ResearchReport | null>("get_research_report", { companyId }, null),
  listResearchEvidence: (reportId: string) =>
    call<ResearchEvidence[]>("list_research_evidence", { reportId }, []),
  listOpportunities: () => call<Opportunity[]>("list_opportunities", { limit: 50 }, []),
  approveOpportunity: (id: string) => invoke<void>("approve_opportunity", { id }),

  // Contacts & Compliance
  listContacts: (companyId?: string) =>
    call<Contact[]>("list_contacts", { companyId: companyId ?? null, limit: 100 }, []),
  listCuratedLeads: (limit = 200) =>
    call<CuratedLead[]>("list_curated_leads", { limit }, []),
  addContact: (payload: {
    companyId: string;
    fullName: string;
    jobTitle?: string;
    email?: string;
    country?: string;
  }) => invoke<Contact>("add_contact", payload),
  discoverContactsFromWebsite: (companyId: string) =>
    invoke<Contact[]>("discover_contacts_from_website", { companyId }),
  verifyContactEmail: (contactId: string, email: string) =>
    invoke<{ status: string; details_json?: string | null }>("verify_contact_email", { contactId, email }),
  checkContactEligibility: (contactId: string) =>
    invoke<EligibilityCheck>("check_contact_eligibility", { contactId, campaignId: null }),
  recordConsent: (payload: {
    contactId?: string;
    email: string;
    jurisdiction?: string;
    legalBasis: string;
    evidence: string;
  }) => invoke("record_consent", payload),
  addSuppression: (email: string, reason: string) =>
    invoke<Suppression>("add_suppression", { email, reason }),
  listSuppressions: () => call<Suppression[]>("list_suppressions", { limit: 100 }, []),
  getSendingPolicy: () => call<string>("get_sending_policy", undefined, "strict_consent"),
  setSendingPolicy: (policy: "strict_consent" | "b2b_opt_out") =>
    invoke<string>("set_sending_policy", { policy }),

  // Email Accounts, Gmail OAuth & Domains
  listEmailAccounts: () => call<EmailAccount[]>("list_email_accounts", undefined, []),
  connectSmtp: (payload: {
    emailAddress: string;
    smtpHost: string;
    smtpPort: number;
    imapHost?: string;
    imapPort?: number;
    password: string;
    dailyLimit?: number;
  }) => invoke<EmailAccount>("connect_smtp", payload),
  connectSendpulseApi: (payload: {
    emailAddress: string;
    apiKey: string;
    fromName?: string;
    dailyLimit?: number;
  }) => invoke<EmailAccount>("connect_sendpulse_api", payload),
  openExternalUrl: (url: string) =>
    isTauri() ? invoke<void>("open_external_url", { url }) : Promise.resolve(void window.open(url, "_blank")),
  connectGmailBrowser: (clientId: string, clientSecret?: string, loginHint?: string) =>
    invoke<EmailAccount>("connect_gmail_browser", { clientId, clientSecret, loginHint }),
  startGmailOauth: (clientId: string, redirectUri: string, loginHint?: string) =>
    invoke<PkceChallenge>("start_gmail_oauth", { clientId, redirectUri, loginHint }),
  finishGmailOauth: (payload: {
    emailAddress: string;
    clientId: string;
    clientSecret?: string;
    code: string;
    verifier: string;
    redirectUri: string;
  }) => invoke<EmailAccount>("finish_gmail_oauth", payload),
  testEmailAccount: (accountId: string) => invoke<boolean>("test_email_account", { accountId }),
  disconnectAccount: (accountId: string) => invoke<void>("disconnect_account", { accountId }),

  addDomain: (domainName: string) => invoke<DomainRecord>("add_domain", { domainName }),
  listDomains: () => call<DomainRecord[]>("list_domains", undefined, []),
  checkDomainDns: (domainId: string, domainName: string, selector: string) =>
    invoke<DnsCheck[]>("check_domain_dns", { domainId, domainName, selector }),
  getDomainHealth: (domainId: string) =>
    call<DnsCheck[]>("get_domain_health", { domainId }, []),

  // Campaigns, Templates, Composer & Sequences
  createCampaign: (name: string, serviceId?: string) =>
    invoke<Campaign>("create_campaign", { name, serviceId: serviceId ?? null }),
  listCampaigns: () => call<Campaign[]>("list_campaigns", undefined, []),
  approveCampaign: (id: string) => invoke<void>("approve_campaign", { id }),
  pauseCampaign: (id: string) => invoke<void>("pause_campaign", { id }),
  createTemplate: (name: string, subject: string, textBody: string, htmlBody?: string) =>
    invoke<EmailTemplate>("create_template", { name, subject, textBody, htmlBody }),
  listTemplates: () => call<EmailTemplate[]>("list_templates", undefined, []),
  createEmailDraft: (payload: {
    campaignId?: string;
    contactId: string;
    accountId: string;
    subject: string;
    textBody: string;
    htmlBody?: string;
  }) => invoke<OutboundMessage>("create_email_draft", payload),
  updateEmailDraft: (id: string, subject: string, textBody: string, htmlBody?: string) =>
    invoke<OutboundMessage>("update_email_draft", { id, subject, textBody, htmlBody }),
  listOutboundMessages: () => call<OutboundMessage[]>("list_outbound_messages", { limit: 50 }, []),
  approveEmailDraft: (id: string) => invoke<OutboundMessage>("approve_email_draft", { id }),
  queueApprovedMessage: (messageId: string) =>
    invoke<string>("queue_approved_message", { messageId }),
  reconcileSend: (messageId: string, confirmedSent: boolean) =>
    invoke<void>("reconcile_send", { messageId, confirmedSent, providerMessageId: null }),
  checkDraftContent: (subject: string, textBody: string, htmlBody?: string) =>
    call<ContentCheckResult>(
      "check_draft_content",
      { subject, textBody, htmlBody },
      { score: 100, warnings: [], has_opt_out_hint: true, word_count: textBody.split(/\s+/).filter(Boolean).length },
    ),
  generateVideoCardHtml: (title: string, videoUrl: string, thumbnailUrl: string) =>
    invoke<string>("generate_video_card_html", { title, videoUrl, thumbnailUrl }),

  createSequence: (campaignId: string, name: string) =>
    invoke<Sequence>("create_sequence", { campaignId, name }),
  listSequences: (campaignId?: string) =>
    call<Sequence[]>("list_sequences", { campaignId: campaignId ?? null }, []),
  addSequenceStep: (sequenceId: string, stepOrder: number, actionType: string, delaySeconds: number, configurationJson?: string) =>
    invoke<SequenceStep>("add_sequence_step", { sequenceId, stepOrder, actionType, delaySeconds, configurationJson: configurationJson ?? null }),
  deleteSequenceStep: (stepId: string) =>
    invoke<void>("delete_sequence_step", { stepId }),
  generateEmailDraft: (contactId: string) =>
    invoke<GeneratedEmailDraft>("generate_email_draft", { contactId }),
  generateReplyDraft: (inboundSubject: string, inboundBody: string, classification: string) =>
    invoke<GeneratedEmailDraft>("generate_reply_draft", { inboundSubject, inboundBody, classification }),
  sendTestEmail: (accountId: string, toEmail: string, subject: string, textBody: string, htmlBody?: string) =>
    invoke("send_test_email", { accountId, toEmail, subject, textBody, htmlBody: htmlBody ?? null }),
  listSequenceSteps: (sequenceId: string) =>
    call<SequenceStep[]>("list_sequence_steps", { sequenceId }, []),
  enrollContact: (sequenceId: string, contactId: string) =>
    invoke("enroll_contact", { sequenceId, contactId }),
  setSequenceActive: (sequenceId: string, active: boolean) =>
    invoke<void>("set_sequence_active", { sequenceId, active }),

  // Unified Inbox
  syncInbox: (accountId: string) => invoke<number>("sync_inbox", { accountId, limit: 20 }),
  listThreads: () => call<EmailThread[]>("list_threads", { limit: 50 }, []),
  getThreadMessages: (threadId: string) =>
    call<InboundMessage[]>("get_thread_messages", { threadId }, []),

  // CRM & Assets
  createDeal: (companyId: string, title: string, valueUsd?: number, contactId?: string) =>
    invoke<Deal>("create_deal", { companyId, contactId: contactId ?? null, title, valueUsd: valueUsd ?? null }),
  listDeals: () => call<Deal[]>("list_deals", undefined, []),
  updateDealStage: (id: string, stage: string) => invoke<Deal>("update_deal_stage", { id, stage }),
  listTasks: () => call<Task[]>("list_tasks", undefined, []),
  createTask: (title: string) => invoke<Task>("create_task", { title }),
  completeTask: (id: string) => invoke<void>("complete_task", { id }),
  addNote: (entityType: string, entityId: string, content: string) =>
    invoke<Note>("add_note", { entityType, entityId, content }),
  listNotes: (entityType: string, entityId: string) =>
    call<Note[]>("list_notes", { entityType, entityId }, []),
  listAssets: () => call<Asset[]>("list_assets", undefined, []),
  registerVideoAsset: (name: string, externalUrl: string, thumbnailPath?: string) =>
    invoke<Asset>("register_video_asset", { name, externalUrl, thumbnailPath }),
  importAssetFile: (sourcePath: string, displayName?: string) =>
    invoke<Asset>("import_asset_file", { sourcePath, displayName }),
  scheduleMeeting: (payload: {
    title: string;
    scheduledAt: string;
    durationMinutes: number;
    contactId?: string;
    dealId?: string;
    meetingUrl?: string;
    notes?: string;
  }) => invoke<Meeting>("schedule_meeting", payload),
  listMeetings: () => call<Meeting[]>("list_meetings", undefined, []),
  updateMeetingStatus: (id: string, status: string) =>
    invoke<Meeting>("update_meeting_status", { id, status }),
  deleteMeeting: (id: string) => invoke<void>("delete_meeting", { id }),
  exportMeetingIcs: (meetingId: string) =>
    invoke<[string, string]>("export_meeting_ics", { meetingId }),
  getBookingLink: () => call<string | null>("get_booking_link", undefined, null),
  setBookingLink: (url: string) => invoke<void>("set_booking_link", { url }),

  // Jobs & System
  listJobs: (limit = 25) => call<Job[]>("list_jobs", { limit }, []),
  retryJob: (id: string) => invoke<void>("retry_job", { id }),
  cancelJob: (id: string) => invoke<void>("cancel_job", { id }),
  pauseAll: () => (isTauri() ? invoke<void>("pause_all") : Promise.resolve()),
  resumeAll: () => (isTauri() ? invoke<void>("resume_all") : Promise.resolve()),
  pauseSending: () => (isTauri() ? invoke<void>("pause_sending") : Promise.resolve()),
  resumeSending: () => (isTauri() ? invoke<void>("resume_sending") : Promise.resolve()),
  listAiProviders: () => call<AiProviderConfig[]>("list_ai_providers", undefined, []),
  saveAiProvider: (payload: {
    name: string;
    providerType: string;
    baseUrl?: string;
    defaultModel?: string;
    apiKey?: string;
    isLocal: boolean;
    enabled: boolean;
  }) => invoke<AiProviderConfig>("save_ai_provider", payload),
  testAiProvider: (id: string) => invoke<string>("test_ai_provider", { id }),
  deleteAiProvider: (id: string) => invoke<void>("delete_ai_provider", { id }),
  setLocalAiEnabled: (enabled: boolean) => invoke<void>("set_local_ai_enabled", { enabled }),
  getOllamaStatus: () =>
    call<OllamaStatus>("get_ollama_status", undefined, {
      installed: false,
      binary_path: null,
      running: false,
      managed_by_app: false,
      models: [],
      auto_start_enabled: false,
    }),
  startOllamaNow: () => invoke<OllamaStatus>("start_ollama_now"),
  stopOllamaNow: () => invoke<OllamaStatus>("stop_ollama_now"),
  getAgencyProfile: () => call<AgencyProfile | null>("get_agency_profile", undefined, null),
  saveAgencyProfile: (payload: {
    name: string;
    website?: string;
    description?: string;
    positioning?: string;
  }) => invoke<AgencyProfile>("save_agency_profile", payload),
  updateService: (payload: {
    id: string;
    description?: string;
    idealCustomerProfile?: string;
    pricingGuidance?: string;
    proofPointsJson?: string;
  }) => invoke<void>("update_service", payload),
  saveDiscoveryApiKey: (sourceType: string, name: string, apiKey: string) =>
    invoke<DiscoverySource>("save_discovery_api_key", { sourceType, name, apiKey }),
  saveGoogleCseConfig: (apiKey: string, searchEngineId: string) =>
    invoke<DiscoverySource>("save_google_cse_config", { apiKey, searchEngineId }),

  // Export & External ESP Sync
  exportContactsCsv: (segment: string, format: string, includeSuppressed = false) =>
    invoke<ContactExportResult>("export_contacts_csv", {
      segment,
      format,
      includeSuppressed,
    }),
  getEspSyncConfig: () =>
    call<EspSyncConfig>("get_esp_sync_config", undefined, {
      mailchimp_configured: false,
      mailchimp_list_id: null,
      sendpulse_configured: false,
      sendpulse_book_id: null,
      webhook_configured: false,
      webhook_url: null,
    }),
  saveEspSyncConfig: (payload: {
    mailchimpApiKey?: string;
    mailchimpListId?: string;
    sendpulseClientId?: string;
    sendpulseClientSecret?: string;
    sendpulseBookId?: string;
    webhookUrl?: string;
    webhookToken?: string;
  }) => invoke<EspSyncConfig>("save_esp_sync_config", payload),
  syncContactsToMailchimp: (segment: string, tag?: string) =>
    invoke<EspSyncResult>("sync_contacts_to_mailchimp", { segment, tag: tag ?? null }),
  syncContactsToSendpulse: (segment: string) =>
    invoke<EspSyncResult>("sync_contacts_to_sendpulse", { segment }),
  syncContactsToWebhook: (segment: string) =>
    invoke<EspSyncResult>("sync_contacts_to_webhook", { segment }),
  getPostgresSyncStatus: () =>
    call<PostgresSyncStatus>("get_postgres_sync_status", undefined, {
      configured: false,
      auto_sync_enabled: true,
      host_preview: null,
      last_sync_at: null,
      last_error: null,
      companies_synced: 0,
      contacts_synced: 0,
      opportunities_synced: 0,
      total_rows_synced: 0,
    }),
  savePostgresSyncConfig: (postgresUrl?: string, autoSyncEnabled?: boolean) =>
    invoke<PostgresSyncStatus>("save_postgres_sync_config", {
      postgresUrl: postgresUrl ?? null,
      autoSyncEnabled: autoSyncEnabled ?? null,
    }),
  syncToPostgresNow: () => invoke<PostgresSyncResult>("sync_to_postgres_now"),
  restoreFromPostgresNow: () => invoke<PostgresSyncResult>("restore_from_postgres_now"),
  getWebsiteSyncStatus: () =>
    call<WebsiteSyncStatus>("get_website_sync_status", undefined, {
      configured: false,
      site_url: "https://cogwright.online",
      last_sync_at: null,
      last_error: null,
      synced_count: 0,
    }),
  syncWebsiteMeetingsNow: () => invoke<number>("sync_website_meetings_now"),
  syncSendpulseEventsNow: () => invoke<SendPulseEventsSyncResult>("sync_sendpulse_events_now"),
  getEngagementOverview: () =>
    call<EngagementOverview>("get_engagement_overview", undefined, {
      sync_configured: false,
      webhook_endpoint: "https://cogwright.online/api/sendpulse-webhook?token=<Keychain>",
      last_sync_at: null,
      last_error: null,
      total_events: 0,
      total_clients_tracked: 0,
      sent: 0,
      delivered: 0,
      opened: 0,
      clicked: 0,
      replied: 0,
      bounced: 0,
      soft_bounced: 0,
      unsubscribed: 0,
      complaints: 0,
      interested_count: 0,
      engaged_count: 0,
      ignoring_count: 0,
      dnd_count: 0,
      suppressed_count: 0,
      open_rate_pct: 0,
      click_rate_pct: 0,
      reply_rate_pct: 0,
      bounce_rate_pct: 0,
    }),
  listClientEngagement: (stateFilter: string, limit = 250) =>
    call<ClientEngagementRow[]>("list_client_engagement", { stateFilter, limit }, []),
  getAutopilotStatus: () =>
    call<AutopilotStatus>("get_autopilot_status", undefined, {
      config: {
        enabled: false,
        warmup_start_date: null,
        week1_daily_cap: 20,
        ramp_weekly_step: 10,
        max_daily_cap: 100,
        monthly_provider_cap: 12000,
        min_spacing_minutes: 20,
        one_per_company: true,
        send_window_start_utc: 13,
        send_window_end_utc: 21,
        auto_reply_mode: "draft_only",
      },
      sender_email: null,
      reply_inbox_connected: false,
      reply_inbox_mode: "Not connected",
      warmup_week: 1,
      effective_daily_cap: 20,
      sent_today: 0,
      sent_this_month: 0,
      remaining_today: 20,
      eligible_pool_count: 0,
      last_send_at: null,
      last_cycle_at: null,
      last_note: null,
      replies_drafted: 0,
      in_send_window: false,
    }),
  saveAutopilotConfig: (config: OutreachAutopilotConfig) =>
    invoke<AutopilotStatus>("save_autopilot_config", { config }),
  previewAutopilotCandidates: (limit = 15) =>
    call<AutopilotCandidate[]>("preview_autopilot_candidates", { limit }, []),
  runAutopilotCycleNow: () => invoke<AutopilotCycleResult>("run_autopilot_cycle_now"),
  syncInboundRepliesNow: () => invoke<number>("sync_inbound_replies_now"),
  sendThreadReply: (payload: {
    threadId: string;
    accountId: string;
    toEmail: string;
    subject: string;
    textBody: string;
    htmlBody?: string;
  }) => invoke("send_thread_reply", { ...payload, htmlBody: payload.htmlBody ?? null }),
  getGoogleOauthConfig: () =>
    call<GoogleOAuthConfigStatus>("get_google_oauth_config", undefined, {
      configured: false,
      client_id_preview: null,
      has_secret: false,
      source: "none",
    }),
  saveGoogleOauthConfig: (clientId: string, clientSecret?: string) =>
    invoke<GoogleOAuthConfigStatus>("save_google_oauth_config", {
      clientId,
      clientSecret: clientSecret ?? null,
    }),
  getGoogleCalendarStatus: () =>
    call<GoogleCalendarStatus>("get_google_calendar_status", undefined, {
      connected: false,
      calendar_email: null,
      note: "Connect Google Calendar OAuth to auto-create Meet rooms and send invites/reminders.",
    }),
  connectGoogleCalendarBrowser: (clientId?: string, clientSecret?: string, loginHint?: string) =>
    invoke<GoogleCalendarStatus>("connect_google_calendar_browser", {
      clientId: clientId ?? null,
      clientSecret: clientSecret ?? null,
      loginHint: loginHint ?? null,
    }),
  confirmMeetingWithGoogleMeet: (meetingId: string) =>
    invoke<ConfirmedMeetResult>("confirm_meeting_with_google_meet", { meetingId }),
  disconnectGoogleCalendar: () => invoke<void>("disconnect_google_calendar"),
};
