//! Regression tests for Issue #480:
//! **Danh bạ → Danh sách bạn bè** must only include real friends (excluding strangers,
//! OA/system accounts, Cloud của tôi, own UIN, and groups) so the header count, rows,
//! and search results stay consistent.

use std::collections::HashSet;
use zalo_rust::chat::{is_contacts_friend_thread, is_stranger_thread, Thread};

fn make_thread(id: &str, name: &str, is_group: bool) -> Thread {
    let mut t = Thread::default();
    t.id = id.to_string();
    t.name = name.to_string();
    t.is_group = is_group;
    t
}

#[test]
fn contacts_friends_tab_excludes_strangers_oa_cloud_self_and_groups() {
    let mut an = make_thread("1001", "An", false);
    an.presentation.is_friend = Some(true);

    let mut binh = make_thread("1002", "Binh", false);
    binh.presentation.is_friend = Some(false);

    let mut chi_oa = make_thread("1003", "Chi", false);
    chi_oa.presentation.is_friend = Some(false);
    chi_oa.presentation.is_oa = Some(true);

    let mut oa_marked_friend = make_thread("1004", "Nạp Điện Thoại", false);
    oa_marked_friend.presentation.is_oa = Some(true);

    let cloud = make_thread("9999", "Cloud của tôi", false);
    let self_thread = make_thread("7777", "Me", false);
    let group = make_thread("g2001", "Nhóm thử", true);

    let mut friend_ids = HashSet::new();
    friend_ids.insert("1001".to_string());

    assert!(is_contacts_friend_thread(&an, &friend_ids, "9999", "7777"));
    assert!(is_stranger_thread(&binh, &friend_ids, "9999", "7777"));
    assert!(!is_contacts_friend_thread(&binh, &friend_ids, "9999", "7777"));
    assert!(!is_contacts_friend_thread(&chi_oa, &friend_ids, "9999", "7777"));
    assert!(!is_contacts_friend_thread(&oa_marked_friend, &friend_ids, "9999", "7777"));
    assert!(!is_contacts_friend_thread(&cloud, &friend_ids, "9999", "7777"));
    assert!(!is_contacts_friend_thread(&self_thread, &friend_ids, "9999", "7777"));
    assert!(!is_contacts_friend_thread(&group, &friend_ids, "9999", "7777"));
}

#[test]
fn contacts_friends_tab_respects_friend_ids_when_is_friend_is_unknown() {
    let friend_unknown_flag = make_thread("2001", "Lan", false);
    let stranger_unknown_flag = make_thread("2002", "Khách lạ", false);

    let mut friend_ids = HashSet::new();
    friend_ids.insert("2001".to_string());

    assert!(is_contacts_friend_thread(&friend_unknown_flag, &friend_ids, "", "7777"));
    assert!(!is_contacts_friend_thread(&stranger_unknown_flag, &friend_ids, "", "7777"));
}

#[test]
fn contacts_friends_ui_uses_is_contacts_friend_thread() {
    let modals = include_str!("../src/gui/contacts_feed.rs");
    let start = modals
        .find("ContactsSubTab::Friends | ContactsSubTab::Groups => {")
        .expect("ContactsSubTab::Friends arm must exist");
    let end = modals[start..]
        .find("format!(\"Bạn bè ({})\", items.len())")
        .expect("Bạn bè count header follows filter");
    let block = &modals[start..start + end];
    assert!(
        block.contains("crate::chat::is_contacts_friend_thread("),
        "Danh sách bạn bè must filter via is_contacts_friend_thread (#480)"
    );
}
