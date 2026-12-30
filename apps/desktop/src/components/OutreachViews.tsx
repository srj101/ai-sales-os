import { useEffect, useState } from "react";
import { Check, Lock, Monitor, RefreshCw, Send, Smartphone, Sparkles, Trash2, Video } from "lucide-react";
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
  SequenceStep,
} from "../lib/types";

export function CampaignsView(props: {
  campaigns: Campaign[];
  templates: EmailTemplate[];
  drafts: OutboundMessage[];
  sequences: Sequence[];
  contacts: Contact[];
  accounts: EmailAccount[];
  preselectedContactId?: string | null;
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const {
    campaigns,
    templates,
    drafts,
    sequences,
    contacts,
    accounts,
    preselectedContactId,
    onRefresh,
    onNotify,
  } = props;
  const [campName, setCampName] = useState("");
  const [subject, setSubject] = useState("Quick automation idea for {{company}}");
  const [textBody, setTextBody] = useState(
    "Hi {{first_name}},\n\nNoticed your team is growing operations. Would a 2-minute walkthrough of an automated onboarding workflow be useful?\n\n---\nNot interested? Reply \"unsubscribe\" or \"stop\" anytime and I won't email you again.",
  );
  const [htmlBody, setHtmlBody] = useState(
    "<p>Hi {{first_name}},</p><p>Noticed your team is growing operations. Would a 2-minute walkthrough be useful?</p><div style='margin-top:24px;padding-top:12px;border-top:1px solid #E3E7EC;font-size:11px;color:#5C6470;'>Not interested? Reply &ldquo;stop&rdquo; or <a href='mailto:{{sender_email}}?subject=Unsubscribe' style='color:#5C6470;text-decoration:underline;'>unsubscribe</a> anytime and I won&rsquo;t email you again.</div>",
  );
  const [previewMode, setPreviewMode] = useState<"desktop" | "mobile">("desktop");
  const [checkResult, setCheckResult] = useState<ContentCheckResult | null>(null);
  const [aiNotes, setAiNotes] = useState<{ provider: string; notes: string[] } | null>(null);
  const [aiBusy, setAiBusy] = useState(false);
  const [contactId, setContactId] = useState(preselectedContactId ?? "");
  const [accountId, setAccountId] = useState("");
  const [testTo, setTestTo] = useState("");
  const [videoUrl, setVideoUrl] = useState("https://loom.com/share/demo");
  const [thumbUrl, setThumbUrl] = useState("https://placehold.co/480x270/EEF0F3/14171A?text=Watch+2m+Demo");

  // Sequence Step Editor state
  const [activeSeqId, setActiveSeqId] = useState("");
  const [steps, setSteps] = useState<SequenceStep[]>([]);
  const [stepDelayDays, setStepDelayDays] = useState("3");
  const [stepSubject, setStepSubject] = useState("Quick follow-up");
  const [stepBody, setStepBody] = useState(
    "Just floating this back up — happy to share a 2-minute walkthrough if relevant. Reply stop anytime.",
  );

  useEffect(() => {
    if (preselectedContactId) setContactId(preselectedContactId);
  }, [preselectedContactId]);

  useEffect(() => {
    const sid = activeSeqId || sequences[0]?.id;
    if (!sid) {
      setSteps([]);
      return;
    }
    api.listSequenceSteps(sid).then(setSteps).catch(() => setSteps([]));
  }, [activeSeqId, sequences]);

  const runContentCheck = async () => {
    const res = await api.checkDraftContent(subject, textBody, htmlBody);
    setCheckResult(res);
  };

  const handleAiWrite = async () => {
    const cid = contactId || contacts[0]?.id;
    if (!cid) {
      onNotify("Select a recipient contact first so AI can tailor the email to their company.");
      return;
    }
    setAiBusy(true);
    try {
      const gen = await api.generateEmailDraft(cid);
      setSubject(gen.subject);
      setTextBody(gen.text_body);
      setHtmlBody(gen.html_body);
      setAiNotes({ provider: gen.used_provider, notes: gen.critic_notes });
      onNotify(`AI draft generated via ${gen.used_provider} (${gen.critic_notes.length} critic note(s)).`);
    } catch (err) {
      onNotify(`AI draft failed: ${String(err)}`);
    } finally {
      setAiBusy(false);
    }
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

  const selectedSeq = sequences.find((s) => s.id === (activeSeqId || sequences[0]?.id)) ?? null;

  return (
    <div className="space-y-5">
      {/* Campaigns bar */}
      <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="font-semibold">
            Campaigns ({campaigns.length}) · Templates ({templates.length}) · Sequences ({sequences.length})
          </div>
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

      {/* Sequence Step Editor & Enrollment */}
      {sequences.length > 0 && (
        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span className="font-semibold">Automated Sequence Steps</span>
              <select
                value={activeSeqId || sequences[0]?.id || ""}
                onChange={(e) => setActiveSeqId(e.target.value)}
                className="rounded border border-hairline bg-canvas px-2 py-1 font-mono text-[11px]"
              >
                {sequences.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name} ({s.active ? "active" : "paused"})
                  </option>
                ))}
              </select>
            </div>
            {selectedSeq && (
              <div className="flex gap-2">
                <button
                  onClick={async () => {
                    const cid = contactId || contacts[0]?.id;
                    if (!cid) {
                      onNotify("Select a recipient contact in the composer below to enroll.");
                      return;
                    }
                    try {
                      await api.enrollContact(selectedSeq.id, cid);
                      onNotify("Enrolled contact in sequence (auto-generates approval-locked follow-ups when due).");
                    } catch (err) {
                      onNotify(`Enroll failed: ${String(err)}`);
                    }
                  }}
                  className="rounded border border-hairline bg-canvas px-2.5 py-1 text-[11px] hover:border-accent"
                >
                  Enroll selected contact
                </button>
                <button
                  onClick={async () => {
                    await api.setSequenceActive(selectedSeq.id, !selectedSeq.active);
                    onNotify(selectedSeq.active ? "Sequence paused." : "Sequence activated.");
                    await onRefresh();
                  }}
                  className={`rounded px-2.5 py-1 text-[11px] font-medium text-white ${
                    selectedSeq.active ? "bg-amber-700" : "bg-teal-700"
                  }`}
                >
                  {selectedSeq.active ? "Pause sequence" : "Activate sequence"}
                </button>
              </div>
            )}
          </div>
          <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-4">
            <input
              value={stepDelayDays}
              onChange={(e) => setStepDelayDays(e.target.value)}
              placeholder="Delay days"
              className="rounded border border-hairline bg-canvas px-2 py-1.5 font-mono"
            />
            <input
              value={stepSubject}
              onChange={(e) => setStepSubject(e.target.value)}
              placeholder="Follow-up subject"
              className="rounded border border-hairline bg-canvas px-2 py-1.5 sm:col-span-2"
            />
            <button
              onClick={async () => {
                if (!selectedSeq) return;
                const delaySecs = Math.max(1, Number(stepDelayDays) || 3) * 86400;
                const nextOrder = steps.length + 1;
                await api.addSequenceStep(
                  selectedSeq.id,
                  nextOrder,
                  "email_follow_up",
                  delaySecs,
                  JSON.stringify({ subject: stepSubject, body: stepBody }),
                );
                setSteps(await api.listSequenceSteps(selectedSeq.id));
                onNotify(`Added step #${nextOrder} (+${stepDelayDays}d).`);
              }}
              className="rounded bg-accent px-2.5 py-1.5 font-medium text-white hover:bg-blue-800"
            >
              Add follow-up step
            </button>
            <textarea
              value={stepBody}
              onChange={(e) => setStepBody(e.target.value)}
              rows={2}
              placeholder="Follow-up body..."
              className="rounded border border-hairline bg-canvas p-2 font-mono text-[11px] sm:col-span-4"
            />
          </div>
          {steps.length > 0 && (
            <div className="mt-2.5 space-y-1">
              {steps.map((st) => (
                <div key={st.id} className="flex items-center justify-between rounded border border-hairline bg-canvas px-3 py-1.5 font-mono text-[11px]">
                  <span>
                    Step {st.step_order} · +{Math.round(st.delay_seconds / 86400)}d · {st.action_type}
                  </span>
                  <button
                    onClick={async () => {
                      await api.deleteSequenceStep(st.id);
                      if (selectedSeq) setSteps(await api.listSequenceSteps(selectedSeq.id));
                    }}
                    className="text-red-700 hover:underline"
                  >
                    <Trash2 size={11} />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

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
              disabled={aiBusy}
              onClick={handleAiWrite}
              className="inline-flex items-center gap-1 rounded border border-accent bg-blue-50 px-2.5 py-1.5 font-medium text-accent hover:bg-blue-100 disabled:opacity-60"
            >
              <Sparkles size={12} /> {aiBusy ? "Drafting..." : "AI write personalized email"}
            </button>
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
          {/* Send Test Email */}
          <div className="flex gap-2 border-t border-hairline pt-2.5">
            <input
              value={testTo}
              onChange={(e) => setTestTo(e.target.value)}
              placeholder="Send test email to your address..."
              className="flex-1 rounded border border-hairline bg-canvas px-2 py-1 text-[11px]"
            />
            <button
              onClick={async () => {
                const aid = accountId || accounts[0]?.id;
                if (!aid || !testTo.trim()) {
                  onNotify("Select a sender account and enter a test email address.");
                  return;
                }
                try {
                  await api.sendTestEmail(aid, testTo.trim(), subject, textBody, htmlBody);
                  onNotify(`Sent [TEST] email to ${testTo.trim()}.`);
                } catch (err) {
                  onNotify(`Test email failed: ${String(err)}`);
                }
              }}
              className="rounded border border-hairline bg-canvas px-2.5 py-1 text-[11px] font-medium hover:border-accent"
            >
              Send test
            </button>
          </div>
          <div className="rounded border border-teal-200 bg-teal-50/40 px-2.5 py-1.5 text-[10px] text-teal-900">
            <strong>Auto opt-out guaranteed:</strong> every outgoing email automatically includes a clean styled opt-out footer + native <span className="font-mono">List-Unsubscribe</span> header. Anyone who clicks Unsubscribe or replies &ldquo;stop&rdquo; is permanently suppressed from all future emails and sequences.
          </div>
          {aiNotes && (
            <div className="rounded border border-blue-200 bg-blue-50/40 p-2.5 font-mono text-[11px]">
              <div>
                AI writer: <strong>{aiNotes.provider}</strong> · Critic:{" "}
                {aiNotes.notes.length === 0 ? "clean (0 warnings)" : `${aiNotes.notes.length} note(s)`}
              </div>
              {aiNotes.notes.map((n) => (
                <div key={n} className="mt-0.5 text-amber-800">- {n}</div>
              ))}
            </div>
          )}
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
                {drafts.slice(0, 8).map((d) => (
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

function textToSimpleHtml(text: string): string {
  const esc = text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
  return esc
    .split(/\n{2,}/)
    .map((para) => `<p>${para.replace(/\n/g, "<br/>")}</p>`)
    .join("\n");
}

export function InboxView(props: {
  threads: EmailThread[];
  accounts: EmailAccount[];
  onScheduleMeeting?: () => void;
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { threads, accounts, onScheduleMeeting, onRefresh, onNotify } = props;
  const [selected, setSelected] = useState<EmailThread | null>(null);
  const [messages, setMessages] = useState<InboundMessage[]>([]);
  const [replyText, setReplyText] = useState("");
  const [replyHtml, setReplyHtml] = useState("");
  const [replyMode, setReplyMode] = useState<"text" | "html" | "preview">("text");
  const [replyTo, setReplyTo] = useState("");
  const [replySubject, setReplySubject] = useState("");
  const [replyAccountId, setReplyAccountId] = useState("");
  const [replyBusy, setReplyBusy] = useState(false);
  const [sendingReply, setSendingReply] = useState(false);
  const [syncingReplies, setSyncingReplies] = useState(false);

  const defaultAccount =
    accounts.find((a) => a.provider_type === "sendpulse_api" && a.status === "ready") ??
    accounts.find((a) => a.status === "ready") ??
    accounts[0];

  const selectThread = async (t: EmailThread) => {
    setSelected(t);
    const msgs = await api.getThreadMessages(t.id);
    setMessages(msgs);
    const last = msgs[msgs.length - 1];
    setReplyTo(last?.sender ?? "");
    const rawSubj = t.subject ?? last?.subject ?? "";
    setReplySubject(rawSubj.toLowerCase().startsWith("re:") ? rawSubj : `Re: ${rawSubj}`);
    setReplyAccountId(defaultAccount?.id ?? "");
    setReplyText("");
    setReplyHtml("");
    setReplyMode("text");
  };

  const insertSnippet = (snippetText: string, snippetHtml: string) => {
    if (replyMode === "html") {
      setReplyHtml((prev) => (prev ? `${prev}\n${snippetHtml}` : snippetHtml));
    } else {
      setReplyText((prev) => {
        const next = prev ? `${prev}${snippetText}` : snippetText.trimStart();
        setReplyHtml(textToSimpleHtml(next));
        return next;
      });
    }
  };

  const activeHtml = replyHtml.trim() ? replyHtml : textToSimpleHtml(replyText);

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-xs text-muted">
          Replies arrive 24/7 via Cloudflare Email Worker (optional Gmail copy untouched). Sending replies strictly uses SendPulse (<span className="font-mono">hello@cogwright.online</span>).
        </span>
        <div className="flex gap-1.5">
          <button
            disabled={syncingReplies}
            onClick={async () => {
              setSyncingReplies(true);
              try {
                const count = await api.syncInboundRepliesNow();
                onNotify(`Synced ${count} new repl${count === 1 ? "y" : "ies"} from Cloudflare Worker.`);
                await onRefresh();
              } catch (err) {
                onNotify(`Reply sync error: ${String(err)}`);
              } finally {
                setSyncingReplies(false);
              }
            }}
            className="inline-flex items-center gap-1.5 rounded border border-hairline bg-surface px-3 py-1.5 text-xs font-medium hover:border-accent disabled:opacity-50"
          >
            <RefreshCw size={12} className={syncingReplies ? "animate-spin" : ""} /> Sync Replies
          </button>
          {accounts.some((a) => a.imap_host) && (
            <button
              onClick={async () => {
                const acct = accounts.find((a) => a.imap_host);
                if (!acct) return;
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
              <RefreshCw size={12} /> Sync IMAP
            </button>
          )}
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="space-y-1.5 rounded-lg border border-hairline bg-surface p-2">
          {threads.length === 0 ? (
            <p className="p-3 text-xs text-muted">No synced reply threads yet. Click &quot;Sync Replies&quot; to pull latest replies.</p>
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
                <div className="flex items-center justify-between font-mono text-[10px] text-muted">
                  <span>{t.status}</span>
                  <span>{t.last_message_at ? t.last_message_at.slice(0, 10) : ""}</span>
                </div>
              </button>
            ))
          )}
        </div>

        <div className="rounded-lg border border-hairline bg-surface p-4 text-xs lg:col-span-2">
          {!selected ? (
            <p className="text-muted">Select a conversation thread to view messages, compose Plain Text or HTML replies, and send directly via SendPulse.</p>
          ) : (
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="text-sm font-semibold">{selected.subject}</h3>
                <div className="flex flex-wrap gap-1.5">
                  {onScheduleMeeting && (
                    <button
                      onClick={onScheduleMeeting}
                      className="rounded border border-hairline bg-canvas px-2 py-1 text-[10px] hover:border-accent"
                    >
                      + Schedule call
                    </button>
                  )}
                  <button
                    onClick={async () => {
                      await api.createTask(`Follow up on reply: ${selected.subject ?? "Thread"}`);
                      onNotify("Created follow-up CRM task.");
                      await onRefresh();
                    }}
                    className="rounded border border-hairline bg-canvas px-2 py-1 text-[10px] hover:border-accent"
                  >
                    + Follow-up task
                  </button>
                  <button
                    disabled={replyBusy || messages.length === 0}
                    onClick={async () => {
                      const last = messages[messages.length - 1];
                      setReplyBusy(true);
                      try {
                        const gen = await api.generateReplyDraft(
                          selected.subject ?? "",
                          last.body_text ?? "",
                          last.classification ?? "interested",
                        );
                        setReplyText(gen.text_body);
                        setReplyHtml(gen.html_body || textToSimpleHtml(gen.text_body));
                        onNotify(`AI reply drafted via ${gen.used_provider} — review & click Send Reply.`);
                      } catch (err) {
                        onNotify(`Reply draft error: ${String(err)}`);
                      } finally {
                        setReplyBusy(false);
                      }
                    }}
                    className="inline-flex items-center gap-1 rounded border border-accent bg-blue-50 px-2 py-1 text-[10px] font-medium text-accent disabled:opacity-60"
                  >
                    <Sparkles size={11} /> {replyBusy ? "Drafting..." : "AI suggest reply"}
                  </button>
                </div>
              </div>

              <div className="max-h-64 space-y-2 overflow-y-auto pr-1">
                {messages.map((m) => (
                  <div key={m.id} className="rounded border border-hairline bg-canvas p-3">
                    <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-[10px] text-muted">
                      <span>From: {m.sender} · {m.received_at.slice(0, 16).replace("T", " ")}</span>
                      <span className="rounded bg-white px-1.5 py-0.5 text-ink">
                        {m.classification ?? "unclassified"}
                      </span>
                    </div>
                    <p className="mt-2 whitespace-pre-wrap">{m.body_text}</p>
                  </div>
                ))}
              </div>

              <div className="space-y-2 border-t border-hairline pt-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="font-semibold">Reply from AI Sales OS (Text + HTML)</div>
                  <div className="flex rounded border border-hairline bg-canvas p-0.5 text-[10px]">
                    {(["text", "html", "preview"] as const).map((m) => (
                      <button
                        key={m}
                        type="button"
                        onClick={() => {
                          if (m === "html" && !replyHtml.trim() && replyText.trim()) {
                            setReplyHtml(textToSimpleHtml(replyText));
                          }
                          setReplyMode(m);
                        }}
                        className={`rounded px-2 py-0.5 font-medium ${
                          replyMode === m ? "bg-surface text-ink shadow-sm" : "text-muted hover:text-ink"
                        }`}
                      >
                        {m === "text" ? "Plain Text" : m === "html" ? "HTML Source" : "Live Preview"}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="grid grid-cols-1 gap-2 sm:grid-cols-3 text-[11px]">
                  <select
                    value={replyAccountId || defaultAccount?.id || ""}
                    onChange={(e) => setReplyAccountId(e.target.value)}
                    className="rounded border border-hairline bg-canvas px-2 py-1"
                  >
                    {accounts.map((a) => (
                      <option key={a.id} value={a.id}>
                        From: {a.email_address} ({a.provider_type === "sendpulse_api" ? "SendPulse" : a.provider_type})
                      </option>
                    ))}
                  </select>
                  <input
                    type="email"
                    value={replyTo}
                    onChange={(e) => setReplyTo(e.target.value)}
                    placeholder="To email"
                    className="rounded border border-hairline bg-canvas px-2 py-1 font-mono"
                  />
                  <input
                    type="text"
                    value={replySubject}
                    onChange={(e) => setReplySubject(e.target.value)}
                    placeholder="Subject"
                    className="rounded border border-hairline bg-canvas px-2 py-1"
                  />
                </div>

                <div className="flex flex-wrap gap-1 text-[10px]">
                  <button type="button" onClick={() => insertSnippet(" **bold** ", "<strong>bold</strong>")} className="rounded border border-hairline bg-canvas px-2 py-0.5 font-semibold hover:border-accent">B</button>
                  <button type="button" onClick={() => insertSnippet(" _italic_ ", "<em>italic</em>")} className="rounded border border-hairline bg-canvas px-2 py-0.5 italic hover:border-accent">I</button>
                  <button type="button" onClick={() => insertSnippet("\n- Point 1\n- Point 2\n", "<ul><li>Point 1</li><li>Point 2</li></ul>")} className="rounded border border-hairline bg-canvas px-2 py-0.5 hover:border-accent">• List</button>
                  <button type="button" onClick={() => insertSnippet(" https://example.com ", '<a href="https://example.com">link</a>')} className="rounded border border-hairline bg-canvas px-2 py-0.5 hover:border-accent">Link</button>
                  <button type="button" onClick={() => insertSnippet("\n\nBook a quick slot here: https://cogwright.online/contact/\n", '<p><a href="https://cogwright.online/contact/">Book a quick call</a></p>')} className="rounded border border-hairline bg-canvas px-2 py-0.5 text-emerald-700 hover:border-emerald-500">+ Booking CTA</button>
                  <button type="button" onClick={() => insertSnippet("\n\nBest,\nSalim Reza\nCogwright · https://cogwright.online", '<p>Best,<br/><strong>Salim Reza</strong><br/>Cogwright · <a href="https://cogwright.online">cogwright.online</a></p>')} className="rounded border border-hairline bg-canvas px-2 py-0.5 hover:border-accent">+ Signature</button>
                </div>

                {replyMode === "text" && (
                  <textarea
                    value={replyText}
                    onChange={(e) => {
                      const val = e.target.value;
                      setReplyText(val);
                      setReplyHtml(textToSimpleHtml(val));
                    }}
                    placeholder="Write your reply here (auto-generates clean HTML too)..."
                    rows={5}
                    className="w-full rounded border border-hairline bg-canvas p-2.5 text-[12px]"
                  />
                )}
                {replyMode === "html" && (
                  <textarea
                    value={replyHtml}
                    onChange={(e) => setReplyHtml(e.target.value)}
                    placeholder="<p>Hi there,</p><p>Write rich HTML email reply here...</p>"
                    rows={6}
                    className="w-full rounded border border-hairline bg-canvas p-2.5 font-mono text-[11px]"
                  />
                )}
                {replyMode === "preview" && (
                  <iframe
                    title="HTML reply preview"
                    sandbox=""
                    srcDoc={`<!doctype html><html><body style="font-family:Inter,system-ui,sans-serif;font-size:14px;line-height:1.5;color:#111;padding:12px;">${activeHtml}</body></html>`}
                    className="h-44 w-full rounded border border-hairline bg-white"
                  />
                )}

                <div className="flex flex-wrap items-center justify-end gap-2">
                  <button
                    type="button"
                    disabled={!replyText.trim() && !replyHtml.trim()}
                    onClick={async () => {
                      const aid = replyAccountId || defaultAccount?.id;
                      const cid = selected.contact_id;
                      if (!aid || !cid) {
                        onNotify("Save as draft requires a linked contact — you can still click Send Reply directly.");
                        return;
                      }
                      await api.createEmailDraft({
                        contactId: cid,
                        accountId: aid,
                        subject: replySubject || `Re: ${selected.subject ?? ""}`,
                        textBody: replyText || activeHtml.replace(/<[^>]+>/g, " "),
                        htmlBody: activeHtml,
                      });
                      onNotify("Saved reply as draft in Campaigns.");
                      await onRefresh();
                    }}
                    className="rounded border border-hairline bg-canvas px-3 py-1.5 font-medium hover:border-accent disabled:opacity-50"
                  >
                    Save as draft
                  </button>
                  <button
                    type="button"
                    disabled={sendingReply || (!replyText.trim() && !replyHtml.trim()) || !replyTo.trim()}
                    onClick={async () => {
                      const aid = replyAccountId || defaultAccount?.id;
                      if (!aid) {
                        onNotify("Configure a ready SendPulse account in Email Accounts first.");
                        return;
                      }
                      setSendingReply(true);
                      try {
                        await api.sendThreadReply({
                          threadId: selected.id,
                          accountId: aid,
                          toEmail: replyTo.trim(),
                          subject: replySubject.trim() || `Re: ${selected.subject ?? ""}`,
                          textBody: replyText.trim() || activeHtml.replace(/<[^>]+>/g, " ").trim(),
                          htmlBody: activeHtml,
                        });
                        setReplyText("");
                        setReplyHtml("");
                        onNotify(`Reply sent to ${replyTo.trim()} via SendPulse!`);
                        await onRefresh();
                      } catch (err) {
                        onNotify(`Send reply error: ${String(err)}`);
                      } finally {
                        setSendingReply(false);
                      }
                    }}
                    className="rounded bg-accent px-3 py-1.5 font-semibold text-white hover:bg-blue-800 disabled:opacity-50"
                  >
                    {sendingReply ? "Sending..." : "Send Reply via SendPulse"}
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
