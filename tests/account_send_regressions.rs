use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use zalo_rust::account_manager;
use zalo_rust::gui::{dispatch_account_send_with, AccountSendResult, GuiEvent};
use zalo_rust::scheduler::ScheduledDispatchScope;
use zalo_rust::session::{LoginInfo, Session};

static ACCOUNT_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct AccountGuard {
    _lock: tokio::sync::MutexGuard<'static, ()>,
    previous: String,
}
impl AccountGuard {
    async fn new() -> Self {
        let lock = ACCOUNT_LOCK.lock().await;
        let previous = account_manager::active_uin();
        account_manager::set_active_uin("account-A");
        Self {
            _lock: lock,
            previous,
        }
    }
}
impl Drop for AccountGuard {
    fn drop(&mut self) {
        account_manager::set_active_uin(&self.previous);
    }
}
fn session(uin: &str) -> Session {
    let mut session = Session::new(false, false, false).unwrap();
    session.login = Some(LoginInfo {
        uin: uin.into(),
        ..Default::default()
    });
    session
}
fn rejection() -> AccountSendResult {
    AccountSendResult::SendFailed {
        thread_id: "original-recipient".into(),
        text: "original draft".into(),
        error: "account changed".into(),
    }
}

#[tokio::test]
async fn account_send_never_uses_replacement_session_after_waiting_for_mutex() {
    let _account = AccountGuard::new().await;
    let scope = ScheduledDispatchScope::capture_for_account("account-A");
    let shared = Arc::new(tokio::sync::Mutex::new(session("account-A")));
    let mut held = shared.lock().await;
    let called = Arc::new(AtomicBool::new(false));
    let sent = called.clone();
    let task = tokio::spawn(dispatch_account_send_with(
        scope,
        shared.clone(),
        rejection(),
        move |_, _| async move {
            sent.store(true, Ordering::SeqCst);
            AccountSendResult::StatusUpdate("unexpected send".into())
        },
    ));
    tokio::task::yield_now().await;
    account_manager::set_active_uin("account-B");
    *held = session("account-B");
    drop(held);
    let event = task.await.unwrap();
    assert!(!called.load(Ordering::SeqCst));
    assert!(
        matches!(event, GuiEvent::AccountSendFinished { account_uin, result: AccountSendResult::SendFailed { thread_id, text, error } }
        if account_uin == "account-A" && thread_id == "original-recipient" && text == "original draft" && error == "account changed")
    );
}

#[tokio::test]
async fn account_send_rejects_previous_activation_when_same_account_returns() {
    let _account = AccountGuard::new().await;
    let scope = ScheduledDispatchScope::capture_for_account("account-A");
    account_manager::set_active_uin("account-B");
    account_manager::set_active_uin("account-A");
    let event = dispatch_account_send_with(
        scope,
        Arc::new(tokio::sync::Mutex::new(session("account-A"))),
        rejection(),
        |_, _| async { panic!("old activation must not send") },
    )
    .await;
    assert!(
        matches!(event, GuiEvent::AccountSendFinished { account_uin, result: AccountSendResult::SendFailed { .. } } if account_uin == "account-A")
    );
}

#[tokio::test]
async fn quote_sticker_and_edit_completions_keep_original_account_after_switch() {
    let _account = AccountGuard::new().await;
    for result in [
        AccountSendResult::QuoteSent {
            client_message_id: "quote-client".into(),
            thread_id: "original-recipient".into(),
            text: "quote text".into(),
            msg_id: "quote-server".into(),
            quoted: Default::default(),
        },
        AccountSendResult::StickerSent {
            client_message_id: "sticker-client".into(),
            thread_id: "original-recipient".into(),
            msg_id: "sticker-server".into(),
            sticker_id: 123,
            cate_id: 456,
            sticker_type: 7,
        },
        AccountSendResult::MessageEdited {
            thread_id: "original-recipient".into(),
            old_msg_id: "old-message".into(),
            old_text: "old text".into(),
            new_text: "new text".into(),
            new_msg_id: "new-message".into(),
            new_ts: 1234,
        },
        rejection(),
    ] {
        account_manager::set_active_uin("account-A");
        let scope = ScheduledDispatchScope::capture_for_account("account-A");
        let event = dispatch_account_send_with(
            scope,
            Arc::new(tokio::sync::Mutex::new(session("account-A"))),
            rejection(),
            move |snapshot, _| async move {
                assert_eq!(snapshot.login.as_ref().unwrap().uin, "account-A");
                account_manager::set_active_uin("account-B");
                result
            },
        )
        .await;
        assert!(
            matches!(event, GuiEvent::AccountSendFinished { account_uin, .. } if account_uin == "account-A")
        );
    }
}
use std::sync::atomic::AtomicU64;
use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::gui::{
    expire_account_session_with, failed_text_message, persist_failed_text_draft,
    retain_failed_text_at, retain_failed_text_with_history, sticker_send_result, FailedTextHistory,
};
use zalo_rust::message_model::DeliveryState;
use zalo_rust::store::{DraftEntry, MessageStore, StoredMessage, StoredThread};

