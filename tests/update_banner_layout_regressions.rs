//! Regression tests for Issue #500:
//! 1. No duplicate in-chat update banner (which overlapped/clipped on narrow windows);
//!    update notifications live cleanly in the custom title bar.
//! 2. On narrow windows (`bar_rect.width() < 760.0`), the custom title bar collapses
//!    the update pill to a compact single-icon button so it never collides with the
//!    app version label.

#[test]
fn update_notification_lives_in_title_bar_and_collapses_to_icon_on_narrow_windows() {
    let ws = include_str!("../src/gui/workspace.rs");
    assert!(
        !ws.contains("Đã có bản cập nhật mới ctdozlite v"),
        "duplicate in-chat update banner must be removed (#500)"
    );

    let gui = include_str!("../src/gui/window_chrome.rs");
    let start = gui
        .find("if title_bar_shows_update_pill(")
        .expect("title_bar_shows_update_pill call must exist");
    let end = gui[start..]
        .find("buttons_left_x = r.rect.left() - 8.0;")
        .expect("buttons_left_x follows update pill");
    let block = &gui[start..start + end];
    assert!(
        block.contains("let icon_only_update = bar_rect.width() < 760.0;"),
        "title bar update pill must collapse to a compact icon button when window is narrow (#500)"
    );
}
