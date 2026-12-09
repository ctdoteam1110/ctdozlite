//! Shared admission for script outboxes owned by their original account activation.

use super::WorkerCmd;
use crate::scheduler::ScheduledDispatchScope;
use crate::thread_script::OutboxMsg;

/// Reject stale script output before it reaches a send or failed-message history.
///
/// # Invariants
/// The command retains the script run's original account activation, so the worker can
/// reject it again if the account changes after this admission check.
pub fn script_send_command(
    scope: &ScheduledDispatchScope,
    message: OutboxMsg,
    is_group: bool,
) -> Option<WorkerCmd> {
    scope.is_current_data().then(|| WorkerCmd::SendMessage {
        scope: scope.clone(),
        to_id: message.thread_id,
        text: message.text,
        is_group,
        from_script: true,
    })
}
