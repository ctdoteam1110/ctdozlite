use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use zalo_rust::account_manager;
use zalo_rust::gui::WorkerCmd;
use zalo_rust::scheduler::{
    self, ScheduledClaimReleases, ScheduledDispatchScope, MAX_DEFERRED_RELEASE_ATTEMPTS_PER_PASS,
};
use zalo_rust::session::{LoginInfo, Session};
use zalo_rust::storage_manager::{attachment_download_dir, write_unique_file_atomic};

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "ctdz-account-download-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).expect("create isolated scratch directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn session_for(uin: &str) -> Session {
    let mut session = Session::new(false, false, false).expect("create offline session");
    session.login = Some(LoginInfo {
        uin: uin.into(),
        ..Default::default()
    });
    session
}

// Account activation is process-global, so these tests must share one serialized lifetime.
static ACCOUNT_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct ActiveAccountGuard {
    _lock: tokio::sync::MutexGuard<'static, ()>,
    previous_uin: String,
}

impl ActiveAccountGuard {
    async fn new(uin: &str) -> Self {
        let lock = ACCOUNT_TEST_LOCK.lock().await;
        let previous_uin = account_manager::active_uin();
        account_manager::set_active_uin(uin);
        Self {
            _lock: lock,
            previous_uin,
        }
    }
}

impl Drop for ActiveAccountGuard {
    fn drop(&mut self) {
        account_manager::set_active_uin(&self.previous_uin);
    }
}

fn scheduled_message(db: &str, recipient: &str) -> scheduler::ScheduledMessage {
    scheduler::schedule_message(
        db,
        recipient,
        "Test recipient",
        false,
        "Only the originating account may send this",
        1001,
        1000,
    )
    .unwrap()
}

