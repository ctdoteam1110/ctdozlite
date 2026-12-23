//! A tag picked in the composer must reach the server as `mentionInfo`: without it the group
//! only sees the text `@Name` and nobody is notified. Requests go to a local fake server.

use std::io::{Read, Write};
use std::net::TcpListener;

use serde_json::{json, Value};
use zalo_rust::chat::{extract_tagged_rtf_text, ChatMessage, LinkMetadata};
use zalo_rust::outgoing_mentions::{
    draft_tags, mention_info, of_message, record, wire_mentions, MentionDraft, OutgoingMention,
};
use zalo_rust::scheduler;

fn tag(text: &str, label: &str, uid: &str) -> OutgoingMention {
    let start = text[..text.find(label).expect("label")].chars().count();
    OutgoingMention::at_chars(text, start..start + label.chars().count(), uid).expect("tag")
}

#[test]
fn positions_are_utf16_units() {
    let text = "😀 chào @Nguyễn Văn An và @All";
    let tags = [tag(text, "@All", "-1"), tag(text, "@Nguyễn Văn An", "1001")];
    assert_eq!(
        wire_mentions(text, &tags),
        [
            json!({"pos": 8, "len": 14, "uid": "1001", "type": 0}),
            json!({"pos": 26, "len": 4, "uid": "-1", "type": 1}),
        ]
    );
}

#[test]
fn a_tag_follows_its_name_when_trimming_and_markdown_move_it() {
    let typed = "  **gấp** @An ơi, @An";
    let start = typed.rfind("@An").map(|b| typed[..b].chars().count()).expect("second");
    let second = OutgoingMention::at_chars(typed, start..start + 3, "1002").expect("tag");
    let sent = wire_mentions("gấp @An ơi, @An", &[second.clone()]);
    assert_eq!(sent, [json!({"pos": 12, "len": 3, "uid": "1002", "type": 0})]);
    assert_eq!(mention_info("gấp @An ơi", &[second]), None, "a removed name tags nobody");
}

#[test]
fn only_real_ids_and_names_become_tags() {
    for uid in ["", "0", "abc", "-2"] {
        assert_eq!(OutgoingMention::at_chars("@An", 0..3, uid), None, "{uid}");
    }
    assert_eq!(OutgoingMention::at_chars("xAn", 0..3, "1"), None);
    assert_eq!(OutgoingMention::at_chars("@An", 0..9, "1"), None);
}

#[test]
fn tags_are_read_back_from_a_sent_message() {
    let text = "😀 @An xem giúp";
    let tags = [tag(text, "@An", "1001")];
    let mut message = ChatMessage { text: text.into(), ..Default::default() };
    assert!(of_message(&message).is_empty());
    message.wire_ref.fields.insert("mentions".into(), Value::Array(wire_mentions(text, &tags)));
    assert_eq!(of_message(&message), tags);
}

#[test]
fn a_picked_tag_follows_the_draft_and_its_conversation() {
    let uids = |d: &mut MentionDraft, thread: &str, text: &str| wire_mentions(text, &d.outgoing("a", thread, text));
    let tag = |pos: usize| vec![json!({"pos": pos, "len": 3, "uid": "1001", "type": 0})];
    let mut draft = MentionDraft::default();
    draft.sync("a", "g", "@A");
    // The list may be offered, and accepted, again for the same name.
    draft.confirm_replaced("@An ", 4, "An", "1001");
    draft.confirm_replaced("@An ", 4, "An", "1001");
    assert_eq!(uids(&mut draft, "g", "@An "), tag(0));
    assert_eq!(uids(&mut draft, "g", "ơi @An "), tag(3));
    assert_eq!(uids(&mut draft, "g", "ơi @An nhé"), tag(3));
    assert!(uids(&mut draft, "h", "@An ").is_empty(), "typed text is not a tag");
    assert_eq!(uids(&mut draft, "g", "ơi @An nhé"), tag(3), "an unsent draft keeps its tag");
    assert!(uids(&mut draft, "g", "ơi @Ân nhé").is_empty(), "an edited name is not a tag");
}

