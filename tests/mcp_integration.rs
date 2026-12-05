//! End-to-end integration tests for the `ctdozlite` MCP stdio binary and local HTTP/SSE transport.

use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

use zalo_rust::api_mcp::{handle_mcp_request_bound, serve_http_on_listener, McpConfig, McpRuntime};
use zalo_rust::session::Session;
use zalo_rust::store::{MessageStore, StoredMessage, StoredThread};

static E2E_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempFixture(PathBuf);

impl TempFixture {
    fn new(tag: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = E2E_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ctdozlite-mcp-e2e-{tag}-{}-{nonce}-{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn mcp_stdio_binary_emits_only_valid_jsonrpc_even_in_dev_mode() {
    let fixture = TempFixture::new("stdio");
    let data_dir = fixture.0.join("data");
    std::fs::create_dir_all(&data_dir).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_ctdozlite"))
        .args(["--data-dir", data_dir.to_str().unwrap(), "--mcp", "--dev"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn ctdozlite --mcp --dev");

    {
        let mut stdin = child.stdin.take().expect("piped stdin");
        let requests = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"zalo_status","arguments":{}}}"#,
        ];
        for line in requests {
            writeln!(stdin, "{line}").expect("write json-rpc line");
        }
        stdin.flush().expect("flush stdin");
    }

    let output = child
        .wait_with_output()
        .expect("wait for ctdozlite --mcp exit");
    let stderr_str = String::from_utf8_lossy(&output.stderr);
    let stdout_str = String::from_utf8_lossy(&output.stdout);

    assert!(
        output.status.success(),
        "ctdozlite --mcp exited non-zero ({:?}): stderr={stderr_str}",
        output.status.code()
    );
    assert!(
        stderr_str.contains("[DEV MODE ACTIVATED]"),
        "expected dev diagnostic banner on stderr, got: {stderr_str}"
    );

    let mut responses = Vec::new();
    for (idx, line) in stdout_str.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed: Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
            panic!("stdout line {idx} is not valid JSON-RPC ({e}): {trimmed:?}")
        });
        assert_eq!(parsed["jsonrpc"], "2.0");
        responses.push(parsed);
    }

    assert_eq!(
        responses.len(),
        3,
        "expected 3 JSON-RPC responses (notification must yield none), got stdout: {stdout_str}"
    );

    let init = responses
        .iter()
        .find(|r| r["id"] == 1)
        .expect("initialize response id=1");
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(init["result"]["serverInfo"]["name"], "ctdozlite-mcp");

    let list = responses
        .iter()
        .find(|r| r["id"] == 2)
        .expect("tools/list response id=2");
    let tools = list["result"]["tools"].as_array().unwrap();
    assert!(
        tools.len() >= 41,
        "expected full 41-tool MCP catalog, got {}",
        tools.len()
    );
    assert!(
        tools.iter().any(|t| t["name"] == "zalo_privacy"),
        "expected zalo_privacy in tools/list"
    );

    let status_call = responses
        .iter()
        .find(|r| r["id"] == 3)
        .expect("tools/call response id=3");
    assert_eq!(status_call["result"]["isError"], false);
    let status_text = status_call["result"]["content"][0]["text"]
        .as_str()
        .expect("status text block");
    assert!(status_text.contains("ctdozlite"));
}

