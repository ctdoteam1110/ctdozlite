//! Regression tests for Issue #476:
//! Switching threads during the 5-second undo window of "Xóa chỉ ở phía tôi"
//! must keep the pending-deleted message hidden on local history reload, never
//! insert a duplicate bubble on Undo, and preserve a newer message's preview.

use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::gui::{apply_restore_pending_delete, strip_pending_deleted_from_thread};

fn msg(id: &str, text: &str, ts: i64) -> ChatMessage {
    ChatMessage {
        id: id.into(),
        text: text.into(),
        ts,
        ..Default::default()
    }
}

#[test]
fn local_history_reload_keeps_pending_deleted_message_hidden_and_undo_has_no_duplicate() {
    let deleted = msg("100009", "Tin cuối", 2000);
    let mut thread_a = Thread {
        id: "thread_a".into(),
        preview: "Tin đầu".into(),
        messages: vec![msg("100005", "Tin đầu", 1000), deleted.clone()],
        ..Default::default()
    };

    strip_pending_deleted_from_thread(&mut thread_a, "thread_a", &deleted, false);
    assert_eq!(
        thread_a.messages.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        vec!["100005"]
    );
    assert_eq!(thread_a.preview, "Tin đầu");

    apply_restore_pending_delete(&mut thread_a, deleted.clone(), 1, "Tin cuối".into(), false);
    assert_eq!(
        thread_a.messages.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        vec!["100005", "100009"]
    );
    assert_eq!(thread_a.preview, "Tin cuối");

    apply_restore_pending_delete(&mut thread_a, deleted, 1, "Tin cuối".into(), false);
    assert_eq!(
        thread_a.messages.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        vec!["100005", "100009"],
        "restoring when the ID is already present must not duplicate the bubble"
    );
}

#[test]
fn undo_preserves_newer_message_preview_when_new_msg_arrived_during_undo_window() {
    let deleted = msg("100009", "Tin bị xóa", 2000);
    let newer = msg("100012", "Tin mới đến", 3000);
    let mut thread_a = Thread {
        id: "thread_a".into(),
        preview: "Tin mới đến".into(),
        messages: vec![msg("100005", "Tin đầu", 1000), newer],
        ..Default::default()
    };

    apply_restore_pending_delete(&mut thread_a, deleted, 1, "Tin bị xóa".into(), false);
    assert_eq!(
        thread_a.messages.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        vec!["100005", "100009", "100012"]
    );
    assert_eq!(
        thread_a.preview, "Tin mới đến",
        "sidebar preview must remain the newest message, not revert to original_preview"
    );
}
