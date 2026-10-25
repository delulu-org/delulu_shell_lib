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
    pub mode: String,
    pub http_url: String,
    pub ws_url: String,
    pub already_running: bool,
}

/// Thread-safe holder for the active Core session details
#[derive(Clone, Default)]
pub struct RuntimeSessionStore {
    inner: Arc<RwLock<Option<CoreSession>>>,
}

impl RuntimeSessionStore {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn get(&self) -> Option<CoreSession> {
        self.inner.read().await.clone()
    }

    pub async fn set(&self, session: CoreSession) {
        let mut lock = self.inner.write().await;
        *lock = Some(session);
    }

    pub async fn clear(&self) {
        let mut lock = self.inner.write().await;
        *lock = None;
    }
}
