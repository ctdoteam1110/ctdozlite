use std::sync::Mutex;

use zalo_rust::account_manager;
use zalo_rust::gui::{load_account_switch_snapshot_with, GuiEvent};
use zalo_rust::session::{LoginInfo, Session};
use zalo_rust::store::MessageStore;

static ACCOUNT_LOCK: Mutex<()> = Mutex::new(());

struct AccountGuard(String);

impl Drop for AccountGuard {
    fn drop(&mut self) {
        account_manager::set_active_uin(&self.0);
    }
}

fn session(uin: &str) -> Session {
    let mut session = Session::new(false, false, false).unwrap();
    session.computer_name = "synthetic-test-machine".into();
    session.login = Some(LoginInfo {
        uin: uin.into(),
        zpw_sek: "synthetic-offline-auth-value".into(),
        ..Default::default()
    });
    session
}

#[test]
fn unreadable_target_drafts_restore_session_and_survive_account_round_trip() {
    let _lock = ACCOUNT_LOCK.lock().unwrap();
    let _account = AccountGuard(account_manager::active_uin());
    let scratch = tempfile::tempdir().unwrap();
    let live = scratch.path().join("synthetic-session.json");
    let live = live.to_str().unwrap();
    let mut current = session("account-A");
    let target = session("account-B");
    let mut drafts_a = MessageStore::open(":memory:").unwrap();
    drafts_a
        .set_draft("thread-a", "private draft A", "quote-a", 1)
        .unwrap();
    let mut drafts_b = MessageStore::open(":memory:").unwrap();
    drafts_b
        .set_draft("thread-b", "private draft B", "quote-b", 2)
        .unwrap();
    // Invalid row data injects a read/decode error without touching user storage.
    drafts_b.conn.execute(
        "UPDATE drafts SET updated_at = 'injected invalid integer' WHERE thread_id = 'thread-b'", [],
    ).unwrap();
    target.save_to_file(live).unwrap();
    account_manager::set_active_uin("account-B");
    let event = load_account_switch_snapshot_with(&mut current, live, "account-B", |_| {
        Ok((Vec::new(), drafts_b.draft_snapshot()?))
    });
    assert!(
        matches!(event, GuiEvent::AccountSwitchFailed(_)),
        "failed target reads must not publish an empty or partial composer snapshot"
    );
    assert_eq!(current.login.as_ref().unwrap().uin, "account-A"); // (INV-4)
    assert_eq!(account_manager::active_uin(), "account-A");
    let mut restored = session("unrelated-account");
    restored.load_from_file(live).unwrap();
    assert_eq!(restored.login.as_ref().unwrap().uin, "account-A");
    assert_eq!(
        drafts_b.get_draft("thread-b").unwrap().text,
        "private draft B"
    );

    drafts_b
        .conn
        .execute("UPDATE drafts SET updated_at = 2", [])
        .unwrap();
    target.save_to_file(live).unwrap();
    account_manager::set_active_uin("account-B");
    let event = load_account_switch_snapshot_with(&mut current, live, "account-B", |_| {
        Ok((Vec::new(), drafts_b.draft_snapshot()?))
    });
    let GuiEvent::AccountSwitched { uin, drafts, .. } = event else {
        panic!("healthy target snapshot must switch successfully");
    };
    assert_eq!(uin, "account-B");
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].text, "private draft B");
    assert_eq!(drafts[0].reply_ref, "quote-b");

    session("account-A").save_to_file(live).unwrap();
    account_manager::set_active_uin("account-A");
    let event = load_account_switch_snapshot_with(&mut current, live, "account-A", |_| {
        Ok((Vec::new(), drafts_a.draft_snapshot()?))
    });
    let GuiEvent::AccountSwitched { uin, drafts, .. } = event else {
        panic!("returning to account A must restore its own snapshot");
    };
    assert_eq!(uin, "account-A");
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].text, "private draft A");
    assert_eq!(drafts[0].reply_ref, "quote-a");
}

#[test]
fn target_database_open_failure_rejects_switch_and_restores_previous_session() {
    let _lock = ACCOUNT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _account = AccountGuard(account_manager::active_uin());
    let scratch = tempfile::tempdir().unwrap();
    let live = scratch.path().join("synthetic-session.json");
    let live = live.to_str().unwrap();
    let mut current = session("account-A");
    session("account-B").save_to_file(live).unwrap();
    account_manager::set_active_uin("account-B");
    let unavailable = scratch.path().join("missing-parent/history.db");
    let event = load_account_switch_snapshot_with(&mut current, live, "account-B", |_| {
        let store = MessageStore::open(unavailable.to_str().unwrap())?;
        Ok((Vec::new(), store.draft_snapshot()?))
    });
    assert!(matches!(event, GuiEvent::AccountSwitchFailed(_)));
    assert_eq!(current.login.as_ref().unwrap().uin, "account-A");
    assert_eq!(account_manager::active_uin(), "account-A");
    assert!(!unavailable.exists());
}
