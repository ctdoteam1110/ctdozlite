//! Regression tests for Issues #477 and #498:
//! 1. Contacts list (`Friends | Groups`) must viewport-cull off-screen rows via
//!    `ui.is_rect_visible(r)` BEFORE `paint_user_avatar` so opening Contacts never
//!    queues avatar downloads for thousands of off-screen contacts (#477).
//! 2. Floating toast notifications must not reset their timestamp on hover so the
//!    countdown bar always completes and auto-dismisses cleanly (#498).

#[test]
fn contacts_rows_cull_offscreen_before_painting_avatars_477() {
    let modals = include_str!("../src/gui/contacts_feed.rs");
    let start = modals
        .find("ContactsSubTab::Friends | ContactsSubTab::Groups => {")
        .expect("ContactsSubTab::Friends | ContactsSubTab::Groups arm must exist");
    let end = modals[start..]
        .find("ContactsSubTab::FriendRequests")
        .expect("FriendRequests arm follows Friends/Groups");
    let block = &modals[start..start + end];

    let cull_pos = block
        .find("if !more_open && !ui.is_rect_visible(r)")
        .expect("Contacts rows must viewport-cull off-screen items (#477)");
    let avatar_pos = block
        .find("paint_user_avatar(")
        .expect("paint_user_avatar must still render visible contacts");
    assert!(
        cull_pos < avatar_pos,
        "viewport culling must happen before paint_user_avatar so off-screen avatars are not queued (#477)"
    );
}

#[test]
fn floating_toast_never_rewinds_timestamp_on_hover_498() {
    let modals = include_str!("../src/gui/modals.rs");
    let start = modals
        .find("if !super::toast_overlay_allows_standard_toast(is_locked)")
        .expect("floating toast overlay must exist");
    let end = modals[start..]
        .find("pub(super) fn render_phone_lookup_modal(")
        .expect("render_phone_lookup_modal follows toast overlay");
    let block = &modals[start..start + end];

    assert!(
        !block.contains("Duration::from_millis(800)"),
        "floating toast must not rewind/pause its expiry timestamp while hovered (#498)"
    );
    assert!(
        block.contains("if elapsed_ms > lifetime"),
        "floating toast must continue auto-dismissing when lifetime elapses (#498)"
    );
}
