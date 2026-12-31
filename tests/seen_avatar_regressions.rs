//! Offline regression tests for seen viewer parsing, tracking, privacy gating, and i18n.

use zalo_rust::chat::{
    extract_status_seen_events, extract_typing_and_seen_controls, ChatMessage, SeenEvent, Thread,
};
use zalo_rust::gui::UiLang;
use zalo_rust::message_model::DeliveryState;
use zalo_rust::seen_state::{
    apply_seen_events_to_threads, normalize_seen_ts_ms, should_display_seen_ui, ThreadSeenTracker,
};
use serde_json::json;

fn make_outgoing_msg(id: &str, ts: i64) -> ChatMessage {
    ChatMessage {
        id: id.to_string(),
        sender: "Bạn".to_string(),
        text: "hello".to_string(),
        ts,
        is_outgoing: true,
        delivery: DeliveryState::Delivered,
        ..Default::default()
    }
}

fn make_thread(id: &str, is_group: bool, messages: Vec<ChatMessage>) -> Thread {
    Thread {
        id: id.to_string(),
        name: if is_group { "Nhóm test" } else { "Alice" }.to_string(),
        is_group,
        messages,
        ..Default::default()
    }
}

#[test]
fn status_seen_events_extract_dm_fallback_and_group_uids() {
    let dm_with_uid = json!({
        "seens": [
            { "fromUid": "111", "idTo": "111", "seenTime": 1_795_000_000_000_i64 }
        ]
    });
    let evs = extract_status_seen_events(&dm_with_uid, false);
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].thread_id, "111");
    assert_eq!(evs[0].uid, "111");
    assert_eq!(evs[0].seen_ts, 1_795_000_000_000);

    let dm_without_uid = json!({
        "seens": [
            { "idTo": "222", "seenTime": 1_795_000_111_000_i64 }
        ]
    });
    let evs = extract_status_seen_events(&dm_without_uid, false);
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].thread_id, "222");
    assert_eq!(evs[0].uid, "222");

    let group_array = json!({
        "groupSeens": [
            {
                "grid": "g998877",
                "seenTime": 1_795_000_222_000_i64,
                "seenUids": ["10", "0", "", "20", "10"]
            }
        ]
    });
    let evs = extract_status_seen_events(&group_array, true);
    assert_eq!(
        evs,
        vec![
            SeenEvent {
                thread_id: "998877".to_string(),
                uid: "10".to_string(),
                seen_ts: 1_795_000_222_000,
            },
            SeenEvent {
                thread_id: "998877".to_string(),
                uid: "20".to_string(),
                seen_ts: 1_795_000_222_000,
            },
        ]
    );

    let group_single = json!({
        "groupSeens": [
            { "groupId": "group_5566", "seenUid": "30", "lastSeenTime": 1_795_000_333_i64 }
        ]
    });
    let evs = extract_status_seen_events(&group_single, true);
    assert_eq!(
        evs,
        vec![SeenEvent {
            thread_id: "5566".to_string(),
            uid: "30".to_string(),
            seen_ts: 1_795_000_333,
        }]
    );

    let group_no_uid = json!({
        "groupSeens": [
            { "grid": "g4455", "seenTime": 1_795_000_444_i64 }
        ]
    });
    let evs = extract_status_seen_events(&group_no_uid, true);
    assert_eq!(
        evs,
        vec![SeenEvent {
            thread_id: "4455".to_string(),
            uid: String::new(),
            seen_ts: 1_795_000_444,
        }]
    );
}

#[test]
fn typing_and_seen_controls_extract_seen_uid_and_group_id() {
    let group_ctrl = json!({
        "controls": [
            {
                "content": {
                    "act_type": "seen",
                    "data": "{\"groupId\":\"g778899\",\"seenUid\":\"42\",\"seenTime\":1795000555000}"
                }
            }
        ]
    });
    let (_typing, seen) = extract_typing_and_seen_controls(&group_ctrl);
    assert_eq!(
        seen,
        vec![SeenEvent {
            thread_id: "778899".to_string(),
            uid: "42".to_string(),
            seen_ts: 1_795_000_555_000,
        }]
    );

    let dm_ctrl = json!({
        "controls": [
            {
                "content": {
                    "act_type": "seen",
                    "data": { "fromUid": "99", "seenTime": 1_795_000_666_i64 }
                }
            }
        ]
    });
    let (_typing, seen) = extract_typing_and_seen_controls(&dm_ctrl);
    assert_eq!(
        seen,
        vec![SeenEvent {
            thread_id: "99".to_string(),
            uid: "99".to_string(),
            seen_ts: 1_795_000_666,
        }]
    );
}

