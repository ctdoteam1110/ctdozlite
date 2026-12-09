use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use zalo_rust::account_manager;
use zalo_rust::chat::ChatMessage;
use zalo_rust::gui::{dispatch_attachment_send_with, AttachmentSendRequest, GuiEvent};
use zalo_rust::scheduler::ScheduledDispatchScope;
use zalo_rust::session::{LoginInfo, Session};

static ACCOUNT_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn attachment_admission_bounds_inflight_and_retained_recovery_without_discarding() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let batches: Vec<_> = (0..zalo_rust::gui::MAX_ATTACHMENT_SEND_BATCHES)
        .map(|_| request(&["not-started.pdf"]))
        .collect();
    assert!(zalo_rust::gui::try_reserve_attachment_send().is_none());
    let mut events = Vec::new();
    account_manager::set_active_uin("account-B");
    for batch in batches {
        dispatch_attachment_send_with(
            batch,
            Arc::new(tokio::sync::Mutex::new(session("account-B"))),
            |_| async { panic!("rejected batch must not upload") },
            |_, _, _, _, _| async { panic!("rejected batch must not send caption") },
            |event| {
                events.push(event);
                true
            },
        )
        .await;
    }
    assert_eq!(events.len(), zalo_rust::gui::MAX_ATTACHMENT_SEND_BATCHES);
    assert!(
        zalo_rust::gui::try_reserve_attachment_send().is_none(),
        "queued recovery retains capacity"
    );
    events.pop();
    let slot =
        zalo_rust::gui::try_reserve_attachment_send().expect("discard releases one admission slot");
    assert!(zalo_rust::gui::try_reserve_attachment_send().is_none());
    drop(slot);
}

struct AccountGuard(String);

impl Drop for AccountGuard {
    fn drop(&mut self) {
        account_manager::set_active_uin(&self.0);
    }
}

fn activate() -> AccountGuard {
    let guard = AccountGuard(account_manager::active_uin());
    account_manager::set_active_uin("account-A");
    guard
}

fn session(account: &str) -> Session {
    let mut session = Session::new(false, false, false).unwrap();
    session.login = Some(LoginInfo {
        uin: account.into(),
        ..Default::default()
    });
    session
}

fn request(files: &[&str]) -> AttachmentSendRequest {
    AttachmentSendRequest {
        admission: zalo_rust::gui::try_reserve_attachment_send().unwrap(),
        lifetime: zalo_rust::gui::AttachmentSendLifetime::capture("account-A"),
        scope: ScheduledDispatchScope::capture_for_account("account-A"),
        to_id: "original-recipient".into(),
        is_group: true,
        paths: files.iter().map(PathBuf::from).collect(),
        caption: "original caption".into(),
        caption_history: None,
        original_hd: true,
    }
}

fn interrupted(events: Vec<GuiEvent>) -> AttachmentSendRequest {
    let mut recovered = events.into_iter().filter_map(|event| match event {
        GuiEvent::AttachmentBatchInterrupted { request } => Some(request),
        _ => None,
    });
    let request = recovered
        .next()
        .expect("unstarted work must have a terminal recovery event");
    assert!(recovered.next().is_none(), "recover only once");
    assert_eq!(request.scope.account_uin(), "account-A"); // (INV-4)
    assert_eq!(request.to_id, "original-recipient");
    assert!(request.is_group);
    assert!(request.original_hd);
    request
}

