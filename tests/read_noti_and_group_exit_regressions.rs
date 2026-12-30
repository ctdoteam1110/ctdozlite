//! Regression tests for #433 (monotonic read-point & deterministic notification dedup)
//! and #422 (group disbanded / kicked / blocked / left classification, persistence, and UI lock).

use serde_json::json;
use std::collections::HashMap;
use zalo_rust::chat::{
    apply_group_exit_reason_for_event, classify_self_group_exit_reason,
    extract_group_control_events, format_group_control_event_notice, group_control_event_msg_id,
    is_group_system_notice_text, merge_thread_into, GroupControlEvent, GroupEventMember,
    GroupExitReason, SidebarPresentation, Thread,
};
use zalo_rust::mem_compact::{should_notify_message_id, BoundedIdSet};
use zalo_rust::store::{MessageStore, StoredThread};

fn temp_db_path(tag: &str) -> std::path::PathBuf {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "zalo_read_noti_group_exit_{tag}_{}_{ts}.db",
        std::process::id()
    ))
}

#[test]
fn store_upsert_thread_enforces_monotonic_numeric_last_read_msg_id() {
    let db = temp_db_path("upsert_mono");
    let db_str = db.to_string_lossy().to_string();
    let mut store = MessageStore::open(&db_str).expect("open store");

    let make = |read_id: &str| StoredThread {
        thread_id: "u_433".into(),
        name: "Alice".into(),
        is_group: false,
        last_ts: 1_700_000_000_000,
        vanish_duration_sec: 0,
        vanish_started_at_sec: 0,
        last_read_msg_id: read_id.into(),
    };

    store.upsert_thread(&make("999")).expect("insert 999");
    assert_eq!(
        store
            .all_threads()
            .expect("list")
            .into_iter()
            .find(|t| t.thread_id == "u_433")
            .expect("row")
            .last_read_msg_id,
        "999"
    );

    store.upsert_thread(&make("1000")).expect("advance to 1000");
    assert_eq!(
        store
            .all_threads()
            .expect("list")
            .into_iter()
            .find(|t| t.thread_id == "u_433")
            .expect("row")
            .last_read_msg_id,
        "1000"
    );

    for stale in ["999", "0999", "00001000", "50", "", "sys_grp_99999"] {
        store
            .upsert_thread(&make(stale))
            .expect("stale upsert must not fail");
        assert_eq!(
            store
                .all_threads()
                .expect("list")
                .into_iter()
                .find(|t| t.thread_id == "u_433")
                .expect("row")
                .last_read_msg_id,
            "1000",
            "upsert_thread must not regress last_read_msg_id with {stale:?}"
        );
    }

    let _ = std::fs::remove_file(&db);
}

#[test]
fn store_set_thread_read_monotonic_and_canonical_group_id() {
    let db = temp_db_path("set_read_canon");
    let db_str = db.to_string_lossy().to_string();
    let mut store = MessageStore::open(&db_str).expect("open store");

    store
        .set_thread_read("g888123456", "500")
        .expect("set_thread_read with g-prefix");

    let rows = store.all_threads().expect("list");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].thread_id, "888123456");
    assert!(rows[0].is_group);
    assert_eq!(rows[0].last_read_msg_id, "500");

    store
        .set_thread_read("group_888123456", "499")
        .expect("older group_ prefix must not regress");
    store
        .set_thread_read("888123456", "0499")
        .expect("leading-zero older must not regress");
    store
        .set_thread_read("888123456", "not_numeric")
        .expect("non-numeric must be ignored");
    store
        .set_thread_read("888123456", "")
        .expect("empty must be ignored");

    let rows = store.all_threads().expect("list");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].last_read_msg_id, "500");

    store
        .set_thread_read("group/888123456", "1000")
        .expect("numeric advance across digit boundary");
    let rows = store.all_threads().expect("list");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].last_read_msg_id, "1000");

    store
        .upsert_thread(&StoredThread {
            thread_id: "g888123456".into(),
            name: "Group 433".into(),
            is_group: true,
            last_ts: 1_700_000_000_000,
            vanish_duration_sec: 0,
            vanish_started_at_sec: 0,
            last_read_msg_id: "900".into(),
        })
        .expect("upsert with older read id");
    let rows = store.all_threads().expect("list");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].last_read_msg_id, "1000");

    let _ = std::fs::remove_file(&db);
}

