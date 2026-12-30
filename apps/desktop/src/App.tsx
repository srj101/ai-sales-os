import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  BarChart3,
  Building2,
  Calendar,
  FolderOpen,
  Globe,
  Inbox,
  Kanban,
  LayoutDashboard,
  Mail,
  OctagonX,
  PanelLeftClose,
  PanelLeftOpen,
  Pause,
  Play,
  Radar,
  Send,
  Settings,
  Sparkles,
  Users,
} from "lucide-react";
import { api, isTauri } from "./lib/api";
import type {
  ActivityFeedItem,
  AiProviderConfig,
  Asset,
  Campaign,
  CampaignMetric,
  Company,
  Contact,
  DashboardSummary,
  Deal,
  DiscoveryMarketStatus,
  DiscoveryRun,
  DiscoverySource,
  DomainRecord,
  EmailAccount,
  EmailTemplate,
  EmailThread,
  Job,
  Meeting,
  NavKey,
  Opportunity,
  OutboundMessage,
  PipelineMetric,
  Sequence,
  ServiceOffering,
  Suppression,
  SystemHealth,
  Task,
  WorkerStatusSnapshot,
} from "./lib/types";
import { DiscoveryView, OverviewView } from "./components/OverviewAndDiscovery";
import { CompaniesView, ContactsView, OpportunitiesView } from "./components/IntelligenceViews";
import { CampaignsView, InboxView } from "./components/OutreachViews";
import { MeetingsView } from "./components/MeetingsView";
import {
  AnalyticsView,
  AssetsView,
  DomainsView,
  EmailAccountsView,
  PipelineView,
  SettingsView,
} from "./components/CrmAndInfraViews";

const NAV_ITEMS: { key: NavKey; label: string; sub: string; icon: typeof LayoutDashboard }[] = [
  { key: "overview", label: "Overview", sub: "Jobs & health", icon: LayoutDashboard },
  { key: "discovery", label: "Lead Discovery", sub: "Sources & imports", icon: Radar },
  { key: "companies", label: "Companies", sub: "Profiles & research", icon: Building2 },
  { key: "opportunities", label: "Opportunities", sub: "Service fit & proof", icon: Sparkles },
  { key: "contacts", label: "Contacts", sub: "Decision-makers", icon: Users },
  { key: "campaigns", label: "Campaigns", sub: "Composer & sequences", icon: Send },
  { key: "inbox", label: "Unified Inbox", sub: "Replies & triage", icon: Inbox },
  { key: "pipeline", label: "Sales Pipeline", sub: "Deals & tasks", icon: Kanban },
  { key: "meetings", label: "Meetings", sub: "Calendar & .ics", icon: Calendar },
  { key: "accounts", label: "Email Accounts", sub: "Gmail & SMTP", icon: Mail },
  { key: "domains", label: "Domains", sub: "DNS & health", icon: Globe },
  { key: "assets", label: "Asset Library", sub: "Portfolio & media", icon: FolderOpen },
  { key: "analytics", label: "Analytics", sub: "Performance", icon: BarChart3 },
];