#[tokio::test]
async fn attachment_waiting_for_session_retains_entire_batch_when_account_changes() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let request = request(&["one.pdf", "two.pdf"]);
    let shared = Arc::new(tokio::sync::Mutex::new(session("account-A")));
    let mut switching = shared.lock().await;
    let release = shared.clone();
    let task = tokio::spawn(async move {
        let mut events = Vec::new();
        dispatch_attachment_send_with(
            request,
            release,
            |_| async { panic!("replaced session must never upload") },
            |_, _, _, _, _| async { panic!("replaced session must never send caption") },
            |event| {
                events.push(event);
                true
            },
        )
        .await;
        events
    });
    tokio::task::yield_now().await;
    account_manager::set_active_uin("account-B");
    *switching = session("account-B");
    drop(switching);
    let recovered = interrupted(task.await.unwrap());
    assert_eq!(
        recovered.paths,
        vec![PathBuf::from("one.pdf"), PathBuf::from("two.pdf")]
    );
    assert_eq!(recovered.caption, "original caption");
}

#[tokio::test]
async fn account_round_trip_rejects_old_attachment_generation_without_losing_work() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let request = request(&["one.pdf"]);
    account_manager::set_active_uin("account-B");
    account_manager::set_active_uin("account-A");
    let mut events = Vec::new();
    dispatch_attachment_send_with(
        request,
        Arc::new(tokio::sync::Mutex::new(session("account-A"))),
        |_| async { panic!("stale generation must never upload") },
        |_, _, _, _, _| async { panic!("stale generation must never send caption") },
        |event| {
            events.push(event);
            true
        },
    )
    .await;
    assert_eq!(interrupted(events).paths, vec![PathBuf::from("one.pdf")]);
}

#[tokio::test]
async fn explicit_sign_out_discards_old_batch_even_after_same_account_returns() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let request = request(&["one.pdf"]);
    zalo_rust::gui::revoke_all_attachment_sends();
    let mut events = Vec::new();
    dispatch_attachment_send_with(
        request,
        Arc::new(tokio::sync::Mutex::new(session("account-A"))),
        |_| async { panic!("revoked batch must never upload") },
        |_, _, _, _, _| async { panic!("revoked batch must never send caption") },
        |event| {
            events.push(event);
            true
        },
    )
    .await;
    assert!(
        events.is_empty(),
        "sign-out must not retain private recovery data"
    );
    assert!(zalo_rust::gui::AttachmentSendLifetime::capture("account-A").is_current());
}

#[tokio::test]
async fn account_deletion_during_upload_suppresses_late_result_and_remaining_files() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let uploads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = uploads.clone();
    let mut events = Vec::new();
    dispatch_attachment_send_with(
        request(&["one.pdf", "two.pdf"]),
        Arc::new(tokio::sync::Mutex::new(session("account-A"))),
        move |_| {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async {
                zalo_rust::gui::revoke_account_attachment_sends("account-A");
                Ok(ChatMessage::default())
            }
        },
        |_, _, _, _, _| async { panic!("deleted account must never send caption") },
        |event| {
            events.push(event);
            true
        },
    )
    .await;
    assert_eq!(uploads.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(
        events
            .iter()
            .all(|event| matches!(event, GuiEvent::StatusUpdate(_))),
        "late completion must not recreate deleted history or a recovery entry"
    );
}

async fn cancel_during_first_upload(
    files: &[&str],
    fail_first: bool,
) -> (Vec<PathBuf>, Vec<GuiEvent>) {
    let uploaded = Arc::new(Mutex::new(Vec::new()));
    let seen = uploaded.clone();
    let started = Arc::new(tokio::sync::Notify::new());
    let resume = Arc::new(tokio::sync::Notify::new());
    let started_upload = started.clone();
    let resume_upload = resume.clone();
    let request = request(files);
    let task = tokio::spawn(async move {
        let mut events = Vec::new();
        dispatch_attachment_send_with(
            request,
            Arc::new(tokio::sync::Mutex::new(session("account-A"))),
            move |part| {
                seen.lock().unwrap().push(part.path);
                let started = started_upload.clone();
                let resume = resume_upload.clone();
                async move {
                    assert_eq!(part.session.login.as_ref().unwrap().uin, "account-A");
                    started.notify_one();
                    resume.notified().await;
                    if fail_first {
                        anyhow::bail!("ambiguous simulated upload failure");
                    }
                    Ok(ChatMessage {
                        id: "accepted-first".into(),
                        ..Default::default()
                    })
                }
            },
            |_, _, _, _, _| async { panic!("cancelled batch must not send a separate caption") },
            |event| {
                events.push(event);
                true
            },
        )
        .await;
        events
    });
    started.notified().await;
    account_manager::set_active_uin("account-B");
    resume.notify_one();
    let events = task.await.unwrap();
    let paths = uploaded.lock().unwrap().clone();
    (paths, events)
}

