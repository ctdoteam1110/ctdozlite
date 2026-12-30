//! Offline regression tests for multi-message selection and `[Sender]: text` copy formatting.

use zalo_rust::chat::{ChatMessage, VANISH_EXPIRED_TEXT};
use zalo_rust::gui::UiLang;
use zalo_rust::message_copy::{
    apply_drag_range_selection, format_messages_for_copy, message_selection_key,
    normalize_copy_body, resolve_copy_sender_name, select_key_range, toggle_or_extend_selection,
};
use std::collections::HashSet;

fn make_msg(id: &str, sender: &str, text: &str, is_outgoing: bool) -> ChatMessage {
    ChatMessage {
        id: id.to_string(),
        sender: sender.to_string(),
        text: text.to_string(),
        is_outgoing,
        ..Default::default()
    }
}

#[test]
fn format_alternating_two_party_conversation_without_blank_lines() {
    let items = vec![
        ("Tên A", "tin nhắn thứ nhất"),
        ("Tên B", "trả lời đây"),
        ("Tên A", "tin nhắn thứ ba"),
    ];
    assert_eq!(
        format_messages_for_copy(&items),
        "[Tên A]: tin nhắn thứ nhất\n[Tên B]: trả lời đây\n[Tên A]: tin nhắn thứ ba"
    );
}

#[test]
fn multiline_messages_preserve_internal_newlines_and_normalize_crlf() {
    let items = vec![
        ("Alice", "\r\ndòng 1\r\n  dòng 2\r\n\r\n"),
        ("Bob", "trả lời\r\ndòng B"),
        ("Alice", "kết thúc"),
    ];
    assert_eq!(
        format_messages_for_copy(&items),
        "[Alice]: dòng 1\n  dòng 2\n[Bob]: trả lời\ndòng B\n[Alice]: kết thúc"
    );
}

#[test]
fn format_skips_vanished_and_empty_messages() {
    assert_eq!(normalize_copy_body(VANISH_EXPIRED_TEXT), None);
    assert_eq!(normalize_copy_body("   \r\n  "), None);
    let items = vec![
        ("Alice", "giữ lại"),
        ("Bob", VANISH_EXPIRED_TEXT),
        ("Bob", "   \n "),
        ("Alice", "tin tiếp theo"),
    ];
    assert_eq!(
        format_messages_for_copy(&items),
        "[Alice]: giữ lại\n[Alice]: tin tiếp theo"
    );
}

#[test]
fn resolve_sender_name_covers_outgoing_dm_and_group() {
    let out_msg = make_msg("1", "123", "hi", true);
    assert_eq!(
        resolve_copy_sender_name(&out_msg, false, "Khánh", "Alice", None, "Bạn", "Thành viên"),
        "Khánh"
    );
    assert_eq!(
        resolve_copy_sender_name(&out_msg, false, "   ", "Alice", None, "Bạn", "Thành viên"),
        "Bạn"
    );

    let dm_named = make_msg("2", "Alice", "yo", false);
    assert_eq!(
        resolve_copy_sender_name(&dm_named, false, "Khánh", "Bob", None, "Bạn", "Thành viên"),
        "Alice"
    );
    let dm_numeric = make_msg("3", "987654321", "yo", false);
    assert_eq!(
        resolve_copy_sender_name(&dm_numeric, false, "Khánh", "Alice", None, "Bạn", "Thành viên"),
        "Alice"
    );
    let dm_you_placeholder = make_msg("4", "Bạn", "yo", false);
    assert_eq!(
        resolve_copy_sender_name(
            &dm_you_placeholder,
            false,
            "Khánh",
            "Alice",
            None,
            "Bạn",
            "Thành viên"
        ),
        "Alice"
    );
    let dm_en_you_placeholder = make_msg("4b", "You", "yo", false);
    assert_eq!(
        resolve_copy_sender_name(
            &dm_en_you_placeholder,
            false,
            "Khánh",
            "Alice",
            None,
            "You",
            "Member"
        ),
        "Alice"
    );

    let grp_msg = make_msg("5", "555", "hello", false);
    assert_eq!(
        resolve_copy_sender_name(
            &grp_msg,
            true,
            "Khánh",
            "Nhóm dự án",
            Some("Minh"),
            "Bạn",
            "Thành viên"
        ),
        "Minh"
    );
    let grp_msg_named = make_msg("6", "Lan", "hello", false);
    assert_eq!(
        resolve_copy_sender_name(
            &grp_msg_named,
            true,
            "Khánh",
            "Nhóm dự án",
            None,
            "Bạn",
            "Thành viên"
        ),
        "Lan"
    );
    assert_eq!(
        resolve_copy_sender_name(
            &grp_msg,
            true,
            "Khánh",
            "Nhóm dự án",
            None,
            "Bạn",
            "Thành viên"
        ),
        "Thành viên"
    );
}

