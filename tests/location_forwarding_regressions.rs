//! Offline location forwarding checks using synthetic wire data and in-memory history.

use zalo_rust::chat::{forward_content_for_message, merge_group_history, ChatMessage, Thread};
use zalo_rust::location::{extract_location_from_text, google_maps_url, LocationData};
use zalo_rust::message_model::MessageKind;
use zalo_rust::store::{MessageStore, StoredMessage};

fn location_message() -> ChatMessage {
    ChatMessage {
        id: "location-1".into(),
        kind: MessageKind::Location,
        text: "Điểm hẹn".into(),
        location: Some(LocationData {
            label: Some("Điểm hẹn".into()),
            ..LocationData::new(21.028511, 105.854165).expect("valid synthetic coordinates")
        }),
        ..Default::default()
    }
}

fn location_message_with_place_detail(field: &str, detail: &str) -> ChatMessage {
    if field == "label" {
        let mut message = location_message();
        message.text = "[Vị trí]".into();
        message.location.as_mut().expect("location metadata").label = Some(detail.into());
        return message;
    }
    let mut content = serde_json::json!({
        "name": "Điểm hẹn",
        "lat": 21.028511,
        "lon": 105.854165,
    });
    content[field] = serde_json::json!(detail);
    let location = zalo_rust::location::extract_location_from_wire(
        Some(&content),
        &serde_json::Value::Null,
        "chat.location",
    )
    .expect("synthetic wire location with place detail");
    ChatMessage {
        text: "[Vị trí]".into(),
        location: Some(location),
        ..location_message()
    }
}

#[test]
fn location_forward_preserves_coordinates_when_wire_text_only_names_a_place() {
    let mut thread = Thread {
        id: "thread-location".into(),
        ..Default::default()
    };
    merge_group_history(
        &mut thread,
        &serde_json::json!({"data": [{
            "msgId": "wire-location-1",
            "uidFrom": "user-1",
            "ts": 1_700_000_001_000i64,
            "msgType": "chat.location",
            "content": {
                "title": "Điểm hẹn",
                "description": "Địa chỉ thử nghiệm",
                "lat": 21.028511,
                "lon": 105.854165
            }
        }]}),
    );
    let message = thread.messages.first().expect("parsed location message");
    assert_eq!(message.text, "Địa chỉ thử nghiệm");
    assert!(message.link_url.is_none());

    let payload = forward_content_for_message(message);
    let received = extract_location_from_text(&payload).expect("forward retains map coordinates");
    assert!((received.lat - 21.028511).abs() < 1e-9);
    assert!((received.lon - 105.854165).abs() < 1e-9);
    assert_eq!(payload.matches("Điểm hẹn").count(), 1);
    assert_eq!(payload.matches("Địa chỉ thử nghiệm").count(), 1);
    assert_eq!(
        payload
            .matches(&google_maps_url(received.lat, received.lon))
            .count(),
        1
    );
}

#[test]
fn location_forward_keeps_one_url_when_text_already_contains_a_maps_link() {
    let url =
        "https://www.openstreetmap.org/?mlat=21.028511&mlon=105.854165#map=16/21.028511/105.854165";
    for text in [
        format!("Điểm hẹn\n{url}"),
        format!("Điểm hẹn\nTọa độ (21.028511, 105.854165)\n{url}"),
        format!("Điểm hẹn\nTọa độ (10.0, 106.0)\n<{url}>"),
        format!("Điểm hẹn\n[Bản đồ]({url})"),
        format!(
            "Điểm hẹn\nBản đồ:{}",
            google_maps_url(21.028511, 105.854165)
        ),
        format!(
            "Điểm hẹn\nTọa độ (21.028511, 105.854165)\n{}",
            google_maps_url(21.028511, 105.854165)
        ),
    ] {
        let message = ChatMessage {
            text,
            ..location_message()
        };

        let payload = forward_content_for_message(&message);
        assert_eq!(payload, message.text);
        assert_eq!(payload.matches("https://").count(), 1);
    }
}

#[test]
fn location_forward_adds_map_url_when_only_coordinates_or_unrelated_urls_exist() {
    let map_url = google_maps_url(21.028511, 105.854165);
    for text in [
        "Điểm hẹn\nTọa độ (21.028511, 105.854165)".to_string(),
        "Điểm hẹn\nTọa độ (21.028511, 105.854165)\nhttps://example.invalid/place".to_string(),
        "Điểm hẹn\nTọa độ (21.028511, 105.854165)\nhttps://www.openstreetmap.org/?mlat=10.0&mlon=106.0".to_string(),
        format!("Điểm hẹn\nhttps://example.invalid/redirect?target={map_url}"),
        format!("Điểm hẹn\nhttp://example.invalid/redirect?target={map_url}"),
    ] {
        let message = ChatMessage {
            text,
            ..location_message()
        };

        let payload = forward_content_for_message(&message);
        assert_eq!(payload, format!("{}\n{map_url}", message.text));
    }
}

