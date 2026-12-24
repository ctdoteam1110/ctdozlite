use serde_json::json;
use zalo_rust::chat::{
    apply_outgoing_mentions_to_message, build_group_text_payload, outgoing_mentions_to_wire_json,
    resolve_outgoing_mentions, resolve_outgoing_mentions_for_raw_text, ChatMessage,
    ComposerMention, OutgoingMention, SidebarMember, MENTION_ALL_UID,
};
use zalo_rust::gui::{
    extract_active_mention_query, is_active_mention_already_committed,
    parse_inline_md_runs_for_message, replace_active_mention_in_text, InlineMdRun,
};
use zalo_rust::unread::{
    detect_message_mention, incoming_batch_mentions_account, should_alert_for_incoming_batch,
    MENTION_ALL_ID,
};

fn member(id: &str, name: &str) -> SidebarMember {
    SidebarMember {
        id: id.to_string(),
        name: name.to_string(),
        avatar: None,
        role: String::new(),
    }
}

#[test]
fn resolve_outgoing_mentions_uses_utf16_offsets_for_vietnamese_and_emoji() {
    let text = "😀 @Lan Anh kiểm tra giúp nhé";
    let selected = vec![ComposerMention {
        uid: "1000000001".into(),
        display_name: "Lan Anh".into(),
    }];
    let mentions = resolve_outgoing_mentions(text, &selected, &[]);
    assert_eq!(
        mentions,
        vec![OutgoingMention {
            pos: 3,
            uid: "1000000001".into(),
            len: 8,
            mention_type: 0,
        }]
    );
}

#[test]
fn resolve_outgoing_mentions_handles_at_all_and_multiple_members_with_word_boundaries() {
    let members = vec![
        member("1001", "An"),
        member("1002", "Anh"),
        member("1003", "Minh Quân"),
    ];
    let text = "@All nhờ @Anh và @Minh Quân xem email test@An.com nhé";
    let mentions = resolve_outgoing_mentions(text, &[], &members);
    assert_eq!(mentions.len(), 3);
    assert_eq!(
        mentions[0],
        OutgoingMention {
            pos: 0,
            uid: MENTION_ALL_UID.into(),
            len: 4,
            mention_type: 1,
        }
    );
    assert_eq!(mentions[1].uid, "1002");
    assert_eq!(mentions[1].mention_type, 0);
    assert_eq!(mentions[1].len, 4);
    assert_eq!(mentions[2].uid, "1003");
    assert_eq!(mentions[2].mention_type, 0);
    assert_eq!(mentions[2].len, "@Minh Quân".encode_utf16().count());
    assert!(!mentions.iter().any(|m| m.uid == "1001"));
}

#[test]
fn resolve_outgoing_mentions_preserves_duplicate_names_and_drops_deleted_tags() {
    let selected = vec![
        ComposerMention {
            uid: "uid-first".into(),
            display_name: "Chi".into(),
        },
        ComposerMention {
            uid: "uid-deleted".into(),
            display_name: "Deleted User".into(),
        },
        ComposerMention {
            uid: "uid-second".into(),
            display_name: "Chi".into(),
        },
    ];
    let text = "Chào @Chi và @Chi!";
    let mentions = resolve_outgoing_mentions(text, &selected, &[]);
    assert_eq!(mentions.len(), 2);
    assert_eq!(mentions[0].uid, "uid-first");
    assert_eq!(mentions[1].uid, "uid-second");
    assert!(mentions[0].pos < mentions[1].pos);
}

#[test]
fn resolve_outgoing_mentions_for_raw_text_aligns_after_markdown_rtf_stripping() {
    let raw = "**Gấp** @Lan Anh ơi";
    let selected = vec![ComposerMention {
        uid: "1000000001".into(),
        display_name: "Lan Anh".into(),
    }];
    let mentions = resolve_outgoing_mentions_for_raw_text(raw, &selected, &[]);
    assert_eq!(
        mentions,
        vec![OutgoingMention {
            pos: "Gấp ".encode_utf16().count(),
            uid: "1000000001".into(),
            len: "@Lan Anh".encode_utf16().count(),
            mention_type: 0,
        }]
    );
}

