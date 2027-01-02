//! Regression tests for Issues #499 and #449:
//! 1. Windows portable beta/release auto-update uses unique PID-stamped swap paths and,
//!    if in-place replacement falls back to Downloads, still launches the portable binary
//!    via `launch_updated` (setting `CTDOZLITE_AFTER_UPDATE=1`) and returns `Ok(true)` so
//!    the old process closes and hands off the single-instance lock (#499).
//! 2. Rapid peer reactions on the same message coalesce into a single grouped banner
//!    such as `"Cu Tôm đã thả 7 🤣, 8 👍, 11 ❤️ vào tin nhắn của bạn"` instead of spamming
//!    one OS notification per tap (#449).

use zalo_rust::os_notify::reaction_grouped_banner_body;

#[test]
fn reaction_grouped_banner_body_coalesces_counts_and_preserves_single_format_449() {
    assert_eq!(
        reaction_grouped_banner_body("Cu Tôm", &[("👍".to_string(), 1)], "Alo"),
        "Cu Tôm đã thả 👍 vào tin nhắn của bạn: Alo"
    );
    assert_eq!(
        reaction_grouped_banner_body("Cu Tôm", &[("👍".to_string(), 8)], ""),
        "Cu Tôm đã thả 8 👍 vào tin nhắn của bạn"
    );
    assert_eq!(
        reaction_grouped_banner_body(
            "Cu Tôm",
            &[
                ("🤣".to_string(), 7),
                ("👍".to_string(), 8),
                ("❤️".to_string(), 11),
            ],
            "Chốt đơn nha"
        ),
        "Cu Tôm đã thả 7 🤣, 8 👍, 11 ❤️ vào tin nhắn của bạn: Chốt đơn nha"
    );
}

#[test]
fn reaction_notifications_coalesce_in_gui_before_dispatching_449() {
    let gui = include_str!("../src/gui.rs");
    assert!(
        gui.contains("pending_reaction_banners: Vec<PendingReactionBanner>")
            && gui.contains("fn flush_ready_reaction_banners(")
            && gui.contains("REACTION_NOTIFY_SESSION_TTL_SECS")
            && gui.contains("reaction_grouped_banner_body("),
        "GUI must coalesce rapid & follow-up peer reaction events into cumulative grouped notifications (#449)"
    );
}

#[test]
fn windows_portable_update_sets_after_update_and_restarts_even_on_fallback_499() {
    let worker = include_str!("../src/gui/worker.rs");
    let start = worker
        .find("async fn apply_github_release_update(")
        .expect("apply_github_release_update must exist");
    let end = worker[start..]
        .find("pub(crate) async fn stream_response_to_unique_file(")
        .expect("stream_response_to_unique_file follows updater");
    let block = &worker[start..start + end];

    assert!(
        block.contains("windows_portable_swap_paths("),
        "Windows in-place portable update must use PID-stamped swap paths to avoid locked .exe.old collisions (#499)"
    );
    assert!(
        block.contains("if is_portable_bin {\n                    launch_updated(installer_path)")
            || block.contains("if is_portable_bin {\r\n                    launch_updated(installer_path)"),
        "Windows portable fallback must launch via launch_updated (with CTDOZLITE_AFTER_UPDATE=1) (#499)"
    );
    assert!(
        block.contains("if cfg!(target_os = \"windows\") && is_portable_bin {\n        return Ok(true);")
            || block.contains("if cfg!(target_os = \"windows\") && is_portable_bin {\r\n        return Ok(true);"),
        "Windows portable fallback must return Ok(true) so the old app closes and releases the single-instance lock (#499)"
    );
}