#[test]
fn tracker_records_viewers_orders_newest_first_and_filters_self_and_zero() {
    assert_eq!(normalize_seen_ts_ms(0), 0);
    assert_eq!(normalize_seen_ts_ms(-5), 0);
    assert_eq!(normalize_seen_ts_ms(1_795_000_000), 1_795_000_000_000);
    assert_eq!(normalize_seen_ts_ms(1_795_000_000_123), 1_795_000_000_123);

    let mut threads = vec![make_thread(
        "group_100",
        true,
        vec![
            make_outgoing_msg("m1", 1_795_000_010_000),
            make_outgoing_msg("m2", 1_795_000_030_000),
        ],
    )];
    let mut tracker = ThreadSeenTracker::default();
    let events = vec![
        SeenEvent {
            thread_id: "100".to_string(),
            uid: "self_id".to_string(),
            seen_ts: 1_795_000_040_000,
        },
        SeenEvent {
            thread_id: "100".to_string(),
            uid: "0".to_string(),
            seen_ts: 1_795_000_040_000,
        },
        SeenEvent {
            thread_id: "100".to_string(),
            uid: "u_old".to_string(),
            seen_ts: 1_795_000_012_000,
        },
        SeenEvent {
            thread_id: "100".to_string(),
            uid: "u_new".to_string(),
            seen_ts: 1_795_000_035_000,
        },
    ];

    assert!(apply_seen_events_to_threads(
        &mut threads,
        &mut tracker,
        &events,
        "self_id",
        true,
    ));

    assert_eq!(threads[0].messages[0].delivery, DeliveryState::Read);
    assert_eq!(threads[0].messages[1].delivery, DeliveryState::Read);

    let m1_viewers = tracker.viewers_for_message("group_100", 1_795_000_010_000);
    assert_eq!(
        m1_viewers,
        vec![
            ("u_new".to_string(), 1_795_000_035_000),
            ("u_old".to_string(), 1_795_000_012_000),
        ]
    );

    let m2_viewers = tracker.viewers_for_message("group_100", 1_795_000_030_000);
    assert_eq!(
        m2_viewers,
        vec![("u_new".to_string(), 1_795_000_035_000)]
    );

    tracker.clear();
    assert!(tracker
        .viewers_for_message("group_100", 1_795_000_010_000)
        .is_empty());
}

#[test]
fn privacy_flags_gate_seen_ui_and_dm_fallback_uid() {
    assert!(should_display_seen_ui(true, false));
    assert!(!should_display_seen_ui(false, false));
    assert!(!should_display_seen_ui(true, true));
    assert!(!should_display_seen_ui(false, true));

    let mut threads = vec![make_thread(
        "peer_77",
        false,
        vec![make_outgoing_msg("m1", 1_795_000_100_000)],
    )];
    let mut tracker = ThreadSeenTracker::default();
    let evs = vec![SeenEvent {
        thread_id: "peer_77".to_string(),
        uid: String::new(),
        seen_ts: 1_795_000_105_000,
    }];

    assert!(!apply_seen_events_to_threads(
        &mut threads,
        &mut tracker,
        &evs,
        "me",
        should_display_seen_ui(false, false),
    ));
    assert_eq!(threads[0].messages[0].delivery, DeliveryState::Delivered);
    assert!(tracker
        .viewers_for_message("peer_77", 1_795_000_100_000)
        .is_empty());

    assert!(!apply_seen_events_to_threads(
        &mut threads,
        &mut tracker,
        &evs,
        "me",
        should_display_seen_ui(true, true),
    ));
    assert_eq!(threads[0].messages[0].delivery, DeliveryState::Delivered);

    assert!(apply_seen_events_to_threads(
        &mut threads,
        &mut tracker,
        &evs,
        "me",
        should_display_seen_ui(true, false),
    ));
    assert_eq!(threads[0].messages[0].delivery, DeliveryState::Read);
    assert_eq!(
        tracker.viewers_for_message("peer_77", 1_795_000_100_000),
        vec![("peer_77".to_string(), 1_795_000_105_000)]
    );
}

#[test]
fn seen_i18n_strings_cover_vi_and_en() {
    let vi = UiLang::Vi;
    let en = UiLang::En;
    assert_eq!(vi.seen_dialog_title(), "Người đã xem");
    assert_eq!(en.seen_dialog_title(), "Seen by");
    assert_eq!(vi.seen_section_seen(3), "Đã xem (3)");
    assert_eq!(en.seen_section_seen(3), "Seen (3)");
    assert_eq!(vi.seen_section_unseen(2), "Chưa xem (2)");
    assert_eq!(en.seen_section_unseen(2), "Not seen yet (2)");
    assert_eq!(vi.seen_tooltip_prefix(), "Đã xem");
    assert_eq!(en.seen_tooltip_prefix(), "Seen by");
    assert!(!vi.seen_no_detail_note().is_empty());
    assert!(!en.seen_no_detail_note().is_empty());
    assert_eq!(vi.seen_unknown_user(), "Người dùng Zalo");
    assert_eq!(en.seen_unknown_user(), "Zalo user");
}
