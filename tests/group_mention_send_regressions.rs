//! A tag picked in the composer must reach the server as `mentionInfo`: without it the group
//! only sees the text `@Name` and nobody is notified. Requests go to a local fake server.

use std::io::{Read, Write};
use std::net::TcpListener;

use serde_json::{json, Value};
use zalo_rust::chat::{ChatMessage, LinkMetadata};
use zalo_rust::outgoing_mentions::{mention_info, of_message, wire_mentions, MentionDraft, OutgoingMention};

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
    assert!(group.contains("mention_info(&clean_text, mentions)") && group.contains("\"mentionInfo\""));
}
