use crate::smtp::build_mime_message;
use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use domain::{DomainError, DomainResult, EmailProvider, OutboundEmailPayload, SecretStore, SendOutcome, SendResult};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

pub const GOOGLE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
pub const GMAIL_SEND_ENDPOINT: &str = "https://gmail.googleapis.com/gmail/v1/users/me/messages/send";
pub const GMAIL_SCOPES: &str =
    "https://www.googleapis.com/auth/gmail.send https://www.googleapis.com/auth/gmail.readonly";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PkceChallenge {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
    pub auth_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokenSet {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<u64>,
    pub token_type: Option<String>,
}

/// Generates a standards-compliant OAuth 2.0 PKCE (S256) challenge & Google consent URL.
pub fn generate_gmail_pkce(client_id: &str, redirect_uri: &str, login_hint: Option<&str>) -> DomainResult<PkceChallenge> {
    if client_id.trim().is_empty() {
        return Err(DomainError::Validation("Google OAuth client_id is required".into()));
    }
    let mut verifier_bytes = [0u8; 32];
    let mut state_bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut verifier_bytes);
    rand::thread_rng().fill_bytes(&mut state_bytes);

    let verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = URL_SAFE_NO_PAD.encode(state_bytes);

    let mut url = Url::parse(GOOGLE_AUTH_ENDPOINT)
        .map_err(|e| DomainError::Validation(e.to_string()))?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("client_id", client_id.trim());
        pairs.append_pair("redirect_uri", redirect_uri.trim());
        pairs.append_pair("response_type", "code");
        pairs.append_pair("scope", GMAIL_SCOPES);
        pairs.append_pair("access_type", "offline");
        pairs.append_pair("prompt", "consent");
        pairs.append_pair("code_challenge", &challenge);
        pairs.append_pair("code_challenge_method", "S256");
        pairs.append_pair("state", &state);
        if let Some(hint) = login_hint {
            pairs.append_pair("login_hint", hint);
        }
    }

    Ok(PkceChallenge {
        verifier,
        challenge,
        state,
        auth_url: url.to_string(),
    })
}

pub async fn exchange_auth_code(
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> DomainResult<OAuthTokenSet> {
    let client = reqwest::Client::new();
    let mut params = vec![
        ("grant_type", "authorization_code"),
        ("client_id", client_id),
        ("code", code),
        ("code_verifier", verifier),
        ("redirect_uri", redirect_uri),
    ];
    if let Some(sec) = client_secret {
        if !sec.trim().is_empty() {
            params.push(("client_secret", sec));
        }
    }
    let resp = client
        .post(GOOGLE_TOKEN_ENDPOINT)
        .form(&params)
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("oauth token exchange failed: {e}")))?;
    let status = resp.status();
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("oauth json error: {e}")))?;
    if !status.is_success() {
        return Err(DomainError::Provider(format!(
            "google oauth error HTTP {}: {}",
            status,
            body["error_description"].as_str().unwrap_or("token exchange failed")
        )));
    }
    Ok(OAuthTokenSet {
        access_token: body["access_token"].as_str().unwrap_or("").to_string(),
        refresh_token: body["refresh_token"].as_str().map(str::to_string),
        expires_in: body["expires_in"].as_u64(),
        token_type: body["token_type"].as_str().map(str::to_string),
    })
}

pub async fn refresh_access_token(
    client_id: &str,
    client_secret: Option<&str>,
    refresh_token: &str,
) -> DomainResult<OAuthTokenSet> {
    let client = reqwest::Client::new();
    let mut params = vec![
        ("grant_type", "refresh_token"),
        ("client_id", client_id),
        ("refresh_token", refresh_token),
    ];
    if let Some(sec) = client_secret {
        if !sec.trim().is_empty() {
            params.push(("client_secret", sec));
        }
    }
    let resp = client
        .post(GOOGLE_TOKEN_ENDPOINT)
        .form(&params)
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("oauth refresh failed: {e}")))?;
    let status = resp.status();
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("oauth refresh json error: {e}")))?;
    if !status.is_success() {
        return Err(DomainError::Provider(format!(
            "gmail oauth expired or revoked (HTTP {}): reauthorization required",
            status
        )));
    }
    Ok(OAuthTokenSet {
        access_token: body["access_token"].as_str().unwrap_or("").to_string(),
        refresh_token: Some(refresh_token.to_string()),
        expires_in: body["expires_in"].as_u64(),
        token_type: body["token_type"].as_str().map(str::to_string),
    })
}

