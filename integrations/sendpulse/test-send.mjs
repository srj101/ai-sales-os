#!/usr/bin/env node
import { sendEmail, verifyAuth } from "./sendpulse.mjs";

const [cmd, arg] = process.argv.slice(2);

async function main() {
  if (cmd === "verify") {
    const info = await verifyAuth();
    console.log("Auth OK:", { id: info.id, name: info.name, email: info.email });
    return;
  }
  if (cmd === "send") {
    if (!arg) {
      console.error("Usage: node test-send.mjs send <recipient@example.com>");
      process.exit(1);
    }
    const res = await sendEmail({
      toEmail: arg,
      subject: "Test",
      html: "<p>Hello</p>",
      text: "Hello",
    });
    console.log("Sent OK:", res);
    return;
  }
  console.log("Usage:");
  console.log("  node test-send.mjs verify");
  console.log("  node test-send.mjs send <recipient@example.com>");
  process.exit(1);
}

main().catch((err) => {
  console.error(err.message);
  process.exit(1);
});
