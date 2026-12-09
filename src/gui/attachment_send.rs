//! Account-bound attachment dispatch and recovery of work that never started.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::GuiEvent;
use crate::chat::{ChatMessage, MediaGroupLayout};
use crate::scheduler::ScheduledDispatchScope;
use crate::session::Session;

/// Maximum accepted attachment batches, including interrupted batches awaiting recovery.
pub const MAX_ATTACHMENT_SEND_BATCHES: usize = 8;

type RecoveryLifetimeRegistry =
    std::sync::Mutex<std::collections::HashMap<String, std::sync::Weak<AtomicBool>>>;

fn recovery_lifetimes() -> &'static RecoveryLifetimeRegistry {
    static LIFETIMES: std::sync::OnceLock<RecoveryLifetimeRegistry> = std::sync::OnceLock::new();
    LIFETIMES.get_or_init(Default::default)
}

/// Revocable recovery ownership that survives ordinary account switches.
#[derive(Clone)]
pub struct AttachmentSendLifetime {
    revoked: Arc<AtomicBool>,
    credential_epoch: u64,
}

impl AttachmentSendLifetime {
    /// Capture the lifetime before submitting a batch to the worker.
    pub fn capture(account_uin: &str) -> Self {
        let mut lifetimes = recovery_lifetimes()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        // Only outstanding batches retain entries; account churn cannot grow this registry.
        lifetimes.retain(|_, lifetime| lifetime.strong_count() > 0);
        let revoked = lifetimes
            .get(account_uin)
            .and_then(std::sync::Weak::upgrade)
            .unwrap_or_else(|| {
                let revoked = Arc::new(AtomicBool::new(false));
                lifetimes.insert(account_uin.to_string(), Arc::downgrade(&revoked));
                revoked
            });
        Self {
            revoked,
            credential_epoch: crate::account_manager::credential_wipe_epoch(),
        }
    }

    /// Whether explicit logout, deletion, or credential wipe still permits recovery.
    pub fn is_current(&self) -> bool {
        !self.revoked.load(Ordering::SeqCst)
            && self.credential_epoch == crate::account_manager::credential_wipe_epoch()
    }
}

/// Revoke queued and in-flight recovery when an account's local data is discarded.
pub fn revoke_account_attachment_sends(account_uin: &str) {
    let mut lifetimes = recovery_lifetimes()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(revoked) = lifetimes
        .remove(account_uin)
        .and_then(|lifetime| lifetime.upgrade())
    {
        revoked.store(true, Ordering::SeqCst);
    }
}

/// Revoke all ephemeral attachment recovery after explicit sign-out.
pub fn revoke_all_attachment_sends() {
    let mut lifetimes = recovery_lifetimes()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    for lifetime in lifetimes.drain().map(|(_, lifetime)| lifetime) {
        if let Some(revoked) = lifetime.upgrade() {
            revoked.store(true, Ordering::SeqCst);
        }
    }
}

/// Reserve capacity before consuming composer data; the permit follows recovery ownership.
pub fn try_reserve_attachment_send() -> Option<tokio::sync::OwnedSemaphorePermit> {
    static SLOTS: std::sync::OnceLock<Arc<tokio::sync::Semaphore>> = std::sync::OnceLock::new();
    SLOTS
        .get_or_init(|| Arc::new(tokio::sync::Semaphore::new(MAX_ATTACHMENT_SEND_BATCHES)))
        .clone()
        .try_acquire_owned()
        .ok()
}

/// A submitted batch, or its definitely unstarted suffix after account cancellation.
pub struct AttachmentSendRequest {
    /// Held until completed, explicitly discarded, or restored to the composer.
    pub admission: tokio::sync::OwnedSemaphorePermit,
    pub lifetime: AttachmentSendLifetime,
    pub scope: ScheduledDispatchScope,
    pub to_id: String,
    pub is_group: bool,
    pub paths: Vec<PathBuf>,
    pub caption: String,
    pub caption_history: Option<super::FailedTextHistory>,
    pub original_hd: bool,
}

/// Drop only retained, unstarted batches for one account and return their count.
pub fn discard_recoveries_for_account(
    requests: &mut std::collections::VecDeque<AttachmentSendRequest>,
    account_uin: &str,
) -> usize {
    let before = requests.len();
    requests.retain(|request| request.scope.account_uin() != account_uin);
    before - requests.len()
}

/// One upload with a fixed session snapshot and its original album metadata.
pub struct AttachmentUpload {
    pub client_id: u64,
    pub session: Session,
    pub to_id: String,
    pub is_group: bool,
    pub path: PathBuf,
    pub caption: String,
    pub original_hd: bool,
    pub layout: Option<MediaGroupLayout>,
}

