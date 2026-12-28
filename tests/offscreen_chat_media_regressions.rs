//! Images of chat rows far outside the viewport must leave memory without moving the list.

use eframe::egui::{Pos2, Rect};
use std::collections::HashSet;
use zalo_rust::gui::texture_sizes::{
    remember_texture_size, remembered_texture_size, MAX_REMEMBERED_TEXTURE_SIZES,
};
use zalo_rust::gui::{
    drain_frame_touched_textures, is_row_near_viewport, is_row_span_near_viewport,
    chat_preview_size, compute_oa_banner_size, fit_chat_preview, is_outdated_preview, keep_local_photo_copy,
    mark_texture_used, photo_display_size, preview_cache_key, read_local_photo,
    viewer_preview_key, SAVED_PREVIEW_URL, with_media_fetch_allowed, CHAT_MEDIA_PREFETCH_MARGIN_PX,
    TEXTURE_LRU_BUDGET_BYTES,
};
use zalo_rust::account_manager::{account_epoch, set_active_uin};
use zalo_rust::media_resources::ResourceLru;

/// The active account is process-wide, so tests that depend on it take turns.
static ACCOUNT: std::sync::Mutex<()> = std::sync::Mutex::new(());

const THUMB_BYTES: u64 = 720 * 540 * 4;
const ROW_HEIGHT: f32 = 300.0;

#[test]
fn scrolling_a_photo_thread_keeps_texture_memory_near_the_budget() {
    let mut lru = ResourceLru::new(TEXTURE_LRU_BUDGET_BYTES);
    let mut loaded: HashSet<String> = HashSet::new();
    let mut painted: HashSet<String> = HashSet::new();
    let clip = Rect::from_min_max(Pos2::ZERO, Pos2::new(800.0, 900.0));
    let mut peak = 0;
    for frame in 0..400 {
        let scroll = frame as f32 * ROW_HEIGHT;
        // The chat list lays out every row in every frame, visible or not.
        for row in 0..400 {
            let top = row as f32 * ROW_HEIGHT - scroll;
            let near = is_row_near_viewport(top, clip, CHAT_MEDIA_PREFETCH_MARGIN_PX);
            let key = format!("thumb_{row}");
            with_media_fetch_allowed(near, || {
                if near && loaded.insert(key.clone()) {
                    for evicted in lru.insert_until_painted(key.clone(), THUMB_BYTES, &mut painted) {
                        loaded.remove(&evicted);
                    }
                }
                if loaded.contains(&key) {
                    mark_texture_used(&key);
                }
            });
        }
        painted = drain_frame_touched_textures();
        for key in &painted {
            lru.touch(key);
        }
        peak = peak.max(lru.used());
    }
    assert!(
        peak <= TEXTURE_LRU_BUDGET_BYTES + 12 * THUMB_BYTES,
        "{} MB of textures held; off-screen rows must not call mark_texture_used",
        peak / (1024 * 1024)
    );
}

#[test]
fn only_media_of_rows_near_the_viewport_is_protected() {
    with_media_fetch_allowed(false, || {
        mark_texture_used("thumb_far");
        with_media_fetch_allowed(true, || mark_texture_used("thumb_near"));
        mark_texture_used("thumb_far_again");
    });
    mark_texture_used("avt_sidebar");
    let expected: HashSet<String> = ["thumb_near", "avt_sidebar"].map(String::from).into();
    assert_eq!(drain_frame_touched_textures(), expected);
}

#[test]
fn a_tall_row_keeps_its_media_while_any_part_is_near() {
    let clip = Rect::from_min_max(Pos2::new(0.0, 100.0), Pos2::new(800.0, 900.0));
    let margin = CHAT_MEDIA_PREFETCH_MARGIN_PX;
    assert!(!is_row_near_viewport(-3000.0, clip, margin));
    assert!(is_row_span_near_viewport(-3000.0, 3500.0, clip, margin));
    assert!(!is_row_span_near_viewport(-3000.0, 2000.0, clip, margin));
    assert!(!is_row_span_near_viewport(2000.0, 3500.0, clip, margin));
    assert!(is_row_span_near_viewport(200.0, 0.0, clip, margin));
}

#[test]
fn texture_sizes_outlive_their_textures_but_stay_bounded() {
    remember_texture_size("thumb_a", [720, 540]);
    for key in ["call_local_video", "avt_1", "ava_2"] {
        remember_texture_size(key, [64, 64]);
        assert_eq!(remembered_texture_size(key), None);
    }
    remember_texture_size("thumb_tombstone", [1, 1]);
    assert_eq!(remembered_texture_size("thumb_tombstone"), None);
    assert_eq!(remembered_texture_size("thumb_a"), Some([720, 540]));
    for i in 0..MAX_REMEMBERED_TEXTURE_SIZES {
        remember_texture_size(&format!("thumb_{i}"), [10, 10]);
    }
    assert_eq!(remembered_texture_size("thumb_a"), None);
}

#[test]
fn a_sent_photo_can_be_shown_again_after_its_file_is_deleted() {
    let _account = ACCOUNT.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().expect("temp dir");
    let original = dir.path().join("sent.png");
    let copy = dir.path().join("thumb_copy.png");
    let photo = |w, h| image::DynamicImage::new_rgb8(w, h);
    photo(30, 20).save(&original).expect("write original");
    keep_local_photo_copy(&copy, &photo(30, 20), account_epoch());

    // The path is reused for another picture: the copy must not hide it.
    photo(8, 9).save(&original).expect("replace original");
    let size = |bytes: Option<Vec<u8>>| {
        let img = image::load_from_memory(&bytes.expect("photo bytes")).expect("decodable photo");
        (img.width(), img.height())
    };
    assert_eq!(size(read_local_photo(&original, Some(&copy))), (8, 9));

    std::fs::remove_file(&original).expect("delete original");
    assert_eq!(size(read_local_photo(&original, Some(&copy))), (30, 20));
    assert!(read_local_photo(&original, None).is_none());

    // An image file opened without a known URL still finds its saved copy.
    let unnamed = SAVED_PREVIEW_URL.strip_prefix("local://").expect("a local source");
    assert_eq!(size(read_local_photo(unnamed.as_ref(), Some(&copy))), (30, 20));
}

