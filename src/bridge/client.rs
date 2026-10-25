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
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap_or_default();

        Self {
            session_store,
            http_client,
            active_profile_token: Arc::new(RwLock::new(None)),
        }
    }

    /// Retrieve active core session
    pub async fn get_session(&self) -> Result<CoreSession, String> {
        self.session_store
            .get()
            .await
            .ok_or_else(|| "Delulu Core is not ready or still initializing".to_string())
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
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Failed to send request to core: {}", e))?;

        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse JSON response from core: {}", e))?;

        if !status.is_success() {
            let error_msg = body.get("error")
                .or_else(|| body.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| "Unknown error");
            let code = body.get("code").and_then(|v| v.as_str()).unwrap_or("");
            return Err(format!("Core error [{status} {code}]: {error_msg}"));
        }

        Ok(body)
    }

    // ── Device Identity ────────────────────────────────────────────────────────

    pub async fn get_device_identity(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/auth/device").await?;
        self.execute_json(req).await
    }

    pub async fn update_device_label(&self, label: &str) -> Result<Value, String> {
        let req = self.request(Method::PATCH, "/api/v1/auth/device").await?
            .json(&json!({ "device_label": label }));
        self.execute_json(req).await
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
        self.execute_json(req).await
    }

    pub async fn cloud_login(&self, email: &str, password: &str) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/auth/cloud/login").await?
            .json(&json!({ "email": email, "password": password }));
        self.execute_json(req).await
    }

    pub async fn cloud_oauth_url(&self, provider: &str) -> Result<Value, String> {
        let path = format!("/api/v1/auth/cloud/oauth/{}", provider);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn cloud_callback(&self, raw_url: Option<String>, code: Option<String>, state: Option<String>) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/auth/cloud/callback").await?
            .json(&json!({ "url": raw_url, "code": code, "state": state }));
        self.execute_json(req).await
    }

    pub async fn switch_account(&self, account_id: &str) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/auth/switch").await?
            .json(&json!({ "account_id": account_id }));
        let res = self.execute_json(req).await?;
        // Clear active profile token on account switch
        self.set_profile_token(None).await;
        Ok(res)
    }

    pub async fn list_accounts(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/auth/accounts").await?;
        self.execute_json(req).await
    }

    pub async fn delete_account(&self) -> Result<Value, String> {
        let req = self.request(Method::DELETE, "/api/v1/account").await?;
        let res = self.execute_json(req).await?;
        self.set_profile_token(None).await;
        Ok(res)
    }

    pub async fn logout_account(&self) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/account/logout").await?;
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
        let req = self.request(Method::POST, "/api/v1/profiles/setup").await?
            .json(&json!({
                "name": name,
                "avatar_seed": avatar_seed,
                "pin": pin
            }));
        let res = self.execute_json(req).await?;

        if let Some(token) = res.get("profile_token").and_then(|v| v.as_str()) {
            self.set_profile_token(Some(token.to_string())).await;
        }

        Ok(res)
    }

    pub async fn select_profile(&self, profile_id: &str, pin: Option<String>) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}/select", profile_id);
        let req = self.request(Method::POST, &path).await?
            .json(&json!({ "pin": pin }));

        let res = self.execute_json(req).await?;

        if let Some(token) = res.get("profile_token").and_then(|v| v.as_str()) {
            self.set_profile_token(Some(token.to_string())).await;
        }

        Ok(res)
    }

    pub async fn update_profile(&self, profile_id: &str, name: Option<String>, avatar_seed: Option<String>) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}", profile_id);
        let req = self.request(Method::PATCH, &path).await?
            .json(&json!({
                "name": name,
                "avatar_seed": avatar_seed
            }));
        self.execute_json(req).await
    }

    pub async fn delete_profile(&self, profile_id: &str, pin: Option<String>) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}", profile_id);
        let req = self.request(Method::DELETE, &path).await?
            .json(&json!({ "pin": pin }));
        self.execute_json(req).await
    }

    pub async fn set_pin(&self, profile_id: &str, pin: Option<String>) -> Result<Value, String> {
        let path = format!("/api/v1/profiles/{}/pin", profile_id);
        let req = self.request(Method::PUT, &path).await?
            .json(&json!({ "pin": pin }));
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

    // ── Streaming & Playback ───────────────────────────────────────────────────

    pub async fn resolve_streams(&self, media_type: &str, id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/streams/{}/{}", media_type, id);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_continue_watching(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/playback/continue").await?;
        self.execute_json(req).await
    }

    pub async fn save_continue_watching(&self, payload: Value) -> Result<Value, String> {
        let req = self.request(Method::PUT, "/api/v1/playback/continue").await?
            .json(&payload);
        self.execute_json(req).await
    }

    // ── Addons ─────────────────────────────────────────────────────────────────

    pub async fn list_installed_addons(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/addons/installed").await?;
        self.execute_json(req).await
    }

    pub async fn install_addon(&self, manifest_url: &str) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/addons/install").await?
            .json(&json!({ "manifest_url": manifest_url }));
        self.execute_json(req).await
    }
}
