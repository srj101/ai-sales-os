use domain::{DomainError, DomainResult};
use rand::Rng;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use url::Url;

#[derive(Default)]
struct HostState {
    last_request: Option<Instant>,
    cooldown_until: Option<Instant>,
    cooldown_reason: Option<String>,
    robots_disallowed: Option<(Instant, Vec<String>)>,
}

/// Process-wide polite rate limiter enforcing:
/// - Per-host minimum spacing + random jitter
/// - Automatic cooldown backoff on HTTP 429 (honoring `Retry-After`) and 403
/// - Cached per-host `robots.txt` disallow rules
#[derive(Clone, Default)]
pub struct PoliteLimiter {
    hosts: Arc<Mutex<HashMap<String, HostState>>>,
}

impl PoliteLimiter {
    pub fn global() -> &'static Self {
        static INSTANCE: OnceLock<PoliteLimiter> = OnceLock::new();
        INSTANCE.get_or_init(PoliteLimiter::default)
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// Checks whether a host is currently in 429/403 cooldown.
    pub async fn ensure_not_cooling_down(&self, host: &str) -> DomainResult<()> {
        let key = host.to_ascii_lowercase();
        let guard = self.hosts.lock().await;
        if let Some(st) = guard.get(&key) {
            if let Some(until) = st.cooldown_until {
                let now = Instant::now();
                if now < until {
                    let secs = (until - now).as_secs().max(1);
                    let reason = st.cooldown_reason.as_deref().unwrap_or("rate limit");
                    return Err(DomainError::Provider(format!(
                        "host '{key}' paused for {secs}s ({reason})"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Sleeps as needed so requests to the same host are spaced by at least `min_delay` + jitter.
    pub async fn wait_turn(&self, host: &str, min_delay: Duration) -> DomainResult<()> {
        let key = host.to_ascii_lowercase();
        let sleep_for = {
            let mut guard = self.hosts.lock().await;
            let st = guard.entry(key.clone()).or_default();
            if let Some(until) = st.cooldown_until {
                if Instant::now() < until {
                    let secs = (until - Instant::now()).as_secs().max(1);
                    let reason = st.cooldown_reason.as_deref().unwrap_or("rate limit");
                    return Err(DomainError::Provider(format!(
                        "host '{key}' paused for {secs}s ({reason})"
                    )));
                }
                st.cooldown_until = None;
                st.cooldown_reason = None;
            }
            let jitter_ms = rand::thread_rng().gen_range(250..=850);
            let target_gap = min_delay + Duration::from_millis(jitter_ms);
            let wait = st
                .last_request
                .and_then(|last| target_gap.checked_sub(last.elapsed()))
                .unwrap_or(Duration::ZERO);
            st.last_request = Some(Instant::now() + wait);
            wait
        };
        if !sleep_for.is_zero() {
            tokio::time::sleep(sleep_for).await;
        }
        Ok(())
    }

    /// Records a 429 or 403 response and places the host in cooldown so we stop hitting it.
    pub async fn record_block(&self, host: &str, status_code: u16, retry_after_secs: Option<u64>) {
        let key = host.to_ascii_lowercase();
        let secs = match (status_code, retry_after_secs) {
            (_, Some(ra)) => ra.clamp(15, 900),
            (429, None) => 90,
            (403, None) => 300,
            _ => 60,
        };
        let mut guard = self.hosts.lock().await;
        let st = guard.entry(key).or_default();
        st.cooldown_until = Some(Instant::now() + Duration::from_secs(secs));
        st.cooldown_reason = Some(format!("HTTP {status_code} backoff"));
    }

    pub async fn get_cached_robots(&self, host: &str) -> Option<Vec<String>> {
        let key = host.to_ascii_lowercase();
        let guard = self.hosts.lock().await;
        let (fetched_at, rules) = guard.get(&key)?.robots_disallowed.as_ref()?;
        if fetched_at.elapsed() < Duration::from_secs(3600) {
            Some(rules.clone())
        } else {
            None
        }
    }

    pub async fn set_cached_robots(&self, host: &str, disallowed: Vec<String>) {
        let key = host.to_ascii_lowercase();
        let mut guard = self.hosts.lock().await;
        let st = guard.entry(key).or_default();
        st.robots_disallowed = Some((Instant::now(), disallowed));
    }
}

/// Parses `User-agent: *` `Disallow:` rules from a `robots.txt` document.
pub fn parse_robots_disallow(robots_txt: &str) -> Vec<String> {
    let mut applies_to_us = false;
    let mut rules = Vec::new();
    for raw_line in robots_txt.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let k = key.trim().to_ascii_lowercase();
        let v = val.trim();
        if k == "user-agent" {
            let ua = v.to_ascii_lowercase();
            applies_to_us = ua == "*" || ua.contains("aisalesos");
        } else if applies_to_us && k == "disallow" && !v.is_empty() {
            rules.push(v.to_string());
        }
    }
    rules
}

pub fn is_path_disallowed(url: &Url, disallowed: &[String]) -> bool {
    let path = url.path();
    disallowed.iter().any(|rule| {
        if rule == "/" {
            true
        } else {
            path.starts_with(rule.as_str())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_robots_txt_disallow_rules() {
        let txt = "
User-agent: *
Disallow: /admin/
Disallow: /private
Allow: /public

User-agent: Googlebot
Disallow: /secret
";
        let rules = parse_robots_disallow(txt);
        assert_eq!(rules, vec!["/admin/", "/private"]);
        assert!(is_path_disallowed(&Url::parse("https://example.com/admin/users").unwrap(), &rules));
        assert!(!is_path_disallowed(&Url::parse("https://example.com/about").unwrap(), &rules));
    }

    #[tokio::test]
    async fn enforces_429_and_403_host_cooldown() {
        let limiter = PoliteLimiter::new();
        assert!(limiter.ensure_not_cooling_down("api.example").await.is_ok());
        limiter.record_block("api.example", 429, Some(30)).await;
        let err = limiter.ensure_not_cooling_down("api.example").await.unwrap_err();
        assert!(err.to_string().contains("429"));
    }
}
