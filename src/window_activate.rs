//! Deferred window raise after tray / second-instance show.
//!
//! X11: winit ignores `Focus` while visibility is still `YesWait` after `Visible(true)`.
//! Wayland: winit `focus_window` is a no-op; Plasma tray clicks supply an XDG token via
//! SNI `ProvideXdgActivationToken`, which we feed into `xdg_activation_v1.activate` on
//! the live surface (guest connection on winit's `wl_display`). Without a token we fall
//! back to Informational attention (compositor-issued token; weak under FSP).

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

/// Read ksni's current-event token (tray thread only).
///
/// Plasma may deliver `ProvideXdgActivationToken` after Activate/menu starts;
/// ksni keeps the event in `Waiting` for ~20ms (`TOKEN_GRACE_PERIOD`) and can
/// attach a late token while this callback still runs — poll that window.
#[cfg(target_os = "linux")]
pub fn capture_ksni_xdg_token() {
    let mut token = ksni::current_xdg_activation_token();
    for _ in 0..20 {
        if token.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
        token = ksni::current_xdg_activation_token();
    }
    store_xdg_activation_token(token);
}

/// Take a stored XDG activation token, if any.
pub fn take_xdg_activation_token() -> Option<String> {
    PENDING_XDG_TOKEN.lock().ok().and_then(|mut g| g.take())
}

fn has_pending_xdg_token() -> bool {
    PENDING_XDG_TOKEN
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|_| ()))
        .is_some()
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
    // Wayland: Focus is a no-op. Plasma token is fed on the next UI frame; if none
    // is pending yet, arm Informational attention as a weak fallback.
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && !has_pending_xdg_token() {
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::RequestUserAttention(
            eframe::egui::UserAttentionType::Informational,
        ));
    }
    ctx.request_repaint();
}

/// Feed a pending Plasma token into `xdg_activation_v1.activate`, if any.
/// On failure, arms Informational attention so raise is not left dead.
#[cfg(target_os = "linux")]
pub fn try_feed_pending_xdg_token(
    ctx: &eframe::egui::Context,
    window: &(impl raw_window_handle::HasDisplayHandle + raw_window_handle::HasWindowHandle),
) {
    let Some(token) = take_xdg_activation_token() else {
        return;
    };
    if activate_wayland_with_token(window, &token) {
        return;
    }
    // Token present but activate failed (bad handle / missing global) — don't leave
    // the raise dead after skipping Attention in `request_show_window`.
    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::RequestUserAttention(
        eframe::egui::UserAttentionType::Informational,
    ));
}

/// Feed a compositor-issued XDG token into `xdg_activation_v1.activate` for this window.
///
/// Uses a guest `wayland-client` connection on winit's `wl_display` so the surface
/// object-id matches. `activate` is reply-less; we flush only after a one-shot registry
/// roundtrip to bind the global. Returns whether an activate request was submitted.
#[cfg(target_os = "linux")]
pub fn activate_wayland_with_token(
    window: &(impl raw_window_handle::HasDisplayHandle + raw_window_handle::HasWindowHandle),
    token: &str,
) -> bool {
    wayland_activate::activate(window, token)
}

#[cfg(target_os = "linux")]
mod wayland_activate {
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use wayland_client::{
        delegate_noop,
        protocol::{wl_registry, wl_surface},
        Connection, Dispatch, Proxy, QueueHandle,
    };
    use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

    #[derive(Default)]
    struct Globals {
        activation: Option<XdgActivationV1>,
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for Globals {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            queue: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
            {
                if interface == "xdg_activation_v1" {
                    state.activation = Some(registry.bind(name, version.min(1), queue, ()));
                }
            }
        }
    }

    delegate_noop!(Globals: ignore XdgActivationV1);
    delegate_noop!(Globals: ignore wl_surface::WlSurface);

    pub(super) fn activate(
        window: &(impl HasDisplayHandle + HasWindowHandle),
        token: &str,
    ) -> bool {
        let Ok(display) = window.display_handle() else {
            return false;
        };
        let Ok(surface) = window.window_handle() else {
            return false;
        };
        let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) =
            (display.as_raw(), surface.as_raw())
        else {
            return false;
        };

        // SAFETY: `window` owns both handles for this call. Guest backend must not
        // disconnect the display or destroy the surface (foreign / from_ptr objects).
        let backend = unsafe {
            wayland_backend::client::Backend::from_foreign_display(
                display.display.as_ptr().cast(),
            )
        };
        let connection = Connection::from_backend(backend);
        let Ok(surface_id) = (unsafe {
            wayland_backend::client::ObjectId::from_ptr(
                wl_surface::WlSurface::interface(),
                surface.surface.as_ptr().cast(),
            )
        }) else {
            return false;
        };
        let Ok(surface) = wl_surface::WlSurface::from_id(&connection, surface_id) else {
            return false;
        };

        let mut queue = connection.new_event_queue();
        let handle = queue.handle();
        let _registry = connection.display().get_registry(&handle, ());
        let mut globals = Globals::default();
        if queue.roundtrip(&mut globals).is_err() {
            return false;
        }
        let Some(activation) = globals.activation else {
            return false;
        };
        activation.activate(token.to_owned(), &surface);
        connection.flush().is_ok()
    }
}
