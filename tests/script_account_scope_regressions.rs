use std::sync::Mutex;

use zalo_rust::account_manager;
use zalo_rust::gui::{script_send_command, WorkerCmd};
use zalo_rust::scheduler::ScheduledDispatchScope;
use zalo_rust::thread_script::OutboxMsg;

static ACCOUNT_LOCK: Mutex<()> = Mutex::new(());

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
fn script_outbox_keeps_its_scope_when_activation_is_current() {
    let _lock = ACCOUNT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _account = AccountGuard::activate("script-account-a");
    let scope = ScheduledDispatchScope::capture();

    let command = script_send_command(
        &scope,
        OutboxMsg {
            thread_id: "script-thread-a".into(),
            text: "script output".into(),
        },
        true,
    )
    .expect("a current script run can enqueue its outbox");

    let WorkerCmd::SendMessage {
        scope: command_scope,
        to_id,
        text,
        is_group,
        from_script,
    } = command
    else {
        panic!("script outbox must use the standard message command");
    };
    assert!(command_scope.matches_account("script-account-a"));
    assert_eq!(to_id, "script-thread-a");
    assert_eq!(text, "script output");
    assert!(is_group);
    assert!(from_script);
}

#[test]
fn script_outbox_is_rejected_when_account_switches() {
    let _lock = ACCOUNT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _account = AccountGuard::activate("script-account-a");
    let scope = ScheduledDispatchScope::capture();

    account_manager::set_active_uin("script-account-b");

    assert!(script_send_command(
        &scope,
        OutboxMsg {
            thread_id: "script-thread-a".into(),
            text: "must stay with A".into(),
        },
        false,
    )
    .is_none());
}

#[test]
fn old_script_outbox_stays_stale_when_account_returns() {
    let _lock = ACCOUNT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _account = AccountGuard::activate("script-account-a");
    let old_scope = ScheduledDispatchScope::capture();

    account_manager::set_active_uin("script-account-b");
    account_manager::set_active_uin("script-account-a");

    assert!(script_send_command(
        &old_scope,
        OutboxMsg {
            thread_id: "script-thread-a".into(),
            text: "old activation".into(),
        },
        false,
    )
    .is_none());

    let new_scope = ScheduledDispatchScope::capture();
    assert!(script_send_command(
        &new_scope,
        OutboxMsg {
            thread_id: "script-thread-a".into(),
            text: "new activation".into(),
        },
        false,
    )
    .is_some());
}

#[test]
fn script_outbox_completed_before_wipe_is_rejected_when_dispatched_afterward() {
    let _lock = ACCOUNT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _account = AccountGuard::activate("script-account-a");
    let scope = ScheduledDispatchScope::capture();
    let completed_outbox = OutboxMsg {
        thread_id: "script-thread-a".into(),
        text: "must not send after history wipe".into(),
    };

    {
        let _wipe = account_manager::begin_local_data_wipe("script-account-a")
            .expect("acquire account lifecycle gate");
    }

    assert!(script_send_command(&scope, completed_outbox, false).is_none());
}

#[test]
fn deleting_another_accounts_data_keeps_current_account_work_valid() {
    let _lock = ACCOUNT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _account = AccountGuard::activate("script-account-a");
    let current_scope = ScheduledDispatchScope::capture();
    let queued_send = OutboxMsg {
        thread_id: "script-thread-a".into(),
        text: "still belongs to account A".into(),
    };

    let directory = tempfile::tempdir().expect("temporary account directory");
    account_manager::delete_saved_account_in(directory.path(), "script-account-b")
        .expect("delete inactive account B");

    assert!(current_scope.is_current_data());
    assert!(script_send_command(&current_scope, queued_send, false).is_some());
}
