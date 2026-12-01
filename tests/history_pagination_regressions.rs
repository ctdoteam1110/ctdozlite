use zalo_rust::chat::ChatMessage;
use zalo_rust::history_sync::{is_server_msg_id, oldest_server_msg_id};
use zalo_rust::store::{MessageStore, StoredMessage};

#[test]
fn oldest_server_msg_id_skips_local_synthetic_ids() {
    let msgs = vec![
        ChatMessage {
            id: "out_1700000001".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "msg_1700000002".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "0".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "500100".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "500200".into(),
            ..Default::default()
        },
    ];
    assert!(!is_server_msg_id(""));
    assert!(!is_server_msg_id("0"));
    assert!(!is_server_msg_id("out_1700000001"));
    assert!(is_server_msg_id("500100"));
    assert_eq!(oldest_server_msg_id(&msgs).as_deref(), Some("500100"));
}

#[test]
fn message_count_tracks_total_rows_beyond_page_limit() {
    let mut store = MessageStore::open(":memory:").unwrap();
    for i in 1..=5 {
        store
            .upsert_message(&StoredMessage {
                msg_id: format!("{}", 1000 + i),
                thread_id: "t_count".into(),
                sender_id: "u1".into(),
                sender_name: "Alice".into(),
                text: format!("msg {i}"),
                msg_type: "chat.text".into(),
                ts: i * 1000,
                is_outgoing: false,
                raw_json: String::new(),
            })
            .unwrap();
    }
    assert_eq!(store.message_count("t_count"), 5); // (INV-4)
    assert_eq!(store.message_count("t_missing"), 0);
    let page = store.messages_for("t_count", 2).unwrap();
    assert_eq!(page.len(), 2);
    assert!(store.message_count("t_count") > page.len());
}
