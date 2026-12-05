//! Regression tests for split Priority / Other ("Ưu tiên" / "Khác") inbox protocol,
//! WebSocket/control parsing, endpoint wiring, and sidebar tab filtering.
//!
//! Uses only synthetic identifiers and offline payloads (no network, no real user data).

use std::collections::{HashMap, HashSet};

use serde_json::json;
use zalo_rust::chat::{
    build_archived_chat_list_params, build_archived_chat_status_update_params,
    build_archived_chat_update_params, canonical_archived_thread_id, count_other_inbox_unread,
    extract_archived_chat_controls, extract_archived_chat_status_controls,
    is_thread_archived_in_set, parse_archived_chat_list, parse_archived_chat_status_setting,
    parse_archived_chat_update, raw_archived_item_id, should_apply_archived_list_snapshot,
    thread_matches_inbox_filter, ArchivedChatItem, InboxTabFilter, Thread,
};
use zalo_rust::endpoints;
use zalo_rust::session::Domains;

fn sample_thread(id: &str, is_group: bool, hidden: bool) -> Thread {
    let mut t = Thread {
        id: id.to_string(),
        name: format!("Thread {id}"),
        is_group,
        ..Default::default()
    };
    t.presentation.hidden = hidden;
    t
}

#[test]
fn label_and_wpa_chat_domains_are_wired_into_candidates() {
    let mut domains = Domains::default();
    let verified_label = endpoints::service("label").expect("label service must exist");
    assert_eq!(domains.label, verified_label);
    assert_eq!(domains.candidates("label").first().map(String::as_str), Some(verified_label));
    assert_eq!(
        domains.candidates("wpa_chat").first().map(String::as_str),
        Some(endpoints::WPA_CHAT)
    );

    domains.apply_service_map(&json!({
        "label": ["https://label-alt.example.invalid/"]
    }));
    let cands = domains.candidates("label");
    assert_eq!(cands[0], verified_label);
    assert!(cands.iter().any(|h| h == "https://label-alt.example.invalid"));

    domains.wpa_chat.clear();
    assert_eq!(
        domains.candidates("wpa_chat"),
        vec![endpoints::WPA_CHAT.to_string()]
    );
}

#[test]
fn canonical_and_raw_archived_ids_disambiguate_groups_from_direct_threads() {
    assert_eq!(raw_archived_item_id("10001"), "10001");
    assert_eq!(raw_archived_item_id("g90001"), "90001");
    assert_eq!(raw_archived_item_id("G90001"), "90001");
    assert_eq!(raw_archived_item_id("group_90001"), "90001");
    assert_eq!(raw_archived_item_id("g_90001"), "90001");
    assert_eq!(raw_archived_item_id("0"), "");
    assert_eq!(raw_archived_item_id("   "), "");

    assert_eq!(canonical_archived_thread_id("10001", false), "10001");
    assert_eq!(canonical_archived_thread_id("90001", true), "g90001");
    assert_eq!(canonical_archived_thread_id("g90001", true), "g90001");
    assert_eq!(canonical_archived_thread_id("group_90001", true), "g90001");

    let mut archived = HashSet::new();
    archived.insert(canonical_archived_thread_id("12345", true));
    assert!(is_thread_archived_in_set("g12345", true, &archived));
    assert!(is_thread_archived_in_set("12345", true, &archived));
    assert!(!is_thread_archived_in_set("12345", false, &archived));
}

#[test]
fn archived_chat_request_param_builders_match_zalo_wire_schema() {
    assert_eq!(
        build_archived_chat_list_params(7, "test-imei-0001"),
        json!({
            "version": 7,
            "imei": "test-imei-0001",
        })
    );

    let archive_group =
        build_archived_chat_update_params("g90001", true, true, 7, "test-imei-0001").unwrap();
    assert_eq!(
        archive_group,
        json!({
            "ids": [{ "id": "90001", "type": 1 }],
            "version": 7,
            "actionType": 0,
            "imei": "test-imei-0001",
        })
    );

    let unarchive_direct =
        build_archived_chat_update_params("10001", false, false, 8, "test-imei-0001").unwrap();
    assert_eq!(
        unarchive_direct,
        json!({
            "ids": [{ "id": "10001", "type": 0 }],
            "version": 8,
            "actionType": 1,
            "imei": "test-imei-0001",
        })
    );

    assert!(build_archived_chat_update_params("", false, true, 0, "imei").is_err());
    assert!(build_archived_chat_update_params("0", true, true, 0, "imei").is_err());

    assert_eq!(
        build_archived_chat_status_update_params(true),
        json!({ "archivedChatStatus": 1 })
    );
    assert_eq!(
        build_archived_chat_status_update_params(false),
        json!({ "archivedChatStatus": 0 })
    );
}

