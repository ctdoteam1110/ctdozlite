//! Regression tests for Issue #479:
//! 1. Sidebar thread-list cache key must include active Chat Folder rules/IDs,
//!    unread state (when `only_unread`), and thread labels (when `labels` non-empty).
//! 2. Menu actions (`SetLabel`, `AssignFolder`, `ToggleUnread`) and folder modal edits
//!    must invalidate `thread_list_cache` immediately.
//! 3. `folder_unread_count` must short-circuit when `unread_counts` is empty and skip
//!    `thread_matches_folder` for read threads (`count == 0`) so large thread lists do
//!    not re-scan manual folder IDs on every frame.

#[test]
fn chat_folder_cache_fingerprint_tracks_active_folder_rules_unread_and_labels() {
    let ws = include_str!("../src/gui/workspace.rs");

    let fp_start = ws
        .find("let cache_key_fingerprint: u64 = {")
        .expect("cache_key_fingerprint block must exist");
    let fp_end = ws[fp_start..]
        .find("let pin_query_matched =")
        .expect("pin_query_matched follows cache_key_fingerprint");
    let fp_block = &ws[fp_start..fp_start + fp_end];

    assert!(
        fp_block.contains("active_f.thread_ids.hash(&mut h)")
            && fp_block.contains("active_f.only_unread.hash(&mut h)")
            && fp_block.contains("active_f.labels.hash(&mut h)")
            && fp_block.contains("self.unread_counts")
            && fp_block.contains("self.settings.thread_labels"),
        "cache_key_fingerprint must hash active folder thread_ids, rules, unread counts, and labels (#479)"
    );
}

#[test]
fn chat_folder_and_unread_context_actions_invalidate_thread_list_cache() {
    let ws = include_str!("../src/gui/workspace.rs");

    for (arm, next_arm) in [
        ("ThreadCtxAction::SetLabel(tid, lbl_opt) =>", "ThreadCtxAction::AssignFolder(tid, fname, add) =>"),
        ("ThreadCtxAction::AssignFolder(tid, fname, add) =>", "ThreadCtxAction::OpenFolderModal =>"),
        ("ThreadCtxAction::ToggleUnread(tid, is_group, unread) =>", "ThreadCtxAction::SetMute("),
    ] {
        let start = ws.find(arm).unwrap_or_else(|| panic!("{arm} must exist"));
        let end = ws[start..]
            .find(next_arm)
            .unwrap_or_else(|| panic!("{next_arm} follows {arm}"));
        let block = &ws[start..start + end];
        assert!(
            block.contains("self.thread_list_cache = None;"),
            "{arm} must invalidate thread_list_cache immediately (#479)"
        );
    }
}

#[test]
fn folder_unread_count_skips_read_threads_and_empty_unread_map() {
    let ws = include_str!("../src/gui/workspace.rs");

    let start = ws
        .find("pub(super) fn folder_unread_count(")
        .expect("folder_unread_count must exist");
    let end = ws[start..]
        .find("pub(super) fn folder_tab_chip(")
        .expect("folder_tab_chip follows folder_unread_count");
    let block = &ws[start..start + end];

    assert!(
        block.contains("if self.unread_counts.is_empty()"),
        "folder_unread_count must O(1) short-circuit when no unread messages exist (#479)"
    );
    let count_pos = block
        .find("if count == 0 || !self.thread_matches_folder(t, f)")
        .expect("folder_unread_count must check count == 0 before thread_matches_folder (#479)");
    assert!(count_pos > 0);
}
