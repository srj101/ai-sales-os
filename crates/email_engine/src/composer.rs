use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Renders `{{key}}` merge fields safely with empty-string fallback for missing optional values.
pub fn render_merge_fields(template: &str, vars: &HashMap<String, String>) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\{\{\s*([a-zA-Z0-9_]+)\s*\}\}").unwrap());
    re.replace_all(template, |caps: &regex::Captures| {
        let key = &caps[1];
        vars.get(key).cloned().unwrap_or_default()
    })
    .into_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentCheckResult {
    pub score: u8, // 100 = clean, lower = higher spam/quality risk
    pub warnings: Vec<String>,
    pub has_opt_out_hint: bool,
    pub word_count: usize,
}

const SPAM_TRIGGERS: &[&str] = &[
    "guaranteed roi",
    "100% free",
    "act now",
    "limited time only",
    "click here immediately",
    "risk-free",
    "urgent response needed",
    "winner",
    "make money fast",
];

/// Evaluates email draft deliverability & compliance hygiene before human approval.
pub fn check_email_content(subject: &str, text_body: &str, html_body: Option<&str>) -> ContentCheckResult {
    let mut warnings = Vec::new();
    let mut score: i32 = 100;
    let combined = format!("{} {}", subject, text_body).to_ascii_lowercase();
    let words = text_body.split_whitespace().count();

    if subject.trim().is_empty() {
        warnings.push("Subject line is empty.".into());
        score -= 30;
    } else if subject.len() > 78 {
        warnings.push("Subject line exceeds 78 characters (may truncate on mobile).".into());
        score -= 10;
    }
    if subject.chars().filter(|c| c.is_ascii_uppercase()).count() > subject.len() / 2
        && subject.len() > 8
    {
        warnings.push("Subject line uses excessive ALL CAPS.".into());
        score -= 15;
    }
    if subject.matches('!').count() >= 2 {
        warnings.push("Avoid multiple exclamation marks in the subject line.".into());
        score -= 10;
    }
    for phrase in SPAM_TRIGGERS {
        if combined.contains(phrase) {
            warnings.push(format!("Contains spam-risk phrase: \"{phrase}\"."));
            score -= 15;
        }
    }
    if words < 15 {
        warnings.push("Body is very short (< 15 words); ensure context and value are clear.".into());
        score -= 5;
    } else if words > 250 {
        warnings.push("Body exceeds 250 words; concise cold emails typically perform better.".into());
        score -= 10;
    }
    let has_opt_out_hint = combined.contains("unsubscribe")
        || combined.contains("opt out")
        || combined.contains("opt-out")
        || combined.contains("no longer wish")
        || combined.contains("reply stop");
    if !has_opt_out_hint {
        warnings.push("No opt-out / unsubscribe wording detected (required for CAN-SPAM commercial mail).".into());
        score -= 10;
    }
    if let Some(html) = html_body {
        if html.contains("<script") || html.contains("<iframe") || html.contains("<video") {
            warnings.push("HTML contains unsupported/unsafe tags (<script>, <iframe>, or <video>). Use a thumbnail link instead.".into());
            score -= 20;
        }
    }

    ContentCheckResult {
        score: score.clamp(0, 100) as u8,
        warnings,
        has_opt_out_hint,
        word_count: words,
    }
}

