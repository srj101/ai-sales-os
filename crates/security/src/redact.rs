use regex::Regex;
use std::sync::OnceLock;

/// Scrubs likely secrets (Bearer tokens, API keys, password assignments) from log strings.
pub fn redact_secrets(input: &str) -> String {
    static RE_BEARER: OnceLock<Regex> = OnceLock::new();
    static RE_KEYS: OnceLock<Regex> = OnceLock::new();
    static RE_ASSIGN: OnceLock<Regex> = OnceLock::new();

    let re_bearer = RE_BEARER.get_or_init(|| Regex::new(r"(?i)(bearer\s+)[a-z0-9._\-]+").unwrap());
    let re_keys = RE_KEYS.get_or_init(|| Regex::new(r"\b(sk-|pk_|ghp_|gho_|AIza)[A-Za-z0-9_\-]{8,}\b").unwrap());
    let re_assign = RE_ASSIGN
        .get_or_init(|| Regex::new(r#"(?i)(password|secret|api_key|refresh_token)\s*[:=]\s*["']?[^\s"',;}]+"#).unwrap());

    let s1 = re_bearer.replace_all(input, "$1[REDACTED]");
    let s2 = re_keys.replace_all(&s1, "[REDACTED_KEY]");
    re_assign.replace_all(&s2, "$1=[REDACTED]").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_and_passwords() {
        let raw = "Authorization: Bearer abc123.def456 password=mysecret sk-1234567890abcdef";
        let redacted = redact_secrets(raw);
        assert!(!redacted.contains("abc123"));
        assert!(!redacted.contains("mysecret"));
        assert!(!redacted.contains("1234567890abcdef"));
        assert!(redacted.contains("[REDACTED]"));
    }
}
