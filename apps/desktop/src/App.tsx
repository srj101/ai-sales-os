import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  BarChart3,
  Building2,
  FolderOpen,
  Globe,
  Inbox,
  Kanban,
  LayoutDashboard,
  Mail,
  OctagonX,
  Pause,
  Play,
  Radar,
  Search,
  Send,
  Settings,
  Sparkles,
  Users,
  PanelLeftClose,
  PanelLeftOpen,
} from "lucide-react";
import { api, isTauri } from "./lib/api";
import type {
  Company,
  DashboardSummary,
  Job,
  ServiceOffering,
  SystemHealth,
  WorkerStatusSnapshot,
} from "./lib/types";

type NavKey =
  | "overview"
  | "discovery"
  | "companies"
  | "opportunities"
  | "contacts"
  | "campaigns"
  | "inbox"
  | "pipeline"
  | "accounts"
  | "domains"
  | "assets"
  | "analytics"
  | "settings";

const NAV_ITEMS: { key: NavKey; label: string; sub: string; icon: typeof LayoutDashboard }[] = [
  { key: "overview", label: "Overview", sub: "Jobs & health", icon: LayoutDashboard },
  { key: "discovery", label: "Lead Discovery", sub: "Sources & imports", icon: Radar },
  { key: "companies", label: "Companies", sub: "Profiles & research", icon: Building2 },
  { key: "opportunities", label: "Opportunities", sub: "Service fit & proof", icon: Sparkles },
  { key: "contacts", label: "Contacts", sub: "Decision-makers", icon: Users },
  { key: "campaigns", label: "Campaigns", sub: "Drafts & sequences", icon: Send },
  { key: "inbox", label: "Unified Inbox", sub: "Replies & triage", icon: Inbox },
  { key: "pipeline", label: "Sales Pipeline", sub: "Deals & tasks", icon: Kanban },
  { key: "accounts", label: "Email Accounts", sub: "Gmail & SMTP", icon: Mail },
  { key: "domains", label: "Domains", sub: "DNS & health", icon: Globe },
  { key: "assets", label: "Asset Library", sub: "Portfolio & media", icon: FolderOpen },
  { key: "analytics", label: "Analytics", sub: "Performance", icon: BarChart3 },
];

