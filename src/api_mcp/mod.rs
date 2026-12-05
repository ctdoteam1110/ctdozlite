//! Modular Model Context Protocol (MCP) server, local HTTP REST API, and headless Zalo runtime.

pub mod config;
pub mod events;
pub mod protocol;
pub mod runtime;
pub mod tools;
pub mod transport;

use std::sync::Arc;

use anyhow::Result;
use serde_json::Value;
use tokio::sync::Mutex;

use crate::session::Session;

pub use config::{
    constant_time_eq, default_download_dir, normalize_thread_key, BoundThread, McpConfig,
};
pub use events::{McpEvent, McpEventBus};
pub use protocol::handle_mcp_message;
pub use runtime::{
    load_autoreply_rules, match_autoreply_rule, save_autoreply_rules, AutoReplyRule,
    CallRuntimeState, CapturedVideoFrame, McpRuntime, AUTOREPLY_FILE, DEFAULT_API_PORT,
};
pub use tools::{execute_tool, list_tool_definitions, ToolResult};
pub use transport::{
    handle_rest_request_with_runtime, run_local_http_server_with_runtime,
    run_mcp_stdio_server_with_runtime, serve_http_on_listener,
};

/// Backwards-compatible wrapper dispatching a single MCP JSON-RPC 2.0 request without persistent
/// background sync tasks.
pub async fn handle_mcp_request(
    session: &Arc<Mutex<Session>>,
    req: &Value,
    db_path: &str,
) -> Option<Value> {
    handle_mcp_request_bound(session, req, db_path, &None).await
}

/// Bound variant of [`handle_mcp_request`]: when `bound` is `Some(thread_id)`, thread-scoped
/// tools and prompts are restricted to that thread.
pub async fn handle_mcp_request_bound(
    session: &Arc<Mutex<Session>>,
    req: &Value,
    db_path: &str,
    bound: &BoundThread,
) -> Option<Value> {
    let cfg = McpConfig {
        bound_thread: bound.clone(),
        ..McpConfig::default()
    };
    let runtime = McpRuntime::new(Arc::clone(session), db_path.to_string(), cfg);
    let resp = protocol::handle_mcp_message(&runtime, req).await;
    runtime.shutdown();
    resp
}

/// Backwards-compatible wrapper dispatching a single local HTTP REST or MCP request.
pub async fn handle_rest_request(
    session: &Arc<Mutex<Session>>,
    method: &str,
    path_and_query: &str,
    body: &str,
    db_path: &str,
) -> (u16, Value) {
    let runtime = McpRuntime::new(
        Arc::clone(session),
        db_path.to_string(),
        McpConfig::default(),
    );
    let resp =
        transport::handle_rest_request_with_runtime(&runtime, method, path_and_query, body).await;
    runtime.shutdown();
    resp
}

/// Backwards-compatible entry point running the MCP stdio server with background sync enabled.
///
/// # Errors
/// Returns an error if the stdio transport exits unexpectedly.
pub async fn run_mcp_stdio_server(session: Arc<Mutex<Session>>, db_path: &str) -> Result<()> {
    run_mcp_stdio_server_bound(session, db_path, None).await
}

/// Bound variant of [`run_mcp_stdio_server`] for `--mcp --thread <id>` per-thread agent sessions.
///
/// # Errors
/// Returns an error if the stdio transport exits unexpectedly.
pub async fn run_mcp_stdio_server_bound(
    session: Arc<Mutex<Session>>,
    db_path: &str,
    bound: BoundThread,
) -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut cfg = McpConfig::from_cli_and_env(&args);
    cfg.enable_background_sync = true;
    if bound.is_some() {
        cfg.bound_thread = bound;
    }
    let runtime = McpRuntime::new(session, db_path.to_string(), cfg);
    runtime.start_background_workers();
    transport::run_mcp_stdio_server_with_runtime(runtime).await
}

