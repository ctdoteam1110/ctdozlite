//! Helpers for multi-message selection and `[Sender]: text` clipboard formatting.

use crate::chat::ChatMessage;
use std::collections::HashSet;

/// Returns a stable selection key for a message in the active thread.
pub fn message_selection_key(msg: &ChatMessage, fallback_idx: usize) -> String {
    let trimmed = msg.id.trim();
    if !trimmed.is_empty() {
        trimmed.to_string()
    } else {
        format!("idx:{fallback_idx}")
    }
}

fn is_usable_name(raw: &str) -> bool {
    let t = raw.trim();
    !t.is_empty() && t != "0" && !t.chars().all(|c| c.is_ascii_digit())
}

/// Resolves the display name placed inside `[Name]: ...` when copying messages.
pub fn resolve_copy_sender_name(
    msg: &ChatMessage,
    is_group: bool,
    self_display_name: &str,
    thread_name: &str,
    member_name: Option<&str>,
    self_fallback: &str,
    other_fallback: &str,
) -> String {
    if msg.is_outgoing {
        let me = self_display_name.trim();
        return if !me.is_empty() {
            me.to_string()
        } else {
            self_fallback.to_string()
        };
    }

    if is_group {
        if let Some(name) = member_name.map(str::trim).filter(|n| is_usable_name(n)) {
            return name.to_string();
        }
        let sender = msg.sender.trim();
        if is_usable_name(sender) {
            return sender.to_string();
        }
        return other_fallback.to_string();
    }

    let sender = msg.sender.trim();
    if is_usable_name(sender) && !matches!(sender, "Bạn" | "Tôi" | "You") {
        return sender.to_string();
    }
    let peer = thread_name.trim();
    if !peer.is_empty() {
        return peer.to_string();
    }
    other_fallback.to_string()
}

/// Normalizes a message body for multi-message copy, preserving internal newlines and indentation.
pub fn normalize_copy_body(raw: &str) -> Option<String> {
    if raw.trim() == crate::chat::VANISH_EXPIRED_TEXT {
        return None;
    }
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim_matches('\n').trim_end();
    if trimmed.trim().is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Formats `(sender, body)` pairs in display order as `[Sender]: body` joined by single newlines.
pub fn format_messages_for_copy<S1: AsRef<str>, S2: AsRef<str>>(items: &[(S1, S2)]) -> String {
    let mut blocks: Vec<String> = Vec::with_capacity(items.len());
    for (sender, body) in items {
        let Some(clean_body) = normalize_copy_body(body.as_ref()) else {
            continue;
        };
        let clean_sender = sender.as_ref().trim();
        blocks.push(format!("[{clean_sender}]: {clean_body}"));
    }
    blocks.join("\n")
}

/// Returns the inclusive slice of keys between `anchor` and `target` in display order.
pub fn select_key_range(ordered_keys: &[String], anchor: &str, target: &str) -> Vec<String> {
    let anchor_pos = ordered_keys.iter().position(|k| k == anchor);
    let target_pos = ordered_keys.iter().position(|k| k == target);
    match (anchor_pos, target_pos) {
        (Some(a), Some(t)) => {
            let (start, end) = if a <= t { (a, t) } else { (t, a) };
            ordered_keys[start..=end].to_vec()
        }
        (None, Some(t)) => vec![ordered_keys[t].clone()],
        _ => Vec::new(),
    }
}

/// Toggles a single message key or extends the selection range when Shift is held.
pub fn toggle_or_extend_selection(
    selected: &mut HashSet<String>,
    anchor: &mut Option<String>,
    ordered_keys: &[String],
    clicked_key: &str,
    shift_held: bool,
) {
    if shift_held {
        if let Some(ref a) = *anchor {
            for key in select_key_range(ordered_keys, a, clicked_key) {
                selected.insert(key);
            }
            return;
        }
    }
    if !selected.remove(clicked_key) {
        selected.insert(clicked_key.to_string());
    }
    *anchor = Some(clicked_key.to_string());
}

/// Replaces the active drag selection with `base_selected` plus the range `[drag_anchor..=current_key]`.
pub fn apply_drag_range_selection(
    selected: &mut HashSet<String>,
    base_selected: &HashSet<String>,
    ordered_keys: &[String],
    drag_anchor: &str,
    current_key: &str,
) {
    *selected = base_selected.clone();
    for key in select_key_range(ordered_keys, drag_anchor, current_key) {
        selected.insert(key);
    }
}
