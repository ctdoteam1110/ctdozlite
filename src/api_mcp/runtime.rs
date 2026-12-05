//! Shared headless runtime owning Zalo session, WebSocket/polling sync, CallBridge, and auto-reply rules.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{watch, Mutex};

use crate::call::{CallBridge, CallEvent, CtrlPollState};
use crate::chat::{self, PollState, Thread};
use crate::qr::QrLogin;
use crate::scheduler;
use crate::session::Session;
use crate::store::{self, MessageStore, StoredMessage};

use super::config::McpConfig;
use super::events::McpEventBus;

/// Resolve the SQLite path for an active UIN, respecting an explicit non-empty `configured_db`.
pub fn resolve_db_for_uin(uin: &str, configured_db: &str) -> Option<String> {
    if !configured_db.is_empty() {
        Some(configured_db.to_string())
    } else {
        (!uin.is_empty()).then(|| store::db_path_for_account(uin))
    }
}

/// Load account-scoped cached threads and merge SQLite message history.
pub fn load_account_threads(uin: &str, db_path: &str, max_msgs: usize) -> Vec<Thread> {
    let mut threads = if !uin.is_empty() {
        chat::load_threads_cache_for(uin)
    } else {
        chat::load_threads_cache()
    };
    store::load_history_into_threads(db_path, &mut threads, max_msgs);
    threads
}

/// Default auto-reply configuration filename inside the active data directory.
pub const AUTOREPLY_FILE: &str = "autoreply_rules.json";
/// Default local HTTP API & MCP server port.
pub const DEFAULT_API_PORT: u16 = 17890;

/// Keyword-triggered automatic reply rule stored in `autoreply_rules.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AutoReplyRule {
    pub id: String,
    pub keyword: String,
    /// `"contains"` (default), `"exact"`, or `"prefix"`.
    #[serde(default = "default_match_mode")]
    pub match_mode: String,
    pub reply_text: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Optional filter: `"all"`, `"direct"`, or `"group"`.
    #[serde(default = "default_scope")]
    pub scope: String,
}

fn default_match_mode() -> String {
    "contains".into()
}

fn default_true() -> bool {
    true
}

fn default_scope() -> String {
    "all".into()
}

/// Load saved auto-reply rules from `autoreply_rules.json`.
pub fn load_autoreply_rules() -> Vec<AutoReplyRule> {
    std::fs::read_to_string(AUTOREPLY_FILE)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<AutoReplyRule>>(&s).ok())
        .unwrap_or_default()
}

/// Atomically persist auto-reply rules to `autoreply_rules.json` with private permissions.
///
/// # Errors
/// Returns an error if serialization or atomic file replacement fails.
pub fn save_autoreply_rules(rules: &[AutoReplyRule]) -> Result<()> {
    let text = serde_json::to_string_pretty(rules)?;
    crate::data_dir::write_private_atomic(std::path::Path::new(AUTOREPLY_FILE), text.as_bytes())?;
    Ok(())
}

/// Match an incoming message against active auto-reply rules.
pub fn match_autoreply_rule(
    rules: &[AutoReplyRule],
    incoming_text: &str,
    is_group: bool,
) -> Option<AutoReplyRule> {
    let msg_lower = incoming_text.trim().to_lowercase();
    if msg_lower.is_empty() {
        return None;
    }
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let kw = rule.keyword.trim().to_lowercase();
        if kw.is_empty() || rule.reply_text.trim().is_empty() {
            continue;
        }
        match rule.scope.as_str() {
            "direct" if is_group => continue,
            "group" if !is_group => continue,
            _ => {}
        }
        let matched = match rule.match_mode.as_str() {
            "exact" => msg_lower == kw,
            "prefix" => msg_lower.starts_with(&kw),
            _ => msg_lower.contains(&kw),
        };
        if matched {
            return Some(rule.clone());
        }
    }
    None
}

