//! Regression tests for Issues #521 and #522:
//! 1. Clicking the Status Center button in `window_chrome.rs` must never call
//!    `ctx.cumulative_frame_nr()` inside `ctx.data_mut(...)` — doing so deadlocks
//!    on `egui::Context`'s non-reentrant RwLock and freezes the app (#521).
//! 2. The Settings modal must lock its width/height across tab switches and round
//!    its inner sidebar corners so square fills never overwrite the 12px outer frame,
//!    and Windows frameless window border overlay must match DWM's 8px rounded corners (#522).

#[test]
fn status_center_click_does_not_reenter_ctx_lock_inside_data_mut_521() {
    let chrome = include_str!("../src/gui/window_chrome.rs");
    for (idx, _) in chrome.match_indices("status_center_opened_frame") {
        let start = idx.saturating_sub(240);
        let end = (idx + 240).min(chrome.len());
        let snippet = &chrome[start..end];
        let data_mut_pos = snippet
            .find("ctx.data_mut(")
            .expect("status_center_opened_frame must be written via ctx.data_mut");
        let after_data_mut = &snippet[data_mut_pos..];
        assert!(
            !after_data_mut.contains("ctx.cumulative_frame_nr()"),
            "ctx.cumulative_frame_nr() must be read BEFORE ctx.data_mut to avoid RwLock deadlock (#521):\n{snippet}"
        );
    }
}

#[test]
fn settings_modal_locks_dimensions_and_rounds_inner_sidebar_corners_522() {
    let settings = include_str!("../src/gui/modals/settings.rs");
    let start = settings
        .find("egui::Window::new(\"settings_window_modal\")")
        .expect("settings_window_modal must exist");
    let end = settings[start..]
        .find("let (div_r, _) =")
        .expect("sidebar divider follows sidebar frame");
    let block = &settings[start..start + end];

    assert!(
        block.contains(".fixed_size(Vec2::new(win_w, win_h))")
            && block.contains(".min_size(Vec2::new(win_w, win_h))")
            && block.contains(".max_size(Vec2::new(win_w, win_h))"),
        "Settings modal must clamp min/max/fixed size to prevent tab-switch resizing (#522)"
    );
    assert!(
        block.contains("nw: 11") && block.contains("sw: 11"),
        "Settings inner sidebar frame must round left corners (nw/sw) so it does not square off the 12px modal (#522)"
    );

    let gui = include_str!("../src/gui.rs");
    let border_start = gui
        .find("Id::new(\"window_border_overlay\")")
        .expect("window_border_overlay must exist");
    let border_slice = &gui[border_start.saturating_sub(260)..(border_start + 320).min(gui.len())];
    assert!(
        border_slice.contains("CornerRadius::same(8)"),
        "Windows frameless window_border_overlay must use 8px corner radius matching DWMWCP_ROUND (#522)"
    );
}
