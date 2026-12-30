//! Regression tests for #472: unread badge regression after restart or phone read-point sync.

use std::collections::HashMap;
use zalo_rust::chat::{merge_thread_into, ChatMessage, Thread};
use zalo_rust::mem_compact::BoundedIdSet;
use zalo_rust::message_model::{MessageKind, UnreadPolicy};
use zalo_rust::store::{merge_stored_read_point, MessageStore, StoredMessage};
use zalo_rust::unread::{
    count_unread_messages_after_read_point, mark_messages_notified_up_to,
    reconcile_thread_unread_count, unread_counts_from_read_points, PendingReadPoints, UnreadState,
};

fn incoming_msg(id: &str, ts: i64, text: &str) -> ChatMessage {
    ChatMessage {
        id: id.to_string(),
        sender: "Peer".to_string(),
        sender_id: "100".to_string(),
        text: text.to_string(),
        ts,
        is_outgoing: false,
        ..Default::default()
    }
}

fn stored_incoming(thread_id: &str, msg_id: &str, ts: i64, text: &str) -> StoredMessage {
    StoredMessage {
        msg_id: msg_id.to_string(),
        thread_id: thread_id.to_string(),
        sender_id: "100".to_string(),
        sender_name: "Peer".to_string(),
        text: text.to_string(),
        ts,
        is_outgoing: false,
        ..Default::default()
    }
}

#[test]
fn restart_roundtrip_keeps_read_dm_and_group_at_zero_unread() {
    let mut store = MessageStore::open_in_memory().expect("open in-memory store");

    let dm_id = "20001";
    let group_id = "30001";
    store
        .upsert_message(&stored_incoming(dm_id, "101", 1000, "dm 1"))
        .expect("insert dm 1");
    store
        .upsert_message(&stored_incoming(dm_id, "102", 1001, "dm 2"))
        .expect("insert dm 2");
    store
        .upsert_message(&stored_incoming(group_id, "201", 2000, "group 1"))
        .expect("insert group 1");
    store
        .upsert_message(&stored_incoming(group_id, "202", 2001, "group 2"))
        .expect("insert group 2");

    // Persist read points for both 1-1 and group threads.
    store
        .set_thread_read(dm_id, "102")
        .expect("set dm read point");
    store
        .set_thread_read(&format!("g{group_id}"), "202")
        .expect("set group read point");

    // Simulate app restart by hydrating into fresh Thread vectors.
    let mut threads = Vec::new();
    store
        .hydrate_threads(&mut threads, 50)
        .expect("hydrate threads");

    let counts = unread_counts_from_read_points(&threads);
    assert!(
        counts.is_empty(),
        "expected no unread badges after restart, got: {counts:?}"
    );

    // One new regular incoming message after the read point counts as 1;
    // system and non-counting messages do not inflate unread count.
    if let Some(dm) = threads.iter_mut().find(|t| t.id == dm_id) {
        dm.messages.push(incoming_msg("103", 1002, "new real msg"));
        let mut sys = incoming_msg("104", 1003, "system notice");
        sys.kind = MessageKind::System;
        dm.messages.push(sys);
        let mut silent = incoming_msg("105", 1004, "silent event");
        silent.unread_policy = UnreadPolicy::DoNotCount;
        dm.messages.push(silent);
    } else {
        panic!("missing dm thread after hydrate");
    }

    let counts = unread_counts_from_read_points(&threads);
    assert_eq!(counts.get(dm_id).copied(), Some(1));
    assert_eq!(counts.get(group_id).copied(), None);
}

