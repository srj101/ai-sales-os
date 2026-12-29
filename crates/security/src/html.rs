use regex::Regex;
use std::sync::OnceLock;

/// Removes scripts, iframes, objects, embeds, inline event handlers, and javascript: URIs
/// before storing or previewing HTML email content.
pub fn sanitize_email_html(html: &str) -> String {
    static RE_BLOCKS: OnceLock<Regex> = OnceLock::new();
    static RE_HANDLERS: OnceLock<Regex> = OnceLock::new();
    static RE_JS_URI: OnceLock<Regex> = OnceLock::new();

    let re_blocks = RE_BLOCKS.get_or_init(|| {
        Regex::new(r"(?is)<(script|iframe|object|embed|style)\b[^>]*>.*?</(script|iframe|object|embed|style)>").unwrap()
    });
    let re_handlers =
        RE_HANDLERS.get_or_init(|| Regex::new(r#"(?i)\s+on[a-z]+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap());
    let re_js_uri =
        RE_JS_URI.get_or_init(|| Regex::new(r#"(?i)(href|src)\s*=\s*["']\s*javascript:[^"']*["']"#).unwrap());

    let step1 = re_blocks.replace_all(html, "");
    let step2 = re_handlers.replace_all(&step1, "");
    re_js_uri.replace_all(&step2, "$1=\"#\"").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_dangerous_html_vectors() {
        let dirty = r#"<p onclick="alert(1)">Hello</p><script>steal()</script><a href="javascript:alert(2)">link</a>"#;
        let clean = sanitize_email_html(dirty);
        assert!(!clean.contains("script"));
        assert!(!clean.contains("onclick"));
        assert!(!clean.contains("javascript:"));
        assert!(clean.contains("Hello"));
    }
}
