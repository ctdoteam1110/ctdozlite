//! Account-bound voice delivery and cleanup of private temporary recordings.

use super::{GuiEvent, Session};

/// A recorded voice message owned by the account that submitted it.
pub struct VoiceSendRequest {
    /// Activation that is allowed to dispatch this recording.
    pub scope: crate::scheduler::ScheduledDispatchScope,
    /// Original recipient identifier.
    pub to_id: String,
    /// Whether the original recipient is a group.
    pub is_group: bool,
    /// Private temporary recording retained until dispatch completes.
    pub record: crate::audio::VoiceRecord,
}

impl Drop for VoiceSendRequest {
    fn drop(&mut self) {
        // Runtime cancellation and discarded commands also own sensitive temporary audio.
        self.record.cleanup();
    }
}

/// Dispatch a recording through the worker's session and upload implementation.
/// Reject stale activations after the session wait and bind late completions to their owner.
/// The upload callback is also the offline fault-injection boundary; dropping the request
/// removes its private recording on success, rejection, failure, or cancellation.
pub async fn dispatch_voice_send_with<F, Fut>(
    request: VoiceSendRequest,
    session: std::sync::Arc<tokio::sync::Mutex<Session>>,
    send: F,
) -> GuiEvent
where
    F: FnOnce(Session, std::path::PathBuf, String, u64) -> Fut,
    Fut:
        std::future::Future<Output = anyhow::Result<(serde_json::Value, crate::chat::ChatMessage)>>,
{
    let session = session.lock().await.clone();
    if !request.scope.matches_session(&session) {
        return GuiEvent::AccountAttachmentSendFailed {
            account_uin: request.scope.account_uin().to_string(),
            thread_id: request.to_id.clone(),
            text: String::new(),
            error: "Đã hủy gửi thoại vì tài khoản đã thay đổi.".into(),
        };
    }
    let account_uin = request.scope.account_uin().to_string();
    let result = send(
        session,
        request.record.path.clone(),
        request.record.mime.clone(),
        request.record.duration_secs,
    )
    .await;
    match result {
        Ok((_response, msg)) => GuiEvent::AccountAttachmentSent {
            account_uin,
            thread_id: request.to_id.clone(),
            msg,
        },
        Err(error) => {
            crate::logger::log_error("gui::send_voice", &error.to_string());
            GuiEvent::AccountAttachmentSendFailed {
                account_uin,
                thread_id: request.to_id.clone(),
                text: String::new(),
                error: format!("Lỗi gửi thoại: {error}"),
            }
        }
    }
}
