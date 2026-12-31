import { useCallback, useEffect, useState } from "react";
import { CheckSquare, Database, Globe, KeyRound, Plus, RefreshCw, ShieldAlert, Trash2 } from "lucide-react";
import { api } from "../lib/api";
import type {
  AiProviderConfig,
  Asset,
  AutopilotCandidate,
  AutopilotStatus,
  CampaignMetric,
  ClientEngagementRow,
  Company,
  Deal,
  DiscoverySource,
  DnsCheck,
  DomainRecord,
  EmailAccount,
  EngagementOverview,
  GoogleOAuthConfigStatus,
  OllamaStatus,
  PipelineMetric,
  PkceChallenge,
  PostgresSyncStatus,
  ServiceOffering,
  SystemHealth,
  Task,
} from "../lib/types";

const STAGES = [
  "new_lead",
  "researched",
  "approved",
  "contacted",
  "responded",
  "interested",
  "discovery_call",
  "proposal",
  "negotiation",
  "won",
  "lost",
];

export function PipelineView(props: {
  companies: Company[];
  deals: Deal[];
  tasks: Task[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { companies, deals, tasks, onRefresh, onNotify } = props;
  const [title, setTitle] = useState("");
  const [companyId, setCompanyId] = useState("");
  const [valueUsd, setValueUsd] = useState("15000");
  const [taskTitle, setTaskTitle] = useState("");

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="mb-2 font-semibold">Create deal</div>
          <div className="flex flex-wrap gap-2">
            <select
              value={companyId || companies[0]?.id || ""}
              onChange={(e) => setCompanyId(e.target.value)}
              className="rounded border border-hairline bg-canvas px-2 py-1.5"
            >
              <option value="">Company...</option>
              {companies.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
            <input
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="Deal title"
              className="flex-1 rounded border border-hairline bg-canvas px-2 py-1.5"
            />
            <input
              value={valueUsd}
              onChange={(e) => setValueUsd(e.target.value)}
              placeholder="USD"
              className="w-24 rounded border border-hairline bg-canvas px-2 py-1.5 font-mono"
            />
            <button
              onClick={async () => {
                const cid = companyId || companies[0]?.id;
                if (!cid || !title.trim()) return;
                await api.createDeal(cid, title, Number(valueUsd) || undefined);
                setTitle("");
                onNotify("Deal created.");
                await onRefresh();
              }}
              className="rounded bg-accent px-3 py-1.5 font-medium text-white"
            >
              Add
            </button>
          </div>
        </div>

        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="mb-2 font-semibold">Tasks ({tasks.length})</div>
          <div className="flex gap-2">
            <input
              value={taskTitle}
              onChange={(e) => setTaskTitle(e.target.value)}
              placeholder="Follow-up task..."
              className="flex-1 rounded border border-hairline bg-canvas px-2 py-1.5"
            />
            <button
              onClick={async () => {
                if (!taskTitle.trim()) return;
                await api.createTask(taskTitle);
                setTaskTitle("");
                await onRefresh();
              }}
              className="inline-flex items-center gap-1 rounded border border-hairline bg-canvas px-3 py-1.5 font-medium"
            >
              <Plus size={12} /> Add
            </button>
          </div>
          <div className="mt-2 space-y-1">
            {tasks.slice(0, 4).map((t) => (
              <div key={t.id} className="flex items-center justify-between rounded bg-canvas px-2 py-1">
                <span className={t.status === "completed" ? "line-through text-muted" : ""}>
                  {t.title}
                </span>
                {t.status !== "completed" && (
                  <button
                    onClick={async () => {
                      await api.completeTask(t.id);
                      await onRefresh();
                    }}
                    className="text-teal-700 hover:underline"
                  >
                    <CheckSquare size={12} />
                  </button>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>

      <div className="overflow-x-auto pb-2">
        <div className="flex min-w-max gap-2.5">
          {STAGES.map((stage) => {
            const stageDeals = deals.filter((d) => d.stage === stage);
            return (
              <div key={stage} className="w-52 shrink-0 rounded-lg border border-hairline bg-surface p-2.5 text-xs">
                <div className="mb-2 flex items-center justify-between font-mono text-[10px] uppercase text-muted">
                  <span>{stage.replace("_", " ")}</span>
                  <span>{stageDeals.length}</span>
                </div>
                <div className="space-y-2">
                  {stageDeals.map((d) => (
                    <div key={d.id} className="rounded border border-hairline bg-canvas p-2">
                      <div className="font-medium">{d.title}</div>
                      <div className="mt-0.5 font-mono text-[10px] text-muted">
                        ${(d.value_usd ?? 0).toLocaleString()}
                      </div>
                      <select
                        value={d.stage}
                        onChange={async (e) => {
                          try {
                            await api.updateDealStage(d.id, e.target.value);
                            await onRefresh();
                          } catch (err) {
                            onNotify(`Invalid transition: ${String(err)}`);
                          }
                        }}
                        className="mt-1.5 w-full rounded border border-hairline bg-surface px-1 py-0.5 font-mono text-[10px]"
                      >
                        {STAGES.map((s) => (
                          <option key={s} value={s}>
                            {s}
                          </option>
                        ))}
                      </select>
                    </div>
                  ))}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

export function EmailAccountsView(props: {
  accounts: EmailAccount[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { accounts, onRefresh, onNotify } = props;
  const [email, setEmail] = useState("");
  const [smtpHost, setSmtpHost] = useState("smtp.gmail.com");
  const [smtpPort, setSmtpPort] = useState("587");
  const [imapHost, setImapHost] = useState("imap.gmail.com");
  const [imapPort, setImapPort] = useState("993");
  const [password, setPassword] = useState("");
  const [clientId, setClientId] = useState("");
  const [clientSecret, setClientSecret] = useState("");
  const [oauthWaiting, setOauthWaiting] = useState(false);
  const [pkce, setPkce] = useState<PkceChallenge | null>(null);
  const [spEmail, setSpEmail] = useState("hello@cogwright.online");
  const [spFromName, setSpFromName] = useState("Cogwright");
  const [spApiKey, setSpApiKey] = useState("");

  return (
    <div className="space-y-4">
      {/* SendPulse REST API Sender (No OAuth) */}
      <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        <div className="mb-1 flex items-center gap-1.5 font-semibold">
          <KeyRound size={14} className="text-teal-700" /> Connect SendPulse API (No OAuth · Keychain)
        </div>
        <p className="text-muted">
          Uses <span className="font-mono">Authorization: Bearer &lt;SENDPULSE_API_KEY&gt;</span> against{" "}
          <span className="font-mono">https://api.sendpulse.com/smtp/emails</span> and verifies via{" "}
          <span className="font-mono">GET /user/info</span>. API key is stored strictly in macOS Keychain.
        </p>
        <div className="mt-2.5 grid grid-cols-1 gap-2 sm:grid-cols-4">
          <input
            value={spEmail}
            onChange={(e) => setSpEmail(e.target.value)}
            placeholder="Verified sender (e.g. hello@cogwright.online)"
            className="rounded border border-hairline bg-canvas px-2 py-1.5"
          />
          <input
            value={spFromName}
            onChange={(e) => setSpFromName(e.target.value)}
            placeholder="From name (optional)"
            className="rounded border border-hairline bg-canvas px-2 py-1.5"
          />
          <input
            type="password"
            value={spApiKey}
            onChange={(e) => setSpApiKey(e.target.value)}
            placeholder="sp_apikey_... (Keychain)"
            className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono"
          />
          <button
            onClick={async () => {
              if (!spEmail.trim() || !spApiKey.trim()) {
                onNotify("Enter both verified sender email and SendPulse API key.");
                return;
              }
              try {
                await api.connectSendpulseApi({
                  emailAddress: spEmail.trim(),
                  apiKey: spApiKey.trim(),
                  fromName: spFromName.trim() || undefined,
                  dailyLimit: 200,
                });
                setSpApiKey("");
                onNotify(`Connected SendPulse API sender: ${spEmail.trim()}`);
                await onRefresh();
              } catch (err) {
                onNotify(`SendPulse connect failed: ${String(err)}`);
              }
            }}
            className="rounded bg-teal-700 px-3 py-1.5 font-medium text-white hover:bg-teal-800"
          >
            Verify &amp; connect
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="mb-2 flex items-center gap-1.5 font-semibold">
            <KeyRound size={14} className="text-accent" /> Connect SMTP / IMAP (Keychain)
          </div>
          <div className="grid grid-cols-2 gap-2">
            <input value={email} onChange={(e) => setEmail(e.target.value)} placeholder="you@domain.com" className="col-span-2 rounded border border-hairline bg-canvas px-2 py-1.5" />
            <input value={smtpHost} onChange={(e) => setSmtpHost(e.target.value)} placeholder="SMTP host" className="rounded border border-hairline bg-canvas px-2 py-1.5" />
            <input value={smtpPort} onChange={(e) => setSmtpPort(e.target.value)} placeholder="SMTP port" className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono" />
            <input value={imapHost} onChange={(e) => setImapHost(e.target.value)} placeholder="IMAP host" className="rounded border border-hairline bg-canvas px-2 py-1.5" />
            <input value={imapPort} onChange={(e) => setImapPort(e.target.value)} placeholder="IMAP port" className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono" />
            <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="App password (stored in Keychain)" className="col-span-2 rounded border border-hairline bg-canvas px-2 py-1.5" />
          </div>
          <button
            onClick={async () => {
              if (!email || !password) return;
              await api.connectSmtp({
                emailAddress: email,
                smtpHost,
                smtpPort: Number(smtpPort) || 587,
                imapHost: imapHost || undefined,
                imapPort: Number(imapPort) || 993,
                password,
                dailyLimit: 50,
              });
              setPassword("");
              onNotify("Saved SMTP/IMAP account with password in macOS Keychain.");
              await onRefresh();
            }}
            className="mt-3 rounded bg-accent px-3 py-1.5 font-medium text-white"
          >
            Connect account
          </button>
        </div>

        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="mb-2 font-semibold">Connect Gmail (Optional — Uses Settings OAuth)</div>
          <p className="text-muted">
            Click <strong>Connect with Google</strong> to open your browser using the single shared <strong>Google Cloud OAuth</strong> credential saved in <strong>Settings</strong>. Replies already flow via Cloudflare Email Worker + SendPulse.
          </p>
          <div className="mt-2 space-y-2">
            <div className="flex flex-wrap gap-2">
              <button
                disabled={oauthWaiting}
                onClick={async () => {
                  setOauthWaiting(true);
                  onNotify("Opening Google sign-in in your browser — approve access to finish connecting...");
                  try {
                    const acct = await api.connectGmailBrowser(
                      clientId.trim(),
                      clientSecret.trim() || undefined,
                      email.trim() || undefined,
                    );
                    setClientId("");
                    setClientSecret("");
                    onNotify(`Connected Gmail account ${acct.email_address} securely!`);
                    await onRefresh();
                  } catch (err) {
                    onNotify(`Gmail OAuth failed: ${String(err)}`);
                  } finally {
                    setOauthWaiting(false);
                  }
                }}
                className="rounded bg-accent px-3.5 py-1.5 font-medium text-white hover:bg-blue-800 disabled:opacity-60"
              >
                {oauthWaiting ? "Waiting for browser approval..." : "Connect with Google (Browser)"}
              </button>
              <button
                onClick={() => api.openExternalUrl("https://console.cloud.google.com/apis/credentials")}
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5 hover:border-accent"
              >
                Google Cloud Console ↗
              </button>
              <button
                onClick={async () => {
                  try {
                    const res = await api.startGmailOauth(clientId, "http://127.0.0.1:43210/callback", email || undefined);
                    setPkce(res);
                  } catch (err) {
                    onNotify(String(err));
                  }
                }}
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5 text-muted hover:border-accent"
              >
                Manual URL
              </button>
            </div>
          </div>
          {pkce && (
            <div className="mt-2 rounded border border-hairline bg-canvas p-2 font-mono text-[10px] break-all">
              {pkce.auth_url}
            </div>
          )}
        </div>
      </div>

      <div className="overflow-hidden rounded-lg border border-hairline bg-surface">
        <table className="w-full text-left text-xs">
          <thead className="border-b border-hairline bg-canvas text-[11px] text-muted">
            <tr>
              <th className="px-3.5 py-2">Email</th>
              <th className="px-3.5 py-2">Provider</th>
              <th className="px-3.5 py-2">Status</th>
              <th className="px-3.5 py-2">Keychain Ref</th>
              <th className="px-3.5 py-2 text-right">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-hairline">
            {accounts.map((a) => (
              <tr key={a.id}>
                <td className="px-3.5 py-2 font-medium">{a.email_address}</td>
                <td className="px-3.5 py-2 font-mono text-[11px]">{a.provider_type}</td>
                <td className="px-3.5 py-2 font-mono text-[11px]">{a.status}</td>
                <td className="px-3.5 py-2 font-mono text-[10px] text-muted">{a.keychain_reference ?? "—"}</td>
                <td className="px-3.5 py-2 text-right">
                  <div className="inline-flex gap-1.5">
                    <button
                      onClick={async () => {
                        try {
                          await api.testEmailAccount(a.id);
                          onNotify(`${a.email_address} passed connection test.`);
                        } catch (err) {
                          onNotify(`Test failed: ${String(err)}`);
                        }
                        await onRefresh();
                      }}
                      className="rounded border border-hairline px-2 py-0.5 text-[11px]"
                    >
                      Test
                    </button>
                    <button
                      onClick={async () => {
                        await api.disconnectAccount(a.id);
                        await onRefresh();
                      }}
                      className="rounded border border-hairline px-2 py-0.5 text-red-700"
                    >
                      <Trash2 size={11} />
                    </button>
                  </div>
                </td>
              </tr>
            ))}
            {accounts.length === 0 && (
              <tr>
                <td colSpan={5} className="px-3.5 py-6 text-center text-muted">
                  No email accounts connected yet.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}

export function DomainsView(props: {
  domains: DomainRecord[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { domains, onRefresh, onNotify } = props;
  const [name, setName] = useState("");
  const [selector, setSelector] = useState("google");
  const [checks, setChecks] = useState<DnsCheck[]>([]);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap gap-2 rounded-lg border border-hairline bg-surface p-4 text-xs">
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="sendingdomain.com" className="rounded border border-hairline bg-canvas px-2.5 py-1.5" />
        <input value={selector} onChange={(e) => setSelector(e.target.value)} placeholder="DKIM selector" className="w-32 rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono" />
        <button
          onClick={async () => {
            if (!name.trim()) return;
            await api.addDomain(name.trim());
            setName("");
            await onRefresh();
          }}
          className="rounded bg-accent px-3 py-1.5 font-medium text-white"
        >
          Add domain
        </button>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="space-y-2 rounded-lg border border-hairline bg-surface p-4 text-xs">
          {domains.length === 0 ? (
            <p className="text-muted">No sender domains tracked yet.</p>
          ) : (
            domains.map((d) => (
              <div key={d.id} className="flex items-center justify-between rounded border border-hairline bg-canvas px-3 py-2">
                <span className="flex items-center gap-2 font-mono">
                  <Globe size={13} className="text-accent" /> {d.domain_name} ({d.status})
                </span>
                <button
                  onClick={async () => {
                    const res = await api.checkDomainDns(d.id, d.domain_name, selector);
                    setChecks(res);
                    onNotify(`Checked MX/SPF/DKIM/DMARC for ${d.domain_name}.`);
                    await onRefresh();
                  }}
                  className="rounded border border-hairline bg-surface px-2.5 py-1 text-[11px] hover:border-accent"
                >
                  Run DNS check
                </button>
              </div>
            ))
          )}
        </div>

        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="mb-2 font-semibold">Latest DNS results</div>
          {checks.length === 0 ? (
            <p className="text-muted">Run a DNS check to inspect MX, SPF, DKIM, and DMARC.</p>
          ) : (
            <div className="space-y-2 font-mono text-[11px]">
              {checks.map((c) => (
                <div key={c.id} className="rounded border border-hairline bg-canvas p-2">
                  <div className="flex justify-between">
                    <strong>{c.record_type}</strong>
                    <span className={c.status === "pass" ? "text-teal-700" : c.status === "warn" ? "text-amber-700" : "text-red-700"}>
                      {c.status}
                    </span>
                  </div>
                  <div className="mt-0.5 break-all text-[10px] text-muted">{c.observed_value ?? "missing"}</div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

export function AssetsView(props: {
  assets: Asset[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { assets, onRefresh, onNotify } = props;
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [filePath, setFilePath] = useState("");
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap gap-2 rounded-lg border border-hairline bg-surface p-4 text-xs">
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Asset name (e.g. Case Study Demo)" className="rounded border border-hairline bg-canvas px-2.5 py-1.5" />
        <input value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://loom.com/share/..." className="flex-1 rounded border border-hairline bg-canvas px-2.5 py-1.5" />
        <button
          onClick={async () => {
            if (!name || !url) return;
            await api.registerVideoAsset(name, url);
            setName("");
            setUrl("");
            onNotify("Added video link asset.");
            await onRefresh();
          }}
          className="rounded bg-accent px-3 py-1.5 font-medium text-white"
        >
          Add video link
        </button>
      </div>
      <div className="flex flex-wrap gap-2 rounded-lg border border-hairline bg-surface p-4 text-xs">
        <input
          value={filePath}
          onChange={(e) => setFilePath(e.target.value)}
          placeholder="/path/to/deck.pdf (imports safely with size/type validation)"
          className="flex-1 rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
        />
        <button
          onClick={async () => {
            if (!filePath.trim()) return;
            try {
              await api.importAssetFile(filePath.trim(), name.trim() || undefined);
              setFilePath("");
              setName("");
              onNotify("Imported attachment into local Asset Library.");
              await onRefresh();
            } catch (err) {
              onNotify(`Import failed: ${String(err)}`);
            }
          }}
          className="rounded border border-hairline bg-canvas px-3 py-1.5 font-medium hover:border-accent"
        >
          Import local file
        </button>
      </div>
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
        {assets.map((a) => (
          <div key={a.id} className="rounded-lg border border-hairline bg-surface p-3.5 text-xs">
            <div className="font-semibold">{a.name}</div>
            <div className="mt-0.5 font-mono text-[10px] text-muted">{a.asset_type} · {a.mime_type}</div>
            <div className="mt-1 truncate font-mono text-[10px] text-accent">{a.external_url ?? a.file_path}</div>
          </div>
        ))}
        {assets.length === 0 && <p className="text-xs text-muted">No assets registered yet.</p>}
      </div>
    </div>
  );
}

const ENGAGEMENT_FILTERS = [
  { key: "active", label: "Active Outreach" },
  { key: "interested", label: "Booked / Interested" },
  { key: "replied", label: "Replied" },
  { key: "engaged", label: "Engaged (Opens/Clicks)" },
  { key: "ignoring", label: "Ignoring / No Reply" },
  { key: "dnd", label: "Do Not Disturb" },
  { key: "suppressed", label: "Unsubscribed / Bounced" },
  { key: "all", label: "All Contacts" },
];

function stateBadgeClass(state: string): string {
  switch (state) {
    case "BOOKED / INTERESTED":
      return "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30";
    case "REPLIED":
      return "bg-sky-500/15 text-sky-700 dark:text-sky-300 border-sky-500/30";
    case "ENGAGED":
      return "bg-indigo-500/15 text-indigo-700 dark:text-indigo-300 border-indigo-500/30";
    case "CONTACTED — NO REPLY":
      return "bg-amber-500/15 text-amber-700 dark:text-amber-300 border-amber-500/30";
    case "UNSUBSCRIBED / BOUNCED":
      return "bg-rose-500/15 text-rose-700 dark:text-rose-300 border-rose-500/30";
    default:
      return "bg-canvas text-muted border-hairline";
  }
}

export function AnalyticsView(props: {
  campaignMetrics: CampaignMetric[];
  pipelineMetrics: PipelineMetric[];
  onNotify?: (msg: string) => void;
}) {
  const { campaignMetrics, pipelineMetrics, onNotify } = props;
  const [overview, setOverview] = useState<EngagementOverview | null>(null);
  const [rows, setRows] = useState<ClientEngagementRow[]>([]);
  const [filter, setFilter] = useState<string>("active");
  const [search, setSearch] = useState("");
  const [syncing, setSyncing] = useState(false);
  const [autopilot, setAutopilot] = useState<AutopilotStatus | null>(null);
  const [candidates, setCandidates] = useState<AutopilotCandidate[]>([]);
  const [showPreview, setShowPreview] = useState(false);
  const [savingAutopilot, setSavingAutopilot] = useState(false);

  const loadEngagement = useCallback(async (activeFilter: string) => {
    try {
      const [ov, list, ap] = await Promise.all([
        api.getEngagementOverview(),
        api.listClientEngagement(activeFilter, 250),
        api.getAutopilotStatus(),
      ]);
      setOverview(ov);
      setRows(list);
      setAutopilot(ap);
    } catch {
      // Ignore outside Tauri
    }
  }, []);

  const handleToggleAutopilot = async () => {
    if (!autopilot) return;
    setSavingAutopilot(true);
    try {
      const next = await api.saveAutopilotConfig({
        ...autopilot.config,
        enabled: !autopilot.config.enabled,
      });
      setAutopilot(next);
      onNotify?.(
        next.config.enabled
          ? `Outreach Autopilot ENABLED (warm-up cap: ${next.effective_daily_cap}/day, spaced ${next.config.min_spacing_minutes}m apart).`
          : "Outreach Autopilot PAUSED.",
      );
    } catch (err) {
      onNotify?.(`Autopilot toggle error: ${String(err)}`);
    } finally {
      setSavingAutopilot(false);
    }
  };

  const handlePreviewCandidates = async () => {
    try {
      const list = await api.previewAutopilotCandidates(15);
      setCandidates(list);
      setShowPreview(true);
    } catch (err) {
      onNotify?.(`Preview error: ${String(err)}`);
    }
  };

  const handleRunAutopilotOnce = async () => {
    setSavingAutopilot(true);
    try {
      const res = await api.runAutopilotCycleNow();
      await loadEngagement(filter);
      onNotify?.(`Autopilot: ${res.note}`);
    } catch (err) {
      onNotify?.(`Autopilot error: ${String(err)}`);
    } finally {
      setSavingAutopilot(false);
    }
  };

  useEffect(() => {
    void loadEngagement(filter);
  }, [filter, loadEngagement]);

  const handleSync = async () => {
    setSyncing(true);
    try {
      const res = await api.syncSendpulseEventsNow();
      await loadEngagement(filter);
      onNotify?.(
        `SendPulse events synced: ${res.inserted} new (${res.auto_suppressed} auto-suppressed).`,
      );
    } catch (err) {
      onNotify?.(`SendPulse event sync error: ${String(err)}`);
    } finally {
      setSyncing(false);
    }
  };

  const q = search.trim().toLowerCase();
  const visibleRows = q
    ? rows.filter(
        (r) =>
          r.full_name.toLowerCase().includes(q) ||
          r.company_name.toLowerCase().includes(q) ||
          (r.email ?? "").toLowerCase().includes(q) ||
          (r.what_they_want ?? "").toLowerCase().includes(q),
      )
    : rows;

  return (
    <div className="space-y-4">
      <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="font-semibold">Outreach Autopilot & Warm-Up</h3>
              <span
                className={`rounded-full border px-2 py-0.5 text-[10px] font-semibold ${
                  autopilot?.config.enabled
                    ? "border-emerald-500/30 bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                    : "border-amber-500/30 bg-amber-500/15 text-amber-700 dark:text-amber-300"
                }`}
              >
                {autopilot?.config.enabled ? "ACTIVE" : "PAUSED (READY)"}
              </span>
            </div>
            <p className="text-[11px] text-muted">
              Sender: <span className="font-mono">{autopilot?.sender_email ?? "Not configured"}</span>
              {autopilot ? ` · Week ${autopilot.warmup_week} warm-up cap ${autopilot.effective_daily_cap}/day · Min ${autopilot.config.min_spacing_minutes}m spacing · 1 per company` : ""}
              {autopilot?.last_note ? ` · ${autopilot.last_note}` : ""}
            </p>
          </div>
          <div className="flex flex-wrap gap-1.5">
            {autopilot && (
              <button
                type="button"
                disabled={savingAutopilot}
                onClick={async () => {
                  setSavingAutopilot(true);
                  try {
                    const nextMode =
                      autopilot.config.auto_reply_mode === "auto_safe" ? "draft_only" : "auto_safe";
                    const next = await api.saveAutopilotConfig({
                      ...autopilot.config,
                      auto_reply_mode: nextMode,
                    });
                    setAutopilot(next);
                    onNotify?.(
                      nextMode === "auto_safe"
                        ? "Reply mode: AUTO-SAFE (auto-replies to simple interested/meeting emails with booking link; pricing/legal stay in Inbox drafts)."
                        : "Reply mode: DRAFT ONLY (all replies wait for your click).",
                    );
                  } catch (err) {
                    onNotify?.(`Reply mode update failed: ${String(err)}`);
                  } finally {
                    setSavingAutopilot(false);
                  }
                }}
                className="rounded border border-hairline bg-canvas px-2.5 py-1.5 text-[11px] font-medium hover:bg-surface disabled:opacity-50"
              >
                Reply mode: {autopilot.config.auto_reply_mode === "auto_safe" ? "Auto-safe" : "Draft only"}
              </button>
            )}
            <button
              type="button"
              onClick={handlePreviewCandidates}
              className="rounded border border-hairline bg-canvas px-2.5 py-1.5 text-[11px] font-medium hover:bg-surface"
            >
              Preview next 15 leads
            </button>
            <button
              type="button"
              onClick={handleRunAutopilotOnce}
              disabled={savingAutopilot || !autopilot?.config.enabled}
              className="rounded border border-hairline bg-canvas px-2.5 py-1.5 text-[11px] font-medium hover:bg-surface disabled:opacity-50"
            >
              Run 1 cycle
            </button>
            <button
              type="button"
              onClick={handleToggleAutopilot}
              disabled={savingAutopilot || !autopilot}
              className={`rounded px-3 py-1.5 text-[11px] font-semibold text-white disabled:opacity-50 ${
                autopilot?.config.enabled ? "bg-rose-600 hover:bg-rose-700" : "bg-emerald-600 hover:bg-emerald-700"
              }`}
            >
              {autopilot?.config.enabled ? "Pause Autopilot" : "Enable Autopilot"}
            </button>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-2 sm:grid-cols-5 font-mono text-[11px]">
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Sent Today</div>
            <div className="text-sm font-semibold">
              {autopilot?.sent_today ?? 0} / {autopilot?.effective_daily_cap ?? 20}
            </div>
            <div className="text-[10px] text-muted">{autopilot?.remaining_today ?? 20} remaining</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">This Month</div>
            <div className="text-sm font-semibold">
              {autopilot?.sent_this_month ?? 0} / {(autopilot?.config.monthly_provider_cap ?? 12000).toLocaleString()}
            </div>
            <div className="text-[10px] text-muted">SendPulse plan</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Clean Buyer Pool</div>
            <div className="text-sm font-semibold">{autopilot?.eligible_pool_count ?? 0}</div>
            <div className="text-[10px] text-muted">1 person / company</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">UTC Window</div>
            <div className="text-sm font-semibold">
              {String(autopilot?.config.send_window_start_utc ?? 13).padStart(2, "0")}:00–
              {String(autopilot?.config.send_window_end_utc ?? 21).padStart(2, "0")}:00
            </div>
            <div className="text-[10px] text-muted">{autopilot?.in_send_window ? "Open now" : "Queued for window"}</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Reply Channel</div>
            <div className={`text-sm font-semibold ${autopilot?.reply_inbox_connected ? "text-emerald-600" : "text-amber-600"}`}>
              {autopilot?.reply_inbox_mode ?? "Not connected"}
            </div>
            <div className="text-[10px] text-muted font-sans">
              {autopilot?.reply_inbox_connected ? "Gmail optional copy only" : "Configure Worker or IMAP"}
            </div>
          </div>
        </div>

        {!autopilot?.reply_inbox_connected && (
          <div className="mt-2.5 rounded border border-amber-500/30 bg-amber-500/10 px-3 py-1.5 text-[11px] text-amber-800 dark:text-amber-200">
            Configure Cloudflare Email Worker sync token or IMAP in <strong>Email Accounts</strong> to read incoming replies. Outbound replies always send via SendPulse (<span className="font-mono">hello@cogwright.online</span>).
          </div>
        )}

        {showPreview && (
          <div className="mt-3 rounded border border-hairline bg-canvas p-2.5">
            <div className="mb-1.5 flex items-center justify-between">
              <strong className="text-[11px]">Next {candidates.length} clean decision-makers (anti-duplicate verified, 1/company)</strong>
              <button type="button" onClick={() => setShowPreview(false)} className="text-[10px] text-muted hover:text-ink">
                Hide
              </button>
            </div>
            <div className="max-h-52 overflow-y-auto">
              <table className="w-full text-left text-[10px]">
                <thead className="border-b border-hairline text-muted">
                  <tr>
                    <th className="py-1 pr-2">Person</th>
                    <th className="py-1 pr-2">Email</th>
                    <th className="py-1 pr-2">Company</th>
                    <th className="py-1">Opportunity</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-hairline">
                  {candidates.map((c) => (
                    <tr key={c.contact_id}>
                      <td className="py-1 pr-2 font-medium">{c.full_name}{c.job_title ? ` (${c.job_title})` : ""}</td>
                      <td className="py-1 pr-2 font-mono">{c.email}</td>
                      <td className="py-1 pr-2">{c.company_name}{c.country ? ` · ${c.country}` : ""}</td>
                      <td className="py-1">{c.opp_title}</td>
                    </tr>
                  ))}
                  {candidates.length === 0 && (
                    <tr><td colSpan={4} className="py-2 text-muted">No uncontacted clean decision-makers in queue.</td></tr>
                  )}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </div>

      <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="font-semibold">Client Engagement & SendPulse Deliverability</h3>
            <p className="text-[11px] text-muted">
              24/7 webhook:{" "}
              <span className="font-mono">{overview?.webhook_endpoint ?? "https://cogwright.online/api/sendpulse-webhook"}</span>
              {overview?.last_sync_at ? ` · Last synced ${overview.last_sync_at.slice(0, 19).replace("T", " ")}` : ""}
              {overview?.last_error ? ` · Error: ${overview.last_error}` : ""}
            </p>
          </div>
          <button
            type="button"
            onClick={handleSync}
            disabled={syncing}
            className="inline-flex items-center gap-1.5 rounded border border-hairline bg-canvas px-3 py-1.5 text-[11px] font-medium hover:bg-surface disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${syncing ? "animate-spin" : ""}`} />
            {syncing ? "Syncing..." : "Sync SendPulse events"}
          </button>
        </div>

        <div className="mb-3 grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-8 font-mono text-[11px]">
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Sent</div>
            <div className="text-sm font-semibold">{overview?.sent ?? 0}</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Open Rate</div>
            <div className="text-sm font-semibold">{overview?.open_rate_pct ?? 0}%</div>
            <div className="text-[10px] text-muted">{overview?.opened ?? 0} opens</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Click Rate</div>
            <div className="text-sm font-semibold">{overview?.click_rate_pct ?? 0}%</div>
            <div className="text-[10px] text-muted">{overview?.clicked ?? 0} clicks</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Reply Rate</div>
            <div className="text-sm font-semibold">{overview?.reply_rate_pct ?? 0}%</div>
            <div className="text-[10px] text-muted">{overview?.replied ?? 0} replies</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Bounce Rate</div>
            <div className="text-sm font-semibold">{overview?.bounce_rate_pct ?? 0}%</div>
            <div className="text-[10px] text-muted">{overview?.bounced ?? 0} hard</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Interested</div>
            <div className="text-sm font-semibold text-emerald-600">{overview?.interested_count ?? 0}</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Ignoring</div>
            <div className="text-sm font-semibold text-amber-600">{overview?.ignoring_count ?? 0}</div>
          </div>
          <div className="rounded border border-hairline bg-canvas px-2.5 py-2">
            <div className="text-[10px] text-muted font-sans">Don&apos;t Disturb</div>
            <div className="text-sm font-semibold text-rose-600">{overview?.dnd_count ?? 0}</div>
            <div className="text-[10px] text-muted">{overview?.suppressed_count ?? 0} unsub/bnc</div>
          </div>
        </div>

        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap gap-1.5">
            {ENGAGEMENT_FILTERS.map((f) => (
              <button
                key={f.key}
                type="button"
                onClick={() => setFilter(f.key)}
                className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                  filter === f.key
                    ? "border-primary bg-primary/10 text-primary"
                    : "border-hairline bg-canvas text-muted hover:text-ink"
                }`}
              >
                {f.label}
              </button>
            ))}
          </div>
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter client, company, need..."
            className="w-56 rounded border border-hairline bg-canvas px-2.5 py-1 text-[11px] outline-none focus:border-primary"
          />
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-left text-[11px]">
            <thead className="border-b border-hairline text-muted">
              <tr>
                <th className="py-1.5 pr-2">Client / Company</th>
                <th className="py-1.5 pr-2">State</th>
                <th className="py-1.5 pr-2 font-mono">S / O / C / R</th>
                <th className="py-1.5 pr-2">What they want</th>
                <th className="py-1.5 pr-2">Budget</th>
                <th className="py-1.5 pr-2">Frequency Guard</th>
                <th className="py-1.5">Last Event</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-hairline">
              {visibleRows.map((r) => (
                <tr key={r.contact_id} className="align-top">
                  <td className="py-2 pr-2">
                    <div className="font-medium">{r.full_name}</div>
                    <div className="text-[10px] text-muted">
                      {r.company_name}
                      {r.job_title ? ` · ${r.job_title}` : ""}
                      {r.email ? ` · ${r.email}` : ""}
                    </div>
                  </td>
                  <td className="py-2 pr-2">
                    <span className={`inline-block rounded border px-1.5 py-0.5 text-[10px] font-medium ${stateBadgeClass(r.state)}`}>
                      {r.state}
                    </span>
                  </td>
                  <td className="py-2 pr-2 font-mono whitespace-nowrap">
                    {r.sent_count} / {r.open_count} / {r.click_count} / {r.reply_count}
                  </td>
                  <td className="py-2 pr-2 max-w-[220px] truncate" title={r.what_they_want ?? ""}>
                    {r.what_they_want ?? <span className="text-muted">—</span>}
                  </td>
                  <td className="py-2 pr-2 whitespace-nowrap font-mono">
                    {r.budget ?? <span className="text-muted">—</span>}
                  </td>
                  <td className="py-2 pr-2">
                    {r.do_not_disturb ? (
                      <span className="inline-flex items-center gap-1 rounded border border-rose-500/30 bg-rose-500/10 px-1.5 py-0.5 text-[10px] text-rose-700 dark:text-rose-300">
                        <ShieldAlert className="h-3 w-3" />
                        {r.dnd_reason ?? "Do Not Disturb"}
                      </span>
                    ) : (
                      <span className="text-[10px] text-muted">Clear</span>
                    )}
                  </td>
                  <td className="py-2 font-mono text-[10px] text-muted whitespace-nowrap">
                    {r.last_event_type ? `${r.last_event_type}` : "—"}
                    {r.last_event_at ? ` · ${r.last_event_at.slice(0, 10)}` : ""}
                  </td>
                </tr>
              ))}
              {visibleRows.length === 0 && (
                <tr>
                  <td colSpan={7} className="py-6 text-center text-muted">
                    {filter === "active"
                      ? "No tracked outreach events yet. Click 'Sync SendPulse events' or switch to 'All Contacts' to inspect opportunities & budgets."
                      : "No contacts match this filter."}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <h3 className="mb-2 font-semibold">Campaign performance</h3>
          <table className="w-full text-left font-mono text-[11px]">
            <thead className="border-b border-hairline text-muted">
              <tr>
                <th className="py-1.5">Campaign</th>
                <th className="py-1.5">Targets</th>
                <th className="py-1.5">Sent</th>
                <th className="py-1.5">Replies</th>
                <th className="py-1.5">Bounces</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-hairline">
              {campaignMetrics.map((m) => (
                <tr key={m.campaign_id}>
                  <td className="py-1.5 font-sans font-medium">{m.name}</td>
                  <td className="py-1.5">{m.targets_count}</td>
                  <td className="py-1.5">{m.sent_count}</td>
                  <td className="py-1.5">{m.reply_count}</td>
                  <td className="py-1.5">{m.bounced_count}</td>
                </tr>
              ))}
              {campaignMetrics.length === 0 && (
                <tr>
                  <td colSpan={5} className="py-4 text-muted">No campaign data yet.</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <h3 className="mb-2 font-semibold">Pipeline breakdown</h3>
          <div className="space-y-2 font-mono text-[11px]">
            {pipelineMetrics.map((p) => (
              <div key={p.stage} className="flex justify-between rounded border border-hairline bg-canvas px-3 py-2">
                <span>{p.stage} ({p.deal_count})</span>
                <strong>${p.total_value_usd.toLocaleString()}</strong>
              </div>
            ))}
            {pipelineMetrics.length === 0 && <p className="text-muted">No deals in pipeline yet.</p>}
          </div>
        </div>
      </div>
    </div>
  );
}

const AI_PRESETS = [
  {
    label: "Groq (gsk_...)",
    name: "Groq Cloud",
    baseUrl: "https://api.groq.com/openai/v1",
    model: "qwen/qwen3.8-27b",
    isLocal: false,
  },
  {
    label: "OpenAI",
    name: "OpenAI Cloud",
    baseUrl: "https://api.openai.com/v1",
    model: "gpt-4.1-mini",
    isLocal: false,
  },
  {
    label: "xAI Grok (xai-...)",
    name: "xAI Grok",
    baseUrl: "https://api.x.ai/v1",
    model: "grok-3-mini",
    isLocal: false,
  },
  {
    label: "OpenRouter",
    name: "OpenRouter",
    baseUrl: "https://openrouter.ai/api/v1",
    model: "meta-llama/llama-3.3-70b-instruct",
    isLocal: false,
  },
  {
    label: "Ollama Local",
    name: "Ollama Local",
    baseUrl: "http://127.0.0.1:11434/v1",
    model: "qwen2.5",
    isLocal: true,
  },
];

export function SettingsView(props: {
  health: SystemHealth | null;
  services: ServiceOffering[];
  providers: AiProviderConfig[];
  sources: DiscoverySource[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { health, services, providers, sources, onRefresh, onNotify } = props;
  const [name, setName] = useState("Groq Cloud");
  const [baseUrl, setBaseUrl] = useState("https://api.groq.com/openai/v1");
  const [model, setModel] = useState("qwen/qwen3.8-27b");
  const [apiKey, setApiKey] = useState("");
  const [isLocal, setIsLocal] = useState(false);

  const [serperKey, setSerperKey] = useState("");
  const [braveKey, setBraveKey] = useState("");
  const [placesKey, setPlacesKey] = useState("");
  const [cseKey, setCseKey] = useState("");
  const [cseCx, setCseCx] = useState("");
  const [ollama, setOllama] = useState<OllamaStatus | null>(null);
  const [ollamaBusy, setOllamaBusy] = useState(false);

  // Cloud Postgres Mirror Sync state (URL stored strictly in macOS Keychain)
  const [pgStatus, setPgStatus] = useState<PostgresSyncStatus | null>(null);
  const [pgUrl, setPgUrl] = useState("");
  const [pgBusy, setPgBusy] = useState<string | null>(null);
  const [sendingPolicy, setSendingPolicy] = useState<"strict_consent" | "b2b_opt_out">("strict_consent");

  // Shared Google Cloud OAuth Client (used by both Google Calendar & Gmail)
  const [gOauth, setGOauth] = useState<GoogleOAuthConfigStatus | null>(null);
  const [gClientId, setGClientId] = useState("");
  const [gClientSecret, setGClientSecret] = useState("");
  const [gBusy, setGBusy] = useState(false);

  const refreshPg = () => {
    api.getPostgresSyncStatus().then(setPgStatus).catch(() => {});
    api.getGoogleOauthConfig().then(setGOauth).catch(() => {});
  };

  // Agency Profile state (used by AI email writer & reply assistant)
  const [agencyName, setAgencyName] = useState("");
  const [agencyWebsite, setAgencyWebsite] = useState("");
  const [agencyDesc, setAgencyDesc] = useState("");
  const [agencyPos, setAgencyPos] = useState("");
  const [editingSvcId, setEditingSvcId] = useState<string | null>(null);
  const [svcIcp, setSvcIcp] = useState("");
  const [svcPricing, setSvcPricing] = useState("");

  const refreshOllama = async () => {
    try {
      setOllama(await api.getOllamaStatus());
    } catch {
      // ignore in browser preview
    }
  };

  useEffect(() => {
    refreshOllama();
    refreshPg();
    api
      .getSendingPolicy()
      .then((p) => {
        if (p === "b2b_opt_out" || p === "strict_consent") setSendingPolicy(p);
      })
      .catch(() => {});
    api
      .getAgencyProfile()
      .then((p) => {
        if (p) {
          setAgencyName(p.name);
          setAgencyWebsite(p.website ?? "");
          setAgencyDesc(p.description ?? "");
          setAgencyPos(p.positioning ?? "");
        }
      })
      .catch(() => {});
  }, []);

  const hasKeyForSource = (sourceType: string) =>
    sources.some((s) => {
      if (s.source_type !== sourceType || !s.configuration_json) return false;
      try {
        return Boolean(JSON.parse(s.configuration_json).keychain_reference);
      } catch {
        return false;
      }
    });

  return (
    <div className="max-w-4xl space-y-4 text-xs">
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold">Local Runtime, Ollama & Safety Controls</h2>
          <button
            onClick={async () => {
              const path = await api.backupDatabaseNow();
              onNotify(path ? `SQLite backup created: ${path}` : "Desktop runtime required.");
            }}
            className="inline-flex items-center gap-1.5 rounded border border-hairline bg-canvas px-3 py-1.5 font-medium hover:border-accent"
          >
            <Database size={12} /> Backup SQLite now
          </button>
        </div>
        <dl className="mt-3 grid grid-cols-2 gap-3 font-mono text-[11px] sm:grid-cols-3">
          <div><dt className="text-muted">Data dir</dt><dd className="mt-0.5 break-all">{health?.app_data_dir}</dd></div>
          <div><dt className="text-muted">SQLite mode</dt><dd className="mt-0.5">{health?.wal_mode ? "WAL" : "memory"}</dd></div>
          <div><dt className="text-muted">RAM pressure</dt><dd className="mt-0.5">{health?.memory_pressure}</dd></div>
          <div><dt className="text-muted">Playwright sidecar</dt><dd className="mt-0.5">{health?.playwright_available ? "available" : "not installed"}</dd></div>
          <div>
            <dt className="text-muted">Ollama status</dt>
            <dd className="mt-0.5">
              {!ollama
                ? "checking..."
                : !ollama.installed
                  ? "not installed"
                  : ollama.running
                    ? ollama.managed_by_app
                      ? "running (managed by app)"
                      : "running (external)"
                    : "stopped"}
            </dd>
          </div>
          <div>
            <dt className="text-muted">Installed models</dt>
            <dd className="mt-0.5 truncate">
              {ollama?.models?.length ? ollama.models.join(", ") : "none detected"}
            </dd>
          </div>
        </dl>
        <div className="mt-3 flex flex-wrap gap-2">
          <button
            onClick={async () => {
              await api.setLocalAiEnabled(!health?.local_ai_enabled);
              await onRefresh();
              await refreshOllama();
              onNotify(
                !health?.local_ai_enabled
                  ? "Ollama auto-start enabled when app opens."
                  : "Ollama auto-start disabled.",
              );
            }}
            className="rounded border border-hairline bg-canvas px-3 py-1.5 font-medium hover:border-accent"
          >
            {health?.local_ai_enabled
              ? "Auto-start Ollama on launch: ON"
              : "Auto-start Ollama on launch: OFF"}
          </button>
          <button
            disabled={ollamaBusy}
            onClick={async () => {
              setOllamaBusy(true);
              try {
                if (ollama?.running && ollama.managed_by_app) {
                  const st = await api.stopOllamaNow();
                  setOllama(st);
                  onNotify("Stopped managed Ollama process.");
                } else {
                  const st = await api.startOllamaNow();
                  setOllama(st);
                  onNotify(
                    st.running
                      ? `Ollama running (${st.models.join(", ") || "no models pulled yet"}).`
                      : "Ollama started — waiting for server response.",
                  );
                }
              } catch (err) {
                onNotify(`Ollama error: ${String(err)}`);
              } finally {
                setOllamaBusy(false);
              }
            }}
            className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800 disabled:opacity-60"
          >
            {ollamaBusy
              ? "Working..."
              : ollama?.running && ollama.managed_by_app
                ? "Stop Ollama now"
                : ollama?.running
                  ? "Ollama already running"
                  : "Start Ollama now"}
          </button>
          <button
            onClick={refreshOllama}
            className="rounded border border-hairline bg-canvas px-3 py-1.5 hover:border-accent"
          >
            Refresh status
          </button>
        </div>
        <p className="mt-2 text-[11px] text-muted">
          When auto-start is ON, AI Sales OS launches <span className="font-mono">ollama serve</span> only while the app is open and stops it cleanly on quit (no background daemon left behind).
        </p>
        <div className="mt-3 flex flex-wrap items-center justify-between gap-2 border-t border-hairline pt-3">
          <div>
            <div className="font-semibold">Outbound Sending Policy</div>
            <div className="text-[11px] text-muted">
              Suppressions, invalid/bounce blocking, opt-out footer, <span className="font-mono">List-Unsubscribe</span> &amp; draft approval locks always apply in both modes.
            </div>
          </div>
          <select
            value={sendingPolicy}
            onChange={async (e) => {
              const next = e.target.value as "strict_consent" | "b2b_opt_out";
              try {
                const saved = await api.setSendingPolicy(next);
                setSendingPolicy(saved === "b2b_opt_out" ? "b2b_opt_out" : "strict_consent");
                onNotify(
                  saved === "b2b_opt_out"
                    ? "Outbound policy set to B2B opt-out (verified non-suppressed contacts allowed; opt-out enforced)."
                    : "Outbound policy set to Strict consent.",
                );
              } catch (err) {
                onNotify(`Failed updating sending policy: ${String(err)}`);
              }
            }}
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
          >
            <option value="b2b_opt_out">B2B opt-out policy (no consent row required)</option>
            <option value="strict_consent">Strict consent (requires recorded basis)</option>
          </select>
        </div>
      </div>

      {/* Single Shared Google Cloud OAuth Credential (Calendar + Gmail) */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold">Google Cloud OAuth (Shared — Calendar &amp; Gmail)</h2>
            <p className="mt-0.5 text-[11px] text-muted">
              Set once here and reused automatically across <strong>Meetings &amp; Calendar</strong> (Google Meet auto-invites) and <strong>Email Accounts</strong>. Stored strictly in macOS Keychain.
            </p>
          </div>
          <span
            className={`rounded-full px-2.5 py-0.5 font-mono text-[10px] font-semibold ${
              gOauth?.configured ? "bg-emerald-50 text-emerald-800" : "bg-canvas text-muted"
            }`}
          >
            {gOauth?.configured
              ? `● configured (${gOauth.client_id_preview ?? "Keychain"}${gOauth.has_secret ? " · secret saved" : ""})`
              : "not configured"}
          </span>
        </div>
        <div className="mt-3 flex flex-wrap gap-2">
          <input
            value={gClientId}
            onChange={(e) => setGClientId(e.target.value)}
            placeholder={gOauth?.configured ? "Update Client ID (leave blank to keep existing)" : "Google OAuth Client ID (.apps.googleusercontent.com)"}
            className="min-w-[260px] flex-1 rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
          />
          <input
            type="password"
            value={gClientSecret}
            onChange={(e) => setGClientSecret(e.target.value)}
            placeholder={gOauth?.has_secret ? "Update Client Secret (already saved)" : "Client Secret (optional for Desktop PKCE)"}
            className="min-w-[220px] rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
          />
          <button
            disabled={gBusy || !gClientId.trim()}
            onClick={async () => {
              setGBusy(true);
              try {
                const updated = await api.saveGoogleOauthConfig(
                  gClientId.trim(),
                  gClientSecret.trim() || undefined,
                );
                setGOauth(updated);
                setGClientId("");
                setGClientSecret("");
                onNotify("Saved shared Google Cloud OAuth credentials in macOS Keychain.");
              } catch (err) {
                onNotify(`Failed saving Google OAuth: ${String(err)}`);
              } finally {
                setGBusy(false);
              }
            }}
            className="rounded bg-accent px-3 py-1.5 text-[11px] font-medium text-white hover:bg-blue-800 disabled:opacity-40"
          >
            Save OAuth
          </button>
          <button
            disabled={gBusy || (!gOauth?.configured && !gClientId.trim())}
            onClick={async () => {
              setGBusy(true);
              try {
                const res = await api.connectGoogleCalendarBrowser(
                  gClientId.trim() || undefined,
                  gClientSecret.trim() || undefined,
                );
                refreshPg();
                onNotify(res.note);
              } catch (err) {
                onNotify(`Google Calendar OAuth failed: ${String(err)}`);
              } finally {
                setGBusy(false);
              }
            }}
            className="rounded border border-hairline bg-canvas px-3 py-1.5 text-[11px] font-medium hover:border-accent disabled:opacity-40"
          >
            Connect Google Calendar
          </button>
        </div>
      </div>

      {/* Cloud Postgres Backup Sync (Prisma Postgres / any Postgres) */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold">Cloud Postgres Backup Mirror</h2>
            <p className="mt-0.5 text-[11px] text-muted">
              Mirrors all companies, contacts, opportunities, research reports, verifications, consent records, suppressions &amp; CRM data automatically every 15 minutes while the app is open. Connection URL is stored strictly in macOS Keychain.
            </p>
          </div>
          <span
            className={`rounded-full px-2.5 py-0.5 font-mono text-[10px] font-semibold ${
              pgStatus?.configured
                ? "bg-emerald-50 text-emerald-800"
                : "bg-canvas text-muted"
            }`}
          >
            {pgStatus?.configured ? `● connected (${pgStatus.host_preview ?? "postgres"})` : "not configured"}
          </span>
        </div>
        <div className="mt-3 flex flex-wrap gap-2">
          <input
            type="password"
            value={pgUrl}
            onChange={(e) => setPgUrl(e.target.value)}
            placeholder="postgres://user:pass@host:5432/postgres?sslmode=require (stored in Keychain)"
            className="min-w-[280px] flex-1 rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
          />
          <button
            disabled={!pgUrl.trim() || pgBusy !== null}
            onClick={async () => {
              setPgBusy("save");
              try {
                const st = await api.savePostgresSyncConfig(pgUrl.trim(), true);
                setPgStatus(st);
                setPgUrl("");
                onNotify("Postgres backup URL saved securely in macOS Keychain.");
              } catch (err) {
                onNotify(`Failed saving Postgres URL: ${String(err)}`);
              } finally {
                setPgBusy(null);
              }
            }}
            className="rounded bg-ink px-3 py-1.5 font-medium text-white hover:opacity-90 disabled:opacity-40"
          >
            Save to Keychain
          </button>
          <button
            disabled={!pgStatus?.configured || pgBusy !== null}
            onClick={async () => {
              setPgBusy("sync");
              try {
                const res = await api.syncToPostgresNow();
                refreshPg();
                onNotify(
                  `Synced to Postgres: ${res.companies} companies, ${res.contacts} contacts, ${res.opportunities} opportunities (${res.total_rows} total rows).`,
                );
              } catch (err) {
                refreshPg();
                onNotify(`Postgres sync failed: ${String(err)}`);
              } finally {
                setPgBusy(null);
              }
            }}
            className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800 disabled:opacity-40"
          >
            {pgBusy === "sync" ? "Syncing..." : "Sync now"}
          </button>
          <button
            disabled={!pgStatus?.configured || pgBusy !== null}
            onClick={async () => {
              setPgBusy("restore");
              try {
                const res = await api.restoreFromPostgresNow();
                await onRefresh();
                onNotify(
                  `Restored missing records: ${res.companies} companies, ${res.contacts} contacts, ${res.suppressions} suppressions.`,
                );
              } catch (err) {
                onNotify(`Restore failed: ${String(err)}`);
              } finally {
                setPgBusy(null);
              }
            }}
            className="rounded border border-hairline bg-canvas px-3 py-1.5 font-medium hover:border-accent disabled:opacity-40"
          >
            {pgBusy === "restore" ? "Restoring..." : "Restore missing"}
          </button>
        </div>
        {pgStatus && (
          <div className="mt-2 flex flex-wrap items-center gap-4 font-mono text-[10px] text-muted">
            <label className="inline-flex items-center gap-1.5 text-ink">
              <input
                type="checkbox"
                checked={pgStatus.auto_sync_enabled}
                onChange={async (e) => {
                  const st = await api.savePostgresSyncConfig(undefined, e.target.checked);
                  setPgStatus(st);
                  onNotify(`Auto Postgres sync ${e.target.checked ? "enabled" : "paused"}.`);
                }}
              />
              Auto-sync every 15 min
            </label>
            <span>Last sync: {pgStatus.last_sync_at ?? "never"}</span>
            <span>Synced: {pgStatus.companies_synced} co · {pgStatus.contacts_synced} ct · {pgStatus.total_rows_synced} rows</span>
            {pgStatus.last_error && (
              <span className="text-red-700">Error: {pgStatus.last_error}</span>
            )}
          </div>
        )}
      </div>

      {/* Discovery & People Search API Keys */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h3 className="text-sm font-semibold">Search & People-Discovery API Keys (macOS Keychain)</h3>
        <p className="mt-1 text-muted">
          Keys are saved strictly in <strong>macOS Keychain</strong> (never in SQLite or logs). Adding a <strong>Serper.dev</strong> key also enables automatic public CEO/Founder/CTO lookup during lead research!
        </p>
        <div className="mt-3 space-y-2.5">
          {[
            {
              sourceType: "serper_search",
              name: "Serper Google Search & People",
              placeholder: "Paste Serper API key...",
              value: serperKey,
              setValue: setSerperKey,
              tier: "2,500 free credits · Google Search + Founder/CEO lookup",
              url: "https://serper.dev/",
            },
            {
              sourceType: "brave_search",
              name: "Brave Web Search API",
              placeholder: "Paste Brave API key...",
              value: braveKey,
              setValue: setBraveKey,
              tier: "2,000 free/mo · hard guard 60/day · 1,800/mo · smart syntax",
              url: "https://brave.com/search/api/",
            },
            {
              sourceType: "google_places",
              name: "Google Maps / Places API",
              placeholder: "Paste Google Places API key...",
              value: placesKey,
              setValue: setPlacesKey,
              tier: "1,000 free/mo · hard guard 25/day · 800/mo",
              url: "https://console.cloud.google.com/apis/library/places-backend.googleapis.com",
            },
          ].map((item) => {
            const saved = hasKeyForSource(item.sourceType);
            return (
              <div
                key={item.sourceType}
                className="flex flex-wrap items-center gap-2 rounded border border-hairline bg-canvas p-2.5"
              >
                <div className="min-w-[200px] flex-1">
                  <div className="flex items-center gap-2 font-medium text-ink">
                    <span>{item.name}</span>
                    {saved && (
                      <span className="rounded bg-teal-50 px-1.5 py-0.5 font-mono text-[10px] text-teal-800">
                        Key saved
                      </span>
                    )}
                  </div>
                  <div className="text-[10px] text-muted">
                    {item.tier} ·{" "}
                    <button
                      onClick={() => api.openExternalUrl(item.url)}
                      className="text-accent hover:underline"
                    >
                      Get key ↗
                    </button>
                  </div>
                </div>
                <input
                  type="password"
                  value={item.value}
                  onChange={(e) => item.setValue(e.target.value)}
                  placeholder={saved ? "Saved — paste new key to replace" : item.placeholder}
                  className="w-60 rounded border border-hairline bg-surface px-2.5 py-1.5 font-mono text-[11px]"
                />
                <button
                  onClick={async () => {
                    if (!item.value.trim()) {
                      onNotify(`Paste an API key for ${item.name} first.`);
                      return;
                    }
                    try {
                      await api.saveDiscoveryApiKey(item.sourceType, item.name, item.value.trim());
                      item.setValue("");
                      onNotify(`Saved ${item.name} key to macOS Keychain & enabled source.`);
                      await onRefresh();
                    } catch (err) {
                      onNotify(`Save failed: ${String(err)}`);
                    }
                  }}
                  className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
                >
                  Save key
                </button>
              </div>
            );
          })}
          {/* Google Custom Search JSON API (Smart Boolean Syntax — 90/day · 2,700/mo free guard) */}
          <div className="flex flex-wrap items-center gap-2 rounded border border-hairline bg-canvas p-2.5">
            <div className="min-w-[200px] flex-1">
              <div className="flex items-center gap-2 font-medium text-ink">
                <span>Google Custom Search (CSE · Smart Syntax)</span>
                {hasKeyForSource("google_custom_search") && (
                  <span className="rounded bg-teal-50 px-1.5 py-0.5 font-mono text-[10px] text-teal-800">
                    Key saved
                  </span>
                )}
              </div>
              <div className="text-[10px] text-muted">
                100 free Google queries/day · hard guard 90/day · 2,700/mo · runs site:reddit / site:quora / site:linkedin / hiring syntax ·{" "}
                <button
                  onClick={() => api.openExternalUrl("https://programmablesearchengine.google.com/controlpanel/all")}
                  className="text-accent hover:underline"
                >
                  Create Search Engine ↗
                </button>
              </div>
            </div>
            <input
              type="password"
              value={cseKey}
              onChange={(e) => setCseKey(e.target.value)}
              placeholder={hasKeyForSource("google_custom_search") ? "Update API key (optional)" : "Google API key"}
              className="w-44 rounded border border-hairline bg-surface px-2.5 py-1.5 font-mono text-[11px]"
            />
            <input
              value={cseCx}
              onChange={(e) => setCseCx(e.target.value)}
              placeholder="Search Engine ID (cx)"
              className="w-44 rounded border border-hairline bg-surface px-2.5 py-1.5 font-mono text-[11px]"
            />
            <button
              onClick={async () => {
                if (!cseCx.trim()) {
                  onNotify("Enter your Google Search Engine ID (cx) from Programmable Search Engine.");
                  return;
                }
                try {
                  await api.saveGoogleCseConfig(cseKey.trim(), cseCx.trim());
                  setCseKey("");
                  onNotify("Saved Google Custom Search (CSE) with 90/day · 2,700/mo free-tier guard!");
                  await onRefresh();
                } catch (err) {
                  onNotify(`Save failed: ${String(err)}`);
                }
              }}
              className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
            >
              Save CSE
            </button>
          </div>
        </div>
      </div>

      {/* AI Providers */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">AI Reasoning Providers (Keychain)</h3>
          <span className="text-[11px] text-muted">
            Tip: keys starting with <span className="font-mono">gsk_</span> are <strong>Groq</strong> (not xAI Grok).
          </span>
        </div>
        <div className="mt-2.5 flex flex-wrap gap-1.5">
          {AI_PRESETS.map((preset) => (
            <button
              key={preset.label}
              onClick={() => {
                setName(preset.name);
                setBaseUrl(preset.baseUrl);
                setModel(preset.model);
                setIsLocal(preset.isLocal);
              }}
              className="rounded-full border border-hairline bg-canvas px-2.5 py-1 text-[11px] font-medium hover:border-accent hover:text-accent"
            >
              {preset.label}
            </button>
          ))}
        </div>
        <div className="mt-3 grid grid-cols-2 gap-2">
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Provider name" className="rounded border border-hairline bg-canvas px-2 py-1.5" />
          <input value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} placeholder="Base URL" className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono" />
          <input value={model} onChange={(e) => setModel(e.target.value)} placeholder="Default model" className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono" />
          <input type="password" value={apiKey} onChange={(e) => setApiKey(e.target.value)} placeholder="API key (stored in Keychain)" className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono" />
        </div>
        <div className="mt-2 flex items-center justify-between">
          <label className="flex items-center gap-1.5 text-muted">
            <input type="checkbox" checked={isLocal} onChange={(e) => setIsLocal(e.target.checked)} />
            Local model provider (auto-throttled on memory pressure)
          </label>
          <button
            onClick={async () => {
              try {
                await api.saveAiProvider({
                  name,
                  providerType: isLocal ? "ollama" : "openai_compatible",
                  baseUrl,
                  defaultModel: model,
                  apiKey: apiKey || undefined,
                  isLocal,
                  enabled: true,
                });
                setApiKey("");
                onNotify(`Saved AI provider "${name}" (key stored in macOS Keychain).`);
                await onRefresh();
              } catch (err) {
                onNotify(`Save failed: ${String(err)}`);
              }
            }}
            className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
          >
            Save provider
          </button>
        </div>
        {providers.length > 0 && (
          <div className="mt-3 space-y-1.5 font-mono text-[11px]">
            {providers.map((p) => (
              <div key={p.id} className="flex flex-wrap items-center justify-between gap-2 rounded border border-hairline bg-canvas px-2.5 py-1.5">
                <span>
                  {p.name} · {p.default_model}{" "}
                  <span className={p.keychain_reference ? "text-teal-800" : "text-muted"}>
                    ({p.is_local ? "local" : p.keychain_reference ? "key saved" : "no key"})
                  </span>
                </span>
                <div className="inline-flex gap-1.5">
                  <button
                    onClick={async () => {
                      try {
                        const msg = await api.testAiProvider(p.id);
                        onNotify(msg);
                      } catch (err) {
                        onNotify(`AI test failed: ${String(err)}`);
                      }
                    }}
                    className="rounded border border-hairline bg-surface px-2 py-0.5 text-[10px] hover:border-accent"
                  >
                    Test
                  </button>
                  <button
                    onClick={async () => {
                      await api.deleteAiProvider(p.id);
                      onNotify(`Deleted provider "${p.name}".`);
                      await onRefresh();
                    }}
                    className="rounded border border-hairline bg-surface px-2 py-0.5 text-red-700 hover:bg-red-50"
                  >
                    <Trash2 size={11} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Agency Profile Knowledge Base */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h3 className="text-sm font-semibold">Agency Profile & Positioning (AI Knowledge Base)</h3>
        <p className="mt-1 text-muted">
          Tell AI Sales OS who you are so generated emails, follow-ups, and reply drafts pitch <strong>your</strong> actual capabilities truthfully.
        </p>
        <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
          <input value={agencyName} onChange={(e) => setAgencyName(e.target.value)} placeholder="Your agency / studio name" className="rounded border border-hairline bg-canvas px-2.5 py-1.5" />
          <input value={agencyWebsite} onChange={(e) => setAgencyWebsite(e.target.value)} placeholder="https://youragency.com" className="rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono" />
          <textarea value={agencyDesc} onChange={(e) => setAgencyDesc(e.target.value)} rows={2} placeholder="What you build & proven results..." className="rounded border border-hairline bg-canvas p-2 sm:col-span-2" />
          <input value={agencyPos} onChange={(e) => setAgencyPos(e.target.value)} placeholder="Positioning / target clients / delivery style" className="rounded border border-hairline bg-canvas px-2.5 py-1.5 sm:col-span-2" />
        </div>
        <div className="mt-2 flex justify-end">
          <button
            onClick={async () => {
              if (!agencyName.trim()) {
                onNotify("Enter your agency name first.");
                return;
              }
              await api.saveAgencyProfile({
                name: agencyName.trim(),
                website: agencyWebsite.trim() || undefined,
                description: agencyDesc.trim() || undefined,
                positioning: agencyPos.trim() || undefined,
              });
              onNotify("Saved agency profile for AI email & opportunity generation.");
            }}
            className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
          >
            Save agency profile
          </button>
        </div>
      </div>

      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h3 className="text-sm font-semibold">Service categories & ICPs ({services.length})</h3>
        <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
          {services.map((s) => (
            <div key={s.id} className="rounded border border-hairline bg-canvas p-2.5">
              <div className="flex items-start justify-between gap-2">
                <div className="font-medium">{s.name}</div>
                <button
                  onClick={() => {
                    if (editingSvcId === s.id) {
                      setEditingSvcId(null);
                    } else {
                      setEditingSvcId(s.id);
                      setSvcIcp(s.ideal_customer_profile ?? "");
                      setSvcPricing(s.pricing_guidance ?? "");
                    }
                  }}
                  className="text-[10px] text-accent hover:underline"
                >
                  {editingSvcId === s.id ? "Close" : "Edit ICP"}
                </button>
              </div>
              <div className="mt-0.5 text-[11px] text-muted">{s.description}</div>
              {editingSvcId === s.id ? (
                <div className="mt-2 space-y-1.5">
                  <input value={svcIcp} onChange={(e) => setSvcIcp(e.target.value)} placeholder="Ideal customer profile..." className="w-full rounded border border-hairline bg-surface px-2 py-1 text-[11px]" />
                  <input value={svcPricing} onChange={(e) => setSvcPricing(e.target.value)} placeholder="Pricing range (e.g. $5k-$15k)" className="w-full rounded border border-hairline bg-surface px-2 py-1 text-[11px]" />
                  <button
                    onClick={async () => {
                      await api.updateService({
                        id: s.id,
                        description: s.description ?? undefined,
                        idealCustomerProfile: svcIcp.trim() || undefined,
                        pricingGuidance: svcPricing.trim() || undefined,
                      });
                      setEditingSvcId(null);
                      onNotify(`Updated ICP & pricing for ${s.name}.`);
                      await onRefresh();
                    }}
                    className="rounded bg-accent px-2.5 py-1 text-[10px] font-medium text-white"
                  >
                    Save ICP
                  </button>
                </div>
              ) : (
                (s.ideal_customer_profile || s.pricing_guidance) && (
                  <div className="mt-1 font-mono text-[10px] text-teal-800">
                    {s.ideal_customer_profile ? `ICP: ${s.ideal_customer_profile}` : ""}{" "}
                    {s.pricing_guidance ? `· ${s.pricing_guidance}` : ""}
                  </div>
                )
              )}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
