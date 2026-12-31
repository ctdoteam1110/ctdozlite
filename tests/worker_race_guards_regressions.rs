//! Regression tests for multi-account session-expiry scoping, storage flush before QR
//! transitions, and post-wipe ghost SQLite recreation barriers.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use zalo_rust::account_manager::{self, AccountScope};
use zalo_rust::session::{LoginInfo, Session};
use zalo_rust::store::{
    read_existing_store_under_wipe_barrier, write_store_under_wipe_barrier, DbReadAccess,
    GuardedDbRead, MessageStore,
};

static ACCOUNT_TEST_LOCK: Mutex<()> = Mutex::new(());

fn session_for_uin(uin: &str) -> Session {
    let mut s = Session::new(false, false, false).expect("session");
    s.login = Some(LoginInfo {
        uin: uin.to_string(),
        display_name: format!("User {uin}"),
        ..Default::default()
    });
    s
}

struct ActiveUinResetGuard;
impl Drop for ActiveUinResetGuard {
    fn drop(&mut self) {
        account_manager::set_active_uin("");
    }
}

struct TempDirCleanupGuard(std::path::PathBuf);
impl Drop for TempDirCleanupGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn stale_session_expiry_cannot_hijack_switched_account_in_lock() {
    let _guard = ACCOUNT_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _uin_reset = ActiveUinResetGuard;

    account_manager::set_active_uin("10001");
    let scope_a = AccountScope::current().expect("account A scope");

    account_manager::set_active_uin("20002");
    let scope_b = AccountScope::current().expect("account B scope");
    assert_ne!(scope_a.epoch, scope_b.epoch);

    let mut live_session = session_for_uin("20002");
    let qr_active = AtomicBool::new(false);
    let mut save_calls = 0usize;
    let mut commit_calls = 0usize;

    let stale_committed = live_session.try_commit_scoped_expiry(
        &scope_a,
        &qr_active,
        |_| save_calls += 1,
        || commit_calls += 1,
    );
    assert!(!stale_committed, "stale expiry for A must not hijack B");
    assert_eq!(save_calls, 0);
    assert_eq!(commit_calls, 0);
    assert!(!qr_active.load(Ordering::SeqCst));
    assert!(!live_session.is_expired_marked());
    assert_eq!(
        live_session.login.as_ref().map(|l| l.uin.as_str()),
        Some("20002")
    );

    let live_committed = live_session.try_commit_scoped_expiry(
        &scope_b,
        &qr_active,
        |_| save_calls += 1,
        || commit_calls += 1,
    );
    assert!(live_committed, "expiry matching active B must commit");
    assert_eq!(save_calls, 1);
    assert_eq!(commit_calls, 1);
    assert!(
        !qr_active.load(Ordering::SeqCst),
        "expiry commit must not pre-set QR_LOGIN_ACTIVE before cooldown check"
    );
    assert!(live_session.is_expired_marked());
    assert!(live_session.login.is_none());

    let duplicate_committed = live_session.try_commit_scoped_expiry(
        &scope_b,
        &qr_active,
        |_| save_calls += 1,
        || commit_calls += 1,
    );
    assert!(!duplicate_committed, "second expiry commit must be rejected");
    assert_eq!(save_calls, 1);
    assert_eq!(commit_calls, 1);

    // Control: when QR login is already active, even a matching scope must be rejected.
    let mut live_with_qr = session_for_uin("20002");
    qr_active.store(true, Ordering::SeqCst);
    assert!(!live_with_qr.try_commit_scoped_expiry(
        &scope_b,
        &qr_active,
        |_| save_calls += 1,
        || commit_calls += 1,
    ));
    assert_eq!(save_calls, 1);
    assert_eq!(commit_calls, 1);

    account_manager::set_active_uin("");
}

