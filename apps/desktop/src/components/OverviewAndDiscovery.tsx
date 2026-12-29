import { useState } from "react";
import { Activity, RotateCcw, XCircle } from "lucide-react";
import { api } from "../lib/api";
import type {
  ActivityFeedItem,
  DashboardSummary,
  DiscoveryRun,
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
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { summary, workers, health, jobs, activity, onRefresh, onNotify } = props;

  const stats = [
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
          <div key={s.label} className="rounded-lg border border-hairline bg-surface p-3.5">
            <div className="text-[11px] font-medium text-muted">{s.label}</div>
            <div className="mt-1 font-mono text-2xl font-semibold tracking-tight tabular-nums">
              {s.value}
            </div>
          </div>
        ))}
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <section className="rounded-lg border border-hairline bg-surface p-4 lg:col-span-2">
          <div className="mb-3 flex items-center justify-between">
            <span className="flex items-center gap-2 text-xs font-semibold">
              <Activity size={14} className="text-accent" />
              Worker Supervisor Concurrency (16 GB Mac mini)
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

export function DiscoveryView(props: {
  runs: DiscoveryRun[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { runs, onRefresh, onNotify } = props;
  const [csvDraft, setCsvDraft] = useState(
    "name,website,description,industry,country,city,employee_range\nNorthstar Labs,https://northstar.example,B2B workflow automation,SaaS,US,Austin,25-80\n",
  );

  const handleImport = async () => {
    try {
      const [created, dedup] = await api.importCompaniesCsv(csvDraft);
      onNotify(`Imported ${created} new companies (${dedup} deduplicated).`);
      await onRefresh();
    } catch (err) {
      onNotify(`CSV import failed: ${String(err)}`);
    }
  };

  return (
    <div className="space-y-4 max-w-4xl">
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h2 className="text-sm font-semibold">Import companies from CSV</h2>
        <p className="mt-1 text-xs text-muted">
          Domains and company names are normalized and deduplicated canonically before insertion.
          Every import is tracked as a discovery run.
        </p>
        <textarea
          value={csvDraft}
          onChange={(e) => setCsvDraft(e.target.value)}
          rows={7}
          className="mt-3 w-full rounded-md border border-hairline bg-canvas p-2.5 font-mono text-xs focus:border-accent focus:outline-none"
        />
        <div className="mt-3 flex items-center justify-between">
          <span className="font-mono text-[10px] text-muted">
            Headers: name, website, description, industry, country, city, employee_range
          </span>
          <button
            onClick={handleImport}
            className="rounded-md bg-accent px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-800"
          >
            Import CSV batch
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