#[test]
fn parse_archived_chat_list_handles_items_omitted_items_and_errors() {
    let payload = json!({
        "error_code": 0,
        "data": {
            "version": "15",
            "items": [
                { "id": "10001", "type": 0 },
                { "id": 90001, "type": 1 },
                { "id": "90001", "type": 1 },
                { "id": "0", "type": 0 }
            ]
        }
    });
    let snap = parse_archived_chat_list(&payload).unwrap();
    assert_eq!(snap.version, 15);
    assert_eq!(
        snap.items,
        Some(vec![
            ArchivedChatItem {
                id: "10001".into(),
                item_type: 0,
            },
            ArchivedChatItem {
                id: "90001".into(),
                item_type: 1,
            },
        ])
    );

    let empty_list = parse_archived_chat_list(&json!({
        "error_code": 0,
        "data": { "version": 16, "items": [] }
    }))
    .unwrap();
    assert_eq!(empty_list.items, Some(vec![]));
    assert_eq!(empty_list.version, 16);

    let unchanged = parse_archived_chat_list(&json!({
        "error_code": 0,
        "data": { "version": 16 }
    }))
    .unwrap();
    assert_eq!(unchanged.items, None);
    assert_eq!(unchanged.version, 16);

    assert!(parse_archived_chat_list(&json!({
        "error_code": 114,
        "error_message": "Invalid parameter"
    }))
    .is_err());
    assert!(parse_archived_chat_list(&json!({
        "error_code": 0,
        "data": { "error_code": -102, "error_message": "Expired" }
    }))
    .is_err());
}

#[test]
fn parse_archived_chat_update_handles_both_need_sync_and_need_resync() {
    let r_sync = parse_archived_chat_update(&json!({
        "error_code": 0,
        "data": { "version": 20, "needSync": true }
    }))
    .unwrap();
    assert_eq!(r_sync.version, 20);
    assert!(r_sync.need_sync);

    let r_resync = parse_archived_chat_update(&json!({
        "error_code": 0,
        "data": { "version": "21", "needResync": true }
    }))
    .unwrap();
    assert_eq!(r_resync.version, 21);
    assert!(r_resync.need_sync);

    let r_resync_int = parse_archived_chat_update(&json!({
        "error_code": 0,
        "data": { "version": 22, "needResync": 1 }
    }))
    .unwrap();
    assert!(r_resync_int.need_sync);

    let r_clean = parse_archived_chat_update(&json!({
        "error_code": 0,
        "data": { "version": 23, "needSync": false, "needResync": false }
    }))
    .unwrap();
    assert_eq!(r_clean.version, 23);
    assert!(!r_clean.need_sync);

    assert!(parse_archived_chat_update(&json!({
        "error_code": 429,
        "error_message": "Too many requests"
    }))
    .is_err());
}

#[test]
fn parse_archived_chat_status_setting_handles_flat_nested_missing_and_errors() {
    assert_eq!(
        parse_archived_chat_status_setting(&json!({
            "error_code": 0,
            "data": { "archived_chat_status": 1, "show_online_status": 1 }
        }))
        .unwrap(),
        Some(true)
    );
    assert_eq!(
        parse_archived_chat_status_setting(&json!({
            "error_code": 0,
            "data": { "archived_chat_status": 0 }
        }))
        .unwrap(),
        Some(false)
    );
    assert_eq!(
        parse_archived_chat_status_setting(&json!({
            "error_code": 0,
            "data": { "setting": { "archived_chat_status": "1" } }
        }))
        .unwrap(),
        Some(true)
    );
    assert_eq!(
        parse_archived_chat_status_setting(&json!({
            "error_code": 0,
            "data": { "show_online_status": 1 }
        }))
        .unwrap(),
        None
    );
    assert!(parse_archived_chat_status_setting(&json!({
        "error_code": 600,
        "error_message": "Session expired"
    }))
    .is_err());
}