#[test]
fn bounded_id_set_deterministic_fifo_eviction_and_trim() {
    let mut set = BoundedIdSet::new(4);
    for i in 1..=6 {
        assert!(set.insert(format!("m{i}")));
    }
    assert_eq!(set.len(), 4);
    assert!(!set.contains("m1"));
    assert!(!set.contains("m2"));
    assert!(set.contains("m3"));
    assert!(set.contains("m4"));
    assert!(set.contains("m5"));
    assert!(set.contains("m6"));

    assert!(!set.insert("m6".into()));
    assert_eq!(set.len(), 4);
    assert!(set.contains("m3"));

    let evicted = set.trim_to(2);
    assert_eq!(evicted, 2);
    assert_eq!(set.len(), 2);
    assert!(!set.contains("m3"));
    assert!(!set.contains("m4"));
    assert!(set.contains("m5"));
    assert!(set.contains("m6"));
}

#[test]
fn should_notify_message_id_suppresses_at_or_behind_last_read_and_dedups() {
    let mut notified = BoundedIdSet::new(16);

    assert!(!should_notify_message_id("", Some("1000"), &mut notified));
    assert!(!should_notify_message_id("999", Some("1000"), &mut notified));
    assert!(!should_notify_message_id(
        "1000",
        Some("1000"),
        &mut notified
    ));
    assert!(!should_notify_message_id(
        "001000",
        Some("1000"),
        &mut notified
    ));
    assert!(notified.is_empty());

    assert!(should_notify_message_id(
        "1001",
        Some("1000"),
        &mut notified
    ));
    assert!(!should_notify_message_id(
        "1001",
        Some("1000"),
        &mut notified
    ));

    assert!(should_notify_message_id("50", None, &mut notified));
    assert!(!should_notify_message_id("50", None, &mut notified));
}

#[test]
fn extract_and_classify_group_exit_reasons_from_extra_data() {
    let my_uid = "90009";
    let mut names = HashMap::new();
    names.insert("10001".into(), "An".into());
    names.insert("30003".into(), "Chi".into());

    let payload = json!([
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777001",
                "sourceId": "10001",
                "time": 1_798_200_001_000i64,
                "extraData": { "featureId": 42, "prjName": "zalo_pc" },
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        },
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777002",
                "sourceId": "10001",
                "time": 1_798_200_002_000i64,
                "extraData": "{\"prjName\":\"zalo_pc\"}",
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        },
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777003",
                "sourceId": "10001",
                "time": 1_798_200_003_000i64,
                "extraData": "{}",
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        },
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777004",
                "sourceId": "90009",
                "time": 1_798_200_004_000i64,
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        },
        {
            "act_type": "group",
            "act": "leave",
            "data": {
                "groupId": "777005",
                "sourceId": "30003",
                "time": 1_798_200_005_000i64,
                "updateMembers": [{ "id": "30003", "dName": "Chi" }]
            }
        },
        {
            "act_type": "group",
            "act": "block_member",
            "data": {
                "groupId": "777006",
                "sourceId": "10001",
                "time": 1_798_200_006_000i64,
                "updateMembers": [{ "id": "90009", "dName": "Me" }]
            }
        }
    ]);

    let events = extract_group_control_events(&payload);
    assert_eq!(events.len(), 6);

    assert_eq!(
        classify_self_group_exit_reason(&events[0], my_uid),
        Some(GroupExitReason::Left)
    );
    assert_eq!(
        format_group_control_event_notice(&events[0], my_uid, &names).as_deref(),
        Some("Bạn đã rời khỏi nhóm.")
    );

    assert_eq!(
        classify_self_group_exit_reason(&events[1], my_uid),
        Some(GroupExitReason::Disbanded)
    );
    assert_eq!(
        format_group_control_event_notice(&events[1], my_uid, &names).as_deref(),
        Some("Nhóm đã được giải tán.")
    );
    assert!(is_group_system_notice_text("Nhóm đã được giải tán."));

    assert_eq!(
        classify_self_group_exit_reason(&events[2], my_uid),
        Some(GroupExitReason::Removed)
    );
    assert_eq!(
        format_group_control_event_notice(&events[2], my_uid, &names).as_deref(),
        Some("An đã xóa bạn khỏi nhóm.")
    );

    assert_eq!(
        classify_self_group_exit_reason(&events[3], my_uid),
        Some(GroupExitReason::Left)
    );
    assert_eq!(
        format_group_control_event_notice(&events[3], my_uid, &names).as_deref(),
        Some("Bạn đã rời khỏi nhóm.")
    );

    assert_eq!(classify_self_group_exit_reason(&events[4], my_uid), None);
    assert_eq!(
        format_group_control_event_notice(&events[4], my_uid, &names).as_deref(),
        Some("Chi đã rời khỏi nhóm.")
    );

    assert_eq!(
        classify_self_group_exit_reason(&events[5], my_uid),
        Some(GroupExitReason::Blocked)
    );
    assert_eq!(
        format_group_control_event_notice(&events[5], my_uid, &names).as_deref(),
        Some("An đã chặn bạn khỏi nhóm.")
    );
}

