//! Regression tests for incoming Zalo typing indicators (`CMD_CTRL_ACTION = 602`).

use serde_json::json;
use zalo_rust::chat::extract_typing_and_seen_controls;

#[test]
fn parses_1_1_typing_from_actions_array() {
    let payload = json!({
        "actions": [{
            "act_type": "typing",
            "act": "typing",
            "data": "{\"uid\":\"11223344\",\"ts\":\"1700000000\",\"isPC\":0}"
        }]
    });
    let (typing, seen) = extract_typing_and_seen_controls(&payload);
    assert!(seen.is_empty());
    assert_eq!(typing.len(), 1);
    assert_eq!(typing[0].thread_id, "11223344");
    assert_eq!(typing[0].uid, "11223344");
    assert!(typing[0].is_typing);
}

#[test]
fn parses_group_gtyping_with_gid_from_actions_array() {
    let payload = json!({
        "actions": [{
            "act_type": "typing",
            "act": "gtyping",
            "data": "{\"uid\":\"11223344\",\"gid\":\"99887766\",\"ts\":\"1700000000\",\"isPC\":0}"
        }]
    });
    let (typing, _) = extract_typing_and_seen_controls(&payload);
    assert_eq!(typing.len(), 1);
    assert_eq!(typing[0].thread_id, "99887766");
    assert_eq!(typing[0].uid, "11223344");
    assert!(typing[0].is_typing);
}

#[test]
fn parses_legacy_controls_typing_and_stop_status() {
    let payload = json!({
        "controls": [{
            "content": {
                "act_type": "typing",
                "data": { "fromUid": "556677", "grid": "g445566", "status": 0 }
            }
        }]
    });
    let (typing, _) = extract_typing_and_seen_controls(&payload);
    assert_eq!(typing.len(), 1);
    assert_eq!(typing[0].thread_id, "445566");
    assert_eq!(typing[0].uid, "556677");
    assert!(!typing[0].is_typing);
}

#[test]
fn parses_enc0_stringified_cmd602_data_node() {
    let data_node = json!(
        "{\"actions\":[{\"act_type\":\"typing\",\"act\":\"typing\",\"data\":\"{\\\"uid\\\":\\\"778899\\\",\\\"ts\\\":\\\"1700000000\\\",\\\"isPC\\\":0}\"}]}"
    );
    let (typing, seen) = extract_typing_and_seen_controls(&data_node);
    assert!(seen.is_empty());
    assert_eq!(typing.len(), 1);
    assert_eq!(typing[0].thread_id, "778899");
    assert_eq!(typing[0].uid, "778899");
    assert!(typing[0].is_typing);
}

#[test]
fn parses_zalo_wire_braceless_typing_data_for_1_1_and_group() {
    let dm_payload = json!({
        "actions": [{
            "act_type": "typing",
            "act": "typing",
            "data": "\"uid\":\"11223344\",\"ts\":\"1700000000\",\"isPC\":0"
        }]
    });
    let (typing, _) = extract_typing_and_seen_controls(&dm_payload);
    assert_eq!(typing.len(), 1);
    assert_eq!(typing[0].thread_id, "11223344");
    assert_eq!(typing[0].uid, "11223344");
    assert!(typing[0].is_typing);

    let grp_payload = json!({
        "actions": [{
            "act_type": "typing",
            "act": "gtyping",
            "data": "\"uid\":\"11223344\",\"gid\":\"99887766\",\"ts\":\"1700000000\",\"isPC\":0"
        }]
    });
    let (g_typing, _) = extract_typing_and_seen_controls(&grp_payload);
    assert_eq!(g_typing.len(), 1);
    assert_eq!(g_typing[0].thread_id, "99887766");
    assert_eq!(g_typing[0].uid, "11223344");
    assert!(g_typing[0].is_typing);
}
