//! Regression tests for Windows system-tray OpenGL render suppression and parked/idle texture release.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, FontId, Pos2, TextureHandle, TextureOptions};
use zalo_rust::app_lock::AppLockConfig;
use zalo_rust::gui::{
    apply_doc_preview_ready, decide_hidden_ui_pass, image_viewer_should_request_hd,
    invalidate_missing_hd_tex_key, parked_logic_wakeup_interval, rebuild_doc_preview_thumb,
    release_parked_texture_stores, should_lock_while_parked, should_request_paint_while_parked,
    shrink_idle_texture_stores, DocPreviewStores, HiddenUiPassAction, IdleTextureStores,
    ParkedTextureStores, VideoFrameMailbox,
};
use zalo_rust::media_resources::ResourceLru;
use zalo_rust::mem_compact::{BoundedCache, CompressedTextCache};

#[allow(dead_code)]
#[path = "../src/gui/color_emoji.rs"]
mod color_emoji;

const GUI_SRC: &str = include_str!("../src/gui.rs");

fn dummy_texture(ctx: &egui::Context, name: &str) -> TextureHandle {
    let img = egui::ColorImage::filled([2, 2], Color32::WHITE);
    ctx.load_texture(name, img, TextureOptions::LINEAR)
}

fn sample_png_bytes() -> Box<[u8]> {
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([0x33, 0x66, 0x99, 0xff]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    cursor.into_inner().into_boxed_slice()
}

#[test]
fn hidden_ui_pass_suppresses_repeated_paint_and_rearms_logic_wakeup_when_parked() {
    let mut flush_pending = false;
    let mut hidden_pass_asked = true;

    for tick in 0..5 {
        let urgent = tick == 2;
        let action = decide_hidden_ui_pass(
            true,
            10.0,
            10.0,
            true,
            &mut flush_pending,
            urgent,
            &mut hidden_pass_asked,
        );
        assert_eq!(
            action,
            HiddenUiPassAction::ScheduleParkedLogicWakeup,
            "parked tray must arm logic-only wakeup without RequestPaintWhileHidden on tick {tick}"
        );
        assert!(!hidden_pass_asked);
        assert!(!flush_pending);
    }

    assert_eq!(parked_logic_wakeup_interval(30), Duration::from_secs(30));
    assert_eq!(parked_logic_wakeup_interval(5), Duration::from_secs(5));
    assert_eq!(parked_logic_wakeup_interval(0), Duration::from_secs(1));
}

#[test]
fn hidden_ui_pass_flushes_parked_textures_once_then_schedules_logic_wakeup() {
    let mut flush_pending = true;
    let mut hidden_pass_asked = false;

    let first = decide_hidden_ui_pass(
        true,
        10.0,
        10.0,
        true,
        &mut flush_pending,
        false,
        &mut hidden_pass_asked,
    );
    assert_eq!(first, HiddenUiPassAction::RequestPaintWhileHidden);
    assert!(!flush_pending);
    assert!(!hidden_pass_asked);

    let second = decide_hidden_ui_pass(
        true,
        10.0,
        10.0,
        true,
        &mut flush_pending,
        false,
        &mut hidden_pass_asked,
    );
    assert_eq!(second, HiddenUiPassAction::ScheduleParkedLogicWakeup);
    assert!(!should_request_paint_while_parked(
        &mut flush_pending,
        &mut hidden_pass_asked
    ));
}

#[test]
fn hidden_ui_pass_non_parked_keeps_heartbeat_and_urgent_wakeup() {
    let mut flush_pending = false;
    let mut hidden_pass_asked = false;

    assert_eq!(
        decide_hidden_ui_pass(
            false,
            10.0,
            10.0,
            false,
            &mut flush_pending,
            false,
            &mut hidden_pass_asked,
        ),
        HiddenUiPassAction::Skip
    );
    assert_eq!(
        decide_hidden_ui_pass(
            true,
            11.0,
            10.0,
            false,
            &mut flush_pending,
            false,
            &mut hidden_pass_asked,
        ),
        HiddenUiPassAction::Skip
    );

    assert_eq!(
        decide_hidden_ui_pass(
            true,
            10.0,
            10.0,
            false,
            &mut flush_pending,
            false,
            &mut hidden_pass_asked,
        ),
        HiddenUiPassAction::RequestPaintWhileHidden
    );
    assert!(hidden_pass_asked);

    assert_eq!(
        decide_hidden_ui_pass(
            true,
            10.0,
            10.0,
            false,
            &mut flush_pending,
            false,
            &mut hidden_pass_asked,
        ),
        HiddenUiPassAction::ScheduleHeartbeat
    );
    assert!(!hidden_pass_asked);

    hidden_pass_asked = true;
    assert_eq!(
        decide_hidden_ui_pass(
            true,
            10.0,
            10.0,
            false,
            &mut flush_pending,
            true,
            &mut hidden_pass_asked,
        ),
        HiddenUiPassAction::RequestPaintWhileHidden
    );
    assert!(hidden_pass_asked);
}

#[test]
fn shrink_idle_texture_stores_clears_inactive_maps_docs_and_video_frames() {
    let ctx = egui::Context::default();
    let mut sticker_textures = HashMap::new();
    let mut texture_lru = ResourceLru::new(1024 * 1024);
    let mut last_frame_textures = HashSet::new();

    sticker_textures.insert("old_photo".into(), dummy_texture(&ctx, "old_photo"));
    texture_lru.insert_until_painted("old_photo".into(), 4096, &mut last_frame_textures);
    last_frame_textures.remove("old_photo");

    sticker_textures.insert(
        "visible_avatar".into(),
        dummy_texture(&ctx, "visible_avatar"),
    );
    texture_lru.insert_until_painted("visible_avatar".into(), 2048, &mut last_frame_textures);

    let mut map_textures = HashMap::new();
    map_textures.insert("tile_1".into(), dummy_texture(&ctx, "tile_1"));
    let mut doc_viewer_textures = Some(("doc_1".to_string(), vec![dummy_texture(&ctx, "page_0")]));

    let video_frames = VideoFrameMailbox::default();
    video_frames.insert_frame_for_test(
        "call_remote_video",
        egui::ColorImage::filled([4, 4], Color32::RED),
    );

    shrink_idle_texture_stores(
        IdleTextureStores {
            sticker_textures: &mut sticker_textures,
            texture_lru: &mut texture_lru,
            last_frame_textures: &mut last_frame_textures,
            map_textures: &mut map_textures,
            doc_viewer_textures: &mut doc_viewer_textures,
            video_frames: &video_frames,
            map_viewer_open: true,
            doc_viewer_open: true,
            active_call: true,
        },
        2048,
    );
    assert!(!sticker_textures.contains_key("old_photo"));
    assert!(sticker_textures.contains_key("visible_avatar"));
    assert_eq!(map_textures.len(), 1);
    assert!(doc_viewer_textures.is_some());
    assert_eq!(video_frames.frame_count(), 1);

    shrink_idle_texture_stores(
        IdleTextureStores {
            sticker_textures: &mut sticker_textures,
            texture_lru: &mut texture_lru,
            last_frame_textures: &mut last_frame_textures,
            map_textures: &mut map_textures,
            doc_viewer_textures: &mut doc_viewer_textures,
            video_frames: &video_frames,
            map_viewer_open: false,
            doc_viewer_open: false,
            active_call: false,
        },
        2048,
    );
    assert!(map_textures.is_empty());
    assert!(doc_viewer_textures.is_none());
    assert_eq!(video_frames.frame_count(), 0);
}

#[test]
fn release_parked_texture_stores_clears_all_temporary_caches_and_queues_gl_frees() {
    let ctx = egui::Context::default();
    let mut sticker_textures = HashMap::new();
    let mut texture_lru = ResourceLru::new(1024 * 1024);
    let mut last_frame_textures = HashSet::new();
    let mut loading_stickers = HashSet::new();

    sticker_textures.insert(
        "pinned_last_frame".into(),
        dummy_texture(&ctx, "pinned_last_frame"),
    );
    texture_lru.insert_until_painted("pinned_last_frame".into(), 8192, &mut last_frame_textures);
    assert!(last_frame_textures.contains("pinned_last_frame"));

    let mut pending_texture_uploads = VecDeque::new();
    loading_stickers.insert("queued_img".into());
    pending_texture_uploads.push_back((
        "queued_img".into(),
        egui::ColorImage::filled([4, 4], Color32::BLUE),
    ));

    let mut map_textures = HashMap::new();
    map_textures.insert("map_1".into(), dummy_texture(&ctx, "map_1"));
    let mut doc_viewer_textures = Some(("doc_9".to_string(), vec![dummy_texture(&ctx, "doc_p0")]));
    let mut doc_preview_thumbs = BoundedCache::new(6, 3 * 1024 * 1024);
    doc_preview_thumbs.insert("doc_9".into(), (dummy_texture(&ctx, "thumb_9"), 1), 16);
    let mut doc_previews = CompressedTextCache::new(32, 1024 * 1024);
    doc_previews.insert("doc_9".into(), "Preview text without blob");
    let doc_preview_blobs = BoundedCache::new(4, 4 * 1024 * 1024);

    let mut qr_texture = Some(dummy_texture(&ctx, "qr"));
    let video_frames = VideoFrameMailbox::default();
    video_frames.insert_frame_for_test(
        "call_local_video",
        egui::ColorImage::filled([4, 4], Color32::GREEN),
    );

    let mut seed_output = ctx.run_ui(egui::RawInput::default(), |_| {});
    seed_output.textures_delta.clear();

    let dropped_first = release_parked_texture_stores(ParkedTextureStores {
        sticker_textures: &mut sticker_textures,
        texture_lru: &mut texture_lru,
        last_frame_textures: &mut last_frame_textures,
        loading_stickers: &mut loading_stickers,
        pending_texture_uploads: &mut pending_texture_uploads,
        map_textures: &mut map_textures,
        doc_viewer_textures: &mut doc_viewer_textures,
        doc_preview_thumbs: &mut doc_preview_thumbs,
        doc_previews: &mut doc_previews,
        doc_preview_blobs: &doc_preview_blobs,
        qr_texture: &mut qr_texture,
        video_frames: &video_frames,
        is_logged_in: true,
        active_call: false,
    });
    assert!(dropped_first);
    assert!(sticker_textures.is_empty());
    assert_eq!(texture_lru.used(), 0);
    assert!(last_frame_textures.is_empty());
    assert!(pending_texture_uploads.is_empty());
    assert!(!loading_stickers.contains("queued_img"));
    assert!(map_textures.is_empty());
    assert!(doc_viewer_textures.is_none());
    assert!(doc_preview_thumbs.is_empty());
    assert!(
        !doc_previews.contains_key("doc_9"),
        "doc preview without retained blobs must be invalidated when its thumbnail is cleared"
    );
    assert!(qr_texture.is_none());
    assert_eq!(video_frames.frame_count(), 0);

    let mut flush_output = ctx.run_ui(egui::RawInput::default(), |_| {});
    assert!(
        !flush_output.textures_delta.free.is_empty(),
        "dropping parked TextureHandles must queue textures_delta.free for OpenGL deletion"
    );
    flush_output.textures_delta.clear();

    let dropped_second = release_parked_texture_stores(ParkedTextureStores {
        sticker_textures: &mut sticker_textures,
        texture_lru: &mut texture_lru,
        last_frame_textures: &mut last_frame_textures,
        loading_stickers: &mut loading_stickers,
        pending_texture_uploads: &mut pending_texture_uploads,
        map_textures: &mut map_textures,
        doc_viewer_textures: &mut doc_viewer_textures,
        doc_preview_thumbs: &mut doc_preview_thumbs,
        doc_previews: &mut doc_previews,
        doc_preview_blobs: &doc_preview_blobs,
        qr_texture: &mut qr_texture,
        video_frames: &video_frames,
        is_logged_in: true,
        active_call: false,
    });
    assert!(!dropped_second);
}

#[test]
fn release_parked_texture_stores_protects_active_call_textures_while_evicting_non_call_textures() {
    let ctx = egui::Context::default();
    let mut sticker_textures = HashMap::new();
    let mut texture_lru = ResourceLru::new(1024 * 1024);
    let mut last_frame_textures = HashSet::new();
    let mut loading_stickers = HashSet::new();
    let mut pending_texture_uploads: VecDeque<(String, egui::ColorImage)> = VecDeque::new();
    let mut map_textures = HashMap::new();
    let mut doc_viewer_textures = None;
    let mut doc_preview_thumbs = BoundedCache::new(6, 3 * 1024 * 1024);
    let mut doc_previews = CompressedTextCache::new(32, 1024 * 1024);
    let doc_preview_blobs = BoundedCache::new(4, 4 * 1024 * 1024);
    let mut qr_texture = None;
    let video_frames = VideoFrameMailbox::default();

    sticker_textures.insert(
        "call_remote_video".into(),
        dummy_texture(&ctx, "call_remote_video"),
    );
    texture_lru.insert_until_painted("call_remote_video".into(), 4096, &mut last_frame_textures);
    sticker_textures.insert(
        "call_local_video".into(),
        dummy_texture(&ctx, "call_local_video"),
    );
    texture_lru.insert_until_painted("call_local_video".into(), 2048, &mut last_frame_textures);
    sticker_textures.insert("thumb_chat_1".into(), dummy_texture(&ctx, "thumb_chat_1"));
    texture_lru.insert_until_painted("thumb_chat_1".into(), 8192, &mut last_frame_textures);

    let dropped_first = release_parked_texture_stores(ParkedTextureStores {
        sticker_textures: &mut sticker_textures,
        texture_lru: &mut texture_lru,
        last_frame_textures: &mut last_frame_textures,
        loading_stickers: &mut loading_stickers,
        pending_texture_uploads: &mut pending_texture_uploads,
        map_textures: &mut map_textures,
        doc_viewer_textures: &mut doc_viewer_textures,
        doc_preview_thumbs: &mut doc_preview_thumbs,
        doc_previews: &mut doc_previews,
        doc_preview_blobs: &doc_preview_blobs,
        qr_texture: &mut qr_texture,
        video_frames: &video_frames,
        is_logged_in: true,
        active_call: true,
    });
    assert!(dropped_first, "non-call chat thumbnail must be dropped");
    assert!(
        sticker_textures.contains_key("call_remote_video"),
        "active call remote video texture must stay protected"
    );
    assert!(
        sticker_textures.contains_key("call_local_video"),
        "active call local preview texture must stay protected"
    );
    assert!(
        !sticker_textures.contains_key("thumb_chat_1"),
        "non-call texture must be evicted"
    );
    assert_eq!(texture_lru.used(), 4096 + 2048);

    // Repeating park cleanup while only protected call textures remain must not report a drop.
    let dropped_second = release_parked_texture_stores(ParkedTextureStores {
        sticker_textures: &mut sticker_textures,
        texture_lru: &mut texture_lru,
        last_frame_textures: &mut last_frame_textures,
        loading_stickers: &mut loading_stickers,
        pending_texture_uploads: &mut pending_texture_uploads,
        map_textures: &mut map_textures,
        doc_viewer_textures: &mut doc_viewer_textures,
        doc_preview_thumbs: &mut doc_preview_thumbs,
        doc_previews: &mut doc_previews,
        doc_preview_blobs: &doc_preview_blobs,
        qr_texture: &mut qr_texture,
        video_frames: &video_frames,
        is_logged_in: true,
        active_call: true,
    });
    assert!(!dropped_second);
    assert_eq!(sticker_textures.len(), 2);
}

#[test]
fn doc_preview_thumbs_recover_from_blobs_or_invalidate_previews_across_park() {
    let ctx = egui::Context::default();
    let mut doc_previews = CompressedTextCache::new(32, 1024 * 1024);
    let mut doc_preview_blobs: BoundedCache<String, Vec<Box<[u8]>>> =
        BoundedCache::new(2, 4 * 1024 * 1024);
    let mut doc_preview_thumbs = BoundedCache::new(6, 3 * 1024 * 1024);
    let mut doc_preview_loading = HashSet::new();
    let mut doc_preview_errors = HashMap::new();
    let png = sample_png_bytes();

    // Doc A has retained page blobs; Doc B has thumbnail only (blob already evicted); Doc C is text-only.
    doc_previews.insert("doc_a".into(), "PDF A text");
    doc_preview_blobs.insert("doc_a".into(), vec![png.clone(), png.clone()], png.len() * 2);
    doc_preview_thumbs.insert("doc_a".into(), (dummy_texture(&ctx, "thumb_a"), 2), 16);

    doc_previews.insert("doc_b".into(), "PDF B text");
    doc_preview_thumbs.insert("doc_b".into(), (dummy_texture(&ctx, "thumb_b"), 1), 16);

    doc_previews.insert("doc_c".into(), "Plain text file");

    let mut sticker_textures = HashMap::new();
    let mut texture_lru = ResourceLru::new(1024 * 1024);
    let mut last_frame_textures = HashSet::new();
    let mut loading_stickers = HashSet::new();
    let mut pending_texture_uploads: VecDeque<(String, egui::ColorImage)> = VecDeque::new();
    let mut map_textures = HashMap::new();
    let mut doc_viewer_textures = None;
    let mut qr_texture = None;
    let video_frames = VideoFrameMailbox::default();

    let dropped = release_parked_texture_stores(ParkedTextureStores {
        sticker_textures: &mut sticker_textures,
        texture_lru: &mut texture_lru,
        last_frame_textures: &mut last_frame_textures,
        loading_stickers: &mut loading_stickers,
        pending_texture_uploads: &mut pending_texture_uploads,
        map_textures: &mut map_textures,
        doc_viewer_textures: &mut doc_viewer_textures,
        doc_preview_thumbs: &mut doc_preview_thumbs,
        doc_previews: &mut doc_previews,
        doc_preview_blobs: &doc_preview_blobs,
        qr_texture: &mut qr_texture,
        video_frames: &video_frames,
        is_logged_in: true,
        active_call: false,
    });
    assert!(dropped);
    assert!(doc_preview_thumbs.is_empty());
    assert!(
        doc_previews.contains_key("doc_a"),
        "doc with retained blobs stays cached so its thumbnail rebuilds on restore"
    );
    assert!(
        !doc_previews.contains_key("doc_b"),
        "doc without retained blobs must be invalidated so render_doc_card can refetch"
    );
    assert!(
        doc_previews.contains_key("doc_c"),
        "text-only doc without thumbnail stays cached"
    );

    // On restore, doc_a rebuilds its thumbnail directly from doc_preview_blobs.
    assert!(rebuild_doc_preview_thumb(
        &ctx,
        "doc_a",
        &mut doc_preview_thumbs,
        &mut doc_preview_blobs,
        &mut doc_previews,
    ));
    assert_eq!(doc_preview_thumbs.get(&"doc_a".to_string()).unwrap().1, 2);

    // Parked DocPreviewReady with retained blobs defers GPU upload without stranding the card.
    apply_doc_preview_ready(
        &ctx,
        DocPreviewStores {
            doc_previews: &mut doc_previews,
            doc_preview_blobs: &mut doc_preview_blobs,
            doc_preview_thumbs: &mut doc_preview_thumbs,
            doc_preview_loading: &mut doc_preview_loading,
            doc_preview_errors: &mut doc_preview_errors,
        },
        "doc_parked_with_blob",
        "Parked PDF",
        Some(egui::ColorImage::filled([4, 4], Color32::WHITE)),
        vec![png.clone()],
        true,
    );
    assert!(!doc_preview_thumbs.contains_key(&"doc_parked_with_blob".to_string()));
    assert!(doc_previews.contains_key("doc_parked_with_blob"));
    assert!(rebuild_doc_preview_thumb(
        &ctx,
        "doc_parked_with_blob",
        &mut doc_preview_thumbs,
        &mut doc_preview_blobs,
        &mut doc_previews,
    ));

    // Parked DocPreviewReady with a thumbnail but no retained page blobs must not cache text-only state.
    apply_doc_preview_ready(
        &ctx,
        DocPreviewStores {
            doc_previews: &mut doc_previews,
            doc_preview_blobs: &mut doc_preview_blobs,
            doc_preview_thumbs: &mut doc_preview_thumbs,
            doc_preview_loading: &mut doc_preview_loading,
            doc_preview_errors: &mut doc_preview_errors,
        },
        "doc_parked_no_blob",
        "Parked without blobs",
        Some(egui::ColorImage::filled([4, 4], Color32::WHITE)),
        Vec::new(),
        true,
    );
    assert!(
        !doc_previews.contains_key("doc_parked_no_blob"),
        "discarded parked thumbnail without blobs must leave doc_previews empty so card can refetch"
    );

    // If a parked DocPreviewReady evicts an older blob whose thumbnail is missing, invalidate its preview too.
    doc_preview_thumbs.clear();
    apply_doc_preview_ready(
        &ctx,
        DocPreviewStores {
            doc_previews: &mut doc_previews,
            doc_preview_blobs: &mut doc_preview_blobs,
            doc_preview_thumbs: &mut doc_preview_thumbs,
            doc_preview_loading: &mut doc_preview_loading,
            doc_preview_errors: &mut doc_preview_errors,
        },
        "doc_evictor",
        "Evicts doc_a blob",
        Some(egui::ColorImage::filled([4, 4], Color32::WHITE)),
        vec![png],
        true,
    );
    assert!(
        !doc_preview_blobs.contains_key(&"doc_a".to_string()),
        "bounded 2-entry blob cache should have evicted doc_a"
    );
    assert!(
        !doc_previews.contains_key("doc_a"),
        "evicting doc_a's blob while its thumbnail is absent must invalidate doc_previews"
    );
}

#[test]
fn image_viewer_hd_key_invalidates_on_park_and_reloads_independently_of_thumbnail() {
    let ctx = egui::Context::default();
    let mut sticker_textures = HashMap::new();
    let mut loading_stickers = HashSet::new();
    let failed_stickers = HashMap::new();
    let now = Instant::now();

    let hd_key = "hd_photo_1".to_string();
    let thumb_key = "thumb_photo_1".to_string();
    sticker_textures.insert(hd_key.clone(), dummy_texture(&ctx, &hd_key));
    sticker_textures.insert(thumb_key.clone(), dummy_texture(&ctx, &thumb_key));

    let mut viewer_hd_key = Some(hd_key.clone());
    assert!(!invalidate_missing_hd_tex_key(
        &mut viewer_hd_key,
        &sticker_textures
    ));
    assert!(!image_viewer_should_request_hd(
        viewer_hd_key.as_deref(),
        "https://cdn.example.invalid/photo.jpg",
        &sticker_textures,
        &loading_stickers,
        &failed_stickers,
        now,
    ));

    // Park releases textures -> HD key must be invalidated.
    sticker_textures.clear();
    assert!(invalidate_missing_hd_tex_key(
        &mut viewer_hd_key,
        &sticker_textures
    ));
    assert!(viewer_hd_key.is_none());

    // After restore, even if the thumbnail is already loaded or currently loading,
    // the viewer must still request the missing HD texture independently.
    sticker_textures.insert(thumb_key.clone(), dummy_texture(&ctx, &thumb_key));
    loading_stickers.insert(thumb_key);
    assert!(image_viewer_should_request_hd(
        viewer_hd_key.as_deref(),
        "https://cdn.example.invalid/photo.jpg",
        &sticker_textures,
        &loading_stickers,
        &failed_stickers,
        now,
    ));

    // Once HD request is in-flight, do not re-request it every frame.
    viewer_hd_key = Some(hd_key.clone());
    loading_stickers.insert(hd_key);
    assert!(!image_viewer_should_request_hd(
        viewer_hd_key.as_deref(),
        "https://cdn.example.invalid/photo.jpg",
        &sticker_textures,
        &loading_stickers,
        &failed_stickers,
        now,
    ));
}

#[test]
fn color_emoji_clear_drops_cached_twemoji_textures_and_rebuilds_cleanly() {
    let ctx = egui::Context::default();
    let mut emoji = color_emoji::ColorEmoji::default();

    let mut first = ctx.run_ui(egui::RawInput::default(), |ui| {
        let galley = ui.painter().layout_no_wrap(
            "😀".to_owned(),
            FontId::proportional(20.0),
            Color32::BLACK,
        );
        ui.painter()
            .galley(Pos2::new(4.0, 4.0), galley, Color32::BLACK);
        emoji.paint(ui.ctx());
    });
    first.textures_delta.clear();

    assert!(
        emoji.clear(),
        "first clear must drop cached Twemoji texture"
    );
    assert!(
        !emoji.clear(),
        "second clear must report no remaining textures"
    );

    let mut flush = ctx.run_ui(egui::RawInput::default(), |_| {});
    assert!(
        !flush.textures_delta.free.is_empty(),
        "clearing ColorEmoji must queue Twemoji texture frees"
    );
    flush.textures_delta.clear();

    let mut rebuilt = ctx.run_ui(egui::RawInput::default(), |ui| {
        let galley = ui.painter().layout_no_wrap(
            "😀".to_owned(),
            FontId::proportional(20.0),
            Color32::BLACK,
        );
        ui.painter()
            .galley(Pos2::new(4.0, 4.0), galley, Color32::BLACK);
        emoji.paint(ui.ctx());
    });
    assert!(
        !rebuilt.textures_delta.set.is_empty(),
        "ColorEmoji must lazily reload textures after unparking"
    );
    rebuilt.textures_delta.clear();
}

#[test]
fn windows_tray_park_wires_logic_only_processing_and_memory_monitor() {
    let gui = GUI_SRC.replace("\r\n", "\n");
    let fn_body = |sig: &str| {
        let start = gui.find(sig).unwrap_or_else(|| panic!("{sig} must exist"));
        let end = gui[start..]
            .find("\n    }\n")
            .unwrap_or_else(|| panic!("{sig} must end"));
        gui[start..start + end].to_owned()
    };

    let logic_fn = fn_body("    fn logic(");
    let tick_pos = logic_fn
        .find("self.tick_parked_windows_tray(ctx);")
        .expect("logic() must tick parked tray events without OpenGL");
    let hidden_pos = logic_fn
        .find("self.request_hidden_ui_pass(ctx);")
        .expect("logic() must call request_hidden_ui_pass");
    assert!(
        tick_pos < hidden_pos,
        "parked tray events must run before request_hidden_ui_pass"
    );

    let ui_fn = fn_body("    fn ui(");
    let park_guard = ui_fn
        .find("if self.is_parked_in_windows_tray()")
        .expect("ui() must short-circuit when parked in Windows tray");
    let update_call = ui_fn
        .find("self.update_frame(ui, frame);")
        .expect("ui() calls update_frame");
    assert!(
        park_guard < update_call,
        "ui() must return before update_frame when parked in Windows tray"
    );

    let tick_fn = fn_body("    fn tick_parked_windows_tray(");
    assert!(tick_fn.contains("self.drain_windows_toast_actions(ctx);"));
    let lock_pos = tick_fn
        .find("if should_lock_while_parked(")
        .expect("tick_parked_windows_tray must evaluate should_lock_while_parked");
    let events_pos = tick_fn
        .find("self.check_events(ctx);")
        .expect("tick_parked_windows_tray must check events");
    assert!(
        lock_pos < events_pos,
        "parked sleep/idle lock must run before check_events so notifications are masked immediately"
    );
    assert!(tick_fn.contains("self.parked_memory_monitor.check_while_parked()"));
    assert!(tick_fn.contains("ctx.request_repaint_after(self.parked_logic_wakeup_delay());"));

    let hidden_fn = fn_body("    fn request_hidden_ui_pass(");
    assert!(hidden_fn.contains("should_request_paint_while_parked("));
    assert!(hidden_fn.contains("ctx.request_repaint_after(self.parked_logic_wakeup_delay());"));

    let on_park_fn = fn_body("    fn on_park_windows_tray(");
    assert!(on_park_fn.contains("self.release_parked_textures()"));
    assert!(on_park_fn.contains("self.parked_memory_monitor.on_park();"));
    assert!(on_park_fn.contains("ctx.request_repaint_after(self.parked_logic_wakeup_delay());"));

    let restore_fn = fn_body("    fn restore_windows_tray(");
    assert!(restore_fn.contains("self.parked_memory_monitor.on_unpark();"));
}

#[test]
fn parked_sleep_lock_requires_monotonic_gap_and_honors_idle_timeout() {
    let mut cfg = AppLockConfig {
        enabled: true,
        lock_on_sleep: true,
        idle_timeout_secs: 300,
        ..Default::default()
    };

    // Delayed wakeup (e.g. Windows timer coalescing or CTDOZLITE_PARKED_MEM_SAMPLE_SECS >= 45)
    // advances monotonic time along with wall clock and must not falsely trigger sleep lock.
    assert!(!should_lock_while_parked(
        false, &cfg, 45, 45.0, 45.0, false
    ));
    assert!(!should_lock_while_parked(
        false, &cfg, 90, 90.0, 90.0, false
    ));
    assert!(!should_lock_while_parked(
        false, &cfg, 60, 31.0, 60.0, false
    ));

    // Genuine OS sleep: wall clock jumps >= 45s while monotonic clock lags by >= 30s.
    assert!(should_lock_while_parked(false, &cfg, 45, 15.0, 15.0, false));
    assert!(should_lock_while_parked(false, &cfg, 120, 5.0, 5.0, false));

    // Idle timeout expires while parked even without a sleep jump, unless in an active call.
    assert!(!should_lock_while_parked(
        false, &cfg, 30, 30.0, 299.9, false
    ));
    assert!(should_lock_while_parked(
        false, &cfg, 30, 30.0, 300.0, false
    ));
    assert!(!should_lock_while_parked(
        false, &cfg, 30, 30.0, 600.0, true
    ));

    // Already locked or disabled config never re-triggers lock.
    assert!(!should_lock_while_parked(true, &cfg, 120, 0.0, 600.0, false));
    cfg.enabled = false;
    assert!(!should_lock_while_parked(
        false, &cfg, 120, 0.0, 600.0, false
    ));

    // With lock_on_sleep disabled, sleep jump does not lock, while idle timeout still locks.
    cfg.enabled = true;
    cfg.lock_on_sleep = false;
    assert!(!should_lock_while_parked(false, &cfg, 120, 5.0, 10.0, false));
    assert!(should_lock_while_parked(
        false, &cfg, 30, 30.0, 300.0, false
    ));
}
