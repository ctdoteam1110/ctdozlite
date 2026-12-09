use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use zalo_rust::account_manager;
use zalo_rust::audio::VoiceRecord;
use zalo_rust::chat::ChatMessage;
use zalo_rust::gui::{dispatch_voice_send_with, GuiEvent, VoiceSendRequest, WorkerCmd};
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
        account_manager::set_active_uin("voice-account-A");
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

fn session_for(uin: &str) -> Session {
    let mut session = Session::new(false, false, false).unwrap();
    session.login = Some(LoginInfo {
        uin: uin.into(),
        ..Default::default()
    });
    session
}

fn request() -> (tempfile::TempDir, VoiceSendRequest, PathBuf) {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("private-recording");
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("voice.mp3");
    std::fs::write(&path, b"synthetic voice bytes").unwrap();
    let request = VoiceSendRequest {
        scope: ScheduledDispatchScope::capture_for_account("voice-account-A"),
        to_id: "voice-recipient-A".into(),
        is_group: false,
        record: VoiceRecord {
            path,
            mime: "audio/mpeg".into(),
            duration_secs: 1,
            samples: 16000,
            dir: Some(dir.clone()),
        },
    };
    (scratch, request, dir)
}

#[tokio::test]
async fn voice_dispatch_rejects_replacement_account_after_waiting_for_session() {
    let _account = AccountGuard::new().await;
    let (_scratch, request, dir) = request();
    let shared = Arc::new(tokio::sync::Mutex::new(session_for("voice-account-A")));
    let mut held = shared.lock().await;
    let called = Arc::new(AtomicBool::new(false));
    let attempted = called.clone();
    let task = tokio::spawn(dispatch_voice_send_with(
        request,
        shared.clone(),
        move |_, _, _, _| async move {
            attempted.store(true, Ordering::SeqCst);
            Ok((serde_json::json!({}), ChatMessage::default()))
        },
    ));
    tokio::task::yield_now().await;
    account_manager::set_active_uin("voice-account-B");
    *held = session_for("voice-account-B");
    drop(held);
    assert!(
        matches!(task.await.unwrap(), GuiEvent::AccountAttachmentSendFailed { account_uin, thread_id, text, error }
        if account_uin == "voice-account-A" && thread_id == "voice-recipient-A" && text.is_empty() && error.contains("Đã hủy gửi thoại"))
    );
    assert!(
        !called.load(Ordering::SeqCst),
        "a queued A recording must never upload through B"
    );
    assert!(!dir.exists(), "rejected private recording must be removed");
}

#[tokio::test]
async fn voice_dispatch_rejects_old_activation_when_same_account_returns() {
    let _account = AccountGuard::new().await;
    let (_scratch, request, dir) = request();
    account_manager::set_active_uin("voice-account-B");
    account_manager::set_active_uin("voice-account-A");
    let shared = Arc::new(tokio::sync::Mutex::new(session_for("voice-account-A")));
    let called = Arc::new(AtomicBool::new(false));
    let attempted = called.clone();
    let event = dispatch_voice_send_with(request, shared, move |_, _, _, _| async move {
        attempted.store(true, Ordering::SeqCst);
        Ok((serde_json::json!({}), ChatMessage::default()))
    })
    .await;
    assert!(
        matches!(event, GuiEvent::AccountAttachmentSendFailed { account_uin, thread_id, text, error }
        if account_uin == "voice-account-A" && thread_id == "voice-recipient-A" && text.is_empty() && error.contains("Đã hủy gửi thoại"))
    );
    assert!(!called.load(Ordering::SeqCst));
    assert!(!dir.exists());
}

#[tokio::test]
async fn voice_success_keeps_original_owner_when_account_changes_during_upload() {
    let _account = AccountGuard::new().await;
    let (_scratch, request, dir) = request();
    let shared = Arc::new(tokio::sync::Mutex::new(session_for("voice-account-A")));
    let event = dispatch_voice_send_with(
        request,
        shared,
        move |session, path, mime, seconds| async move {
            assert_eq!(session.login.as_ref().unwrap().uin, "voice-account-A");
            assert!(path.exists());
            assert_eq!(mime, "audio/mpeg");
            assert_eq!(seconds, 1);
            account_manager::set_active_uin("voice-account-B");
            Ok((
                serde_json::json!({}),
                ChatMessage {
                    id: "voice-msg-A".into(),
                    ..Default::default()
                },
            ))
        },
    )
    .await;
    assert!(
        matches!(event, GuiEvent::AccountAttachmentSent { account_uin, thread_id, msg }
        if account_uin == "voice-account-A" && thread_id == "voice-recipient-A" && msg.id == "voice-msg-A")
    );
    assert!(!dir.exists());
}

#[tokio::test]
async fn voice_failure_keeps_original_owner_when_account_changes_during_upload() {
    let _account = AccountGuard::new().await;
    let (_scratch, request, dir) = request();
    let shared = Arc::new(tokio::sync::Mutex::new(session_for("voice-account-A")));
    let event = dispatch_voice_send_with(request, shared, move |_, _, _, _| async move {
        account_manager::set_active_uin("voice-account-B");
        anyhow::bail!("injected upload failure")
    })
    .await;
    assert!(
        matches!(event, GuiEvent::AccountAttachmentSendFailed { account_uin, thread_id, text, error }
        if account_uin == "voice-account-A" && thread_id == "voice-recipient-A" && text.is_empty() && error.contains("injected upload failure"))
    );
    assert!(!dir.exists());
}

#[tokio::test]
async fn canceled_voice_dispatch_removes_private_recording() {
    let _account = AccountGuard::new().await;
    let (_scratch, request, dir) = request();
    let shared = Arc::new(tokio::sync::Mutex::new(session_for("voice-account-A")));
    let (started_tx, started_rx) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(dispatch_voice_send_with(
        request,
        shared,
        move |_, _, _, _| async move {
            started_tx.send(()).unwrap();
            std::future::pending::<anyhow::Result<(serde_json::Value, ChatMessage)>>().await
        },
    ));
    started_rx.await.unwrap();
    task.abort();
    assert!(matches!(task.await, Err(error) if error.is_cancelled()));
    assert!(
        !dir.exists(),
        "cancelling an upload must not leave a private recording"
    );
}

#[tokio::test]
async fn discarded_queued_voice_request_removes_private_recording() {
    let _account = AccountGuard::new().await;
    let (_scratch, request, dir) = request();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    assert!(tx.send(WorkerCmd::SendVoice { request }).is_ok());
    drop(rx);
    assert!(!dir.exists(), "discarded queued recording must be removed");
}