/// Guarantees every outbound marketing email carries a clean, polite opt-out footer
/// (both plain text and styled HTML with a one-click `mailto:` unsubscribe link).
/// Idempotent: does nothing if opt-out wording is already present.
pub fn ensure_opt_out_footer(
    text_body: &str,
    html_body: Option<&str>,
    sender_email: &str,
) -> (String, Option<String>) {
    let lower_text = text_body.to_ascii_lowercase();
    let lower_html = html_body.unwrap_or("").to_ascii_lowercase();
    let has_text_opt_out = lower_text.contains("unsubscribe")
        || lower_text.contains("opt out")
        || lower_text.contains("opt-out")
        || lower_text.contains("reply \"stop\"")
        || lower_text.contains("reply stop");
    let has_html_opt_out = lower_html.contains("unsubscribe")
        || lower_html.contains("opt out")
        || lower_html.contains("opt-out")
        || lower_html.contains("reply \"stop\"")
        || lower_html.contains("reply stop");

    let next_text = if has_text_opt_out {
        text_body.to_string()
    } else {
        format!(
            "{}\n\n---\nNot interested? Reply \"unsubscribe\" or \"stop\" anytime and I won't email you again.",
            text_body.trim_end()
        )
    };

    let next_html = html_body.map(|html| {
        if has_html_opt_out {
            html.to_string()
        } else {
            let safe_sender = sender_email
                .trim()
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;");
            format!(
                "{}\n<div style=\"margin-top:24px;padding-top:12px;border-top:1px solid #E3E7EC;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;font-size:11px;line-height:1.5;color:#5C6470;\">Not interested? Reply &ldquo;stop&rdquo; or <a href=\"mailto:{safe_sender}?subject=Unsubscribe&amp;body=Please%20remove%20me%20from%20future%20emails.\" style=\"color:#5C6470;text-decoration:underline;\">unsubscribe</a> anytime and I won&rsquo;t email you again.</div>",
                html.trim_end()
            )
        }
    });

    (next_text, next_html)
}

/// Generates an email-client-compatible clickable video thumbnail card (for YouTube Shorts, Loom, or hosted demos).
pub fn build_video_thumbnail_html(title: &str, video_url: &str, thumbnail_url: &str) -> String {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let t = esc(title);
    let v = esc(video_url);
    let img = esc(thumbnail_url);
    format!(
        r#"<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="border:1px solid #E4E6EA;border-radius:8px;overflow:hidden;max-width:480px;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;">
  <tr>
    <td>
      <a href="{v}" target="_blank" rel="noopener noreferrer" style="display:block;text-decoration:none;color:#14171A;">
        <img src="{img}" alt="{t}" width="480" style="display:block;width:100%;max-width:480px;height:auto;border:0;" />
        <div style="padding:10px 14px;background:#F6F7F8;border-top:1px solid #E4E6EA;">
          <span style="display:inline-block;margin-right:6px;color:#1D4ED8;font-weight:700;">&#9654;</span>
          <span style="font-size:13px;font-weight:600;">{t}</span>
        </div>
      </a>
    </td>
  </tr>
</table>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_merge_fields_and_flags_spam_content() {
        let mut vars = HashMap::new();
        vars.insert("first_name".into(), "Maya".into());
        vars.insert("company".into(), "Acme".into());
        assert_eq!(
            render_merge_fields("Hi {{first_name}} at {{company}}{{missing}}", &vars),
            "Hi Maya at Acme"
        );

        let risky = check_email_content("ACT NOW!! GUARANTEED ROI", "100% free deal", Some("<video src='x'></video>"));
        assert!(risky.score < 50);
        assert!(!risky.has_opt_out_hint);
        assert!(risky.warnings.len() >= 4);

        let card = build_video_thumbnail_html("2-min Demo", "https://loom.com/share/abc", "https://cdn.example/thumb.jpg");
        assert!(card.contains("https://loom.com/share/abc"));
        assert!(card.contains("2-min Demo"));

        let (t, h) = ensure_opt_out_footer("Hi Maya, quick idea.", Some("<p>Hi Maya, quick idea.</p>"), "me@studio.com");
        assert!(t.to_ascii_lowercase().contains("unsubscribe"));
        assert!(h.as_deref().unwrap().contains("mailto:me@studio.com?subject=Unsubscribe"));
        // Idempotent: second pass does not duplicate footer
        let (t2, h2) = ensure_opt_out_footer(&t, h.as_deref(), "me@studio.com");
        assert_eq!(t, t2);
        assert_eq!(h, h2);
    }
}
