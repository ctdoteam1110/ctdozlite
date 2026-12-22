use rusqlite::Connection;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use zalo_rust::cli::{
    completions, is_cli_invocation, mark_send_result, parse_args, parse_since_ms, read_allowlist,
    run, CliContext, CliError, CliOutcome, Command, ExitCode, ExportFormat, SendAction, Shell,
};

const BASE_TS: i64 = 1_700_000_000_000;

fn create_db(path: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE messages (
            msg_id TEXT PRIMARY KEY,
            thread_id TEXT NOT NULL,
            sender_id TEXT,
            sender_name TEXT,
            text TEXT,
            msg_type TEXT,
            ts INTEGER,
            is_outgoing INTEGER,
            raw_json TEXT,
            startup_snapshot_json TEXT NOT NULL DEFAULT '',
            cli_msg_id TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX idx_thread_ts ON messages(thread_id, ts);
        CREATE TABLE threads (
            thread_id TEXT PRIMARY KEY,
            name TEXT,
            is_group INTEGER,
            last_ts INTEGER,
            vanish_duration_sec INTEGER NOT NULL DEFAULT 0,
            vanish_started_at_sec INTEGER NOT NULL DEFAULT 0,
            last_read_msg_id TEXT NOT NULL DEFAULT '',
            contact_name INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE storage_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE history_backfill_state (
            thread_id TEXT NOT NULL,
            source TEXT NOT NULL,
            cursor TEXT NOT NULL DEFAULT '',
            is_old INTEGER NOT NULL DEFAULT 0,
            pages_done INTEGER NOT NULL DEFAULT 0,
            messages_inserted INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'pending',
            last_error TEXT NOT NULL DEFAULT '',
            updated_at INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY(thread_id, source)
        );
        CREATE VIRTUAL TABLE messages_fts USING fts5(body, sender);
        PRAGMA user_version = 9;",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO threads(thread_id, name, is_group, last_ts, last_read_msg_id, contact_name) \
         VALUES ('t1', 'Lan', 0, ?1, 'm2', 1), ('g1', 'Nhóm dự án', 1, 0, '', 0)",
        [BASE_TS + 1_000],
    )
    .unwrap();
    let messages = [
        ("m1", "t1", "u1", "Lan", "Xin chào 100% nhé", BASE_TS, 0, ""),
        (
            "m2",
            "t1",
            "me",
            "Tôi",
            "Báo cáo đã xong",
            BASE_TS + 1_000,
            1,
            "c2",
        ),
        (
            "m3",
            "g1",
            "u2",
            "Minh",
            "Xin chào nhóm",
            BASE_TS + 2_000,
            0,
            "",
        ),
        ("m4", "g1", "u3", "Đức", "Hẹn mai", BASE_TS + 3_000, 0, ""),
    ];
    for (msg_id, thread_id, sender_id, sender_name, text, ts, outgoing, cli_msg_id) in messages {
        conn.execute(
            "INSERT INTO messages(msg_id, thread_id, sender_id, sender_name, text, msg_type, ts, \
             is_outgoing, raw_json, cli_msg_id) VALUES (?1, ?2, ?3, ?4, ?5, 'webchat', ?6, ?7, \
             '{\"secret\":\"raw-secret\"}', ?8)",
            rusqlite::params![
                msg_id,
                thread_id,
                sender_id,
                sender_name,
                text,
                ts,
                outgoing,
                cli_msg_id
            ],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO history_backfill_state(thread_id, source, cursor, is_old, pages_done, \
         messages_inserted, status, last_error, updated_at) VALUES \
         ('t1', 'history', 'cursor-secret-1', 0, 2, 10, 'done', '', 1700000100), \
         ('g1', 'history', '', 1, 1, 3, 'error', 'mất mạng', 1700000200)",
        [],
    )
    .unwrap();
}

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("history.db");
    create_db(&db_path);
    (dir, db_path)
}

fn context(db_path: &Path) -> CliContext {
    CliContext::new(db_path.to_path_buf())
}

fn run_args(db_path: &Path, args: &[&str]) -> CliOutcome {
    let owned: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    run(owned, &context(db_path))
}

fn stdout_json(outcome: &CliOutcome) -> Value {
    assert_eq!(outcome.exit_code, ExitCode::Success, "{}", outcome.stderr);
    serde_json::from_str(&outcome.stdout).unwrap()
}

fn item_ids(value: &Value) -> Vec<&str> {
    value["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["msg_id"].as_str().unwrap())
        .collect()
}

#[test]
fn parses_commands_global_flags_and_equals_values() {
    assert!(is_cli_invocation(&["threads".to_string()]));
    assert!(is_cli_invocation(&[
        "cli".to_string(),
        "--json".to_string(),
        "status".to_string()
    ]));
    assert!(!is_cli_invocation(&["--tui".to_string()]));
    assert!(!is_cli_invocation(&[]));

    let parsed = parse_args(["cli", "--db=/tmp/a.db", "--json", "threads", "--limit=5"]).unwrap();
    assert!(parsed.global.json);
    assert_eq!(parsed.global.db_path, Some(PathBuf::from("/tmp/a.db")));
    assert_eq!(
        parsed.command,
        Command::Threads {
            limit: 5,
            since_ms: None
        }
    );

    let parsed = parse_args(["export", "--json"]).unwrap();
    assert_eq!(
        parsed.command,
        Command::Export {
            thread_id: None,
            format: ExportFormat::Json,
            limit: 1_000,
            since_ms: None
        }
    );

    let parsed = parse_args(["send", "--thread", "t1", "--", "--json", "xin", "chào"]).unwrap();
    match parsed.command {
        Command::Send(send) => {
            assert_eq!(send.text, "--json xin chào");
            assert!(!send.confirm);
        }
        other => panic!("expected send command, got {other:?}"),
    }
}

#[test]
fn parse_errors_use_usage_exit_code() {
    for args in [
        vec!["unknown"],
        vec!["threads", "--limit", "0"],
        vec!["threads", "--limit", "1001"],
        vec!["threads", "--bogus"],
        vec!["messages"],
        vec!["search"],
        vec!["export", "--format", "pdf"],
        vec!["export", "--json", "--format", "md"],
        vec!["completions", "powershell"],
        vec!["send", "--thread", "t1", "--confirm", "--dry-run", "hi"],
        vec!["send", "--thread", "t1", "--idempotency-key", "short", "hi"],
        vec!["status", "extra"],
    ] {
        let error = parse_args(args).unwrap_err();
        assert_eq!(error.exit_code(), ExitCode::Usage, "{error}");
    }
    assert_eq!(ExitCode::Success.code(), 0);
    assert_eq!(ExitCode::Usage.code(), 2);
    assert_eq!(ExitCode::NotFound.code(), 3);
    assert_eq!(ExitCode::Database.code(), 4);
    assert_eq!(ExitCode::Denied.code(), 5);
    assert_eq!(ExitCode::Duplicate.code(), 6);
    assert_eq!(ExitCode::Io.code(), 7);
}

#[test]
fn since_accepts_seconds_milliseconds_and_utc_dates() {
    assert_eq!(parse_since_ms("1700000000").unwrap(), BASE_TS);
    assert_eq!(parse_since_ms("1700000000000").unwrap(), BASE_TS);
    assert_eq!(parse_since_ms("2023-11-14").unwrap(), 1_699_920_000_000);
    assert_eq!(parse_since_ms("2023-11-14T22:13:20Z").unwrap(), BASE_TS);
    assert!(parse_since_ms("2023-02-30").is_err());
    assert!(parse_since_ms("-1").is_err());
    assert!(parse_since_ms("2023-11-14T22:13:20+07:00").is_err());
}

#[test]
fn status_and_threads_json_are_stable_and_filtered() {
    let (_dir, db_path) = fixture();
    let outcome = run_args(&db_path, &["status", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["command"], "status");
    assert_eq!(value["status"]["schema_version"], 9);
    assert_eq!(value["status"]["thread_count"], 2);
    assert_eq!(value["status"]["group_count"], 1);
    assert_eq!(value["status"]["message_count"], 4);
    assert_eq!(value["status"]["outgoing_count"], 1);
    assert_eq!(value["status"]["incoming_count"], 3);
    assert_eq!(value["status"]["fts_available"], true);
    assert!(!outcome.stdout.contains("raw-secret"));

    let outcome = run_args(&db_path, &["threads", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["count"], 2);
    assert_eq!(value["items"][0]["thread_id"], "g1");
    assert_eq!(value["items"][0]["message_count"], 2);
    assert_eq!(value["items"][0]["last_activity_ms"], BASE_TS + 3_000);
    assert_eq!(value["items"][1]["thread_id"], "t1");
    assert_eq!(value["items"][1]["contact_name"], true);
    assert_eq!(value["items"][1]["last_read_msg_id"], "m2");

    let since = (BASE_TS + 2_000).to_string();
    let outcome = run_args(&db_path, &["threads", "--json", "--since", &since]);
    let value = stdout_json(&outcome);
    assert_eq!(value["count"], 1);
    assert_eq!(value["items"][0]["thread_id"], "g1");
}

#[test]
fn messages_returns_newest_limit_in_chronological_order() {
    let (_dir, db_path) = fixture();
    let outcome = run_args(
        &db_path,
        &["messages", "--thread", "t1", "--json", "--limit", "1"],
    );
    let value = stdout_json(&outcome);
    assert_eq!(item_ids(&value), ["m2"]);
    assert_eq!(value["items"][0]["cli_msg_id"], "c2");
    assert_eq!(value["items"][0]["ts_iso"], "2023-11-14T22:13:21Z");

    let outcome = run_args(&db_path, &["messages", "t1", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(item_ids(&value), ["m1", "m2"]);

    let since = (BASE_TS + 1_000).to_string();
    let outcome = run_args(
        &db_path,
        &["messages", "--thread", "t1", "--json", "--since", &since],
    );
    assert_eq!(item_ids(&stdout_json(&outcome)), ["m2"]);

    let outcome = run_args(&db_path, &["messages", "--thread", "missing", "--json"]);
    assert_eq!(outcome.exit_code, ExitCode::NotFound);
    assert!(outcome.stderr.contains("missing"));
}

#[test]
fn search_is_substring_escaped_and_filterable() {
    let (_dir, db_path) = fixture();
    let outcome = run_args(&db_path, &["search", "Xin", "chào", "--json"]);
    assert_eq!(item_ids(&stdout_json(&outcome)), ["m3", "m1"]);

    let outcome = run_args(&db_path, &["search", "100%", "--json"]);
    assert_eq!(item_ids(&stdout_json(&outcome)), ["m1"]);

    let outcome = run_args(
        &db_path,
        &["search", "Xin chào", "--thread", "t1", "--json"],
    );
    assert_eq!(item_ids(&stdout_json(&outcome)), ["m1"]);

    let outcome = run_args(&db_path, &["search", "không có", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["count"], 0);
}

#[test]
fn export_supports_markdown_text_and_json_without_raw_json() {
    let (_dir, db_path) = fixture();
    let outcome = run_args(&db_path, &["export", "--thread", "t1", "--format", "md"]);
    assert_eq!(outcome.exit_code, ExitCode::Success);
    assert!(outcome.stdout.contains("# Xuất hội thoại t1"));
    assert!(outcome.stdout.contains("Báo cáo đã xong"));
    assert!(!outcome.stdout.contains("raw-secret"));

    let outcome = run_args(&db_path, &["export", "--format", "txt", "--limit", "2"]);
    assert!(outcome.stdout.contains("Tổng số tin nhắn: 2"));
    assert!(outcome.stdout.contains("Xin chào nhóm"));
    assert!(outcome.stdout.contains("Hẹn mai"));
    assert!(!outcome.stdout.contains("Báo cáo đã xong"));

    let outcome = run_args(&db_path, &["export", "--format", "json", "--limit", "2"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["command"], "export");
    assert_eq!(item_ids(&value), ["m3", "m4"]);
    assert!(!outcome.stdout.contains("raw-secret"));

    let outcome = run_args(&db_path, &["export", "--thread", "missing"]);
    assert_eq!(outcome.exit_code, ExitCode::NotFound);
}

#[test]
fn doctor_reports_ok_missing_database_and_missing_core_tables() {
    let (dir, db_path) = fixture();
    let outcome = run_args(&db_path, &["doctor", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["doctor"]["ok"], true);
    let checks = value["doctor"]["checks"].as_array().unwrap();
    assert!(checks
        .iter()
        .any(|check| check["name"] == "quick_check" && check["status"] == "pass"));

    let missing = dir.path().join("missing.db");
    let outcome = run_args(&missing, &["doctor", "--json"]);
    assert_eq!(outcome.exit_code, ExitCode::Database);
    let value: Value = serde_json::from_str(&outcome.stdout).unwrap();
    assert_eq!(value["doctor"]["ok"], false);
    assert_eq!(value["doctor"]["checks"][0]["name"], "database_file");

    let empty = dir.path().join("empty.db");
    drop(Connection::open(&empty).unwrap());
    let outcome = run_args(&empty, &["doctor", "--json"]);
    assert_eq!(outcome.exit_code, ExitCode::Database);
    let value: Value = serde_json::from_str(&outcome.stdout).unwrap();
    assert_eq!(value["doctor"]["ok"], false);
    assert!(value["doctor"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|check| check["name"] == "table_messages" && check["status"] == "fail"));

    let outcome = run_args(&empty, &["status", "--json"]);
    assert_eq!(outcome.exit_code, ExitCode::Database);
}

#[test]
fn sync_status_summarizes_backfill_without_leaking_cursor() {
    let (_dir, db_path) = fixture();
    let outcome = run_args(&db_path, &["sync-status", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["sync"]["available"], true);
    assert_eq!(value["sync"]["counts_by_status"]["done"], 1);
    assert_eq!(value["sync"]["counts_by_status"]["error"], 1);
    assert_eq!(value["sync"]["total_pages_done"], 3);
    assert_eq!(value["sync"]["total_messages_inserted"], 13);
    assert_eq!(value["sync"]["rows"][0]["thread_id"], "g1");
    assert_eq!(value["sync"]["rows"][1]["has_cursor"], true);
    assert!(!outcome.stdout.contains("cursor-secret-1"));

    let outcome = run_args(&db_path, &["sync-status", "--thread", "t1", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["sync"]["rows"].as_array().unwrap().len(), 1);
    assert_eq!(value["sync"]["total_messages_inserted"], 10);
}

#[test]
fn sync_status_and_old_schema_columns_are_tolerated() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("old.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(
        "CREATE TABLE messages (
            msg_id TEXT PRIMARY KEY,
            thread_id TEXT NOT NULL,
            sender_id TEXT,
            sender_name TEXT,
            text TEXT,
            msg_type TEXT,
            ts INTEGER,
            is_outgoing INTEGER,
            raw_json TEXT
        );
        CREATE TABLE threads (
            thread_id TEXT PRIMARY KEY,
            name TEXT,
            is_group INTEGER,
            last_ts INTEGER
        );
        INSERT INTO threads VALUES ('t1', 'Lan', 0, 1000);
        INSERT INTO messages VALUES ('m1', 't1', 'u1', 'Lan', 'hi', 'webchat', 1000, 0, '{}');
        PRAGMA user_version = 7;",
    )
    .unwrap();
    drop(conn);

    let outcome = run_args(&db_path, &["messages", "--thread", "t1", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["items"][0]["cli_msg_id"], "");

    let outcome = run_args(&db_path, &["sync-status", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["sync"]["available"], false);
    assert_eq!(value["sync"]["latest_message_ts_ms"], 1000);

    let outcome = run_args(&db_path, &["doctor", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["doctor"]["ok"], true);
    assert!(value["doctor"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|check| check["name"] == "schema_version" && check["status"] == "warn"));
}

#[test]
fn read_commands_do_not_modify_database_file() {
    let (_dir, db_path) = fixture();
    let before = fs::read(&db_path).unwrap();
    for args in [
        vec!["status", "--json"],
        vec!["threads", "--json"],
        vec!["messages", "--thread", "t1", "--json"],
        vec!["search", "Xin", "--json"],
        vec!["export", "--format", "json"],
        vec!["doctor", "--json"],
        vec!["sync-status", "--json"],
    ] {
        let outcome = run_args(&db_path, &args);
        assert_eq!(outcome.exit_code, ExitCode::Success, "{}", outcome.stderr);
    }
    assert_eq!(fs::read(&db_path).unwrap(), before);
    assert!(!PathBuf::from(format!("{}-wal", db_path.display())).exists());
    assert!(!PathBuf::from(format!("{}-shm", db_path.display())).exists());
}

#[test]
fn completions_cover_all_shells_and_commands() {
    for shell in [Shell::Zsh, Shell::Bash, Shell::Fish] {
        let script = completions(shell);
        for command in [
            "status",
            "threads",
            "messages",
            "search",
            "export",
            "doctor",
            "sync-status",
            "completions",
            "send",
            "help",
        ] {
            assert!(
                script.contains(command),
                "{} missing {command}",
                shell.as_str()
            );
        }
        assert!(script.contains("--idempotency-key"));
    }
    assert!(completions(Shell::Zsh).contains("#compdef ctdozlite"));
    assert!(completions(Shell::Bash).contains("complete -F _ctdozlite ctdozlite"));
    assert!(completions(Shell::Fish).contains("complete -c ctdozlite"));
}

#[test]
fn help_is_available_as_text_and_json() {
    let (_dir, db_path) = fixture();
    let outcome = run_args(&db_path, &["help", "send"]);
    assert_eq!(outcome.exit_code, ExitCode::Success);
    assert!(outcome.stdout.contains("--confirm"));
    assert!(outcome.stdout.contains("SendPlan"));

    let outcome = run_args(&db_path, &["threads", "--help"]);
    assert!(outcome.stdout.contains("threads"));

    let outcome = run_args(&db_path, &["help", "--json"]);
    let value = stdout_json(&outcome);
    assert_eq!(value["command"], "help");
    assert!(value["usage"].as_str().unwrap().contains("sync-status"));
}

#[test]
fn allowlist_accepts_lines_and_json() {
    let dir = tempfile::tempdir().unwrap();
    let lines = dir.path().join("allow.txt");
    fs::write(&lines, "# nhóm được phép\nt1\ng1, t2\n\n").unwrap();
    assert_eq!(read_allowlist(&lines).unwrap(), ["t1", "g1", "t2"]);

    let json_path = dir.path().join("allow.json");
    fs::write(&json_path, "{\"threads\":[\"t1\",\"g1\"]}").unwrap();
    assert_eq!(read_allowlist(&json_path).unwrap(), ["t1", "g1"]);

    let array_path = dir.path().join("allow-array.json");
    fs::write(&array_path, "[\"t1\"]").unwrap();
    assert_eq!(read_allowlist(&array_path).unwrap(), ["t1"]);
}

#[test]
fn send_dry_run_does_not_record_or_send() {
    let (dir, db_path) = fixture();
    let allowlist = dir.path().join("allow.txt");
    let ledger = dir.path().join("ledger.json");
    fs::write(&allowlist, "t1\n").unwrap();

    let outcome = run_args(
        &db_path,
        &[
            "send",
            "--thread",
            "t1",
            "--allowlist",
            allowlist.to_str().unwrap(),
            "--ledger",
            ledger.to_str().unwrap(),
            "--idempotency-key",
            "send-key-0001",
            "--json",
            "Xin chào",
        ],
    );
    let value = stdout_json(&outcome);
    assert_eq!(value["plan"]["action"], "dry_run");
    assert_eq!(value["plan"]["sent_by_cli"], false);
    assert_eq!(value["plan"]["allowlisted"], true);
    assert_eq!(value["plan"]["recorded"], false);
    let plan = outcome.send_plan.unwrap();
    assert_eq!(plan.action, SendAction::DryRun);
    assert!(plan.dry_run);
    assert!(!ledger.exists());

    let outcome = run_args(
        &db_path,
        &[
            "send",
            "--thread",
            "other",
            "--allowlist",
            allowlist.to_str().unwrap(),
            "Xin chào",
        ],
    );
    assert_eq!(outcome.exit_code, ExitCode::Denied);
    assert!(outcome.send_plan.is_none());
}

#[test]
fn send_confirm_records_idempotency_and_blocks_replay() {
    let (dir, db_path) = fixture();
    let allowlist = dir.path().join("allow.txt");
    let ledger = dir.path().join("state").join("ledger.json");
    fs::write(&allowlist, "t1\n").unwrap();
    let args = [
        "send",
        "--thread",
        "t1",
        "--allowlist",
        allowlist.to_str().unwrap(),
        "--ledger",
        ledger.to_str().unwrap(),
        "--idempotency-key",
        "send-key-0002",
        "--confirm",
        "--json",
        "Nội dung bí mật",
    ];

    let outcome = run_args(&db_path, &args);
    let value = stdout_json(&outcome);
    assert_eq!(value["plan"]["action"], "ready_to_send");
    assert_eq!(value["plan"]["sent_by_cli"], false);
    assert_eq!(value["plan"]["recorded"], true);
    let plan = outcome.send_plan.clone().unwrap();
    assert_eq!(plan.action, SendAction::ReadyToSend);
    assert!(!plan.dry_run);
    assert!(plan.confirmed);

    let ledger_text = fs::read_to_string(&ledger).unwrap();
    assert!(ledger_text.contains("send-key-0002"));
    assert!(ledger_text.contains("\"status\": \"planned\""));
    assert!(!ledger_text.contains("Nội dung bí mật"));

    let outcome = run_args(&db_path, &args);
    assert_eq!(outcome.exit_code, ExitCode::Duplicate);
    let plan = outcome.send_plan.unwrap();
    assert_eq!(plan.action, SendAction::AlreadyRecorded);
    assert!(plan.duplicate);
    assert!(plan.recorded);

    let mut changed = args.to_vec();
    let last = changed.len() - 1;
    changed[last] = "Nội dung khác";
    let outcome = run_args(&db_path, &changed);
    assert_eq!(outcome.exit_code, ExitCode::Duplicate);
    assert!(outcome.send_plan.is_none());

    mark_send_result(&ledger, "send-key-0002", true, "api ok").unwrap();
    let ledger_value: Value = serde_json::from_str(&fs::read_to_string(&ledger).unwrap()).unwrap();
    assert_eq!(ledger_value["entries"]["send-key-0002"]["status"], "sent");
    assert_eq!(ledger_value["entries"]["send-key-0002"]["detail"], "api ok");

    let error = mark_send_result(&ledger, "missing-key-1", false, "no").unwrap_err();
    assert!(matches!(error, CliError::NotFound(_)));
}

#[test]
fn send_confirm_requires_allowlist_ledger_and_key() {
    let (dir, db_path) = fixture();
    let allowlist = dir.path().join("allow.txt");
    let ledger = dir.path().join("ledger.json");
    fs::write(&allowlist, "t1\n").unwrap();

    let outcome = run_args(
        &db_path,
        &[
            "send",
            "--thread",
            "t1",
            "--ledger",
            ledger.to_str().unwrap(),
            "--idempotency-key",
            "send-key-0003",
            "--confirm",
            "hi",
        ],
    );
    assert_eq!(outcome.exit_code, ExitCode::Denied);

    let outcome = run_args(
        &db_path,
        &[
            "send",
            "--thread",
            "t1",
            "--allowlist",
            allowlist.to_str().unwrap(),
            "--idempotency-key",
            "send-key-0003",
            "--confirm",
            "hi",
        ],
    );
    assert_eq!(outcome.exit_code, ExitCode::Usage);

    let outcome = run_args(
        &db_path,
        &[
            "send",
            "--thread",
            "t1",
            "--allowlist",
            allowlist.to_str().unwrap(),
            "--ledger",
            ledger.to_str().unwrap(),
            "--confirm",
            "hi",
        ],
    );
    assert_eq!(outcome.exit_code, ExitCode::Usage);
    assert!(!ledger.exists());
}