/// Gmail REST API sender storing refresh/access tokens inside `SecretStore` (macOS Keychain).
pub struct GmailApiProvider {
    access_token: String,
    client: reqwest::Client,
}

impl GmailApiProvider {
    pub fn new(access_token: String) -> Self {
        Self {
            access_token,
            client: reqwest::Client::new(),
        }
    }

    pub fn from_secret_store(keychain_reference: &str, secrets: &dyn SecretStore) -> DomainResult<Self> {
        let token = secrets.get_secret(keychain_reference)?.ok_or_else(|| {
            DomainError::Security(format!(
                "missing Gmail OAuth token in Keychain for '{keychain_reference}'"
            ))
        })?;
        // Support storing either raw access token or JSON `{ "access_token": ..., "refresh_token": ... }`.
        let access_token = serde_json::from_str::<serde_json::Value>(&token)
            .ok()
            .and_then(|v| v["access_token"].as_str().map(str::to_string))
            .unwrap_or(token);
        Ok(Self::new(access_token))
    }
}

#[async_trait]
impl EmailProvider for GmailApiProvider {
    fn name(&self) -> &str {
        "gmail_api"
    }

    async fn send(&self, payload: OutboundEmailPayload) -> DomainResult<SendResult> {
        let mime = build_mime_message(&payload)?;
        let encoded = URL_SAFE_NO_PAD.encode(mime.formatted());
        let resp = self
            .client
            .post(GMAIL_SEND_ENDPOINT)
            .bearer_auth(&self.access_token)
            .json(&serde_json::json!({ "raw": encoded }))
            .send()
            .await;

        match resp {
            Ok(r) => {
                let status = r.status();
                let body = r.text().await.unwrap_or_default();
                if status.is_success() {
                    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
                    Ok(SendResult {
                        provider_message_id: parsed["id"].as_str().map(str::to_string),
                        status: SendOutcome::Accepted,
                        provider_response: Some(body),
                    })
                } else if status.as_u16() == 429 || status.is_server_error() {
                    Ok(SendResult {
                        provider_message_id: None,
                        status: SendOutcome::TemporaryFailure,
                        provider_response: Some(format!("HTTP {status}: {body}")),
                    })
                } else {
                    Ok(SendResult {
                        provider_message_id: None,
                        status: SendOutcome::PermanentFailure,
                        provider_response: Some(format!("HTTP {status}: {body}")),
                    })
                }
            }
            Err(err) => {
                let outcome = if err.is_timeout() {
                    SendOutcome::AmbiguousTimeout
                } else {
                    SendOutcome::TemporaryFailure
                };
                Ok(SendResult {
                    provider_message_id: None,
                    status: outcome,
                    provider_response: Some(security::redact_secrets(&err.to_string())),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_s256_pkce_challenge() {
        let pkce = generate_gmail_pkce("12345.apps.googleusercontent.com", "http://127.0.0.1:43210/callback", Some("me@agency.com")).unwrap();
        let expected = URL_SAFE_NO_PAD.encode(Sha256::digest(pkce.verifier.as_bytes()));
        assert_eq!(pkce.challenge, expected);
        assert!(pkce.auth_url.contains("code_challenge_method=S256"));
        assert!(pkce.auth_url.contains("access_type=offline"));
        assert!(pkce.auth_url.contains("login_hint=me%40agency.com"));
    }
}