#[test]
fn disband_event_dedup_across_source_id_change_and_no_overwrite_with_left() {
    let my_uid = "90009";
    let ev_owner = GroupControlEvent {
        group_id: "777002".into(),
        act: "leave".into(),
        source_id: "10001".into(),
        update_members: vec![GroupEventMember {
            id: my_uid.into(),
            d_name: "Me".into(),
            avatar: String::new(),
        }],
        ts_ms: 1_798_200_002_000,
        extra_has_prj_name: true,
        ..Default::default()
    };
    let ev_replayed_self_source = GroupControlEvent {
        source_id: my_uid.into(),
        ..ev_owner.clone()
    };
    let ev_replayed_empty_source = GroupControlEvent {
        source_id: String::new(),
        ..ev_owner.clone()
    };

    let id1 = group_control_event_msg_id(&ev_owner);
    let id2 = group_control_event_msg_id(&ev_replayed_self_source);
    let id3 = group_control_event_msg_id(&ev_replayed_empty_source);
    assert_eq!(id1, id2);
    assert_eq!(id1, id3);

    let mut pres = SidebarPresentation::default();
    assert!(apply_group_exit_reason_for_event(&mut pres, &ev_owner, my_uid));
    assert_eq!(pres.group_exit_reason, Some(GroupExitReason::Disbanded));

    let ev_plain_leave = GroupControlEvent {
        group_id: "777002".into(),
        act: "leave".into(),
        source_id: my_uid.into(),
        update_members: vec![GroupEventMember {
            id: my_uid.into(),
            d_name: "Me".into(),
            avatar: String::new(),
        }],
        ts_ms: 1_798_200_002_500,
        ..Default::default()
    };
    assert!(!apply_group_exit_reason_for_event(
        &mut pres,
        &ev_plain_leave,
        my_uid
    ));
    assert_eq!(pres.group_exit_reason, Some(GroupExitReason::Disbanded));
}

#[test]
fn sidebar_presentation_group_exit_reason_serde_compat_and_clear_on_join_or_get_groups() {
    let legacy_json = json!({
        "posting_restricted": false,
        "members": [],
        "last_message_ts": 100,
        "last_message_id": "500"
    });
    let legacy: SidebarPresentation =
        serde_json::from_value(legacy_json).expect("legacy json must deserialize");
    assert_eq!(legacy.group_exit_reason, None);

    let mut pres = SidebarPresentation {
        group_exit_reason: Some(GroupExitReason::Disbanded),
        ..Default::default()
    };
    let roundtrip: SidebarPresentation =
        serde_json::from_str(&serde_json::to_string(&pres).expect("serialize"))
            .expect("deserialize");
    assert_eq!(roundtrip.group_exit_reason, Some(GroupExitReason::Disbanded));

    let other_join = GroupControlEvent {
        group_id: "777002".into(),
        act: "join".into(),
        source_id: "10001".into(),
        update_members: vec![GroupEventMember {
            id: "30003".into(),
            d_name: "Chi".into(),
            avatar: String::new(),
        }],
        ..Default::default()
    };
    assert!(!apply_group_exit_reason_for_event(
        &mut pres,
        &other_join,
        "90009"
    ));
    assert_eq!(pres.group_exit_reason, Some(GroupExitReason::Disbanded));

    let self_join = GroupControlEvent {
        group_id: "777002".into(),
        act: "join".into(),
        source_id: "10001".into(),
        update_members: vec![GroupEventMember {
            id: "90009".into(),
            d_name: "Me".into(),
            avatar: String::new(),
        }],
        ..Default::default()
    };
    assert!(apply_group_exit_reason_for_event(
        &mut pres,
        &self_join,
        "90009"
    ));
    assert_eq!(pres.group_exit_reason, None);

    let mut target = Thread {
        id: "777002".into(),
        is_group: true,
        presentation: SidebarPresentation {
            group_exit_reason: Some(GroupExitReason::Disbanded),
            ..Default::default()
        },
        ..Default::default()
    };
    let history_delta = Thread {
        id: "777002".into(),
        is_group: true,
        ..Default::default()
    };
    merge_thread_into(&mut target, history_delta, false);
    assert_eq!(
        target.presentation.group_exit_reason,
        Some(GroupExitReason::Disbanded)
    );

    let left_delta = Thread {
        id: "777002".into(),
        is_group: true,
        presentation: SidebarPresentation {
            group_exit_reason: Some(GroupExitReason::Left),
            ..Default::default()
        },
        ..Default::default()
    };
    merge_thread_into(&mut target, left_delta, false);
    assert_eq!(
        target.presentation.group_exit_reason,
        Some(GroupExitReason::Disbanded)
    );

    let active_from_get_groups = Thread {
        id: "777002".into(),
        is_group: true,
        presentation: SidebarPresentation {
            group_membership_active: true,
            ..Default::default()
        },
        ..Default::default()
    };
    merge_thread_into(&mut target, active_from_get_groups, true);
    assert_eq!(target.presentation.group_exit_reason, None);
}

