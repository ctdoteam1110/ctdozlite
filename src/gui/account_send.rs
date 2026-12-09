//! Account admission and completion ownership for quote, sticker, and message edits.

use super::{ChatMessage, GuiEvent, Session};
use crate::scheduler::ScheduledDispatchScope;

#[derive(Clone, PartialEq, Eq)]
struct HistoryFileIdentity {
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(windows)]
    volume: u32,
    #[cfg(windows)]
    file_index: u64,
    #[cfg(not(any(unix, windows)))]
    created: std::time::SystemTime,
}

impl HistoryFileIdentity {
    fn at(path: &str) -> std::io::Result<Self> {
        let metadata = std::fs::metadata(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Ok(Self {
                device: metadata.dev(),
                inode: metadata.ino(),
            })
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Storage::FileSystem::{
                GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
            };
            let file = std::fs::File::open(path)?;
            // SAFETY: a zeroed file-information value is a valid output buffer.
            let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: the handle is owned by `file`, and `info` remains valid for the call.
            if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
                return Err(std::io::Error::last_os_error());
            }
            let _ = metadata;
            Ok(Self {
                volume: info.dwVolumeSerialNumber,
                file_index: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
            })
        }
        #[cfg(not(any(unix, windows)))]
        {
            Ok(Self {
                created: metadata.created()?,
            })
        }
    }
}

/// The original history file and account lifetime own a consumed text draft.
#[derive(Clone)]
pub struct FailedTextHistory {
    db_path: String,
    identity: Option<HistoryFileIdentity>,
    gate: std::sync::Arc<std::sync::Mutex<()>>,
    lifetime: super::AttachmentSendLifetime,
}

impl FailedTextHistory {
    /// Capture before asynchronous work can outlive a history wipe or account deletion.
    pub fn capture_at(
        account_uin: &str,
        db_path: String,
        gate: std::sync::Arc<std::sync::Mutex<()>>,
    ) -> Self {
        let identity = HistoryFileIdentity::at(&db_path).ok();
        Self {
            db_path,
            identity,
            gate,
            lifetime: super::AttachmentSendLifetime::capture(account_uin),
        }
    }

    /// Whether a delayed failure may still restore data to the original history file.
    pub fn is_current(&self) -> bool {
        self.lifetime.is_current()
            && self.identity.as_ref().is_some_and(|identity| {
                HistoryFileIdentity::at(&self.db_path).as_ref().ok() == Some(identity)
            })
    }
}

/// Terminal outcomes from quote, sticker, and replacement-message requests.
pub enum AccountSendResult {
    QuoteSent {
        client_message_id: String,
        thread_id: String,
        text: String,
        msg_id: String,
        quoted: ChatMessage,
    },
    StickerSent {
        client_message_id: String,
        thread_id: String,
        msg_id: String,
        sticker_id: u64,
        cate_id: u64,
        sticker_type: u32,
    },
    MessageEdited {
        thread_id: String,
        old_msg_id: String,
        old_text: String,
        new_text: String,
        new_msg_id: String,
        new_ts: i64,
    },
    SendFailed {
        thread_id: String,
        text: String,
        error: String,
    },
    TextFailed {
        thread_id: String,
        is_group: bool,
        history: Option<FailedTextHistory>,
        msg: ChatMessage,
        error: String,
    },
    StatusUpdate(String),
}

impl From<AccountSendResult> for GuiEvent {
    fn from(result: AccountSendResult) -> Self {
        match result {
            AccountSendResult::QuoteSent {
                client_message_id,
                thread_id,
                text,
                msg_id,
                quoted,
            } => Self::QuoteSent {
                client_message_id,
                thread_id,
                text,
                msg_id,
                quoted,
            },
            AccountSendResult::StickerSent {
                client_message_id,
                thread_id,
                msg_id,
                sticker_id,
                cate_id,
                sticker_type,
            } => Self::StickerSent {
                client_message_id,
                thread_id,
                msg_id,
                sticker_id,
                cate_id,
                sticker_type,
            },
            AccountSendResult::MessageEdited {
                thread_id,
                old_msg_id,
                old_text,
                new_text,
                new_msg_id,
                new_ts,
            } => Self::MessageEdited {
                thread_id,
                old_msg_id,
                old_text,
                new_text,
                new_msg_id,
                new_ts,
            },
            AccountSendResult::SendFailed {
                thread_id,
                text,
                error,
            } => Self::SendFailed {
                thread_id,
                text,
                history: None,
                error,
            },
            AccountSendResult::TextFailed {
                thread_id,
                msg,
                history,
                error,
                ..
            } => Self::TextSendFailed {
                thread_id,
                msg,
                history,
                error,
            },
            AccountSendResult::StatusUpdate(message) => Self::StatusUpdate(message),
        }
    }
}