#[tokio::test]
async fn scheduled_claims_remain_pending_when_waited_session_changes_accounts() {
    let _account = ActiveAccountGuard::new("account-A").await;
    let scratch = ScratchDir::new();
    let db = scratch.path().join("account-A.db");
    let db = db.to_str().unwrap();
    let scope = ScheduledDispatchScope::capture();
    let item = scheduled_message(db, "recipient-A");
    let due = scheduler::claim_due_scheduled_messages(db, 1002).unwrap();
    assert_eq!(due.len(), 1);
    let shared = std::sync::Arc::new(tokio::sync::Mutex::new(session_for("account-A")));
    let mut switch_guard = shared.lock().await;
    let waiting_session = shared.clone();
    let check = tokio::spawn(async move {
        let session = waiting_session.lock().await.clone();
        scope.matches_session(&session)
    });
    tokio::task::yield_now().await;
    account_manager::set_active_uin("account-B");
    *switch_guard = session_for("account-B");
    drop(switch_guard);
    assert!(
        !check.await.unwrap(),
        "a replacement account must not send account A's claimed text"
    );
    let mut releases = ScheduledClaimReleases::default();
    releases.defer_unstarted(db, &item);
    assert_eq!(releases.retry_pending(), 1);
    assert!(releases.is_empty());
    let remaining = scheduler::list_pending_scheduled(db, None).unwrap();
    assert_eq!(remaining[0].status, "pending");
    assert_eq!(remaining[0].thread_id, "recipient-A");
    assert_eq!(remaining[0].text, item.text);
    account_manager::set_active_uin("account-A");
    assert_eq!(
        scheduler::claim_due_scheduled_messages(db, 1003)
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn submitted_scope_rejects_session_when_account_differs() {
    let _account = ActiveAccountGuard::new("account-B").await;
    let scope_b = ScheduledDispatchScope::capture();
    assert!(scope_b.matches_session(&session_for("account-B")));
    assert!(
        !ScheduledDispatchScope::capture_for_account("account-A")
            .matches_session(&session_for("account-B")),
        "a delayed attachment command must retain its originating account"
    );
}

#[tokio::test]
async fn submitted_scope_rejects_batch_when_same_account_is_reactivated() {
    let _account = ActiveAccountGuard::new("account-B").await;
    let scope_b = ScheduledDispatchScope::capture();
    account_manager::set_active_uin("account-A");
    account_manager::set_active_uin("account-B");
    assert!(
        !scope_b.matches_session(&session_for("account-B")),
        "switching away and back invalidates an old batch"
    );
}

#[tokio::test]
async fn attachment_batch_scope_rejects_remaining_sends_when_account_switches() {
    let _account = ActiveAccountGuard::new("account-A").await;
    let batch_scope = ScheduledDispatchScope::capture_for_account("account-A");
    let batch_session = session_for("account-A");
    assert!(batch_scope.matches_session(&batch_session));
    account_manager::set_active_uin("account-B");
    assert!(
        !batch_scope.matches_session(&batch_session),
        "switching after one attachment prevents dispatch of the remaining batch and caption"
    );
    assert!(!batch_scope.matches_session(&session_for("account-B")));
}

#[tokio::test]
async fn queued_attachment_command_retains_scope_when_account_is_reactivated() {
    let _account = ActiveAccountGuard::new("account-A").await;
    let (command_tx, mut command_rx) = tokio::sync::mpsc::unbounded_channel();
    assert!(command_tx
        .send(WorkerCmd::SendAttachments {
            admission: zalo_rust::gui::try_reserve_attachment_send().unwrap(),
            lifetime: zalo_rust::gui::AttachmentSendLifetime::capture("account-A"),
            scope: ScheduledDispatchScope::capture_for_account("account-A"),
            to_id: "recipient-A".into(),
            is_group: false,
            paths: vec![PathBuf::from("attachment-A.txt")],
            caption: "Account A caption".into(),
            original_hd: false,
        })
        .is_ok());
    account_manager::set_active_uin("account-B");
    account_manager::set_active_uin("account-A");
    let WorkerCmd::SendAttachments { scope, .. } = command_rx.recv().await.unwrap() else {
        panic!("expected queued attachment command");
    };
    assert_eq!(scope.account_uin(), "account-A");
    assert!(
        !scope.matches_session(&session_for("account-A")),
        "a command delayed in the queue must not adopt a later activation of account A"
    );
    assert!(ScheduledDispatchScope::capture_for_account("account-A")
        .matches_session(&session_for("account-A")));
}

#[tokio::test]
async fn failed_claim_release_retries_original_database_when_account_changes() {
    let _account = ActiveAccountGuard::new("account-A").await;
    let scratch = ScratchDir::new();
    let db_a_path = scratch.path().join("account-A.db");
    let db_a = db_a_path.to_str().unwrap();
    let db_b_path = scratch.path().join("account-B.db");
    let db_b = db_b_path.to_str().unwrap();
    let item_a = scheduled_message(db_a, "recipient-A");
    let active_a = scheduled_message(db_a, "recipient-active-A");
    let item_b = scheduled_message(db_b, "recipient-B");
    assert_eq!(
        item_a.id, item_b.id,
        "IDs are local to each account database"
    );
    assert_eq!(
        scheduler::claim_due_scheduled_messages(db_a, 1002)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        scheduler::claim_due_scheduled_messages(db_b, 1002)
            .unwrap()
            .len(),
        1
    );

    // A real failed SQLite UPDATE makes the retry path deterministic without a timing race.
    let conn = rusqlite::Connection::open(db_a).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER reject_claim_release
         BEFORE UPDATE OF status ON scheduled_messages
         WHEN OLD.status = 'sending' AND NEW.status = 'pending'
         BEGIN SELECT RAISE(FAIL, 'injected release write failure'); END;",
    )
    .unwrap();
    let mut releases = ScheduledClaimReleases::default();
    releases.defer_unstarted(db_a, &item_a);
    releases.defer_unstarted(db_a, &item_a);
    assert_eq!(releases.pending_count(), 1);
    assert_eq!(releases.retry_pending(), 0);
    assert_eq!(releases.pending_count(), 1);
    assert_eq!(
        scheduler::list_pending_scheduled(db_a, None).unwrap()[0].status,
        "sending"
    );

    account_manager::set_active_uin("");
    assert_eq!(releases.retry_pending(), 0);
    assert_eq!(releases.pending_count(), 1);

    account_manager::set_active_uin("account-B");
    conn.execute_batch("DROP TRIGGER reject_claim_release;")
        .unwrap();
    assert_eq!(releases.retry_pending(), 1);
    assert!(releases.is_empty());
    let restored = scheduler::list_pending_scheduled(db_a, None).unwrap();
    assert_eq!(restored[0].status, "pending");
    assert_eq!(restored[0].thread_id, "recipient-A");
    assert_eq!(restored[1].id, active_a.id);
    assert_eq!(restored[1].status, "sending");
    assert_eq!(
        scheduler::list_pending_scheduled(db_b, None).unwrap()[0].status,
        "sending"
    );
    assert_eq!(
        scheduler::claim_due_scheduled_messages(db_a, 1003)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn release_retries_discard_claims_when_completed_canceled_or_pending() {
    let scratch = ScratchDir::new();
    let db_path = scratch.path().join("scheduler.db");
    let db = db_path.to_str().unwrap();
    let completed = scheduled_message(db, "recipient-completed");
    let canceled = scheduled_message(db, "recipient-canceled");
    let pending = scheduled_message(db, "recipient-pending");
    assert_eq!(
        scheduler::claim_due_scheduled_messages(db, 1002)
            .unwrap()
            .len(),
        3
    );
    let mut releases = ScheduledClaimReleases::default();
    for item in [&completed, &canceled, &pending] {
        releases.defer_unstarted(db, item);
    }
    scheduler::mark_scheduled_sent(db, completed.id).unwrap();
    assert!(scheduler::cancel_scheduled_message(db, canceled.id).unwrap());
    assert!(scheduler::release_claimed_scheduled_message(db, pending.id).unwrap());
    assert_eq!(releases.retry_pending(), 0);
    assert!(releases.is_empty());
    let remaining = scheduler::list_pending_scheduled(db, None).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, pending.id);
    assert_eq!(remaining[0].status, "pending");
    assert!(!scheduler::release_claimed_scheduled_message(db, completed.id).unwrap());
    scheduler::mark_scheduled_sent(db, pending.id).unwrap();
    assert!(scheduler::list_pending_scheduled(db, None)
        .unwrap()
        .is_empty());
}

#[test]
fn release_retries_preserve_locked_claims_when_another_database_is_writable() {
    let scratch = ScratchDir::new();
    let locked_path = scratch.path().join("a-locked.db");
    let locked_db = locked_path.to_str().unwrap();
    let ready_path = scratch.path().join("b-ready.db");
    let ready_db = ready_path.to_str().unwrap();
    let locked_items = [
        scheduled_message(locked_db, "recipient-locked-1"),
        scheduled_message(locked_db, "recipient-locked-2"),
    ];
    let ready_item = scheduled_message(ready_db, "recipient-ready");
    scheduler::claim_due_scheduled_messages(locked_db, 1002).unwrap();
    scheduler::claim_due_scheduled_messages(ready_db, 1002).unwrap();
    let lock = rusqlite::Connection::open(locked_db).unwrap();
    lock.execute_batch("PRAGMA journal_mode = WAL; BEGIN IMMEDIATE;")
        .unwrap();
    let mut releases = ScheduledClaimReleases::default();
    for item in &locked_items {
        releases.defer_unstarted(locked_db, item);
    }
    releases.defer_unstarted(ready_db, &ready_item);

    assert_eq!(releases.retry_pending(), 1);
    assert_eq!(releases.pending_count(), locked_items.len());
    assert_eq!(
        scheduler::list_pending_scheduled(ready_db, None).unwrap()[0].status,
        "pending"
    );
    assert!(scheduler::list_pending_scheduled(locked_db, None)
        .unwrap()
        .iter()
        .all(|item| item.status == "sending"));

    lock.execute_batch("ROLLBACK;").unwrap();
    assert_eq!(releases.retry_pending(), locked_items.len());
    assert!(releases.is_empty());
    assert!(scheduler::list_pending_scheduled(locked_db, None)
        .unwrap()
        .iter()
        .all(|item| item.status == "pending"));
}

#[test]
fn release_retries_bound_successful_attempts_when_the_queue_exceeds_one_pass() {
    let scratch = ScratchDir::new();
    let db_path = scratch.path().join("batch.db");
    let db = db_path.to_str().unwrap();
    let mut releases = ScheduledClaimReleases::default();
    for index in 0..MAX_DEFERRED_RELEASE_ATTEMPTS_PER_PASS + 2 {
        let item = scheduled_message(db, &format!("recipient-{index}"));
        releases.defer_unstarted(db, &item);
    }
    scheduler::claim_due_scheduled_messages(db, 1002).unwrap();

    assert_eq!(
        releases.retry_pending(),
        MAX_DEFERRED_RELEASE_ATTEMPTS_PER_PASS
    );
    assert_eq!(releases.pending_count(), 2);
    assert_eq!(releases.retry_pending(), 2);
    assert!(releases.is_empty());
}

#[test]
fn release_retries_rotate_past_failed_databases_when_a_later_claim_is_ready() {
    let scratch = ScratchDir::new();
    let mut locks = Vec::new();
    let mut releases = ScheduledClaimReleases::default();
    for index in 0..MAX_DEFERRED_RELEASE_ATTEMPTS_PER_PASS {
        let db_path = scratch.path().join(format!("a-locked-{index:02}.db"));
        let db = db_path.to_str().unwrap();
        let item = scheduled_message(db, "recipient-locked");
        scheduler::claim_due_scheduled_messages(db, 1002).unwrap();
        let lock = rusqlite::Connection::open(db).unwrap();
        lock.execute_batch("PRAGMA journal_mode = WAL; BEGIN IMMEDIATE;")
            .unwrap();
        locks.push(lock);
        releases.defer_unstarted(db, &item);
    }
    let ready_path = scratch.path().join("b-ready.db");
    let ready_db = ready_path.to_str().unwrap();
    let ready_item = scheduled_message(ready_db, "recipient-ready");
    scheduler::claim_due_scheduled_messages(ready_db, 1002).unwrap();
    releases.defer_unstarted(ready_db, &ready_item);

    assert_eq!(releases.retry_pending(), 0);
    assert_eq!(
        releases.pending_count(),
        MAX_DEFERRED_RELEASE_ATTEMPTS_PER_PASS + 1
    );
    assert_eq!(releases.retry_pending(), 1);
    assert_eq!(
        releases.pending_count(),
        MAX_DEFERRED_RELEASE_ATTEMPTS_PER_PASS
    );
    assert_eq!(
        scheduler::list_pending_scheduled(ready_db, None).unwrap()[0].status,
        "pending"
    );
}

#[test]
fn release_retry_does_not_recreate_a_removed_account_database() {
    let scratch = ScratchDir::new();
    let db_path = scratch.path().join("removed-account.db");
    let db = db_path.to_str().unwrap();
    let item = scheduled_message(db, "recipient-A");
    scheduler::claim_due_scheduled_messages(db, 1002).unwrap();
    let mut releases = ScheduledClaimReleases::default();
    releases.defer_unstarted(db, &item);

    std::fs::remove_file(&db_path).unwrap();

    assert_eq!(releases.retry_pending(), 0);
    assert!(releases.is_empty());
    assert!(
        !db_path.exists(),
        "a deleted account's database stays deleted"
    );
}

#[test]
fn release_retry_does_not_recreate_a_removed_scheduler_table() {
    let scratch = ScratchDir::new();
    let db_path = scratch.path().join("removed-scheduler.db");
    let db = db_path.to_str().unwrap();
    let item = scheduled_message(db, "recipient-A");
    scheduler::claim_due_scheduled_messages(db, 1002).unwrap();
    let mut releases = ScheduledClaimReleases::default();
    releases.defer_unstarted(db, &item);
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute_batch("DROP TABLE scheduled_messages;")
        .unwrap();

    assert_eq!(releases.retry_pending(), 0);
    assert!(releases.is_empty());
    let table_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'scheduled_messages'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(table_count, 0);
}

#[test]
fn release_retry_does_not_reset_a_new_claim_when_a_replaced_database_reuses_its_id() {
    let scratch = ScratchDir::new();
    let db_path = scratch.path().join("replaced-account.db");
    let db = db_path.to_str().unwrap();
    let original = scheduled_message(db, "recipient-A");
    scheduler::claim_due_scheduled_messages(db, 1002).unwrap();
    let mut releases = ScheduledClaimReleases::default();
    releases.defer_unstarted(db, &original);
    std::fs::remove_file(&db_path).unwrap();

    let replacement = scheduler::schedule_message(
        db,
        &original.thread_id,
        &original.thread_name,
        original.is_group,
        &original.text,
        2001,
        2000,
    )
    .unwrap();
    assert_eq!(replacement.id, original.id);
    scheduler::claim_due_scheduled_messages(db, 2002).unwrap();

    assert_eq!(releases.retry_pending(), 0);
    assert!(releases.is_empty());
    let remaining = scheduler::list_pending_scheduled(db, None).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, replacement.id);
    assert_eq!(remaining[0].created_at, 2000);
    assert_eq!(remaining[0].deliver_at, 2001);
    assert_eq!(remaining[0].status, "sending");
}

#[test]
fn download_destinations_remain_isolated_when_accounts_use_the_same_directory() {
    let scratch = ScratchDir::new();
    let chosen = scratch.path().join("Chosen downloads");
    let chosen_str = chosen.to_str().unwrap();
    let account_a = attachment_download_dir(chosen_str, "account-A").unwrap();
    let account_b = attachment_download_dir(chosen_str, "account-B").unwrap();
    assert_eq!(account_a, chosen.join("account-A"));
    assert_eq!(account_b, chosen.join("account-B"));
    let name = "report.pdf";
    let (first_name, first_path) = write_unique_file_atomic(&account_a, name, b"A first").unwrap();
    let (other_name, other_path) = write_unique_file_atomic(&account_b, name, b"B first").unwrap();
    assert_eq!(first_name, "report.pdf");
    assert_eq!(other_name, "report.pdf");
    assert_eq!(std::fs::read(&first_path).unwrap(), b"A first");
    assert_eq!(std::fs::read(&other_path).unwrap(), b"B first");
    assert_eq!(Path::new(&first_path).parent(), Some(account_a.as_path()));
    assert_eq!(Path::new(&other_path).parent(), Some(account_b.as_path()));
}

#[test]
fn download_names_and_contents_are_preserved_when_a_filename_collides() {
    let scratch = ScratchDir::new();
    let chosen = scratch.path().join("Chosen downloads");
    let account_a = attachment_download_dir(chosen.to_str().unwrap(), "account-A").unwrap();
    let name = zalo_rust::chat::resolve_attachment_file_name(Some("report.pdf (128 KB)"), "", "");
    let (first_name, first_path) = write_unique_file_atomic(&account_a, &name, b"A first").unwrap();
    let (second_name, second_path) =
        write_unique_file_atomic(&account_a, &name, b"A second").unwrap();
    assert_eq!(first_name, "report.pdf");
    assert_eq!(second_name, "report (1).pdf");
    assert_eq!(std::fs::read(&first_path).unwrap(), b"A first");
    assert_eq!(std::fs::read(&second_path).unwrap(), b"A second");
}

#[test]
fn download_paths_remain_contained_when_names_or_account_ids_attempt_traversal() {
    let scratch = ScratchDir::new();
    let chosen = scratch.path().join("Chosen downloads");
    let chosen_str = chosen.to_str().unwrap();
    let account_a = attachment_download_dir(chosen_str, "account-A").unwrap();
    let hostile =
        zalo_rust::chat::resolve_attachment_file_name(Some("../outside\\file.pdf"), "", "");
    let (_, hostile_path) = write_unique_file_atomic(&account_a, &hostile, b"safe").unwrap();
    assert_eq!(Path::new(&hostile_path).parent(), Some(account_a.as_path()));
    assert!(attachment_download_dir(chosen_str, "../other-account").is_err());
    assert!(attachment_download_dir(chosen_str, "").is_err());
}