/// Cached decoded RGBA video frame captured from local or remote VoIP streams.
#[derive(Debug, Clone)]
pub struct CapturedVideoFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub captured_at_unix: i64,
}

/// Live VoIP call status tracked by [`McpRuntime`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CallRuntimeState {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner_name: Option<String>,
    pub is_video: bool,
    pub is_group: bool,
    pub mic_on: bool,
    pub cam_on: bool,
    pub last_status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_reject_code: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_reject_reason: Option<String>,
}

impl Default for CallRuntimeState {
    fn default() -> Self {
        Self {
            state: "free".into(),
            call_id: None,
            partner_id: None,
            partner_name: None,
            is_video: false,
            is_group: false,
            mic_on: true,
            cam_on: false,
            last_status: String::new(),
            last_reject_code: None,
            last_reject_reason: None,
        }
    }
}

/// Shared headless runtime powering the MCP server and local REST API.
pub struct McpRuntime {
    pub session: Arc<Mutex<Session>>,
    pub db_path: String,
    pub config: Arc<McpConfig>,
    pub events: Arc<McpEventBus>,
    pub call_bridge: Arc<CallBridge>,
    pub call_state: Arc<RwLock<CallRuntimeState>>,
    pub video_frames: Arc<RwLock<HashMap<String, CapturedVideoFrame>>>,
    pub poll_state: Arc<Mutex<PollState>>,
    pub pending_qr: Arc<Mutex<Option<QrLogin>>>,
    pub subscriptions: Arc<std::sync::Mutex<HashSet<String>>>,
    pub log_level: Arc<std::sync::Mutex<String>>,
    workers_started: AtomicBool,
    shutdown_tx: watch::Sender<bool>,
}