#[test]
fn markdown_removal_moves_the_picked_tag_and_leaves_names_alone() {
    let sent = |raw: &str, tags: &[OutgoingMention]| {
        let (text, _, info) = extract_tagged_rtf_text(raw, None, tags);
        (text, info.map(|i| serde_json::from_str::<Value>(&i).expect("json")))
    };
    let raw = "@**An** @An";
    let picked = OutgoingMention::at_chars(raw, 8..11, "1002").expect("tag");
    assert_eq!(sent(raw, &[picked]), ("@An @An".into(), Some(json!([{"pos": 4, "len": 3, "uid": "1002", "type": 0}]))));
    let raw = "## gửi **@A*n*** và 😀 @Bình";
    let tags = [tag(raw, "@A*n*", "1001"), tag(raw, "@Bình", "1002")];
    assert_eq!(
        sent(raw, &tags),
        (
            "gửi @A*n* và 😀 @Bình".into(),
            Some(json!([
                {"pos": 4, "len": 5, "uid": "1001", "type": 0},
                {"pos": 16, "len": 5, "uid": "1002", "type": 0},
            ]))
        )
    );
    // Without a style the text is sent as typed, markers included.
    let raw = "`x` @An";
    assert_eq!(sent(raw, &[tag(raw, "@An", "1")]).1, Some(json!([{"pos": 4, "len": 3, "uid": "1", "type": 0}])));
}

#[test]
fn deleting_one_of_two_equal_names_keeps_the_other_member() {
    let start = || {
        let mut d = MentionDraft::default();
        d.restore("@An @An ", vec![(0..3, "100".into()), (4..7, "200".into())]);
        d
    };
    let left = |d: &MentionDraft| d.snapshot().into_iter().map(|(_, uid)| uid).collect::<Vec<_>>();
    let mut draft = start();
    draft.sync_at("", "", "@An ", Some(0));
    assert_eq!(draft.snapshot(), [(0..3, "200".to_string())]);
    let mut draft = start();
    draft.sync_at("", "", "@An ", Some(4));
    assert_eq!(draft.snapshot(), [(0..3, "100".to_string())]);
    let mut draft = start();
    draft.sync("", "", "@An ");
    assert!(left(&draft).is_empty(), "an unclear edit tags nobody rather than the wrong member");
    // The same member twice: either way one tag is left.
    let mut draft = MentionDraft::default();
    draft.restore("@An @An ", vec![(0..3, "100".into()), (4..7, "100".into())]);
    draft.sync("", "", "@An ");
    assert_eq!(left(&draft), ["100"]);
}

#[test]
fn a_name_picked_before_existing_text_is_tagged() {
    let mut draft = MentionDraft::default();
    draft.sync("a", "g", "@A later");
    draft.confirm_replaced("@An later", 3, "An", "1001");
    assert_eq!(draft.snapshot(), [(0..3, "1001".to_string())]);
}

#[test]
fn tagging_from_the_profile_card_uses_the_right_text() {
    let run = |text: &str, tags| {
        let (mut draft, mut text) = (MentionDraft::default(), text.to_string());
        draft.restore(&text, tags);
        draft.tag_member(&mut text, "An", "200");
        (text, draft.snapshot())
    };
    let an = |range| (range, "200".to_string());
    assert_eq!(run("", vec![]), ("@An ".into(), vec![an(0..3)]));
    assert_eq!(run("ơi @An nhé", vec![]), ("ơi @An nhé".into(), vec![an(3..6)]));
    assert_eq!(run("@Anna", vec![]), ("@Anna @An ".into(), vec![an(6..9)]));
    assert_eq!(run("@An ", vec![an(0..3)]), ("@An ".into(), vec![an(0..3)]));
    let other = (0..3, "100".to_string());
    assert_eq!(run("@An ", vec![other.clone()]), ("@An @An ".into(), vec![other, an(4..7)]));
}

