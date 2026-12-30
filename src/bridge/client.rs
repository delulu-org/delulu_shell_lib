//! High-level HTTP client bridge communicating with Delulu Core REST endpoints.
//!
//! Uses the dynamically discovered `CoreSession` (http_url + auth token)
//! and automatically attaches profile session tokens for profile-scoped routes.

use std::sync::Arc;
use futures_util::{SinkExt, StreamExt};
use reqwest::{Client, Method, RequestBuilder};
use serde_json::{json, Value};
use tokio::sync::{Mutex, RwLock};
use crate::events::StreamCallback;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{header, HeaderName, HeaderValue};
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::runtime::{CoreSession, RuntimeSessionStore};

#[derive(Clone)]
pub struct CoreBridge {
    session_store: RuntimeSessionStore,
    http_client: Client,
    active_profile_token: Arc<RwLock<Option<String>>>,
    torrent_stats_task: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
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
            torrent_stats_task: Arc::new(Mutex::new(None)),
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

    fn map_send_error(e: reqwest::Error) -> String {
        if e.is_connect() {
            "Failed to communicate with Delulu Core: connection refused or core process is not running".to_string()
        } else if e.is_timeout() {
            "Request to Delulu Core timed out".to_string()
        } else {
            format!("Failed to send request to core: {}", scrub_internal_url(&e.to_string()))
        }
    }

    async fn extract_core_error(&self, resp: reqwest::Response) -> String {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if let Ok(body) = serde_json::from_str::<Value>(&text) {
            let (code, msg) = if let Some(err_obj) = body.get("error").and_then(|v| v.as_object()) {
                (
                    err_obj.get("code").and_then(|v| v.as_str()).unwrap_or(""),
                    err_obj.get("message").and_then(|v| v.as_str()).unwrap_or(""),
                )
            } else if let Some(err_str) = body.get("error").and_then(|v| v.as_str()) {
                (
                    body.get("code").and_then(|v| v.as_str()).unwrap_or(""),
                    err_str,
                )
            } else if let Some(msg_str) = body.get("message").and_then(|v| v.as_str()) {
                (
                    body.get("code").and_then(|v| v.as_str()).unwrap_or(""),
                    msg_str,
                )
            } else {
                ("", "")
            };

            if code == "invalid_profile_session" || code == "no_profile_session" {
                self.set_profile_token(None).await;
                if !msg.is_empty() {
                    return format!("{code}: {msg}");
                }
            }
            if !code.is_empty() || !msg.is_empty() {
                eprintln!("[shell:bridge] Core error HTTP {} (code={}): {}", status, code, msg);
            }
            if !msg.is_empty() {
                return msg.to_string();
            }
            if !code.is_empty() {
                return code.to_string();
            }
        }
        format!("Request failed with HTTP status {}", status)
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
        .map_err(Self::map_send_error)?;

        if !resp.status().is_success() {
            return Err(self.extract_core_error(resp).await);
        }

        resp.json()
            .await
            .map_err(|e| format!("Failed to parse JSON response from core: {}", scrub_internal_url(&e.to_string())))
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

    // ── Device-Local Engine Settings (/api/v1/engine/settings) ────────────────

    pub async fn get_engine_settings(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/engine/settings").await?;
        self.execute_json(req).await
    }

    pub async fn update_engine_settings(&self, payload: Value) -> Result<Value, String> {
        let req = self.request(Method::PATCH, "/api/v1/engine/settings").await?
            .json(&payload);
        self.execute_json(req).await
    }

    pub async fn clear_engine_cache(&self) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/engine/cache/clear").await?;
        self.execute_json(req).await
    }

    // ── Live Torrent Telemetry WebSocket (/api/v1/ws) ─────────────────────────

    pub async fn unsubscribe_torrent_stats(&self) {
        if let Some(handle) = self.torrent_stats_task.lock().await.take() {
            handle.abort();
        }
    }

    pub async fn subscribe_torrent_stats(
        &self,
        info_hash: &str,
        on_event: StreamCallback,
    ) -> Result<(), String> {
        let clean_hash = info_hash.trim().to_ascii_lowercase();
        if clean_hash.len() != 40 || !clean_hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("Invalid torrent info_hash for stats subscription".to_string());
        }

