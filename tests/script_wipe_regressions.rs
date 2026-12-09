use tempfile::tempdir;
use zalo_rust::{
    account_manager,
    chat::Thread,
    scheduler::ScheduledDispatchScope,
    store::MessageStore,
    thread_script::{self, ScriptEvent, ThreadScript},
};

static ACCOUNT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct AccountGuard(String);

impl AccountGuard {
    fn activate(uin: &str) -> Self {
        let previous = account_manager::active_uin();
        account_manager::set_active_uin(uin);
        Self(previous)
    }
}

impl Drop for AccountGuard {
    fn drop(&mut self) {
        account_manager::set_active_uin(&self.0);
    }
}

#[test]
fn stale_script_does_not_recreate_history_after_wipe() {
    let _lock = ACCOUNT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _account = AccountGuard::activate("script-wipe-account-a");
    let directory = tempdir().expect("temporary database directory");
    let db_path = directory.path().join("history.db");
    let db_path = db_path.to_string_lossy().into_owned();
    drop(MessageStore::open(&db_path).expect("initialize account history"));

    let old_activation_scope = ScheduledDispatchScope::capture();
    account_manager::set_active_uin("script-wipe-account-b");
    account_manager::set_active_uin("script-wipe-account-a");
    assert!(
        !old_activation_scope.is_current(),
        "A → B → A must stale the old script run"
    );

    let wipe_scope = ScheduledDispatchScope::capture();

    // This models the worker's account-history wipe after it removes SQLite and sidecars.
    {
        let _wipe = account_manager::begin_local_data_wipe("script-wipe-account-a")
            .expect("acquire account lifecycle gate");
        std::fs::remove_file(&db_path).expect("wipe account history");
        let _ = std::fs::remove_file(format!("{db_path}-wal"));
        let _ = std::fs::remove_file(format!("{db_path}-shm"));
    }
    assert!(
        thread_script::with_current_data_scope(&wipe_scope, || {
            MessageStore::open(&db_path).is_ok()
        })
        .is_none(),
        "script CRUD admitted before a wipe must not reopen the deleted database"
    );
    let script = ThreadScript {
        id: 1,
        thread_id: "script-thread".into(),
        name: "stale-write".into(),
        code: "set_note(thread_id, \"stale write\"); \"done\"".into(),
        enabled: true,
        ..ThreadScript::default()
    };

    // Before the lifecycle guard, run_script ignored the stale scope and MessageStore::open
    // recreated the deleted database through these Rhai SQLite callbacks.
    let result = thread_script::run_script_scoped(
        &wipe_scope,
        &db_path,
        &[] as &[Thread],
        "script-thread",
        &script,
        &ScriptEvent::manual(),
    );
    assert!(
        !std::path::Path::new(&db_path).exists(),
        "a stale script must not recreate wiped account history"
    );
    assert!(
        result.is_err(),
        "a script from before the wipe must be rejected"
    );
}
