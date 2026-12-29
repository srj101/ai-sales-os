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
  queued_count: number;
  running_count: number;
  retry_wait_count: number;
  dead_letter_count: number;
  paused_count: number;
  completed_count: number;
  concurrency: WorkerConfig;
}

export interface SystemHealth {
  database_ok: boolean;
  wal_mode: boolean;
  app_data_dir: string;
  memory_budget_gb: number;
  workers_running: boolean;
  global_paused: boolean;
  sending_paused: boolean;
  local_ai_enabled: boolean;
  uptime_seconds: number;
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
  source_status: string;
  lead_score: number;
  created_at: string;
  updated_at: string;
}

export interface ServiceOffering {
  id: string;
  name: string;
  category: string;
  description: string | null;
  active: boolean;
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