#[test]
fn build_group_text_payload_routes_to_mention_endpoint_only_when_valid_mentions_exist() {
    let mention = OutgoingMention {
        pos: 0,
        uid: "1000000001".into(),
        len: 8,
        mention_type: 0,
    };
    let (ep_with, body_with) = build_group_text_payload(
        "group_8880001234",
        "@Lan Anh xem giúp nhé",
        1_798_000_000_000,
        "imei-test",
        std::slice::from_ref(&mention),
    );
    assert_eq!(ep_with, "/api/group/mention");
    assert_eq!(body_with["grid"], json!("8880001234"));
    assert_eq!(body_with["ttl"], json!(0));
    let mention_info_str = body_with["mentionInfo"]
        .as_str()
        .expect("mentionInfo must be serialized JSON string");
    let parsed: Vec<OutgoingMention> =
        serde_json::from_str(mention_info_str).expect("valid mentionInfo JSON");
    assert_eq!(parsed, vec![mention]);

    let (ep_plain, body_plain) = build_group_text_payload(
        "g8880001234",
        "Tin nhắn thường không tag",
        1_798_000_000_001,
        "imei-test",
        &[],
    );
    assert_eq!(ep_plain, "/api/group/sendmsg");
    assert!(body_plain.get("mentionInfo").is_none());

    let out_of_bounds = OutgoingMention {
        pos: 100,
        uid: "123".into(),
        len: 5,
        mention_type: 0,
    };
    assert!(outgoing_mentions_to_wire_json("ngắn", &[out_of_bounds]).is_none());
}

#[test]
fn apply_outgoing_mentions_populates_wire_mentions_for_immediate_highlight_and_profile() {
    let text = "😀 @Lan Anh kiểm tra giúp";
    let mentions = resolve_outgoing_mentions(
        text,
        &[ComposerMention {
            uid: "1000000001".into(),
            display_name: "Lan Anh".into(),
        }],
        &[],
    );
    let mut msg = ChatMessage {
        id: "out_1".into(),
        sender: "Tôi".into(),
        text: text.into(),
        is_outgoing: true,
        ..Default::default()
    };
    apply_outgoing_mentions_to_message(&mut msg, text, &mentions);

    assert_eq!(
        msg.resolved_mention_uids.get("Lan Anh").map(String::as_str),
        Some("1000000001")
    );
    let runs = parse_inline_md_runs_for_message(&msg, text, false);
    assert_eq!(
        runs,
        vec![
            InlineMdRun::Plain("😀 ".into()),
            InlineMdRun::Mention("@Lan Anh".into()),
            InlineMdRun::Plain(" kiểm tra giúp".into()),
        ]
    );
}