#[test]
fn merge_with_newer_db_read_point_reconciles_stale_unread_counts() {
    let mut existing = Thread {
        id: "40001".to_string(),
        name: "Team Group".to_string(),
        is_group: true,
        unread: UnreadState {
            last_seen_id: Some("100".to_string()),
            ..Default::default()
        },
        messages: (101..=112)
            .map(|id| incoming_msg(&id.to_string(), 1000 + id, "msg"))
            .collect(),
        ..Default::default()
    };

    let mut unread_counts = HashMap::new();
    unread_counts.insert(existing.id.clone(), 12);

    // Incoming thread carries newer DB read point (107) synced from phone.
    let incoming = Thread {
        id: "40001".to_string(),
        name: "Team Group".to_string(),
        is_group: true,
        unread: UnreadState {
            last_seen_id: Some("107".to_string()),
            fresh: true,
            ..Default::default()
        },
        ..Default::default()
    };

    let prev_seen = existing.unread.last_seen_id.clone();
    merge_thread_into(&mut existing, incoming, true);
    assert_ne!(existing.unread.last_seen_id, prev_seen);

    let mut notified = BoundedIdSet::new(64);
    let new_seen = existing.unread.last_seen_id.clone().expect("last_seen_id");
    mark_messages_notified_up_to(&existing.messages, &new_seen, &mut notified);
    assert!(notified.contains("101"));
    assert!(notified.contains("107"));
    assert!(!notified.contains("108"));

    assert!(reconcile_thread_unread_count(&mut unread_counts, &existing));
    assert_eq!(unread_counts.get(&existing.id).copied(), Some(5));

    // When read point advances to the newest message (112), badge disappears completely.
    let read_all = Thread {
        id: "40001".to_string(),
        is_group: true,
        unread: UnreadState {
            last_seen_id: Some("112".to_string()),
            fresh: true,
            ..Default::default()
        },
        ..Default::default()
    };
    merge_thread_into(&mut existing, read_all, true);
    assert!(reconcile_thread_unread_count(&mut unread_counts, &existing));
    assert_eq!(unread_counts.get(&existing.id), None);
}

#[test]
fn merge_stored_read_point_prunes_stale_unread_and_mention_ids() {
    let mut unread = UnreadState {
        last_seen_id: Some("100".to_string()),
        unread_ids: ["101", "105", "110"]
            .into_iter()
            .map(str::to_string)
            .collect(),
        mention_ids: ["105", "110"].into_iter().map(str::to_string).collect(),
        ..Default::default()
    };

    merge_stored_read_point(&mut unread, "105");
    assert_eq!(unread.last_seen_id.as_deref(), Some("105"));
    assert_eq!(
        unread.unread_ids.iter().map(String::as_str).collect::<Vec<_>>(),
        vec!["110"]
    );
    assert_eq!(
        unread.mention_ids.iter().map(String::as_str).collect::<Vec<_>>(),
        vec!["110"]
    );

    // Older stored cursor must not move last_seen_id backward.
    merge_stored_read_point(&mut unread, "90");
    assert_eq!(unread.last_seen_id.as_deref(), Some("105"));
}

#[test]
fn pending_read_points_survive_out_of_order_arrival_and_group_aliases() {
    let mut pending = PendingReadPoints::default();

    // Newer point arrives before older point for group thread.
    pending.record("50001", true, "500");
    pending.record("g50001", true, "420");
    pending.record("60001", false, "300");
    pending.record("60001", false, "not-a-number");
    pending.record("0", false, "999");

    assert_eq!(pending.len(), 2);

    let mut group_thread = Thread {
        id: "g50001".to_string(),
        is_group: true,
        messages: vec![
            incoming_msg("450", 1000, "older"),
            incoming_msg("500", 1001, "at cursor"),
        ],
        ..Default::default()
    };
    let pt = pending
        .take_for_thread(&group_thread)
        .expect("group read point");
    assert_eq!(pt, "500");
    group_thread.unread.advance_seen(&pt);
    assert_eq!(count_unread_messages_after_read_point(&group_thread), 0);

    let mut dm_thread = Thread {
        id: "60001".to_string(),
        is_group: false,
        messages: vec![incoming_msg("300", 1000, "read")],
        ..Default::default()
    };
    let dm_pt = pending.take_for_thread(&dm_thread).expect("dm read point");
    assert_eq!(dm_pt, "300");
    dm_thread.unread.advance_seen(&dm_pt);
    assert_eq!(count_unread_messages_after_read_point(&dm_thread), 0);
    assert!(pending.is_empty());
}

#[test]
fn account_switch_clears_pending_read_points_and_isolates_counts() {
    let mut pending = PendingReadPoints::default();
    pending.record("70001", false, "900");
    assert!(!pending.is_empty());
    pending.clear();
    assert!(pending.is_empty());

    let mut account_b_store = MessageStore::open_in_memory().expect("open account b store");
    account_b_store
        .upsert_message(&stored_incoming("70001", "800", 1000, "old"))
        .expect("insert old");
    account_b_store
        .upsert_message(&stored_incoming("70001", "801", 1001, "new"))
        .expect("insert new");
    account_b_store
        .set_thread_read("70001", "800")
        .expect("set account b read point");

    let mut threads = Vec::new();
    account_b_store
        .hydrate_threads(&mut threads, 50)
        .expect("hydrate account b");
    let counts = unread_counts_from_read_points(&threads);
    assert_eq!(counts.get("70001").copied(), Some(1));
}
