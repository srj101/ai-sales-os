use crate::{extract_html, CrawledPage};
use domain::{DomainError, DomainResult};
use security::validate_public_url;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

/// Optional single-instance Playwright sidecar wrapper for permitted dynamic pages.
/// Enforces concurrency = 1 (memory-safe on 16 GB Mac mini), SSRF URL validation, and strict timeout.
#[derive(Clone)]
pub struct PlaywrightSidecar {
    permit: Arc<Semaphore>,
    timeout: Duration,
}

impl Default for PlaywrightSidecar {
    fn default() -> Self {
        Self::new(Duration::from_secs(30))
    }
}

impl PlaywrightSidecar {
    pub fn new(timeout: Duration) -> Self {
        Self {
            permit: Arc::new(Semaphore::new(1)),
            timeout,
        }
    }

    pub fn is_available() -> bool {
        std::process::Command::new("node")
            .arg("-e")
            .arg("require.resolve('playwright')")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// Renders a single permitted public URL via Node/Playwright if installed.
    pub async fn fetch_rendered(&self, raw_url: &str) -> DomainResult<CrawledPage> {
        let validated = validate_public_url(raw_url)?;
        if !Self::is_available() {
            return Err(DomainError::Provider(
                "optional Playwright sidecar is not installed; using Reqwest crawler".into(),
            ));
        }
        let _guard = self
            .permit
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| DomainError::Provider("playwright semaphore closed".into()))?;

        let script = r#"
const { chromium } = require('playwright');
(async () => {
  const url = process.argv[1];
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 20000 });
    const html = await page.content();
    process.stdout.write(html.slice(0, 2000000));
  } finally {
    await browser.close();
  }
})();
"#;
        let child = tokio::process::Command::new("node")
            .arg("-e")
            .arg(script)
            .arg(validated.as_str())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| DomainError::Provider(format!("failed spawning playwright: {e}")))?;

        let output = tokio::time::timeout(self.timeout, child.wait_with_output())
            .await
            .map_err(|_| DomainError::Provider("playwright render timed out".into()))?
            .map_err(|e| DomainError::Provider(format!("playwright wait error: {e}")))?;

        if !output.status.success() {
            return Err(DomainError::Provider(format!(
                "playwright failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        let html = String::from_utf8_lossy(&output.stdout);
        Ok(extract_html(validated.as_str(), &html))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn blocks_ssrf_before_launching_sidecar() {
        let sidecar = PlaywrightSidecar::default();
        let err = sidecar.fetch_rendered("http://127.0.0.1:8080/secret").await;
        assert!(matches!(err, Err(DomainError::Security(_))));
    }
}
