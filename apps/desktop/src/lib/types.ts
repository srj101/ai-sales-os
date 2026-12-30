export interface DashboardSummary {
  new_leads: number;
  companies_researched: number;
  qualified_opportunities: number;
  pending_approvals: number;
  emails_sent: number;
  replies_received: number;
  positive_replies: number;
  meetings_booked: number;
  active_campaigns: number;
  failed_jobs: number;
  email_accounts_ready: number;
  email_accounts_total: number;
  suppressed_contacts: number;
  global_paused: boolean;
  sending_paused: boolean;
}

export interface ActivityFeedItem {
  id: string;
  action: string;
  entity_type: string | null;
  entity_id: string | null;
  details_json: string | null;
  created_at: string;
}

export interface WorkerConfig {
  discovery_concurrency: number;
  crawl_concurrency: number;
  research_concurrency: number;
  contact_concurrency: number;
  verification_concurrency: number;
  ai_concurrency: number;
  browser_concurrency: number;
  send_concurrency: number;
  inbox_concurrency: number;
}

export interface WorkerStatusSnapshot {
  running: boolean;
  global_paused: boolean;
  sending_paused: boolean;
  discovery_paused: boolean;
  queued_count: number;
  running_count: number;
  retry_wait_count: number;
  dead_letter_count: number;
  paused_count: number;
  completed_count: number;
  concurrency: WorkerConfig;
}

export interface DiscoverySource {
  id: string;
  name: string;
  source_type: string;
  configuration_json: string | null;
  enabled: boolean;
  last_run_at: string | null;
  created_at: string;
}

export interface DiscoveryMarketStatus {
  next_market: {
    region: string;
    country: string;
    state_or_province: string;
    city: string;
    lat: number;
    lon: number;
  };
  next_industry: string;
  regions: string[];
  cursor: number;
}

export interface SystemHealth {
  database_ok: boolean;
  wal_mode: boolean;
  app_data_dir: string;
  memory_budget_gb: number;
  memory_used_mb: number | null;
  memory_total_mb: number | null;
  memory_pressure: string;
  workers_running: boolean;
  global_paused: boolean;
  sending_paused: boolean;
  local_ai_enabled: boolean;
  playwright_available: boolean;
  uptime_seconds: number;
}

export interface DiscoveryRun {
  id: string;
  source_id: string | null;
  status: string;
  started_at: string | null;
  completed_at: string | null;
  records_found: number;
  records_imported: number;
  error_message: string | null;
}

export interface Company {
  id: string;
  name: string;
  normalized_name: string;
  website: string | null;
  primary_domain: string | null;
  description: string | null;
  industry: string | null;
  country: string | null;
  city: string | null;
  employee_range: string | null;
  phone: string | null;
  primary_email: string | null;
  collection_source: string | null;
  business_summary: string | null;
  pain_point: string | null;
  pitch_summary: string | null;
  buyer_reason: string | null;
  source_status: string;
  lead_score: number;
  created_at: string;
  updated_at: string;
}

export interface ResearchReport {
  id: string;
  company_id: string;
  status: string;
  summary: string | null;
  business_model: string | null;
  created_at: string;
  completed_at: string | null;
}

export interface ResearchEvidence {
  id: string;
  report_id: string;
  finding_type: string;
  statement: string;
  source_url: string;
  excerpt: string | null;
  confidence: number | null;
  evidence_type: string;
  captured_at: string;
}

export interface Opportunity {
  id: string;
  company_id: string;
  service_id: string;
  title: string;
  problem_hypothesis: string | null;
  proposed_solution: string | null;
  relevance_score: number;
  evidence_score: number;
  estimated_value: string | null;
  status: string;
  created_at: string;
  updated_at: string;
}

export interface Contact {
  id: string;
  company_id: string;
  full_name: string | null;
  job_title: string | null;
  seniority: string | null;
  email: string | null;
  email_status: string | null;
  phone: string | null;
  linkedin_url: string | null;
  country: string | null;
  created_at: string;
  updated_at: string;
}

export interface OllamaStatus {
  installed: boolean;
  binary_path: string | null;
  running: boolean;
  managed_by_app: boolean;
  models: string[];
  auto_start_enabled: boolean;
}

export interface CuratedLead {
  contact_id: string;
  company_id: string;
  company_name: string;
  company_domain: string | null;
  company_score: number;
  company_status: string;
  industry: string | null;
  city: string | null;
  country: string | null;
  employee_range: string | null;
  collection_source: string | null;
  pain_point: string | null;
  pitch_summary: string | null;
  full_name: string | null;
  job_title: string | null;
  seniority: string | null;
  email: string | null;
  phone: string | null;
  linkedin_url: string | null;
  email_status: string;
  bounce_risk: string | null;
  is_role_based: boolean;
  catch_all: boolean;
  eligibility_result: string | null;
  jurisdiction: string | null;
  legal_basis: string | null;
  eligibility_reason: string | null;
  is_suppressed: boolean;
  signal: "green" | "yellow" | "red" | "linkedin";
  readiness_label: string;
}

