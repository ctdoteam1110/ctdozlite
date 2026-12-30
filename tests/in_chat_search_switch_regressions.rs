//! Regression tests for Issue #485:
//! Switching away from a conversation with an active in-chat search must clear
//! `in_chat_search_open` / `in_chat_search_query` / `in_chat_search_focus_pending`
//! so the next conversation is not filtered by the previous thread's keyword,
//! while clicking a sidebar search match still opens the target thread with
//! the selected query.

#[test]
fn switch_thread_with_draft_resets_in_chat_search_on_thread_change() {
    let gui_src = include_str!("../src/gui.rs");

    let reset_start = gui_src
        .find("pub(super) fn reset_in_chat_search(&mut self) {")
        .expect("reset_in_chat_search helper must exist in src/gui.rs");
    let switch_start = gui_src
        .find("pub(super) fn switch_thread_with_draft(&mut self, new_index: usize) -> bool {")
        .expect("switch_thread_with_draft must exist in src/gui.rs");
    let compact_start = gui_src[switch_start..]
        .find("pub(crate) fn compact_session_memory(&mut self) {")
        .expect("compact_session_memory follows switch_thread_with_draft");

    let reset_body = &gui_src[reset_start..switch_start];
    assert!(reset_body.contains("self.in_chat_search_open = false;"));
    assert!(reset_body.contains("self.in_chat_search_query.clear();"));
    assert!(reset_body.contains("self.in_chat_search_focus_pending = false;"));

    let switch_body = &gui_src[switch_start..switch_start + compact_start];
    let early_same_thread = switch_body
        .find("if old_tid == new_tid {")
        .expect("same-thread early return must exist");
    let early_voice_guard = switch_body
        .find("VoiceThreadSwitch::Confirm")
        .expect("voice recording confirmation guard must exist");
    let reset_call = switch_body
        .find("self.reset_in_chat_search();")
        .expect("switch_thread_with_draft must call self.reset_in_chat_search()");

    assert!(
        reset_call > early_same_thread && reset_call > early_voice_guard,
        "reset_in_chat_search must run only after same-thread and voice-confirm guards"
    );
}

#[test]
fn sidebar_search_hit_applies_query_after_thread_switch() {
    let ws_src = include_str!("../src/gui/workspace.rs");
    let hit_start = ws_src
        .find("clicked_msg_hit.filter(|(idx, _, _)| self.switch_thread_with_draft(*idx))")
        .expect("sidebar search message hit handler must exist");
    let hit_block = &ws_src[hit_start..hit_start + 1400];
    assert!(
        hit_block.contains("self.in_chat_search_open = true;")
            && hit_block.contains("self.in_chat_search_focus_pending = true;")
            && hit_block.contains("self.in_chat_search_query = q_str;"),
        "sidebar search hit must open in-chat search with q_str AFTER switch_thread_with_draft"
    );
}

#[test]
fn deleting_or_leaving_active_thread_and_locking_reset_in_chat_search() {
    let gui_src = include_str!("../src/gui.rs");
    assert!(
        gui_src.contains("self.sticker_picker_last_rect = None;\n        self.reset_in_chat_search();")
            || gui_src.contains("self.sticker_picker_last_rect = None;\r\n        self.reset_in_chat_search();"),
        "locking the app must clear in-chat search query and focus flag via reset_in_chat_search"
    );

    let ws_src = include_str!("../src/gui/workspace.rs");
    let reset_count = ws_src.matches("if removed_open {\n                    self.reset_in_chat_search();\n                }").count()
        + ws_src.matches("if removed_open {\r\n                    self.reset_in_chat_search();\r\n                }").count();
    assert_eq!(
        reset_count, 2,
        "both DeleteThread and LeaveGroup active-thread removals must call reset_in_chat_search"
    );
}
