//! Group membership notices: `act_type: "group"` control events (join, leave, remove_member,
//! block_member) become centred system rows in the group thread.
//!
//! Uses only synthetic identifiers and offline payloads (no network, no real user data).

use serde_json::{json, Value};
use zalo_rust::call::decode_polled_control_events;
use zalo_rust::chat::{merge_thread_into, Thread};
use zalo_rust::group_events::{extract_group_member_controls, notice_threads, GroupMemberAct};
use zalo_rust::message_model::MessageKind;

const SELF_UIN: &str = "1000";

fn control(act: &str, data: Value, stringified: bool) -> Value {
    let data = if stringified {
        Value::String(data.to_string())
    } else {
        data
    };
    json!({ "actionId": "77", "content": { "act_type": "group", "act": act, "data": data } })
}

fn member_data(source: &str, members: &[(&str, &str)]) -> Value {
    let members: Vec<Value> = members
        .iter()
        .map(|(id, name)| json!({ "id": id, "dName": name, "avatar": "", "type": 0 }))
        .collect();
    json!({
        "groupId": "5550001",
        "groupName": "Nhóm thử",
        "sourceId": source,
        "updateMembers": members,
        "time": "1766400000000",
    })
}

fn no_names(_: &str) -> Option<String> {
    None
}

fn notice(act: &str, source: &str, members: &[(&str, &str)], names: impl Fn(&str) -> Option<String>) -> String {
    let payload = json!({ "controls": [control(act, member_data(source, members), true)] });
    let events = extract_group_member_controls(&payload);
    assert_eq!(events.len(), 1, "one event for act {act}");
    events[0].notice_text(SELF_UIN, names)
}

#[test]
fn parses_stringified_and_object_data_alike() {
    let data = member_data("2001", &[("2001", "An")]);
    let from_str = extract_group_member_controls(&json!({ "controls": [control("leave", data.clone(), true)] }));
    let from_obj = extract_group_member_controls(&json!({ "controls": [control("leave", data, false)] }));
    assert_eq!(from_str, from_obj);
    let ev = &from_str[0];
    assert_eq!(ev.act, GroupMemberAct::Leave);
    assert_eq!(ev.group_id, "5550001");
    assert_eq!(ev.group_name, "Nhóm thử");
    assert_eq!(ev.ts_ms, 1_766_400_000_000);
    assert_eq!(ev.members.len(), 1);
}

#[test]
fn ignores_other_controls_and_non_membership_group_acts() {
    let payload = json!({ "controls": [
        { "content": { "act_type": "mute", "act": "set", "data": {} } },
        control("update_setting", member_data("2001", &[("2001", "An")]), true),
        control("join", json!({ "groupId": "5550001", "updateMembers": [] }), true),
        control("join", json!({ "updateMembers": [{ "id": "1", "dName": "A" }] }), true),
    ]});
    assert!(extract_group_member_controls(&payload).is_empty());
}

#[test]
fn notice_wording_covers_join_leave_remove_and_add() {
    assert_eq!(notice("join", "2001", &[("2001", "An")], no_names), "An đã tham gia nhóm");
    assert_eq!(notice("join", "", &[("2001", "An"), ("2002", "Bình")], no_names), "An, Bình đã tham gia nhóm");
    assert_eq!(
        notice("join", "3001", &[("2001", "An")], |id| (id == "3001").then(|| "Chi".to_string())),
        "Chi đã thêm An vào nhóm"
    );
    assert_eq!(notice("join", "3001", &[("2001", "An")], no_names), "An đã được thêm vào nhóm");
    assert_eq!(notice("leave", "2001", &[("2001", "An")], no_names), "An đã rời khỏi nhóm");
    assert_eq!(
        notice("remove_member", "3001", &[("2001", "An")], |_| Some("Chi".to_string())),
        "Chi đã xóa An khỏi nhóm"
    );
    assert_eq!(notice("remove_member", "3001", &[("2001", "An")], no_names), "An đã bị xóa khỏi nhóm");
    assert_eq!(notice("block_member", "3001", &[("2001", "An")], no_names), "An đã bị chặn khỏi nhóm");
}

