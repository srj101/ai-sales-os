import { useEffect, useRef, useState } from "react";
import { Activity, Pause, Play, RefreshCw, RotateCcw, Trash2, XCircle } from "lucide-react";
import { api } from "../lib/api";
import type {
  ActivityFeedItem,
  DashboardSummary,
  DiscoveryMarketStatus,
  DiscoveryRun,
  DiscoverySource,
  Job,
  SystemHealth,
  WorkerStatusSnapshot,
} from "../lib/types";

export function OverviewView(props: {
  summary: DashboardSummary | null;
  workers: WorkerStatusSnapshot | null;
  health: SystemHealth | null;
  jobs: Job[];
  activity: ActivityFeedItem[];
  onNavigate?: (key: "companies" | "opportunities" | "campaigns" | "inbox" | "meetings" | "accounts" | "contacts") => void;
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { summary, workers, health, jobs, activity, onNavigate, onRefresh, onNotify } = props;

  const stats: {
    label: string;
    value: string | number;
    target?: "companies" | "opportunities" | "campaigns" | "inbox" | "meetings" | "accounts" | "contacts";
  }[] = [
    { label: "New leads", value: summary?.new_leads ?? 0, target: "companies" },
    { label: "Companies researched", value: summary?.companies_researched ?? 0, target: "companies" },
    { label: "Qualified opportunities", value: summary?.qualified_opportunities ?? 0, target: "opportunities" },
    { label: "Pending approvals", value: summary?.pending_approvals ?? 0, target: "campaigns" },
    { label: "Emails sent", value: summary?.emails_sent ?? 0, target: "campaigns" },
    { label: "Replies received", value: summary?.replies_received ?? 0, target: "inbox" },
    { label: "Positive replies", value: summary?.positive_replies ?? 0, target: "inbox" },
    { label: "Meetings booked", value: summary?.meetings_booked ?? 0, target: "meetings" },
    { label: "Active campaigns", value: summary?.active_campaigns ?? 0, target: "campaigns" },
    { label: "Failed jobs", value: summary?.failed_jobs ?? 0 },
    {
      label: "Mailboxes ready",
      value: `${summary?.email_accounts_ready ?? 0}/${summary?.email_accounts_total ?? 0}`,
      target: "accounts",
    },
    { label: "Suppressed contacts", value: summary?.suppressed_contacts ?? 0, target: "contacts" },
  ];

  const pressureTone =
    health?.memory_pressure === "critical"
      ? "text-red-700 bg-red-50 border-red-200"
      : health?.memory_pressure === "warning"
        ? "text-amber-800 bg-amber-50 border-amber-200"
        : "text-teal-800 bg-teal-50 border-teal-200";

  return (
    <div className="space-y-5">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {stats.map((s) => (
          <button
            key={s.label}
            onClick={() => s.target && onNavigate?.(s.target)}
            className={`rounded-lg border border-hairline bg-surface p-3.5 text-left ${
              s.target ? "hover:border-accent" : "cursor-default"
            }`}
          >
            <div className="text-[11px] font-medium text-muted">{s.label}</div>
            <div className="mt-1 font-mono text-2xl font-semibold tracking-tight tabular-nums">
              {s.value}
            </div>
          </button>
        ))}
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <section className="rounded-lg border border-hairline bg-surface p-4 lg:col-span-2">
          <div className="mb-3 flex items-center justify-between">
            <span className="flex items-center gap-2 text-xs font-semibold">
              <Activity size={14} className="text-accent" />
              Worker Supervisor Concurrency
            </span>
            <span className={`rounded border px-2 py-0.5 font-mono text-[10px] ${pressureTone}`}>
              RAM {health?.memory_used_mb ?? "—"} / {health?.memory_total_mb ?? 16384} MB ·{" "}
              {health?.memory_pressure ?? "normal"}
            </span>
          </div>
          <div className="grid grid-cols-3 gap-2 font-mono text-[11px]">
            {Object.entries(workers?.concurrency ?? {}).map(([k, v]) => (
              <div key={k} className="rounded border border-hairline bg-canvas px-2.5 py-2">
                <div className="text-[10px] text-muted">{k.replace("_concurrency", "")}</div>
                <div className="font-semibold tabular-nums">{v}</div>
              </div>
            ))}
          </div>
          <div className="mt-3 flex flex-wrap gap-3 font-mono text-[11px] text-muted">
            <span>queued: {workers?.queued_count ?? 0}</span>
            <span>running: {workers?.running_count ?? 0}</span>
            <span>retry_wait: {workers?.retry_wait_count ?? 0}</span>
            <span>paused: {workers?.paused_count ?? 0}</span>
            <span>completed: {workers?.completed_count ?? 0}</span>
            <span>dead_letter: {workers?.dead_letter_count ?? 0}</span>
          </div>
        </section>

        <section className="rounded-lg border border-hairline bg-surface p-4">
          <div className="mb-3 text-xs font-semibold">Recent audit activity</div>
          {activity.length === 0 ? (
            <p className="text-xs text-muted">No actions logged yet.</p>
          ) : (
            <div className="space-y-1.5 font-mono text-[11px]">
              {activity.slice(0, 7).map((item) => (
                <div key={item.id} className="rounded border border-hairline bg-canvas px-2.5 py-1.5">
                  <div className="truncate font-medium text-ink">{item.action}</div>
                  <div className="truncate text-[10px] text-muted">
                    {item.created_at.slice(11, 19)} UTC
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>

      <section className="rounded-lg border border-hairline bg-surface p-4">
        <div className="mb-3 text-xs font-semibold">Durable SQLite job queue</div>
        {jobs.length === 0 ? (
          <p className="text-xs text-muted">
            No jobs queued yet. Import companies in Lead Discovery and queue company research.
          </p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left font-mono text-[11px]">
              <thead className="border-b border-hairline text-muted">
                <tr>
                  <th className="py-2 pr-3">Job</th>
                  <th className="py-2 pr-3">Status</th>
                  <th className="py-2 pr-3">Attempts</th>
                  <th className="py-2 pr-3">Error</th>
                  <th className="py-2 text-right">Controls</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-hairline">
                {jobs.slice(0, 10).map((j) => (
                  <tr key={j.id}>
                    <td className="py-2 pr-3">
                      {j.job_type} · {j.id.slice(0, 8)}
                    </td>
                    <td className="py-2 pr-3">{j.status}</td>
                    <td className="py-2 pr-3 tabular-nums">
                      {j.attempts}/{j.max_attempts}
                    </td>
                    <td className="max-w-xs truncate py-2 pr-3 text-muted">{j.last_error ?? "—"}</td>
                    <td className="py-2 text-right">
                      <div className="inline-flex gap-1.5">
                        {j.status === "dead_letter" && (
                          <button
                            onClick={async () => {
                              await api.retryJob(j.id);
                              onNotify(`Retried job ${j.id.slice(0, 8)}.`);
                              await onRefresh();
                            }}
                            className="inline-flex items-center gap-1 rounded border border-hairline px-2 py-0.5 hover:border-accent hover:text-accent"
                          >
                            <RotateCcw size={11} /> Retry
                          </button>
                        )}
                        {j.status !== "completed" && j.status !== "cancelled" && (
                          <button
                            onClick={async () => {
                              await api.cancelJob(j.id);
                              onNotify(`Cancelled job ${j.id.slice(0, 8)}.`);
                              await onRefresh();
                            }}
                            className="inline-flex items-center gap-1 rounded border border-hairline px-2 py-0.5 hover:border-red-400 hover:text-red-700"
                          >
                            <XCircle size={11} /> Cancel
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

export interface LiveLogEntry {
  ts: string;
  event: string;
  detail: string;
  level: "info" | "ok" | "warn" | "error";
}

const REGION_OPTIONS = [
  { key: "all", label: "All Global" },
  { key: "north_america", label: "North America" },
  { key: "europe", label: "Europe" },
  { key: "apac", label: "Asia-Pacific" },
  { key: "middle_east", label: "Middle East" },
  { key: "latam", label: "LATAM" },
];

export function DiscoveryView(props: {
  runs: DiscoveryRun[];
  sources: DiscoverySource[];
  intervalSecs: number;
  marketStatus: DiscoveryMarketStatus | null;
  workers: WorkerStatusSnapshot | null;
  jobs: Job[];
  liveLogs: LiveLogEntry[];
  onClearLogs: () => void;
  onLog: (event: string, detail: string, level?: "info" | "ok" | "warn" | "error") => void;
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { runs, sources, intervalSecs, marketStatus, workers, jobs, liveLogs, onClearLogs, onLog, onRefresh, onNotify } = props;
  const [logFilter, setLogFilter] = useState<"all" | "ok" | "warn" | "error">("all");
  const [autoScroll, setAutoScroll] = useState(true);
  const logBoxRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (autoScroll && logBoxRef.current) {
      logBoxRef.current.scrollTop = logBoxRef.current.scrollHeight;
    }
  }, [liveLogs, logFilter, autoScroll]);
  const [csvDraft, setCsvDraft] = useState(
    "name,website,description,industry,country,city,employee_range\nNorthstar Labs,https://northstar.example,B2B workflow automation,SaaS,US,Austin,25-80\n",
  );
  const [srcName, setSrcName] = useState("");
  const [srcType, setSrcType] = useState<
    | "osm_overpass"
    | "hn_algolia"
    | "wikidata_companies"
    | "github_orgs"
    | "reddit_intent"
    | "quora_forums"
    | "indiehackers_ph"
    | "public_json_feed"
    | "public_directory_page"
    | "google_places"
    | "google_custom_search"
    | "brave_search"
    | "serper_search"
  >("osm_overpass");
  const [srcUrl, setSrcUrl] = useState("");
  const [srcQuery, setSrcQuery] = useState("");
  const [srcLocation, setSrcLocation] = useState("");
  const [srcCx, setSrcCx] = useState("");
  const [srcMinScore, setSrcMinScore] = useState(40);
  const [srcApiKey, setSrcApiKey] = useState("");
  const [xlsxPath, setXlsxPath] = useState("");

  const discoveryPaused = workers?.discovery_paused ?? false;
  const globalPaused = workers?.global_paused ?? false;
  const activeContinuous = !discoveryPaused && !globalPaused;
  const activeDiscoveryJobs = jobs.filter(
    (j) => (j.job_type === "discovery" || j.job_type === "research") && (j.status === "queued" || j.status === "running" || j.status === "retry_wait"),
  );
  const lastRun = runs[0] ?? null;

  const handleImport = async () => {
    try {
      const [created, dedup] = await api.importCompaniesCsv(csvDraft);
      onLog("discovery:csv_import", `imported=${created} deduplicated=${dedup}`, "ok");
      onNotify(`Imported ${created} new companies (${dedup} deduplicated).`);
      await onRefresh();
    } catch (err) {
      onLog("discovery:csv_error", String(err), "error");
      onNotify(`CSV import failed: ${String(err)}`);
    }
  };

  const handleAddSource = async () => {
    if (!srcName.trim()) {
      onNotify("Enter a name for the discovery source.");
      return;
    }
    const isApiSearch =
      srcType === "google_places" ||
      srcType === "google_custom_search" ||
      srcType === "brave_search" ||
      srcType === "serper_search";
    const isZeroKeyGlobal =
      srcType === "osm_overpass" ||
      srcType === "hn_algolia" ||
      srcType === "wikidata_companies" ||
      srcType === "github_orgs" ||
      srcType === "reddit_intent" ||
      srcType === "quora_forums" ||
      srcType === "indiehackers_ph";
    const cfg = isApiSearch
      ? {
          query: srcQuery.trim() || undefined,
          location: srcLocation.trim() || undefined,
          limit: 20,
          auto_research: true,
          min_quality_score: srcMinScore,
          ...(srcType === "google_custom_search" ? { search_engine_id: srcCx.trim() } : {}),
        }
      : isZeroKeyGlobal
        ? {
            query: srcQuery.trim() || undefined,
            location: srcLocation.trim() || undefined,
            limit: 25,
            auto_research: true,
            min_quality_score: srcMinScore,
          }
        : {
            url: srcUrl.trim(),
            location: srcLocation.trim() || undefined,
            limit: 25,
            auto_research: true,
            min_quality_score: srcMinScore,
          };
    try {
      await api.saveDiscoverySource({
        name: srcName.trim(),
        sourceType: srcType,
        configurationJson: JSON.stringify(cfg),
        apiKey: isApiSearch || srcType === "github_orgs" ? srcApiKey : undefined,
        enabled: true,
      });
      setSrcName("");
      setSrcUrl("");
      setSrcApiKey("");
      setSrcCx("");
      onNotify("Saved quality-gated discovery source. It runs automatically while the app is open.");
      await onRefresh();
    } catch (err) {
      onNotify(`Failed saving source: ${String(err)}`);
    }
  };

  return (
    <div className="max-w-4xl space-y-4">
      {/* Continuous Lead Collection Control */}
      <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2">
              <span
                className={`h-2 w-2 rounded-full ${
                  activeContinuous ? "bg-teal-700" : "bg-amber-600"
                }`}
              />
              <h2 className="text-sm font-semibold">Continuous Lead Collection</h2>
              <span className="rounded border border-hairline bg-canvas px-2 py-0.5 font-mono text-[10px]">
                {activeContinuous ? "auto-collecting while app is open" : "paused"}
              </span>
            </div>
            <p className="mt-1 text-muted">
              Runs automatically every{" "}
              <strong className="font-mono text-ink">{Math.round(intervalSecs / 60)} min</strong>{" "}
              across all enabled sources until you pause discovery, hit Emergency Stop, or quit the app.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={intervalSecs}
              onChange={async (e) => {
                const secs = Number(e.target.value);
                await api.setDiscoveryIntervalSecs(secs);
                onNotify(`Discovery interval updated to ${Math.round(secs / 60)} min.`);
                await onRefresh();
              }}
              className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono text-[11px]"
            >
              <option value={120}>Every 2 min (min)</option>
              <option value={300}>Every 5 min</option>
              <option value={900}>Every 15 min (polite)</option>
              <option value={1800}>Every 30 min</option>
              <option value={3600}>Every 60 min</option>
            </select>
            <button
              onClick={async () => {
                try {
                  if (discoveryPaused) {
                    await api.resumeDiscovery();
                  }
                  const count = await api.runDiscoveryNow();
                  const msg =
                    count > 0
                      ? `Started ${count} discovery job(s).`
                      : "No enabled discovery sources yet — add one below or import CSV.";
                  onLog("discovery:start", msg, count > 0 ? "ok" : "warn");
                  onNotify(msg);
                  await onRefresh();
                } catch (err) {
                  onLog("discovery:error", String(err), "error");
                  onNotify(`Run failed: ${String(err)}`);
                }
              }}
              className="inline-flex items-center gap-1 rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
            >
              <RefreshCw size={12} /> Start discovery now
            </button>
            <button
              onClick={async () => {
                if (discoveryPaused) {
                  await api.resumeDiscovery();
                  onLog("discovery:resumed", "Continuous discovery resumed", "ok");
                  onNotify("Continuous lead discovery resumed.");
                } else {
                  await api.pauseDiscovery();
                  onLog("discovery:paused", "Continuous discovery paused by user", "warn");
                  onNotify("Continuous lead discovery paused.");
                }
                await onRefresh();
              }}
              className={`inline-flex items-center gap-1 rounded px-3 py-1.5 font-medium text-white ${
                discoveryPaused ? "bg-teal-700 hover:bg-teal-800" : "bg-amber-700 hover:bg-amber-800"
              }`}
            >
              {discoveryPaused ? <Play size={12} /> : <Pause size={12} />}
              {discoveryPaused ? "Resume discovery" : "Stop discovery"}
            </button>
          </div>
        </div>

        {/* Live status & streaming progress bar */}
        <div className="mt-3 grid grid-cols-2 gap-2 border-t border-hairline pt-3 font-mono text-[11px] sm:grid-cols-4">
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted">Active sources</div>
            <div className="font-semibold tabular-nums">
              {sources.filter((s) => s.enabled).length} / {sources.length}
            </div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted">In-flight jobs</div>
            <div className="font-semibold tabular-nums">{activeDiscoveryJobs.length}</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted">Last run imported</div>
            <div className="font-semibold tabular-nums">{lastRun?.records_imported ?? 0}</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted">Queue state</div>
            <div className="font-semibold">{globalPaused ? "STOPPED" : discoveryPaused ? "PAUSED" : "LIVE"}</div>
          </div>
        </div>
        {activeDiscoveryJobs.length > 0 && (
          <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-canvas">
            <div className="h-full w-1/2 animate-pulse rounded-full bg-accent" />
          </div>
        )}

        {/* Global Region Rotation Selector */}
        <div className="mt-3 flex flex-wrap items-center justify-between gap-2 border-t border-hairline pt-3">
          <div className="flex flex-wrap items-center gap-1.5">
            {REGION_OPTIONS.map((reg) => {
              const selected = (marketStatus?.regions ?? ["all"]).includes(reg.key);
              return (
                <button
                  key={reg.key}
                  onClick={async () => {
                    const current = marketStatus?.regions ?? ["all"];
                    let next: string[];
                    if (reg.key === "all") {
                      next = ["all"];
                    } else {
                      const withoutAll = current.filter((r) => r !== "all");
                      next = withoutAll.includes(reg.key)
                        ? withoutAll.filter((r) => r !== reg.key)
                        : [...withoutAll, reg.key];
                      if (next.length === 0) next = ["all"];
                    }
                    await api.setDiscoveryRegions(next);
                    onLog("discovery:regions", `Active global regions: ${next.join(", ")}`, "info");
                    await onRefresh();
                  }}
                  className={`rounded-full border px-2.5 py-0.5 text-[10px] font-medium transition ${
                    selected
                      ? "border-accent bg-blue-50 text-accent"
                      : "border-hairline bg-canvas text-muted hover:text-ink"
                  }`}
                >
                  {reg.label}
                </button>
              );
            })}
          </div>
          {marketStatus && (
            <span className="font-mono text-[10px] text-muted">
              Next: {marketStatus.next_market.city}, {marketStatus.next_market.state_or_province},{" "}
              {marketStatus.next_market.country} · {marketStatus.next_industry}
            </span>
          )}
        </div>
      </div>

      {/* Live Streaming Activity Console */}
      <div className="rounded-lg border border-hairline bg-[#14171A] p-3.5 text-xs text-slate-100">
        <div className="mb-2 flex flex-wrap items-center justify-between gap-2 font-mono text-[10px]">
          <span className="flex items-center gap-2 uppercase tracking-wider text-slate-300">
            <span className="h-2 w-2 animate-pulse rounded-full bg-emerald-400" />
            Live Discovery & Worker Event Stream
          </span>
          <div className="flex items-center gap-1.5">
            {(["all", "ok", "warn", "error"] as const).map((f) => (
              <button
                key={f}
                onClick={() => setLogFilter(f)}
                className={`rounded px-1.5 py-0.5 uppercase ${
                  logFilter === f ? "bg-white/20 text-white" : "text-slate-400 hover:text-white"
                }`}
              >
                {f === "ok" ? "accepted" : f === "warn" ? "filtered" : f}
              </button>
            ))}
            <button
              onClick={() => setAutoScroll((v) => !v)}
              className={`ml-1 rounded px-1.5 py-0.5 uppercase ${
                autoScroll ? "bg-emerald-500/20 text-emerald-300" : "text-slate-400 hover:text-white"
              }`}
              title="Toggle automatic scrolling to newest log line"
            >
              auto-scroll: {autoScroll ? "on" : "off"}
            </button>
            <button onClick={onClearLogs} className="ml-1 rounded px-1.5 py-0.5 text-slate-400 hover:text-white">
              clear
            </button>
          </div>
        </div>
        <div
          ref={logBoxRef}
          onScroll={(e) => {
            const el = e.currentTarget;
            const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 28;
            if (!atBottom && autoScroll) setAutoScroll(false);
            if (atBottom && !autoScroll) setAutoScroll(true);
          }}
          className="max-h-60 space-y-1 overflow-y-auto scroll-smooth font-mono text-[11px]"
        >
          {liveLogs
            .filter((e) => logFilter === "all" || e.level === logFilter)
            .map((entry, idx) => (
              <div key={`${entry.ts}-${idx}`} className="flex gap-2 border-b border-white/5 pb-1">
                <span className="shrink-0 text-slate-500">{entry.ts}</span>
                <span
                  className={`shrink-0 ${
                    entry.level === "error"
                      ? "text-red-400"
                      : entry.level === "warn"
                        ? "text-amber-300"
                        : entry.level === "ok"
                          ? "text-emerald-400"
                          : "text-sky-300"
                  }`}
                >
                  {entry.event}
                </span>
                <span className="break-words text-slate-300">{entry.detail}</span>
              </div>
            ))}
        </div>
      </div>

      {/* Discovery Sources Manager */}
      <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        <h3 className="text-sm font-semibold">Continuous discovery sources ({sources.length})</h3>
        <p className="mt-0.5 text-muted">
          Add permitted Google Maps (Places API), Google Search (CSE/Serper), Brave Search, public JSON feeds, or public directory pages. Every candidate passes the Lead Quality Gate (filters out spam, social/aggregator domains, and missing websites) before saving & auto-queueing research. LinkedIn URLs are kept as enrichment metadata rather than scraping behind login walls.
        </p>
        <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
          <input
            value={srcName}
            onChange={(e) => setSrcName(e.target.value)}
            placeholder="Source name (e.g. SaaS Directory US)"
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
          />
          <select
            value={srcType}
            onChange={(e) => setSrcType(e.target.value as typeof srcType)}
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
          >
            <option value="osm_overpass">OpenStreetMap Global (Free · No Key)</option>
            <option value="hn_algolia">Hacker News Startups (Free · No Key)</option>
            <option value="reddit_intent">Reddit High-Intent Leads (Free / Serper)</option>
            <option value="quora_forums">Quora &amp; Business Forums Intent (Serper)</option>
            <option value="indiehackers_ph">Indie Hackers / Product Hunt / YC (Serper)</option>
            <option value="wikidata_companies">Wikidata Software Companies (Free · No Key)</option>
            <option value="github_orgs">GitHub Public Tech Orgs (Free · Optional Token)</option>
            <option value="brave_search">Brave Web Search API (Free Tier · Keychain)</option>
            <option value="serper_search">Serper Google Search API (Free Credits · Keychain)</option>
            <option value="google_places">Google Maps / Places API (Keychain)</option>
            <option value="google_custom_search">Google Search CSE API (Free Tier · Keychain)</option>
            <option value="public_json_feed">Public JSON Directory Feed</option>
            <option value="public_directory_page">Public Directory Page</option>
          </select>
          {["osm_overpass", "hn_algolia", "reddit_intent", "quora_forums", "indiehackers_ph", "wikidata_companies", "github_orgs"].includes(srcType) ? (
            <>
              <input
                value={srcQuery}
                onChange={(e) => setSrcQuery(e.target.value)}
                placeholder="Optional topic/industry (leave blank to auto-rotate)"
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
              />
              <input
                value={srcLocation}
                onChange={(e) => setSrcLocation(e.target.value)}
                placeholder="Optional city/country (leave blank to rotate globally)"
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
              />
              {srcType === "github_orgs" && (
                <input
                  type="password"
                  value={srcApiKey}
                  onChange={(e) => setSrcApiKey(e.target.value)}
                  placeholder="Optional GitHub token (higher rate limit, stored in Keychain)"
                  className="rounded border border-hairline bg-canvas px-2.5 py-1.5 sm:col-span-2"
                />
              )}
            </>
          ) : ["google_places", "google_custom_search", "brave_search", "serper_search"].includes(srcType) ? (
            <>
              <input
                value={srcQuery}
                onChange={(e) => setSrcQuery(e.target.value)}
                placeholder="Search query (e.g. logistics companies)"
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
              />
              <input
                value={srcLocation}
                onChange={(e) => setSrcLocation(e.target.value)}
                placeholder="Location (e.g. Austin, US)"
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
              />
              {srcType === "google_custom_search" && (
                <input
                  value={srcCx}
                  onChange={(e) => setSrcCx(e.target.value)}
                  placeholder="Google Search Engine ID (cx)"
                  className="rounded border border-hairline bg-canvas px-2.5 py-1.5 sm:col-span-2"
                />
              )}
              <input
                type="password"
                value={srcApiKey}
                onChange={(e) => setSrcApiKey(e.target.value)}
                placeholder="API Key (stored strictly in macOS Keychain)"
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5 sm:col-span-2"
              />
            </>
          ) : (
            <>
              <input
                value={srcUrl}
                onChange={(e) => setSrcUrl(e.target.value)}
                placeholder="https://example.com/companies.json"
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
              />
              <input
                value={srcLocation}
                onChange={(e) => setSrcLocation(e.target.value)}
                placeholder="Default country / region"
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
              />
            </>
          )}
          <label className="flex items-center gap-2 text-[11px] text-muted sm:col-span-2">
            Min lead quality score:
            <input
              type="range"
              min={20}
              max={90}
              step={5}
              value={srcMinScore}
              onChange={(e) => setSrcMinScore(Number(e.target.value))}
            />
            <span className="font-mono font-semibold text-ink">{srcMinScore}/100</span>
          </label>
        </div>
        <div className="mt-2.5 flex justify-end">
          <button
            onClick={handleAddSource}
            className="rounded-md bg-accent px-3.5 py-1.5 font-medium text-white hover:bg-blue-800"
          >
            Add auto-discovery source
          </button>
        </div>

        {sources.length > 0 && (
          <div className="mt-3 space-y-1.5">
            {sources.map((s) => (
              <div
                key={s.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded border border-hairline bg-canvas px-3 py-2"
              >
                <div className="min-w-0">
                  <div className="font-medium">{s.name}</div>
                  <div className="font-mono text-[10px] text-muted">
                    {s.source_type} · last run: {s.last_run_at?.slice(0, 19) ?? "pending"}
                  </div>
                </div>
                <div className="flex items-center gap-1.5">
                  <button
                    onClick={async () => {
                      await api.toggleDiscoverySource(s.id, !s.enabled);
                      await onRefresh();
                    }}
                    className="rounded border border-hairline bg-surface px-2 py-1 text-[10px] hover:border-accent"
                  >
                    {s.enabled ? "Disable" : "Enable"}
                  </button>
                  <button
                    onClick={async () => {
                      await api.deleteDiscoverySource(s.id);
                      await onRefresh();
                    }}
                    className="rounded border border-hairline bg-surface px-2 py-1 text-red-700"
                  >
                    <Trash2 size={11} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* CSV Import */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h2 className="text-sm font-semibold">Import companies from CSV</h2>
        <p className="mt-1 text-xs text-muted">
          Domains and company names are normalized and deduplicated canonically before insertion.
          Every import is tracked as a discovery run.
        </p>
        <textarea
          value={csvDraft}
          onChange={(e) => setCsvDraft(e.target.value)}
          rows={6}
          className="mt-3 w-full rounded-md border border-hairline bg-canvas p-2.5 font-mono text-xs focus:border-accent focus:outline-none"
        />
        <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <label className="cursor-pointer rounded-md border border-accent bg-blue-50 px-3 py-1.5 text-xs font-medium text-accent hover:bg-blue-100">
              Choose CSV file
              <input
                type="file"
                accept=".csv,text/csv"
                className="hidden"
                onChange={async (e) => {
                  const file = e.target.files?.[0];
                  e.target.value = "";
                  if (!file) return;
                  try {
                    const text = await file.text();
                    const [created, dedup] = await api.importCompaniesCsv(text);
                    onLog("discovery:csv_import", `file=${file.name} imported=${created} deduplicated=${dedup}`, "ok");
                    onNotify(`Imported ${created} companies from ${file.name} (${dedup} deduplicated). Research queued automatically.`);
                    await onRefresh();
                  } catch (err) {
                    onLog("discovery:csv_error", String(err), "error");
                    onNotify(`CSV import failed: ${String(err)}`);
                  }
                }}
              />
            </label>
            <span className="font-mono text-[10px] text-muted">
              Headers: name, website/domain, description, industry, country, city, employee_range
            </span>
          </div>
          <button
            onClick={handleImport}
            className="rounded-md bg-accent px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-800"
          >
            Import pasted CSV
          </button>
        </div>
        <div className="mt-3 flex gap-2 border-t border-hairline pt-3">
          <input
            value={xlsxPath}
            onChange={(e) => setXlsxPath(e.target.value)}
            placeholder="/path/to/leads.xlsx (Excel spreadsheet import)"
            className="flex-1 rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
          />
          <button
            onClick={async () => {
              if (!xlsxPath.trim()) return;
              try {
                const [created, dedup] = await api.importCompaniesXlsx(xlsxPath.trim());
                setXlsxPath("");
                onLog("discovery:xlsx_import", `imported=${created} deduplicated=${dedup}`, "ok");
                onNotify(`Imported ${created} companies from Excel (${dedup} deduplicated).`);
                await onRefresh();
              } catch (err) {
                onLog("discovery:xlsx_error", String(err), "error");
                onNotify(`XLSX import failed: ${String(err)}`);
              }
            }}
            className="rounded border border-hairline bg-canvas px-3 py-1.5 text-xs font-medium hover:border-accent"
          >
            Import XLSX
          </button>
        </div>
      </div>

      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h3 className="text-xs font-semibold">Discovery run history</h3>
        {runs.length === 0 ? (
          <p className="mt-2 text-xs text-muted">No discovery runs recorded yet.</p>
        ) : (
          <table className="mt-2 w-full text-left font-mono text-[11px]">
            <thead className="border-b border-hairline text-muted">
              <tr>
                <th className="py-2 pr-3">Run ID</th>
                <th className="py-2 pr-3">Status</th>
                <th className="py-2 pr-3">Found</th>
                <th className="py-2 pr-3">Imported</th>
                <th className="py-2">Completed</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-hairline">
              {runs.map((r) => (
                <tr key={r.id}>
                  <td className="py-2 pr-3">{r.id.slice(0, 8)}</td>
                  <td className="py-2 pr-3">{r.status}</td>
                  <td className="py-2 pr-3 tabular-nums">{r.records_found}</td>
                  <td className="py-2 pr-3 tabular-nums">{r.records_imported}</td>
                  <td className="py-2 text-muted">{r.completed_at?.slice(0, 19) ?? "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