#[test]
fn selection_key_falls_back_to_index_when_id_is_empty() {
    assert_eq!(message_selection_key(&make_msg("  m42 ", "A", "x", false), 7), "m42");
    assert_eq!(message_selection_key(&make_msg("   ", "A", "x", false), 7), "idx:7");
}

#[test]
fn click_shift_click_and_drag_range_selection_behave_consistently() {
    let keys: Vec<String> = ["m1", "m2", "m3", "m4", "m5"]
        .into_iter()
        .map(str::to_string)
        .collect();
    assert_eq!(select_key_range(&keys, "m2", "m4"), vec!["m2", "m3", "m4"]);
    assert_eq!(select_key_range(&keys, "m4", "m2"), vec!["m2", "m3", "m4"]);

    let mut selected = HashSet::new();
    let mut anchor = None;

    toggle_or_extend_selection(&mut selected, &mut anchor, &keys, "m2", false);
    assert_eq!(selected, HashSet::from(["m2".to_string()]));
    assert_eq!(anchor.as_deref(), Some("m2"));

    toggle_or_extend_selection(&mut selected, &mut anchor, &keys, "m4", true);
    assert_eq!(
        selected,
        HashSet::from(["m2".to_string(), "m3".to_string(), "m4".to_string()])
    );

    toggle_or_extend_selection(&mut selected, &mut anchor, &keys, "m1", true);
    assert_eq!(
        selected,
        HashSet::from([
            "m1".to_string(),
            "m2".to_string(),
            "m3".to_string(),
            "m4".to_string()
        ])
    );

    let base = HashSet::from(["m1".to_string()]);
    let mut dragged = base.clone();
    apply_drag_range_selection(&mut dragged, &base, &keys, "m3", "m5");
    assert_eq!(
        dragged,
        HashSet::from([
            "m1".to_string(),
            "m3".to_string(),
            "m4".to_string(),
            "m5".to_string()
        ])
    );
    apply_drag_range_selection(&mut dragged, &base, &keys, "m3", "m4");
    assert_eq!(
        dragged,
        HashSet::from(["m1".to_string(), "m3".to_string(), "m4".to_string()])
    );
}

#[test]
fn multi_select_i18n_strings_cover_vi_and_en() {
    let vi = UiLang::Vi;
    let en = UiLang::En;
    assert_eq!(vi.ctx_select_messages(), "Chọn nhiều tin nhắn");
    assert_eq!(en.ctx_select_messages(), "Select messages");
    assert_eq!(vi.msg_sender_member(), "Thành viên");
    assert_eq!(en.msg_sender_member(), "Member");
    assert_eq!(vi.multi_select_count(3), "Đã chọn 3 tin nhắn");
    assert_eq!(en.multi_select_count(3), "3 selected");
    assert_eq!(vi.multi_select_copy(), "Copy đoạn đã chọn");
    assert_eq!(en.multi_select_copy(), "Copy selected");
    assert_eq!(vi.multi_select_cancel(), "Hủy");
    assert_eq!(en.multi_select_cancel(), "Cancel");
    assert_eq!(vi.multi_select_copied(2), "Đã sao chép 2 tin nhắn");
    assert_eq!(en.multi_select_copied(2), "Copied 2 messages");
    assert!(!vi.multi_select_hint().is_empty());
    assert!(!en.multi_select_hint().is_empty());
}
