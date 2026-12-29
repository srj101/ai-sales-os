# AI Sales OS — Security & Reliability Controls

## Secret Storage

- All SMTP/IMAP passwords, OAuth refresh tokens, and AI API keys reside in **macOS Keychain** behind `security::SecretStore`.
- SQLite stores only opaque `keychain_reference` keys.
- `security::redact` scrubs API keys, Bearer tokens, passwords, and connection strings from log lines and error surfaces.

## Network & Crawler Protections

- `security::ssrf::validate_public_url` enforces `http`/`https` schemes, blocks `localhost`, loopback (`127.0.0.0/8`, `::1`), RFC 1918 private ranges, link-local / cloud metadata (`169.254.169.254`), CGNAT (`100.64.0.0/10`), and IPv6 private/link-local addresses.
- Redirects are re-validated at every hop.
- Strict request timeout and max response body byte limit prevent memory spikes on the 16 GB Mac mini.

## Attachment & Content Safety

- Allowlisted MIME types and extensions only (blocks executables, scripts, macros).
- Configurable file size limits (default 15 MB per attachment, 25 MB total).
- HTML sanitization strips `<script>`, `<iframe>`, `<object>`, `<embed>`, event handlers (`on*`), and `javascript:` URLs.

## Sending & Approval Safety

- Outbound sending requires **both**:
  1. Valid `approved_version_hash` matching current `subject + text_body + html_body`.
  2. Passing pre-send `compliance::EligibilityGuard` check (not suppressed, verified email, valid jurisdiction/legal basis).
- Ambiguous provider responses during send enter `reconciliation_required` — never blindly retried.
- Global emergency stop (`pause_all`) and sending-only stop (`pause_sending`) immediately gate new send dispatches.
- Audit log records approval, suppression, send, reconciliation, and pause events without exposing secrets.
