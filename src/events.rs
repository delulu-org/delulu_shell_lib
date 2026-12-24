// ============================================================================
// Delulu Shell Lib - Host-Agnostic Event & Stream Callback Abstractions
// ============================================================================

use std::sync::Arc;
use serde_json::Value;

/// Outbound event sink implemented by the active host (Tauri AppHandle, UniFFI callback, or no-op).
pub trait ShellEventSink: Send + Sync + 'static {
    fn emit(&self, event: &str, payload: Value);
}

/// No-op event sink for headless tests or callers that poll state directly.
pub struct NoopEventSink;

impl ShellEventSink for NoopEventSink {
    fn emit(&self, _event: &str, _payload: Value) {}
}

/// Streaming progress/item callback replacing framework-specific IPC channels.
pub type StreamCallback = Arc<dyn Fn(Value) + Send + Sync>;