/// Recheck ownership after the session mutex wait before expiring credentials.
/// The worker immediately starts QR handling in the same serialized command iteration.
pub async fn expire_account_session_with(
    scope: &ScheduledDispatchScope,
    session: &tokio::sync::Mutex<Session>,
    qr_active: &std::sync::atomic::AtomicBool,
    persist: impl FnOnce(&Session),
) -> bool {
    let mut current = session.lock().await;
    if qr_active.load(std::sync::atomic::Ordering::SeqCst) || !scope.matches_session(&current) {
        return false;
    }
    current.mark_expired();
    persist(&current);
    true
}

/// Retain an unsuccessful outgoing text with its original client identity.
pub fn failed_text_message(
    client_id: u64,
    text: String,
    quoted: Option<&ChatMessage>,
) -> ChatMessage {
    let mut msg = ChatMessage {
        id: format!("out_{client_id}"),
        client_message_id: client_id.to_string(),
        sender: "Tôi".into(),
        text,
        time: crate::ui::clock(),
        is_outgoing: true,
        ts: crate::login::unix_now() * 1000,
        delivery: crate::message_model::DeliveryState::Failed,
        ..Default::default()
    };
    if let Some(quoted) = quoted {
        msg.reply_to_id = Some(quoted.id.clone());
        msg.reply_to_sender = Some(quoted.sender.clone());
        msg.reply_to_text = Some(quoted.text.clone());
        msg.reply_to_thumb = quoted.link_thumb.clone();
    }
    msg
}

/// Convert the real sticker/GIF upload outcome without fabricating a successful bubble.
pub fn sticker_send_result(
    thread_id: String,
    sticker_id: u64,
    cate_id: u64,
    sticker_type: u32,
    result: anyhow::Result<(String, String)>,
) -> AccountSendResult {
    match result {
        Ok((client_message_id, msg_id)) => AccountSendResult::StickerSent {
            client_message_id,
            thread_id,
            msg_id,
            sticker_id,
            cate_id,
            sticker_type,
        },
        Err(error) => {
            crate::logger::log_error("gui::send_sticker", &error.to_string());
            AccountSendResult::SendFailed {
                thread_id,
                text: String::new(),
                error: error.to_string(),
            }
        }
    }
}

/// Persist before the GUI can discard a late result belonging to another account.
pub async fn retain_failed_text_at(
    db_path: String,
    thread_id: String,
    is_group: bool,
    msg: ChatMessage,
) -> anyhow::Result<()> {
    retain_failed_text_with_history(db_path, thread_id, is_group, msg, None)
        .await
        .map(|_| ())
}

/// Persist a failed text only while its original history and account remain owned.
///
/// # Errors
/// Returns blocking-task, database-open, or transaction errors.
pub async fn retain_failed_text_with_history(
    db_path: String,
    thread_id: String,
    is_group: bool,
    msg: ChatMessage,
    history: Option<FailedTextHistory>,
) -> anyhow::Result<bool> {
    tokio::task::spawn_blocking(move || {
        let _guard = history.as_ref().map(|history| history.gate.lock().unwrap_or_else(|e| e.into_inner()));
        let still_owned = || match history.as_ref() {
            None => true,
            Some(history) => {
                history.db_path == db_path
                    && history.lifetime.is_current()
                    && history.identity.as_ref().is_some_and(|identity| {
                        HistoryFileIdentity::at(&db_path).as_ref().ok() == Some(identity)
                    })
            }
        };
        if !still_owned() { return Ok(false); }
        let mut store = crate::store::MessageStore::open_existing(&db_path)?;
        // Check the opened path again: deletion may occur between metadata and SQLite open.
        if !still_owned() { return Ok(false); }
        let mut stored = crate::store::StoredMessage::from(&msg);
        stored.thread_id = thread_id;
        let tx = store.conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO messages (msg_id, thread_id, sender_id, sender_name, text, msg_type, ts, is_outgoing, raw_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)",
            rusqlite::params![stored.msg_id, stored.thread_id, stored.sender_id, stored.sender_name,
                stored.text, stored.msg_type, stored.ts, stored.raw_json],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO threads (thread_id, name, is_group, last_ts) VALUES (?1, ?1, ?2, ?3)",
            rusqlite::params![stored.thread_id, is_group, stored.ts],
        )?;
        tx.commit()?;
        Ok(true)
    })
    .await?
}

