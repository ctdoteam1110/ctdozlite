//! Draft reply restore after the in-memory thread window drops older messages.

use zalo_rust::chat::ChatMessage;
use zalo_rust::gui::draft_reply_from_window;

fn msg(id: &str) -> ChatMessage {
    ChatMessage {
        id: id.into(),
        text: id.into(),
        ..Default::default()
    }
}

#[test]
fn draft_reply_survives_when_compaction_drops_the_quoted_message() {
    let kept = vec![msg("recent")];
    let saved = msg("old-quote");
    let restored = draft_reply_from_window(&kept, "old-quote", Some(&saved))
        .expect("saved quote restores the reply");
    assert_eq!(restored.id, "old-quote");
}

#[test]
fn draft_reply_prefers_the_live_message_over_the_saved_quote() {
    let live = msg("old-quote");
    let mut saved = msg("old-quote");
    saved.text = "stale".into();
    let restored = draft_reply_from_window(&[live], "old-quote", Some(&saved))
        .expect("live message wins");
    assert_eq!(restored.text, "old-quote");
}

#[test]
fn draft_reply_stays_missing_when_neither_window_nor_saved_quote_matches() {
    let saved = msg("other");
    assert!(draft_reply_from_window(&[msg("recent")], "gone", Some(&saved)).is_none());
}