export interface ContactExportResult {
  path: string;
  filename: string;
  row_count: number;
  csv: string;
}

export interface EspSyncConfig {
  mailchimp_configured: boolean;
  mailchimp_list_id: string | null;
  sendpulse_configured: boolean;
  sendpulse_book_id: string | null;
  webhook_configured: boolean;
  webhook_url: string | null;
}

export interface EspSyncResult {
  provider: string;
  attempted: number;
  synced: number;
  failed: number;
  skipped: number;
  errors: string[];
}

export interface PostgresSyncStatus {
  configured: boolean;
  auto_sync_enabled: boolean;
  host_preview: string | null;
  last_sync_at: string | null;
  last_error: string | null;
  companies_synced: number;
  contacts_synced: number;
  opportunities_synced: number;
  total_rows_synced: number;
}

export interface PostgresSyncResult {
  companies: number;
  contacts: number;
  opportunities: number;
  research_reports: number;
  email_verifications: number;
  eligibility_checks: number;
  consent_records: number;
  suppressions: number;
  crm_rows: number;
  total_rows: number;
  synced_at: string;
}

export interface WebsiteSyncStatus {
  configured: boolean;
  site_url: string;
  last_sync_at: string | null;
  last_error: string | null;
  synced_count: number;
}

export interface SendPulseEventsSyncResult {
  fetched: number;
  inserted: number;
  auto_suppressed: number;
  last_remote_id: number;
  synced_at: string;
}

export interface EngagementOverview {
  sync_configured: boolean;
  webhook_endpoint: string;
  last_sync_at: string | null;
  last_error: string | null;
  total_events: number;
  total_clients_tracked: number;
  sent: number;
  delivered: number;
  opened: number;
  clicked: number;
  replied: number;
  bounced: number;
  soft_bounced: number;
  unsubscribed: number;
  complaints: number;
  interested_count: number;
  engaged_count: number;
  ignoring_count: number;
  dnd_count: number;
  suppressed_count: number;
  open_rate_pct: number;
  click_rate_pct: number;
  reply_rate_pct: number;
  bounce_rate_pct: number;
}

export interface ClientEngagementRow {
  contact_id: string;
  full_name: string;
  job_title: string | null;
  email: string | null;
  company_name: string;
  country: string | null;
  state: string;
  sent_count: number;
  open_count: number;
  click_count: number;
  reply_count: number;
  bounce_count: number;
  soft_bounce_count: number;
  last_contacted_at: string | null;
  last_event_type: string | null;
  last_event_at: string | null;
  what_they_want: string | null;
  budget: string | null;
  do_not_disturb: boolean;
  dnd_reason: string | null;
}

export interface OutreachAutopilotConfig {
  enabled: boolean;
  warmup_start_date: string | null;
  week1_daily_cap: number;
  ramp_weekly_step: number;
  max_daily_cap: number;
  monthly_provider_cap: number;
  min_spacing_minutes: number;
  one_per_company: boolean;
  send_window_start_utc: number;
  send_window_end_utc: number;
  auto_reply_mode: string;
}

export interface AutopilotCandidate {
  contact_id: string;
  company_id: string;
  full_name: string;
  job_title: string | null;
  email: string;
  company_name: string;
  country: string | null;
  opp_title: string;
  opp_status: string;
  relevance_score: number;
}

export interface AutopilotStatus {
  config: OutreachAutopilotConfig;
  sender_email: string | null;
  reply_inbox_connected: boolean;
  reply_inbox_mode: string;
  warmup_week: number;
  effective_daily_cap: number;
  sent_today: number;
  sent_this_month: number;
  remaining_today: number;
  eligible_pool_count: number;
  last_send_at: string | null;
  last_cycle_at: string | null;
  last_note: string | null;
  replies_drafted: number;
  in_send_window: boolean;
}

export interface AutopilotCycleResult {
  action: string;
  sent_to: string | null;
  subject: string | null;
  replies_drafted: number;
  auto_suppressed: number;
  note: string;
}

export interface GoogleCalendarStatus {
  connected: boolean;
  calendar_email: string | null;
  note: string;
}

export interface GoogleOAuthConfigStatus {
  configured: boolean;
  client_id_preview: string | null;
  has_secret: boolean;
  source: string;
}

export interface ConfirmedMeetResult {
  meeting_id: string;
  status: string;
  meet_url: string | null;
  calendar_event_id: string | null;
  attendee_email: string | null;
  invites_sent: boolean;
  note: string;
}

export interface EligibilityCheck {
  id: string;
  contact_id: string;
  result: string;
  jurisdiction: string | null;
  legal_basis: string | null;
  reason: string | null;
  checked_at: string;
}