#[test]
fn notice_wording_addresses_the_signed_in_user() {
    assert_eq!(
        notice("join", "3001", &[(SELF_UIN, "Tôi")], |_| Some("Chi".to_string())),
        "Chi đã thêm bạn vào nhóm"
    );
    assert_eq!(notice("join", SELF_UIN, &[("2001", "An")], no_names), "Bạn đã thêm An vào nhóm");
    assert_eq!(notice("leave", SELF_UIN, &[(SELF_UIN, "Tôi")], no_names), "Bạn đã rời khỏi nhóm");
    assert_eq!(notice("remove_member", "3001", &[(SELF_UIN, "Tôi")], no_names), "Bạn đã bị xóa khỏi nhóm");
    assert_eq!(notice("remove_member", SELF_UIN, &[("2001", "An")], no_names), "Bạn đã xóa An khỏi nhóm");
}

#[test]
fn notices_are_system_rows_in_the_group_thread() {
    let payload = json!({ "controls": [
        control("join", member_data("2001", &[("2001", "An")]), true),
        control("leave", member_data("2002", &[("2002", "Bình")]), true),
    ]});
    let events = extract_group_member_controls(&payload);
    let threads = notice_threads(&events, SELF_UIN, 1, no_names);
    assert_eq!(threads.len(), 1);
    let t = &threads[0];
    assert_eq!(t.id, "5550001");
    assert!(t.is_group);
    assert_eq!(t.name, "Nhóm thử");
    assert_eq!(t.messages.len(), 2);
    for m in &t.messages {
        assert_eq!(m.kind, MessageKind::System);
        assert!(m.id.starts_with("sys_grp_"));
        assert_eq!(m.ts, 1_766_400_000_000);
        assert!(!m.is_outgoing);
    }
}

#[test]
fn the_same_event_from_two_channels_merges_into_one_row() {
    let payload = json!({ "controls": [control("leave", member_data("2001", &[("2001", "An")]), true)] });
    let events = extract_group_member_controls(&payload);
    let first = notice_threads(&events, SELF_UIN, 1, no_names);
    let again = notice_threads(&events, SELF_UIN, 999, no_names);
    assert_eq!(first[0].messages[0].id, again[0].messages[0].id);

    let mut target = Thread {
        id: "5550001".into(),
        name: "Nhóm thử".into(),
        is_group: true,
        ..Default::default()
    };
    for batch in [first, again] {
        for t in batch {
            merge_thread_into(&mut target, t, true);
        }
    }
    assert_eq!(target.messages.len(), 1);
    assert_eq!(target.messages[0].text, "An đã rời khỏi nhóm");
}

#[test]
fn events_without_time_or_action_id_are_dropped_instead_of_duplicating() {
    let mut data = member_data("2001", &[("2001", "An")]);
    data.as_object_mut().expect("object").remove("time");
    let payload = json!({ "controls": [
        { "content": { "act_type": "group", "act": "leave", "data": data.clone() } },
    ]});
    let events = extract_group_member_controls(&payload);
    assert_eq!(events.len(), 1);
    assert!(notice_threads(&events, SELF_UIN, 5, no_names).is_empty());

    // With an action id the row is kept and stays stable across deliveries.
    let payload = json!({ "controls": [control("leave", data, true)] });
    let events = extract_group_member_controls(&payload);
    let a = notice_threads(&events, SELF_UIN, 5, no_names);
    let b = notice_threads(&events, SELF_UIN, 6, no_names);
    assert_eq!(a[0].messages[0].id, b[0].messages[0].id);
    assert_eq!(a[0].messages[0].ts, 5);
}

#[test]
fn long_poll_decoding_skips_replayed_history_on_the_initial_cursor() {
    let payload = json!({ "controls": [control("join", member_data("2001", &[("2001", "An")]), true)] });
    assert!(decode_polled_control_events(&payload, true, 1_766_400_000).group_members.is_empty());
    assert_eq!(decode_polled_control_events(&payload, false, 1_766_400_000).group_members.len(), 1);
}
