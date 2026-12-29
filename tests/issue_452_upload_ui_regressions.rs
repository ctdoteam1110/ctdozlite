//! Regression tests for issue #452 / #448 / #414(1):
//! upload progress math, FluentFlyout rounded-rect perimeter sampling,
//! unified composer attachment reserve height, and status center subtitles.

use eframe::egui::{Pos2, Rect};
use zalo_rust::chat::upload_progress_fraction;
use zalo_rust::gui::{
    compute_pending_attachments_reserve, format_upload_progress_subtitle,
    rounded_rect_perimeter_points, PENDING_ATTACHMENTS_EXTRA_HEIGHT,
};

fn distance_to_rounded_rect_border(pt: Pos2, rect: Rect, radius: f32) -> f32 {
    let r = radius
        .max(0.0)
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5);
    let inner = rect.shrink(r);
    let clamped = Pos2::new(
        pt.x.max(inner.left()).min(inner.right()),
        pt.y.max(inner.top()).min(inner.bottom()),
    );
    (clamped.distance(pt) - r).abs()
}

#[test]
fn upload_progress_fraction_handles_edges_and_finalizing() {
    assert_eq!(upload_progress_fraction(0, 0, false), 0.0);
    assert!((upload_progress_fraction(50, 100, false) - 0.5).abs() < 1e-5);
    assert!((upload_progress_fraction(100, 100, false) - 0.95).abs() < 1e-5);
    assert!((upload_progress_fraction(250, 100, false) - 0.95).abs() < 1e-5);
    assert!((upload_progress_fraction(100, 100, true) - 0.96).abs() < 1e-5);
    assert!((upload_progress_fraction(0, 100, true) - 0.96).abs() < 1e-5);
}

#[test]
fn rounded_rect_perimeter_points_trace_clockwise_on_border() {
    let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), [46.0, 46.0].into());
    assert!(rounded_rect_perimeter_points(rect, 8.0, 0.0).is_empty());

    for (rad, frac) in [(0.0, 0.5), (8.0, 0.25), (8.0, 0.72), (8.0, 1.0), (23.0, 0.8)] {
        let pts = rounded_rect_perimeter_points(rect, rad, frac);
        assert!(pts.len() >= 2, "expected polyline for rad={rad}, frac={frac}");
        assert!(
            pts[0].distance(Pos2::new(rect.center().x, rect.top())) < 0.05,
            "perimeter stroke must start at top-center"
        );
        for p in &pts {
            let err = distance_to_rounded_rect_border(*p, rect, rad);
            assert!(
                err <= 0.15,
                "point {p:?} drifted {err}px from rounded rect border (rad={rad})"
            );
        }
    }

    let quarter = rounded_rect_perimeter_points(rect, 8.0, 0.25);
    assert!(
        quarter.last().expect("endpoint").x > rect.center().x,
        "clockwise 25% stroke must sweep toward the right edge first"
    );
}

#[test]
fn pending_attachments_reserve_covers_unified_tray_height() {
    assert_eq!(compute_pending_attachments_reserve(0), 0.0);
    for n in [1usize, 5, 50] {
        let h = compute_pending_attachments_reserve(n);
        assert_eq!(h, PENDING_ATTACHMENTS_EXTRA_HEIGHT);
        assert!(h >= 114.0, "reserve {h} too small for unified attachment tray");
    }
}

#[test]
fn upload_progress_subtitle_formats_bytes_batch_and_finalizing() {
    let single = format_upload_progress_subtitle(512 * 1024, 1024 * 1024, false, 0, 1);
    assert!(single.contains("50%"), "got: {single}");
    assert!(!single.contains("1/1"), "single item must omit batch counter: {single}");

    let batch = format_upload_progress_subtitle(1024 * 1024, 4 * 1024 * 1024, false, 1, 3);
    assert!(batch.contains("25%"), "got: {batch}");
    assert!(batch.contains("2/3"), "got: {batch}");

    let fin = format_upload_progress_subtitle(1024, 1024, true, 0, 2);
    assert!(fin.contains("hoàn tất") && fin.contains("1/2"), "got: {fin}");
}