export interface Suppression {
  id: string;
  email_normalized: string;
  reason: string;
  source: string | null;
  created_at: string;
}

export interface EmailAccount {
  id: string;
  email_address: string;
  provider_type: string;
  auth_type: string;
  keychain_reference: string | null;
  smtp_host: string | null;
  smtp_port: number | null;
  imap_host: string | null;
  imap_port: number | null;
  status: string;
  daily_limit: number | null;
  created_at: string;
}

export interface PkceChallenge {
  verifier: string;
  challenge: string;
  state: string;
  auth_url: string;
}

export interface DomainRecord {
  id: string;
  domain_name: string;
  status: string;
  created_at: string;
}

export interface DnsCheck {
  id: string;
  domain_id: string;
  record_type: string;
  record_name: string | null;
  expected_value: string | null;
  observed_value: string | null;
  status: string;
  checked_at: string;
}

export interface Campaign {
  id: string;
  name: string;
  status: string;
  service_id: string | null;
  sender_account_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface EmailTemplate {
  id: string;
  name: string;
  subject: string | null;
  html_body: string | null;
  text_body: string | null;
  version: number;
  created_at: string;
}

export interface OutboundMessage {
  id: string;
  campaign_id: string | null;
  contact_id: string;
  account_id: string;
  subject: string | null;
  html_body: string | null;
  text_body: string | null;
  status: string;
  approved_version_hash: string | null;
  approved_at: string | null;
  sent_at: string | null;
  created_at: string;
}

export interface ContentCheckResult {
  score: number;
  warnings: string[];
  has_opt_out_hint: boolean;
  word_count: number;
}

export interface Sequence {
  id: string;
  campaign_id: string;
  name: string;
  active: boolean;
  created_at: string;
}

export interface SequenceStep {
  id: string;
  sequence_id: string;
  step_order: number;
  action_type: string;
  delay_seconds: number;
}

export interface EmailThread {
  id: string;
  contact_id: string | null;
  subject: string | null;
  last_message_at: string | null;
  status: string;
}

export interface InboundMessage {
  id: string;
  thread_id: string;
  sender: string | null;
  subject: string | null;
  body_text: string | null;
  received_at: string;
  classification: string | null;
  classification_confidence: number | null;
  requires_review: boolean;
}

export interface Deal {
  id: string;
  company_id: string;
  contact_id: string | null;
  title: string;
  stage: string;
  value_usd: number | null;
  created_at: string;
  updated_at: string;
}

export interface Task {
  id: string;
  title: string;
  status: string;
  priority: number;
  created_at: string;
}

export interface Meeting {
  id: string;
  deal_id: string | null;
  contact_id: string | null;
  title: string;
  scheduled_at: string;
  duration_minutes: number;
  meeting_url: string | null;
  status: string;
  notes: string | null;
  created_at: string;
}

export interface Note {
  id: string;
  entity_type: string;
  entity_id: string;
  content: string;
  created_at: string;
}

export interface Asset {
  id: string;
  name: string;
  asset_type: string;
  file_path: string | null;
  external_url: string | null;
  thumbnail_path: string | null;
  mime_type: string | null;
  size_bytes: number | null;
  sha256: string | null;
  created_at: string;
}

export interface AgencyProfile {
  id: string;
  name: string;
  website: string | null;
  description: string | null;
  positioning: string | null;
  created_at: string;
  updated_at: string;
}

export interface GeneratedEmailDraft {
  subject: string;
  text_body: string;
  html_body: string;
  critic_notes: string[];
  used_provider: string;
}

export interface ServiceOffering {
  id: string;
  name: string;
  category: string;
  description: string | null;
  ideal_customer_profile: string | null;
  pricing_guidance: string | null;
  proof_points_json: string | null;
  active: boolean;
}

export interface AiProviderConfig {
  id: string;
  name: string;
  provider_type: string;
  base_url: string | null;
  default_model: string | null;
  keychain_reference: string | null;
  is_local: boolean;
  enabled: boolean;
  created_at: string;
}

export interface Job {
  id: string;
  job_type: string;
  status: string;
  priority: number;
  attempts: number;
  max_attempts: number;
  last_error: string | null;
  created_at: string;
}

export interface CampaignMetric {
  campaign_id: string;
  name: string;
  targets_count: number;
  sent_count: number;
  bounced_count: number;
  reply_count: number;
}

export interface PipelineMetric {
  stage: string;
  deal_count: number;
  total_value_usd: number;
}

export type NavKey =
  | "overview"
  | "discovery"
  | "companies"
  | "opportunities"
  | "contacts"
  | "campaigns"
  | "inbox"
  | "pipeline"
  | "meetings"
  | "accounts"
  | "domains"
  | "assets"
  | "analytics"
  | "settings";