#[test]
fn stale_same_account_previous_epoch_cannot_hijack_after_roundtrip_switch() {
    let _guard = ACCOUNT_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _uin_reset = ActiveUinResetGuard;

    account_manager::set_active_uin("30003");
    let scope_a_old = AccountScope::current().expect("first A activation");

    account_manager::set_active_uin("40004");
    account_manager::set_active_uin("30003");
    let scope_a_new = AccountScope::current().expect("second A activation");
    assert_ne!(scope_a_old.epoch, scope_a_new.epoch);

    let mut live_session = session_for_uin("30003");
    let qr_active = AtomicBool::new(false);
    let mut saved = false;
    let mut committed_cb = false;

    assert!(
        !live_session.try_commit_scoped_expiry(
            &scope_a_old,
            &qr_active,
            |_| saved = true,
            || committed_cb = true,
        ),
        "ABA stale epoch for same UIN must not expire fresh activation"
    );
    assert!(!saved && !committed_cb);
    assert!(!qr_active.load(Ordering::SeqCst));
    assert_eq!(
        live_session.login.as_ref().map(|l| l.uin.as_str()),
        Some("30003")
    );
    assert!(!scope_a_old.applies_to_logged_in_session(true, "30003", scope_a_new.epoch));
    assert!(scope_a_new.applies_to_logged_in_session(true, "30003", scope_a_new.epoch));

    account_manager::set_active_uin("");
}

#[test]
fn account_scope_rejects_empty_uin_and_mismatched_gui_states() {
    let _guard = ACCOUNT_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _uin_reset = ActiveUinResetGuard;

    assert!(AccountScope::new("", 1).is_none());
    let scope = AccountScope::new("10001", 7).expect("valid scope");
    assert!(scope.applies_to_logged_in_session(true, "10001", 7));
    assert!(!scope.applies_to_logged_in_session(false, "10001", 7));
    assert!(!scope.applies_to_logged_in_session(true, "20002", 7));
    assert!(!scope.applies_to_logged_in_session(true, "10001", 8));

    // Offline saved-history open -> worker re-logins U at E then expires immediately (ACTIVE_UIN="" at E+1):
    // applies_to_gui_expiry must recover UI for U even if GUI still holds an older epoch.
    account_manager::set_active_uin("10001");
    let live_scope = AccountScope::current().expect("scope");
    account_manager::set_active_uin("");
    assert!(live_scope.applies_to_gui_expiry(true, "10001", live_scope.epoch - 1, false));
    assert!(live_scope.applies_to_gui_expiry(true, "20002", live_scope.epoch - 1, true));
    assert!(!live_scope.applies_to_gui_expiry(true, "20002", live_scope.epoch - 1, false));
    assert!(!live_scope.applies_to_gui_expiry(false, "10001", live_scope.epoch - 1, false));

    // Control: once another account B activates, the old expiry no longer applies.
    account_manager::set_active_uin("20002");
    assert!(!live_scope.applies_to_gui_expiry(true, "10001", live_scope.epoch - 1, false));
    assert!(!live_scope.applies_to_gui_expiry(true, "20002", live_scope.epoch - 1, true));
}

