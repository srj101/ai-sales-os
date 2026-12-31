import { useEffect, useState } from "react";
import { CheckCircle2, Download, Search, Send, ShieldAlert, UploadCloud, UserPlus } from "lucide-react";
import { api } from "../lib/api";
import type {
  Company,
  Contact,
  CuratedLead,
  EligibilityCheck,
  EspSyncConfig,
  EspSyncResult,
  Opportunity,
  ResearchEvidence,
  ResearchReport,
  Suppression,
} from "../lib/types";

export function CompaniesView(props: {
  companies: Company[];
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { companies, searchQuery, onSearchChange, onRefresh, onNotify } = props;
  const [selected, setSelected] = useState<Company | null>(null);
  const [companyContacts, setCompanyContacts] = useState<Contact[]>([]);
  const [report, setReport] = useState<ResearchReport | null>(null);
  const [evidence, setEvidence] = useState<ResearchEvidence[]>([]);

  const inspectCompany = async (c: Company) => {
    setSelected(c);
    const [r, ct] = await Promise.all([
      api.getResearchReport(c.id),
      api.listContacts(c.id),
    ]);
    setReport(r);
    setCompanyContacts(ct);
    if (r) {
      setEvidence(await api.listResearchEvidence(r.id));
    } else {
      setEvidence([]);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
      <div className="space-y-3 lg:col-span-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex max-w-md flex-1 items-center gap-2 rounded-md border border-hairline bg-surface px-3 py-2">
            <Search size={14} className="text-muted" />
            <input
              value={searchQuery}
              onChange={(e) => onSearchChange(e.target.value)}
              placeholder="Search companies (SQLite FTS5)..."
              className="w-full bg-transparent text-xs focus:outline-none"
            />
          </div>
          <label className="inline-flex cursor-pointer items-center gap-1.5 rounded-md bg-accent px-3 py-2 text-xs font-medium text-white hover:bg-blue-800">
            <UploadCloud size={13} /> Import CSV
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
                  onNotify(`Imported ${created} companies from ${file.name} (${dedup} deduplicated). Research queued automatically.`);
                  await onRefresh();
                } catch (err) {
                  onNotify(`CSV import failed: ${String(err)}`);
                }
              }}
            />
          </label>
        </div>

        <div className="overflow-hidden rounded-lg border border-hairline bg-surface">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-hairline bg-canvas text-[11px] font-medium text-muted">
              <tr>
                <th className="px-3 py-2.5">Company / Source</th>
                <th className="px-3 py-2.5">Email / Phone</th>
                <th className="px-3 py-2.5">Category / Size</th>
                <th className="px-3 py-2.5">Location</th>
                <th className="px-3 py-2.5">Score</th>
                <th className="px-3 py-2.5 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-hairline">
              {companies.length === 0 ? (
                <tr>
                  <td colSpan={6} className="px-3.5 py-6 text-center text-muted">
                    No companies discovered yet. Open Lead Discovery and click Start discovery now.
                  </td>
                </tr>
              ) : (
                companies.map((c) => (
                  <tr
                    key={c.id}
                    onClick={() => inspectCompany(c)}
                    className={`cursor-pointer hover:bg-canvas ${
                      selected?.id === c.id ? "bg-blue-50/40" : ""
                    }`}
                  >
                    <td className="px-3 py-2.5">
                      <div className="flex items-center gap-1.5 font-medium">
                        <span>{c.name}</span>
                        {c.source_status === "low_fit" && (
                          <span className="rounded bg-amber-100 px-1.5 py-0.5 font-mono text-[9px] text-amber-800">
                            low fit
                          </span>
                        )}
                      </div>
                      <div className="font-mono text-[10px] text-muted">
                        {c.primary_domain ?? "—"} · {c.collection_source ?? "manual"}
                      </div>
                    </td>
                    <td className="px-3 py-2.5 font-mono text-[10px]">
                      <div className="truncate max-w-[160px]">{c.primary_email ?? "—"}</div>
                      <div className="text-muted">{c.phone ?? "—"}</div>
                    </td>
                    <td className="px-3 py-2.5">
                      <div>{c.industry ?? "—"}</div>
                      <div className="font-mono text-[10px] text-muted">{c.employee_range ?? "—"}</div>
                    </td>
                    <td className="px-3 py-2.5 text-muted">
                      {[c.city, c.country].filter(Boolean).join(", ") || "—"}
                    </td>
                    <td className="px-3 py-2.5 font-mono font-semibold tabular-nums">
                      {c.lead_score.toFixed(0)}
                    </td>
                    <td className="px-3 py-2.5 text-right">
                      <button
                        onClick={async (e) => {
                          e.stopPropagation();
                          try {
                            const jid = await api.startCompanyResearch(c.id);
                            onNotify(jid ? `Queued deep research ${jid.slice(0, 8)}.` : "Desktop runtime required.");
                            await onRefresh();
                          } catch (err) {
                            onNotify(`Error: ${String(err)}`);
                          }
                        }}
                        className="rounded border border-hairline bg-canvas px-2 py-1 text-[11px] font-medium hover:border-accent hover:text-accent"
                      >
                        Enrich
                      </button>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>

      <aside className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        {!selected ? (
          <p className="text-muted">
            Select a company to view its full buyer dossier (email, phone, decision-maker & position, business summary, pain point, pitch summary, and buyer rationale).
          </p>
        ) : (
          <div className="space-y-3">
            <div>
              <div className="flex items-start justify-between gap-2">
                <h3 className="text-sm font-semibold">{selected.name}</h3>
                <span className="rounded bg-blue-50 px-2 py-0.5 font-mono text-[10px] font-semibold text-accent">
                  {selected.lead_score.toFixed(0)}/100
                </span>
              </div>
              <p className="font-mono text-[11px] text-muted">{selected.website ?? "No website"}</p>
            </div>

            <dl className="grid grid-cols-2 gap-2 rounded border border-hairline bg-canvas p-2.5 text-[11px]">
              <div><dt className="text-muted">Email</dt><dd className="font-mono truncate">{selected.primary_email ?? "—"}</dd></div>
              <div><dt className="text-muted">Phone</dt><dd className="font-mono">{selected.phone ?? "—"}</dd></div>
              <div><dt className="text-muted">Location</dt><dd>{[selected.city, selected.country].filter(Boolean).join(", ") || "—"}</dd></div>
              <div><dt className="text-muted">Category</dt><dd>{selected.industry ?? "—"}</dd></div>
              <div><dt className="text-muted">Size</dt><dd>{selected.employee_range ?? "—"}</dd></div>
              <div><dt className="text-muted">Source</dt><dd className="font-mono">{selected.collection_source ?? "manual"}</dd></div>
            </dl>

            <div className="space-y-2">
              <div>
                <div className="font-semibold">Business summary</div>
                <p className="mt-0.5 text-muted">{selected.business_summary ?? selected.description ?? "Click Enrich to crawl & build summary."}</p>
              </div>
              <div>
                <div className="font-semibold text-amber-800">Pain point (hypothesis)</div>
                <p className="mt-0.5 text-muted">{selected.pain_point ?? "Pending enrichment."}</p>
              </div>
              <div>
                <div className="font-semibold text-accent">Pitch summary</div>
                <p className="mt-0.5 text-muted">{selected.pitch_summary ?? "Pending enrichment."}</p>
              </div>
              <div>
                <div className="font-semibold text-teal-800">Why potential buyer</div>
                <p className="mt-0.5 text-muted">{selected.buyer_reason ?? "Pending enrichment."}</p>
              </div>
            </div>

            <div className="border-t border-hairline pt-2.5">
              <div className="font-semibold">Contacts & positions ({companyContacts.length})</div>
              {companyContacts.length === 0 ? (
                <p className="mt-1 text-muted">None extracted yet — click Enrich or Scan public emails.</p>
              ) : (
                <div className="mt-1.5 space-y-1">
                  {companyContacts.map((ct) => {
                    const isGeneric = (ct.job_title ?? "").toLowerCase().includes("generic");
                    return (
                      <div key={ct.id} className="rounded border border-hairline bg-canvas px-2 py-1.5">
                        <div className="flex items-center justify-between gap-2">
                          <div className="font-medium">
                            {ct.full_name ?? "Contact"} ·{" "}
                            <span className="text-muted">{ct.job_title ?? "Role unknown"}</span>
                          </div>
                          <span
                            className={`rounded px-1.5 py-0.5 font-mono text-[9px] ${
                              isGeneric
                                ? "bg-slate-200 text-slate-600"
                                : "bg-teal-50 text-teal-800"
                            }`}
                          >
                            {isGeneric ? "generic" : "person"}
                          </span>
                        </div>
                        <div className="flex items-center justify-between gap-2 font-mono text-[10px] text-muted">
                          <span className="truncate">
                            {ct.email ?? "—"} {ct.phone ? `· ${ct.phone}` : ""}
                          </span>
                          {ct.linkedin_url && (
                            <button
                              onClick={() => api.openExternalUrl(ct.linkedin_url!)}
                              className="shrink-0 text-accent hover:underline"
                            >
                              LinkedIn ↗
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            <div className="flex flex-wrap gap-2">
              <button
                onClick={async () => {
                  try {
                    const found = await api.discoverContactsFromWebsite(selected.id);
                    onNotify(`Discovered ${found.length} new public contact(s).`);
                    await onRefresh();
                    await inspectCompany(selected);
                  } catch (err) {
                    onNotify(`Contact scan failed: ${String(err)}`);
                  }
                }}
                className="rounded border border-hairline bg-canvas px-2.5 py-1 text-[11px] font-medium hover:border-accent hover:text-accent"
              >
                Scan public emails
              </button>
              <button
                onClick={async () => {
                  const jid = await api.startCompanyResearch(selected.id);
                  onNotify(`Queued deep multi-page enrichment ${jid.slice(0, 8)}.`);
                }}
                className="rounded bg-accent px-2.5 py-1 text-[11px] font-medium text-white hover:bg-blue-800"
              >
                Deep enrich now
              </button>
            </div>

            {report && evidence.length > 0 && (
              <div className="border-t border-hairline pt-2.5">
                <div className="font-semibold">Verified evidence ({evidence.length})</div>
                <div className="mt-1 space-y-1.5">
                  {evidence.map((ev) => (
                    <div key={ev.id} className="rounded border border-hairline bg-canvas p-2">
                      <span className="font-mono text-[10px] uppercase text-accent">
                        {ev.evidence_type}
                      </span>
                      <p className="mt-0.5">{ev.statement}</p>
                      <div className="truncate font-mono text-[10px] text-muted">{ev.source_url}</div>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}
      </aside>
    </div>
  );
}

export function OpportunitiesView(props: {
  opportunities: Opportunity[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { opportunities, onRefresh, onNotify } = props;
  return (
    <div className="space-y-3">
      {opportunities.length === 0 ? (
        <div className="rounded-lg border border-hairline bg-surface p-6 text-xs text-muted">
          No opportunities identified yet. Every opportunity distinguishes verified observations
          from AI hypotheses before human approval.
        </div>
      ) : (
        opportunities.map((o) => (
          <div key={o.id} className="rounded-lg border border-hairline bg-surface p-4 text-xs">
            <div className="flex items-start justify-between gap-4">
              <div>
                <div className="text-sm font-semibold">{o.title}</div>
                <div className="mt-1 text-muted">
                  <span className="font-medium text-ink">Hypothesis:</span>{" "}
                  {o.problem_hypothesis ?? "—"}
                </div>
                <div className="mt-0.5 text-muted">
                  <span className="font-medium text-ink">Proposed solution:</span>{" "}
                  {o.proposed_solution ?? "—"}
                </div>
                <div className="mt-2 flex gap-3 font-mono text-[11px]">
                  <span>relevance: {(o.relevance_score * 100).toFixed(0)}%</span>
                  <span>evidence: {(o.evidence_score * 100).toFixed(0)}%</span>
                  <span>status: {o.status}</span>
                </div>
              </div>
              <div className="flex shrink-0 gap-2">
                {o.status !== "approved" && (
                  <button
                    onClick={async () => {
                      await api.approveOpportunity(o.id);
                      onNotify("Opportunity approved.");
                      await onRefresh();
                    }}
                    className="inline-flex items-center gap-1 rounded-md bg-accent px-2.5 py-1.5 text-[11px] font-medium text-white hover:bg-blue-800"
                  >
                    <CheckCircle2 size={12} /> Approve
                  </button>
                )}
              </div>
            </div>
          </div>
        ))
      )}
    </div>
  );
}

export function ContactsView(props: {
  companies: Company[];
  contacts: Contact[];
  suppressions: Suppression[];
  onDraftForContact?: (contactId: string) => void;
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { companies, contacts, suppressions, onDraftForContact, onRefresh, onNotify } = props;
  const [fullName, setFullName] = useState("");
  const [jobTitle, setJobTitle] = useState("CTO");
  const [email, setEmail] = useState("");
  const [country, setCountry] = useState("US");
  const [companyId, setCompanyId] = useState("");
  const [supEmail, setSupEmail] = useState("");
  const [supReason, setSupReason] = useState("unsubscribe");
  const [lastCheck, setLastCheck] = useState<EligibilityCheck | null>(null);
  const [curated, setCurated] = useState<CuratedLead[]>([]);
  const [viewMode, setViewMode] = useState<"green" | "yellow" | "linkedin" | "red" | "all">("green");
  const [page, setPage] = useState(0);
  const PAGE_SIZE = 50;
  const [basisTarget, setBasisTarget] = useState<CuratedLead | null>(null);
  const [basisType, setBasisType] = useState("legitimate_interest_b2b");
  const [basisEvidence, setBasisEvidence] = useState("Documented B2B permission / opt-out included");
  const [exportFormat, setExportFormat] = useState<"standard" | "mailchimp" | "sendpulse">("standard");
  const [includeSuppressedExport, setIncludeSuppressedExport] = useState(false);
  const [syncOpen, setSyncOpen] = useState(false);
  const [espConfig, setEspConfig] = useState<EspSyncConfig | null>(null);
  const [mcApiKey, setMcApiKey] = useState("");
  const [mcListId, setMcListId] = useState("");
  const [mcTag, setMcTag] = useState("ai-sales-os");
  const [spClientId, setSpClientId] = useState("");
  const [spClientSecret, setSpClientSecret] = useState("");
  const [spBookId, setSpBookId] = useState("");
  const [whUrl, setWhUrl] = useState("");
  const [whToken, setWhToken] = useState("");
  const [syncBusy, setSyncBusy] = useState<string | null>(null);
  const [lastSync, setLastSync] = useState<EspSyncResult | null>(null);

  const reloadCurated = () => {
    api.listCuratedLeads(5000).then(setCurated).catch(() => {});
  };

  useEffect(() => {
    reloadCurated();
  }, [contacts.length, suppressions.length]);

  useEffect(() => {
    setPage(0);
  }, [viewMode]);

  useEffect(() => {
    if (!syncOpen) return;
    api.getEspSyncConfig().then((cfg) => {
      setEspConfig(cfg);
      setMcListId(cfg.mailchimp_list_id ?? "");
      setSpBookId(cfg.sendpulse_book_id ?? "");
      setWhUrl(cfg.webhook_url ?? "");
    }).catch(() => {});
  }, [syncOpen]);

  const handleExportCsv = async (segmentOverride?: string) => {
    const seg = segmentOverride ?? viewMode;
    try {
      const res = await api.exportContactsCsv(seg, exportFormat, includeSuppressedExport);
      const blob = new Blob([res.csv], { type: "text/csv;charset=utf-8;" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = res.filename;
      document.body.appendChild(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
      onNotify(`Exported ${res.row_count} contacts (${exportFormat}) → ${res.filename}`);
    } catch (err) {
      onNotify(`Export failed: ${String(err)}`);
    }
  };

  const handleSaveEsp = async () => {
    setSyncBusy("save");
    try {
      const cfg = await api.saveEspSyncConfig({
        mailchimpApiKey: mcApiKey || undefined,
        mailchimpListId: mcListId,
        sendpulseClientId: spClientId || undefined,
        sendpulseClientSecret: spClientSecret || undefined,
        sendpulseBookId: spBookId,
        webhookUrl: whUrl,
        webhookToken: whToken || undefined,
      });
      setEspConfig(cfg);
      setMcApiKey("");
      setSpClientId("");
      setSpClientSecret("");
      setWhToken("");
      onNotify("Email provider credentials saved securely in macOS Keychain.");
    } catch (err) {
      onNotify(`Failed saving sync settings: ${String(err)}`);
    } finally {
      setSyncBusy(null);
    }
  };

  const handleRunSync = async (provider: "mailchimp" | "sendpulse" | "webhook") => {
    setSyncBusy(provider);
    setLastSync(null);
    try {
      const seg = viewMode;
      const res =
        provider === "mailchimp"
          ? await api.syncContactsToMailchimp(seg, mcTag)
          : provider === "sendpulse"
            ? await api.syncContactsToSendpulse(seg)
            : await api.syncContactsToWebhook(seg);
      setLastSync(res);
      onNotify(
        `${res.provider}: synced ${res.synced}/${res.attempted} (${res.failed} failed, ${res.skipped} skipped).`,
      );
    } catch (err) {
      onNotify(`Sync failed: ${String(err)}`);
    } finally {
      setSyncBusy(null);
    }
  };

  const greenCount = curated.filter((l) => l.signal === "green").length;
  const yellowCount = curated.filter((l) => l.signal === "yellow").length;
  const linkedinCount = curated.filter((l) => l.signal === "linkedin").length;
  const redCount = curated.filter((l) => l.signal === "red").length;
  const filteredCurated = curated.filter((l) =>
    viewMode === "all" ? true : l.signal === viewMode,
  );
  const totalPages = Math.max(1, Math.ceil(filteredCurated.length / PAGE_SIZE));
  const safePage = Math.min(page, totalPages - 1);
  const pagedCurated = filteredCurated.slice(safePage * PAGE_SIZE, (safePage + 1) * PAGE_SIZE);

  const handleSaveBasis = async () => {
    if (!basisTarget?.email || !basisEvidence.trim()) return;
    try {
      await api.recordConsent({
        contactId: basisTarget.contact_id,
        email: basisTarget.email,
        jurisdiction: basisTarget.jurisdiction ?? undefined,
        legalBasis: basisType,
        evidence: basisEvidence.trim(),
      });
      await api.checkContactEligibility(basisTarget.contact_id);
      onNotify(`Recorded legal basis (${basisType}) for ${basisTarget.email}`);
      setBasisTarget(null);
      reloadCurated();
      await onRefresh();
    } catch (err) {
      onNotify(`Failed saving legal basis: ${String(err)}`);
    }
  };

  const handleAddContact = async () => {
    const targetCompany = companyId || companies[0]?.id;
    if (!targetCompany || !fullName.trim()) {
      onNotify("Select a company and enter a contact name.");
      return;
    }
    try {
      await api.addContact({
        companyId: targetCompany,
        fullName,
        jobTitle,
        email: email || undefined,
        country,
      });
      setFullName("");
      setEmail("");
      onNotify("Contact added.");
      await onRefresh();
    } catch (err) {
      onNotify(`Failed adding contact: ${String(err)}`);
    }
  };

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="mb-2 flex items-center gap-1.5 font-semibold">
            <UserPlus size={14} className="text-accent" /> Add decision-maker
          </div>
          <div className="grid grid-cols-2 gap-2">
            <select
              value={companyId || companies[0]?.id || ""}
              onChange={(e) => setCompanyId(e.target.value)}
              className="rounded border border-hairline bg-canvas px-2 py-1.5"
            >
              <option value="">Select company...</option>
              {companies.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
            <input
              value={fullName}
              onChange={(e) => setFullName(e.target.value)}
              placeholder="Full name"
              className="rounded border border-hairline bg-canvas px-2 py-1.5"
            />
            <input
              value={jobTitle}
              onChange={(e) => setJobTitle(e.target.value)}
              placeholder="Job title"
              className="rounded border border-hairline bg-canvas px-2 py-1.5"
            />
            <input
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="Email address"
              className="rounded border border-hairline bg-canvas px-2 py-1.5"
            />
            <input
              value={country}
              onChange={(e) => setCountry(e.target.value)}
              placeholder="Country (US, UK, CA, AU)"
              className="rounded border border-hairline bg-canvas px-2 py-1.5"
            />
            <button
              onClick={handleAddContact}
              className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
            >
              Add contact
            </button>
          </div>
        </div>

        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="mb-2 flex items-center gap-1.5 font-semibold">
            <ShieldAlert size={14} className="text-red-700" /> Suppression list ({suppressions.length})
          </div>
          <div className="flex gap-2">
            <input
              value={supEmail}
              onChange={(e) => setSupEmail(e.target.value)}
              placeholder="email@domain.com"
              className="flex-1 rounded border border-hairline bg-canvas px-2 py-1.5"
            />
            <input
              value={supReason}
              onChange={(e) => setSupReason(e.target.value)}
              placeholder="Reason"
              className="w-32 rounded border border-hairline bg-canvas px-2 py-1.5"
            />
            <button
              onClick={async () => {
                if (!supEmail.trim()) return;
                await api.addSuppression(supEmail, supReason);
                setSupEmail("");
                onNotify("Email added to global suppression list.");
                await onRefresh();
              }}
              className="rounded border border-red-300 bg-red-50 px-3 py-1.5 font-medium text-red-800 hover:bg-red-100"
            >
              Suppress
            </button>
          </div>
          {lastCheck && (
            <div className="mt-2 rounded border border-hairline bg-canvas p-2 font-mono text-[11px]">
              Eligibility: <strong>{lastCheck.result}</strong> ({lastCheck.jurisdiction}) —{" "}
              {lastCheck.reason}
            </div>
          )}
        </div>
      </div>

      {/* Curated Contacts & Outreach Readiness List (zero contacts dropped) */}
      <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold">Contacts & Outreach Readiness</h3>
            <p className="mt-0.5 text-muted">
              No good contact is ever deleted. Every <strong>verified, direct, low-bounce</strong> email goes straight into <strong>Ready</strong> (with jurisdiction shown as an informational note). Catch-all &amp; generic inboxes stay in <strong>Review</strong>, LinkedIn-only profiles stay in <strong>LinkedIn</strong>, and suppressed/invalid addresses stay <strong>Blocked</strong>.
            </p>
          </div>
          <div className="flex flex-wrap gap-1.5 font-mono text-[11px]">
            <button
              onClick={() => setViewMode("green")}
              className={`rounded-full border px-2.5 py-1 ${
                viewMode === "green"
                  ? "border-emerald-600 bg-emerald-50 font-semibold text-emerald-800"
                  : "border-hairline bg-canvas text-muted"
              }`}
            >
              ● Ready ({greenCount})
            </button>
            <button
              onClick={() => setViewMode("yellow")}
              className={`rounded-full border px-2.5 py-1 ${
                viewMode === "yellow"
                  ? "border-amber-600 bg-amber-50 font-semibold text-amber-800"
                  : "border-hairline bg-canvas text-muted"
              }`}
            >
              ● Review ({yellowCount})
            </button>
            <button
              onClick={() => setViewMode("linkedin")}
              className={`rounded-full border px-2.5 py-1 ${
                viewMode === "linkedin"
                  ? "border-sky-600 bg-sky-50 font-semibold text-sky-800"
                  : "border-hairline bg-canvas text-muted"
              }`}
            >
              ● LinkedIn ({linkedinCount})
            </button>
            <button
              onClick={() => setViewMode("red")}
              className={`rounded-full border px-2.5 py-1 ${
                viewMode === "red"
                  ? "border-red-600 bg-red-50 font-semibold text-red-800"
                  : "border-hairline bg-canvas text-muted"
              }`}
            >
              ● Blocked ({redCount})
            </button>
            <button
              onClick={() => setViewMode("all")}
              className={`rounded-full border px-2.5 py-1 ${
                viewMode === "all"
                  ? "border-accent bg-blue-50 font-semibold text-accent"
                  : "border-hairline bg-canvas text-muted"
              }`}
            >
              All ({curated.length})
            </button>
          </div>
        </div>

        {/* Export CSV & External ESP Sync Bar */}
        <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded border border-hairline bg-canvas px-3 py-2 text-[11px]">
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-semibold text-ink">Export ({viewMode.toUpperCase()}):</span>
            <select
              value={exportFormat}
              onChange={(e) => setExportFormat(e.target.value as "standard" | "mailchimp" | "sendpulse")}
              className="rounded border border-hairline bg-surface px-2 py-1"
            >
              <option value="standard">Full CSV (all fields)</option>
              <option value="mailchimp">Mailchimp CSV</option>
              <option value="sendpulse">SendPulse CSV</option>
            </select>
            <label className="inline-flex items-center gap-1 text-muted">
              <input
                type="checkbox"
                checked={includeSuppressedExport}
                onChange={(e) => setIncludeSuppressedExport(e.target.checked)}
              />
              incl. suppressed
            </label>
            <button
              onClick={() => handleExportCsv()}
              className="inline-flex items-center gap-1 rounded bg-accent px-2.5 py-1 font-medium text-white hover:bg-blue-800"
            >
              <Download size={12} /> Export tab
            </button>
            <button
              onClick={() => handleExportCsv("all")}
              className="inline-flex items-center gap-1 rounded border border-hairline bg-surface px-2.5 py-1 font-medium hover:border-accent hover:text-accent"
            >
              <Download size={12} /> Export ALL ({curated.length})
            </button>
            <label className="inline-flex cursor-pointer items-center gap-1 rounded border border-accent bg-blue-50 px-2.5 py-1 font-medium text-accent hover:bg-blue-100">
              <UploadCloud size={12} /> Import CSV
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
                    onNotify(`Imported ${created} companies from ${file.name} (${dedup} deduplicated). Research queued automatically.`);
                    reloadCurated();
                    await onRefresh();
                  } catch (err) {
                    onNotify(`CSV import failed: ${String(err)}`);
                  }
                }}
              />
            </label>
          </div>
          <button
            onClick={() => setSyncOpen((v) => !v)}
            className={`inline-flex items-center gap-1 rounded border px-2.5 py-1 font-medium ${
              syncOpen
                ? "border-accent bg-blue-50 text-accent"
                : "border-hairline bg-surface hover:border-accent hover:text-accent"
            }`}
          >
            <UploadCloud size={12} /> Sync Mailchimp / SendPulse / Webhook
          </button>
        </div>

        {syncOpen && (
          <div className="mt-2 space-y-3 rounded border border-hairline bg-canvas p-3 text-[11px]">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-muted">
                Keys are stored strictly in macOS Keychain. Sync automatically excludes suppressed &amp; invalid emails and uses the currently selected tab (<strong>{viewMode.toUpperCase()}</strong>).
              </div>
              <button
                onClick={handleSaveEsp}
                disabled={syncBusy === "save"}
                className="rounded bg-ink px-2.5 py-1 font-medium text-white hover:opacity-90 disabled:opacity-50"
              >
                {syncBusy === "save" ? "Saving..." : "Save credentials"}
              </button>
            </div>
            <div className="grid grid-cols-1 gap-3 lg:grid-cols-3">
              {/* Mailchimp */}
              <div className="space-y-1.5 rounded border border-hairline bg-surface p-2.5">
                <div className="flex items-center justify-between font-semibold">
                  <span>Mailchimp</span>
                  <span className={`font-mono text-[10px] ${espConfig?.mailchimp_configured ? "text-emerald-700" : "text-muted"}`}>
                    {espConfig?.mailchimp_configured ? "● ready" : "not set"}
                  </span>
                </div>
                <input
                  type="password"
                  value={mcApiKey}
                  onChange={(e) => setMcApiKey(e.target.value)}
                  placeholder="API Key (ends in -us21)"
                  className="w-full rounded border border-hairline bg-canvas px-2 py-1"
                />
                <input
                  value={mcListId}
                  onChange={(e) => setMcListId(e.target.value)}
                  placeholder="Audience / List ID"
                  className="w-full rounded border border-hairline bg-canvas px-2 py-1"
                />
                <input
                  value={mcTag}
                  onChange={(e) => setMcTag(e.target.value)}
                  placeholder="Tag (default: ai-sales-os)"
                  className="w-full rounded border border-hairline bg-canvas px-2 py-1"
                />
                <button
                  onClick={() => handleRunSync("mailchimp")}
                  disabled={!espConfig?.mailchimp_configured || syncBusy !== null}
                  className="inline-flex w-full items-center justify-center gap-1 rounded bg-amber-600 px-2 py-1 font-medium text-white hover:bg-amber-700 disabled:opacity-40"
                >
                  <Send size={11} /> {syncBusy === "mailchimp" ? "Syncing..." : `Sync ${viewMode} to Mailchimp`}
                </button>
              </div>

              {/* SendPulse */}
              <div className="space-y-1.5 rounded border border-hairline bg-surface p-2.5">
                <div className="flex items-center justify-between font-semibold">
                  <span>SendPulse</span>
                  <span className={`font-mono text-[10px] ${espConfig?.sendpulse_configured ? "text-emerald-700" : "text-muted"}`}>
                    {espConfig?.sendpulse_configured ? "● ready" : "not set"}
                  </span>
                </div>
                <input
                  type="password"
                  value={spClientId}
                  onChange={(e) => setSpClientId(e.target.value)}
                  placeholder="REST Client ID"
                  className="w-full rounded border border-hairline bg-canvas px-2 py-1"
                />
                <input
                  type="password"
                  value={spClientSecret}
                  onChange={(e) => setSpClientSecret(e.target.value)}
                  placeholder="REST Client Secret"
                  className="w-full rounded border border-hairline bg-canvas px-2 py-1"
                />
                <input
                  value={spBookId}
                  onChange={(e) => setSpBookId(e.target.value)}
                  placeholder="Address Book ID"
                  className="w-full rounded border border-hairline bg-canvas px-2 py-1"
                />
                <button
                  onClick={() => handleRunSync("sendpulse")}
                  disabled={!espConfig?.sendpulse_configured || syncBusy !== null}
                  className="inline-flex w-full items-center justify-center gap-1 rounded bg-teal-700 px-2 py-1 font-medium text-white hover:bg-teal-800 disabled:opacity-40"
                >
                  <Send size={11} /> {syncBusy === "sendpulse" ? "Syncing..." : `Sync ${viewMode} to SendPulse`}
                </button>
              </div>

              {/* Generic Webhook */}
              <div className="space-y-1.5 rounded border border-hairline bg-surface p-2.5">
                <div className="flex items-center justify-between font-semibold">
                  <span>Webhook (Brevo / Instantly / Zapier / n8n)</span>
                  <span className={`font-mono text-[10px] ${espConfig?.webhook_configured ? "text-emerald-700" : "text-muted"}`}>
                    {espConfig?.webhook_configured ? "● ready" : "not set"}
                  </span>
                </div>
                <input
                  value={whUrl}
                  onChange={(e) => setWhUrl(e.target.value)}
                  placeholder="https://hooks.zapier.com/..."
                  className="w-full rounded border border-hairline bg-canvas px-2 py-1"
                />
                <input
                  type="password"
                  value={whToken}
                  onChange={(e) => setWhToken(e.target.value)}
                  placeholder="Optional Bearer token"
                  className="w-full rounded border border-hairline bg-canvas px-2 py-1"
                />
                <div className="text-[10px] text-muted">
                  POSTs JSON array of contacts with full dossier fields.
                </div>
                <button
                  onClick={() => handleRunSync("webhook")}
                  disabled={!espConfig?.webhook_configured || syncBusy !== null}
                  className="inline-flex w-full items-center justify-center gap-1 rounded bg-accent px-2 py-1 font-medium text-white hover:bg-blue-800 disabled:opacity-40"
                >
                  <Send size={11} /> {syncBusy === "webhook" ? "Sending..." : `Push ${viewMode} to Webhook`}
                </button>
              </div>
            </div>
            {lastSync && (
              <div className="rounded border border-hairline bg-surface p-2 font-mono text-[10px]">
                <strong>{lastSync.provider}</strong>: synced {lastSync.synced} / {lastSync.attempted} · failed {lastSync.failed} · skipped {lastSync.skipped}
                {lastSync.errors.length > 0 && (
                  <div className="mt-1 text-red-700">{lastSync.errors.join(" | ")}</div>
                )}
              </div>
            )}
          </div>
        )}

        {basisTarget && (
          <div className="mt-3 flex flex-wrap items-center gap-2 rounded border border-amber-300 bg-amber-50 p-2.5 text-[11px]">
            <span className="font-semibold text-amber-950">
              Record basis for {basisTarget.email} ({basisTarget.jurisdiction ?? "global"}):
            </span>
            <select
              value={basisType}
              onChange={(e) => setBasisType(e.target.value)}
              className="rounded border border-amber-300 bg-white px-2 py-1"
            >
              <option value="express_consent">Express consent</option>
              <option value="implied_consent">Implied / prior relationship</option>
              <option value="legitimate_interest_b2b">B2B legitimate interest (opt-out)</option>
              <option value="documented_permission">Written permission</option>
            </select>
            <input
              value={basisEvidence}
              onChange={(e) => setBasisEvidence(e.target.value)}
              placeholder="Source / evidence note"
              className="min-w-[220px] flex-1 rounded border border-amber-300 bg-white px-2 py-1"
            />
            <button
              onClick={handleSaveBasis}
              className="rounded bg-emerald-700 px-2.5 py-1 font-medium text-white hover:bg-emerald-800"
            >
              Save &amp; mark Ready
            </button>
            <button
              onClick={() => setBasisTarget(null)}
              className="rounded border border-amber-300 bg-white px-2 py-1 text-amber-900"
            >
              Cancel
            </button>
          </div>
        )}

        <div className="mt-3 overflow-x-auto rounded border border-hairline">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-hairline bg-canvas text-[11px] font-medium text-muted">
              <tr>
                <th className="px-3 py-2">Signal</th>
                <th className="px-3 py-2">Person / Role</th>
                <th className="px-3 py-2">Company / Score</th>
                <th className="px-3 py-2">Email / Risk</th>
                <th className="px-3 py-2">Legal Status</th>
                <th className="px-3 py-2 text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-hairline">
              {filteredCurated.length === 0 ? (
                <tr>
                  <td colSpan={6} className="px-3 py-6 text-center text-muted">
                    {viewMode === "green"
                      ? "No green-signal leads yet — background verification & compliance checks run automatically as new decision-makers are discovered."
                      : "No contacts in this bucket."}
                  </td>
                </tr>
              ) : (
                pagedCurated.map((l) => (
                  <tr key={l.contact_id} className="hover:bg-canvas">
                    <td className="px-3 py-2">
                      <span
                        className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                          l.signal === "green"
                            ? "bg-emerald-50 text-emerald-800"
                            : l.signal === "linkedin"
                              ? "bg-sky-50 text-sky-800"
                              : l.signal === "red"
                                ? "bg-red-50 text-red-800"
                                : "bg-amber-50 text-amber-800"
                        }`}
                        title={l.readiness_label}
                      >
                        <span
                          className={`h-1.5 w-1.5 rounded-full ${
                            l.signal === "green"
                              ? "bg-emerald-600"
                              : l.signal === "linkedin"
                                ? "bg-sky-600"
                                : l.signal === "red"
                                  ? "bg-red-600"
                                  : "bg-amber-500"
                          }`}
                        />
                        {l.signal === "green"
                          ? "READY"
                          : l.signal === "linkedin"
                            ? "LINKEDIN"
                            : l.signal === "red"
                              ? "BLOCKED"
                              : "REVIEW"}
                      </span>
                    </td>
                    <td className="px-3 py-2">
                      <div className="flex items-center gap-1.5 font-medium">
                        <span>{l.full_name ?? "—"}</span>
                        {l.linkedin_url && (
                          <button
                            onClick={() => api.openExternalUrl(l.linkedin_url!)}
                            className="font-mono text-[10px] text-accent hover:underline"
                          >
                            in ↗
                          </button>
                        )}
                      </div>
                      <div className="text-[10px] text-muted">{l.job_title ?? "—"}</div>
                    </td>
                    <td className="px-3 py-2">
                      <div className="font-medium">{l.company_name}</div>
                      <div className="font-mono text-[10px] text-muted">
                        {l.company_score.toFixed(0)}/100 · {[l.city, l.country].filter(Boolean).join(", ") || "—"}
                      </div>
                    </td>
                    <td className="px-3 py-2 font-mono text-[10px]">
                      <div>{l.email ?? "—"}</div>
                      <div className="text-muted">
                        {l.email_status}
                        {l.bounce_risk ? ` · risk: ${l.bounce_risk}` : ""}
                        {l.is_role_based ? " · generic" : ""}
                      </div>
                    </td>
                    <td className="px-3 py-2 text-[10px]">
                      <div className="font-medium text-ink">{l.readiness_label}</div>
                      <div className="font-mono text-muted">
                        {l.jurisdiction ?? "pending"}
                        {l.legal_basis ? ` · ${l.legal_basis}` : ""}
                      </div>
                    </td>
                    <td className="px-3 py-2 text-right">
                      <div className="inline-flex gap-1">
                        {l.email &&
                          l.email_status === "verified" &&
                          l.eligibility_result === "blocked" &&
                          !l.is_suppressed && (
                            <button
                              onClick={() => setBasisTarget(l)}
                              className="rounded border border-amber-400 bg-amber-50 px-2 py-0.5 text-[10px] font-medium text-amber-900 hover:bg-amber-100"
                              title="Record documented consent or legal basis so this verified contact moves to Ready"
                            >
                              + Basis
                            </button>
                          )}
                        {onDraftForContact && l.email && l.signal !== "red" && (
                          <button
                            onClick={() => onDraftForContact(l.contact_id)}
                            className="rounded bg-accent px-2 py-0.5 text-[10px] font-medium text-white hover:bg-blue-800"
                          >
                            Draft
                          </button>
                        )}
                        {l.linkedin_url && !l.email && (
                          <button
                            onClick={() => api.openExternalUrl(l.linkedin_url!)}
                            className="rounded bg-sky-700 px-2 py-0.5 text-[10px] font-medium text-white hover:bg-sky-800"
                          >
                            Open in ↗
                          </button>
                        )}
                        {l.email && (
                          <button
                            onClick={async () => {
                              try {
                                await navigator.clipboard.writeText(l.email!);
                                onNotify(`Copied ${l.email}`);
                              } catch {
                                onNotify(l.email!);
                              }
                            }}
                            className="rounded border border-hairline bg-canvas px-2 py-0.5 text-[10px] hover:border-accent hover:text-accent"
                          >
                            Copy
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
        {filteredCurated.length > PAGE_SIZE && (
          <div className="mt-2 flex items-center justify-between text-[11px] text-muted">
            <span className="font-mono">
              Showing {safePage * PAGE_SIZE + 1}–{Math.min((safePage + 1) * PAGE_SIZE, filteredCurated.length)} of {filteredCurated.length}
            </span>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={safePage === 0}
                onClick={() => setPage((p) => Math.max(0, p - 1))}
                className="rounded border border-hairline bg-canvas px-2.5 py-1 hover:border-accent disabled:opacity-40"
              >
                Prev
              </button>
              <span className="font-mono">Page {safePage + 1} / {totalPages}</span>
              <button
                type="button"
                disabled={safePage + 1 >= totalPages}
                onClick={() => setPage((p) => Math.min(totalPages - 1, p + 1))}
                className="rounded border border-hairline bg-canvas px-2.5 py-1 hover:border-accent disabled:opacity-40"
              >
                Next
              </button>
            </div>
          </div>
        )}
      </div>

      <details className="rounded-lg border border-hairline bg-surface">
        <summary className="cursor-pointer px-4 py-2.5 text-xs font-medium text-muted hover:text-ink">
          All contacts & manual re-check ({contacts.length})
        </summary>
        <div className="overflow-hidden border-t border-hairline">
        <table className="w-full text-left text-xs">
          <thead className="border-b border-hairline bg-canvas text-[11px] font-medium text-muted">
            <tr>
              <th className="px-3.5 py-2.5">Name</th>
              <th className="px-3.5 py-2.5">Title / Seniority</th>
              <th className="px-3.5 py-2.5">Email</th>
              <th className="px-3.5 py-2.5">Status</th>
              <th className="px-3.5 py-2.5 text-right">Checks</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-hairline">
            {contacts.length === 0 ? (
              <tr>
                <td colSpan={5} className="px-3.5 py-6 text-center text-muted">
                  No contacts yet.
                </td>
              </tr>
            ) : (
              contacts.map((c) => (
                <tr key={c.id}>
                  <td className="px-3.5 py-2 font-medium">
                    <div className="flex items-center gap-1.5">
                      <span>{c.full_name ?? "—"}</span>
                      {c.linkedin_url && (
                        <button
                          onClick={() => api.openExternalUrl(c.linkedin_url!)}
                          className="font-mono text-[10px] text-accent hover:underline"
                        >
                          LinkedIn ↗
                        </button>
                      )}
                    </div>
                  </td>
                  <td className="px-3.5 py-2 text-muted">
                    {c.job_title ?? "—"} ({c.seniority ?? "—"})
                  </td>
                  <td className="px-3.5 py-2 font-mono text-[11px]">{c.email ?? "—"}</td>
                  <td className="px-3.5 py-2 font-mono text-[11px]">{c.email_status ?? "unverified"}</td>
                  <td className="px-3.5 py-2 text-right">
                    <div className="inline-flex gap-1.5">
                      {c.email && (
                        <button
                          onClick={async () => {
                            try {
                              const res = await api.verifyContactEmail(c.id, c.email!);
                              let detail = res.status;
                              if (res.details_json) {
                                try {
                                  const d = JSON.parse(res.details_json);
                                  if (d.bounce_risk) detail += ` · bounce risk: ${d.bounce_risk}`;
                                  if (d.suggested_typo_fix) detail += ` · did you mean @${d.suggested_typo_fix}?`;
                                  if (d.is_role_based) detail += " · generic role inbox";
                                } catch {
                                  // ignore parse errors
                                }
                              }
                              onNotify(`${c.email} → ${detail}`);
                              await onRefresh();
                            } catch (err) {
                              onNotify(`Verify failed: ${String(err)}`);
                            }
                          }}
                          className="rounded border border-hairline px-2 py-0.5 text-[11px] hover:border-accent hover:text-accent"
                        >
                          Verify email
                        </button>
                      )}
                      <button
                        onClick={async () => {
                          const res = await api.checkContactEligibility(c.id);
                          setLastCheck(res);
                          onNotify(`Eligibility: ${res.result} (${res.jurisdiction}).`);
                        }}
                        className="rounded border border-hairline px-2 py-0.5 text-[11px] hover:border-accent hover:text-accent"
                      >
                        Check legal basis
                      </button>
                    </div>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
        </div>
      </details>
    </div>
  );
}
