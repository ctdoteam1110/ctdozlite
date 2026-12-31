//! Regression tests for Issue #473: Contacts and Feed active sidebar nav colors
//! must follow the active theme palette and custom primary color with WCAG AA contrast.

use std::fs::File;
use std::path::PathBuf;

use eframe::egui::Color32;
use zalo_rust::gui::contacts_active_nav_colors_for_theme;
use zalo_rust::theme_plugin::ThemePluginManifest;

const HARDCODED_DARK_BLUE: Color32 = Color32::from_rgb(28, 56, 98);
const HARDCODED_LIGHT_BLUE: Color32 = Color32::from_rgb(229, 241, 255);

fn relative_luminance(c: Color32) -> f32 {
    let channel = |v: u8| -> f32 {
        let vf = v as f32 / 255.0;
        if vf <= 0.04045 {
            vf / 12.92
        } else {
            ((vf + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

fn contrast_ratio(c1: Color32, c2: Color32) -> f32 {
    let l1 = relative_luminance(c1);
    let l2 = relative_luminance(c2);
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

fn load_cyberpunk_neon_manifest() -> ThemePluginManifest {
    let zip_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("registry")
        .join("packages")
        .join("cyberpunk-neon.zip");
    let file = File::open(&zip_path).expect("open cyberpunk-neon.zip");
    let mut archive = zip::ZipArchive::new(file).expect("read cyberpunk-neon zip archive");
    let entry = archive
        .by_name("theme.json")
        .expect("find theme.json in cyberpunk-neon.zip");
    serde_json::from_reader(entry).expect("parse cyberpunk-neon theme.json")
}

#[test]
fn active_nav_colors_follow_theme_and_meet_wcag_aa() {
    let cyberpunk = load_cyberpunk_neon_manifest();

    let default_dark = contacts_active_nav_colors_for_theme(true, None, None);
    let default_light = contacts_active_nav_colors_for_theme(false, None, None);
    let neon_dark = contacts_active_nav_colors_for_theme(true, Some(&cyberpunk), None);
    let neon_light = contacts_active_nav_colors_for_theme(false, Some(&cyberpunk), None);
    let custom_dark = contacts_active_nav_colors_for_theme(true, None, Some("#059669"));
    let custom_light = contacts_active_nav_colors_for_theme(false, None, Some("#059669"));

    for (name, (bg, border, icon, label)) in [
        ("default_dark", default_dark),
        ("default_light", default_light),
        ("cyberpunk_neon_dark", neon_dark),
        ("cyberpunk_neon_light", neon_light),
        ("custom_primary_dark", custom_dark),
        ("custom_primary_light", custom_light),
    ] {
        assert!(
            border.a() > 0 && border != Color32::TRANSPARENT,
            "{name}: active border must be visible"
        );
        assert!(
            icon.a() > 0 && icon != Color32::TRANSPARENT,
            "{name}: active icon must be visible"
        );
        let ratio = contrast_ratio(label, bg);
        assert!(
            ratio >= 4.5,
            "{name}: label {label:?} on bg {bg:?} contrast {ratio:.2} < 4.5"
        );
    }

    assert_ne!(
        default_dark.0, HARDCODED_DARK_BLUE,
        "default dark must use palette bg_selected rather than hardcoded (28, 56, 98)"
    );
    assert_eq!(default_dark.0, Color32::from_rgb(31, 52, 77));
    assert_eq!(default_light.0, HARDCODED_LIGHT_BLUE);
    assert_ne!(
        default_light.3,
        Color32::WHITE,
        "light mode must not draw white label text on pale blue"
    );

    assert_eq!(
        neon_dark.0,
        Color32::from_rgb(0x32, 0x1C, 0x5E),
        "plugin explicit bg_selected must be preserved when custom_primary is None"
    );
    assert_eq!(
        neon_light.0,
        Color32::from_rgb(0xFC, 0xE7, 0xF3),
        "plugin explicit light bg_selected must be preserved when custom_primary is None"
    );
    assert_ne!(neon_dark.0, HARDCODED_DARK_BLUE);
    assert_ne!(neon_light.0, HARDCODED_LIGHT_BLUE);
    assert_ne!(neon_dark.0, default_dark.0);
    assert_ne!(neon_light.0, default_light.0);
    assert_ne!(neon_dark.1, default_dark.1);
    assert_ne!(neon_light.1, default_light.1);
    assert_ne!(neon_dark.2, default_dark.2);
    assert_ne!(neon_light.2, default_light.2);

    assert_ne!(custom_dark.0, HARDCODED_DARK_BLUE);
    assert_ne!(custom_light.0, HARDCODED_LIGHT_BLUE);
    assert_ne!(custom_dark.0, default_dark.0);
    assert_ne!(custom_light.0, default_light.0);
    assert_ne!(custom_dark.1, default_dark.1);
    assert_ne!(custom_light.1, default_light.1);
    assert_ne!(custom_dark.2, default_dark.2);
    assert_ne!(custom_light.2, default_light.2);
    assert!(
        custom_dark.0.g() > custom_dark.0.b(),
        "custom #059669 dark bg_selected must tint green, got {:?}",
        custom_dark.0
    );
    assert!(
        custom_light.0.g() > custom_light.0.r(),
        "custom #059669 light bg_selected must tint green, got {:?}",
        custom_light.0
    );
}

#[test]
fn modals_has_no_hardcoded_contacts_active_blue() {
    for rel in ["modals.rs", "modals/settings.rs", "contacts_feed.rs"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("gui")
            .join(rel);
        let source = std::fs::read_to_string(&path).expect("read gui source");
        assert!(
            !source.contains("Color32::from_rgb(28, 56, 98)"),
            "src/gui/{rel} must not contain hardcoded dark active blue (28, 56, 98)"
        );
        assert!(
            !source.contains("Color32::from_rgb(229, 241, 255)"),
            "src/gui/{rel} must not contain hardcoded light active blue (229, 241, 255)"
        );
    }
}
