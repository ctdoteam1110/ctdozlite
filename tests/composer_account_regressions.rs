use zalo_rust::chat::ChatMessage;
use zalo_rust::gui::{
    edit_message_command, AttachmentConversation, ComposerAttachmentScope, WorkerCmd,
};

fn original_message() -> ChatMessage {
    ChatMessage {
        id: "msg-1".into(),
        text: "Original message".into(),
        is_outgoing: true,
        ..Default::default()
    }
}

#[test]
fn attachment_results_are_rejected_after_switching_accounts() {
    let scope = ComposerAttachmentScope {
        account_uin: "account-a".into(),
        generation: 3,
        conversation: AttachmentConversation {
            thread_id: "thread-a".into(),
            is_group: false,
        },
    };
    assert!(scope.is_current("account-a", 3));
    assert!(!scope.is_current("account-b", 3));
    assert!(!scope.is_current("", 3));
}

#[test]
fn attachment_results_are_rejected_after_leaving_and_returning_to_same_account() {
    let scope = ComposerAttachmentScope {
        account_uin: "account-a".into(),
        generation: 3,
        conversation: AttachmentConversation {
            thread_id: "thread-a".into(),
            is_group: false,
        },
    };
    assert!(!scope.is_current("account-a", 4));
    assert!(!scope.is_current("account-a", 5));
}

#[test]
fn unchanged_edit_emits_no_send_command() {
    assert!(edit_message_command(
        "account-a",
        "thread-1",
        "thread-1",
        false,
        original_message(),
        "Original message",
    )
    .is_none());
    assert!(edit_message_command(
        "account-a",
        "thread-1",
        "thread-1",
        false,
        original_message(),
        " Original message \n",
    )
    .is_none());
}

#[test]
fn stale_edit_emits_no_send_command() {
    assert!(edit_message_command(
        "account-a",
        "thread-2",
        "thread-1",
        false,
        original_message(),
        "Changed message",
    )
    .is_none());
}

#[test]
fn empty_edit_emits_no_send_command() {
    assert!(edit_message_command(
        "account-a",
        "thread-1",
        "thread-1",
        false,
        original_message(),
        " \n ",
    )
    .is_none());
}

#[test]
fn changed_edit_emits_replacement_for_original_thread() {
    let command = edit_message_command(
        "account-a",
        "thread-1",
        "thread-1",
        true,
        original_message(),
        " Changed message ",
    )
    .expect("changed edit must emit a replacement");
    let WorkerCmd::EditMessageCommit {
        scope,
        to_id,
        is_group,
        old_msg,
        new_text,
    } = command
    else {
        panic!("edit must not become an ordinary send");
    };
    assert_eq!(scope.account_uin(), "account-a");
    assert_eq!(to_id, "thread-1");
    assert!(is_group);
    assert_eq!(old_msg.id, "msg-1");
    assert_eq!(new_text, "Changed message");
}