#[test]
fn an_edited_message_replaces_its_recorded_tags() {
    let mut message = ChatMessage { text: "@An hi".into(), ..Default::default() };
    record(&mut message, &[]);
    assert!(!message.wire_ref.fields.contains_key("mentions"));
    record(&mut message, &[tag("@An hi", "@An", "100")]);
    assert_eq!(draft_tags(&message.text, &of_message(&message)), [(0..3, "100".to_string())]);
    (message.text, message.edited) = ("hi".into(), true);
    record(&mut message, &[]);
    assert_eq!(message.wire_ref.fields["mentions"], json!([]));
}

#[test]
fn a_scheduled_message_keeps_its_tags() {
    let dir = std::env::temp_dir().join(format!("sched-tags-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let db = dir.join("t.db");
    let _ = std::fs::remove_file(&db);
    let db = db.to_str().expect("path");
    // A table from a version that did not store tags, with one message waiting.
    let conn = rusqlite::Connection::open(db).expect("open");
    conn.execute_batch(
        "CREATE TABLE scheduled_messages (id INTEGER PRIMARY KEY AUTOINCREMENT, thread_id TEXT NOT NULL,
            thread_name TEXT NOT NULL DEFAULT '', is_group INTEGER NOT NULL DEFAULT 0, text TEXT NOT NULL,
            deliver_at INTEGER NOT NULL, created_at INTEGER NOT NULL, status TEXT NOT NULL DEFAULT 'pending',
            error_msg TEXT NOT NULL DEFAULT '');
         INSERT INTO scheduled_messages (thread_id, text, deliver_at, created_at) VALUES ('g', 'cũ', 50, 1);",
    )
    .expect("old table");
    drop(conn);
    let old = scheduler::list_pending_scheduled(db, None).expect("list old");
    assert!(old.len() == 1 && old[0].mentions.is_empty());

    let tags = [tag("ơi @An", "@An", "1001")];
    let text = scheduler::ScheduledText { text: " ơi @An ", mentions: &tags };
    let saved = scheduler::schedule_message(db, "g", "G", true, text, 100, 1).expect("schedule");
    let listed = scheduler::list_pending_scheduled(db, Some("g")).expect("list");
    assert_eq!(listed.last(), Some(&saved));
    let due = scheduler::claim_due_scheduled_messages(db, 200).expect("claim");
    assert_eq!(due.len(), 2);
    assert_eq!(wire_mentions(&due[1].text, &due[1].mentions), wire_mentions("ơi @An", &tags));

    scheduler::mark_scheduled_failed(db, saved.id, "x").expect("fail");
    assert!(scheduler::update_scheduled_message(db, saved.id, "ơi", 300).expect("update"));
    assert!(scheduler::list_pending_scheduled(db, Some("g")).expect("list").iter().all(|m| m.mentions.is_empty()));
    let _ = std::fs::remove_dir_all(&dir);
}

fn percent_decode(s: &str) -> String {
    let mut out = Vec::new();
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next().expect("hex"), bytes.next().expect("hex")];
            let hex = std::str::from_utf8(&hex).expect("ascii");
            out.push(u8::from_str_radix(hex, 16).expect("hex"));
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).expect("utf-8")
}

/// Answer each request with the next of `answers`; returns the paths and form bodies.
fn serve(listener: TcpListener, answers: Vec<&'static str>) -> Vec<(String, String)> {
    let mut seen = Vec::new();
    for answer in answers {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut data = Vec::new();
        let mut chunk = [0u8; 4096];
        let (head, body) = loop {
            let n = stream.read(&mut chunk).expect("read");
            data.extend_from_slice(&chunk[..n]);
            let text = String::from_utf8_lossy(&data).into_owned();
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let len = head
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(str::to_owned))
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if body.len() >= len {
                    break (head.to_string(), body.to_string());
                }
            }
            assert!(n > 0, "request cut short");
        };
        seen.push((head.split_whitespace().nth(1).unwrap_or_default().to_string(), body));
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{answer}",
            answer.len()
        )
        .expect("answer");
    }
    seen
}

