//! Regression tests for #389: editing a message must abort without sending a
//! replacement or reporting "Đã sửa tin nhắn" when recalling the original fails.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use serde_json::json;
use zalo_rust::gui::{execute_edit_commit, EditCommitOutcome};

#[tokio::test]
async fn recall_network_error_aborts_without_calling_send_new() {
    let send_called = Arc::new(AtomicBool::new(false));
    let send_flag = send_called.clone();

    let outcome = execute_edit_commit(
        "srv_msg_1",
        42,
        || async { Err(anyhow::anyhow!("offline")) },
        || async move {
            send_flag.store(true, Ordering::SeqCst);
            Ok(json!({ "error_code": 0, "data": { "msgId": "srv_msg_2" } }))
        },
    )
    .await;

    assert_eq!(
        outcome,
        EditCommitOutcome::RecallFailed("offline".to_string()),
        "recall error must return RecallFailed"
    );
    assert!(
        !send_called.load(Ordering::SeqCst),
        "send_new must NOT be called when recalling the original message fails"
    );
}

#[tokio::test]
async fn recall_server_error_code_aborts_without_calling_send_new() {
    let send_called = Arc::new(AtomicBool::new(false));
    let send_flag = send_called.clone();

    let outcome = execute_edit_commit(
        "srv_msg_1",
        43,
        || async { Ok(json!({ "error_code": 117, "error_message": "recall window expired" })) },
        || async move {
            send_flag.store(true, Ordering::SeqCst);
            Ok(json!({ "error_code": 0, "data": { "msgId": "srv_msg_2" } }))
        },
    )
    .await;

    assert_eq!(
        outcome,
        EditCommitOutcome::RecallFailed("server error 117".to_string())
    );
    assert!(
        !send_called.load(Ordering::SeqCst),
        "send_new must NOT be called when server rejects recall with non-zero error_code"
    );
}

#[tokio::test]
async fn recall_success_then_send_success_returns_edited() {
    let outcome = execute_edit_commit(
        "srv_msg_1",
        44,
        || async { Ok(json!({ "error_code": 0 })) },
        || async { Ok(json!({ "error_code": 0, "data": { "msgId": "srv_msg_2" } })) },
    )
    .await;

    assert_eq!(
        outcome,
        EditCommitOutcome::Edited {
            new_msg_id: "srv_msg_2".to_string()
        }
    );
}

#[tokio::test]
async fn recall_success_then_send_failure_returns_send_failed() {
    let outcome = execute_edit_commit(
        "srv_msg_1",
        45,
        || async { Ok(json!({ "error_code": 0 })) },
        || async { Err(anyhow::anyhow!("offline")) },
    )
    .await;

    assert_eq!(
        outcome,
        EditCommitOutcome::SendFailed("offline".to_string())
    );
}

#[tokio::test]
async fn local_only_message_skips_recall_and_sends_replacement() {
    let recall_called = Arc::new(AtomicBool::new(false));
    let recall_flag = recall_called.clone();

    let outcome = execute_edit_commit(
        "out_999",
        46,
        || async move {
            recall_flag.store(true, Ordering::SeqCst);
            Err(anyhow::anyhow!("should not be called"))
        },
        || async { Ok(json!({ "error_code": 0, "data": { "msgId": "srv_msg_3" } })) },
    )
    .await;

    assert!(!recall_called.load(Ordering::SeqCst));
    assert_eq!(
        outcome,
        EditCommitOutcome::Edited {
            new_msg_id: "srv_msg_3".to_string()
        }
    );
}

#[test]
fn recall_and_edit_replacement_never_share_client_id_and_match_zalo_timeline() {
    let chat_src = include_str!("../src/chat.rs");
    let recall_idx = chat_src
        .find("pub async fn recall_message(")
        .expect("recall_message must exist");
    let recall_block = &chat_src[recall_idx..recall_idx + 500];
    assert!(
        recall_block.contains("let now = next_client_message_id();"),
        "recall_message must allocate a monotonic clientId via next_client_message_id()"
    );

    let worker_src = include_str!("../src/gui/worker.rs");
    let commit_idx = worker_src
        .find("WorkerCmd::EditMessageCommit {")
        .expect("EditMessageCommit handler must exist");
    let commit_block = &worker_src[commit_idx..commit_idx + 1800];
    assert!(
        commit_block.contains("let send_cid = crate::chat::next_client_message_id();"),
        "EditMessageCommit must allocate a fresh monotonic clientId inside send_new after recall"
    );

    let gui_src = include_str!("../src/gui.rs");
    let edited_idx = gui_src
        .find("GuiEvent::MessageEdited {")
        .expect("GuiEvent::MessageEdited handler must exist");
    let edited_end = gui_src[edited_idx..]
        .find("GuiEvent::MessageEditFailed {")
        .expect("MessageEditFailed follows MessageEdited");
    let edited_block = &gui_src[edited_idx..edited_idx + edited_end];
    assert!(
        edited_block.contains("crate::chat::apply_recall_merge(old_m, \"[Tin nhắn đã thu hồi]\")")
            && edited_block.contains("t.messages.push(new_msg);"),
        "MessageEdited must recall the original bubble and append the replacement message to match Zalo"
    );
}
