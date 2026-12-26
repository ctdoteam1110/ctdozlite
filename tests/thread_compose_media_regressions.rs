//! Switching conversations must not send another chat's pending image or voice note.

use std::collections::HashMap;

use zalo_rust::gui::{
    attachment_batch_targets_open_thread, park_thread_attachments, restore_thread_attachments,
    voice_send_thread, voice_thread_switch, VoiceThreadSwitch,
};

#[test]
fn switching_away_parks_pending_files_and_restores_them_on_return() {
    let mut parked: HashMap<String, Vec<&str>> = HashMap::new();
    let mut open = vec!["anh-a.png"];

    park_thread_attachments(&mut parked, "chat-a", &mut open);
    assert!(
        open.is_empty(),
        "chat B must not show chat A's pending image"
    );

    open = restore_thread_attachments(&mut parked, "chat-b");
    assert!(
        open.is_empty(),
        "chat B starts with an empty attachment queue"
    );

    park_thread_attachments(&mut parked, "chat-b", &mut open);
    open = restore_thread_attachments(&mut parked, "chat-a");
    assert_eq!(open, vec!["anh-a.png"]);
}

#[test]
fn a_file_that_finishes_after_the_switch_stays_with_the_original_chat() {
    assert!(attachment_batch_targets_open_thread("chat-a", "chat-a"));
    assert!(
        !attachment_batch_targets_open_thread("chat-a", "chat-b"),
        "a preview finished for chat A must not join chat B's composer"
    );
    assert!(!attachment_batch_targets_open_thread("", "chat-b"));
}

#[test]
fn leaving_a_chat_while_recording_asks_before_the_switch() {
    assert_eq!(
        voice_thread_switch(true, "chat-a", "chat-b"),
        VoiceThreadSwitch::Confirm
    );
    assert_eq!(
        voice_thread_switch(true, "chat-a", "chat-a"),
        VoiceThreadSwitch::Proceed
    );
    assert_eq!(
        voice_thread_switch(false, "chat-a", "chat-b"),
        VoiceThreadSwitch::Proceed
    );
}

#[test]
fn a_voice_note_keeps_the_thread_where_recording_started() {
    assert_eq!(voice_send_thread(Some("chat-a"), "chat-b"), "chat-a");
    assert_eq!(voice_send_thread(None, "chat-b"), "chat-b");
    assert_eq!(voice_send_thread(Some(""), "chat-b"), "chat-b");
}
