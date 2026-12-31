//! Regression tests for Issue #471: persisting left conversation sidebar width
//! and collapsed state across restarts with safe clamping and legacy JSON defaults.

use zalo_rust::gui::{
    normalize_persisted_sidebar_width, parse_sidebar_settings_json, resolve_sidebar_width,
};

#[test]
fn legacy_settings_json_defaults_sidebar_fields() {
    let (width, collapsed) = parse_sidebar_settings_json("{}").expect("parse empty settings");
    assert_eq!(width, None);
    assert!(!collapsed);
}

#[test]
fn saved_sidebar_settings_roundtrip_from_json() {
    let raw = r#"{"sidebar_width": 360.0, "sidebar_collapsed": true}"#;
    let (width, collapsed) = parse_sidebar_settings_json(raw).expect("parse sidebar settings");
    assert_eq!(width, Some(360.0));
    assert!(collapsed);
}

#[test]
fn resolve_sidebar_width_uses_saved_value_and_clamps_to_narrow_viewport() {
    assert_eq!(resolve_sidebar_width(Some(360.0), 1200.0, 240.0, 420.0), 360.0);
    assert_eq!(resolve_sidebar_width(Some(410.0), 700.0, 200.0, 300.0), 300.0);
    assert_eq!(resolve_sidebar_width(Some(120.0), 1200.0, 240.0, 420.0), 240.0);
}

#[test]
fn resolve_sidebar_width_falls_back_to_30_percent_for_missing_or_invalid_values() {
    assert_eq!(resolve_sidebar_width(None, 1000.0, 240.0, 420.0), 300.0);
    assert_eq!(resolve_sidebar_width(Some(f32::NAN), 1000.0, 240.0, 420.0), 300.0);
    assert_eq!(resolve_sidebar_width(Some(f32::INFINITY), 1000.0, 240.0, 420.0), 300.0);
    assert_eq!(resolve_sidebar_width(Some(0.0), 1000.0, 240.0, 420.0), 300.0);
    assert_eq!(resolve_sidebar_width(Some(-50.0), 1000.0, 240.0, 420.0), 300.0);
}

#[test]
fn normalize_persisted_sidebar_width_rounds_clamps_and_rejects_invalid() {
    assert_eq!(normalize_persisted_sidebar_width(359.6, 240.0, 420.0), Some(360.0));
    assert_eq!(normalize_persisted_sidebar_width(500.0, 240.0, 420.0), Some(420.0));
    assert_eq!(normalize_persisted_sidebar_width(f32::NAN, 240.0, 420.0), None);
    assert_eq!(normalize_persisted_sidebar_width(0.0, 240.0, 420.0), None);
}
