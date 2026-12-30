# SendPulse API Integration (No OAuth)

Simple, zero-dependency SendPulse REST API integration using **`SENDPULSE_API_KEY`** (`Authorization: Bearer <KEY>`), plus native support built directly into **AI Sales OS** (`crates/email_engine/src/sendpulse.rs`).

## Environment Variables

Copy `.env.example` to `.env` (never commit real secrets) and export the values:

```bash
export SENDPULSE_API_KEY="sp_apikey_..."
export SENDPULSE_API_FROM_EMAIL="devtest@sendpulseemail.com"   # or your verified sender
export SENDPULSE_API_FROM_NAME="Your Studio"                    # optional
export SENDPULSE_API_BASE_URL="https://api.sendpulse.com"       # optional default
```

## SendPulse SMTP Test (Demo) Plan Notes

- New accounts start on the **SMTP Test (demo) plan**. Its sender **`devtest@sendpulseemail.com`** is pre-verified and **Active** out of the box, so you can send a test email immediately.
- In demo mode, SendPulse overrides the `from` header to **`SP test <devtest@sendpulseemail.com>`** and prepends the subject with **`"For development purposes only: "`**, regardless of the values you pass. This is expected.
- **`devtest@sendpulseemail.com` is removed** after you verify your own domain and sender. On Free/paid plans, set `SENDPULSE_API_FROM_EMAIL` to your own verified Active sender — sending from an unverified sender returns **HTTP 422 `"Sender is not valid"`**.
- Rate limits and quotas (such as HTTP `429`) are surfaced clearly by `sendEmail()` and `verifyAuth()` without hardcoding plan limits.

## CLI Test Script Usage

```bash
# 1. Verify API key (calls GET /user/info)
node test-send.mjs verify

# 2. Send a test email (calls POST /smtp/emails)
node test-send.mjs send recipient@example.com
```

## Library Usage

```js
import { verifyAuth, sendEmail } from "./sendpulse.mjs";

const user = await verifyAuth();
console.log(user.email);

const result = await sendEmail({
  toEmail: "to@example.com",
  subject: "Test",
  html: "<p>Hello</p>",
  text: "Hello",
});
console.log(result);
```

## Request Payload Format

```json
{
  "email": {
    "subject": "Test",
    "html": "<p>Hello</p>",
    "text": "Hello",
    "from": { "email": "from@example.com", "name": "Sender" },
    "to": [{ "email": "to@example.com" }]
  }
}
```

## Optional SendPulse MCP Reference

See `mcp.json`:

```json
{
  "mcpServers": {
    "sp": {
      "url": "https://mcp.sendpulse.com/mcp"
    }
  }
}
```