#[tokio::test]
async fn auth_expiry_rechecks_original_account_after_waiting_for_session_mutex() {
    let _account = AccountGuard::new().await;
    let scope = ScheduledDispatchScope::capture_for_account("account-A");
    let shared = Arc::new(tokio::sync::Mutex::new(session("account-A")));
    let mut held = shared.lock().await;
    let saved = Arc::new(AtomicBool::new(false));
    let saved_clone = saved.clone();
    let shared_clone = shared.clone();
    let task = tokio::spawn(async move {
        expire_account_session_with(&scope, &shared_clone, &AtomicBool::new(false), |_| {
            saved_clone.store(true, Ordering::SeqCst);
        })
        .await
    });
    tokio::task::yield_now().await;
    account_manager::set_active_uin("account-B");
    *held = session("account-B");
    drop(held);
    assert!(
        !task.await.unwrap(),
        "late A expiry must not request B's logout/QR"
    );
    assert!(!shared.lock().await.is_expired_marked());
    assert!(!saved.load(Ordering::SeqCst));
}

#[tokio::test]
async fn auth_expiry_rejects_old_activation_and_an_already_active_qr_flow() {
    let _account = AccountGuard::new().await;
    let old = ScheduledDispatchScope::capture_for_account("account-A");
    account_manager::set_active_uin("account-B");
    account_manager::set_active_uin("account-A");
    let shared = tokio::sync::Mutex::new(session("account-A"));
    assert!(
        !expire_account_session_with(&old, &shared, &AtomicBool::new(false), |_| panic!(
            "stale save"
        ))
        .await
    );
    let scope = ScheduledDispatchScope::capture_for_account("account-A");
    assert!(
        !expire_account_session_with(&scope, &shared, &AtomicBool::new(true), |_| panic!(
            "QR save"
        ))
        .await
    );
    assert!(!shared.lock().await.is_expired_marked());
    let saved = AtomicBool::new(false);
    assert!(
        expire_account_session_with(&scope, &shared, &AtomicBool::new(false), |s| {
            assert!(s.is_expired_marked());
            assert_eq!(s.login.as_ref().unwrap().uin, "account-A");
            saved.store(true, Ordering::SeqCst);
        })
        .await
    );
    assert!(saved.load(Ordering::SeqCst));
}

#[tokio::test]
async fn failed_ami_upload_is_an_account_scoped_failure_without_fake_success() {
    let _account = AccountGuard::new().await;
    let event = dispatch_account_send_with(
        ScheduledDispatchScope::capture_for_account("account-A"),
        Arc::new(tokio::sync::Mutex::new(session("account-A"))),
        rejection(),
        |snapshot, _| async move {
            assert_eq!(snapshot.login.as_ref().unwrap().uin, "account-A");
            sticker_send_result(
                "original-recipient".into(),
                999001,
                999000,
                7,
                Err(anyhow::anyhow!("injected GIF upload failure")),
            )
        },
    )
    .await;
    assert!(matches!(event, GuiEvent::AccountSendFinished { account_uin,
        result: AccountSendResult::SendFailed { thread_id, text, error } }
        if account_uin == "account-A" && thread_id == "original-recipient" && text.is_empty()
            && error.contains("injected GIF upload failure")));
}

