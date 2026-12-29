//! Regression tests for Zalo PC-style Contact Card ("Danh thiếp") and Location/Map Card helpers.

use serde_json::json;
use zalo_rust::chat::{is_contact_card_wire, ChatMessage};
use zalo_rust::gui::{
    compute_contact_card_width, compute_location_card_width, extract_contact_card_view,
};
use zalo_rust::message_model::{MessageKind, WireMessageRef};

#[test]
fn live_recommended_user_wire_parses_into_contact_card_with_encodable_qr() {
    let raw_content = json!({
        "action": "recommened.user",
        "title": "2 ĐTC",
        "thumb": "https://s120-ava-talk.zadn.vn/example_ava.jpg",
        "params": "769390114667130285"
    });
    assert!(is_contact_card_wire("chat.recommended", Some(&raw_content)));
    assert!(is_contact_card_wire(
        "chat.recommended",
        Some(&json!(raw_content.to_string()))
    ));
    assert!(!is_contact_card_wire(
        "chat.recommended",
        Some(&json!({"action": "recommened.link", "href": "https://example.com"}))
    ));

    let mut wire_ref = WireMessageRef::default();
    wire_ref.original_type = Some(json!("chat.recommended"));
    wire_ref.fields.insert("content".into(), raw_content);
    let msg = ChatMessage {
        id: "1".into(),
        text: "[Danh thiếp] 2 ĐTC".into(),
        kind: MessageKind::Contact,
        wire_ref,
        ..Default::default()
    };

    let card = extract_contact_card_view(&msg).expect("extract contact card");
    assert_eq!(card.display_name, "2 ĐTC");
    assert_eq!(card.uid.as_deref(), Some("769390114667130285"));
    assert_eq!(
        card.avatar_url.as_deref(),
        Some("https://s120-ava-talk.zadn.vn/example_ava.jpg")
    );
    assert_eq!(card.qr_image_url, None);
    let qr_payload = card.qr_payload.expect("qr payload");
    assert_eq!(qr_payload, "https://zalo.me/769390114667130285");
    assert!(
        qrcode::QrCode::with_error_correction_level(qr_payload.as_bytes(), qrcode::EcLevel::M)
            .is_ok()
    );
}

#[test]
fn synced_contact_with_json_params_extracts_phone_qr_url_and_uid() {
    let params = json!({
        "userId": "555666777",
        "phone": "0912345678",
        "qrCodeUrl": "https://qr-talk.zdn.vn/1/sample.png"
    });
    let mut wire_ref = WireMessageRef::default();
    wire_ref.original_type = Some(json!("chat.contact"));
    wire_ref.fields.insert(
        "content".into(),
        json!({
            "action": "recommened.user",
            "title": "Nguyễn Văn A",
            "params": params.to_string(),
            "href": "https://zalo.me/0912345678"
        }),
    );
    let msg = ChatMessage {
        id: "2".into(),
        text: "[Danh thiếp] Nguyễn Văn A".into(),
        kind: MessageKind::Contact,
        wire_ref,
        ..Default::default()
    };

    let card = extract_contact_card_view(&msg).expect("extract synced contact card");
    assert_eq!(card.display_name, "Nguyễn Văn A");
    assert_eq!(card.uid.as_deref(), Some("555666777"));
    assert_eq!(card.phone.as_deref(), Some("0912345678"));
    assert_eq!(
        card.qr_image_url.as_deref(),
        Some("https://qr-talk.zdn.vn/1/sample.png")
    );
    assert_eq!(
        card.qr_payload.as_deref(),
        Some("https://zalo.me/0912345678")
    );
}

#[test]
fn legacy_plain_contact_and_recalled_vanished_guards() {
    let legacy = ChatMessage {
        id: "3".into(),
        text: "[Danh thiếp] Minh Anh".into(),
        kind: MessageKind::Text,
        ..Default::default()
    };
    let card = extract_contact_card_view(&legacy).expect("legacy contact");
    assert_eq!(card.display_name, "Minh Anh");
    assert_eq!(card.uid, None);
    assert_eq!(card.qr_image_url, None);
    assert_eq!(card.qr_payload, None);

    let recalled = ChatMessage {
        id: "4".into(),
        text: "[Tin nhắn đã thu hồi]".into(),
        kind: MessageKind::Contact,
        ..Default::default()
    };
    assert!(extract_contact_card_view(&recalled).is_none());

    let vanished = ChatMessage {
        id: "5".into(),
        text: zalo_rust::chat::VANISH_EXPIRED_TEXT.into(),
        kind: MessageKind::Contact,
        ..Default::default()
    };
    assert!(extract_contact_card_view(&vanished).is_none());
}

#[test]
fn contact_and_location_card_widths_stay_bounded() {
    assert_eq!(compute_contact_card_width(0.0), 0.0);
    assert_eq!(compute_contact_card_width(f32::NAN), 0.0);
    assert_eq!(compute_contact_card_width(180.0), 180.0);
    assert_eq!(compute_contact_card_width(600.0), 286.0);

    assert_eq!(compute_location_card_width(-5.0), 0.0);
    assert_eq!(compute_location_card_width(f32::INFINITY), 0.0);
    assert_eq!(compute_location_card_width(180.0), 180.0);
    assert_eq!(compute_location_card_width(600.0), 286.0);
}