#[test]
fn extract_archived_chat_and_setting_controls_from_ws_payloads() {
    let payload = json!({
        "controls": [
            {
                "content": {
                    "act_type": "archived_chat",
                    "act": "update",
                    "data": {
                        "version": 31,
                        "items": [
                            { "id": "10001", "type": 0 },
                            { "id": "90002", "type": 1 }
                        ]
                    }
                }
            },
            {
                "content": {
                    "act_type": "archived_chat",
                    "act": "update",
                    "data": "{\"version\":32,\"items\":[{\"id\":\"10002\",\"type\":0}]}"
                }
            },
            {
                "content": {
                    "act_type": "archived_chat",
                    "act": "noop",
                    "data": { "version": 99 }
                }
            },
            {
                "content": {
                    "act_type": "my_settings",
                    "act": "update",
                    "data": { "archived_chat_status": 1 }
                }
            },
            {
                "content": {
                    "act_type": "my_settings",
                    "act": "update",
                    "data": "{\"archived_chat_status\":0}"
                }
            }
        ]
    });

    let archived_evs = extract_archived_chat_controls(&payload);
    assert_eq!(archived_evs.len(), 2);
    assert_eq!(archived_evs[0].version, 31);
    assert_eq!(archived_evs[0].items.len(), 2);
    assert_eq!(archived_evs[0].items[1].to_canonical_thread_id(), "g90002");
    assert_eq!(archived_evs[1].version, 32);
    assert_eq!(archived_evs[1].items[0].to_canonical_thread_id(), "10002");

    let status_evs = extract_archived_chat_status_controls(&payload);
    assert_eq!(status_evs.len(), 2);
    assert!(status_evs[0].enabled);
    assert!(!status_evs[1].enabled);
}

#[test]
fn inbox_tab_filter_enforces_priority_other_search_and_hidden_rules() {
    // Split disabled: archived flag does not hide threads from All / Direct / Groups.
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::AllOrPriority,
        false,
        true,
        false,
        true,
        false,
    ));
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::Direct,
        false,
        true,
        false,
        true,
        false,
    ));
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::Groups,
        false,
        true,
        true,
        true,
        false,
    ));

    // Split enabled, empty search query:
    // Priority ("Ưu tiên") excludes archived.
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::AllOrPriority,
        true,
        true,
        false,
        false,
        false,
    ));
    assert!(!thread_matches_inbox_filter(
        InboxTabFilter::AllOrPriority,
        true,
        true,
        false,
        true,
        false,
    ));

    // Other ("Khác") includes archived non-hidden, excludes priority and hidden.
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::Other,
        true,
        true,
        false,
        true,
        false,
    ));
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::Other,
        true,
        true,
        true,
        true,
        false,
    ));
    assert!(!thread_matches_inbox_filter(
        InboxTabFilter::Other,
        true,
        true,
        false,
        false,
        false,
    ));
    assert!(!thread_matches_inbox_filter(
        InboxTabFilter::Other,
        true,
        true,
        false,
        true,
        true,
    ));

    // Direct ("Cá nhân") & Groups ("Nhóm") exclude archived when split is enabled.
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::Direct,
        true,
        true,
        false,
        false,
        false,
    ));
    assert!(!thread_matches_inbox_filter(
        InboxTabFilter::Direct,
        true,
        true,
        false,
        true,
        false,
    ));
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::Groups,
        true,
        true,
        true,
        false,
        false,
    ));
    assert!(!thread_matches_inbox_filter(
        InboxTabFilter::Groups,
        true,
        true,
        true,
        true,
        false,
    ));

    // Active search (`query_is_empty == false`) still matches archived threads across tabs,
    // while keeping hidden threads excluded from "Khác".
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::AllOrPriority,
        true,
        false,
        false,
        true,
        false,
    ));
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::Direct,
        true,
        false,
        false,
        true,
        false,
    ));
    assert!(thread_matches_inbox_filter(
        InboxTabFilter::Groups,
        true,
        false,
        true,
        true,
        false,
    ));
    assert!(!thread_matches_inbox_filter(
        InboxTabFilter::Other,
        true,
        false,
        false,
        true,
        true,
    ));
}