fn stored_thread() -> StoredThread {
    StoredThread {
        thread_id: "original-recipient".into(),
        name: "Synthetic recipient".into(),
        is_group: true,
        ..Default::default()
    }
}
fn hydrated(store: &MessageStore) -> Vec<Thread> {
    let mut threads = Vec::new();
    store.hydrate_threads(&mut threads, 20).unwrap();
    threads
}

#[tokio::test]
async fn failed_text_is_durable_with_original_client_id_quote_and_failed_state() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch
        .path()
        .join("original-account.db")
        .to_str()
        .unwrap()
        .to_string();
    drop(MessageStore::open(&db).unwrap());
    let quoted = ChatMessage {
        id: "original-quote".into(),
        sender: "Synthetic sender".into(),
        text: "Original quote".into(),
        ..Default::default()
    };
    let msg = failed_text_message(12345, "Consumed outgoing draft".into(), Some(&quoted));
    retain_failed_text_at(db.clone(), "original-recipient".into(), true, msg.clone())
        .await
        .unwrap();
    retain_failed_text_at(db.clone(), "original-recipient".into(), true, msg)
        .await
        .unwrap();
    let store = MessageStore::open_existing(&db).unwrap();
    let threads = hydrated(&store);
    assert_eq!(threads.len(), 1);
    assert!(threads[0].is_group);
    assert_eq!(
        threads[0].messages.len(),
        1,
        "failure retention is idempotent"
    );
    let message = &threads[0].messages[0];
    assert_eq!(message.id, "out_12345");
    assert_eq!(message.client_message_id, "12345");
    assert_eq!(message.delivery, DeliveryState::Failed);
    assert_eq!(message.text, "Consumed outgoing draft");
    assert_eq!(message.reply_to_id.as_deref(), Some("original-quote"));
    assert_eq!(message.reply_to_text.as_deref(), Some("Original quote"));
}

#[tokio::test]
async fn failure_retention_reports_faults_and_rolls_back_partial_thread_creation() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch
        .path()
        .join("history.db")
        .to_str()
        .unwrap()
        .to_string();
    let store = MessageStore::open(&db).unwrap();
    store.conn.execute_batch("CREATE TRIGGER reject_failure BEFORE INSERT ON threads BEGIN SELECT RAISE(ABORT, 'injected thread write failure'); END;").unwrap();
    let msg = failed_text_message(12345, "Consumed outgoing draft".into(), None);
    assert!(
        retain_failed_text_at(db.clone(), "original-recipient".into(), false, msg)
            .await
            .is_err()
    );
    assert_eq!(store.count_messages("original-recipient").unwrap(), 0);
}

#[tokio::test]
async fn failure_retention_does_not_recreate_a_deleted_database() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch
        .path()
        .join("deleted.db")
        .to_str()
        .unwrap()
        .to_string();
    let msg = failed_text_message(12345, "Consumed outgoing draft".into(), None);
    assert!(
        retain_failed_text_at(db.clone(), "original-recipient".into(), false, msg)
            .await
            .is_err()
    );
    assert!(!std::path::Path::new(&db).exists());
}

#[tokio::test]
async fn late_failure_does_not_resurrect_history_after_wipe_or_same_path_recreation() {
    let _account = AccountGuard::new().await;
    for recreate in [false, true] {
        let scratch = tempfile::tempdir().unwrap();
        let db = scratch
            .path()
            .join("history.db")
            .to_str()
            .unwrap()
            .to_string();
        drop(MessageStore::open(&db).unwrap());
        let generation = Arc::new(AtomicU64::new(0));
        let gate = Arc::new(std::sync::Mutex::new(()));
        let history = FailedTextHistory::capture_at("synthetic-wiped-account", db.clone(), gate);
        if recreate {
            std::fs::remove_file(&db).unwrap();
            drop(MessageStore::open(&db).unwrap());
        } else {
            generation.fetch_add(1, Ordering::SeqCst);
            zalo_rust::gui::revoke_account_attachment_sends("synthetic-wiped-account");
        }
        let msg = failed_text_message(12345, "Deleted outgoing draft".into(), None);
        assert!(!retain_failed_text_with_history(
            db.clone(),
            "original-recipient".into(),
            false,
            msg,
            Some(history)
        )
        .await
        .unwrap());
        assert_eq!(
            MessageStore::open_existing(&db)
                .unwrap()
                .count_messages("original-recipient")
                .unwrap(),
            0
        );
    }
}

