//! Regression tests for Issue #469 (Beta update channel i18n) and Issue #519
//! (extreme aspect-ratio chat photo, video, and quote thumbnails must center-crop via
//! `cover_uv_for` / `cover_uv` instead of stretching when clamped).

use eframe::egui::Vec2;
use zalo_rust::gui::{cover_uv_for, photo_display_size};

#[test]
fn extreme_aspect_ratio_photo_center_crops_without_stretching_519() {
    let wide = Vec2::new(1169.0, 89.0);
    let disp = photo_display_size(wide, 420.0);
    let uv = cover_uv_for(wide.x, wide.y, disp.x / disp.y);
    let rendered_aspect = (wide.x * uv.width()) / (wide.y * uv.height());
    let box_aspect = disp.x / disp.y;
    assert!(
        (rendered_aspect - box_aspect).abs() < 1e-3,
        "wide photo UV must match display box aspect ratio without stretching: rendered={rendered_aspect}, box={box_aspect}"
    );
    assert!(uv.width() < 0.5 && (uv.height() - 1.0).abs() < 1e-5);

    let tall = Vec2::new(90.0, 1200.0);
    let tall_disp = photo_display_size(tall, 420.0);
    let tall_uv = cover_uv_for(tall.x, tall.y, tall_disp.x / tall_disp.y);
    let tall_rendered_aspect = (tall.x * tall_uv.width()) / (tall.y * tall_uv.height());
    assert!(
        (tall_rendered_aspect - (tall_disp.x / tall_disp.y)).abs() < 1e-3,
        "tall photo UV must match display box aspect ratio without stretching"
    );
    assert!(tall_uv.height() < 0.5 && (tall_uv.width() - 1.0).abs() < 1e-5);
}

#[test]
fn messages_thumbnails_apply_cover_uv_whenever_maintain_aspect_ratio_is_false_519() {
    let src = include_str!("../src/gui/messages.rs");
    for (idx, _) in src.match_indices(".maintain_aspect_ratio(false)") {
        let start = idx.saturating_sub(240);
        let snippet = &src[start..idx];
        assert!(
            snippet.contains(".uv(cover_uv_for(") || snippet.contains(".uv(cover_uv("),
            "every .maintain_aspect_ratio(false) thumbnail in messages.rs must apply cover_uv/cover_uv_for (#519):\n{snippet}"
        );
    }
}

#[test]
fn beta_update_channel_toggle_uses_i18n_469() {
    let settings = include_str!("../src/gui/modals/settings.rs");
    assert!(
        settings.contains("lang.settings_update_channel_header()")
            && settings.contains("lang.settings_update_beta_label()")
            && settings.contains("lang.settings_update_beta_desc()"),
        "Settings -> Update beta channel toggle must use i18n keys (#469)"
    );
}
