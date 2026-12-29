import { invoke } from "@tauri-apps/api/core";
import type {
  Company,
  DashboardSummary,
  Job,
  ServiceOffering,
  SystemHealth,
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

export const api = {
  async getDashboardSummary(): Promise<DashboardSummary> {
    if (!isTauri()) return EMPTY_SUMMARY;
    return invoke<DashboardSummary>("get_dashboard_summary");
  },
  async getWorkerStatus(): Promise<WorkerStatusSnapshot> {
    if (!isTauri()) return EMPTY_WORKERS;
    return invoke<WorkerStatusSnapshot>("get_worker_status");
  },
  async getSystemHealth(): Promise<SystemHealth> {
    if (!isTauri()) {
      return {
        database_ok: true,
        wal_mode: true,
        app_data_dir: "~/Library/Application Support/AISalesOS",
        memory_budget_gb: 16,
        workers_running: false,
        global_paused: false,
        sending_paused: false,
        local_ai_enabled: false,
        uptime_seconds: 0,
      };
    }
    return invoke<SystemHealth>("get_system_health");
  },
  async listServices(): Promise<ServiceOffering[]> {
    if (!isTauri()) return [];
    return invoke<ServiceOffering[]>("list_services");
  },
  async listCompanies(limit = 50): Promise<Company[]> {
    if (!isTauri()) return [];
    return invoke<Company[]>("list_companies", { limit, offset: 0 });
  },
  async searchCompanies(query: string): Promise<Company[]> {
    if (!isTauri()) return [];
    return invoke<Company[]>("search_companies", { query, limit: 25 });
  },
  async importCompaniesCsv(csvContent: string): Promise<[number, number]> {
    if (!isTauri()) return [0, 0];
    return invoke<[number, number]>("import_companies_csv", { csvContent });
  },
  async startCompanyResearch(companyId: string): Promise<string> {
    if (!isTauri()) return "";
    return invoke<string>("start_company_research", { companyId });
  },
  async listJobs(limit = 25): Promise<Job[]> {
    if (!isTauri()) return [];
    return invoke<Job[]>("list_jobs", { limit });
  },
  async pauseAll(): Promise<void> {
    if (!isTauri()) return;
    await invoke("pause_all");
  },
  async resumeAll(): Promise<void> {
    if (!isTauri()) return;
    await invoke("resume_all");
  },
  async pauseSending(): Promise<void> {
    if (!isTauri()) return;
    await invoke("pause_sending");
  },
  async resumeSending(): Promise<void> {
    if (!isTauri()) return;
    await invoke("resume_sending");
  },
};
