import { useState } from "react";
import { CheckSquare, Database, Globe, KeyRound, Plus, Trash2 } from "lucide-react";
import { api } from "../lib/api";
import type {
  AiProviderConfig,
  Asset,
  CampaignMetric,
  Company,
  Deal,
  DnsCheck,
  DomainRecord,
  EmailAccount,
  PipelineMetric,
  PkceChallenge,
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

  return (
    <div className="space-y-4">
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
          <div className="mb-2 font-semibold">Connect Gmail (1-Click Browser OAuth)</div>
          <p className="text-muted">
            Click <strong>Connect with Google</strong> to open your browser, grant permission, and automatically save your OAuth tokens inside <strong>macOS Keychain</strong>. Never enter a Gmail password.
          </p>
          <div className="mt-2 space-y-2">
            <input value={clientId} onChange={(e) => setClientId(e.target.value)} placeholder="Google OAuth Client ID (Desktop app)" className="w-full rounded border border-hairline bg-canvas px-2 py-1.5" />
            <input type="password" value={clientSecret} onChange={(e) => setClientSecret(e.target.value)} placeholder="Optional Client Secret (if required by your Google app)" className="w-full rounded border border-hairline bg-canvas px-2 py-1.5" />
            <div className="flex flex-wrap gap-2">
              <button
                disabled={oauthWaiting}
                onClick={async () => {
                  if (!clientId.trim()) {
                    onNotify("Enter your Google OAuth Client ID first (create a Desktop app credential in Google Cloud Console).");
                    return;
                  }
                  setOauthWaiting(true);
                  onNotify("Opening Google sign-in in your browser — approve access to finish connecting...");
                  try {
                    const acct = await api.connectGmailBrowser(
                      clientId.trim(),
                      clientSecret.trim() || undefined,
                      email.trim() || undefined,
                    );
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
                Get OAuth Client ID ↗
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

export function AnalyticsView(props: {
  campaignMetrics: CampaignMetric[];
  pipelineMetrics: PipelineMetric[];
}) {
  const { campaignMetrics, pipelineMetrics } = props;
  return (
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
  );
}

export function SettingsView(props: {
  health: SystemHealth | null;
  services: ServiceOffering[];
  providers: AiProviderConfig[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { health, services, providers, onRefresh, onNotify } = props;
  const [name, setName] = useState("OpenAI Cloud");
  const [baseUrl, setBaseUrl] = useState("https://api.openai.com/v1");
  const [model, setModel] = useState("gpt-4.1-mini");
  const [apiKey, setApiKey] = useState("");
  const [isLocal, setIsLocal] = useState(false);

  return (
    <div className="max-w-4xl space-y-4 text-xs">
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold">Local Runtime & Safety Controls</h2>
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
          <div><dt className="text-muted">Local AI (Ollama)</dt><dd className="mt-0.5">{health?.local_ai_enabled ? "enabled" : "off (cloud-first)"}</dd></div>
          <div><dt className="text-muted">Secrets</dt><dd className="mt-0.5">macOS Keychain</dd></div>
        </dl>
        <div className="mt-3">
          <button
            onClick={async () => {
              await api.setLocalAiEnabled(!health?.local_ai_enabled);
              await onRefresh();
            }}
            className="rounded border border-hairline bg-canvas px-3 py-1.5 font-medium hover:border-accent"
          >
            {health?.local_ai_enabled ? "Disable optional local AI" : "Enable optional local AI (Ollama)"}
          </button>
        </div>
      </div>

      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h3 className="text-sm font-semibold">AI Providers (API keys stored in Keychain)</h3>
        <div className="mt-3 grid grid-cols-2 gap-2">
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Provider name" className="rounded border border-hairline bg-canvas px-2 py-1.5" />
          <input value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} placeholder="Base URL" className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono" />
          <input value={model} onChange={(e) => setModel(e.target.value)} placeholder="Default model" className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono" />
          <input type="password" value={apiKey} onChange={(e) => setApiKey(e.target.value)} placeholder="API key (stored in Keychain)" className="rounded border border-hairline bg-canvas px-2 py-1.5" />
        </div>
        <div className="mt-2 flex items-center justify-between">
          <label className="flex items-center gap-1.5 text-muted">
            <input type="checkbox" checked={isLocal} onChange={(e) => setIsLocal(e.target.checked)} />
            Local model provider (auto-throttled on memory pressure)
          </label>
          <button
            onClick={async () => {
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
              onNotify(`Saved AI provider "${name}".`);
              await onRefresh();
            }}
            className="rounded bg-accent px-3 py-1.5 font-medium text-white"
          >
            Save provider
          </button>
        </div>
        {providers.length > 0 && (
          <div className="mt-3 space-y-1.5 font-mono text-[11px]">
            {providers.map((p) => (
              <div key={p.id} className="flex justify-between rounded border border-hairline bg-canvas px-2.5 py-1.5">
                <span>{p.name} · {p.default_model}</span>
                <span className="text-muted">{p.is_local ? "local" : "cloud"}</span>
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h3 className="text-sm font-semibold">Free Discovery API Keys (Optional · macOS Keychain)</h3>
        <p className="mt-1 text-muted">
          The app already runs <strong>4 free zero-key global sources</strong> out of the box (OpenStreetMap, Hacker News, Wikidata, GitHub). Add any free-tier API key below in Lead Discovery to multiply coverage across Google Maps & Search:
        </p>
        <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
          {[
            { name: "Brave Search API", tier: "Free tier: 2,000 queries/mo", url: "https://brave.com/search/api/" },
            { name: "Serper.dev (Google Search & Maps)", tier: "Free: 2,500 credits on signup", url: "https://serper.dev/" },
            { name: "Google Custom Search JSON", tier: "Free: 100 queries/day", url: "https://developers.google.com/custom-search/v1/overview" },
            { name: "Groq / OpenRouter (Free LLM tier)", tier: "Fast free/low-cost cloud reasoning", url: "https://console.groq.com/" },
          ].map((item) => (
            <button
              key={item.name}
              onClick={() => api.openExternalUrl(item.url)}
              className="rounded border border-hairline bg-canvas p-2.5 text-left hover:border-accent"
            >
              <div className="font-medium text-ink">{item.name} ↗</div>
              <div className="mt-0.5 text-[11px] text-muted">{item.tier}</div>
            </button>
          ))}
        </div>
      </div>

      <div className="rounded-lg border border-hairline bg-surface p-4">
        <h3 className="text-sm font-semibold">Service categories ({services.length})</h3>
        <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
          {services.map((s) => (
            <div key={s.id} className="rounded border border-hairline bg-canvas p-2.5">
              <div className="font-medium">{s.name}</div>
              <div className="mt-0.5 text-[11px] text-muted">{s.description}</div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