/// Dispatch the production batch sequentially, retaining only work never attempted.
/// Network failures are not automatically retried because delivery can be ambiguous.
/// The event sink returns false after its receiver closes, stopping further network units.
pub async fn dispatch_attachment_send_with<Upload, UploadFuture, Caption, CaptionFuture, Emit>(
    mut request: AttachmentSendRequest,
    session: Arc<tokio::sync::Mutex<Session>>,
    mut upload: Upload,
    mut send_caption: Caption,
    mut emit: Emit,
) where
    Upload: FnMut(AttachmentUpload) -> UploadFuture,
    UploadFuture: std::future::Future<Output = anyhow::Result<ChatMessage>>,
    Caption: FnMut(Session, String, bool, String, u64) -> CaptionFuture,
    CaptionFuture: std::future::Future<Output = anyhow::Result<serde_json::Value>>,
    Emit: FnMut(GuiEvent) -> bool,
{
    let snapshot = session.lock().await.clone();
    if !request.lifetime.is_current() {
        return;
    }
    if !request.scope.matches_session(&snapshot) {
        emit(GuiEvent::AttachmentBatchInterrupted { request });
        return;
    }
    let account_uin = request.scope.account_uin().to_owned();
    request.paths = super::attachments::album_send_order(request.paths);
    let album_slots = super::attachments::plan_album_slots(&request.paths);
    let caption_index = request.paths.iter().position(|path| {
        super::attachments::is_image_path(path) || super::attachments::is_video_path(path)
    });
    let album_id = crate::chat::next_client_message_id().to_string();
    for (index, slot) in album_slots.into_iter().enumerate() {
        if !request.lifetime.is_current() {
            return;
        }
        if !request.scope.matches_session(&snapshot) {
            request.paths.drain(..index);
            emit(GuiEvent::AttachmentBatchInterrupted { request });
            return;
        }
        let path = request.paths[index].clone();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("tập tin");
        if !emit(GuiEvent::StatusUpdate(format!(
            "⏳ Đang tải lên và gửi '{name}' ({}/{})…",
            index + 1,
            request.paths.len()
        ))) {
            return;
        }
        // Once attempted, the caption belongs to that request even on an ambiguous error.
        let caption = if Some(index) == caption_index {
            std::mem::take(&mut request.caption)
        } else {
            String::new()
        };
        let attempted_caption = caption.clone();
        let client_id = crate::chat::next_client_message_id();
        let layout = slot.map(|(slot, total)| MediaGroupLayout::new(album_id.clone(), slot, total));
        let result = upload(AttachmentUpload {
            client_id,
            session: snapshot.clone(),
            to_id: request.to_id.clone(),
            is_group: request.is_group,
            path,
            caption,
            original_hd: request.original_hd,
            layout,
        })
        .await;
        if !request.lifetime.is_current() {
            return;
        }
        let delivered = match result {
            Ok(msg) => emit(GuiEvent::AccountAttachmentSent {
                account_uin: account_uin.clone(),
                thread_id: request.to_id.clone(),
                msg,
            }),
            Err(error) if !attempted_caption.trim().is_empty() => emit(
                super::account_send::finish_account_send(
                    account_uin.clone(),
                    super::AccountSendResult::TextFailed {
                        thread_id: request.to_id.clone(),
                        is_group: request.is_group,
                        history: request.caption_history.take(),
                        msg: super::failed_text_message(client_id, attempted_caption, None),
                        error: error.to_string(),
                    },
                )
                .await,
            ),
            Err(error) => emit(GuiEvent::AccountAttachmentSendFailed {
                account_uin: account_uin.clone(),
                thread_id: request.to_id.clone(),
                text: String::new(),
                error: error.to_string(),
            }),
        };
        if !delivered {
            return;
        }
    }
    request.paths.clear();
    if caption_index.is_none() && !request.caption.trim().is_empty() {
        if !request.lifetime.is_current() {
            return;
        }
        if !request.scope.matches_session(&snapshot) {
            emit(GuiEvent::AttachmentBatchInterrupted { request });
            return;
        }
        if !emit(GuiEvent::StatusUpdate(
            "⏳ Đang gửi chú thích đính kèm…".into(),
        )) {
            return;
        }
        let client_id = crate::chat::next_client_message_id();
        let result = send_caption(
            snapshot,
            request.to_id.clone(),
            request.is_group,
            request.caption.clone(),
            client_id,
        )
        .await;
        if !request.lifetime.is_current() {
            return;
        }
        match result {
            Ok(response) => emit(GuiEvent::AccountMessageSent {
                account_uin,
                client_message_id: client_id.to_string(),
                thread_id: request.to_id,
                text: request.caption,
                msg_id: super::extract_msg_id(&response),
            }),
            Err(error) => emit(
                super::account_send::finish_account_send(
                    account_uin,
                    super::AccountSendResult::TextFailed {
                        thread_id: request.to_id,
                        is_group: request.is_group,
                        history: request.caption_history.take(),
                        msg: super::failed_text_message(client_id, request.caption, None),
                        error: error.to_string(),
                    },
                )
                .await,
            ),
        };
    }
}
