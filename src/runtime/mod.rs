pub mod desktop;
pub mod mobile;

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;

pub const DEFAULT_CORE_PORT: u16 = 27650;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CoreSession {
    pub port: u16,
    pub token: Option<String>,
    pub api_version: String,
    pub mode: String,
    pub http_url: String,
    pub ws_url: String,
    pub already_running: bool,
}

/// Thread-safe holder for the active Core session details
#[derive(Clone)]
pub struct RuntimeSessionStore {
    inner: Arc<RwLock<Option<CoreSession>>>,
    notify: Arc<tokio::sync::Notify>,
}

impl Default for RuntimeSessionStore {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeSessionStore {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(None)),
            notify: Arc::new(tokio::sync::Notify::new()),
        }
    }

    pub async fn get(&self) -> Option<CoreSession> {
        self.inner.read().await.clone()
    }

    /// Retrieve session, or wait up to `timeout` duration for core to finish initializing
    pub async fn wait_session(&self, timeout: std::time::Duration) -> Option<CoreSession> {
        if let Some(session) = self.get().await {
            return Some(session);
        }

        let start = std::time::Instant::now();
        while start.elapsed() < timeout {
            tokio::select! {
                _ = self.notify.notified() => {
                    if let Some(session) = self.get().await {
                        return Some(session);
                    }
                }
                _ = tokio::time::sleep(std::time::Duration::from_millis(50)) => {
                    if let Some(session) = self.get().await {
                        return Some(session);
                    }
                }
            }
        }
        self.get().await
    }

    pub async fn set(&self, session: CoreSession) {
        let mut lock = self.inner.write().await;
        *lock = Some(session);
        self.notify.notify_waiters();
    }

    pub async fn clear(&self) {
        let mut lock = self.inner.write().await;
        *lock = None;
    }
}
