//! Deferred window raise after tray / second-instance show.
//!
//! X11: winit ignores `Focus` while visibility is still `YesWait` after `Visible(true)`.
//! Wayland: winit `focus_window` is a no-op; Informational attention activates via
//! xdg_activation (compositor-issued token). Plasma also sends a click token via SNI
//! `ProvideXdgActivationToken` — stored here for a future winit feed path.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::Duration;

static ACTIVATE_RETRIES: AtomicU8 = AtomicU8::new(0);
static PENDING_XDG_TOKEN: Mutex<Option<String>> = Mutex::new(None);

/// Store an XDG activation token from the tray host (Plasma/GNOME).
pub fn store_xdg_activation_token(token: Option<String>) {
    if let Some(token) = token {
        if let Ok(mut slot) = PENDING_XDG_TOKEN.lock() {
            *slot = Some(token);
        }
    }
}

/// Read ksni's current-event token (tray thread only). Brief wait: Plasma often
/// delivers `ProvideXdgActivationToken` a moment after Activate/menu.
#[cfg(target_os = "linux")]
pub fn capture_ksni_xdg_token() {
    let token = ksni::current_xdg_activation_token().or_else(|| {
        std::thread::sleep(Duration::from_millis(1));
        ksni::current_xdg_activation_token()
    });
    store_xdg_activation_token(token);
}

/// Take a stored XDG activation token, if any.
pub fn take_xdg_activation_token() -> Option<String> {
    PENDING_XDG_TOKEN.lock().ok().and_then(|mut g| g.take())
}

/// Consume one activate-retry slot (once per UI frame that retries raise/focus).
pub fn take_activate_retry() -> bool {
    loop {
        let cur = ACTIVATE_RETRIES.load(Ordering::Acquire);
        if cur == 0 {
            return false;
        }
        if ACTIVATE_RETRIES
            .compare_exchange(cur, cur - 1, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            return true;
        }
    }
}

/// Visible + unminimize + Normal level + Focus, then retry Focus for a few frames.
pub fn request_show_window(ctx: &eframe::egui::Context) {
    ACTIVATE_RETRIES.store(3, Ordering::Release);
    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::WindowLevel(
        eframe::egui::viewport::WindowLevel::Normal,
    ));
    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
    // Wayland: Focus is a no-op; attention path requests xdg_activation and activates.
    // shortcut: compositor-issued token, not Plasma's ProvideXdgActivationToken —
    // upgrade when winit can consume an external token on a live window.
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::RequestUserAttention(
            eframe::egui::UserAttentionType::Informational,
        ));
    }
    ctx.request_repaint();
}
