//! Saving a message edit without changing the text must not send a duplicate message (#385).

use zalo_rust::gui::{edit_save_action, EditSaveAction};

const THREAD: &str = "thread-1";
const ORIGINAL: &str = "Hẹn lúc 9 giờ";

#[test]
fn saving_the_original_text_sends_nothing() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, THREAD, ORIGINAL),
        EditSaveAction::Unchanged
    );
}

#[test]
fn surrounding_whitespace_alone_is_not_an_edit() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, THREAD, "  Hẹn lúc 9 giờ\n"),
        EditSaveAction::Unchanged
    );
    assert_eq!(
        edit_save_action(THREAD, "Hẹn lúc 9 giờ \n", THREAD, ORIGINAL),
        EditSaveAction::Unchanged
    );
}

#[test]
fn empty_text_sends_nothing() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, THREAD, " \n"),
        EditSaveAction::Unchanged
    );
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, "thread-2", ""),
        EditSaveAction::Unchanged
    );
}

#[test]
fn changed_text_commits_the_edit() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, THREAD, "Hẹn lúc 10 giờ"),
        EditSaveAction::Commit
    );
}

#[test]
fn an_edit_from_another_thread_sends_a_new_message() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, "thread-2", ORIGINAL),
        EditSaveAction::SendNew
    );
}

#[test]
fn edit_mode_stashes_attachments_blocks_attachment_send_and_restores_draft_on_commit() {
    let gui_src = include_str!("../src/gui.rs");
    let ws_src = include_str!("../src/gui/workspace.rs");

    assert!(
        gui_src.contains("pub draft_attachments: Vec<attachments::PendingAttachment>"),
        "EditingMessage must stash pending_attachments while editing (#483)"
    );
    assert!(
        gui_src.contains("pub(super) fn restore_edit_draft(&mut self, em: EditingMessage)"),
        "ZaloGuiApp must expose restore_edit_draft to restore text + attachments (#483)"
    );
    assert!(
        ws_src.contains("std::mem::take(&mut self.pending_attachments)"),
        "BubbleAction::EditMessage must stash pending_attachments into EditingMessage (#483)"
    );
    assert!(
        ws_src.contains("&& self.editing_message.is_none()\n                                        && !self.pending_attachments.is_empty()")
            || ws_src.contains("&& self.editing_message.is_none()\r\n                                        && !self.pending_attachments.is_empty()"),
        "SendAttachments branch must be gated on editing_message.is_none() so Enter while editing never sends queued files (#483)"
    );
    let commit_idx = ws_src
        .find("if action == EditSaveAction::Commit {")
        .expect("EditSaveAction::Commit branch must exist");
    let send_new_offset = ws_src[commit_idx..]
        .find("} else if action == EditSaveAction::SendNew {")
        .expect("EditSaveAction::SendNew branch follows Commit");
    let commit_block = &ws_src[commit_idx..commit_idx + send_new_offset];
    assert!(
        commit_block.contains("self.restore_edit_draft(em);"),
        "Committing an edit must restore the stashed draft text and attachments (#483)"
    );
}