#[test]
fn gui_worker_and_workspace_source_wiring_for_433_and_422() {
    let worker_src = include_str!("../src/gui/worker.rs");
    assert!(worker_src.contains("seenv2 retry"));
    assert!(worker_src.contains("GuiEvent::SendSeenFailed"));
    assert!(worker_src.contains("WorkerCmd::FlushStorage"));
    assert!(worker_src.contains("ex.presentation.group_exit_reason = None;"));

    let gui_src = include_str!("../src/gui.rs");
    assert!(gui_src.contains("worker::flush_storage_blocking();"));
    assert!(gui_src.contains("self.notified_msg_ids.trim_to(2048);"));
    assert!(!gui_src.contains("cap_hash_set(&mut self.notified_msg_ids"));
    assert!(gui_src.contains("GuiEvent::SendSeenFailed"));

    let workspace_src = include_str!("../src/gui/workspace.rs");
    assert!(workspace_src.contains("let group_exited = is_group"));
    assert!(workspace_src.contains("&& !group_exited"));
    assert!(workspace_src.contains("let composer_locked = posting_restricted || group_exit_reason.is_some();"));
    assert!(workspace_src.contains("GroupExitReason::Disbanded"));
    assert!(workspace_src.contains("GroupExitReason::Removed"));
    assert!(workspace_src.contains("GroupExitReason::Blocked"));
    assert!(workspace_src.contains("GroupExitReason::Left"));
}

