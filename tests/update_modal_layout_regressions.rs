//! Regression tests for Issue #482:
//! The update notification modal's bottom action bar must use `horizontal_wrapped`
//! (never `horizontal` + `Layout::right_to_left` that collides `Bỏ qua bản này`
//! on top of `Xem trên GitHub` when version labels like `v0.2.2-beta` widen the
//! primary button), and `card_w` / notes scroll height must scale responsively
//! to small viewports.

#[test]
fn update_modal_action_bar_wraps_cleanly_without_rtl_overlap() {
    let modals = include_str!("../src/gui/modals.rs");
    let start = modals
        .find("pub(super) fn render_update_notification_modal(")
        .expect("render_update_notification_modal must exist");
    let end = modals[start..]
        .find("if trigger_download {")
        .expect("trigger_download handler follows action bar");
    let modal_block = &modals[start..start + end];

    assert!(
        modal_block.contains("let card_w = (screen.width() - 32.0).max(280.0).min(600.0);"),
        "update modal card_w must scale down cleanly on narrow windows (#482)"
    );

    let bar_start = modal_block
        .find("// 4. Bottom Action Bar")
        .expect("Bottom Action Bar section must exist");
    let bar_block = &modal_block[bar_start..];
    assert!(
        bar_block.contains("ui.horizontal_wrapped("),
        "Bottom Action Bar must use ui.horizontal_wrapped so buttons never overlap (#482)"
    );
    assert!(
        !bar_block.contains("Layout::right_to_left"),
        "Bottom Action Bar must not use Layout::right_to_left which overlaps Xem trên GitHub (#482)"
    );
}
