//! Per-thread read-receipt (seen) viewer tracking and privacy-gated state application.

use crate::chat::{canonical_group_id, SeenEvent, Thread};
use crate::message_model::DeliveryState;
use std::collections::HashMap;

const SEEN_TIME_TOLERANCE_MS: i64 = 5_000;
const MILLIS_THRESHOLD: i64 = 1_000_000_000_000;

/// Returns whether seen status and viewer avatars should be displayed in the UI.
pub fn should_display_seen_ui(show_seen_status: bool, block_seen: bool) -> bool {
    show_seen_status && !block_seen
}

/// Normalizes a Unix timestamp in seconds or milliseconds to milliseconds.
pub fn normalize_seen_ts_ms(raw_ts: i64) -> i64 {
    if raw_ts <= 0 {
        0
    } else if raw_ts >= MILLIS_THRESHOLD {
        raw_ts
    } else {
        raw_ts.saturating_mul(1000)
    }
}

/// Tracks the latest known seen timestamp per viewer UID for each thread.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ThreadSeenTracker {
    by_thread: HashMap<String, HashMap<String, i64>>,
}

impl ThreadSeenTracker {
    /// Records one seen event for `thread_key`, keeping the latest timestamp per viewer.
    ///
    /// Returns `true` when a new viewer is inserted or an existing viewer's timestamp advances.
    pub fn record_event(
        &mut self,
        thread_key: &str,
        is_group: bool,
        ev: &SeenEvent,
        self_uid: &str,
        fallback_ts_ms: i64,
    ) -> bool {
        let viewer_uid = if !ev.uid.trim().is_empty() {
            ev.uid.trim()
        } else if !is_group {
            thread_key.trim()
        } else {
            return false;
        };
        if viewer_uid.is_empty()
            || viewer_uid == "0"
            || (!self_uid.is_empty() && viewer_uid == self_uid)
        {
            return false;
        }
        let ts_ms = {
            let normalized = normalize_seen_ts_ms(ev.seen_ts);
            if normalized > 0 {
                normalized
            } else {
                normalize_seen_ts_ms(fallback_ts_ms)
            }
        };
        let thread_map = self.by_thread.entry(thread_key.to_string()).or_default();
        match thread_map.get_mut(viewer_uid) {
            Some(existing) => {
                if ts_ms > *existing {
                    *existing = ts_ms;
                    true
                } else {
                    false
                }
            }
            None => {
                thread_map.insert(viewer_uid.to_string(), ts_ms);
                true
            }
        }
    }

    /// Returns `(uid, seen_ts_ms)` pairs of users who have seen a message at `msg_ts_ms`,
    /// sorted by `seen_ts_ms` descending and then `uid` ascending.
    pub fn viewers_for_message(&self, thread_key: &str, msg_ts_ms: i64) -> Vec<(String, i64)> {
        let Some(thread_map) = self.by_thread.get(thread_key) else {
            return Vec::new();
        };
        let msg_ts = normalize_seen_ts_ms(msg_ts_ms);
        let mut viewers: Vec<(String, i64)> = thread_map
            .iter()
            .filter(|(_, &seen_ts)| {
                seen_ts == 0 || seen_ts.saturating_add(SEEN_TIME_TOLERANCE_MS) >= msg_ts
            })
            .map(|(uid, &seen_ts)| (uid.clone(), seen_ts))
            .collect();
        viewers.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        viewers
    }

    /// Clears all tracked viewer state.
    pub fn clear(&mut self) {
        self.by_thread.clear();
    }
}

/// Applies incoming seen events to loaded threads and the per-thread viewer tracker.
///
/// When `show_seen_ui` is `false`, no thread or tracker state is mutated and `false` is returned.
pub fn apply_seen_events_to_threads(
    threads: &mut [Thread],
    tracker: &mut ThreadSeenTracker,
    events: &[SeenEvent],
    self_uid: &str,
    show_seen_ui: bool,
) -> bool {
    if !show_seen_ui {
        return false;
    }
    let mut changed = false;
    for ev in events {
        let Some(t) = threads
            .iter_mut()
            .find(|t| t.id == ev.thread_id || (t.is_group && canonical_group_id(&t.id) == ev.thread_id))
        else {
            continue;
        };
        let seen_ms = normalize_seen_ts_ms(ev.seen_ts);
        let mut latest_out_ts_ms = 0_i64;
        for m in t.messages.iter_mut().filter(|m| m.is_outgoing) {
            let msg_ms = normalize_seen_ts_ms(m.ts);
            if msg_ms > latest_out_ts_ms {
                latest_out_ts_ms = msg_ms;
            }
            if ev.seen_ts == 0 || msg_ms <= seen_ms.saturating_add(SEEN_TIME_TOLERANCE_MS) {
                if m.delivery != DeliveryState::Read {
                    m.delivery = DeliveryState::Read;
                    changed = true;
                }
            }
        }
        if tracker.record_event(&t.id, t.is_group, ev, self_uid, latest_out_ts_ms) {
            changed = true;
        }
    }
    changed
}