#[test]
fn summary_read_point_persists_across_sqlite_reload_without_recounting_unread() {
    use zalo_rust::chat::ChatMessage;
    use zalo_rust::gui::{
        advance_thread_read_point, thread_has_unseen_read_point, unread_counts_from_read_points,
    };
    use zalo_rust::message_model::MessageKind;
    use zalo_rust::store::StoredMessage;

    let msg = |id: &str, kind: MessageKind, text: &str, ts: i64| ChatMessage {
        id: id.into(),
        kind,
        text: text.into(),
        ts,
        ..Default::default()
    };
    let mut store = MessageStore::open(":memory:").expect("open store");
    store
        .upsert_thread(&StoredThread {
            thread_id: "2001".into(),
            name: "Peer".into(),
            is_group: false,
            last_ts: 1_700_000_002_000,
            vanish_duration_sec: 0,
            vanish_started_at_sec: 0,
            last_read_msg_id: "100".into(),
        })
        .expect("upsert thread");
    store
        .upsert_message(&StoredMessage {
            msg_id: "200".into(),
            thread_id: "2001".into(),
            sender_id: "2001".into(),
            sender_name: "Peer".into(),
            text: "Xin chào".into(),
            msg_type: "chat.text".into(),
            ts: 1_700_000_002_000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .expect("upsert msg");

    let mut startup = vec![Thread { id: "2001".into(), ..Default::default() }];
    store.hydrate_thread_summaries(&mut startup).expect("summaries");
    assert!(startup[0].messages.is_empty() && thread_has_unseen_read_point(&startup[0]));
    let read_id = advance_thread_read_point(&mut startup[0]).expect("advance summary");
    assert_eq!(read_id, "200");
    assert!(!thread_has_unseen_read_point(&startup[0]));
    store.set_thread_read("2001", &read_id).expect("persist");

    let mut reopened = vec![Thread { id: "2001".into(), ..Default::default() }];
    store.hydrate_threads(&mut reopened, 20).expect("reopen");
    reopened[0].messages.push(msg("201", MessageKind::System, "Hệ thống", 1_700_000_003_000));
    reopened[0].messages.push(msg("202", MessageKind::Delete, "", 1_700_000_004_000));
    assert!(unread_counts_from_read_points(&reopened).is_empty());

    // Control: a real incoming message newer than `last_read_msg_id` counts as 1; `"0"` cursor is ignored.
    reopened[0].messages.push(msg("203", MessageKind::Text, "Tin mới", 1_700_000_005_000));
    assert_eq!(unread_counts_from_read_points(&reopened).get("2001"), Some(&1));
    reopened[0].unread.last_seen_id = Some("0".into());
    assert!(unread_counts_from_read_points(&reopened).is_empty());
}

#[test]
fn read_point_converges_on_late_history_orphaned_unread_and_non_numeric_upgrade() {
    use zalo_rust::chat::ChatMessage;
    use zalo_rust::gui::{advance_thread_read_point, thread_has_unseen_read_point};

    let mut t = Thread { id: "3001".into(), ..Default::default() };
    t.unread.last_seen_id = Some("100".into());
    t.unread.marked_unread = true;
    t.unread.unread_ids.extend(["260".into(), "local_orphan".into()]);
    t.messages.push(ChatMessage { id: "250".into(), text: "Muộn".into(), ..Default::default() });
    assert!(thread_has_unseen_read_point(&t));
    assert_eq!(advance_thread_read_point(&mut t).as_deref(), Some("260"));
    assert!(!t.unread.marked_unread && t.unread.unread_ids.is_empty() && !thread_has_unseen_read_point(&t));

    // Non-numeric fallback upgrades cleanly to server ID (both RAM and `merge_stored_read_point`); `"0"` ignored.
    let mut local_only = Thread {
        id: "3002".into(),
        messages: vec![ChatMessage { id: "local_1700".into(), text: "Quick".into(), ..Default::default() }],
        ..Default::default()
    };
    assert_eq!(advance_thread_read_point(&mut local_only).as_deref(), Some("local_1700"));
    local_only.presentation.last_message_id = "0".into();
    assert!(!thread_has_unseen_read_point(&local_only));
    zalo_rust::store::merge_stored_read_point(&mut local_only.unread, "0");
    assert_eq!(local_only.unread.last_seen_id.as_deref(), Some("local_1700"));
    zalo_rust::store::merge_stored_read_point(&mut local_only.unread, "300");
    assert_eq!(local_only.unread.last_seen_id.as_deref(), Some("300"));
    let mut mem = MessageStore::open(":memory:").expect("open store");
    mem.set_thread_read("3002", "0").expect("ignore zero");
    assert!(mem.all_threads().expect("list").is_empty());
}

#[test]
fn pending_read_points_and_alias_unread_migration_stay_monotonic() {
    use std::collections::HashMap;
    use zalo_rust::gui::{
        apply_pending_read_point, migrate_thread_count_key, record_pending_read_point,
    };

    let mut pending = HashMap::new();
    record_pending_read_point(&mut pending, "777001", true, "0");
    assert!(pending.is_empty(), "zero cursor must not be cached");
    record_pending_read_point(&mut pending, "777001", true, "500");
    record_pending_read_point(&mut pending, "g777001", true, "400");
    assert_eq!(pending.get("777001").map(String::as_str), Some("500"));
    assert_eq!(pending.get("g777001").map(String::as_str), Some("500"));

    let mut group = Thread {
        id: "g777001".into(),
        is_group: true,
        ..Default::default()
    };
    group.unread.marked_unread = true;
    group.unread.unread_ids.extend(["450".into(), "500".into(), "501".into()]);
    assert_eq!(apply_pending_read_point(&mut pending, &mut group).as_deref(), Some("500"));
    assert!(pending.is_empty(), "all alias keys must be drained on apply");
    assert_eq!(group.unread.last_seen_id.as_deref(), Some("500"));
    assert!(!group.unread.marked_unread);
    assert!(group.unread.unread_ids.len() == 1 && group.unread.unread_ids.contains("501"));

    let mut counts = HashMap::from([("g777001".into(), 4usize), ("777001".into(), 2usize)]);
    migrate_thread_count_key(&mut counts, "g777001", "777001");
    assert!(!counts.contains_key("g777001"));
    assert_eq!(counts.get("777001"), Some(&4));
}

#[test]
fn store_canonical_group_read_points_and_v9_migration_keep_max() {
    use zalo_rust::store::StoredMessage;

    let mut store = MessageStore::open(":memory:").expect("open store");
    store
        .upsert_thread(&StoredThread {
            thread_id: "888123".into(),
            name: "Nhóm A".into(),
            is_group: true,
            last_ts: 2000,
            vanish_duration_sec: 0,
            vanish_started_at_sec: 0,
            last_read_msg_id: "500".into(),
        })
        .expect("upsert group");
    store
        .upsert_message(&StoredMessage {
            msg_id: "500".into(),
            thread_id: "888123".into(),
            sender_id: "2001".into(),
            sender_name: "An".into(),
            text: "Đã đọc".into(),
            msg_type: "chat.text".into(),
            ts: 2000,
            is_outgoing: false,
            raw_json: "{}".into(),
        })
        .expect("upsert msg");

    let mut single = Thread {
        id: "g888123".into(),
        is_group: true,
        ..Default::default()
    };
    single.unread.unread_ids.extend(["400".into(), "500".into(), "505".into()]);
    single.unread.mention_ids.extend(["500".into(), "505".into()]);
    assert_eq!(store.hydrate_single_thread(&mut single, 20).expect("hydrate single"), 1);
    assert_eq!(single.unread.last_seen_id.as_deref(), Some("500"));
    assert_eq!(single.unread.unread_ids.len(), 1);
    assert!(single.unread.unread_ids.contains("505") && single.unread.mention_ids.contains("505"));

    let mut summaries = vec![Thread {
        id: "group_888123".into(),
        is_group: true,
        ..Default::default()
    }];
    store.hydrate_thread_summaries(&mut summaries).expect("hydrate summaries");
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].id, "888123");
    assert_eq!(summaries[0].unread.last_seen_id.as_deref(), Some("500"));

    // v8 -> v9 migration must keep max positive numeric `last_read_msg_id`, not blindly keep `base_row`.
    struct TempDbCleanup(std::path::PathBuf);
    impl Drop for TempDbCleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
            let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
        }
    }
    let tmp = TempDbCleanup(std::env::temp_dir().join(format!(
        "ctdozlite_v9_read_max_{}.db",
        std::process::id()
    )));
    let _ = std::fs::remove_file(&tmp.0);
    {
        let conn = rusqlite::Connection::open(&tmp.0).expect("create v8 db");
        conn.execute_batch(
            "CREATE TABLE threads (thread_id TEXT PRIMARY KEY, name TEXT, is_group INTEGER, last_ts INTEGER, vanish_duration_sec INTEGER DEFAULT 0, vanish_started_at_sec INTEGER DEFAULT 0, last_read_msg_id TEXT DEFAULT '', contact_name INTEGER DEFAULT 0);
             CREATE TABLE messages (msg_id TEXT PRIMARY KEY, thread_id TEXT NOT NULL, sender_id TEXT, sender_name TEXT, text TEXT, msg_type TEXT, ts INTEGER, is_outgoing INTEGER, raw_json TEXT);
             INSERT INTO threads (thread_id, name, is_group, last_ts, last_read_msg_id) VALUES ('888900', 'Nhóm V9', 1, 1000, '100');
             INSERT INTO threads (thread_id, name, is_group, last_ts, last_read_msg_id) VALUES ('g888900', 'Nhóm V9', 1, 2000, '900');
             PRAGMA user_version = 8;",
        )
        .expect("seed v8");
    }
    let migrated = MessageStore::open(tmp.0.to_str().expect("utf8")).expect("migrate v9");
    let read_id: String = migrated
        .conn
        .query_row(
            "SELECT last_read_msg_id FROM threads WHERE thread_id = '888900'",
            [],
            |r| r.get(0),
        )
        .expect("query migrated read_id");
    assert_eq!(read_id, "900");
}
