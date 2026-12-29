use chrono::{DateTime, Duration, Utc};
use rand::Rng;

/// Computes exponential backoff with ±20% jitter capped at `max_delay_secs`.
pub fn next_retry_at(attempt: i64, base_delay_secs: i64, max_delay_secs: i64) -> DateTime<Utc> {
    let exp = 2_i64.saturating_pow((attempt.max(1) - 1) as u32);
    let raw = base_delay_secs.saturating_mul(exp).min(max_delay_secs);
    let jitter_pct: f64 = rand::thread_rng().gen_range(0.8..=1.2);
    let delay = ((raw as f64) * jitter_pct).round().max(1.0) as i64;
    Utc::now() + Duration::seconds(delay)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_increases_and_caps() {
        let now = Utc::now();
        let d1 = (next_retry_at(1, 5, 300) - now).num_seconds();
        let d4 = (next_retry_at(4, 5, 300) - now).num_seconds();
        let d10 = (next_retry_at(10, 5, 300) - now).num_seconds();
        assert!((3..=7).contains(&d1));
        assert!((30..=50).contains(&d4));
        assert!(d10 <= 365);
    }
}