#[tokio::test]
async fn cancellation_recovers_only_unstarted_files_and_unsent_caption() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let (uploaded, events) = cancel_during_first_upload(&["one.pdf", "two.pdf"], false).await;
    assert_eq!(uploaded, vec![PathBuf::from("one.pdf")]);
    assert!(events.iter().any(|event| matches!(event,
        GuiEvent::AccountAttachmentSent { account_uin, .. } if account_uin == "account-A")));
    let recovered = interrupted(events);
    assert_eq!(recovered.paths, vec![PathBuf::from("two.pdf")]);
    assert_eq!(recovered.caption, "original caption");
}

#[tokio::test]
async fn cancellation_never_retries_an_ambiguous_upload_or_its_attached_caption() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let (uploaded, events) = cancel_during_first_upload(&["one.jpg", "two.pdf"], true).await;
    assert_eq!(uploaded, vec![PathBuf::from("one.jpg")]);
    assert!(events.iter().any(|event| matches!(
        event,
        GuiEvent::AccountSendFinished {
            result: zalo_rust::gui::AccountSendResult::TextFailed { .. },
            ..
        }
    )));
    let recovered = interrupted(events);
    assert_eq!(recovered.paths, vec![PathBuf::from("two.pdf")]);
    assert!(
        recovered.caption.is_empty(),
        "caption was already part of the attempted image send"
    );
}

#[tokio::test]
async fn cancellation_after_last_file_retains_only_the_separate_caption() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let (uploaded, events) = cancel_during_first_upload(&["one.pdf"], false).await;
    assert_eq!(uploaded.len(), 1);
    let recovered = interrupted(events);
    assert!(recovered.paths.is_empty());
    assert_eq!(recovered.caption, "original caption");
}

