/**
 * Production-ready SendPulse REST API integration using SENDPULSE_API_KEY (no OAuth).
 *
 * Config from environment variables only (never hardcoded):
 * - SENDPULSE_API_KEY (required)
 * - SENDPULSE_API_FROM_EMAIL (required, verified sender; defaults to devtest@sendpulseemail.com on Test plan)
 * - SENDPULSE_API_FROM_NAME (optional)
 * - SENDPULSE_API_BASE_URL (optional, default https://api.sendpulse.com)
 */

const DEFAULT_BASE_URL = "https://api.sendpulse.com";

export function loadSendPulseConfig(env = process.env) {
  const apiKey = (env.SENDPULSE_API_KEY ?? "").trim();
  if (!apiKey) {
    throw new Error("SENDPULSE_API_KEY is required.");
  }
  const fromEmail = (env.SENDPULSE_API_FROM_EMAIL ?? "").trim();
  if (!fromEmail) {
    throw new Error(
      "SENDPULSE_API_FROM_EMAIL is required (use devtest@sendpulseemail.com on the SMTP Test plan, or your verified sender).",
    );
  }
  const fromName = (env.SENDPULSE_API_FROM_NAME ?? "").trim() || undefined;
  const baseUrl = (env.SENDPULSE_API_BASE_URL ?? DEFAULT_BASE_URL).trim().replace(/\/+$/, "");
  return { apiKey, fromEmail, fromName, baseUrl };
}

function formatApiError(action, status, rawText) {
  let detail = rawText.slice(0, 300);
  try {
    const parsed = JSON.parse(rawText);
    if (parsed?.message) detail = parsed.message;
  } catch {
    // keep raw text snippet
  }
  if (status === 401 || status === 403) {
    return new Error(`SendPulse ${action} failed (HTTP ${status}): invalid or unauthorized SENDPULSE_API_KEY (${detail})`);
  }
  if (status === 422) {
    return new Error(`SendPulse ${action} failed (HTTP 422): ${detail} — verify your sender/domain is Active in SendPulse.`);
  }
  if (status === 429) {
    return new Error(`SendPulse ${action} rate-limited or quota reached (HTTP 429): ${detail}. Retry later.`);
  }
  return new Error(`SendPulse ${action} failed (HTTP ${status}): ${detail}`);
}

/**
 * Verifies authentication via GET /user/info.
 */
export async function verifyAuth(config = loadSendPulseConfig()) {
  const resp = await fetch(`${config.baseUrl}/user/info`, {
    method: "GET",
    headers: {
      Authorization: `Bearer ${config.apiKey}`,
      Accept: "application/json",
    },
  });
  const text = await resp.text();
  if (!resp.ok) {
    throw formatApiError("verifyAuth", resp.status, text);
  }
  return JSON.parse(text);
}

/**
 * Sends a transactional/outreach email via POST /smtp/emails.
 *
 * @param {{ toEmail: string, subject: string, text: string, html?: string, replyTo?: string, fromEmail?: string, fromName?: string }} message
 */
export async function sendEmail(message, config = loadSendPulseConfig()) {
  if (!message?.toEmail?.trim()) {
    throw new Error("toEmail is required.");
  }
  if (!message?.subject?.trim()) {
    throw new Error("subject is required.");
  }
  const fromEmail = (message.fromEmail ?? config.fromEmail).trim();
  const fromName = (message.fromName ?? config.fromName)?.trim();
  const from = fromName ? { email: fromEmail, name: fromName } : { email: fromEmail };

  const email = {
    subject: message.subject,
    html: message.html ?? `<p>${String(message.text ?? "").replace(/\n/g, "<br/>")}</p>`,
    text: message.text ?? "",
    from,
    to: [{ email: message.toEmail.trim() }],
  };
  if (message.replyTo?.trim()) {
    email.reply_to = { email: message.replyTo.trim() };
  }

  const resp = await fetch(`${config.baseUrl}/smtp/emails`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${config.apiKey}`,
      "Content-Type": "application/json",
      Accept: "application/json",
    },
    body: JSON.stringify({ email }),
  });
  const text = await resp.text();
  if (!resp.ok) {
    throw formatApiError("sendEmail", resp.status, text);
  }
  return text ? JSON.parse(text) : { ok: true };
}