#[tokio::test]
async fn bound_thread_and_zalo_privacy_enforce_scope() {
    let fixture = TempFixture::new("bound-privacy");
    let db_path = fixture.0.join("bound.db").display().to_string();
    {
        let mut st = MessageStore::open(&db_path).unwrap();
        st.upsert_thread(&StoredThread {
            thread_id: "t_bound".into(),
            name: "Bound".into(),
            is_group: false,
            last_ts: 1000,
            ..Default::default()
        })
        .unwrap();
        st.upsert_thread(&StoredThread {
            thread_id: "t_other".into(),
            name: "Other".into(),
            is_group: false,
            last_ts: 2000,
            ..Default::default()
        })
        .unwrap();
    }

    let sess = Arc::new(Mutex::new(Session::new(false, false, false).unwrap()));
    let bound = Some("t_bound".to_string());

    let priv_off = handle_mcp_request_bound(
        &sess,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "zalo_privacy",
                "arguments": { "action": "status", "thread_id": "t_bound" }
            }
        }),
        &db_path,
        &bound,
    )
    .await
    .unwrap();
    assert_eq!(priv_off["result"]["isError"], false);
    assert!(priv_off["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("false"));

    let priv_on = handle_mcp_request_bound(
        &sess,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "zalo_privacy",
                "arguments": { "action": "on", "thread_id": "t_bound" }
            }
        }),
        &db_path,
        &bound,
    )
    .await
    .unwrap();
    assert_eq!(priv_on["result"]["isError"], false);
    assert!(priv_on["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("true"));

    let wrong_tid = handle_mcp_request_bound(
        &sess,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "zalo_get_messages",
                "arguments": { "thread_id": "t_other" }
            }
        }),
        &db_path,
        &bound,
    )
    .await
    .unwrap();
    assert_eq!(wrong_tid["result"]["isError"], true);
    assert!(wrong_tid["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("wrong_thread:"));

    let blocked_search = handle_mcp_request_bound(
        &sess,
        &json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "zalo_search_messages",
                "arguments": { "query": "test" }
            }
        }),
        &db_path,
        &bound,
    )
    .await
    .unwrap();
    assert_eq!(blocked_search["result"]["isError"], true);
    assert!(blocked_search["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("wrong_thread:"));
}

async fn send_http(addr: std::net::SocketAddr, req: &str) -> (u16, String, String) {
    let mut stream = TcpStream::connect(addr)
        .await
        .expect("connect loopback HTTP");
    stream.write_all(req.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();

    let mut raw = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        let n = stream.read(&mut tmp).await.unwrap();
        assert!(n > 0, "EOF before HTTP headers");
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
async fn mcp_http_loopback_end_to_end_guardrails_and_rest() {
    let fixture = TempFixture::new("http-e2e");
    let db_path = fixture.0.join("e2e.db").display().to_string();
    {
        let mut st = MessageStore::open(&db_path).unwrap();
        st.upsert_thread(&StoredThread {
            thread_id: "u_allow".into(),
            name: "Khách VIP".into(),
            is_group: false,
            last_ts: 1000,
            ..Default::default()
        })
        .unwrap();
        st.upsert_thread(&StoredThread {
            thread_id: "u_block".into(),
            name: "Riêng tư".into(),
            is_group: false,
            last_ts: 2000,
            ..Default::default()
        })
        .unwrap();
        st.upsert_message(&StoredMessage {
            msg_id: "m_ok".into(),
            thread_id: "u_allow".into(),
            sender_id: "u_allow".into(),
            sender_name: "VIP".into(),
            text: "Nhận dự toán tháng 5".into(),
            msg_type: "chat.text".into(),
            ts: 1000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .unwrap();
        st.upsert_message(&StoredMessage {
            msg_id: "m_hide".into(),
            thread_id: "u_block".into(),
            sender_id: "u_block".into(),
            sender_name: "Riêng tư".into(),
            text: "Bí mật không thuộc phạm vi".into(),
            msg_type: "chat.text".into(),
            ts: 2000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .unwrap();
    }

    let mut allowed = HashSet::new();
    allowed.insert("u_allow".into());
    let cfg = McpConfig {
        read_only: true,
        api_token: Some("tok-e2e".into()),
        allowed_threads: Some(allowed),
        download_dir: fixture.0.join("downloads"),
        ..McpConfig::default()
    };

    let sess = Session::new(false, false, false).unwrap();
    let rt = McpRuntime::new(Arc::new(Mutex::new(sess)), db_path, cfg);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let rt_srv = Arc::clone(&rt);
    let srv = tokio::spawn(async move {
        let _ = serve_http_on_listener(rt_srv, listener).await;
    });

    let (st_bad_host, _, _) = send_http(
        addr,
        "GET /api/v1/status HTTP/1.1\r\nHost: evil.invalid\r\nAuthorization: Bearer tok-e2e\r\n\r\n",
    )
    .await;
    assert_eq!(st_bad_host, 403);

    let (st_unauth, _, _) = send_http(
        addr,
        &format!(
            "GET /api/v1/status HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            addr.port()
        ),
    )
    .await;
    assert_eq!(st_unauth, 401);

    let (st_ok, _, status_body) = send_http(
        addr,
        &format!(
            "GET /api/v1/status HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer tok-e2e\r\n\r\n",
            addr.port()
        ),
    )
    .await;
    assert_eq!(st_ok, 200);
    let status_json: Value = serde_json::from_str(&status_body).unwrap();
    assert_eq!(status_json["guardrails"]["read_only"], true);

    let send_payload = r#"{"to_id":"u_allow","text":"test"}"#;
    let (st_ro, _, _) = send_http(
        addr,
        &format!(
            "POST /api/v1/messages/send HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer tok-e2e\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            addr.port(),
            send_payload.len(),
            send_payload
        ),
    )
    .await;
    assert_eq!(st_ro, 403);

    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2025-03-26" }
    })
    .to_string();
    let (st_init, head_init, body_init) = send_http(
        addr,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: localhost:{}\r\nAuthorization: Bearer tok-e2e\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            addr.port(),
            init_req.len(),
            init_req
        ),
    )
    .await;
    assert_eq!(st_init, 200);
    assert!(head_init.to_ascii_lowercase().contains("mcp-session-id:"));
    let init_json: Value = serde_json::from_str(&body_init).unwrap();
    assert_eq!(init_json["result"]["protocolVersion"], "2025-03-26");

    let search_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "zalo_search_messages",
            "arguments": { "query": "" }
        }
    })
    .to_string();
    let (st_search, _, body_search) = send_http(
        addr,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: localhost:{}\r\nAuthorization: Bearer tok-e2e\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            addr.port(),
            search_req.len(),
            search_req
        ),
    )
    .await;
    assert_eq!(st_search, 200);
    let search_rpc: Value = serde_json::from_str(&body_search).unwrap();
    assert_eq!(search_rpc["result"]["isError"], false);
    let text = search_rpc["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("u_allow"));
    assert!(!text.contains("u_block"));

    rt.shutdown();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(1), srv).await;
}