#[tokio::test]
async fn failure_captured_before_history_exists_cannot_write_to_a_later_database() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch
        .path()
        .join("history.db")
        .to_str()
        .unwrap()
        .to_string();
    let history = FailedTextHistory::capture_at(
        "synthetic-new-history-account",
        db.clone(),
        Arc::new(std::sync::Mutex::new(())),
    );
    drop(MessageStore::open(&db).unwrap());

    assert!(!retain_failed_text_with_history(
        db.clone(),
        "original-recipient".into(),
        false,
        failed_text_message(12345, "Stale failure".into(), None),
        Some(history),
    )
    .await
    .unwrap());
    assert_eq!(
        MessageStore::open_existing(&db)
            .unwrap()
            .count_messages("original-recipient")
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn recovered_failure_draft_reports_sqlite_write_failure() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch
        .path()
        .join("history.db")
        .to_str()
        .unwrap()
        .to_string();
    let store = MessageStore::open(&db).unwrap();
    store.conn.execute_batch(
        "CREATE TRIGGER reject_draft BEFORE INSERT ON drafts BEGIN SELECT RAISE(ABORT, 'injected draft write failure'); END;",
    ).unwrap();
    let history = FailedTextHistory::capture_at(
        "synthetic-draft-account",
        db,
        Arc::new(std::sync::Mutex::new(())),
    );

    assert!(persist_failed_text_draft(
        history,
        DraftEntry {
            thread_id: "original-recipient".into(),
            text: "Recovered outgoing draft".into(),
            ..Default::default()
        },
    )
    .await
    .is_err());
}

#[tokio::test]
async fn wiping_another_account_keeps_original_failed_text_history() {
    let _account = AccountGuard::new().await;
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch
        .path()
        .join("history-a.db")
        .to_str()
        .unwrap()
        .to_string();
    drop(MessageStore::open(&db).unwrap());
    let generation = Arc::new(AtomicU64::new(0));
    let history = FailedTextHistory::capture_at(
        "synthetic-kept-account",
        db.clone(),
        Arc::new(std::sync::Mutex::new(())),
    );
    zalo_rust::gui::revoke_account_attachment_sends("synthetic-other-account");
    generation.fetch_add(1, Ordering::SeqCst);
    let msg = failed_text_message(12345, "Keep A's consumed draft".into(), None);
    assert!(retain_failed_text_with_history(
        db.clone(),
        "original-recipient".into(),
        false,
        msg,
        Some(history)
    )
    .await
    .unwrap());
    assert_eq!(
        MessageStore::open_existing(&db)
            .unwrap()
            .count_messages("original-recipient")
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn ambiguous_failure_and_server_echo_hydrate_once_without_downgrading_delivery() {
    for echo_first in [false, true] {
        let scratch = tempfile::tempdir().unwrap();
        let db = scratch
            .path()
            .join("history.db")
            .to_str()
            .unwrap()
            .to_string();
        let mut store = MessageStore::open(&db).unwrap();
        store.upsert_thread(&stored_thread()).unwrap();
        let mut failed = failed_text_message(12345, "Ambiguous outgoing text".into(), None);
        failed.ts = 50_000;
        let mut echo = failed.clone();
        echo.id = "server-accepted".into();
        echo.ts = 10_000;
        echo.delivery = DeliveryState::Delivered;
        let mut persisted_echo = StoredMessage::from(&echo);
        persisted_echo.thread_id = "original-recipient".into();
        if echo_first {
            store.upsert_message(&persisted_echo).unwrap();
        }
        retain_failed_text_at(db.clone(), "original-recipient".into(), false, failed)
            .await
            .unwrap();
        if !echo_first {
            store.upsert_message(&persisted_echo).unwrap();
        }
        let threads = hydrated(&store);
        assert_eq!(
            threads[0].messages.len(),
            1,
            "same client intent must hydrate once in either completion order"
        );
        let message = &threads[0].messages[0];
        assert_eq!(message.id, "server-accepted");
        assert_eq!(message.delivery, DeliveryState::Delivered);
        assert_eq!(
            message.ts, 10_000,
            "failure receipt must not replace server timestamp"
        );
    }
}