#[test]
fn other_inbox_unread_count_sums_archived_and_excludes_hidden_and_priority() {
    let threads = vec![
        sample_thread("10001", false, false),
        sample_thread("10002", false, false),
        sample_thread("g90001", true, false),
        sample_thread("10003", false, true),
    ];
    let mut unread = HashMap::new();
    unread.insert("10001".to_string(), 5);
    unread.insert("10002".to_string(), 3);
    unread.insert("g90001".to_string(), 4);
    unread.insert("10003".to_string(), 9);

    let mut archived = HashSet::new();
    archived.insert("10002".to_string());
    archived.insert("g90001".to_string());
    archived.insert("10003".to_string());

    let total = count_other_inbox_unread(&threads, &unread, &archived, |t| t.presentation.hidden);
    assert_eq!(total, 7);
}

#[test]
fn parsers_unwrap_stringified_json_data_and_nested_errors() {
    let list_snap = parse_archived_chat_list(&json!({
        "error_code": 0,
        "data": "{\"version\":19,\"items\":[{\"id\":\"20001\",\"type\":0},{\"id\":\"80001\",\"type\":1}]}"
    }))
    .unwrap();
    assert_eq!(list_snap.version, 19);
    assert_eq!(
        list_snap.items,
        Some(vec![
            ArchivedChatItem {
                id: "20001".into(),
                item_type: 0,
            },
            ArchivedChatItem {
                id: "80001".into(),
                item_type: 1,
            },
        ])
    );

    let upd = parse_archived_chat_update(&json!({
        "error_code": 0,
        "data": "{\"version\":20,\"needResync\":true}"
    }))
    .unwrap();
    assert_eq!(upd.version, 20);
    assert!(upd.need_sync);

    let setting = parse_archived_chat_status_setting(&json!({
        "error_code": 0,
        "data": "{\"setting\":{\"archived_chat_status\":1}}"
    }))
    .unwrap();
    assert_eq!(setting, Some(true));

    assert!(parse_archived_chat_list(&json!({
        "error_code": 0,
        "data": "{\"error_code\":-102,\"error_message\":\"Expired\"}"
    }))
    .is_err());
    assert!(parse_archived_chat_update(&json!({
        "error_code": 0,
        "data": "{\"error_code\":114,\"error_message\":\"Bad version\"}"
    }))
    .is_err());
    assert!(parse_archived_chat_status_setting(&json!({
        "error_code": 0,
        "data": "{\"error_code\":600,\"error_message\":\"Unauthorized\"}"
    }))
    .is_err());
}

#[test]
fn control_extractors_handle_stringified_content_nested_settings_and_ignore_malformed_data() {
    let payload = json!({
        "controls": [
            {
                "content": "{\"act_type\":\"archived_chat\",\"act\":\"update\",\"data\":{\"version\":41,\"items\":[{\"id\":\"70001\",\"type\":1}]}}"
            },
            {
                "content": {
                    "act_type": "archived_chat",
                    "act": "update",
                    "data": "not-json"
                }
            },
            {
                "content": "{\"act_type\":\"my_settings\",\"act\":\"update\",\"data\":{\"setting\":{\"archived_chat_status\":1}}}"
            },
            {
                "content": {
                    "act_type": "my_settings",
                    "act": "update",
                    "data": "not-json"
                }
            }
        ]
    });

    let archived_evs = extract_archived_chat_controls(&payload);
    assert_eq!(archived_evs.len(), 1);
    assert_eq!(archived_evs[0].version, 41);
    assert_eq!(archived_evs[0].items[0].to_canonical_thread_id(), "g70001");

    let status_evs = extract_archived_chat_status_controls(&payload);
    assert_eq!(status_evs.len(), 1);
    assert!(status_evs[0].enabled);
}

#[test]
fn archived_list_snapshot_version_guard_rejects_stale_rollbacks() {
    assert!(should_apply_archived_list_snapshot(0, 0));
    assert!(should_apply_archived_list_snapshot(0, 15));
    assert!(should_apply_archived_list_snapshot(11, 11));
    assert!(should_apply_archived_list_snapshot(11, 12));
    assert!(!should_apply_archived_list_snapshot(11, 10));
    assert!(!should_apply_archived_list_snapshot(11, 0));
}