        // Single-flight: tear down any prior subscription before opening a fresh one.
        self.unsubscribe_torrent_stats().await;

        let session = self.get_session().await?;
        let profile_token = self.get_profile_token().await
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| "Missing active profile session for WebSocket telemetry".to_string())?;

        let mut ws_req = session
            .ws_url
            .as_str()
            .into_client_request()
            .map_err(|e| format!("Invalid WebSocket URL: {e}"))?;

        if let Some(ref bearer) = session.token {
            let val = HeaderValue::from_str(&format!("Bearer {}", bearer))
                .map_err(|e| format!("Invalid bearer header: {e}"))?;
            ws_req.headers_mut().insert(header::AUTHORIZATION, val);
        }
        let p_val = HeaderValue::from_str(&profile_token)
            .map_err(|e| format!("Invalid profile token header: {e}"))?;
        ws_req
            .headers_mut()
            .insert(HeaderName::from_static("x-profile-token"), p_val);

        let (mut ws_stream, _) = tokio_tungstenite::connect_async(ws_req)
            .await
            .map_err(|e| format!("Failed to connect torrent telemetry WebSocket: {}", scrub_internal_url(&e.to_string())))?;

        let sub_msg = json!({
            "type": "subscribe",
            "topic": format!("torrent:{}", clean_hash)
        })
        .to_string();
        ws_stream
            .send(WsMessage::Text(sub_msg.into()))
            .await
            .map_err(|e| format!("Failed to subscribe to torrent stats: {e}"))?;

        let handle = tokio::spawn(async move {
            let mut ping_interval = tokio::time::interval(std::time::Duration::from_secs(25));
            ping_interval.tick().await;
            loop {
                tokio::select! {
                    _ = ping_interval.tick() => {
                        let ping = json!({ "type": "ping" }).to_string();
                        if ws_stream.send(WsMessage::Text(ping.into())).await.is_err() {
                            break;
                        }
                    }
                    frame = ws_stream.next() => {
                        match frame {
                            Some(Ok(WsMessage::Text(text))) => {
                                if let Ok(val) = serde_json::from_str::<Value>(&text) {
                                    if val.get("type").and_then(|v| v.as_str()) == Some("torrent_stats") {
                                        if let Some(data) = val.get("data") {
                                            on_event(data.clone());
                                        }
                                    }
                                }
                            }
                            Some(Ok(WsMessage::Close(_))) | Some(Err(_)) | None => break,
                            _ => {}
                        }
                    }
                }
            }
        });

        *self.torrent_stats_task.lock().await = Some(handle);
        Ok(())
    }

    // ── Streaming & Playback ───────────────────────────────────────────────────

    pub async fn resolve_streams(
        &self,
        media_type: &str,
        id: &str,
        season: Option<u32>,
        episode: Option<u32>,
        on_event: Option<StreamCallback>,
    ) -> Result<Value, String> {
        let (tmdb_id, s, e) = parse_stream_query(id, season, episode);

        let mut path = format!("/api/v1/streams/{}/{}", media_type, tmdb_id);
        if let (Some(s_num), Some(e_num)) = (s, e) {
            path.push_str(&format!("?s={}&e={}", s_num, e_num));
        } else if let Some(s_num) = s {
            path.push_str(&format!("?s={}", s_num));
        }

        let req = self.request(Method::GET, &path).await?;
        let resp = req.send().await.map_err(Self::map_send_error)?;

        if !resp.status().is_success() {
            return Err(self.extract_core_error(resp).await);
        }

        let mut streams = Vec::new();
        let mut degraded = false;
        let mut sse_error: Option<String> = None;
        let mut buffer = String::new();
        let mut resp = resp;

        while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
            let chunk_str = String::from_utf8_lossy(&chunk);
            buffer.push_str(&chunk_str.replace("\r\n", "\n"));

            while let Some(pos) = buffer.find("\n\n") {
                let event_block = buffer[..pos].to_string();
                buffer.drain(..pos + 2);

                let mut event_type = String::new();
                let mut data_str = String::new();

                for line in event_block.lines() {
                    let line = line.trim();
                    if let Some(ev) = line.strip_prefix("event:") {
                        event_type = ev.trim().to_string();
                    } else if let Some(d) = line.strip_prefix("data:") {
                        data_str = d.trim().to_string();
                    }
                }

                if !data_str.is_empty() {
                    if event_type == "stream" || event_type.is_empty() {
                        if let Ok(mut stream_val) = serde_json::from_str::<Value>(&data_str) {
                            if stream_val.get("name").is_none() {
                                if let Some(addon) = stream_val.get("addon_name").cloned() {
                                    stream_val["name"] = addon;
                                }
                            }
                            if stream_val.get("url").is_none() {
                                if let Some(purl) = stream_val.get("playback_url").cloned() {
                                    stream_val["url"] = purl;
                                }
                            }

                            if let Some(ref ch) = on_event {
                                ch(json!({
                                    "event": "stream",
                                    "data": stream_val.clone()
                                }));
                            }

                            streams.push(stream_val);
                        }
                    } else if event_type == "done" {
                        let done_val = serde_json::from_str::<Value>(&data_str)
                            .unwrap_or_else(|_| json!({ "status": "completed" }));
                        if done_val.get("degraded").and_then(|v| v.as_bool()) == Some(true) {
                            degraded = true;
                        }
                        if let Some(ref ch) = on_event {
                            ch(json!({
                                "event": "done",
                                "data": done_val
                            }));
                        }
                    } else if event_type == "error" {
                        let err_val = serde_json::from_str::<Value>(&data_str)
                            .unwrap_or_else(|_| json!({ "error": data_str }));
                        if let Some(msg) = err_val.get("error").and_then(|v| v.as_str()) {
                            sse_error = Some(msg.to_string());
                        }
                        if let Some(ref ch) = on_event {
                            ch(json!({
                                "event": "error",
                                "data": err_val
                            }));
                        }
                    }
                }
            }
        }

        // Process any remaining tail in buffer
        if !buffer.trim().is_empty() {
            let mut event_type = String::new();
            let mut data_str = String::new();
            for line in buffer.lines() {
                let line = line.trim();
                if let Some(ev) = line.strip_prefix("event:") {
                    event_type = ev.trim().to_string();
                } else if let Some(d) = line.strip_prefix("data:") {
                    data_str = d.trim().to_string();
                }
            }
            if !data_str.is_empty() && (event_type == "stream" || event_type.is_empty()) {
                if let Ok(mut stream_val) = serde_json::from_str::<Value>(&data_str) {
                    if stream_val.get("name").is_none() {
                        if let Some(addon) = stream_val.get("addon_name").cloned() {
                            stream_val["name"] = addon;
                        }
                    }
                    if stream_val.get("url").is_none() {
                        if let Some(purl) = stream_val.get("playback_url").cloned() {
                            stream_val["url"] = purl;
                        }
                    }
                    if let Some(ref ch) = on_event {
                        ch(json!({
                            "event": "stream",
                            "data": stream_val.clone()
                        }));
                    }
                    streams.push(stream_val);
                }
            } else if !data_str.is_empty() && event_type == "done" {
                let done_val = serde_json::from_str::<Value>(&data_str)
                    .unwrap_or_else(|_| json!({ "status": "completed" }));
                if done_val.get("degraded").and_then(|v| v.as_bool()) == Some(true) {
                    degraded = true;
                }
            }
        }

        let ok = sse_error.is_none() && !(streams.is_empty() && degraded);
        Ok(json!({
            "ok": ok,
            "streams": streams,
            "degraded": degraded,
            "error": sse_error,
        }))
    }

    pub async fn resolve_subtitles(
        &self,
        media_type: &str,
        id: &str,
        season: Option<u32>,
        episode: Option<u32>,
        on_event: Option<StreamCallback>,
    ) -> Result<Value, String> {
        let (tmdb_id, s, e) = parse_stream_query(id, season, episode);

        let mut path = format!("/api/v1/subtitles/{}/{}", media_type, tmdb_id);
        if media_type != "movie" {
            if let (Some(s_num), Some(e_num)) = (s, e) {
                path.push_str(&format!("?s={}&e={}", s_num, e_num));
            } else if let Some(s_num) = s {
                path.push_str(&format!("?s={}", s_num));
            }
        }

        let req = self.request(Method::GET, &path).await?;
        let resp = req.send().await.map_err(Self::map_send_error)?;

        if !resp.status().is_success() {
            return Err(self.extract_core_error(resp).await);
        }

        let mut subtitles = Vec::new();
        let mut buffer = String::new();
        let mut resp = resp;

        while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
            let chunk_str = String::from_utf8_lossy(&chunk);
            buffer.push_str(&chunk_str.replace("\r\n", "\n"));

            while let Some(pos) = buffer.find("\n\n") {
                let event_block = buffer[..pos].to_string();
                buffer.drain(..pos + 2);

                let mut event_type = String::new();
                let mut data_str = String::new();

                for line in event_block.lines() {
                    let line = line.trim();
                    if let Some(ev) = line.strip_prefix("event:") {
                        event_type = ev.trim().to_string();
                    } else if let Some(d) = line.strip_prefix("data:") {
                        data_str = d.trim().to_string();
                    }
                }

                if !data_str.is_empty() {
                    if event_type == "subtitle" || event_type.is_empty() {
                        if let Ok(sub_val) = serde_json::from_str::<Value>(&data_str) {
                            if let Some(ref ch) = on_event {
                                ch(json!({
                                    "event": "subtitle",
                                    "data": sub_val.clone()
                                }));
                            }
                            subtitles.push(sub_val);
                        }
                    } else if event_type == "done" {
                        if let Some(ref ch) = on_event {
                            let done_val = serde_json::from_str::<Value>(&data_str)
                                .unwrap_or_else(|_| json!({ "status": "completed" }));
                            ch(json!({
                                "event": "done",
                                "data": done_val
                            }));
                        }
                    } else if event_type == "error" {
                        if let Some(ref ch) = on_event {
                            let err_val = serde_json::from_str::<Value>(&data_str)
                                .unwrap_or_else(|_| json!({ "error": data_str }));
                            ch(json!({
                                "event": "error",
                                "data": err_val
                            }));
                        }
                    }
                }
            }
        }

        if !buffer.trim().is_empty() {
            let mut event_type = String::new();
            let mut data_str = String::new();
            for line in buffer.lines() {
                let line = line.trim();
                if let Some(ev) = line.strip_prefix("event:") {
                    event_type = ev.trim().to_string();
                } else if let Some(d) = line.strip_prefix("data:") {
                    data_str = d.trim().to_string();
                }
            }
            if !data_str.is_empty() && (event_type == "subtitle" || event_type.is_empty()) {
                if let Ok(sub_val) = serde_json::from_str::<Value>(&data_str) {
                    if let Some(ref ch) = on_event {
                        ch(json!({
                            "event": "subtitle",
                            "data": sub_val.clone()
                        }));
                    }
                    subtitles.push(sub_val);
                }
            }
        }

        Ok(json!({
            "ok": true,
            "subtitles": subtitles
        }))
    }

    pub async fn get_continue_watching(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/continue-watching").await?;
        let val = self.execute_json(req).await?;
        if let Some(items) = val.get("items").cloned() {
            Ok(items)
        } else {
            Ok(val)
        }
    }

    pub async fn get_continue_watching_item(
        &self,
        media_type: &str,
        tmdb_id: &str,
        season: Option<i32>,
        episode: Option<i32>,
    ) -> Result<Option<Value>, String> {
        let mut path = format!("/api/v1/continue-watching/{}/{}", media_type, tmdb_id);
        if let (Some(s), Some(e)) = (season, episode) {
            path = format!("{}?s={}&e={}", path, s, e);
        }
        let req = self.request(Method::GET, &path).await?;
        let resp = req.send().await.map_err(Self::map_send_error)?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(self.extract_core_error(resp).await);
        }
        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse JSON response from core: {}", scrub_internal_url(&e.to_string())))?;
        Ok(val.get("item").cloned())
    }

    pub async fn save_continue_watching(&self, payload: Value) -> Result<Value, String> {
        let req = self.request(Method::PUT, "/api/v1/continue-watching").await?
            .json(&payload);
        self.execute_json(req).await
    }

    pub async fn delete_continue_watching(
        &self,
        media_type: &str,
        tmdb_id: &str,
        season: Option<i32>,
        episode: Option<i32>,
    ) -> Result<Value, String> {
        let mut path = format!("/api/v1/continue-watching/{}/{}", media_type, tmdb_id);
        if let (Some(s), Some(e)) = (season, episode) {
            path = format!("{}?s={}&e={}", path, s, e);
        }
        let req = self.request(Method::DELETE, &path).await?;
        self.execute_json(req).await
    }

    // ── Catalog (/api/v1/catalog) ─────────────────────────────────────────────

    fn build_addon_query_path(
        base: &str,
        addon_type: Option<&str>,
        q: Option<&str>,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> String {
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        if let Some(t) = addon_type.filter(|s| !s.trim().is_empty()) {
            ser.append_pair("type", t.trim());
        }
        if let Some(query) = q.map(str::trim).filter(|s| !s.is_empty()) {
            ser.append_pair("q", query);
        }
        if let Some(l) = limit {
            ser.append_pair("limit", &l.to_string());
        }
        if let Some(o) = offset {
            ser.append_pair("offset", &o.to_string());
        }
        let qs = ser.finish();
        if qs.is_empty() {
            base.to_string()
        } else {
            format!("{base}?{qs}")
        }
    }

    pub async fn get_catalog(
        &self,
        addon_type: Option<&str>,
        q: Option<&str>,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<Value, String> {
        let path = Self::build_addon_query_path("/api/v1/catalog", addon_type, q, limit, offset);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn refresh_catalog(&self) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/catalog/refresh").await?;
        self.execute_json(req).await
    }

    pub async fn list_catalog_sources(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/catalog/sources").await?;
        self.execute_json(req).await
    }

    pub async fn add_catalog_source(&self, url: &str) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/catalog/sources").await?
            .json(&json!({ "url": url }));
        self.execute_json(req).await
    }

    pub async fn remove_catalog_source(&self, url: &str) -> Result<Value, String> {
        let req = self.request(Method::DELETE, "/api/v1/catalog/sources").await?
            .json(&json!({ "url": url }));
        self.execute_json(req).await
    }

    // ── Addons (/api/v1/addons) ────────────────────────────────────────────────

    pub async fn list_installed_addons(
        &self,
        addon_type: Option<&str>,
        q: Option<&str>,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<Value, String> {
        let path = Self::build_addon_query_path("/api/v1/addons", addon_type, q, limit, offset);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn install_addon(&self, addon_type: &str, addon_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/{}", addon_type);
        let req = self.request(Method::POST, &path).await?
            .json(&json!({ "addon_id": addon_id }));
        self.execute_json(req).await
    }

    pub async fn custom_install_addon(&self, manifest_url: &str, force: Option<bool>) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/addons/custom-install").await?
            .json(&json!({ "manifest_url": manifest_url, "force": force.unwrap_or(false) }));
        self.execute_json(req).await
    }

    pub async fn update_addon_state_by_uid(&self, uid: &str, is_enabled: bool) -> Result<Value, String> {
        let path = format!("/api/v1/addons/item/{}", uid);
        let req = self.request(Method::PATCH, &path).await?
            .json(&json!({ "is_enabled": is_enabled }));
        self.execute_json(req).await
    }

    pub async fn uninstall_addon_by_uid(&self, uid: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/item/{}", uid);
        let req = self.request(Method::DELETE, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_addon_health_by_uid(&self, uid: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/item/{}/health", uid);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn set_addon_api_key_by_uid(&self, uid: &str, api_key: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/item/{}/api-key", uid);
        let req = self.request(Method::PUT, &path).await?
            .json(&json!({ "api_key": api_key }));
        self.execute_json(req).await
    }

    pub async fn delete_addon_api_key_by_uid(&self, uid: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/item/{}/api-key", uid);
        let req = self.request(Method::DELETE, &path).await?;
        self.execute_json(req).await
    }

    pub async fn verify_addon_api_key_by_uid(&self, uid: &str, api_key: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/item/{}/api-key/verify", uid);
        let req = self.request(Method::POST, &path).await?
            .json(&json!({ "api_key": api_key }));
        self.execute_json(req).await
    }

    pub async fn check_addon_updates(&self) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/addons/check-updates").await?;
        self.execute_json(req).await
    }

    pub async fn check_addon_update_by_uid(&self, uid: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/item/{}/check-update", uid);
        let req = self.request(Method::POST, &path).await?;
        self.execute_json(req).await
    }

    pub async fn update_addon_by_uid(&self, uid: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/item/{}/update", uid);
        let req = self.request(Method::POST, &path).await?;
        self.execute_json(req).await
    }

    pub async fn update_addon_state(&self, addon_type: &str, addon_id: &str, is_enabled: bool) -> Result<Value, String> {
        let path = format!("/api/v1/addons/{}/{}", addon_type, addon_id);
        let req = self.request(Method::PATCH, &path).await?
            .json(&json!({ "is_enabled": is_enabled }));
        self.execute_json(req).await
    }

    pub async fn uninstall_addon(&self, addon_type: &str, addon_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/{}/{}", addon_type, addon_id);
        let req = self.request(Method::DELETE, &path).await?;
        self.execute_json(req).await
    }

    pub async fn get_health(&self) -> Result<Value, String> {
        let req = self.request(Method::GET, "/api/v1/health").await?;
        self.execute_json(req).await
    }

    pub async fn get_addon_health(&self, addon_type: &str, addon_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/{}/{}/health", addon_type, addon_id);
        let req = self.request(Method::GET, &path).await?;
        self.execute_json(req).await
    }

    pub async fn set_addon_api_key(&self, addon_type: &str, addon_id: &str, api_key: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/{}/{}/api-key", addon_type, addon_id);
        let req = self.request(Method::PUT, &path).await?
            .json(&json!({ "api_key": api_key }));
        self.execute_json(req).await
    }

    pub async fn delete_addon_api_key(&self, addon_type: &str, addon_id: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/{}/{}/api-key", addon_type, addon_id);
        let req = self.request(Method::DELETE, &path).await?;
        self.execute_json(req).await
    }

    pub async fn verify_addon_api_key(&self, addon_type: &str, addon_id: &str, api_key: &str) -> Result<Value, String> {
        let path = format!("/api/v1/addons/{}/{}/api-key/verify", addon_type, addon_id);
        let req = self.request(Method::POST, &path).await?
            .json(&json!({ "api_key": api_key }));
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

    pub async fn get_meta_ratings(&self, items: Vec<Value>) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/meta/ratings").await?
            .json(&json!({ "items": items }));
        self.execute_json(req).await
    }

    pub async fn resolve_trailers(&self, video_ids: Vec<String>) -> Result<Value, String> {
        let req = self.request(Method::POST, "/api/v1/trailer/resolve").await?
            .json(&json!({ "video_ids": video_ids }));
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
        let req = self.request(Method::GET, "/api/v1/watched?limit=200").await?;
        self.execute_json(req).await
    }

    pub async fn dismiss_up_next(&self, media_type: &str, tmdb_id: &str) -> Result<Value, String> {
        let id: u32 = tmdb_id.parse().unwrap_or(0);
        let req = self.request(Method::POST, "/api/v1/watched/dismiss-up-next").await?
            .json(&json!({ "media_type": media_type, "tmdb_id": id }));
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

fn parse_stream_query(id: &str, season: Option<u32>, episode: Option<u32>) -> (u32, Option<u32>, Option<u32>) {
    let parts: Vec<&str> = id.split(':').collect();
    if parts.len() == 3 {
        let tmdb_id = parts[0].parse::<u32>().unwrap_or(0);
        let s = parts[1].parse::<u32>().ok().or(season);
        let e = parts[2].parse::<u32>().ok().or(episode);
        (tmdb_id, s, e)
    } else {
        let tmdb_id = id.parse::<u32>().unwrap_or(0);
        (tmdb_id, season, episode)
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