#[test]
fn an_evicted_photo_is_requested_again_when_it_comes_back() {
    let mut lru = ResourceLru::new(2 * THUMB_BYTES);
    let mut painted = HashSet::new();
    let mut evicted = HashSet::new();
    for row in 0..5 {
        painted.clear();
        evicted.extend(lru.insert_until_painted(format!("thumb_{row}"), THUMB_BYTES, &mut painted));
    }
    assert!(evicted.contains("thumb_0"));
    painted.clear();
    let gone = lru.insert_until_painted("thumb_0".to_owned(), THUMB_BYTES, &mut painted);
    assert!(!gone.contains(&"thumb_0".to_owned()), "the photo on screen is never evicted");
}

#[test]
fn chat_previews_are_never_blurrier_than_the_box_they_fill() {
    use zalo_rust::photo_album_layout::{album_grid_width, album_row_plan, album_columns, row_height, row_tile_widths};
    // Widest text area of a bubble.
    const TEXT_W: f32 = 496.0;
    for (w, h) in [(4000, 3000), (3000, 4000), (1920, 1080), (1080, 1920), (900, 900), (3000, 1000)] {
        for ppp in [1.0f32, 1.25, 1.5] {
            let (pw, ph) = chat_preview_size(w, h, ppp);
            assert!(pw <= 720 && ph <= 720);
            let capped = pw.max(ph) == 720;
            let shown = photo_display_size(eframe::egui::vec2(w as f32, h as f32), TEXT_W);
            let sharp = |bw: f32, bh: f32| pw as f32 >= bw * ppp - 1.5 && ph as f32 >= bh * ppp - 1.5;
            let scale = (shown.x / w as f32).min(shown.y / h as f32);
            assert!(
                capped || sharp(w as f32 * scale, h as f32 * scale),
                "{w}x{h} at {ppp}: {pw}x{ph} for a photo of {shown:?}"
            );
            for count in 2..=20 {
                let grid = album_grid_width(count, TEXT_W);
                for cols in album_row_plan(count, album_columns(count)) {
                    for tile_w in row_tile_widths(cols, grid) {
                        assert!(
                            capped || sharp(tile_w, row_height(cols, grid)),
                            "{w}x{h} at {ppp}: {pw}x{ph} in a row of {cols}"
                        );
                    }
                }
            }
            let (bw, bh) = compute_oa_banner_size(w as usize, h as usize, 340.0);
            assert!(capped || sharp(bw, bh), "{w}x{h} at {ppp} as a banner");
        }
    }
}

#[test]
fn chat_previews_keep_their_shape_and_are_not_upscaled() {
    assert_eq!(chat_preview_size(200, 100, 2.0), (200, 100));
    assert_eq!(chat_preview_size(1440, 1080, 1.25), (450, 338));
    assert_eq!(chat_preview_size(1440, 1080, 3.0), (720, 540));
    assert_eq!(chat_preview_size(746, 2238, 1.0), (241, 720), "rounding stays inside the cap");
    assert_eq!(chat_preview_size(1440, 1080, 0.5), chat_preview_size(1440, 1080, 1.0));
    let fitted = fit_chat_preview(image::DynamicImage::new_rgb8(2880, 2160), 1.25);
    assert_eq!((fitted.width(), fitted.height()), (450, 338));
}

#[test]
fn the_viewer_preview_reads_the_same_file_as_the_chat_preview() {
    let key = viewer_preview_key("thumb_abc");
    assert_ne!(key, "thumb_abc");
    assert_eq!(preview_cache_key(&key), preview_cache_key("thumb_abc"));
}

#[test]
fn a_photo_requested_before_an_account_switch_is_not_saved() {
    let _account = ACCOUNT.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().expect("temp dir");
    let copy = dir.path().join("thumb_copy.png");
    let photo = image::DynamicImage::new_rgb8(30, 20);
    set_active_uin("1001");
    let requested = account_epoch();
    set_active_uin("1002");
    keep_local_photo_copy(&copy, &photo, requested);
    assert!(!copy.exists(), "a stale request must not write into the active account's cache");
    keep_local_photo_copy(&copy, &photo, account_epoch());
    assert!(copy.exists());
}

#[test]
fn the_full_size_copy_of_a_sent_photo_is_not_replaced_by_its_preview() {
    let _account = ACCOUNT.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().expect("temp dir");
    let copy = dir.path().join("thumb_copy.png");
    image::DynamicImage::new_rgb8(1600, 1200).save(&copy).expect("full-size copy");
    keep_local_photo_copy(&copy, &image::DynamicImage::new_rgb8(720, 540), account_epoch());
    assert_eq!(image::image_dimensions(&copy).expect("saved copy"), (1600, 1200));
}

#[test]
fn a_preview_that_arrives_after_zooming_in_is_reloaded() {
    assert!(is_outdated_preview("thumb_a", 1.0, 1.5));
    assert!(!is_outdated_preview("thumb_a", 1.5, 1.5));
    assert!(!is_outdated_preview("thumb_a", 1.5, 1.0), "a sharper preview is kept");
    assert!(!is_outdated_preview("thumb_backup_1_a", 1.0, 1.5));
    assert!(!is_outdated_preview("stk_1_2", 1.0, 1.5));
}