impl McpRuntime {
    /// Initialize a headless `McpRuntime`, spawning `CallBridge::spawn_headless` and wiring [`CallEvent`] ingestion.
    pub fn new(session: Arc<Mutex<Session>>, db_path: String, config: McpConfig) -> Arc<Self> {
        let (call_std_tx, call_std_rx) = std::sync::mpsc::channel::<CallEvent>();
        let call_bridge = Arc::new(CallBridge::spawn_headless(session.clone(), call_std_tx));
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

        let runtime = Arc::new(Self {
            session,
            db_path,
            config: Arc::new(config),
            events: Arc::new(McpEventBus::new()),
            call_bridge,
            call_state: Arc::new(RwLock::new(CallRuntimeState::default())),
            video_frames: Arc::new(RwLock::new(HashMap::new())),
            poll_state: Arc::new(Mutex::new(PollState::default())),
            pending_qr: Arc::new(Mutex::new(None)),
            subscriptions: Arc::new(std::sync::Mutex::new(HashSet::new())),
            log_level: Arc::new(std::sync::Mutex::new("info".to_string())),
            workers_started: AtomicBool::new(false),
            shutdown_tx,
        });

        let (ev_tx, mut ev_rx) = tokio::sync::mpsc::unbounded_channel::<CallEvent>();
        let _ = std::thread::Builder::new()
            .name("mcp-call-event-bridge".into())
            .spawn(move || {
                while let Ok(ev) = call_std_rx.recv() {
                    if ev_tx.send(ev).is_err() {
                        break;
                    }
                }
            });

        let rt_ev = Arc::clone(&runtime);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    maybe_ev = ev_rx.recv() => {
                        match maybe_ev {
                            Some(ev) => rt_ev.ingest_call_event(ev),
                            None => break,
                        }
                    }
                }
            }
        });

        runtime
    }

    /// Resolve the active session's UIN and effective SQLite database path dynamically.
    pub async fn resolve_session_context(&self) -> (String, Option<String>) {
        let uin = {
            let s = self.session.lock().await;
            s.login.as_ref().map(|l| l.uin.clone()).unwrap_or_default()
        };
        let db = resolve_db_for_uin(&uin, &self.db_path);
        (uin, db)
    }

    /// Signal all background loops to stop cleanly.
    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// Subscribe to runtime shutdown notifications.
    pub fn subscribe_shutdown(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    /// Ingest a [`CallEvent`] emitted by `CallBridge`, updating live call state,
    /// caching video frames, and publishing [`super::events::McpEvent`] entries.
    pub fn ingest_call_event(&self, ev: CallEvent) {
        match ev {
            CallEvent::IncomingCall {
                call_id,
                caller_id,
                caller_name,
                is_video,
                is_group,
            } => {
                if let Ok(mut cs) = self.call_state.write() {
                    cs.state = "incoming".into();
                    cs.call_id = Some(call_id);
                    cs.partner_id = Some(caller_id.clone());
                    cs.partner_name = Some(caller_name.clone());
                    cs.is_video = is_video;
                    cs.is_group = is_group;
                    cs.cam_on = is_video;
                    cs.last_reject_code = None;
                    cs.last_reject_reason = None;
                }
                if self.config.is_thread_allowed(&caller_id) {
                    self.events.publish(
                        "call_incoming",
                        Some(caller_id.clone()),
                        json!({
                            "call_id": call_id,
                            "caller_id": caller_id,
                            "caller_name": caller_name,
                            "is_video": is_video,
                            "is_group": is_group,
                        }),
                    );
                }
            }
            CallEvent::StateChanged(new_state) => {
                let partner_tid = if let Ok(mut cs) = self.call_state.write() {
                    cs.state = new_state.clone();
                    let tid = cs.partner_id.clone();
                    if new_state == "free" {
                        cs.call_id = None;
                        cs.partner_id = None;
                        cs.partner_name = None;
                        cs.is_video = false;
                        cs.is_group = false;
                        cs.cam_on = false;
                    }
                    tid
                } else {
                    None
                };
                self.events.publish(
                    "call_state_changed",
                    partner_tid,
                    json!({ "state": new_state }),
                );
            }
            CallEvent::Rejected { code, reason } => {
                let partner_tid = if let Ok(mut cs) = self.call_state.write() {
                    let tid = cs.partner_id.clone();
                    cs.state = "free".into();
                    cs.call_id = None;
                    cs.partner_id = None;
                    cs.partner_name = None;
                    cs.is_video = false;
                    cs.is_group = false;
                    cs.cam_on = false;
                    cs.last_reject_code = Some(code);
                    cs.last_reject_reason = Some(reason.clone());
                    tid
                } else {
                    None
                };
                self.events.publish(
                    "call_rejected",
                    partner_tid,
                    json!({ "code": code, "reason": reason }),
                );
            }
            CallEvent::VideoFrame {
                key,
                width,
                height,
                rgba,
            } => {
                if let Ok(mut frames) = self.video_frames.write() {
                    frames.insert(
                        key,
                        CapturedVideoFrame {
                            width,
                            height,
                            rgba,
                            captured_at_unix: crate::login::unix_now(),
                        },
                    );
                }
            }
            CallEvent::StatusUpdate(msg) => {
                if let Ok(mut cs) = self.call_state.write() {
                    cs.last_status = msg.clone();
                }
                self.events
                    .publish("status", None, json!({ "message": msg }));
            }
        }
    }

    /// Spawn headless WebSocket, VoIP `lp_control`, periodic message polling, and scheduler tasks
    /// when `config.enable_background_sync` is enabled.
    pub fn start_background_workers(self: &Arc<Self>) {
        if !self.config.enable_background_sync {
            return;
        }
        if self.workers_started.swap(true, Ordering::SeqCst) {
            return;
        }

        {
            let rt = Arc::clone(self);
            tokio::spawn(async move {
                let mut s = rt.session.lock().await.clone();
                if let Ok(resp) = crate::login::get_server_info(&s).await {
                    if let Some(d) = resp.get("data") {
                        s.apply_server_info(d);
                        let mut lock = rt.session.lock().await;
                        lock.domains = s.domains;
                    }
                }
            });
        }

        {
            let rt = Arc::clone(self);
            let mut shut = self.shutdown_tx.subscribe();
            tokio::spawn(async move {
                let mut ws_rx: Option<
                    tokio::sync::mpsc::UnboundedReceiver<crate::socket::WsEvent>,
                > = None;
                let mut ws_sek = String::new();
                loop {
                    if *shut.borrow() {
                        break;
                    }
                    let s_snap = rt.session.lock().await.clone();
                    if s_snap.login.is_some() {
                        let cur_sek = s_snap.zpw_sek.clone().unwrap_or_default();
                        if !cur_sek.is_empty() && (ws_rx.is_none() || ws_sek != cur_sek) {
                            ws_sek = cur_sek;
                            ws_rx = Some(crate::socket::spawn(s_snap.clone()));
                        }
                        if let Some(rx) = ws_rx.as_mut() {
                            tokio::select! {
                                _ = shut.changed() => {
                                    if *shut.borrow() {
                                        break;
                                    }
                                }
                                item = tokio::time::timeout(Duration::from_millis(1500), rx.recv()) => {
                                    match item {
                                        Ok(Some(ev)) => {
                                            let data_node = ev.payload.get("data").unwrap_or(&ev.payload);
                                            for voip_ev in crate::call::extract_voip_controls(data_node) {
                                                rt.call_bridge.handle_control_event(voip_ev);
                                            }
                                            crate::chat::dispatch_file_done_controls(data_node);
                                            if ev.is_chat_ish() {
                                                let mut ws_threads = Vec::new();
                                                if let Some(li) = s_snap.login.as_ref() {
                                                    if !li.send2me_id.is_empty() {
                                                        ws_threads.push(Thread {
                                                            id: li.send2me_id.clone(),
                                                            name: "Cloud của tôi (Lưu trữ)".into(),
                                                            ..Default::default()
                                                        });
                                                    }
                                                }
                                                chat::merge_previews(&mut ws_threads, &ev.payload);
                                                ws_threads.retain(|t| !t.messages.is_empty());
                                                if !ws_threads.is_empty() {
                                                    chat::resolve_thread_names(&s_snap, &mut ws_threads).await;
                                                    persist_and_emit_threads(&rt, &s_snap, ws_threads, true).await;
                                                }
                                            }
                                        }
                                        Ok(None) => {
                                            ws_rx = None;
                                            tokio::time::sleep(Duration::from_secs(2)).await;
                                        }
                                        Err(_) => {}
                                    }
                                }
                            }
                        } else {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                    } else {
                        ws_rx = None;
                        ws_sek.clear();
                        tokio::select! {
                            _ = shut.changed() => break,
                            _ = tokio::time::sleep(Duration::from_secs(3)) => {}
                        }
                    }
                }
            });
        }

        {
            let rt = Arc::clone(self);
            let mut shut = self.shutdown_tx.subscribe();
            let cps = Arc::new(Mutex::new(CtrlPollState::default()));
            tokio::spawn(async move {
                loop {
                    if *shut.borrow() {
                        break;
                    }
                    let s_snap = rt.session.lock().await.clone();
                    if s_snap.login.is_some() {
                        let poll_fut = async {
                            let mut st = cps.lock().await;
                            crate::call::poll_control_events(&s_snap, &mut st).await
                        };
                        tokio::select! {
                            _ = shut.changed() => break,
                            res = poll_fut => {
                                if let Ok((events, _, _, _, _)) = res {
                                    for ev in events {
                                        rt.call_bridge.handle_control_event(ev);
                                    }
                                } else {
                                    tokio::time::sleep(Duration::from_secs(5)).await;
                                }
                            }
                        }
                    } else {
                        tokio::select! {
                            _ = shut.changed() => break,
                            _ = tokio::time::sleep(Duration::from_secs(3)) => {}
                        }
                    }
                }
            });
        }

        {
            let rt = Arc::clone(self);
            let mut shut = self.shutdown_tx.subscribe();
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_secs(15));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                tick.tick().await;
                loop {
                    tokio::select! {
                        _ = shut.changed() => break,
                        _ = tick.tick() => {}
                    }
                    let s_snap = rt.session.lock().await.clone();
                    if s_snap.login.is_none() {
                        continue;
                    }
                    let (uin, effective_db) = rt.resolve_session_context().await;
                    let Some(db) = effective_db else {
                        continue;
                    };
                    let db_read = db.clone();
                    let uin_read = uin.clone();
                    let mut threads = tokio::task::spawn_blocking(move || {
                        load_account_threads(&uin_read, &db_read, 10)
                    })
                    .await
                    .unwrap_or_default();

                    let mut ps = rt.poll_state.lock().await.clone();
                    if let Ok(added) =
                        chat::poll_new_messages_with_db(&s_snap, &mut ps, &mut threads, &db).await
                    {
                        *rt.poll_state.lock().await = ps;
                        if added > 0 {
                            rt.events.publish(
                                "messages_synced",
                                None,
                                json!({ "added": added, "thread_count": threads.len() }),
                            );
                        }
                    }
                }
            });
        }

        {
            let rt = Arc::clone(self);
            let mut shut = self.shutdown_tx.subscribe();
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_secs(2));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    tokio::select! {
                        _ = shut.changed() => break,
                        _ = tick.tick() => {}
                    }
                    let (_, effective_db) = rt.resolve_session_context().await;
                    let Some(db) = effective_db else {
                        continue;
                    };
                    let now_ts = crate::login::unix_now();
                    let db_claim = db.clone();
                    let due = tokio::task::spawn_blocking(move || {
                        scheduler::claim_due_scheduled_messages(&db_claim, now_ts)
                            .unwrap_or_default()
                    })
                    .await
                    .unwrap_or_default();
                    if due.is_empty() {
                        continue;
                    }
                    let s = rt.session.lock().await.clone();
                    if s.login.is_none() {
                        let db_fail = db.clone();
                        let _ = tokio::task::spawn_blocking(move || {
                            for item in due {
                                let _ = scheduler::mark_scheduled_failed(
                                    &db_fail,
                                    item.id,
                                    "Chưa đăng nhập phiên Zalo",
                                );
                            }
                        })
                        .await;
                        continue;
                    }
                    for item in due {
                        if rt.config.read_only || !rt.config.is_thread_allowed(&item.thread_id) {
                            let db_fail = db.clone();
                            let id = item.id;
                            let _ = tokio::task::spawn_blocking(move || {
                                let _ = scheduler::mark_scheduled_failed(
                                    &db_fail,
                                    id,
                                    "Bị chặn bởi cấu hình bảo vệ MCP",
                                );
                            })
                            .await;
                            continue;
                        }
                        let send_res = if item.is_group {
                            chat::send_group_message(&s, &item.thread_id, &item.text).await
                        } else {
                            chat::send_message(&s, &item.thread_id, &item.text).await
                        };
                        let db_upd = db.clone();
                        match send_res {
                            Ok(resp) => {
                                let err_code = resp
                                    .get("error_code")
                                    .and_then(Value::as_i64)
                                    .filter(|c| *c != 0);
                                if let Some(code) = err_code {
                                    let _ = tokio::task::spawn_blocking(move || {
                                        let _ = scheduler::mark_scheduled_failed(
                                            &db_upd,
                                            item.id,
                                            &format!("Mã lỗi Zalo {code}"),
                                        );
                                    })
                                    .await;
                                } else {
                                    let msg_id = resp
                                        .pointer("/data/msgId")
                                        .and_then(|v| match v {
                                            Value::String(s) => Some(s.clone()),
                                            Value::Number(n) => Some(n.to_string()),
                                            _ => None,
                                        })
                                        .unwrap_or_default();
                                    let _ = tokio::task::spawn_blocking(move || {
                                        let _ = scheduler::mark_scheduled_sent(&db_upd, item.id);
                                    })
                                    .await;
                                    rt.events.publish(
                                        "message_sent",
                                        Some(item.thread_id.clone()),
                                        json!({
                                            "msg_id": msg_id,
                                            "thread_id": item.thread_id,
                                            "text": item.text,
                                            "scheduled": true,
                                        }),
                                    );
                                }
                            }
                            Err(e) => {
                                let err_s = e.to_string();
                                let _ = tokio::task::spawn_blocking(move || {
                                    let _ =
                                        scheduler::mark_scheduled_failed(&db_upd, item.id, &err_s);
                                })
                                .await;
                            }
                        }
                    }
                }
            });
        }
    }
}

