//! High-level HTTP client bridge communicating with Delulu Core REST endpoints.
//!
//! Uses the dynamically discovered `CoreSession` (http_url + auth token)
//! and automatically attaches profile session tokens for profile-scoped routes.

use std::sync::Arc;
use reqwest::{Client, Method, RequestBuilder};
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::runtime::{CoreSession, RuntimeSessionStore};

#[derive(Clone)]
pub struct CoreBridge {
    session_store: RuntimeSessionStore,
    http_client: Client,
    active_profile_token: Arc<RwLock<Option<String>>>,
}

impl CoreBridge {
    pub fn new(session_store: RuntimeSessionStore) -> Self {
        let http_client = Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap_or_default();

        Self {
            session_store,
            http_client,
            active_profile_token: Arc::new(RwLock::new(None)),
        }
    }

    /// Retrieve active core session, gracefully awaiting core startup if in progress
    pub async fn get_session(&self) -> Result<CoreSession, String> {
        self.session_store
            .wait_session(std::time::Duration::from_secs(10))
            .await
            .ok_or_else(|| "Delulu Core is not ready or failed to initialize within timeout".to_string())
    }

    /// Current active profile token
    pub async fn get_profile_token(&self) -> Option<String> {
        self.active_profile_token.read().await.clone()
    }

    pub async fn set_profile_token(&self, token: Option<String>) {
        *self.active_profile_token.write().await = token;
    }

    /// Internal request builder: attaches base URL, host bearer token, and profile session token
    async fn request(&self, method: Method, path: &str) -> Result<RequestBuilder, String> {
        let session = self.get_session().await?;
        let url = format!("{}{}", session.http_url, path);

        let mut req = self.http_client.request(method, &url);

        // Core bearer authorization token
        if let Some(ref token) = session.token {
            req = req.header("Authorization", format!("Bearer {}", token));
        }

        // Active profile session token
        if let Some(ref p_token) = *self.active_profile_token.read().await {
            req = req.header("X-Profile-Token", p_token.clone());
        }

        Ok(req)
    }

    async fn execute_json(&self, req: RequestBuilder) -> Result<Value, String> {
        let cloned_req = req.try_clone();
        let resp = match req.send().await {
            Ok(r) => Ok(r),
            Err(e) if e.is_connect() => {
                if let Some(retry) = cloned_req {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    retry.send().await
                } else {
                    Err(e)
                }
            }
            Err(e) => Err(e),
        }
        .map_err(|e| {
            if e.is_connect() {
                "Failed to communicate with Delulu Core: connection refused or core process is not running".to_string()
            } else if e.is_timeout() {
                "Request to Delulu Core timed out".to_string()
            } else {
                format!("Failed to send request to core: {}", scrub_internal_url(&e.to_string()))
            }
        })?;

        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse JSON response from core: {}", scrub_internal_url(&e.to_string())))?;

        if !status.is_success() {
            let (code, msg) = if let Some(err_obj) = body.get("error").and_then(|v| v.as_object()) {
                let c = err_obj.get("code").and_then(|v| v.as_str()).unwrap_or("");
                let m = err_obj.get("message").and_then(|v| v.as_str()).unwrap_or("");
                (c.to_string(), m.to_string())
            } else if let Some(err_str) = body.get("error").and_then(|v| v.as_str()) {
                (body.get("code").and_then(|v| v.as_str()).unwrap_or("").to_string(), err_str.to_string())
            } else if let Some(msg_str) = body.get("message").and_then(|v| v.as_str()) {
                (body.get("code").and_then(|v| v.as_str()).unwrap_or("").to_string(), msg_str.to_string())
            } else {
                ("".to_string(), "".to_string())
            };

            let err_text = if !msg.is_empty() {
                if !code.is_empty() {
                    format!("{}: {}", code, msg)
                } else {
                    msg
                }
            } else if !code.is_empty() {
                code
            } else {
                format!("Request failed with HTTP status {}", status)
            };

            return Err(err_text);
        }

        Ok(body)
    }

    // ── Account & Authentication ───────────────────────────────────────────────

    pub async fn get_account(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/account").await?;
        self.execute_json(req).await
    }

