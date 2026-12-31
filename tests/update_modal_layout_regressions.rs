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

#[test]
fn update_modal_wrapped_action_buttons_never_overlap_across_viewport_widths() {
    use eframe::egui::{self, Pos2, Rect, RichText, Vec2};

    for viewport_w in [480.0_f32, 560.0, 600.0, 1020.0] {
        let ctx = egui::Context::default();
        let card_w = (viewport_w - 32.0).max(280.0).min(600.0);
        let inner_w = card_w - 44.0;
        let mut rects: Vec<Rect> = Vec::new();

        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(viewport_w, 700.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            egui::Area::new(egui::Id::new(("test_update_card", viewport_w as u32)))
                .fixed_pos(Pos2::new(16.0, 16.0))
                .show(ui.ctx(), |ui| {
                    ui.set_width(inner_w);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        for (label, min_w) in [
                            ("Cập nhật ngay (v0.2.2-beta)", 168.0_f32),
                            ("Xem trên GitHub", 134.0),
                            ("Bỏ qua bản này", 104.0),
                            ("Để sau", 68.0),
                        ] {
                            let resp = ui.add(
                                egui::Button::new(RichText::new(label).size(12.2))
                                    .min_size(Vec2::new(min_w, 36.0)),
                            );
                            rects.push(resp.rect);
                        }
                    });
                });
        });
        output.textures_delta.clear();

        assert_eq!(rects.len(), 4);
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                assert!(
                    !rects[i].intersects(rects[j]),
                    "viewport {viewport_w}px: button {i} ({:?}) overlapped button {j} ({:?})",
                    rects[i],
                    rects[j]
                );
            }
        }
    }
}