async fn persist_and_emit_threads(
    rt: &Arc<McpRuntime>,
    s: &Session,
    threads: Vec<Thread>,
    trigger_autoreply: bool,
) {
    let (_, effective_db) = rt.resolve_session_context().await;
    let threads_for_db = threads.clone();
    let inserted = match effective_db {
        Some(db) => {
            tokio::task::spawn_blocking(move || -> Vec<(String, String, bool, StoredMessage)> {
                let Ok(mut store) = MessageStore::open(&db) else {
                    return Vec::new();
                };
                let mut newly = Vec::new();
                for t in &threads_for_db {
                    let last_ts = t.messages.iter().map(|m| m.ts).max().unwrap_or(0);
                    let _ = store.upsert_thread(&store::StoredThread {
                        thread_id: t.id.clone(),
                        name: t.name.clone(),
                        is_group: t.is_group,
                        last_ts,
                        ..Default::default()
                    });
                    for m in t.messages.iter().filter(|m| m.text != "sendBubbleMessage") {
                        let mut sm = StoredMessage::from(m);
                        sm.thread_id = t.id.clone();
                        if sm.msg_id.is_empty() {
                            sm.msg_id = format!("{}_{}", t.id, sm.ts);
                        }
                        if store.upsert_message(&sm).unwrap_or(false) {
                            newly.push((t.id.clone(), t.name.clone(), t.is_group, sm));
                        }
                    }
                }
                newly
            })
            .await
            .unwrap_or_default()
        }
        None => Vec::new(),
    };

    let rules = if trigger_autoreply && !rt.config.read_only {
        load_autoreply_rules()
    } else {
        Vec::new()
    };

    for (tid, tname, is_group, sm) in inserted {
        if rt.config.is_thread_allowed(&tid) {
            let att = store::extract_attachment_info(&sm);
            rt.events.publish(
                "message_received",
                Some(tid.clone()),
                json!({
                    "msg_id": sm.msg_id,
                    "thread_id": tid,
                    "thread_name": tname,
                    "is_group": is_group,
                    "sender_id": sm.sender_id,
                    "sender_name": sm.sender_name,
                    "text": sm.text,
                    "msg_type": sm.msg_type,
                    "ts": sm.ts,
                    "is_outgoing": sm.is_outgoing,
                    "attachment": att,
                }),
            );
        }

        if trigger_autoreply
            && !sm.is_outgoing
            && !rt.config.read_only
            && rt.config.is_thread_allowed(&tid)
        {
            if let Some(matched) = match_autoreply_rule(&rules, &sm.text, is_group) {
                let reply_text = matched.reply_text;
                let res = if is_group {
                    chat::send_group_message(s, &tid, &reply_text).await
                } else {
                    chat::send_message(s, &tid, &reply_text).await
                };
                if let Ok(resp) = res {
                    let msg_id = resp
                        .pointer("/data/msgId")
                        .and_then(|v| match v {
                            Value::String(s) => Some(s.clone()),
                            Value::Number(n) => Some(n.to_string()),
                            _ => None,
                        })
                        .unwrap_or_default();
                    rt.events.publish(
                        "message_sent",
                        Some(tid.clone()),
                        json!({
                            "msg_id": msg_id,
                            "thread_id": tid,
                            "text": reply_text,
                            "autoreply_rule": matched.id,
                        }),
                    );
                }
            }
        }
    }
}