    pub async fn create_local_account(&self, display_name: Option<String>) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/auth/local").await?
            .json(&json!({ "display_name": display_name }));
        self.execute_json(req).await
    }

    pub async fn cloud_signup(&self, email: &str, password: &str) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/auth/cloud/signup").await?
            .json(&json!({ "email": email, "password": password }));
        let mut res = self.execute_json(req).await?;
        sanitize_tokens(&mut res);
        Ok(res)
    }

    pub async fn cloud_login(&self, email: &str, password: &str) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/auth/cloud/login").await?
            .json(&json!({ "email": email, "password": password }));
        let mut res = self.execute_json(req).await?;
        sanitize_tokens(&mut res);
        Ok(res)
    }

    pub async fn cloud_oauth_url(&self, provider: &str) -> Result<Value, String> {
        let path = format!("/api/v1/auth/cloud/oauth/{}", provider);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn cloud_callback(
        &self,
        raw_url: Option<String>,
        code: Option<String>,
        state: Option<String>,
        token_hash: Option<String>,
        auth_type: Option<String>,
    ) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/auth/cloud/callback").await?
            .json(&json!({ "url": raw_url, "code": code, "state": state, "token_hash": token_hash, "type": auth_type }));
        let mut res = self.execute_json(req).await?;
        sanitize_tokens(&mut res);
        Ok(res)
    }


    pub async fn delete_account(&self) -> Result<Value, String> {
        let req = self.request(Method::DELETE, "/api/v1/account").await?;
        let res = self.execute_json(req).await?;
        self.set_profile_token(None).await;
        Ok(res)
    }

    pub async fn logout_account(&self) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/auth/logout").await?;
        let res = self.execute_json(req).await?;
        self.set_profile_token(None).await;
        Ok(res)
    }

    // ── Profile Management ─────────────────────────────────────────────────────

    pub async fn list_profiles(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/profiles").await?;
        self.execute_json(req).await
    }

    pub async fn create_profile(&self, name: &str, avatar_seed: Option<String>, pin: Option<String>) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/profiles").await?
            .json(&json!({
                "name": name,
                "avatar_seed": avatar_seed,
                "pin": pin
            }));
        self.execute_json(req).await
    }

    pub async fn setup_local_onboarding(&self, name: &str, avatar_seed: Option<String>, pin: Option<String>) -> Result<Value, String> {
        // Step 1: Ensure an account exists in Core. If none, initialize local offline account.
        let account_exists = match self.get_account().await {
            Ok(acc) => acc.get("has_account").and_then(|v| v.as_bool()).unwrap_or(false),
            Err(_) => false,
        };

        if !account_exists {
            let account_req = self.request(Method::POST, "/api/v1/auth/local").await?
                .json(&json!({ "display_name": name }));
            let _ = self.execute_json(account_req).await?;
        }

        // Step 2: Ensure root profile exists in Core
        let setup_req = self.request(Method::POST, "/api/v1/profiles/setup").await?
            .json(&json!({ "name": name }));
        let mut setup_res = self.execute_json(setup_req).await?;

        // Extract created root profile ID
        let profile_id = setup_res.get("profile")
            .and_then(|p| p.get("id"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        if let Some(ref pid) = profile_id {
            // Step 3: If avatar_seed was provided and differs from default name, update it
            if let Some(ref seed) = avatar_seed {
                if seed != name {
                    let update_req = self.request(Method::PATCH, &format!("/api/v1/profiles/{}", pid)).await?
                        .json(&json!({ "name": name, "avatar_seed": seed }));
                    if let Ok(updated) = self.execute_json(update_req).await {
                        if let Some(p) = updated.get("profile") {
                            if let Some(obj) = setup_res.as_object_mut() {
                                obj.insert("profile".to_string(), p.clone());
                            }
                        }
                    }
                }
            }

            // Step 4: If a PIN was configured, set the PIN in Core
            if let Some(ref p) = pin {
                let trimmed = p.trim();
                if !trimmed.is_empty() {
                    let pin_req = self.request(Method::POST, &format!("/api/v1/profiles/{}/pin", pid)).await?
                        .json(&json!({ "pin": trimmed }));
                    let _ = self.execute_json(pin_req).await;
                }
            }

            // Step 5: Automatically select this newly created profile to establish active session
            let select_req = self.request(Method::POST, &format!("/api/v1/profiles/{}/select", pid)).await?
                .json(&json!({ "pin": pin }));
            if let Ok(select_res) = self.execute_json(select_req).await {
                // Store active profile token strictly in Rust memory - NEVER forward to webview
                if let Some(token) = select_res.get("profile_token").and_then(|v| v.as_str()) {
                    self.set_profile_token(Some(token.to_string())).await;
                }
            }
        }

        sanitize_tokens(&mut setup_res);
        Ok(setup_res)
    }

    pub async fn select_profile(&self, profile_id: &str, pin: Option<String>) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}/select", profile_id);
        let req = self.request(Method::POST, &path).await?
            .json(&json!({ "pin": pin }));

        let mut res = self.execute_json(req).await?;

        // Keep profile token strictly inside Rust memory
        if let Some(token) = res.get("profile_token").and_then(|v| v.as_str()) {
            self.set_profile_token(Some(token.to_string())).await;
        }

        // Sanitize response so tokens are NEVER returned across IPC
        sanitize_tokens(&mut res);
        Ok(res)
    }

    pub async fn update_profile(&self, profile_id: &str, name: Option<String>, avatar_seed: Option<String>, pin: Option<String>) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}", profile_id);
        let req = self.request(Method::PATCH, &path).await?
            .json(&json!({
                "name": name,
                "avatar_seed": avatar_seed,
                "pin": pin
            }));
        self.execute_json(req).await
    }

    pub async fn delete_profile(&self, profile_id: &str, pin: Option<String>) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}", profile_id);
        let mut req = self.request(Method::DELETE, &path).await?;
        if let Some(ref p) = pin {
            req = req.json(&json!({ "pin": p }));
        }
        self.execute_json(req).await
    }

    pub async fn set_pin(&self, profile_id: &str, pin: Option<String>, current_pin: Option<String>) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}/pin", profile_id);
        let req = self.request(Method::POST, &path).await?
            .json(&json!({
                "pin": pin,
                "current_pin": current_pin
            }));
        self.execute_json(req).await
    }

    pub async fn heartbeat_profile(&self, profile_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}/heartbeat", profile_id);
        let req = self.request(Method::POST, &path).await?;
        self.execute_json(req).await
    }

    pub async fn release_profile(&self, profile_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}/release", profile_id);
        let req = self.request(Method::POST, &path).await?;
        let res = self.execute_json(req).await?;
        self.set_profile_token(None).await;
        Ok(res)
    }

    // ── Profile Preferences ────────────────────────────────────────────────────

    pub async fn get_preferences(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/profile/preferences").await?;
        self.execute_json(req).await
    }

    pub async fn update_preferences(&self, payload: Value) -> Result<Value, String> {
        let req = self.request(Method::PATCH, "/api/v1/profile/preferences").await?
            .json(&payload);
        self.execute_json(req).await
    }

    // ── Streaming & Playback ───────────────────────────────────────────────────

    pub async fn resolve_streams(&self, media_type: &str, id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/streams/{}/{}", media_type, id);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_continue_watching(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/continue-watching").await?;
        self.execute_json(req).await
    }

    pub async fn save_continue_watching(&self, payload: Value) -> Result<Value, String> {
        let req = self.request(Method::PUT, "/api/v1/continue-watching").await?
            .json(&payload);
        self.execute_json(req).await
    }

    pub async fn delete_continue_watching(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/continue-watching/{}/{}", media_type, tmdb_id);
        let req = self.request(Method::DELETE, &path).await?;
        self.execute_json(req).await
    }

    // ── Addons ─────────────────────────────────────────────────────────────────

    pub async fn list_installed_addons(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/addons").await?;
        self.execute_json(req).await
    }

    pub async fn install_addon(&self, manifest_url: &str) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/addons/custom-install").await?
            .json(&json!({ "manifest_url": manifest_url, "force": false }));
        self.execute_json(req).await
    }

    pub async fn custom_install_addon(&self, manifest_url: &str, force: Option<bool>) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/addons/custom-install").await?
            .json(&json!({ "manifest_url": manifest_url, "force": force.unwrap_or(false) }));
        self.execute_json(req).await
    }

    // ── Library (Watchlist, Favorites, Watched) ────────────────────────────────

    pub async fn get_unified_library(&self, limit: Option<u32>, offset: Option<u32>) -> Result<Value, String> {
        let path = match (limit, offset) {
            (Some(l), Some(o)) => format!("/api/v1/library?limit={}&offset={}", l, o),
            (Some(l), None) => format!("/api/v1/library?limit={}", l),
            (None, Some(o)) => format!("/api/v1/library?offset={}", o),
            (None, None) => "/api/v1/library".to_string(),
        };
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_watchlist(&self, limit: Option<u32>, offset: Option<u32>) -> Result<Value, String> {
        let path = match (limit, offset) {
            (Some(l), Some(o)) => format!("/api/v1/library/watchlist?limit={}&offset={}", l, o),
            (Some(l), None) => format!("/api/v1/library/watchlist?limit={}", l),
            (None, Some(o)) => format!("/api/v1/library/watchlist?offset={}", o),
            (None, None) => "/api/v1/library/watchlist".to_string(),
        };
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn add_to_watchlist(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let id: u32 = tmdb_id.parse().unwrap_or(0);
        let req = self.request(Method::POST, "/api/v1/library/watchlist").await?
            .json(&json!({ "media_type": media_type, "tmdb_id": id }));
        self.execute_json(req).await
    }

    pub async fn remove_from_watchlist(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let id: u32 = tmdb_id.parse().unwrap_or(0);
        let req = self.request(Method::DELETE, "/api/v1/library/watchlist").await?
            .json(&json!({ "media_type": media_type, "tmdb_id": id }));
        self.execute_json(req).await
    }

    pub async fn check_watchlist(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/watchlist/check/{}/{}", media_type, tmdb_id);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_favorites(&self, limit: Option<u32>, offset: Option<u32>) -> Result<Value, String> {
        let path = match (limit, offset) {
            (Some(l), Some(o)) => format!("/api/v1/library/favorites?limit={}&offset={}", l, o),
            (Some(l), None) => format!("/api/v1/library/favorites?limit={}", l),
            (None, Some(o)) => format!("/api/v1/library/favorites?offset={}", o),
            (None, None) => "/api/v1/library/favorites".to_string(),
        };
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn add_to_favorites(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let id: u32 = tmdb_id.parse().unwrap_or(0);
        let req = self.request(Method::POST, "/api/v1/library/favorites").await?
            .json(&json!({ "media_type": media_type, "tmdb_id": id }));
        self.execute_json(req).await
    }

    pub async fn remove_from_favorites(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let id: u32 = tmdb_id.parse().unwrap_or(0);
        let req = self.request(Method::DELETE, "/api/v1/library/favorites").await?
            .json(&json!({ "media_type": media_type, "tmdb_id": id }));
        self.execute_json(req).await
    }

    pub async fn check_favorites(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/favorites/check/{}/{}", media_type, tmdb_id);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_library_ids(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/library/ids").await?;
        self.execute_json(req).await
    }

    pub async fn get_meta_status(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/meta_status/{}/{}", media_type, tmdb_id);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_batch_meta_status(&self, keys: Vec<String>) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/meta_status/batch").await?
            .json(&json!({ "keys": keys }));
        self.execute_json(req).await
    }

    pub async fn mutate_watched(&self, payload: Value) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/watched/mutate").await?
            .json(&payload);
        self.execute_json(req).await
    }

    pub async fn get_watched_history(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/watched").await?;
        self.execute_json(req).await
    }

    pub async fn mark_watched(&self, payload: Value) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/watched").await?
            .json(&payload);
        self.execute_json(req).await
    }

    pub async fn remove_watched(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/watched/{}/{}", media_type, tmdb_id);
        let req = self.request(Method::DELETE, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_library_status(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/library/status/{}/{}", media_type, tmdb_id);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }
}

/// Strips internal loopback URLs and ports from reqwest errors to prevent URL leakage
pub fn scrub_internal_url(msg: &str) -> String {
    let mut result = msg.to_string();
    while let Some(start) = result.find("for url (") {
        if let Some(end) = result[start..].find(')') {
            result = format!("{}{}", &result[..start], &result[start + end + 1..]);
        } else {
            break;
        }
    }
    for target in &["http://127.0.0.1", "http://localhost", "https://127.0.0.1", "https://localhost"] {
        while let Some(pos) = result.find(target) {
            let after = &result[pos..];
            let end = after.find(|c: char| c.is_whitespace() || c == ')' || c == '"' || c == '\'' || c == ']').unwrap_or(after.len());
            result.replace_range(pos..pos + end, "[core]");
        }
    }
    result.trim().to_string()
}

/// Recursively strips all sensitive tokens and credential material from a response before it is forwarded to frontend IPC
pub fn sanitize_tokens(val: &mut Value) {
    match val {
        Value::Object(map) => {
            map.retain(|k, _| {
                let lower = k.to_ascii_lowercase();
                !lower.contains("token")
                    && !lower.contains("hash")
                    && !lower.contains("secret")
                    && !lower.contains("password")
            });
            for (_, v) in map.iter_mut() {
                sanitize_tokens(v);
            }
        }
        Value::Array(arr) => {
            for v in arr.iter_mut() {
                sanitize_tokens(v);
            }
        }
        _ => {}
    }
}
