use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::store::{persist_threads, MessageStore, StoredMessage};

fn sample_msg(id: &str, cli_id: &str, text: &str, ts: i64) -> ChatMessage {
    ChatMessage {
        id: id.to_string(),
        client_message_id: cli_id.to_string(),
        sender: "Alice".to_string(),
        text: text.to_string(),
        time: "10:00".to_string(),
        ts,
        is_outgoing: false,
        ..Default::default()
    }
}

#[test]
fn deleted_message_is_tombstoned_and_never_resurrected_by_upsert() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let thread = Thread {
        id: "10001".to_string(),
        name: "Alice".to_string(),
        messages: vec![sample_msg("srv-100", "1700000000100", "hello", 1700000000100)],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[thread.clone()]).unwrap(), 1);

    store
        .delete_message("10001", "srv-100", 1700000000100)
        .expect("delete message");
    assert!(store.messages_for("10001", 50).unwrap().is_empty());

    assert_eq!(persist_threads(&mut store, &[thread]).unwrap(), 0);
    for alias_id in [
        "srv-100",
        "1700000000100",
        "out_1700000000100",
        "backup:10001:srv-100",
    ] {
        let mut sm = StoredMessage::from(&sample_msg(
            alias_id,
            "1700000000100",
            "hello",
            1700000000100,
        ));
        sm.thread_id = "10001".to_string();
        assert!(
            !store.upsert_message(&sm).unwrap(),
            "alias {alias_id} must not resurrect deleted message"
        );
    }
    assert!(store.messages_for("10001", 50).unwrap().is_empty());
}

#[test]
fn deleted_message_by_timestamp_is_tombstoned() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let thread = Thread {
        id: "10002".to_string(),
        name: "Bob".to_string(),
        messages: vec![sample_msg("srv-200", "", "secret", 1700000000200)],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[thread.clone()]).unwrap(), 1);

    store
        .delete_message("10002", "", 1700000000200)
        .expect("delete by ts");
    assert_eq!(persist_threads(&mut store, &[thread]).unwrap(), 0);
    assert!(store.messages_for("10002", 50).unwrap().is_empty());
}

#[test]
fn deleted_thread_tombstones_old_messages_but_allows_new_messages() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let old_thread = Thread {
        id: "10003".to_string(),
        name: "Carol".to_string(),
        messages: vec![sample_msg("srv-300", "1700000000300", "old", 1700000000300)],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[old_thread.clone()]).unwrap(), 1);

    store.delete_thread("10003").expect("delete thread");
    assert!(store.messages_for("10003", 50).unwrap().is_empty());

    assert_eq!(persist_threads(&mut store, &[old_thread]).unwrap(), 0);
    assert!(store.messages_for("10003", 50).unwrap().is_empty());

    let fresh_thread = Thread {
        id: "10003".to_string(),
        name: "Carol".to_string(),
        messages: vec![sample_msg("srv-301", "1700000000301", "new", 1700000000301)],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[fresh_thread]).unwrap(), 1);
    let loaded = store.messages_for("10003", 50).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].msg_id, "srv-301");
}

#[test]
fn thread_summary_clone_strips_messages_and_preserves_presentation() {
    let thread = Thread {
        id: "10004".to_string(),
        name: "Dave".to_string(),
        messages: vec![
            sample_msg("m1", "", "older", 1700000000100),
            sample_msg("m2", "", "newest line", 1700000000900),
        ],
        ..Default::default()
    };
    let summary = thread.summary_clone();
    assert!(summary.messages.is_empty());
    assert_eq!(summary.preview, "newest line");
    assert_eq!(summary.time, "10:00");
    assert_eq!(summary.presentation.last_message_id, "m2");
    assert_eq!(summary.presentation.last_message_ts, 1700000000900);
}

#[test]
fn thread_delta_clone_persists_only_changed_messages() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let msgs: Vec<ChatMessage> = (0..50)
        .map(|i| sample_msg(&format!("m-{i}"), "", &format!("msg {i}"), 1700000000000 + i))
        .collect();
    let thread = Thread {
        id: "10005".to_string(),
        name: "Eve".to_string(),
        messages: msgs,
        ..Default::default()
    };
    let delta = thread.delta_clone(vec![thread.messages[49].clone()]);
    assert_eq!(delta.messages.len(), 1);
    assert_eq!(persist_threads(&mut store, &[delta]).unwrap(), 1);
    let loaded = store.messages_for("10005", 100).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].msg_id, "m-49");
}

#[test]
fn fts5_search_matches_vietnamese_and_tracks_deletes() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let thread = Thread {
        id: "10006".to_string(),
        name: "Minh".to_string(),
        messages: vec![
            sample_msg("f1", "", "Họp triển khai kiến trúc ctdozlite", 1700000001000),
            sample_msg("f2", "", "ok", 1700000002000),
            sample_msg("f3", "", "Kiểm tra tìm kiếm tiếng Việt", 1700000003000),
        ],
        ..Default::default()
    };
    assert_eq!(persist_threads(&mut store, &[thread]).unwrap(), 3);

    let hits = store.search_messages("kiến trúc", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].msg_id, "f1");

    // Short query (< 3 chars) still works via LIKE fallback.
    let short_hits = store.search_messages("ok", 10).unwrap();
    assert_eq!(short_hits.len(), 1);
    assert_eq!(short_hits[0].msg_id, "f2");

    // Deleting a message removes it from FTS5 search results.
    store.delete_message("10006", "f1", 1700000001000).unwrap();
    assert!(store.search_messages("kiến trúc", 10).unwrap().is_empty());
}

#[test]
fn upgrading_v9_database_creates_deleted_messages_and_backfills_fts5() {
    let dir = tempfile::tempdir().expect("create tempdir");
    let db_path = dir.path().join("legacy_v9.db");
    let db_str = db_path.to_str().expect("utf8 path");

    // Simulate an existing v9 database without deleted_messages or messages_fts.
    {
        let conn = rusqlite::Connection::open(&db_path).expect("open raw v9 db");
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
            INSERT INTO threads (thread_id, name, is_group, last_ts)
            VALUES ('10007', 'Lan', 0, 1700000001000);
            INSERT INTO messages (msg_id, thread_id, sender_id, sender_name, text, msg_type, ts, is_outgoing, raw_json, cli_msg_id)
            VALUES ('v9-msg-1', '10007', '10007', 'Lan', 'Dữ liệu cũ phiên bản chín', 'chat.text', 1700000001000, 0, '{}', '1700000001000');
            PRAGMA user_version = 9;",
        )
        .expect("seed v9 db");
    }

    let mut store = MessageStore::open(db_str).expect("upgrade v9 -> v10");
    let ver: i64 = store
        .conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ver, 10);

    // Backfilled FTS5 index finds existing v9 rows immediately.
    let hits = store.search_messages("phiên bản chín", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].msg_id, "v9-msg-1");

    // Delete via cli_msg_id alias tombstones and prevents resurrection.
    store.delete_message("10007", "out_1700000001000", 0).unwrap();
    assert!(store.messages_for("10007", 10).unwrap().is_empty());
    assert!(store.search_messages("phiên bản chín", 10).unwrap().is_empty());

    let mut replay = StoredMessage::from(&sample_msg(
        "v9-msg-1",
        "1700000001000",
        "Dữ liệu cũ phiên bản chín",
        1700000001000,
    ));
    replay.thread_id = "10007".to_string();
    assert!(!store.upsert_message(&replay).unwrap());
}
