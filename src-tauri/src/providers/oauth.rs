use std::collections::HashMap;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthTokenBundle {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<String>,
    pub token_type: Option<String>,
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
}

/// Returns `true` if `expires_at` is present and within `buffer_seconds` of `Utc::now()`.
pub fn is_token_expiring_soon(bundle: &OAuthTokenBundle, buffer_seconds: i64) -> bool {
    let Some(exp_str) = bundle.expires_at.as_deref() else {
        return false;
    };
    let Ok(exp) = chrono::DateTime::parse_from_rfc3339(exp_str) else {
        return false;
    };
    exp.with_timezone(&chrono::Utc)
        <= chrono::Utc::now() + chrono::Duration::seconds(buffer_seconds)
}

#[derive(Debug, Clone)]
pub struct PkceChallenge {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

pub fn generate_pkce() -> PkceChallenge {
    let raw_verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let digest = Sha256::digest(raw_verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(digest);
    let state = Uuid::new_v4().simple().to_string();

    PkceChallenge {
        verifier: raw_verifier,
        challenge,
        state,
    }
}

pub fn build_authorize_url(
    auth_endpoint: &str,
    client_id: &str,
    redirect_uri: &str,
    scopes: &[&str],
    pkce: &PkceChallenge,
) -> AppResult<String> {
    let mut url = Url::parse(auth_endpoint)
        .map_err(|e| AppError::Validation(format!("Invalid OAuth auth endpoint: {e}")))?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", &scopes.join(" "))
        .append_pair("state", &pkce.state)
        .append_pair("code_challenge", &pkce.challenge)
        .append_pair("code_challenge_method", "S256");
    Ok(url.to_string())
}

/// Binds an ephemeral `127.0.0.1:0` loopback listener and returns `(listener, redirect_uri)`.
pub async fn bind_loopback_listener() -> AppResult<(TcpListener, String)> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| AppError::Provider(format!("Failed to bind OAuth loopback port: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| AppError::Provider(format!("Failed to read loopback port: {e}")))?
        .port();
    Ok((listener, format!("http://127.0.0.1:{port}/callback")))
}

/// Waits for a single OAuth loopback HTTP GET request, validates `state`, and extracts `code`.
pub async fn await_loopback_code(listener: TcpListener, expected_state: &str) -> AppResult<String> {
    let (mut socket, _) =
        tokio::time::timeout(std::time::Duration::from_secs(180), listener.accept())
            .await
            .map_err(|_| {
                AppError::Provider("Timed out waiting for browser OAuth callback".to_string())
            })?
            .map_err(|e| AppError::Provider(format!("OAuth callback accept failed: {e}")))?;

    let mut buf = [0u8; 4096];
    let n = socket
        .read(&mut buf)
        .await
        .map_err(|e| AppError::Provider(format!("Failed reading OAuth callback: {e}")))?;
    let request = String::from_utf8_lossy(&buf[..n]);
    let request_line = request.lines().next().unwrap_or("");
    let path_and_query = request_line.split_whitespace().nth(1).unwrap_or("/");

    let parsed = Url::parse(&format!("http://127.0.0.1{path_and_query}"))
        .map_err(|e| AppError::Provider(format!("Malformed OAuth callback URL: {e}")))?;
    let params: HashMap<String, String> = parsed.query_pairs().into_owned().collect();

    let (status_line, body, result) = if let Some(err) = params.get("error") {
        (
            "HTTP/1.1 400 Bad Request",
            "Authorization was denied or cancelled. You may close this window.",
            Err(AppError::Provider(format!("OAuth error: {err}"))),
        )
    } else if params.get("state").map(String::as_str) != Some(expected_state) {
        (
            "HTTP/1.1 400 Bad Request",
            "Invalid OAuth state parameter. You may close this window.",
            Err(AppError::Security(
                "OAuth state mismatch; possible CSRF attempt".to_string(),
            )),
        )
    } else if let Some(code) = params.get("code") {
        (
            "HTTP/1.1 200 OK",
            "CloudBridge authorization complete. You may close this window and return to the app.",
            Ok(code.clone()),
        )
    } else {
        (
            "HTTP/1.1 400 Bad Request",
            "Missing authorization code.",
            Err(AppError::Provider(
                "OAuth callback did not include an authorization code".to_string(),
            )),
        )
    };

    let response = format!(
        "{status_line}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(response.as_bytes()).await;
    result
}

#[derive(Debug, Deserialize)]
struct TokenEndpointResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    token_type: Option<String>,
}

pub async fn exchange_code_pkce(
    token_endpoint: &str,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> AppResult<OAuthTokenBundle> {
    let client = reqwest::Client::new();
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("client_id", client_id),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
    ];
    if let Some(secret) = client_secret.filter(|s| !s.trim().is_empty()) {
        form.push(("client_secret", secret));
    }
    let resp = client
        .post(token_endpoint)
        .form(&form)
        .send()
        .await
        .map_err(|e| AppError::Provider(format!("OAuth token exchange request failed: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status();
        return Err(AppError::Provider(format!(
            "OAuth token exchange failed with status {status}"
        )));
    }

    let parsed: TokenEndpointResponse = resp
        .json()
        .await
        .map_err(|e| AppError::Provider(format!("Invalid OAuth token response: {e}")))?;

    let expires_at = parsed
        .expires_in
        .map(|secs| (chrono::Utc::now() + chrono::Duration::seconds(secs)).to_rfc3339());

    Ok(OAuthTokenBundle {
        access_token: parsed.access_token,
        refresh_token: parsed.refresh_token,
        expires_at,
        token_type: parsed.token_type,
        client_id: client_id.to_string(),
        client_secret: client_secret.map(|s| s.to_string()),
    })
}

pub async fn refresh_oauth_token(
    token_endpoint: &str,
    bundle: &OAuthTokenBundle,
) -> AppResult<OAuthTokenBundle> {
    let refresh_token = bundle
        .refresh_token
        .as_deref()
        .ok_or_else(|| AppError::Provider("No refresh token available for account".to_string()))?;

    let client = reqwest::Client::new();
    let resp = client
        .post(token_endpoint)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", bundle.client_id.as_str()),
            ("refresh_token", refresh_token),
        ])
        .send()
        .await
        .map_err(|e| AppError::Provider(format!("OAuth token refresh failed: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status();
        return Err(AppError::Provider(format!(
            "OAuth token refresh rejected with status {status}"
        )));
    }

    let parsed: TokenEndpointResponse = resp
        .json()
        .await
        .map_err(|e| AppError::Provider(format!("Invalid OAuth refresh response: {e}")))?;

    let expires_at = parsed
        .expires_in
        .map(|secs| (chrono::Utc::now() + chrono::Duration::seconds(secs)).to_rfc3339());

    Ok(OAuthTokenBundle {
        access_token: parsed.access_token,
        refresh_token: parsed
            .refresh_token
            .or_else(|| bundle.refresh_token.clone()),
        expires_at,
        token_type: parsed.token_type.or_else(|| bundle.token_type.clone()),
        client_id: bundle.client_id.clone(),
        client_secret: bundle.client_secret.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_pkce_and_authorize_url() {
        let pkce = generate_pkce();
        assert_eq!(pkce.verifier.len(), 64);
        assert!(!pkce.challenge.contains('='));

        let url = build_authorize_url(
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            "client-123",
            "http://127.0.0.1:45678/callback",
            &["Files.ReadWrite", "offline_access"],
            &pkce,
        )
        .expect("authorize url should build");

        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains(&pkce.state));
    }

    #[tokio::test]
    async fn loopback_listener_validates_state_and_extracts_code() {
        let (listener, redirect) = bind_loopback_listener().await.expect("bind loopback");
        let parsed = Url::parse(&redirect).unwrap();
        let port = parsed.port().unwrap();

        let server =
            tokio::spawn(async move { await_loopback_code(listener, "expected-state").await });

        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        stream
            .write_all(b"GET /callback?code=auth-code-99&state=expected-state HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .await
            .unwrap();

        let code = server.await.unwrap().expect("code should be extracted");
        assert_eq!(code, "auth-code-99");
    }

    #[tokio::test]
    async fn loopback_listener_rejects_mismatched_state() {
        let (listener, redirect) = bind_loopback_listener().await.expect("bind loopback");
        let port = Url::parse(&redirect).unwrap().port().unwrap();

        let server =
            tokio::spawn(async move { await_loopback_code(listener, "expected-state").await });

        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        stream
            .write_all(b"GET /callback?code=auth-code-99&state=evil-state HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .await
            .unwrap();

        let res = server.await.unwrap();
        assert!(res.is_err());
    }
}
