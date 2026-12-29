import { useState } from "react";
import { CheckCircle2, Search, ShieldAlert, UserPlus } from "lucide-react";
import { api } from "../lib/api";
import type {
  Company,
  Contact,
  EligibilityCheck,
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
  const [report, setReport] = useState<ResearchReport | null>(null);
  const [evidence, setEvidence] = useState<ResearchEvidence[]>([]);

  const inspectCompany = async (c: Company) => {
    setSelected(c);
    const r = await api.getResearchReport(c.id);
    setReport(r);
    if (r) {
      setEvidence(await api.listResearchEvidence(r.id));
    } else {
      setEvidence([]);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
      <div className="space-y-3 lg:col-span-2">
        <div className="flex max-w-md items-center gap-2 rounded-md border border-hairline bg-surface px-3 py-2">
          <Search size={14} className="text-muted" />
          <input
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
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
                <th className="px-3.5 py-2.5 text-right">Actions</th>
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
                  <tr
                    key={c.id}
                    onClick={() => inspectCompany(c)}
                    className={`cursor-pointer hover:bg-canvas ${
                      selected?.id === c.id ? "bg-blue-50/40" : ""
                    }`}
                  >
                    <td className="px-3.5 py-2.5 font-medium">{c.name}</td>
                    <td className="px-3.5 py-2.5 font-mono text-[11px] text-muted">
                      {c.primary_domain ?? "—"}
                    </td>
                    <td className="px-3.5 py-2.5 text-muted">{c.industry ?? "—"}</td>
                    <td className="px-3.5 py-2.5 font-mono text-[11px]">{c.source_status}</td>
                    <td className="px-3.5 py-2.5 text-right">
                      <button
                        onClick={async (e) => {
                          e.stopPropagation();
                          try {
                            const jid = await api.startCompanyResearch(c.id);
                            onNotify(jid ? `Queued research job ${jid.slice(0, 8)}.` : "Desktop runtime required.");
                            await onRefresh();
                          } catch (err) {
                            onNotify(`Error: ${String(err)}`);
                          }
                        }}
                        className="rounded border border-hairline bg-canvas px-2 py-1 text-[11px] font-medium hover:border-accent hover:text-accent"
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

      <aside className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        {!selected ? (
          <p className="text-muted">Select a company to inspect research, evidence, and contacts.</p>
        ) : (
          <div className="space-y-3">
            <div>
              <h3 className="text-sm font-semibold">{selected.name}</h3>
              <p className="font-mono text-[11px] text-muted">{selected.website ?? "No website"}</p>
            </div>
            <p className="text-muted">{selected.description ?? "No description yet."}</p>
            <div className="flex flex-wrap gap-2">
              <button
                onClick={async () => {
                  try {
                    const found = await api.discoverContactsFromWebsite(selected.id);
                    onNotify(`Discovered ${found.length} new public contact(s).`);
                    await onRefresh();
                  } catch (err) {
                    onNotify(`Contact scan failed: ${String(err)}`);
                  }
                }}
                className="rounded border border-hairline bg-canvas px-2.5 py-1 text-[11px] font-medium hover:border-accent hover:text-accent"
              >
                Scan public emails
              </button>
            </div>
            <div className="border-t border-hairline pt-3">
              <div className="font-semibold">Latest research report</div>
              {!report ? (
                <p className="mt-1 text-muted">Not researched yet.</p>
              ) : (
                <div className="mt-1 space-y-2">
                  <div className="font-mono text-[10px] text-muted">status: {report.status}</div>
                  <p>{report.summary}</p>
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
              )}
            </div>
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
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { companies, contacts, suppressions, onRefresh, onNotify } = props;
  const [fullName, setFullName] = useState("");
  const [jobTitle, setJobTitle] = useState("CTO");
  const [email, setEmail] = useState("");
  const [country, setCountry] = useState("US");
  const [companyId, setCompanyId] = useState("");
  const [supEmail, setSupEmail] = useState("");
  const [supReason, setSupReason] = useState("unsubscribe");
  const [lastCheck, setLastCheck] = useState<EligibilityCheck | null>(null);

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

      <div className="overflow-hidden rounded-lg border border-hairline bg-surface">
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
                  <td className="px-3.5 py-2 font-medium">{c.full_name ?? "—"}</td>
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
                            await api.verifyContactEmail(c.id, c.email!);
                            onNotify(`Verified MX/syntax for ${c.email}.`);
                            await onRefresh();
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
    </div>
  );
}