#[test]
fn location_forward_keeps_matching_map_url_after_an_unrelated_map_url() {
    let text = "Điểm hẹn\nTọa độ (21.028511, 105.854165)\nhttps://www.google.com/maps?q=10.0,106.0\nhttps://www.openstreetmap.org/?mlat=21.028511&mlon=105.854165";
    let message = ChatMessage {
        text: text.into(),
        ..location_message()
    };

    assert_eq!(forward_content_for_message(&message), text);
}

#[test]
fn location_forward_reuses_matching_map_links_from_all_emitted_place_details() {
    for field in ["label", "address", "description", "desc"] {
        for url in [
            "https://www.openstreetmap.org/?mlat=21.028511&mlon=105.854165".to_string(),
            google_maps_url(21.028511, 105.854165),
        ] {
            let detail = format!("Điểm hẹn — [Bản đồ]({url})");
            for text in ["[Vị trí]", "Nội dung hiển thị khác"] {
                let mut message = location_message_with_place_detail(field, &detail);
                message.text = text.into();

                let payload = forward_content_for_message(&message);
                assert!(payload.contains(&detail), "wire {field} must be preserved");
                assert_eq!(payload.matches(&url).count(), 1, "wire {field}: {text}");
                assert_eq!(
                    payload.matches("https://").count(),
                    1,
                    "wire {field}: {text}"
                );
            }
        }
    }
}

#[test]
fn location_forward_adds_correct_map_link_when_place_details_link_elsewhere() {
    let map_url = google_maps_url(21.028511, 105.854165);
    for field in ["label", "address", "description", "desc"] {
        for detail in [
            "Điểm hẹn https://www.openstreetmap.org/?mlat=10.0&mlon=106.0".to_string(),
            "Điểm hẹn https://example.invalid/place".to_string(),
            format!("Điểm hẹn http://example.invalid/redirect?target={map_url}"),
        ] {
            let message = location_message_with_place_detail(field, &detail);

            let payload = forward_content_for_message(&message);
            assert!(payload.contains(&detail), "wire {field} must be preserved");
            assert!(
                payload.ends_with(&format!("\n{map_url}")),
                "wire {field}: {detail}"
            );
        }
    }
}

#[test]
fn location_forward_uses_a_static_coordinate_link_when_source_is_live() {
    let mut message = location_message();
    message.text = "[Vị trí]".into();
    message
        .location
        .as_mut()
        .expect("location metadata")
        .is_live = true;

    let payload = forward_content_for_message(&message);
    assert_eq!(
        payload,
        format!("Điểm hẹn\n{}", google_maps_url(21.028511, 105.854165))
    );
    assert!(extract_location_from_text(&payload).is_some());
}

#[test]
fn location_forward_does_not_publish_a_map_when_coordinates_are_invalid() {
    for invalid_lat in [91.0, f64::NAN, f64::INFINITY] {
        let mut message = location_message();
        message.location.as_mut().expect("location metadata").lat = invalid_lat;
        assert_eq!(forward_content_for_message(&message), message.text);
    }
}

#[test]
fn location_forward_does_not_restore_stale_coordinates_when_history_is_a_tombstone() {
    let mut store = MessageStore::open(":memory:").expect("in-memory history");
    let tombstones = [
        "[Tin nhắn đã thu hồi]",
        "[Tin nhắn đã bị xóa]",
        "[Tin nhắn đã tự xóa]",
        zalo_rust::chat::VANISH_EXPIRED_TEXT,
    ];
    for (index, text) in tombstones.iter().enumerate() {
        store
            .upsert_message(&StoredMessage {
                msg_id: format!("stale-location-{index}"),
                thread_id: "thread-tombstones".into(),
                sender_id: "user-1".into(),
                sender_name: "User 1".into(),
                text: (*text).into(),
                msg_type: "chat.location".into(),
                ts: 1_700_000_000_000 + index as i64,
                is_outgoing: false,
                raw_json: r#"{"location":{"lat":21.028511,"lon":105.854165,"label":"Điểm hẹn"}}"#
                    .into(),
            })
            .expect("insert stale location metadata");
    }
    let mut thread = Thread {
        id: "thread-tombstones".into(),
        ..Default::default()
    };
    store
        .hydrate_single_thread(&mut thread, 50)
        .expect("hydrate history");
    assert_eq!(thread.messages.len(), tombstones.len());
    for (message, text) in thread.messages.iter().zip(tombstones) {
        assert!(message.resolved_location().is_none());
        assert_eq!(forward_content_for_message(message), text);
    }
}

#[test]
fn media_forward_preserves_its_attachment_when_caption_also_has_location_metadata() {
    let message = ChatMessage {
        kind: MessageKind::Photo,
        text: "[Hình ảnh] Điểm hẹn".into(),
        link_url: Some("https://example.invalid/photo.jpg".into()),
        ..location_message()
    };
    assert_eq!(
        forward_content_for_message(&message),
        "Điểm hẹn\nhttps://example.invalid/photo.jpg"
    );
}
