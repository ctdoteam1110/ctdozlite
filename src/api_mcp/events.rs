//! Bounded monotonic event ring buffer and async wakeup bus for MCP clients.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast;

use super::config::normalize_thread_key;

const MAX_EVENT_RING: usize = 1000;

/// Real-time event emitted by `ctdozlite` for MCP polling, long-polling, and SSE/stdio notifications.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpEvent {
    pub cursor: u64,
    pub ts: i64,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    pub data: Value,
}

/// Thread-safe event bus combining a bounded replay ring with broadcast wakeups.
pub struct McpEventBus {
    next_cursor: AtomicU64,
    ring: Mutex<VecDeque<McpEvent>>,
    tx: broadcast::Sender<McpEvent>,
}

impl Default for McpEventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl McpEventBus {
    /// Create an empty event bus starting at cursor `1`.
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            next_cursor: AtomicU64::new(1),
            ring: Mutex::new(VecDeque::with_capacity(MAX_EVENT_RING)),
            tx,
        }
    }

    /// Append a new event to the ring buffer and notify live subscribers.
    pub fn publish(&self, kind: &str, thread_id: Option<String>, data: Value) -> McpEvent {
        let cursor = self.next_cursor.fetch_add(1, Ordering::SeqCst);
        let ev = McpEvent {
            cursor,
            ts: crate::login::unix_now(),
            kind: kind.to_string(),
            thread_id,
            data,
        };
        if let Ok(mut guard) = self.ring.lock() {
            if guard.len() >= MAX_EVENT_RING {
                guard.pop_front();
            }
            guard.push_back(ev.clone());
        }
        let _ = self.tx.send(ev.clone());
        ev
    }

    /// Return the cursor of the most recently published event, or `0` if none yet.
    pub fn latest_cursor(&self) -> u64 {
        self.next_cursor.load(Ordering::SeqCst).saturating_sub(1)
    }

    /// Subscribe to newly published events.
    pub fn subscribe(&self) -> broadcast::Receiver<McpEvent> {
        self.tx.subscribe()
    }

    /// Query buffered events strictly newer than `since_cursor`.
    pub fn events_since(
        &self,
        since_cursor: u64,
        kinds: Option<&[String]>,
        thread_id: Option<&str>,
        limit: usize,
    ) -> Vec<McpEvent> {
        let clamped_limit = limit.clamp(1, 200);
        let target_tid = thread_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(normalize_thread_key);
        let Ok(guard) = self.ring.lock() else {
            return Vec::new();
        };
        guard
            .iter()
            .filter(|ev| ev.cursor > since_cursor)
            .filter(|ev| event_matches(ev, kinds, target_tid.as_deref()))
            .take(clamped_limit)
            .cloned()
            .collect()
    }

    /// Wait up to `timeout_ms` (clamped to 30 seconds) until at least one matching event newer
    /// than `since_cursor` is available, subscribing before inspecting the buffer to avoid missed wakeups.
    pub async fn wait_for_events(
        &self,
        since_cursor: u64,
        kinds: Option<&[String]>,
        thread_id: Option<&str>,
        limit: usize,
        timeout_ms: u64,
    ) -> Vec<McpEvent> {
        let mut rx = self.tx.subscribe();
        let immediate = self.events_since(since_cursor, kinds, thread_id, limit);
        if !immediate.is_empty() || timeout_ms == 0 {
            return immediate;
        }

        let target_tid = thread_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(normalize_thread_key);
        let deadline =
            tokio::time::Instant::now() + std::time::Duration::from_millis(timeout_ms.min(30_000));

        loop {
            let now = tokio::time::Instant::now();
            if now >= deadline {
                return self.events_since(since_cursor, kinds, thread_id, limit);
            }
            let remaining = deadline - now;
            match tokio::time::timeout(remaining, rx.recv()).await {
                Ok(Ok(ev)) => {
                    if ev.cursor > since_cursor && event_matches(&ev, kinds, target_tid.as_deref())
                    {
                        return self.events_since(since_cursor, kinds, thread_id, limit);
                    }
                }
                Ok(Err(broadcast::error::RecvError::Lagged(_))) => {
                    let hit = self.events_since(since_cursor, kinds, thread_id, limit);
                    if !hit.is_empty() {
                        return hit;
                    }
                }
                Ok(Err(broadcast::error::RecvError::Closed)) | Err(_) => {
                    return self.events_since(since_cursor, kinds, thread_id, limit);
                }
            }
        }
    }
}

fn event_matches(ev: &McpEvent, kinds: Option<&[String]>, target_tid_norm: Option<&str>) -> bool {
    if let Some(kind_list) = kinds {
        if !kind_list.is_empty()
            && !kind_list
                .iter()
                .any(|k| k.trim().eq_ignore_ascii_case(&ev.kind))
        {
            return false;
        }
    }
    if let Some(target_norm) = target_tid_norm {
        let Some(ref ev_tid) = ev.thread_id else {
            return false;
        };
        if normalize_thread_key(ev_tid) != target_norm && ev_tid.trim() != target_norm {
            return false;
        }
    }
    true
}