#[test]
fn wipe_barrier_prevents_post_wipe_ghost_db_recreation_on_read_and_write() {
    let _guard = ACCOUNT_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _uin_reset = ActiveUinResetGuard;

    let tmp_dir = TempDirCleanupGuard(std::env::temp_dir().join(format!(
        "ctdozlite_wipe_barrier_test_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    )));
    std::fs::create_dir_all(&tmp_dir.0).expect("create temp dir");
    let db_file = tmp_dir.0.join("acc_10001.db");
    let db_path = db_file.to_string_lossy().to_string();

    account_manager::set_active_uin("10001");
    let scope_a = AccountScope::current().expect("scope A");
    let wipe_gate = Mutex::new(());
    let wipe_gen = AtomicU64::new(0);

    {
        let mut store = MessageStore::open(&db_path).expect("seed store");
        store.ensure_storage_owner("10001").expect("set owner");
    }
    assert!(db_file.exists());

    // Simulate WipeLocalData: acquire gate, bump wipe_gen, remove DB files.
    {
        let _lock = wipe_gate.lock().unwrap_or_else(|e| e.into_inner());
        wipe_gen.fetch_add(1, Ordering::SeqCst);
        std::fs::remove_file(&db_file).expect("remove db");
        let _ = std::fs::remove_file(format!("{db_path}-wal"));
        let _ = std::fs::remove_file(format!("{db_path}-shm"));
    }
    assert!(!db_file.exists());

    // Pre-wipe read task (expected_wipe_gen = 0) must bail as Stale and NOT recreate db_file.
    let stale_read = read_existing_store_under_wipe_barrier(
        &wipe_gate,
        &wipe_gen,
        0,
        &scope_a,
        DbReadAccess::ActiveOnly,
        &db_path,
        |_store| Ok(1usize),
    )
    .expect("guarded stale read");
    assert_eq!(stale_read, GuardedDbRead::Stale);
    assert!(
        !db_file.exists(),
        "stale pre-wipe DB read must not recreate a ghost DB file"
    );

    // Post-wipe read task (expected_wipe_gen = 1) on missing DB must report MissingDb without creating a file.
    let missing_read = read_existing_store_under_wipe_barrier(
        &wipe_gate,
        &wipe_gen,
        1,
        &scope_a,
        DbReadAccess::ActiveOnly,
        &db_path,
        |_store| Ok(1usize),
    )
    .expect("guarded missing read");
    assert_eq!(missing_read, GuardedDbRead::MissingDb);
    assert!(
        !db_file.exists(),
        "read-only query on wiped DB must not create an empty DB file"
    );

    // Stale write (expected_wipe_gen = 0) must bail without recreating db_file.
    let stale_write = write_store_under_wipe_barrier(
        &wipe_gate,
        &wipe_gen,
        0,
        &scope_a,
        &db_path,
        |_store| Ok(()),
    )
    .expect("guarded stale write");
    assert!(!stale_write);
    assert!(!db_file.exists());

    // Switch to account B: old scope_a write even with wipe_gen = 1 must bail without creating db_file.
    account_manager::set_active_uin("20002");
    let switched_write = write_store_under_wipe_barrier(
        &wipe_gate,
        &wipe_gen,
        1,
        &scope_a,
        &db_path,
        |_store| Ok(()),
    )
    .expect("guarded switched write");
    assert!(!switched_write);
    assert!(!db_file.exists());

    // Control case: legitimate post-wipe write for current account creates DB, and read loads it.
    account_manager::set_active_uin("10001");
    let scope_a_fresh = AccountScope::current().expect("fresh scope A");
    let legit_write = write_store_under_wipe_barrier(
        &wipe_gate,
        &wipe_gen,
        1,
        &scope_a_fresh,
        &db_path,
        |_store| Ok(()),
    )
    .expect("legit post-wipe write");
    assert!(legit_write);
    assert!(db_file.exists());

    let loaded_read = read_existing_store_under_wipe_barrier(
        &wipe_gate,
        &wipe_gen,
        1,
        &scope_a_fresh,
        DbReadAccess::ActiveOnly,
        &db_path,
        |_store| Ok(42usize),
    )
    .expect("loaded read");
    assert_eq!(loaded_read, GuardedDbRead::Loaded(42));

    // Signed-out offline saved-history read (`ActiveOrSignedOut`) succeeds at matching epoch,
    // while `ActiveOnly` rejects it and switching to B rejects both.
    account_manager::set_active_uin("");
    let offline_scope =
        AccountScope::new("10001", account_manager::account_epoch()).expect("offline scope");
    assert_eq!(
        read_existing_store_under_wipe_barrier(
            &wipe_gate,
            &wipe_gen,
            1,
            &offline_scope,
            DbReadAccess::ActiveOnly,
            &db_path,
            |_store| Ok(99usize),
        )
        .expect("active-only signed-out read"),
        GuardedDbRead::Stale
    );
    assert_eq!(
        read_existing_store_under_wipe_barrier(
            &wipe_gate,
            &wipe_gen,
            1,
            &offline_scope,
            DbReadAccess::ActiveOrSignedOut,
            &db_path,
            |_store| Ok(99usize),
        )
        .expect("offline saved-history read"),
        GuardedDbRead::Loaded(99)
    );
    account_manager::set_active_uin("20002");
    assert_eq!(
        read_existing_store_under_wipe_barrier(
            &wipe_gate,
            &wipe_gen,
            1,
            &offline_scope,
            DbReadAccess::ActiveOrSignedOut,
            &db_path,
            |_store| Ok(99usize),
        )
        .expect("cross-account offline read"),
        GuardedDbRead::Stale
    );
}

#[test]
fn worker_and_gui_enforce_scoped_expiry_flush_and_wipe_barrier_wiring() {
    let worker = std::fs::read_to_string("src/gui/worker.rs")
        .expect("worker.rs")
        .replace("\r\n", "\n");
    let gui = std::fs::read_to_string("src/gui.rs")
        .expect("gui.rs")
        .replace("\r\n", "\n");

    assert_eq!(
        worker.matches(".mark_expired()").count(),
        0,
        "worker.rs must commit session expiry exclusively via Session::try_commit_scoped_expiry"
    );
    assert_eq!(
        worker.matches("try_commit_scoped_expiry(").count(),
        1,
        "worker.rs must have one centralized lock-verified expiry commit path"
    );

    let qr_arm_start = worker
        .find("WorkerCmd::BeginAddAccount | WorkerCmd::RequestQr(_) => {")
        .expect("RequestQr arm");
    let qr_arm_end = worker[qr_arm_start..]
        .find("current_qr_task = Some(handle);")
        .expect("RequestQr arm end");
    let qr_arm = &worker[qr_arm_start..qr_arm_start + qr_arm_end];
    let flush_pos = qr_arm
        .find("flush_storage_writer(&persist_tx).await")
        .expect("flush before activate_account");
    let activate_pos = qr_arm
        .find("activate_account(\"\")")
        .expect("activate_account clear");
    assert!(
        flush_pos < activate_pos,
        "RequestQr/BeginAddAccount must flush storage writer BEFORE clearing active account"
    );

    assert!(
        gui.contains("GuiEvent::SessionExpired { scope, reason } => {")
            && gui.contains("scope.applies_to_gui_expiry("),
        "GUI SessionExpired handler must validate AccountScope before logging out active UI"
    );

    let login_arm_start = gui
        .find("GuiEvent::LoginSuccess {")
        .expect("LoginSuccess arm");
    let login_arm_end = gui[login_arm_start + 1..]
        .find("\n                GuiEvent::")
        .map(|off| off + 1)
        .expect("LoginSuccess arm end");
    let login_arm = &gui[login_arm_start..login_arm_start + login_arm_end];
    assert!(
        login_arm.contains("account_epoch() != epoch") && !login_arm.contains("set_active_uin("),
        "GUI LoginSuccess must gate on epoch and never resurrect ACTIVE_UIN"
    );

    let switch_arm_start = gui
        .find("GuiEvent::AccountSwitched {")
        .expect("AccountSwitched arm");
    let switch_arm_end = gui[switch_arm_start + 1..]
        .find("\n                GuiEvent::")
        .map(|off| off + 1)
        .expect("AccountSwitched arm end");
    let switch_arm = &gui[switch_arm_start..switch_arm_start + switch_arm_end];
    assert!(
        switch_arm.contains("account_epoch() != epoch") && !switch_arm.contains("set_active_uin("),
        "GUI AccountSwitched must gate on epoch and never call set_active_uin"
    );

    assert!(
        worker.matches("read_existing_store_under_wipe_barrier(").count() >= 2,
        "LoadLocalHistory and LoadGroupHistory reads must use read_existing_store_under_wipe_barrier"
    );
    assert!(
        worker.matches("write_store_under_wipe_barrier(").count() >= 1,
        "LoadGroupHistory write must use write_store_under_wipe_barrier"
    );
}