/// Backwards-compatible entry point starting the local HTTP REST & MCP server on `127.0.0.1:<port>`.
///
/// Background sync remains controlled by explicit CLI/env configuration so GUI/TUI hosts that
/// already own WebSocket and polling loops do not duplicate work.
///
/// # Errors
/// Returns an error if binding `127.0.0.1:<port>` fails.
pub async fn run_local_http_server(
    session: Arc<Mutex<Session>>,
    port: u16,
    db_path: String,
) -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let cfg = McpConfig::from_cli_and_env(&args);
    let runtime = McpRuntime::new(session, db_path, cfg);
    transport::run_local_http_server_with_runtime(runtime, port).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
    use serde_json::json;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use crate::call::CallEvent;
    use crate::media;
    use crate::store::{MessageStore, StoredMessage, StoredThread};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempWorkspace {
        dir: PathBuf,
    }

    impl TempWorkspace {
        fn new(tag: &str) -> Self {
            let n = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir()
                .join(format!("ctdozlite_mcp_{tag}_{}_{n}", std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            Self { dir }
        }

        fn db_path(&self) -> String {
            self.dir.join("test_history.db").display().to_string()
        }
    }

    impl Drop for TempWorkspace {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn seed_store(db_path: &str) {
        let mut st = MessageStore::open(db_path).expect("open seeded db");
        st.upsert_thread(&StoredThread {
            thread_id: "u1".into(),
            name: "Nguyễn Văn An".into(),
            is_group: false,
            last_ts: 1_700_000_003_000,
            ..Default::default()
        })
        .unwrap();
        st.upsert_thread(&StoredThread {
            thread_id: "u2".into(),
            name: "Trần Thị Bình".into(),
            is_group: false,
            last_ts: 1_700_000_004_000,
            ..Default::default()
        })
        .unwrap();
        st.upsert_message(&StoredMessage {
            msg_id: "m1".into(),
            thread_id: "u1".into(),
            sender_id: "u1".into(),
            sender_name: "An".into(),
            text: "Gửi báo cáo tiến độ quý này nhé".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_001_000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .unwrap();
        st.upsert_message(&StoredMessage {
            msg_id: "m2".into(),
            thread_id: "u1".into(),
            sender_id: "0".into(),
            sender_name: "Tôi".into(),
            text: "[Tập tin] bao_cao_quy_4.pdf".into(),
            msg_type: "chat.file".into(),
            ts: 1_700_000_002_000,
            is_outgoing: true,
            raw_json: json!({
                "href": "https://cdn.example.invalid/bao_cao_quy_4.pdf",
                "title": "bao_cao_quy_4.pdf"
            })
            .to_string(),
        })
        .unwrap();
        st.upsert_message(&StoredMessage {
            msg_id: "m3".into(),
            thread_id: "u2".into(),
            sender_id: "u2".into(),
            sender_name: "Bình".into(),
            text: "Tin nhắn bí mật của u2".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_004_000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .unwrap();
    }

    fn make_test_runtime(cfg: McpConfig, db_path: String) -> Arc<McpRuntime> {
        let sess = Session::new(false, false, false).expect("session init");
        let shared = Arc::new(Mutex::new(sess));
        McpRuntime::new(shared, db_path, cfg)
    }

    #[test]
    fn autoreply_rules_match_contains_exact_prefix_and_scope() {
        let rules = vec![
            AutoReplyRule {
                id: "r1".into(),
                keyword: "giá".into(),
                match_mode: "contains".into(),
                reply_text: "Bạn chờ chút nhé".into(),
                enabled: true,
                scope: "direct".into(),
            },
            AutoReplyRule {
                id: "r2".into(),
                keyword: "ping".into(),
                match_mode: "exact".into(),
                reply_text: "pong".into(),
                enabled: true,
                scope: "group".into(),
            },
            AutoReplyRule {
                id: "r3".into(),
                keyword: "/help".into(),
                match_mode: "prefix".into(),
                reply_text: "Danh sách lệnh".into(),
                enabled: true,
                scope: "all".into(),
            },
        ];
        assert_eq!(
            match_autoreply_rule(&rules, "Cho mình hỏi giá sản phẩm", false).map(|r| r.id),
            Some("r1".into())
        );
        assert!(match_autoreply_rule(&rules, "Cho mình hỏi giá", true).is_none());
        assert_eq!(
            match_autoreply_rule(&rules, "PING", true).map(|r| r.id),
            Some("r2".into())
        );
        assert_eq!(
            match_autoreply_rule(&rules, "/help bao cao", true).map(|r| r.id),
            Some("r3".into())
        );
    }

    #[tokio::test]
    async fn mcp_and_rest_handlers_expose_tools_search_and_schedule() {
        let ws = TempWorkspace::new("protocol");
        let db = ws.db_path();
        seed_store(&db);
        let cfg = McpConfig {
            download_dir: ws.dir.join("downloads"),
            ..McpConfig::default()
        };
        let rt = make_test_runtime(cfg, db);

        // 1. Initialize & protocol version negotiation
        let init_2025 = handle_mcp_message(
            &rt,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2025-03-26" }
            }),
        )
        .await
        .expect("initialize response");
        assert_eq!(init_2025["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(
            init_2025["result"]["capabilities"]["resources"]["subscribe"],
            true
        );

        let init_2024 = handle_mcp_message(
            &rt,
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "initialize",
                "params": { "protocolVersion": "2024-11-05" }
            }),
        )
        .await
        .expect("initialize 2024 response");
        assert_eq!(init_2024["result"]["protocolVersion"], "2024-11-05");

        // 2. Notification returns None & ping returns {}
        assert!(handle_mcp_message(
            &rt,
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        )
        .await
        .is_none());
        let pong = handle_mcp_message(&rt, &json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" }))
            .await
            .unwrap();
        assert_eq!(pong["result"], json!({}));

        // 3. Batch array drops notifications cleanly
        let batch = handle_mcp_message(
            &rt,
            &json!([
                { "jsonrpc": "2.0", "method": "notifications/initialized" },
                { "jsonrpc": "2.0", "id": 10, "method": "tools/list" }
            ]),
        )
        .await
        .expect("batch response");
        let batch_arr = batch.as_array().expect("batch array");
        assert_eq!(batch_arr.len(), 1);
        let tools_arr = batch_arr[0]["result"]["tools"].as_array().unwrap();
        assert!(
            tools_arr.len() >= 41,
            "INV: expected full 41-tool MCP catalog, got {}",
            tools_arr.len()
        );
        assert!(
            tools_arr.iter().any(|t| t["name"] == "zalo_privacy"),
            "zalo_privacy must be present in tools/list"
        );

        // 4. Resources & templates & subscriptions & prompts
        let res_list = handle_mcp_message(
            &rt,
            &json!({ "jsonrpc": "2.0", "id": 11, "method": "resources/list" }),
        )
        .await
        .unwrap();
        assert_eq!(res_list["result"]["resources"].as_array().unwrap().len(), 6);

        let tpl_list = handle_mcp_message(
            &rt,
            &json!({ "jsonrpc": "2.0", "id": 12, "method": "resources/templates/list" }),
        )
        .await
        .unwrap();
        assert_eq!(
            tpl_list["result"]["resourceTemplates"]
                .as_array()
                .unwrap()
                .len(),
            2
        );

        let read_msgs = handle_mcp_message(
            &rt,
            &json!({
                "jsonrpc": "2.0",
                "id": 13,
                "method": "resources/read",
                "params": { "uri": "zalo://threads/u1/messages" }
            }),
        )
        .await
        .unwrap();
        let txt = read_msgs["result"]["contents"][0]["text"].as_str().unwrap();
        assert!(txt.contains("bao_cao_quy_4.pdf"));

        let read_unknown = handle_mcp_message(
            &rt,
            &json!({
                "jsonrpc": "2.0",
                "id": 14,
                "method": "resources/read",
                "params": { "uri": "zalo://nonexistent" }
            }),
        )
        .await
        .unwrap();
        assert_eq!(read_unknown["error"]["code"], -32602);

        let sub_ok = handle_mcp_message(
            &rt,
            &json!({
                "jsonrpc": "2.0",
                "id": 15,
                "method": "resources/subscribe",
                "params": { "uri": "zalo://threads/u1/messages" }
            }),
        )
        .await
        .unwrap();
        assert!(sub_ok.get("error").is_none());

        let prompts_list = handle_mcp_message(
            &rt,
            &json!({ "jsonrpc": "2.0", "id": 16, "method": "prompts/list" }),
        )
        .await
        .unwrap();
        assert_eq!(
            prompts_list["result"]["prompts"].as_array().unwrap().len(),
            4
        );

        let prompt_get = handle_mcp_message(
            &rt,
            &json!({
                "jsonrpc": "2.0",
                "id": 17,
                "method": "prompts/get",
                "params": {
                    "name": "zalo_summarize_thread",
                    "arguments": { "thread_id": "u1", "limit": 10 }
                }
            }),
        )
        .await
        .unwrap();
        assert!(prompt_get["result"]["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains("tiến độ quý này"));

        // 5. Diacritic-insensitive search & schedule over REST
        let (st_search, search_body) = handle_rest_request_with_runtime(
            &rt,
            "GET",
            "/api/v1/search?q=bao%20cao%20tien%20do",
            "",
        )
        .await;
        assert_eq!(st_search, 200);
        assert_eq!(search_body["count"], 1);
        assert_eq!(search_body["results"][0]["message"]["msg_id"], "m1");

        let (st_sched, sched_body) = handle_rest_request_with_runtime(
            &rt,
            "POST",
            "/api/v1/messages/schedule",
            r#"{"to_id":"u1","text":"Nhắc họp","when":"+15m"}"#,
        )
        .await;
        assert_eq!(st_sched, 200);
        let sched_id = sched_body["scheduled"]["id"].as_i64().unwrap();

        let (st_cancel, cancel_body) = handle_rest_request_with_runtime(
            &rt,
            "DELETE",
            &format!("/api/v1/scheduled/{sched_id}"),
            "",
        )
        .await;
        assert_eq!(st_cancel, 200);
        assert_eq!(cancel_body["cancelled"], true);

        rt.shutdown();
    }

    #[tokio::test]
    async fn guardrails_enforce_read_only_allowed_threads_path_traversal_and_constant_time() {
        let ws = TempWorkspace::new("guardrails");
        let db = ws.db_path();
        seed_store(&db);

        let allowed_upload = ws.dir.join("allowed_uploads");
        let forbidden_upload = ws.dir.join("forbidden_uploads");
        let _ = std::fs::create_dir_all(&allowed_upload);
        let _ = std::fs::create_dir_all(&forbidden_upload);
        let ok_file = allowed_upload.join("note.txt");
        let bad_file = forbidden_upload.join("secret.txt");
        std::fs::write(&ok_file, b"hello").unwrap();
        std::fs::write(&bad_file, b"topsecret").unwrap();

        let mut allowed = std::collections::HashSet::new();
        allowed.insert("u1".into());
        allowed.insert("12345".into());

        let cfg = McpConfig {
            read_only: true,
            allowed_threads: Some(allowed),
            download_dir: ws.dir.join("dl"),
            upload_roots: Some(vec![allowed_upload.clone()]),
            ..McpConfig::default()
        };

        assert!(constant_time_eq(b"abc123", b"abc123"));
        assert!(!constant_time_eq(b"abc123", b"abc124"));
        assert!(!constant_time_eq(b"abc123", b"abc1234"));

        // Safe download path stays strictly inside download_dir despite traversal input
        let safe_dl = cfg
            .resolve_safe_download_path("../../../../etc/passwd")
            .expect("resolve sanitized path");
        assert!(safe_dl.starts_with(cfg.download_dir.canonicalize().unwrap()));
        assert!(!safe_dl.to_string_lossy().contains(".."));

        // Upload root enforcement
        assert!(cfg
            .validate_upload_path(&ok_file.display().to_string())
            .is_ok());
        assert!(cfg
            .validate_upload_path(&bad_file.display().to_string())
            .is_err());

        // Thread key normalization for allow-list
        assert!(cfg.check_thread_allowed("g12345").is_ok());
        assert!(cfg.check_thread_allowed("group_12345").is_ok());
        assert!(cfg.check_thread_allowed("u2").is_err());

        let rt = make_test_runtime(cfg, db);

        // Read-only blocks mutations
        let send_res = execute_tool(
            &rt,
            "zalo_send_message",
            &json!({ "to_id": "u1", "text": "hi" }),
        )
        .await;
        assert!(send_res.is_error);
        let call_res = execute_tool(&rt, "zalo_call_start", &json!({ "partner_id": "u1" })).await;
        assert!(call_res.is_error);

        // Allow-list permits u1 and blocks u2 on tools & resources
        let u1_res = execute_tool(&rt, "zalo_get_messages", &json!({ "thread_id": "u1" })).await;
        assert!(!u1_res.is_error);
        let u2_res = execute_tool(&rt, "zalo_get_messages", &json!({ "thread_id": "u2" })).await;
        assert!(u2_res.is_error);

        let u2_resource = handle_mcp_message(
            &rt,
            &json!({
                "jsonrpc": "2.0",
                "id": 99,
                "method": "resources/read",
                "params": { "uri": "zalo://threads/u2/messages" }
            }),
        )
        .await
        .unwrap();
        assert!(u2_resource.get("error").is_some());

        // Global search filters out disallowed thread u2
        let global_search =
            execute_tool(&rt, "zalo_search_messages", &json!({ "query": "" })).await;
        let results = global_search.json_payload["results"].as_array().unwrap();
        assert!(results.iter().all(|r| r["message"]["thread_id"] != "u2"));

        rt.shutdown();
    }

    #[tokio::test]
    async fn event_bus_wait_for_events_and_filter() {
        let bus = Arc::new(McpEventBus::new());
        let bus_pub = Arc::clone(&bus);
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
            bus_pub.publish("status", None, json!({ "message": "ignored kind" }));
            bus_pub.publish(
                "message_received",
                Some("g9988".into()),
                json!({ "text": "xin chao" }),
            );
        });

        let kinds = vec!["message_received".to_string()];
        let hits = bus
            .wait_for_events(0, Some(&kinds), Some("group_9988"), 10, 2000)
            .await;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, "message_received");
        assert_eq!(hits[0].thread_id.as_deref(), Some("g9988"));
    }

    #[tokio::test]
    async fn call_events_png_frame_and_ai_audio_roundtrip() {
        let _audio_lock = media::lock_audio_test_async().await;
        let ws = TempWorkspace::new("call_media");
        let cfg = McpConfig {
            download_dir: ws.dir.join("dl"),
            ..McpConfig::default()
        };
        let rt = make_test_runtime(cfg, ws.db_path());

        rt.ingest_call_event(CallEvent::IncomingCall {
            call_id: 4242,
            caller_id: "u1".into(),
            caller_name: "An".into(),
            is_video: true,
            is_group: false,
        });
        rt.ingest_call_event(CallEvent::VideoFrame {
            key: "call_remote_video".into(),
            width: 2,
            height: 2,
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        });

        let status = execute_tool(&rt, "zalo_call_status", &json!({})).await;
        assert!(!status.is_error);
        assert_eq!(status.json_payload["call_state"]["state"], "incoming");
        assert_eq!(status.json_payload["call_state"]["call_id"], 4242);

        let frame_res = execute_tool(
            &rt,
            "zalo_call_capture_frame",
            &json!({ "source": "remote", "save_to_disk": true, "file_name": "frame.png" }),
        )
        .await;
        assert!(
            !frame_res.is_error,
            "capture frame err: {}",
            frame_res.json_payload
        );
        assert_eq!(frame_res.content.len(), 2);
        assert_eq!(frame_res.content[1]["type"], "image");
        assert_eq!(frame_res.content[1]["mimeType"], "image/png");
        let png_bytes = B64
            .decode(frame_res.content[1]["data"].as_str().unwrap())
            .unwrap();
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(
            std::path::Path::new(frame_res.json_payload["saved_path"].as_str().unwrap()).is_file()
        );

        // Test headless TTS WAV queue injection + recording lifecycle
        media::clear_call_audio_queue();
        let wav_bytes = media::encode_pcm_16k_to_wav(&[0.25f32; 320]);
        let send_audio = execute_tool(
            &rt,
            "zalo_call_send_audio",
            &json!({
                "action": "play",
                "audio_base64": B64.encode(&wav_bytes),
            }),
        )
        .await;
        assert!(
            !send_audio.is_error,
            "send audio err: {}",
            send_audio.json_payload
        );
        assert_eq!(send_audio.json_payload["enqueued_ms"], 20);
        assert_eq!(send_audio.json_payload["tx_queue_ms"], 20);

        let clear_audio =
            execute_tool(&rt, "zalo_call_send_audio", &json!({ "action": "clear" })).await;
        assert!(!clear_audio.is_error);
        assert_eq!(clear_audio.json_payload["tx_queue_ms"], 0);

        let rec_start =
            execute_tool(&rt, "zalo_call_record_audio", &json!({ "action": "start" })).await;
        assert!(!rec_start.is_error);
        let rec_stop = execute_tool(
            &rt,
            "zalo_call_record_audio",
            &json!({ "action": "stop", "file_name": "rx_cap.wav", "include_base64": true }),
        )
        .await;
        assert!(
            !rec_stop.is_error,
            "rec stop err: {}",
            rec_stop.json_payload
        );
        let saved_wav = PathBuf::from(
            rec_stop.json_payload["file"]["path"]
                .as_str()
                .or_else(|| rec_stop.json_payload["file"]["saved_path"].as_str())
                .expect("recorded WAV path in payload"),
        );
        assert!(saved_wav.is_file());
        let saved_bytes = std::fs::read(&saved_wav).unwrap();
        assert!(saved_bytes.starts_with(b"RIFF"));
        let wav_b64 = rec_stop.json_payload["audio_base64"].as_str().unwrap();
        assert!(B64.decode(wav_b64).unwrap().starts_with(b"RIFF"));

        rt.shutdown();
    }

    async fn read_raw_http_response(stream: &mut tokio::net::TcpStream) -> (u16, String, String) {
        let mut raw = Vec::new();
        let mut tmp = [0u8; 2048];
        let header_end = loop {
            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos;
            }
            let n = stream.read(&mut tmp).await.unwrap();
            assert!(n > 0, "unexpected EOF waiting for HTTP response headers");
            raw.extend_from_slice(&tmp[..n]);
        };
        let head = String::from_utf8_lossy(&raw[..header_end]).to_string();
        let status: u16 = head
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let cl: usize = head
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                if k.trim().eq_ignore_ascii_case("content-length") {
                    v.trim().parse().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0);
        let body_start = header_end + 4;
        while raw.len() < body_start + cl {
            let n = stream.read(&mut tmp).await.unwrap();
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&tmp[..n]);
        }
        let body = String::from_utf8_lossy(&raw[body_start..body_start + cl]).to_string();
        (status, head, body)
    }

    #[tokio::test]
    async fn http_transport_enforces_dns_rebinding_bearer_auth_fragmented_frames_and_sse() {
        let ws = TempWorkspace::new("http");
        let db = ws.db_path();
        seed_store(&db);
        let cfg = McpConfig {
            api_token: Some("secret-token-xyz".into()),
            download_dir: ws.dir.join("dl"),
            ..McpConfig::default()
        };
        let rt = make_test_runtime(cfg, db);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let rt_srv = Arc::clone(&rt);
        let srv_task = tokio::spawn(async move {
            let _ = serve_http_on_listener(rt_srv, listener).await;
        });

        // 1. Non-localhost Host rejected with 403 (DNS rebinding check)
        {
            let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
            let req = "GET /api/v1/status HTTP/1.1\r\nHost: evil.attacker.example\r\nAuthorization: Bearer secret-token-xyz\r\n\r\n";
            s.write_all(req.as_bytes()).await.unwrap();
            let (status, _, _) = read_raw_http_response(&mut s).await;
            assert_eq!(status, 403);
        }

        // 2. Wrong Bearer token rejected with 401
        {
            let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
            let req = format!(
                "GET /api/v1/status HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer wrong\r\n\r\n",
                addr.port()
            );
            s.write_all(req.as_bytes()).await.unwrap();
            let (status, _, _) = read_raw_http_response(&mut s).await;
            assert_eq!(status, 401);
        }

        // 3. Fragmented TCP write on POST /mcp works + returns Mcp-Session-Id
        {
            let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
            let payload = r#"{"jsonrpc":"2.0","id":77,"method":"ping"}"#;
            let part1 = format!(
                "POST /mcp HTTP/1.1\r\nHost: localhost:{}\r\nAuthorization: Bearer secret-token-xyz\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                addr.port(),
                payload.len(),
                &payload[..12]
            );
            s.write_all(part1.as_bytes()).await.unwrap();
            s.flush().await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            s.write_all(&payload.as_bytes()[12..]).await.unwrap();
            s.flush().await.unwrap();

            let (status, head, body) = read_raw_http_response(&mut s).await;
            assert_eq!(status, 200);
            assert!(head.to_ascii_lowercase().contains("mcp-session-id:"));
            let parsed: Value = serde_json::from_str(&body).unwrap();
            assert_eq!(parsed["id"], 77);
            assert_eq!(parsed["result"], json!({}));
        }

        // 4. GET /mcp SSE stream delivers endpoint handshake & live McpEvent
        {
            let s = tokio::net::TcpStream::connect(addr).await.unwrap();
            let (read_half, mut write_half) = s.into_split();
            let req = format!(
                "GET /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer secret-token-xyz\r\nAccept: text/event-stream\r\n\r\n",
                addr.port()
            );
            write_half.write_all(req.as_bytes()).await.unwrap();
            let mut reader = BufReader::new(read_half);
            let mut line = String::new();
            let mut saw_sse_header = false;
            for _ in 0..20 {
                line.clear();
                let n = tokio::time::timeout(
                    std::time::Duration::from_secs(2),
                    reader.read_line(&mut line),
                )
                .await
                .unwrap()
                .unwrap();
                if n == 0 {
                    break;
                }
                if line.to_ascii_lowercase().contains("text/event-stream") {
                    saw_sse_header = true;
                }
                if line.starts_with("data: /mcp") {
                    break;
                }
            }
            assert!(saw_sse_header, "expected text/event-stream SSE header");

            rt.events.publish(
                "message_received",
                Some("u1".into()),
                json!({ "text": "sse hello" }),
            );

            let mut saw_event = false;
            for _ in 0..10 {
                line.clear();
                let n = tokio::time::timeout(
                    std::time::Duration::from_secs(2),
                    reader.read_line(&mut line),
                )
                .await
                .unwrap()
                .unwrap();
                if n == 0 {
                    break;
                }
                if line.contains("sse hello") {
                    saw_event = true;
                    break;
                }
            }
            assert!(saw_event, "expected live event delivered over SSE");
        }

        rt.shutdown();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), srv_task).await;
    }
}