/// Save a recovered failure as a draft only in the same history lifetime that produced it.
/// The check runs again while holding the wipe gate, immediately before opening SQLite.
pub async fn persist_failed_text_draft(
    history: FailedTextHistory,
    draft: crate::store::DraftEntry,
) -> anyhow::Result<bool> {
    tokio::task::spawn_blocking(move || {
        let _guard = history.gate.lock().unwrap_or_else(|e| e.into_inner());
        let identity = history
            .identity
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("original history file is unavailable"))?;
        let still_owned = || {
            history.lifetime.is_current()
                && HistoryFileIdentity::at(&history.db_path).as_ref().ok() == Some(identity)
        };
        if !still_owned() {
            return Ok(false);
        }
        let mut store = crate::store::MessageStore::open_existing(&history.db_path)?;
        if !still_owned() {
            return Ok(false);
        }
        store.set_draft(
            &draft.thread_id,
            &draft.text,
            &draft.reply_ref,
            draft.updated_at,
        )?;
        Ok(true)
    })
    .await?
}

pub(super) async fn finish_account_send(
    account_uin: String,
    mut result: AccountSendResult,
) -> GuiEvent {
    if let AccountSendResult::TextFailed {
        thread_id,
        is_group,
        history,
        msg,
        error,
    } = &mut result
    {
        let Some(history) = history.as_ref() else {
            // Offline dispatch callers can inspect typed outcomes without accessing disk.
            return GuiEvent::AccountSendFinished {
                account_uin,
                result,
            };
        };
        // Account deletion must remain authoritative; never create a database for a late result.
        let persisted = if crate::account_manager::is_safe_uin(&account_uin) {
            let db_path = history.db_path.clone();
            retain_failed_text_with_history(
                db_path,
                thread_id.clone(),
                *is_group,
                msg.clone(),
                Some(history.clone()),
            )
            .await
        } else {
            Err(anyhow::anyhow!("Thiếu mã tài khoản của tin nhắn chưa gửi"))
        };
        match persisted {
            Err(persist_error) => {
                crate::logger::log_error("gui::retain_failed_text", &persist_error.to_string());
                error.push_str("; không lưu được tin nhắn chưa gửi vào lịch sử");
            }
            Ok(false) => {
                result = AccountSendResult::StatusUpdate(
                    "Đã hủy nội dung chưa gửi vì lịch sử cục bộ đã được xóa.".into(),
                )
            }
            Ok(true) => {}
        }
    }
    GuiEvent::AccountSendFinished {
        account_uin,
        result,
    }
}

/// Run one account-bound intent after resolving its session, retaining ownership of late results.
/// The callback is the production request boundary and supports offline fault injection.
pub async fn dispatch_account_send_with<F, Fut>(
    scope: ScheduledDispatchScope,
    session: std::sync::Arc<tokio::sync::Mutex<Session>>,
    rejected: AccountSendResult,
    send: F,
) -> GuiEvent
where
    F: FnOnce(Session, ScheduledDispatchScope) -> Fut,
    Fut: std::future::Future<Output = AccountSendResult>,
{
    let snapshot = session.lock().await.clone();
    let account_uin = scope.account_uin().to_string();
    let result = if scope.matches_session(&snapshot) {
        send(snapshot, scope).await
    } else {
        rejected
    };
    finish_account_send(account_uin, result).await
}
