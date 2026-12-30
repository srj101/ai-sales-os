import { useEffect, useState } from "react";
import { Calendar, CheckCircle2, Copy, ExternalLink, Plus, Trash2, Video } from "lucide-react";
import { api } from "../lib/api";
import type { Contact, Deal, GoogleCalendarStatus, Meeting, WebsiteSyncStatus } from "../lib/types";

export function MeetingsView(props: {
  meetings: Meeting[];
  contacts: Contact[];
  deals: Deal[];
  onRefresh: () => Promise<void>;
  onNotify: (msg: string) => void;
}) {
  const { meetings, contacts, deals, onRefresh, onNotify } = props;
  const [title, setTitle] = useState("Discovery Call");
  const [scheduledAt, setScheduledAt] = useState(() => {
    const d = new Date(Date.now() + 86400_000);
    return d.toISOString().slice(0, 16);
  });
  const [duration, setDuration] = useState("30");
  const [contactId, setContactId] = useState("");
  const [dealId, setDealId] = useState("");
  const [meetingUrl, setMeetingUrl] = useState("");
  const [notes, setNotes] = useState("");
  const [statusFilter, setStatusFilter] = useState<string>("all");
  const [bookingLink, setBookingLink] = useState("");
  const [webSync, setWebSync] = useState<WebsiteSyncStatus | null>(null);
  const [syncBusy, setSyncBusy] = useState(false);
  const [gcal, setGcal] = useState<GoogleCalendarStatus | null>(null);
  const [gcalClientId, setGcalClientId] = useState("");
  const [gcalSecret, setGcalSecret] = useState("");
  const [gcalBusy, setGcalBusy] = useState(false);
  const [confirmingId, setConfirmingId] = useState<string | null>(null);

  const refreshWebSync = () => {
    api.getWebsiteSyncStatus().then(setWebSync).catch(() => {});
    api.getGoogleCalendarStatus().then(setGcal).catch(() => {});
  };

  useEffect(() => {
    refreshWebSync();
    api
      .getBookingLink()
      .then((link) => {
        if (link) {
          setBookingLink(link);
          setMeetingUrl((prev) => prev || link);
        }
      })
      .catch(() => {});
  }, []);

  const contactById = new Map(contacts.map((c) => [c.id, c]));
  const filtered = meetings.filter((m) => statusFilter === "all" || m.status === statusFilter);

  const handleSchedule = async () => {
    if (!title.trim() || !scheduledAt.trim()) {
      onNotify("Enter a meeting title and date/time.");
      return;
    }
    try {
      await api.scheduleMeeting({
        title: title.trim(),
        scheduledAt: scheduledAt.trim(),
        durationMinutes: Number(duration) || 30,
        contactId: contactId || undefined,
        dealId: dealId || undefined,
        meetingUrl: meetingUrl.trim() || bookingLink.trim() || undefined,
        notes: notes.trim() || undefined,
      });
      setTitle("Discovery Call");
      setNotes("");
      onNotify("Meeting scheduled & added to calendar!");
      await onRefresh();
    } catch (err) {
      onNotify(`Schedule failed: ${String(err)}`);
    }
  };

  const downloadIcs = async (meetingId: string, meetingTitle: string) => {
    try {
      const [path, ics] = await api.exportMeetingIcs(meetingId);
      const blob = new Blob([ics], { type: "text/calendar;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${meetingTitle.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.ics`;
      a.click();
      URL.revokeObjectURL(url);
      onNotify(`Exported calendar invite (.ics) → ${path}`);
    } catch (err) {
      onNotify(`ICS export failed: ${String(err)}`);
    }
  };

  return (
    <div className="max-w-4xl space-y-4 text-xs">
      {/* Automatic Cogwright Website Call Booking Sync */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="text-sm font-semibold">Cogwright Website Bookings Sync</h3>
              <span
                className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                  webSync?.configured
                    ? "bg-emerald-50 text-emerald-800"
                    : "bg-canvas text-muted"
                }`}
              >
                {webSync?.configured ? "● auto-sync active" : "token not set"}
              </span>
            </div>
            <p className="mt-0.5 text-muted">
              Automatically pulls calls booked on{" "}
              <button
                onClick={() => api.openExternalUrl("https://cogwright.online/contact/")}
                className="font-mono text-accent hover:underline"
              >
                cogwright.online/contact/
              </button>{" "}
              with 1-click Google Calendar &amp; Meet links (synced every cycle while app is open).
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              disabled={syncBusy || !webSync?.configured}
              onClick={async () => {
                setSyncBusy(true);
                try {
                  const n = await api.syncWebsiteMeetingsNow();
                  refreshWebSync();
                  await onRefresh();
                  onNotify(`Synced website bookings (${n} new).`);
                } catch (err) {
                  refreshWebSync();
                  onNotify(`Website sync failed: ${String(err)}`);
                } finally {
                  setSyncBusy(false);
                }
              }}
              className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800 disabled:opacity-40"
            >
              {syncBusy ? "Syncing..." : "Sync bookings now"}
            </button>
          </div>
        </div>
        {webSync && (
          <div className="mt-2 flex flex-wrap gap-4 font-mono text-[10px] text-muted">
            <span>Website bookings: {webSync.synced_count}</span>
            <span>Last sync: {webSync.last_sync_at ?? "pending"}</span>
            {webSync.last_error && <span className="text-red-700">Error: {webSync.last_error}</span>}
          </div>
        )}
      </div>

      {/* Google Calendar + Auto Google Meet Room & Invites */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="text-sm font-semibold">Google Calendar &amp; Meet Auto-Invites</h3>
              <span
                className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                  gcal?.connected ? "bg-emerald-50 text-emerald-800" : "bg-amber-50 text-amber-800"
                }`}
              >
                {gcal?.connected
                  ? `● connected${gcal.calendar_email ? ` (${gcal.calendar_email})` : ""}`
                  : "not connected"}
              </span>
            </div>
            <p className="mt-0.5 text-muted">
              {gcal?.note ?? "When a client agrees to a time, AI Sales OS creates the Google Calendar event, generates a real Google Meet room, and emails invites & reminders (60m email + 10m popup) to both of you."}
            </p>
          </div>
          {gcal?.connected && (
            <button
              onClick={async () => {
                await api.disconnectGoogleCalendar();
                refreshWebSync();
                onNotify("Disconnected Google Calendar.");
              }}
              className="rounded border border-hairline bg-canvas px-2.5 py-1.5 text-[11px] hover:border-red-400 hover:text-red-700"
            >
              Disconnect
            </button>
          )}
        </div>
        {!gcal?.connected && (
          <div className="mt-2.5 flex flex-wrap gap-2">
            <input
              value={gcalClientId}
              onChange={(e) => setGcalClientId(e.target.value)}
              placeholder="Google OAuth Client ID (.apps.googleusercontent.com)"
              className="min-w-[260px] flex-1 rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
            />
            <input
              type="password"
              value={gcalSecret}
              onChange={(e) => setGcalSecret(e.target.value)}
              placeholder="Client Secret (optional for Desktop PKCE)"
              className="min-w-[200px] rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
            />
            <button
              disabled={gcalBusy || !gcalClientId.trim()}
              onClick={async () => {
                setGcalBusy(true);
                try {
                  const res = await api.connectGoogleCalendarBrowser(
                    gcalClientId.trim(),
                    gcalSecret.trim() || undefined,
                  );
                  setGcal(res);
                  setGcalSecret("");
                  onNotify("Google Calendar connected! Auto-Meet invites & reminders enabled.");
                } catch (err) {
                  onNotify(`Google Calendar OAuth failed: ${String(err)}`);
                } finally {
                  setGcalBusy(false);
                }
              }}
              className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800 disabled:opacity-40"
            >
              {gcalBusy ? "Opening browser..." : "Connect Google Calendar"}
            </button>
          </div>
        )}
      </div>

      {/* Default Booking Link (Cal.com / Calendly / Google Calendar Appointment) */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold">Your Booking / Calendar Link</h3>
            <p className="mt-0.5 text-muted">
              Save your Cal.com, Calendly, or Google Calendar booking link once — copy it into any email or auto-fill new meetings.
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <input
              value={bookingLink}
              onChange={(e) => setBookingLink(e.target.value)}
              placeholder="https://cal.com/your-name/discovery"
              className="w-72 rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono text-[11px]"
            />
            <button
              onClick={async () => {
                await api.setBookingLink(bookingLink);
                onNotify("Saved booking link.");
              }}
              className="rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
            >
              Save link
            </button>
            {bookingLink && (
              <button
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(bookingLink);
                    onNotify("Copied booking link!");
                  } catch {
                    onNotify(bookingLink);
                  }
                }}
                className="inline-flex items-center gap-1 rounded border border-hairline bg-canvas px-2.5 py-1.5 hover:border-accent"
              >
                <Copy size={11} /> Copy
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Schedule Meeting Form */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="mb-3 flex items-center gap-1.5 text-sm font-semibold">
          <Calendar size={15} className="text-accent" /> Schedule Meeting with Client
        </div>
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Meeting title"
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5 sm:col-span-2"
          />
          <select
            value={duration}
            onChange={(e) => setDuration(e.target.value)}
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono"
          >
            <option value="15">15 min</option>
            <option value="30">30 min</option>
            <option value="45">45 min</option>
            <option value="60">60 min</option>
          </select>
          <input
            type="datetime-local"
            value={scheduledAt}
            onChange={(e) => setScheduledAt(e.target.value)}
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono"
          />
          <select
            value={contactId}
            onChange={(e) => setContactId(e.target.value)}
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
          >
            <option value="">Select client contact...</option>
            {contacts.map((c) => (
              <option key={c.id} value={c.id}>
                {c.full_name ?? c.email ?? "Contact"} {c.email ? `(${c.email})` : ""}
              </option>
            ))}
          </select>
          <select
            value={dealId}
            onChange={(e) => setDealId(e.target.value)}
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5"
          >
            <option value="">Optional linked deal...</option>
            {deals.map((d) => (
              <option key={d.id} value={d.id}>
                {d.title}
              </option>
            ))}
          </select>
          <input
            value={meetingUrl}
            onChange={(e) => setMeetingUrl(e.target.value)}
            placeholder="Google Meet / Zoom / Cal.com link"
            className="rounded border border-hairline bg-canvas px-2.5 py-1.5 font-mono sm:col-span-2"
          />
          <button
            onClick={handleSchedule}
            className="inline-flex items-center justify-center gap-1 rounded bg-accent px-3 py-1.5 font-medium text-white hover:bg-blue-800"
          >
            <Plus size={12} /> Schedule meeting
          </button>
          <textarea
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            rows={2}
            placeholder="Agenda / preparation notes..."
            className="rounded border border-hairline bg-canvas p-2 sm:col-span-3"
          />
        </div>
      </div>

      {/* Calendar Agenda List */}
      <div className="rounded-lg border border-hairline bg-surface p-4">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">Calendar & Meetings ({filtered.length})</h3>
          <div className="flex flex-wrap gap-1.5 font-mono text-[10px]">
            {(["all", "tentative", "agreed_pending_gcal", "confirmed", "scheduled", "completed", "cancelled"] as const).map((st) => (
              <button
                key={st}
                onClick={() => setStatusFilter(st)}
                className={`rounded-full border px-2.5 py-0.5 uppercase ${
                  statusFilter === st
                    ? "border-accent bg-blue-50 font-semibold text-accent"
                    : "border-hairline bg-canvas text-muted"
                }`}
              >
                {st === "agreed_pending_gcal" ? "agreed (need gcal)" : st}
              </button>
            ))}
          </div>
        </div>

        {filtered.length === 0 ? (
          <p className="py-6 text-center text-muted">
            No meetings scheduled yet. Book your first discovery call above or export any meeting to Apple/Google Calendar via <span className="font-mono">.ics</span>.
          </p>
        ) : (
          <div className="space-y-2">
            {filtered.map((m) => {
              const contact = m.contact_id ? contactById.get(m.contact_id) : undefined;
              const dateLabel = m.scheduled_at.replace("T", " ").slice(0, 16);
              return (
                <div
                  key={m.id}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-hairline bg-canvas p-3"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="font-semibold text-ink">{m.title}</span>
                      <span
                        className={`rounded px-1.5 py-0.5 font-mono text-[10px] ${
                          m.status === "confirmed" || m.status === "completed"
                            ? "bg-emerald-50 text-emerald-800"
                            : m.status === "agreed_pending_gcal"
                              ? "bg-amber-50 text-amber-800"
                              : m.status === "cancelled"
                                ? "bg-red-50 text-red-800"
                                : "bg-blue-50 text-accent"
                        }`}
                      >
                        {m.status === "agreed_pending_gcal" ? "agreed · connect gcal" : m.status}
                      </span>
                    </div>
                    <div className="mt-0.5 font-mono text-[10px] text-muted">
                      {dateLabel} · {m.duration_minutes} min
                      {contact ? ` · ${contact.full_name ?? contact.email}` : ""}
                    </div>
                    {m.notes && <p className="mt-1 text-[11px] text-muted">{m.notes}</p>}
                  </div>

                  <div className="flex flex-wrap items-center gap-1.5">
                    {m.meeting_url && (
                      <button
                        onClick={() => api.openExternalUrl(m.meeting_url!)}
                        className="inline-flex items-center gap-1 rounded border border-hairline bg-surface px-2 py-1 text-[10px] font-medium hover:border-accent"
                      >
                        <Video size={11} /> Join <ExternalLink size={10} />
                      </button>
                    )}
                    <button
                      onClick={() => downloadIcs(m.id, m.title)}
                      className="rounded border border-hairline bg-surface px-2 py-1 text-[10px] font-medium hover:border-accent"
                    >
                      .ics invite
                    </button>
                    {(m.status === "tentative" || m.status === "agreed_pending_gcal" || m.status === "scheduled") && (
                      <button
                        disabled={confirmingId === m.id}
                        onClick={async () => {
                          setConfirmingId(m.id);
                          try {
                            const res = await api.confirmMeetingWithGoogleMeet(m.id);
                            onNotify(res.note);
                            await onRefresh();
                          } catch (err) {
                            onNotify(`Google Meet confirm failed: ${String(err)}`);
                          } finally {
                            setConfirmingId(null);
                          }
                        }}
                        className="inline-flex items-center gap-1 rounded bg-emerald-700 px-2 py-1 text-[10px] font-medium text-white hover:bg-emerald-800 disabled:opacity-50"
                      >
                        <Video size={11} /> {confirmingId === m.id ? "Creating..." : "Confirm & Meet Invite"}
                      </button>
                    )}
                    {(m.status === "scheduled" || m.status === "confirmed") && (
                      <button
                        onClick={async () => {
                          await api.updateMeetingStatus(m.id, "completed");
                          onNotify("Marked meeting completed.");
                          await onRefresh();
                        }}
                        className="inline-flex items-center gap-1 rounded bg-teal-700 px-2 py-1 text-[10px] text-white"
                      >
                        <CheckCircle2 size={11} /> Done
                      </button>
                    )}
                    <button
                      onClick={async () => {
                        await api.deleteMeeting(m.id);
                        onNotify("Deleted meeting.");
                        await onRefresh();
                      }}
                      className="rounded border border-hairline bg-surface px-2 py-1 text-red-700 hover:bg-red-50"
                    >
                      <Trash2 size={11} />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
