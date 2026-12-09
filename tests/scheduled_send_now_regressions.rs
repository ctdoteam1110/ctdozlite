use std::sync::{Arc, Barrier};

use zalo_rust::scheduler::{self, ScheduledMessage};

fn schedule(db: &str, at: i64) -> ScheduledMessage {
    scheduler::schedule_message(
        db,
        "recipient-A",
        "Synthetic recipient",
        false,
        "Original scheduled text",
        at,
        1000,
    )
    .unwrap()
}

#[test]
fn send_now_keeps_original_payload_for_the_single_scheduler_sender() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch.path().join("scheduler.db");
    let db = db.to_str().unwrap();
    let item = schedule(db, 2000);
    assert!(scheduler::expedite_scheduled_message(db, item.id, 1100).unwrap());
    let claimed = scheduler::claim_due_scheduled_messages(db, 1100).unwrap();
    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed[0].thread_id, item.thread_id);
    assert_eq!(claimed[0].text, item.text);
    assert!(scheduler::claim_due_scheduled_messages(db, 2000)
        .unwrap()
        .is_empty());
}

#[test]
fn send_now_does_not_resubmit_a_message_already_claimed_by_the_poller() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch.path().join("scheduler.db");
    let db = db.to_str().unwrap();
    let item = schedule(db, 1100);
    assert_eq!(
        scheduler::claim_due_scheduled_messages(db, 1100)
            .unwrap()
            .len(),
        1
    );
    assert!(!scheduler::expedite_scheduled_message(db, item.id, 1101).unwrap());
    let pending = scheduler::list_pending_scheduled(db, None).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].status, "sending");
    assert!(scheduler::claim_due_scheduled_messages(db, 2000)
        .unwrap()
        .is_empty());
}

#[test]
fn concurrent_send_now_and_poller_claim_have_only_one_dispatch_owner() {
    for _ in 0..12 {
        let scratch = tempfile::tempdir().unwrap();
        let db = scratch
            .path()
            .join("scheduler.db")
            .to_str()
            .unwrap()
            .to_string();
        let item = schedule(&db, 1100);
        let barrier = Arc::new(Barrier::new(2));
        let expedite_db = db.clone();
        let expedite_barrier = barrier.clone();
        let expedite = std::thread::spawn(move || {
            expedite_barrier.wait();
            scheduler::expedite_scheduled_message(&expedite_db, item.id, 1100).unwrap()
        });
        barrier.wait();
        let first = scheduler::claim_due_scheduled_messages(&db, 1100).unwrap();
        expedite.join().unwrap();
        let second = scheduler::claim_due_scheduled_messages(&db, 1100).unwrap();
        assert_eq!(
            first.len() + second.len(),
            1,
            "one row must have only one network dispatch owner"
        );
    }
}

#[test]
fn send_now_retries_failed_row_without_deleting_its_payload() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch.path().join("scheduler.db");
    let db = db.to_str().unwrap();
    let item = schedule(db, 2000);
    scheduler::mark_scheduled_failed(db, item.id, "synthetic rejection").unwrap();
    assert!(scheduler::expedite_scheduled_message(db, item.id, 1100).unwrap());
    let due = scheduler::claim_due_scheduled_messages(db, 1100).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].text, item.text);
    assert!(due[0].error_msg.is_empty());
}

#[test]
fn send_now_write_failure_keeps_original_schedule_for_retry() {
    let scratch = tempfile::tempdir().unwrap();
    let db = scratch.path().join("scheduler.db");
    let db = db.to_str().unwrap();
    let item = schedule(db, 2000);
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER reject_send_now BEFORE UPDATE ON scheduled_messages
         BEGIN SELECT RAISE(FAIL, 'injected send-now failure'); END;",
    )
    .unwrap();
    assert!(scheduler::expedite_scheduled_message(db, item.id, 1100).is_err());
    let pending = scheduler::list_pending_scheduled(db, None).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].deliver_at, item.deliver_at);
    assert_eq!(pending[0].status, "pending");
}

#[test]
fn send_now_does_not_recreate_a_removed_account_database() {
    let scratch = tempfile::tempdir().unwrap();
    let db_path = scratch.path().join("removed-account.db");
    let db = db_path.to_str().unwrap();
    let item = schedule(db, 2000);
    std::fs::remove_file(&db_path).unwrap();
    assert!(scheduler::expedite_scheduled_message(db, item.id, 1100).is_err());
    assert!(!db_path.exists());
}