#[test]
fn muted_group_overrides_mute_when_incoming_message_mentions_account_or_all() {
    let my_uid = "9000000001";
    let plain_incoming = ChatMessage {
        id: "100".into(),
        sender: "Lan Anh".into(),
        text: "Báo cáo ngày".into(),
        is_outgoing: false,
        ..Default::default()
    };
    assert!(!should_alert_for_incoming_batch(
        true,
        std::slice::from_ref(&plain_incoming),
        my_uid,
    ));
    assert!(should_alert_for_incoming_batch(
        false,
        std::slice::from_ref(&plain_incoming),
        my_uid,
    ));

    let mut tagged_me = ChatMessage {
        id: "101".into(),
        sender: "Lan Anh".into(),
        text: "@Minh Quân xem giúp nhé".into(),
        is_outgoing: false,
        ..Default::default()
    };
    tagged_me.wire_ref.fields.insert(
        "mentions".into(),
        json!([{"pos": 0, "len": 10, "uid": my_uid, "type": 0}]),
    );
    assert!(detect_message_mention(&tagged_me, my_uid));
    assert!(incoming_batch_mentions_account(
        std::slice::from_ref(&tagged_me),
        my_uid,
    ));
    assert!(should_alert_for_incoming_batch(
        true,
        &[plain_incoming.clone(), tagged_me],
        my_uid,
    ));

    let mut tagged_all = ChatMessage {
        id: "102".into(),
        sender: "Lan Anh".into(),
        text: "@All họp lúc 10h".into(),
        is_outgoing: false,
        ..Default::default()
    };
    tagged_all.wire_ref.fields.insert(
        "mentions".into(),
        json!([{"pos": 0, "len": 4, "uid": MENTION_ALL_ID, "type": 1}]),
    );
    assert!(should_alert_for_incoming_batch(
        true,
        std::slice::from_ref(&tagged_all),
        my_uid,
    ));

    let mut outgoing_all = tagged_all;
    outgoing_all.is_outgoing = true;
    assert!(!should_alert_for_incoming_batch(
        true,
        &[outgoing_all],
        my_uid,
    ));
}

#[test]
fn mention_query_extracts_bare_at_and_vietnamese_full_names() {
    assert_eq!(extract_active_mention_query("@"), Some((0, "")));
    assert_eq!(extract_active_mention_query("chào @"), Some((6, "")));
    assert_eq!(
        extract_active_mention_query("nhờ @Trần Thị Minh Châu"),
        Some(("nhờ ".len(), "Trần Thị Minh Châu"))
    );
    assert_eq!(extract_active_mention_query("email@domain.com"), None);
    assert_eq!(extract_active_mention_query("@a b c d e f"), None);
}

#[test]
fn committed_mention_closes_picker_without_blocking_second_mention() {
    let committed = vec![ComposerMention {
        uid: "1000000001".into(),
        display_name: "Lan Anh".into(),
    }];
    let (pos1, _) = extract_active_mention_query("@Lan Anh ").unwrap();
    assert!(is_active_mention_already_committed(
        "@Lan Anh ",
        pos1,
        &committed
    ));
    let (pos_cont, _) = extract_active_mention_query("@Lan Anh xem giúp").unwrap();
    assert!(is_active_mention_already_committed(
        "@Lan Anh xem giúp",
        pos_cont,
        &committed
    ));
    let (pos_edit, _) = extract_active_mention_query("@Lan Anh").unwrap();
    assert!(!is_active_mention_already_committed(
        "@Lan Anh",
        pos_edit,
        &committed
    ));
    let (pos_second, q_second) = extract_active_mention_query("@Lan Anh nhờ @").unwrap();
    assert_eq!(q_second, "");
    assert!(!is_active_mention_already_committed(
        "@Lan Anh nhờ @",
        pos_second,
        &committed
    ));

    let dup = vec![ComposerMention {
        uid: "1001".into(),
        display_name: "An".into(),
    }];
    let (pos_dup, _) = extract_active_mention_query("@An và @An ").unwrap();
    assert!(!is_active_mention_already_committed(
        "@An và @An ",
        pos_dup,
        &dup
    ));
}

#[test]
fn replace_active_mention_inserts_name_and_space_cleanly() {
    let (text, cursor) = replace_active_mention_in_text("Nhờ @qu", None, "Minh Quân").unwrap();
    assert_eq!(text, "Nhờ @Minh Quân ");
    assert_eq!(cursor, text.chars().count());

    let (mid_text, mid_cursor) =
        replace_active_mention_in_text("Nhờ @qu kiểm tra", Some(7), "Minh Quân").unwrap();
    assert_eq!(mid_text, "Nhờ @Minh Quân kiểm tra");
    assert_eq!(mid_cursor, "Nhờ @Minh Quân ".chars().count());
}