export default function App() {
  const [active, setActive] = useState<NavKey>("overview");
  const [collapsed, setCollapsed] = useState(false);
  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [workers, setWorkers] = useState<WorkerStatusSnapshot | null>(null);
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [companies, setCompanies] = useState<Company[]>([]);
  const [services, setServices] = useState<ServiceOffering[]>([]);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [csvDraft, setCsvDraft] = useState("name,website,industry,country,city\n");
  const [notice, setNotice] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    const [s, w, h, c, svc, j] = await Promise.all([
      api.getDashboardSummary(),
      api.getWorkerStatus(),
      api.getSystemHealth(),
      searchQuery.trim() ? api.searchCompanies(searchQuery) : api.listCompanies(50),
      api.listServices(),
      api.listJobs(25),
    ]);
    setSummary(s);
    setWorkers(w);
    setHealth(h);
    setCompanies(c);
    setServices(svc);
    setJobs(j);
  }, [searchQuery]);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, 5000);
    return () => clearInterval(timer);
  }, [refresh]);

  const toggleGlobalPause = async () => {
    if (workers?.global_paused) {
      await api.resumeAll();
      setNotice("Workers resumed.");
    } else {
      await api.pauseAll();
      setNotice("Emergency stop engaged: all new jobs paused.");
    }
    await refresh();
  };

  const toggleSendingPause = async () => {
    if (workers?.sending_paused) {
      await api.resumeSending();
      setNotice("Outbound sending resumed.");
    } else {
      await api.pauseSending();
      setNotice("Outbound sending paused; research continues.");
    }
    await refresh();
  };

  const handleImportCsv = async () => {
    try {
      const [created, dedup] = await api.importCompaniesCsv(csvDraft);
      setNotice(`Imported ${created} new companies (${dedup} deduplicated).`);
      await refresh();
    } catch (err) {
      setNotice(`Import failed: ${String(err)}`);
    }
  };

  const handleResearch = async (companyId: string) => {
    try {
      const jobId = await api.startCompanyResearch(companyId);
      setNotice(jobId ? `Queued research job ${jobId.slice(0, 8)}.` : "Preview mode: desktop runtime required.");
      await refresh();
    } catch (err) {
      setNotice(`Could not queue research: ${String(err)}`);
    }
  };

  const currentNav = NAV_ITEMS.find((n) => n.key === active);
  const paused = workers?.global_paused ?? false;
  const sendingPaused = workers?.sending_paused ?? false;

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-canvas text-ink font-sans">
      {/* Collapsible Sidebar */}
      <aside
        className={`flex shrink-0 flex-col border-r border-hairline bg-sidebar transition-all duration-150 ${
          collapsed ? "w-16" : "w-60"
        }`}
      >
        <div className="flex h-14 items-center justify-between border-b border-hairline px-3">
          {!collapsed && (
            <div className="min-w-0">
              <div className="truncate text-sm font-semibold tracking-tight">AI Sales OS</div>
              <div className="font-mono text-[10px] uppercase tracking-wider text-muted">
                Local · Mac mini
              </div>
            </div>
          )}
          <button
            onClick={() => setCollapsed((v) => !v)}
            className="rounded p-1.5 text-muted hover:bg-white/70 hover:text-ink"
            title={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          >
            {collapsed ? <PanelLeftOpen size={16} /> : <PanelLeftClose size={16} />}
          </button>
        </div>

        <nav className="flex-1 space-y-0.5 overflow-y-auto p-2">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = active === item.key;
            return (
              <button
                key={item.key}
                onClick={() => setActive(item.key)}
                className={`flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-left text-xs transition ${
                  isActive
                    ? "bg-surface font-medium text-accent border border-hairline"
                    : "border border-transparent text-ink/80 hover:bg-white/60 hover:text-ink"
                }`}
                title={item.label}
              >
                <Icon size={15} className={isActive ? "text-accent shrink-0" : "text-muted shrink-0"} />
                {!collapsed && (
                  <div className="min-w-0">
                    <div className="truncate leading-tight">{item.label}</div>
                    <div className="truncate text-[10px] text-muted">{item.sub}</div>
                  </div>
                )}
              </button>
            );
          })}
        </nav>

        {/* Runtime Status Footer */}
        <div className="space-y-2 border-t border-hairline p-2.5">
          {!collapsed && (
            <div className="rounded-md border border-hairline bg-surface px-2.5 py-2 text-[11px]">
              <div className="flex items-center justify-between">
                <span className="flex items-center gap-1.5 font-medium">
                  <span
                    className={`h-2 w-2 rounded-full ${
                      paused
                        ? "bg-red-700"
                        : workers?.running
                          ? "bg-teal-700"
                          : "bg-amber-600"
                    }`}
                  />
                  {paused ? "Global pause" : workers?.running ? "Workers active" : "Preview mode"}
                </span>
                <span className="font-mono text-[10px] text-muted tabular-nums">
                  {health?.memory_budget_gb ?? 16} GB
                </span>
              </div>
              <div className="mt-1 font-mono text-[10px] text-muted">
                Runs only while open · WAL
              </div>
            </div>
          )}
          <button
            onClick={() => setActive("settings")}
            className={`flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-xs ${
              active === "settings"
                ? "bg-surface font-medium text-accent border border-hairline"
                : "text-muted hover:bg-white/60 hover:text-ink"
            }`}
          >
            <Settings size={14} />
            {!collapsed && <span>Settings & AI</span>}
          </button>
        </div>
      </aside>

      {/* Main Workspace */}
      <div className="flex min-w-0 flex-1 flex-col">
        {/* Top Control Bar with persistent Emergency Stop */}
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-hairline bg-surface px-5">
          <div className="flex items-center gap-3 min-w-0">
            <h1 className="text-sm font-semibold tracking-tight">
              {currentNav?.label ?? "Settings & AI"}
            </h1>
            {!isTauri() && (
              <span className="rounded border border-amber-300 bg-amber-50 px-2 py-0.5 font-mono text-[10px] text-amber-800">
                browser preview
              </span>
            )}
            {notice && (
              <span className="truncate text-xs text-muted">{notice}</span>
            )}
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={toggleSendingPause}
              className={`flex items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-xs font-medium transition ${
                sendingPaused
                  ? "border-amber-300 bg-amber-50 text-amber-800"
                  : "border-hairline bg-canvas text-ink hover:bg-sidebar"
              }`}
            >
              {sendingPaused ? <Play size={13} /> : <Pause size={13} />}
              {sendingPaused ? "Resume sending" : "Pause sending"}
            </button>
            <button
              onClick={toggleGlobalPause}
              className={`flex items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-semibold transition ${
                paused
                  ? "border-teal-700 bg-teal-700 text-white hover:bg-teal-800"
                  : "border-red-700 bg-red-700 text-white hover:bg-red-800"
              }`}
            >
              {paused ? <Play size={13} /> : <OctagonX size={13} />}
              {paused ? "Resume all" : "Emergency stop"}
            </button>
          </div>
        </header>

        {/* Scrollable Content */}
        <main className="flex-1 overflow-y-auto p-5">
          {active === "overview" && (
            <div className="space-y-5">
              <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
                {[
                  { label: "New leads", value: summary?.new_leads ?? 0 },
                  { label: "Companies researched", value: summary?.companies_researched ?? 0 },
                  { label: "Qualified opportunities", value: summary?.qualified_opportunities ?? 0 },
                  { label: "Pending approvals", value: summary?.pending_approvals ?? 0 },
                  { label: "Emails sent", value: summary?.emails_sent ?? 0 },
                  { label: "Replies received", value: summary?.replies_received ?? 0 },
                  { label: "Positive replies", value: summary?.positive_replies ?? 0 },
                  { label: "Meetings booked", value: summary?.meetings_booked ?? 0 },
                  { label: "Active campaigns", value: summary?.active_campaigns ?? 0 },
                  { label: "Failed jobs", value: summary?.failed_jobs ?? 0 },
                  {
                    label: "Mailboxes ready",
                    value: `${summary?.email_accounts_ready ?? 0}/${summary?.email_accounts_total ?? 0}`,
                  },
                  { label: "Suppressed contacts", value: summary?.suppressed_contacts ?? 0 },
                ].map((stat) => (
                  <div
                    key={stat.label}
                    className="rounded-lg border border-hairline bg-surface p-3.5"
                  >
                    <div className="text-[11px] font-medium text-muted">{stat.label}</div>
                    <div className="mt-1 font-mono text-2xl font-semibold tracking-tight tabular-nums">
                      {stat.value}
                    </div>
                  </div>
                ))}
              </div>

              <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                <section className="rounded-lg border border-hairline bg-surface p-4">
                  <div className="mb-3 flex items-center gap-2 text-xs font-semibold">
                    <Activity size={14} className="text-accent" />
                    Worker Supervisor Concurrency (16 GB Mac mini)
                  </div>
                  <div className="grid grid-cols-3 gap-2 font-mono text-[11px]">
                    {Object.entries(workers?.concurrency ?? {}).map(([k, v]) => (
                      <div key={k} className="rounded border border-hairline bg-canvas px-2.5 py-2">
                        <div className="text-[10px] text-muted">{k.replace("_concurrency", "")}</div>
                        <div className="font-semibold tabular-nums">{v}</div>
                      </div>
                    ))}
                  </div>
                </section>

                <section className="rounded-lg border border-hairline bg-surface p-4">
                  <div className="mb-3 text-xs font-semibold">Recent durable jobs</div>
                  {jobs.length === 0 ? (
                    <p className="text-xs text-muted">
                      No jobs queued yet. Import companies in Lead Discovery and start research.
                    </p>
                  ) : (
                    <div className="space-y-1.5 font-mono text-[11px]">
                      {jobs.slice(0, 6).map((j) => (
                        <div
                          key={j.id}
                          className="flex items-center justify-between rounded border border-hairline bg-canvas px-2.5 py-1.5"
                        >
                          <span>
                            {j.job_type} · {j.id.slice(0, 8)}
                          </span>
                          <span className="text-muted">{j.status}</span>
                        </div>
                      ))}
                    </div>
                  )}
                </section>
              </div>
            </div>
          )}

          {active === "discovery" && (
            <div className="max-w-3xl space-y-4">
              <div className="rounded-lg border border-hairline bg-surface p-4">
                <h2 className="text-sm font-semibold">Import companies from CSV</h2>
                <p className="mt-1 text-xs text-muted">
                  Records are normalized and deduplicated canonically by domain before insertion.
                </p>
                <textarea
                  value={csvDraft}
                  onChange={(e) => setCsvDraft(e.target.value)}
                  rows={8}
                  className="mt-3 w-full rounded-md border border-hairline bg-canvas p-2.5 font-mono text-xs focus:border-accent focus:outline-none"
                />
                <div className="mt-3 flex justify-end">
                  <button
                    onClick={handleImportCsv}
                    className="rounded-md bg-accent px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-800"
                  >
                    Import CSV batch
                  </button>
                </div>
              </div>
            </div>
          )}

          {active === "companies" && (
            <div className="space-y-4">
              <div className="flex items-center gap-2 rounded-md border border-hairline bg-surface px-3 py-2 max-w-md">
                <Search size={14} className="text-muted" />
                <input
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  placeholder="Search companies (SQLite FTS5)..."
                  className="w-full bg-transparent text-xs focus:outline-none"
                />
              </div>

              <div className="overflow-hidden rounded-lg border border-hairline bg-surface">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-hairline bg-canvas text-[11px] font-medium text-muted">
                    <tr>
                      <th className="px-3.5 py-2.5">Company</th>
                      <th className="px-3.5 py-2.5">Domain</th>
                      <th className="px-3.5 py-2.5">Industry</th>
                      <th className="px-3.5 py-2.5">Status</th>
                      <th className="px-3.5 py-2.5 text-right">Action</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-hairline">
                    {companies.length === 0 ? (
                      <tr>
                        <td colSpan={5} className="px-3.5 py-6 text-center text-muted">
                          No companies discovered yet. Open Lead Discovery to import a CSV batch.
                        </td>
                      </tr>
                    ) : (
                      companies.map((c) => (
                        <tr key={c.id}>
                          <td className="px-3.5 py-2.5 font-medium">{c.name}</td>
                          <td className="px-3.5 py-2.5 font-mono text-[11px] text-muted">
                            {c.primary_domain ?? "—"}
                          </td>
                          <td className="px-3.5 py-2.5 text-muted">{c.industry ?? "—"}</td>
                          <td className="px-3.5 py-2.5 font-mono text-[11px]">{c.source_status}</td>
                          <td className="px-3.5 py-2.5 text-right">
                            <button
                              onClick={() => handleResearch(c.id)}
                              className="rounded border border-hairline bg-canvas px-2.5 py-1 text-[11px] font-medium hover:border-accent hover:text-accent"
                            >
                              Research
                            </button>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {active === "settings" && (
            <div className="max-w-3xl space-y-4">
              <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
                <h2 className="text-sm font-semibold">Local Runtime & Storage</h2>
                <dl className="mt-3 grid grid-cols-2 gap-3 font-mono text-[11px]">
                  <div>
                    <dt className="text-muted">Data directory</dt>
                    <dd className="mt-0.5 break-all">{health?.app_data_dir}</dd>
                  </div>
                  <div>
                    <dt className="text-muted">SQLite journal mode</dt>
                    <dd className="mt-0.5">{health?.wal_mode ? "WAL" : "memory/other"}</dd>
                  </div>
                  <div>
                    <dt className="text-muted">Local AI (Ollama)</dt>
                    <dd className="mt-0.5">
                      {health?.local_ai_enabled ? "enabled" : "off by default (cloud-first)"}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-muted">Secret storage</dt>
                    <dd className="mt-0.5">macOS Keychain (never in SQLite)</dd>
                  </div>
                </dl>
              </div>
              <div className="rounded-lg border border-hairline bg-surface p-4">
                <h2 className="text-sm font-semibold">Configured service categories</h2>
                <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
                  {services.map((s) => (
                    <div key={s.id} className="rounded border border-hairline bg-canvas p-2.5 text-xs">
                      <div className="font-medium">{s.name}</div>
                      <div className="mt-0.5 text-[11px] text-muted">{s.description}</div>
                    </div>
                  ))}
                  {services.length === 0 && (
                    <div className="text-xs text-muted">
                      Launch the Tauri desktop app to load the 6 seeded service categories from SQLite.
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}

          {!["overview", "discovery", "companies", "settings"].includes(active) && (
            <div className="rounded-lg border border-hairline bg-surface p-6 max-w-2xl">
              <h2 className="text-sm font-semibold">{currentNav?.label}</h2>
              <p className="mt-1.5 text-xs text-muted">
                Backend Rust crate and Tauri command contracts for{" "}
                <span className="font-medium text-ink">{currentNav?.label}</span> are wired and
                tested. Connect an account or populate leads in Discovery to inspect live records
                here.
              </p>
            </div>
          )}
        </main>
      </div>
    </div>
  );
}