export default function App() {
  const [active, setActive] = useState<NavKey>("overview");
  const [collapsed, setCollapsed] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");

  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [workers, setWorkers] = useState<WorkerStatusSnapshot | null>(null);
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [activity, setActivity] = useState<ActivityFeedItem[]>([]);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [runs, setRuns] = useState<DiscoveryRun[]>([]);
  const [discoverySources, setDiscoverySources] = useState<DiscoverySource[]>([]);
  const [discoveryIntervalSecs, setDiscoveryIntervalSecs] = useState<number>(900);
  const [marketStatus, setMarketStatus] = useState<DiscoveryMarketStatus | null>(null);
  const [liveLogs, setLiveLogs] = useState<{ ts: string; event: string; detail: string; level: "info" | "ok" | "warn" | "error" }[]>([
    {
      ts: new Date().toISOString().slice(11, 19),
      event: "system:ready",
      detail: "Live discovery & worker event stream connected.",
      level: "info",
    },
  ]);
  const [companies, setCompanies] = useState<Company[]>([]);
  const [opportunities, setOpportunities] = useState<Opportunity[]>([]);
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [draftContactId, setDraftContactId] = useState<string | null>(null);
  const [suppressions, setSuppressions] = useState<Suppression[]>([]);
  const [accounts, setAccounts] = useState<EmailAccount[]>([]);
  const [domains, setDomains] = useState<DomainRecord[]>([]);
  const [campaigns, setCampaigns] = useState<Campaign[]>([]);
  const [templates, setTemplates] = useState<EmailTemplate[]>([]);
  const [drafts, setDrafts] = useState<OutboundMessage[]>([]);
  const [sequences, setSequences] = useState<Sequence[]>([]);
  const [threads, setThreads] = useState<EmailThread[]>([]);
  const [deals, setDeals] = useState<Deal[]>([]);
  const [meetings, setMeetings] = useState<Meeting[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [assets, setAssets] = useState<Asset[]>([]);
  const [services, setServices] = useState<ServiceOffering[]>([]);
  const [providers, setProviders] = useState<AiProviderConfig[]>([]);
  const [campaignMetrics, setCampaignMetrics] = useState<CampaignMetric[]>([]);
  const [pipelineMetrics, setPipelineMetrics] = useState<PipelineMetric[]>([]);

  const refresh = useCallback(async () => {
    const [
      s,
      w,
      h,
      act,
      j,
      dr,
      ds,
      di,
      ms,
      c,
      opp,
      ct,
      sup,
      ea,
      dom,
      camp,
      tpl,
      msg,
      seq,
      thr,
      dl,
      mtg,
      tsk,
      ast,
      svc,
      prv,
      cm,
      pm,
    ] = await Promise.all([
      api.getDashboardSummary(),
      api.getWorkerStatus(),
      api.getSystemHealth(),
      api.getActivityFeed(20),
      api.listJobs(30),
      api.listDiscoveryRuns(),
      api.listDiscoverySources(),
      api.getDiscoveryIntervalSecs(),
      api.getDiscoveryMarketStatus(),
      searchQuery.trim() ? api.searchCompanies(searchQuery) : api.listCompanies(100),
      api.listOpportunities(),
      api.listContacts(),
      api.listSuppressions(),
      api.listEmailAccounts(),
      api.listDomains(),
      api.listCampaigns(),
      api.listTemplates(),
      api.listOutboundMessages(),
      api.listSequences(),
      api.listThreads(),
      api.listDeals(),
      api.listMeetings(),
      api.listTasks(),
      api.listAssets(),
      api.listServices(),
      api.listAiProviders(),
      api.getCampaignMetrics(),
      api.getPipelineMetrics(),
    ]);
    setSummary(s);
    setWorkers(w);
    setHealth(h);
    setActivity(act);
    setJobs(j);
    setRuns(dr);
    setDiscoverySources(ds);
    setDiscoveryIntervalSecs(di);
    setMarketStatus(ms);
    setCompanies(c);
    setOpportunities(opp);
    setContacts(ct);
    setSuppressions(sup);
    setAccounts(ea);
    setDomains(dom);
    setCampaigns(camp);
    setTemplates(tpl);
    setDrafts(msg);
    setSequences(seq);
    setThreads(thr);
    setDeals(dl);
    setMeetings(mtg);
    setTasks(tsk);
    setAssets(ast);
    setServices(svc);
    setProviders(prv);
    setCampaignMetrics(cm);
    setPipelineMetrics(pm);
  }, [searchQuery]);

  const pushLog = useCallback(
    (event: string, detail: string, level: "info" | "ok" | "warn" | "error" = "info") => {
      const ts = new Date().toISOString().slice(11, 19);
      setLiveLogs((prev) => [...prev, { ts, event, detail, level }].slice(-200));
    },
    [],
  );

  const refreshRef = useRef(refresh);
  useEffect(() => {
    refreshRef.current = refresh;
  }, [refresh]);

  const seededActivityRef = useRef(false);
  useEffect(() => {
    if (seededActivityRef.current || activity.length === 0) return;
    seededActivityRef.current = true;
    const recent = [...activity].reverse().slice(-12).map((a) => ({
      ts: (a.created_at ?? "").slice(11, 19) || new Date().toISOString().slice(11, 19),
      event: a.action,
      detail: a.details_json ?? (a.entity_type ? `${a.entity_type} ${a.entity_id ?? ""}` : "activity"),
      level: (a.action.includes("fail") || a.action.includes("error")
        ? "error"
        : a.action.includes("sync") || a.action.includes("import") || a.action.includes("approved")
          ? "ok"
          : "info") as "info" | "ok" | "warn" | "error",
    }));
    setLiveLogs((prev) => [...prev, ...recent].slice(-200));
  }, [activity]);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, 3000);
    return () => clearInterval(timer);
  }, [refresh]);

  // Subscribe once to real-time Tauri backend events (uses refreshRef so listeners never drop events).
  useEffect(() => {
    if (!isTauri()) return;
    const eventNames = [
      "job:created",
      "job:started",
      "job:completed",
      "job:failed",
      "discovery:progress",
      "discovery:company_found",
      "research:progress",
      "research:completed",
      "system:paused",
      "system:resumed",
    ];
    const unlisteners: Array<() => void> = [];
    let cancelled = false;
    (async () => {
      for (const name of eventNames) {
        const unlisten = await listen<Record<string, unknown>>(name, (ev) => {
          if (cancelled) return;
          const p = ev.payload ?? {};
          const stage = typeof p.stage === "string" ? p.stage : "";
          const level: "info" | "ok" | "warn" | "error" =
            name === "job:failed"
              ? "error"
              : name === "system:paused" || stage === "quality_filtered"
                ? "warn"
                : name === "job:completed" ||
                    name === "discovery:company_found" ||
                    name === "research:completed" ||
                    stage === "saved" ||
                    stage === "research_queued" ||
                    stage === "ai_opportunity_triage"
                  ? "ok"
                  : "info";
          const detail =
            name === "discovery:progress" && typeof p.message === "string"
              ? `[${String(p.source ?? "")}] ${p.message}`
              : stage === "ai_opportunity_triage"
                ? `approved=${String(p.approved ?? 0)} rejected=${String(p.rejected ?? 0)} (${String(p.model ?? "ai")})`
                : stage === "ai_enrichment_agent"
                  ? `${String(p.company ?? p.domain ?? "")} attempt #${String(p.attempt ?? 1)} (${String(p.angle ?? "")}) found=${String(p.found ?? 0)}`
                  : JSON.stringify(p);
          pushLog(stage ? `${name}:${stage}` : name, detail, level);
          refreshRef.current();
        });
        if (cancelled) unlisten();
        else unlisteners.push(unlisten);
      }
    })();
    return () => {
      cancelled = true;
      for (const fn of unlisteners) fn();
    };
  }, [pushLog]);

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

  const currentNav = NAV_ITEMS.find((n) => n.key === active);
  const paused = workers?.global_paused ?? false;
  const sendingPaused = workers?.sending_paused ?? false;

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-canvas font-sans text-ink">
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
                Local Desktop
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
                className={`flex w-full items-center gap-2.5 rounded-md border px-2.5 py-2 text-left text-xs transition ${
                  isActive
                    ? "border-hairline bg-surface font-medium text-accent"
                    : "border-transparent text-ink/80 hover:bg-white/60 hover:text-ink"
                }`}
                title={item.label}
              >
                <Icon size={15} className={isActive ? "shrink-0 text-accent" : "shrink-0 text-muted"} />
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

        <div className="space-y-2 border-t border-hairline p-2.5">
          {!collapsed && (
            <div className="rounded-md border border-hairline bg-surface px-2.5 py-2 text-[11px]">
              <div className="flex items-center justify-between">
                <span className="flex items-center gap-1.5 font-medium">
                  <span
                    className={`h-2 w-2 rounded-full ${
                      paused ? "bg-red-700" : workers?.running ? "bg-teal-700" : "bg-amber-600"
                    }`}
                  />
                  {paused ? "Global pause" : workers?.running ? "Workers active" : "Preview mode"}
                </span>
                <span className="font-mono text-[10px] text-muted tabular-nums">
                  {health?.memory_pressure ?? "normal"}
                </span>
              </div>
              <div className="mt-1 font-mono text-[10px] text-muted">
                {!paused && !workers?.discovery_paused
                  ? `Auto-discovery: ${Math.round(discoveryIntervalSecs / 60)}m`
                  : "Auto-discovery paused"}
              </div>
            </div>
          )}
          <button
            onClick={() => setActive("settings")}
            className={`flex w-full items-center gap-2 rounded-md border px-2.5 py-1.5 text-xs ${
              active === "settings"
                ? "border-hairline bg-surface font-medium text-accent"
                : "border-transparent text-muted hover:bg-white/60 hover:text-ink"
            }`}
          >
            <Settings size={14} />
            {!collapsed && <span>Settings & AI</span>}
          </button>
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-hairline bg-surface px-5">
          <div className="flex min-w-0 items-center gap-3">
            <h1 className="text-sm font-semibold tracking-tight">
              {currentNav?.label ?? "Settings & AI"}
            </h1>
            {!isTauri() && (
              <span className="rounded border border-amber-300 bg-amber-50 px-2 py-0.5 font-mono text-[10px] text-amber-800">
                browser preview
              </span>
            )}
            {notice && <span className="truncate text-xs text-muted">{notice}</span>}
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

        <main className="flex-1 overflow-y-auto p-5">
          {active === "overview" && (
            <OverviewView
              summary={summary}
              workers={workers}
              health={health}
              jobs={jobs}
              activity={activity}
              onNavigate={(key) => setActive(key)}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
          {active === "discovery" && (
            <DiscoveryView
              runs={runs}
              sources={discoverySources}
              intervalSecs={discoveryIntervalSecs}
              marketStatus={marketStatus}
              workers={workers}
              jobs={jobs}
              liveLogs={liveLogs}
              onClearLogs={() => setLiveLogs([])}
              onLog={pushLog}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
          {active === "companies" && (
            <CompaniesView
              companies={companies}
              searchQuery={searchQuery}
              onSearchChange={setSearchQuery}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
          {active === "opportunities" && (
            <OpportunitiesView opportunities={opportunities} onRefresh={refresh} onNotify={setNotice} />
          )}
          {active === "contacts" && (
            <ContactsView
              companies={companies}
              contacts={contacts}
              suppressions={suppressions}
              onDraftForContact={(cid) => {
                setDraftContactId(cid);
                setActive("campaigns");
              }}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
          {active === "campaigns" && (
            <CampaignsView
              campaigns={campaigns}
              templates={templates}
              drafts={drafts}
              sequences={sequences}
              contacts={contacts}
              accounts={accounts}
              preselectedContactId={draftContactId}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
          {active === "inbox" && (
            <InboxView
              threads={threads}
              accounts={accounts}
              onScheduleMeeting={() => setActive("meetings")}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
          {active === "pipeline" && (
            <PipelineView
              companies={companies}
              deals={deals}
              tasks={tasks}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
          {active === "meetings" && (
            <MeetingsView
              meetings={meetings}
              contacts={contacts}
              deals={deals}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
          {active === "accounts" && (
            <EmailAccountsView accounts={accounts} onRefresh={refresh} onNotify={setNotice} />
          )}
          {active === "domains" && (
            <DomainsView domains={domains} onRefresh={refresh} onNotify={setNotice} />
          )}
          {active === "assets" && (
            <AssetsView assets={assets} onRefresh={refresh} onNotify={setNotice} />
          )}
          {active === "analytics" && (
            <AnalyticsView
              campaignMetrics={campaignMetrics}
              pipelineMetrics={pipelineMetrics}
              onNotify={setNotice}
            />
          )}
          {active === "settings" && (
            <SettingsView
              health={health}
              services={services}
              providers={providers}
              sources={discoverySources}
              onRefresh={refresh}
              onNotify={setNotice}
            />
          )}
        </main>
      </div>
    </div>
  );
}