#[tokio::test]
async fn attempted_attachment_caption_failure_is_persisted_for_its_original_account() {
    use zalo_rust::gui::{AccountSendResult, FailedTextHistory};
    use zalo_rust::message_model::DeliveryState;
    use zalo_rust::store::MessageStore;

    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    for attached in [false, true] {
        account_manager::set_active_uin("account-A");
        let scratch = tempfile::tempdir().unwrap();
        let db = scratch
            .path()
            .join("original-account.db")
            .to_str()
            .unwrap()
            .to_string();
        drop(MessageStore::open(&db).unwrap());
        let mut batch = if attached {
            request(&["one.jpg", "unstarted.pdf"])
        } else {
            request(&[])
        };
        batch.caption_history = Some(FailedTextHistory::capture_at(
            "account-A",
            db.clone(),
            Arc::new(Mutex::new(())),
        ));
        let attempted_id = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let uploads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let captions = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let upload_id = attempted_id.clone();
        let caption_id = attempted_id.clone();
        let upload_count = uploads.clone();
        let caption_count = captions.clone();
        let mut events = Vec::new();
        dispatch_attachment_send_with(
            batch,
            Arc::new(tokio::sync::Mutex::new(session("account-A"))),
            move |part| {
                assert!(attached);
                assert_eq!(part.caption, "original caption");
                assert_eq!(part.session.login.as_ref().unwrap().uin, "account-A");
                upload_id.store(part.client_id, std::sync::atomic::Ordering::SeqCst);
                upload_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                async {
                    account_manager::set_active_uin("account-B");
                    anyhow::bail!("ambiguous caption-bearing upload failure")
                }
            },
            move |snapshot, to_id, is_group, text, client_id| {
                assert!(!attached);
                assert_eq!(snapshot.login.as_ref().unwrap().uin, "account-A");
                assert_eq!(to_id, "original-recipient");
                assert!(is_group);
                assert_eq!(text, "original caption");
                caption_id.store(client_id, std::sync::atomic::Ordering::SeqCst);
                caption_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                async {
                    account_manager::set_active_uin("account-B");
                    anyhow::bail!("ambiguous separate caption failure")
                }
            },
            |event| {
                events.push(event);
                true
            },
        )
        .await;
        assert_eq!(
            uploads.load(std::sync::atomic::Ordering::SeqCst),
            usize::from(attached)
        );
        assert_eq!(
            captions.load(std::sync::atomic::Ordering::SeqCst),
            usize::from(!attached)
        );
        let client_id = attempted_id
            .load(std::sync::atomic::Ordering::SeqCst)
            .to_string();
        assert_ne!(client_id, "0");
        let failure = events
            .iter()
            .find_map(|event| match event {
                GuiEvent::AccountSendFinished {
                    account_uin,
                    result: AccountSendResult::TextFailed { thread_id, msg, .. },
                } if account_uin == "account-A" && thread_id == "original-recipient" => Some(msg),
                _ => None,
            })
            .expect(
                "attempted caption must have an account-owned failed message before UI filtering",
            );
        assert_eq!(failure.text, "original caption");
        assert_eq!(failure.client_message_id, client_id);
        assert_eq!(failure.delivery, DeliveryState::Failed);
        let store = MessageStore::open_existing(&db).unwrap();
        let mut threads = Vec::new();
        store.hydrate_threads(&mut threads, 20).unwrap();
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].id, "original-recipient");
        assert_eq!(threads[0].messages.len(), 1);
        assert_eq!(threads[0].messages[0].text, "original caption");
        assert_eq!(threads[0].messages[0].client_message_id, client_id);
        assert_eq!(threads[0].messages[0].delivery, DeliveryState::Failed);
        if attached {
            let recovered = interrupted(events);
            assert_eq!(recovered.paths, vec![PathBuf::from("unstarted.pdf")]);
            assert!(
                recovered.caption.is_empty(),
                "never automatically retry an attempted caption"
            );
        }
    }
}

#[tokio::test]
async fn closed_gui_channel_stops_remaining_uploads_and_caption() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let (tx, rx) = std::sync::mpsc::channel();
    let receiver = Arc::new(Mutex::new(Some(rx)));
    let close_receiver = receiver.clone();
    let uploads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let upload_count = uploads.clone();
    let captions = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let caption_count = captions.clone();
    dispatch_attachment_send_with(
        request(&["one.pdf", "two.pdf"]),
        Arc::new(tokio::sync::Mutex::new(session("account-A"))),
        move |_| {
            upload_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            close_receiver.lock().unwrap().take();
            async { Ok(ChatMessage::default()) }
        },
        move |_, _, _, _, _| {
            caption_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async { Ok(serde_json::json!({})) }
        },
        move |event| tx.send(event).is_ok(),
    )
    .await;
    assert_eq!(uploads.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(captions.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[tokio::test]
async fn closed_gui_channel_rejects_a_caption_only_batch_before_dispatch() {
    let _lock = ACCOUNT_LOCK.lock().await;
    let _account = activate();
    let (tx, rx) = std::sync::mpsc::channel();
    drop(rx);
    dispatch_attachment_send_with(
        request(&[]),
        Arc::new(tokio::sync::Mutex::new(session("account-A"))),
        |_| async { panic!("empty batch must not upload") },
        |_, _, _, _, _| async { panic!("closed receiver must reject caption dispatch") },
        move |event| tx.send(event).is_ok(),
    )
    .await;
}
