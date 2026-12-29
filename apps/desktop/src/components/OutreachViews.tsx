import { useState } from "react";
import { Check, Lock, Monitor, RefreshCw, Send, Smartphone, Video } from "lucide-react";
import { api } from "../lib/api";
import type {
  Campaign,
  Contact,
  ContentCheckResult,
  EmailAccount,
  EmailTemplate,
  EmailThread,
  InboundMessage,
  OutboundMessage,
  Sequence,
} from "../lib/types";

export function CampaignsView(props: {
  campaigns: Campaign[];
  templates: EmailTemplate[];
  drafts: OutboundMessage[];
  sequences: Sequence[];
  contacts: Contact[];
  accounts: EmailAccount[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { campaigns, templates, drafts, sequences, contacts, accounts, onRefresh, onNotify } = props;
  const [campName, setCampName] = useState("");
  const [subject, setSubject] = useState("Quick automation idea for {{company}}");
  const [textBody, setTextBody] = useState(
    "Hi {{first_name}},\n\nNoticed your team is growing operations. Would a 2-minute walkthrough of an automated onboarding workflow be useful?\n\nReply stop or unsubscribe anytime.",
  );
  const [htmlBody, setHtmlBody] = useState(
    "<p>Hi {{first_name}},</p><p>Noticed your team is growing operations. Would a 2-minute walkthrough be useful?</p><p style='color:#5C6470;font-size:12px;'>Reply stop or unsubscribe anytime.</p>",
  );
  const [previewMode, setPreviewMode] = useState<"desktop" | "mobile">("desktop");
  const [checkResult, setCheckResult] = useState<ContentCheckResult | null>(null);
  const [contactId, setContactId] = useState("");
  const [accountId, setAccountId] = useState("");
  const [videoUrl, setVideoUrl] = useState("https://loom.com/share/demo");
  const [thumbUrl, setThumbUrl] = useState("https://placehold.co/480x270/EEF0F3/14171A?text=Watch+2m+Demo");

  const runContentCheck = async () => {
    const res = await api.checkDraftContent(subject, textBody, htmlBody);
    setCheckResult(res);
  };

  const insertVideoCard = async () => {
    try {
      const card = await api.generateVideoCardHtml("Watch 2-minute workflow demo", videoUrl, thumbUrl);
      setHtmlBody((prev) => `${prev}\n${card}`);
      onNotify("Inserted clickable email-safe video thumbnail card.");
    } catch (err) {
      onNotify(`Video card error: ${String(err)}`);
    }
  };

  return (
    <div className="space-y-5">
      {/* Campaigns bar */}
      <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="font-semibold">Campaigns ({campaigns.length}) & Templates ({templates.length}) & Sequences ({sequences.length})</div>
          <div className="flex gap-2">
            <input
              value={campName}
              onChange={(e) => setCampName(e.target.value)}
              placeholder="New campaign name"
              className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
            />
            <button
              onClick={async () => {
                if (!campName.trim()) return;
                const c = await api.createCampaign(campName);
                await api.createSequence(c.id, "3-step follow-up");
                setCampName("");
                onNotify(`Created campaign "${c.name}" with 3-step sequence.`);
                await onRefresh();
              }}
              className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
            >
              Create campaign
            </button>
          </div>
        </div>
        {campaigns.length > 0 && (
          <div className="mt-3 flex flex-wrap gap-2">
            {campaigns.map((c) => (
              <div key={c.id} className="flex items-center gap-2 rounded border border-hairline bg-canvas px-3 py-1.5">
                <span className="font-medium">{c.name}</span>
                <span className="font-mono text-[10px] text-muted">{c.status}</span>
                <button
                  onClick={async () => {
                    if (c.status === "active") await api.pauseCampaign(c.id);
                    else await api.approveCampaign(c.id);
                    await onRefresh();
                  }}
                  className="rounded border border-hairline bg-surface px-2 py-0.5 text-[10px] hover:border-accent"
                >
                  {c.status === "active" ? "Pause" : "Approve"}
                </button>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Email Composer & Media Studio */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <section className="space-y-3 rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold">Email Composer & Media Studio</h3>
            <span className="inline-flex items-center gap-1 font-mono text-[10px] text-muted">
              <Lock size={11} /> approval-hash locked
            </span>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <select
              value={contactId || contacts[0]?.id || ""}
              onChange={(e) => setContactId(e.target.value)}
              className="rounded border border-hairline bg-canvas px-2 py-1.5"
            >
              <option value="">Recipient contact...</option>
              {contacts.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.full_name} ({c.email ?? "no email"})
                </option>
              ))}
            </select>
            <select
              value={accountId || accounts[0]?.id || ""}
              onChange={(e) => setAccountId(e.target.value)}
              className="rounded border border-hairline bg-canvas px-2 py-1.5"
            >
              <option value="">Sender mailbox...</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.email_address} ({a.status})
                </option>
              ))}
            </select>
          </div>
          <input
            value={subject}
            onChange={(e) => setSubject(e.target.value)}
            placeholder="Subject line"
            className="w-full rounded border border-hairline bg-canvas px-2.5 py-1.5 font-medium"
          />
          <textarea
            value={textBody}
            onChange={(e) => setTextBody(e.target.value)}
            rows={5}
            placeholder="Plain-text version"
            className="w-full rounded border border-hairline bg-canvas p-2.5 font-mono text-[11px]"
          />
          <textarea
            value={htmlBody}
            onChange={(e) => setHtmlBody(e.target.value)}
            rows={4}
            placeholder="HTML body (sanitized automatically)"
            className="w-full rounded border border-hairline bg-canvas p-2.5 font-mono text-[11px]"
          />
          <div className="grid grid-cols-2 gap-2">
            <input
              value={videoUrl}
              onChange={(e) => setVideoUrl(e.target.value)}
              placeholder="Loom / YouTube URL"
              className="rounded border border-hairline bg-canvas px-2 py-1 text-[11px]"
            />
            <input
              value={thumbUrl}
              onChange={(e) => setThumbUrl(e.target.value)}
              placeholder="Thumbnail URL"
              className="rounded border border-hairline bg-canvas px-2 py-1 text-[11px]"
            />
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              onClick={runContentCheck}
              className="rounded border border-hairline bg-canvas px-2.5 py-1.5 font-medium hover:border-accent"
            >
              Run spam check
            </button>
            <button
              onClick={insertVideoCard}
              className="inline-flex items-center gap-1 rounded border border-hairline bg-canvas px-2.5 py-1.5 font-medium hover:border-accent"
            >
              <Video size={12} /> Insert video card
            </button>
            <button
              onClick={async () => {
                await api.createTemplate(`Template ${templates.length + 1}`, subject, textBody, htmlBody);
                onNotify("Saved email template.");
                await onRefresh();
              }}
              className="rounded border border-hairline bg-canvas px-2.5 py-1.5 font-medium hover:border-accent"
            >
              Save template
            </button>
            <button
              onClick={async () => {
                const cid = contactId || contacts[0]?.id;
                const aid = accountId || accounts[0]?.id;
                if (!cid || !aid) {
                  onNotify("Select both a contact and a connected sender account.");
                  return;
                }
                const draft = await api.createEmailDraft({
                  contactId: cid,
                  accountId: aid,
                  subject,
                  textBody,
                  htmlBody,
                });
                onNotify(`Created draft ${draft.id.slice(0, 8)} (requires approval before send).`);
                await onRefresh();
              }}
              className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
            >
              Save draft
            </button>
          </div>
          {checkResult && (
            <div className="rounded border border-hairline bg-canvas p-2.5 font-mono text-[11px]">
              <div>
                Score: <strong>{checkResult.score}/100</strong> · {checkResult.word_count} words ·
                opt-out: {checkResult.has_opt_out_hint ? "present" : "missing"}
              </div>
              {checkResult.warnings.map((w) => (
                <div key={w} className="mt-0.5 text-amber-800">
                  - {w}
                </div>
              ))}
            </div>
          )}
        </section>

        {/* Live Desktop / Mobile Preview + Outbound Draft Queue */}
        <section className="space-y-4">
          <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
            <div className="mb-2 flex items-center justify-between">
              <span className="font-semibold">Live preview</span>
              <div className="inline-flex rounded border border-hairline bg-canvas p-0.5">
                <button
                  onClick={() => setPreviewMode("desktop")}
                  className={`rounded px-2 py-0.5 ${previewMode === "desktop" ? "bg-surface shadow-sm" : ""}`}
                >
                  <Monitor size={12} />
                </button>
                <button
                  onClick={() => setPreviewMode("mobile")}
                  className={`rounded px-2 py-0.5 ${previewMode === "mobile" ? "bg-surface shadow-sm" : ""}`}
                >
                  <Smartphone size={12} />
                </button>
              </div>
            </div>
            <div
              className={`mx-auto rounded border border-hairline bg-white p-4 ${
                previewMode === "mobile" ? "max-w-[340px]" : "w-full"
              }`}
            >
              <div className="border-b border-hairline pb-2 text-xs font-semibold">{subject}</div>
              <div
                className="prose prose-sm mt-3 max-w-none text-xs"
                dangerouslySetInnerHTML={{ __html: htmlBody }}
              />
            </div>
          </div>

          <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
            <div className="mb-2 font-semibold">Outbound drafts & approvals ({drafts.length})</div>
            {drafts.length === 0 ? (
              <p className="text-muted">No drafts created yet.</p>
            ) : (
              <div className="space-y-2">
                {drafts.slice(0, 6).map((d) => (
                  <div key={d.id} className="flex items-center justify-between rounded border border-hairline bg-canvas px-3 py-2">
                    <div className="min-w-0">
                      <div className="truncate font-medium">{d.subject}</div>
                      <div className="font-mono text-[10px] text-muted">
                        {d.status} · hash: {d.approved_version_hash?.slice(0, 10) ?? "unapproved"}
                      </div>
                    </div>
                    <div className="flex gap-1.5">
                      {!d.approved_version_hash && (
                        <button
                          onClick={async () => {
                            await api.approveEmailDraft(d.id);
                            onNotify("Draft approved & version-locked.");
                            await onRefresh();
                          }}
                          className="inline-flex items-center gap-1 rounded bg-teal-700 px-2 py-1 text-[10px] text-white"
                        >
                          <Check size={11} /> Approve
                        </button>
                      )}
                      {d.approved_version_hash && d.status === "approved" && (
                        <button
                          onClick={async () => {
                            try {
                              await api.queueApprovedMessage(d.id);
                              onNotify("Queued approved email for sending.");
                              await onRefresh();
                            } catch (err) {
                              onNotify(`Blocked: ${String(err)}`);
                            }
                          }}
                          className="inline-flex items-center gap-1 rounded bg-accent px-2 py-1 text-[10px] text-white"
                        >
                          <Send size={11} /> Queue send
                        </button>
                      )}
                      {d.status === "reconciliation_required" && (
                        <button
                          onClick={async () => {
                            await api.reconcileSend(d.id, false);
                            onNotify("Marked not sent; ready for review.");
                            await onRefresh();
                          }}
                          className="rounded border border-amber-400 bg-amber-50 px-2 py-1 text-[10px] text-amber-800"
                        >
                          Reconcile
                        </button>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}

export function InboxView(props: {
  threads: EmailThread[];
  accounts: EmailAccount[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { threads, accounts, onRefresh, onNotify } = props;
  const [selected, setSelected] = useState<EmailThread | null>(null);
  const [messages, setMessages] = useState<InboundMessage[]>([]);

  const selectThread = async (t: EmailThread) => {
    setSelected(t);
    setMessages(await api.getThreadMessages(t.id));
  };

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between">
        <span className="text-xs text-muted">
          Replies automatically stop active sequences. Unsubscribes and bounces auto-suppress.
        </span>
        <button
          onClick={async () => {
            const acct = accounts.find((a) => a.imap_host);
            if (!acct) {
              onNotify("Connect an SMTP/IMAP account with an IMAP host in Email Accounts first.");
              return;
            }
            try {
              const count = await api.syncInbox(acct.id);
              onNotify(`Synced ${count} new message(s) from ${acct.email_address}.`);
              await onRefresh();
            } catch (err) {
              onNotify(`IMAP sync error: ${String(err)}`);
            }
          }}
          className="inline-flex items-center gap-1.5 rounded border border-hairline bg-surface px-3 py-1.5 text-xs font-medium hover:border-accent"
        >
          <RefreshCw size={12} /> Sync IMAP inbox
        </button>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="space-y-1.5 rounded-lg border border-hairline bg-surface p-2">
          {threads.length === 0 ? (
            <p className="p-3 text-xs text-muted">No synced reply threads yet.</p>
          ) : (
            threads.map((t) => (
              <button
                key={t.id}
                onClick={() => selectThread(t)}
                className={`w-full rounded-md border p-2.5 text-left text-xs ${
                  selected?.id === t.id ? "border-accent bg-blue-50/40" : "border-transparent hover:bg-canvas"
                }`}
              >
                <div className="truncate font-medium">{t.subject ?? "(No subject)"}</div>
                <div className="font-mono text-[10px] text-muted">{t.status}</div>
              </button>
            ))
          )}
        </div>

        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs lg:col-span-2">
          {!selected ? (
            <p className="text-muted">Select a conversation thread to view messages and classification.</p>
          ) : (
            <div className="space-y-3">
              <h3 className="text-sm font-semibold">{selected.subject}</h3>
              {messages.map((m) => (
                <div key={m.id} className="rounded border border-hairline bg-canvas p-3">
                  <div className="flex items-center justify-between font-mono text-[10px] text-muted">
                    <span>From: {m.sender}</span>
                    <span className="rounded bg-white px-1.5 py-0.5 text-ink">
                      {m.classification ?? "unclassified"}
                    </span>
                  </div>
                  <p className="mt-2 whitespace-pre-wrap">{m.body_text}</p>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
