//! Regression tests for Issue #464:
//! Windows taskbar logo must stay crisp by using the multi-resolution embedded
//! `app_icon.ico` (`apply_windows_native_window_icons`) instead of letting
//! `ViewportCommand::Icon` overwrite it with a 64x64 double-badged bitmap, and
//! the taskbar unread overlay badge must render cleanly at all unread counts.

#[test]
fn embedded_app_icon_ico_contains_crisp_taskbar_resolutions() {
    let ico = include_bytes!("../src/assets/app_icon.ico");
    assert!(ico.len() >= 6, "app_icon.ico must have a valid ICO header");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    assert!(ico.len() >= 6 + count * 16, "ICO directory must not be truncated");

    let mut sizes = Vec::with_capacity(count);
    for i in 0..count {
        let entry = &ico[6 + i * 16..22 + i * 16];
        let w = if entry[0] == 0 { 256u16 } else { entry[0] as u16 };
        let h = if entry[1] == 0 { 256u16 } else { entry[1] as u16 };
        assert_eq!(w, h, "ICO entry {i} must be square");
        sizes.push(w);
    }

    for required in [16u16, 24, 32, 48, 64, 128, 256] {
        assert!(
            sizes.contains(&required),
            "app_icon.ico must include {required}x{required} frame for crisp DPI-matched taskbar/tray rendering"
        );
    }
}

#[test]
fn windows_taskbar_icon_uses_native_ico_and_avoids_double_badge_overwrite() {
    let gui_src = include_str!("../src/gui.rs");
    let window_chrome_src = include_str!("../src/gui/window_chrome.rs");

    let title_bar_idx = window_chrome_src
        .find("fn render_custom_title_bar(&mut self, ui: &mut egui::Ui, pal: &ThemePalette)")
        .expect("render_custom_title_bar must exist");
    let panel_idx = window_chrome_src[title_bar_idx..]
        .find("egui::Panel::top(\"custom_title_bar\")")
        .expect("custom_title_bar panel follows unread icon sync");
    let sync_block = &window_chrome_src[title_bar_idx..title_bar_idx + panel_idx];
    assert!(
        sync_block.contains("#[cfg(not(target_os = \"windows\"))]")
            && sync_block.contains("ViewportCommand::Icon"),
        "Windows must not overwrite native RT_GROUP_ICON with 64x64 badged ViewportCommand::Icon (#464)"
    );

    assert!(
        gui_src.contains("crate::os_notify::apply_windows_native_window_icons(hwnd);"),
        "Windows GUI loop must bind DPI-matched ICON_BIG/ICON_SMALL from embedded app_icon.ico (#464)"
    );
}

#[test]
fn taskbar_overlay_badge_renders_anti_aliased_white_digits_and_red_disc() {
    use zalo_rust::os_notify::{render_taskbar_badge_bgra, TASKBAR_BADGE_SIZE};

    assert!(render_taskbar_badge_bgra(0).is_none());
    for count in [1usize, 7, 42, 99, 150] {
        let bgra = render_taskbar_badge_bgra(count).expect("badge must render");
        assert_eq!(bgra.len(), TASKBAR_BADGE_SIZE * TASKBAR_BADGE_SIZE * 4);
        assert_eq!(bgra[3], 0, "top-left corner must stay transparent");
        let white_px = bgra
            .chunks_exact(4)
            .filter(|px| px[0] == 255 && px[1] == 255 && px[2] == 255 && px[3] == 255)
            .count();
        let red_px = bgra
            .chunks_exact(4)
            .filter(|px| px[2] > 180 && px[1] < 100 && px[3] > 200)
            .count();
        assert!(white_px > 20, "count {count} must render crisp white digits + rim");
        assert!(red_px > 250, "count {count} must render solid red badge disc");
    }
}

#[test]
fn windows_toast_uses_multi_res_ico_and_replaces_same_thread_in_place() {
    use zalo_rust::windows_toast::toast_tag_for_thread_seq;

    let tag_a1 = toast_tag_for_thread_seq("1234567890", 1);
    let tag_a2 = toast_tag_for_thread_seq("1234567890", 2);
    let tag_b1 = toast_tag_for_thread_seq("group_9876543210", 1);
    assert_ne!(tag_a1, tag_a2, "consecutive messages must use distinct seq tags to avoid Win11 same-tag live dismiss");
    assert_ne!(tag_a1, tag_b1, "different threads must produce distinct tags");
    assert!(tag_a1.len() <= 64 && tag_b1.len() <= 64, "WinRT Tag limit is 64 chars");
    assert_eq!(toast_tag_for_thread_seq("   ", 1), "chat_default_1");

    let toast_src = include_str!("../src/windows_toast.rs");
    assert!(
        toast_src.contains("include_bytes!(\"assets/app_icon.ico\")"),
        "Windows Toast IconUri must use multi-resolution app_icon.ico for crisp header logo"
    );
    assert!(
        toast_src.contains("RemoveGroupedTagWithId")
            && toast_src.contains("toast.SetTag(")
            && toast_src.contains("toast.SetGroup("),
        "Windows Toast must remove previous thread tag before showing next seq tag so new messages replace cleanly"
    );
}