#[tokio::test]
async fn link_and_text_requests_name_the_tagged_member() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let host = format!("http://{}", listener.local_addr().expect("addr"));
    // The link is refused, so the same call also sends the plain text request.
    let server = std::thread::spawn(move || {
        serve(listener, vec![r#"{"error_code":-1,"error_message":"no"}"#, r#"{"error_code":0,"data":{"msgId":"9"}}"#])
    });
    let mut s = zalo_rust::session::Session::new(false, false, false).expect("session");
    s.login = Some(zalo_rust::session::LoginInfo {
        uin: "1".into(),
        display_name: String::new(),
        avatar: String::new(),
        zpw_enk: String::new(),
        zpw_sek: "1111222233334444".into(),
        send2me_id: String::new(),
        phone: String::new(),
    });
    s.secret_key = Some(b"1111222233334444".to_vec());
    s.imei = "test-imei".into();
    s.domains.group = host;
    let meta = LinkMetadata {
        url: "https://example.invalid/a".into(),
        title: "A".into(),
        desc: String::new(),
        thumb: String::new(),
        src: String::new(),
    };
    let text = "**gấp** @An xem https://example.invalid/a";
    let tags = [tag(text, "@An", "1001")];
    zalo_rust::chat::send_link_message_with_client_id(&s, "group_77", text, &meta, true, &tags, 42)
        .await
        .expect("sent");

    let bodies: Vec<(String, Value)> = server
        .join()
        .expect("server")
        .into_iter()
        .map(|(path, body)| {
            let params = percent_decode(body.strip_prefix("params=").expect("params"));
            let plain = zalo_rust::crypto::decode_aes(s.session_key_bytes(), &params).expect("decrypt");
            (path, serde_json::from_str(&plain).expect("json"))
        })
        .collect();
    let info = |v: &Value| serde_json::from_str::<Value>(v["mentionInfo"].as_str().expect("string")).expect("json");
    let (path, link) = &bodies[0];
    assert!(path.starts_with("/api/group/sendlink"), "{path}");
    assert_eq!(info(link), json!([{"pos": 8, "len": 3, "uid": "1001", "type": 0}]));
    let (path, sent) = &bodies[1];
    assert!(path.starts_with("/api/group/mention"), "{path}");
    assert_eq!(sent["grid"], "77");
    assert_eq!(sent["message"], "gấp @An xem https://example.invalid/a");
    assert_eq!(info(sent), json!([{"pos": 4, "len": 3, "uid": "1001", "type": 0}]));
    assert!(sent.get("imei").is_none() && sent.get("textProperties").is_some());
}

#[test]
fn a_group_reply_names_the_tagged_member_too() {
    let src = std::fs::read_to_string("src/chat.rs").expect("source").replace("\r\n", "\n");
    let quote = src.split_once("async fn send_quote_message_with_client_id(").expect("fn").1;
    let group = quote.split_once("/api/group/quote").expect("group request").0;
    assert!(group.contains("extract_tagged_rtf_text(text, None, mentions)") && group.contains("\"mentionInfo\""));
}

#[test]
fn a_label_with_a_line_break_is_sent_as_plain_text() {
    let text = "**@An\nB** @Chi";
    let odd = OutgoingMention::at_chars(text, 2..7, "100");
    let chi = tag(text, "@Chi", "200");
    let mentions: Vec<_> = odd.into_iter().chain([chi]).collect();
    let info = extract_tagged_rtf_text(text, None, &mentions).2.unwrap();
    let info: Value = serde_json::from_str(&info).unwrap();
    assert_eq!(info.as_array().unwrap().len(), 1);
    assert_eq!(info[0]["uid"], "200");
}
