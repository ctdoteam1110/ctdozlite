//! Images of chat rows far outside the viewport must leave memory without moving the list.

use eframe::egui::{Pos2, Rect};
use std::collections::HashSet;
use zalo_rust::gui::texture_sizes::{
    remember_texture_size, remembered_texture_size, MAX_REMEMBERED_TEXTURE_SIZES,
};
use zalo_rust::gui::{
    drain_frame_touched_textures, is_row_near_viewport, is_row_span_near_viewport,
    keep_local_photo_copy, mark_texture_used, read_local_photo, with_media_fetch_allowed, CHAT_MEDIA_PREFETCH_MARGIN_PX,
    TEXTURE_LRU_BUDGET_BYTES,
};
use zalo_rust::media_resources::ResourceLru;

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
    let dir = tempfile::tempdir().expect("temp dir");
    let original = dir.path().join("sent.png");
    let copy = dir.path().join("thumb_copy.png");
    let photo = |w, h| image::DynamicImage::new_rgb8(w, h);
    photo(30, 20).save(&original).expect("write original");
    keep_local_photo_copy(&copy, &photo(30, 20));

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
