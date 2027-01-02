use super::*;

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct WinRect {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

impl WinRect {
    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }
}

/// Geometry and border thresholds for frameless Win32 `WM_NCHITTEST` hit-testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramelessHitTestParams {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub border_px: i32,
    pub corner_px: i32,
    pub reserve_top_right_px: i32,
    pub title_reserve_h_px: i32,
}

/// Hit-test a frameless window rectangle against screen coordinates `(cursor_x, cursor_y)`
/// and return the Win32 `HT*` code (`HTCLIENT`, `HTLEFT`..`HTBOTTOMRIGHT`), preserving the
/// top-right title-bar button area as `HTCLIENT`.
pub fn compute_win32_frameless_hit_test(
    params: &FramelessHitTestParams,
    cursor_x: i32,
    cursor_y: i32,
) -> isize {
    const HTCLIENT: isize = 1;
    const HTLEFT: isize = 10;
    const HTRIGHT: isize = 11;
    const HTTOP: isize = 12;
    const HTTOPLEFT: isize = 13;
    const HTTOPRIGHT: isize = 14;
    const HTBOTTOM: isize = 15;
    const HTBOTTOMLEFT: isize = 16;
    const HTBOTTOMRIGHT: isize = 17;

    let left = params.left;
    let top = params.top;
    let right = params.right;
    let bottom = params.bottom;

    if cursor_x < left || cursor_x >= right || cursor_y < top || cursor_y >= bottom {
        return HTCLIENT;
    }

    let border = params.border_px.max(1);
    let corner = params.corner_px.max(border);
    if params.title_reserve_h_px > 0
        && params.reserve_top_right_px > 0
        && cursor_y < top.saturating_add(params.title_reserve_h_px)
        && cursor_x >= right.saturating_sub(params.reserve_top_right_px)
    {
        return HTCLIENT;
    }

    let dist_left = cursor_x.saturating_sub(left);
    let dist_right = right.saturating_sub(1).saturating_sub(cursor_x);
    let dist_top = cursor_y.saturating_sub(top);
    let dist_bottom = bottom.saturating_sub(1).saturating_sub(cursor_y);

    let on_left = dist_left < border;
    let on_right = dist_right < border;
    let on_top = dist_top < border;
    let on_bottom = dist_bottom < border;

    let near_left = dist_left < corner;
    let near_right = dist_right < corner;
    let near_top = dist_top < corner;
    let near_bottom = dist_bottom < corner;

    let horiz_corner_is_left = near_left && (!near_right || dist_left <= dist_right);
    let horiz_corner_is_right = near_right && (!near_left || dist_right < dist_left);
    let vert_corner_is_top = near_top && (!near_bottom || dist_top <= dist_bottom);
    let vert_corner_is_bottom = near_bottom && (!near_top || dist_bottom < dist_top);

    if vert_corner_is_top && horiz_corner_is_left && (on_top || on_left) {
        HTTOPLEFT
    } else if vert_corner_is_top && horiz_corner_is_right && (on_top || on_right) {
        HTTOPRIGHT
    } else if vert_corner_is_bottom && horiz_corner_is_left && (on_bottom || on_left) {
        HTBOTTOMLEFT
    } else if vert_corner_is_bottom && horiz_corner_is_right && (on_bottom || on_right) {
        HTBOTTOMRIGHT
    } else if on_left && (!on_right || dist_left <= dist_right) {
        HTLEFT
    } else if on_right {
        HTRIGHT
    } else if on_top && (!on_bottom || dist_top <= dist_bottom) {
        HTTOP
    } else if on_bottom {
        HTBOTTOM
    } else {
        HTCLIENT
    }
}

/// Dispatch-level `WM_NCHITTEST` classifier for the Win32 frameless subclass.
///
/// Preserves non-`HTCLIENT` results from the underlying window proc and non-main windows,
/// returns `HTMAXBUTTON` over `max_button_rect` (both restored and maximized), and suppresses
/// edge resizing when `is_zoomed` is true.
pub fn dispatch_win32_frameless_nchittest(
    orig_hit: isize,
    is_main_window: bool,
    is_zoomed: bool,
    params: &FramelessHitTestParams,
    max_button_rect: Option<(i32, i32, i32, i32)>,
    cursor_x: i32,
    cursor_y: i32,
) -> isize {
    const HTCLIENT: isize = 1;
    const HTMAXBUTTON: isize = 9;

    if orig_hit != HTCLIENT || !is_main_window {
        return orig_hit;
    }
    if cursor_x < params.left
        || cursor_x >= params.right
        || cursor_y < params.top
        || cursor_y >= params.bottom
    {
        return HTCLIENT;
    }
    if let Some((ml, mt, mr, mb)) = max_button_rect {
        if cursor_x >= ml && cursor_x < mr && cursor_y >= mt && cursor_y < mb {
            return HTMAXBUTTON;
        }
    }
    if is_zoomed {
        return HTCLIENT;
    }
    compute_win32_frameless_hit_test(params, cursor_x, cursor_y)
}

/// State transition for non-client `HTMAXBUTTON` clicks (`WM_NCLBUTTONDOWN` / `WM_NCLBUTTONUP`).
///
/// Returns `(handled, toggle_maximize)` so a single press-and-release over `HTMAXBUTTON` toggles
/// maximize/restore exactly once without invoking `DefWindowProcW`'s classic caption button draw.
pub fn step_win32_nc_max_button(pressed: &mut bool, msg: u32, w_param: usize) -> (bool, bool) {
    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    const WM_NCLBUTTONUP: u32 = 0x00A2;
    const WM_NCLBUTTONDBLCLK: u32 = 0x00A3;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_CAPTURECHANGED: u32 = 0x0215;
    const HTMAXBUTTON: usize = 9;

    match msg {
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if w_param == HTMAXBUTTON => {
            *pressed = true;
            (true, false)
        }
        WM_NCLBUTTONUP if w_param == HTMAXBUTTON => {
            let toggle = std::mem::take(pressed);
            (true, toggle)
        }
        WM_NCLBUTTONUP | WM_LBUTTONUP | WM_CAPTURECHANGED => {
            *pressed = false;
            (false, false)
        }
        _ => (false, false),
    }
}

/// State transition for non-client `HTMAXBUTTON` hover (`WM_NCMOUSEMOVE` / `WM_NCMOUSELEAVE`).
///
/// Returns `(changed, arm_nc_leave_track)` so the UI repaints only on transitions and
/// `TrackMouseEvent(TME_NONCLIENT | TME_LEAVE)` is armed when entering `HTMAXBUTTON`.
pub fn step_win32_nc_max_hover(hovered: &mut bool, msg: u32, w_param: usize) -> (bool, bool) {
    const WM_NCMOUSEMOVE: u32 = 0x00A0;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_NCMOUSELEAVE: u32 = 0x02A2;
    const HTMAXBUTTON: usize = 9;

    match msg {
        WM_NCMOUSEMOVE if w_param == HTMAXBUTTON => {
            let entered = !*hovered;
            *hovered = true;
            (entered, entered)
        }
        WM_NCMOUSEMOVE | WM_MOUSEMOVE | WM_NCMOUSELEAVE => {
            let left = std::mem::take(hovered);
            (left, false)
        }
        _ => (false, false),
    }
}

#[cfg(target_os = "windows")]
pub(super) mod win32_frameless {
    use super::{
        dispatch_win32_frameless_nchittest, step_win32_nc_max_button, step_win32_nc_max_hover,
        FramelessHitTestParams, WinRect,
    };
    use std::sync::{Mutex, OnceLock};

    const GWL_STYLE: i32 = -16;
    const GWL_EXSTYLE: i32 = -20;
    const GWLP_WNDPROC: i32 = -4;

    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_SETCURSOR: u32 = 0x0020;
    const WM_STYLECHANGING: u32 = 0x007C;
    const WM_NCDESTROY: u32 = 0x0082;
    const WM_NCHITTEST: u32 = 0x0084;
    const WM_NCACTIVATE: u32 = 0x0086;
    const WM_DWMCOMPOSITIONCHANGED: u32 = 0x031E;

    const WS_BORDER: u32 = 0x0080_0000;
    const WS_DLGFRAME: u32 = 0x0040_0000;
    const WS_CAPTION: u32 = WS_BORDER | WS_DLGFRAME;
    const WS_THICKFRAME: u32 = 0x0004_0000;
    const WS_MINIMIZEBOX: u32 = 0x0002_0000;
    const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
    const WS_SYSMENU: u32 = 0x0008_0000;
    const MAIN_REQUIRED_STYLE_MASK: u32 =
        WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU;
    const POPUP_STRIP_STYLE_MASK: u32 = WS_CAPTION | WS_THICKFRAME;

    const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;
    const WS_EX_WINDOWEDGE: u32 = 0x0000_0100;
    const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
    const STRIP_EX_STYLE_MASK: u32 = WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE;

    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    const SW_MAXIMIZE: i32 = 3;
    const SW_RESTORE: i32 = 9;

    const RDW_INTERNALPAINT: u32 = 0x0002;
    const TME_LEAVE: u32 = 0x0000_0002;
    const TME_NONCLIENT: u32 = 0x0000_0010;
    const HOVER_DEFAULT: u32 = 0xFFFF_FFFF;

    const HTCLIENT: isize = 1;
    const HTLEFT: isize = 10;
    const HTRIGHT: isize = 11;
    const HTTOP: isize = 12;
    const HTTOPLEFT: isize = 13;
    const HTTOPRIGHT: isize = 14;
    const HTBOTTOM: isize = 15;
    const HTBOTTOMLEFT: isize = 16;
    const HTBOTTOMRIGHT: isize = 17;

    const IDC_ARROW: usize = 32512;
    const IDC_SIZENWSE: usize = 32642;
    const IDC_SIZENESW: usize = 32643;
    const IDC_SIZEWE: usize = 32644;
    const IDC_SIZENS: usize = 32645;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;

    const GW_OWNER: u32 = 4;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    const SPI_GETWORKAREA: u32 = 0x0030;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum SubclassKind {
        Main,
        Popup,
    }

    #[derive(Clone, Copy)]
    struct SubclassEntry {
        hwnd: usize,
        orig_wndproc: usize,
        kind: SubclassKind,
        reserve_top_right_px: i32,
        title_reserve_h_px: i32,
        border_px: i32,
        corner_px: i32,
        dark_mode: Option<bool>,
        max_btn_rel_rect: Option<(i32, i32, i32, i32)>,
        max_btn_pressed: bool,
        max_btn_hovered: bool,
    }

    static ORIG_WNDPROCS: OnceLock<Mutex<Vec<SubclassEntry>>> = OnceLock::new();

    #[repr(C)]
    struct StyleStruct {
        style_old: u32,
        style_new: u32,
    }

    #[repr(C)]
    struct RawPoint {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: WinRect,
        rc_work: WinRect,
        dw_flags: u32,
    }

    #[repr(C)]
    struct DwmMargins {
        cx_left_width: i32,
        cx_right_width: i32,
        cy_top_height: i32,
        cy_bottom_height: i32,
    }

    #[repr(C)]
    struct TrackMouseEventStruct {
        cb_size: u32,
        dw_flags: u32,
        hwnd_track: usize,
        dw_hover_time: u32,
    }

    struct EnumSearchState {
        visible_match: usize,
        any_match: usize,
    }

    struct EnumTitleState<'a> {
        target_title: &'a str,
        matched: usize,
    }

    #[link(name = "opengl32")]
    extern "system" {
        fn wglGetCurrentDC() -> usize;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: usize,
            dw_attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: usize, p_mar_inset: *const DwmMargins) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn WindowFromDC(hdc: usize) -> usize;
        fn GetActiveWindow() -> usize;
        fn GetForegroundWindow() -> usize;
        fn IsIconic(hwnd: usize) -> i32;
        fn EnumThreadWindows(
            dw_thread_id: u32,
            lpfn: unsafe extern "system" fn(usize, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn GetWindow(hwnd: usize, u_cmd: u32) -> usize;
        fn GetWindowTextW(hwnd: usize, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn IsWindow(hwnd: usize) -> i32;
        fn IsWindowVisible(hwnd: usize) -> i32;
        fn IsZoomed(hwnd: usize) -> i32;
        fn ShowWindow(hwnd: usize, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: usize) -> i32;
        fn GetWindowLongW(hwnd: usize, n_index: i32) -> i32;
        fn SetWindowLongW(hwnd: usize, n_index: i32, dw_new_long: i32) -> i32;
        #[cfg(target_pointer_width = "64")]
        fn SetWindowLongPtrW(hwnd: usize, n_index: i32, dw_new_long: isize) -> isize;
        fn CallWindowProcW(
            lp_prev_wnd_func: usize,
            hwnd: usize,
            msg: u32,
            w_param: usize,
            l_param: isize,
        ) -> isize;
        fn SetWindowPos(
            hwnd: usize,
            hwnd_insert_after: usize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn GetWindowRect(hwnd: usize, lp_rect: *mut WinRect) -> i32;
        fn ClientToScreen(hwnd: usize, lp_point: *mut RawPoint) -> i32;
        fn GetCursorPos(lp_point: *mut RawPoint) -> i32;
        fn LoadCursorW(h_instance: usize, lp_cursor_name: usize) -> usize;
        fn SetCursor(h_cursor: usize) -> usize;
        fn GetCursor() -> usize;
        fn TrackMouseEvent(lp_event_track: *mut TrackMouseEventStruct) -> i32;
        fn RedrawWindow(
            hwnd: usize,
            lprc_update: *const WinRect,
            hrgn_update: usize,
            flags: u32,
        ) -> i32;
        fn MonitorFromWindow(hwnd: usize, dw_flags: u32) -> usize;
        fn GetMonitorInfoW(h_monitor: usize, lpmi: *mut MonitorInfo) -> i32;
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut WinRect,
            f_win_ini: u32,
        ) -> i32;
    }

    #[inline]
    fn strip_popup_style_bits(style: u32) -> u32 {
        style & !POPUP_STRIP_STYLE_MASK
    }

    #[inline]
    fn strip_ex_style_bits(ex_style: u32) -> u32 {
        ex_style & !STRIP_EX_STYLE_MASK
    }

    /// Extended style the frameless subclass wants for `kind`. Windows re-adds
    /// `WS_EX_WINDOWEDGE` to any window with a caption or sizing frame, so stripping it from the
    /// main window would never stick and re-applying it every frame kept the GUI repainting (#379).
    #[inline]
    fn desired_ex_style_bits(kind: SubclassKind, ex_style: u32) -> u32 {
        match kind {
            SubclassKind::Main => ex_style & !(STRIP_EX_STYLE_MASK & !WS_EX_WINDOWEDGE),
            SubclassKind::Popup => strip_ex_style_bits(ex_style),
        }
    }

    #[cfg(test)]
    mod ex_style_tests {
        use super::*;

        #[test]
        fn main_window_keeps_the_edge_windows_forces_back() {
            let ex = WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME | 0x0004_0000;
            let main = desired_ex_style_bits(SubclassKind::Main, ex);
            assert_eq!(main, WS_EX_WINDOWEDGE | 0x0004_0000);
            assert_eq!(desired_ex_style_bits(SubclassKind::Main, main), main, "stable");
            assert_eq!(desired_ex_style_bits(SubclassKind::Popup, ex), 0x0004_0000);
        }
    }

    unsafe fn set_window_long_ptr(hwnd: usize, index: i32, new_val: isize) -> isize {
        #[cfg(target_pointer_width = "64")]
        // SAFETY: Caller passes a valid Win32 `HWND` and pointer-sized index/value on 64-bit Windows.
        unsafe {
            SetWindowLongPtrW(hwnd, index, new_val)
        }
        #[cfg(not(target_pointer_width = "64"))]
        // SAFETY: On 32-bit Windows `SetWindowLongW` accepts pointer-width values.
        unsafe {
            SetWindowLongW(hwnd, index, new_val as i32) as isize
        }
    }

    fn wndproc_map() -> &'static Mutex<Vec<SubclassEntry>> {
        ORIG_WNDPROCS.get_or_init(|| Mutex::new(Vec::new()))
    }

    fn lookup_entry(hwnd: usize) -> Option<SubclassEntry> {
        let guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
        guard.iter().find(|e| e.hwnd == hwnd).copied()
    }

    fn store_entry(entry: SubclassEntry) {
        let mut guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.iter_mut().find(|e| e.hwnd == entry.hwnd) {
            *existing = entry;
        } else {
            guard.push(entry);
        }
    }

    fn remove_entry(hwnd: usize) -> Option<SubclassEntry> {
        let mut guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
        guard
            .iter()
            .position(|e| e.hwnd == hwnd)
            .map(|idx| guard.swap_remove(idx))
    }

    /// Extends the DWM frame 1px into the client area and enables Windows 11 rounded corners.
    fn apply_dwm_frame_and_corners(hwnd: usize) {
        let pref = DWMWCP_ROUND;
        let margins = DwmMargins {
            cx_left_width: 1,
            cx_right_width: 1,
            cy_top_height: 1,
            cy_bottom_height: 1,
        };
        // SAFETY: `hwnd` is a valid top-level window handle and pointers reference stack values.
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        }
    }

    fn apply_dwm_dark_mode(hwnd: usize, dark_mode: bool) {
        let val: u32 = u32::from(dark_mode);
        // SAFETY: `hwnd` is a valid top-level window handle and `val` is a 4-byte DWORD.
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &val,
                std::mem::size_of::<u32>() as u32,
            )
        };
    }

    fn resize_cursor_id_for_hit(hit: isize) -> usize {
        match hit {
            HTLEFT | HTRIGHT => IDC_SIZEWE,
            HTTOP | HTBOTTOM => IDC_SIZENS,
            HTTOPLEFT | HTBOTTOMRIGHT => IDC_SIZENWSE,
            HTTOPRIGHT | HTBOTTOMLEFT => IDC_SIZENESW,
            _ => IDC_ARROW,
        }
    }

    fn get_client_origin_screen(hwnd: usize) -> Option<(i32, i32)> {
        if !is_valid_window(hwnd) {
            return None;
        }
        let mut pt = RawPoint { x: 0, y: 0 };
        // SAFETY: `hwnd` was verified by `IsWindow` and `pt` is a stack-allocated `POINT`.
        let ok = unsafe { ClientToScreen(hwnd, &mut pt) != 0 };
        ok.then_some((pt.x, pt.y))
    }

    /// Win32 subclass procedure that preserves DWM window animations, prevents focus black
    /// flicker (`WM_ERASEBKGND` -> 1, `WM_NCACTIVATE` lParam = -1), ensures `WM_SETCURSOR`
    /// returns `TRUE` with a non-null cursor, and bridges `HTMAXBUTTON` hover/clicks.
    unsafe extern "system" fn frameless_subclass_wndproc(
        hwnd: usize,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        let entry = lookup_entry(hwnd);
        let orig = entry.map_or(0, |e| e.orig_wndproc);

        if msg == WM_ERASEBKGND {
            return 1;
        }

        if msg == WM_DWMCOMPOSITIONCHANGED && entry.is_some_and(|e| e.kind == SubclassKind::Main) {
            apply_dwm_frame_and_corners(hwnd);
        }
        if msg == WM_STYLECHANGING && l_param != 0 {
            let style_kind = w_param as i32;
            // SAFETY: For `WM_STYLECHANGING` with non-null `l_param`, Win32 guarantees `l_param`
            // points to a live mutable `STYLESTRUCT` for the duration of the message.
            let style_struct = unsafe { &mut *(l_param as *mut StyleStruct) };
            let is_popup = entry.is_some_and(|e| e.kind == SubclassKind::Popup);
            if style_kind == GWL_STYLE && is_popup {
                style_struct.style_new = strip_popup_style_bits(style_struct.style_new);
            } else if style_kind == GWL_EXSTYLE {
                style_struct.style_new = strip_ex_style_bits(style_struct.style_new);
            }
        }

        if msg == WM_NCACTIVATE {
            if orig != 0 {
                // SAFETY: `orig` is the valid previous `WndProc` saved when this subclass was installed.
                return unsafe { CallWindowProcW(orig, hwnd, msg, w_param, -1) };
            }
            return 1;
        }

        if msg == WM_SETCURSOR {
            let hit = (l_param as u32 & 0xFFFF) as u16 as i16 as isize;
            // SAFETY: `orig` (when non-zero) is the saved `WndProc` and cursor APIs run on the GUI thread.
            unsafe {
                if hit == HTCLIENT || (HTLEFT..=HTBOTTOMRIGHT).contains(&hit) {
                    let fallback_id = if hit == HTCLIENT {
                        IDC_ARROW
                    } else {
                        resize_cursor_id_for_hit(hit)
                    };
                    if orig != 0 {
                        let _ = CallWindowProcW(orig, hwnd, msg, w_param, l_param);
                    }
                    if GetCursor() == 0 {
                        let cur = LoadCursorW(0, fallback_id);
                        if cur != 0 {
                            SetCursor(cur);
                        }
                    }
                } else {
                    let arrow = LoadCursorW(0, IDC_ARROW);
                    if arrow != 0 {
                        SetCursor(arrow);
                    }
                }
            }
            return 1;
        }

        if msg == WM_NCHITTEST {
            let hit = if orig != 0 {
                // SAFETY: `orig` is the valid previous `WndProc` saved when this subclass was installed.
                unsafe { CallWindowProcW(orig, hwnd, msg, w_param, l_param) }
            } else {
                HTCLIENT
            };
            if hit == HTCLIENT {
                if let Some(e) = entry {
                    if let Some(rect) = get_window_rect(hwnd) {
                        let is_zoomed = is_window_maximized(hwnd);
                        let cx = (l_param as u32 & 0xFFFF) as u16 as i16 as i32;
                        let cy = ((l_param as u32 >> 16) & 0xFFFF) as u16 as i16 as i32;
                        let client_origin =
                            get_client_origin_screen(hwnd).unwrap_or((rect.left, rect.top));
                        let max_btn_screen_rect = e.max_btn_rel_rect.map(|(ml, mt, mr, mb)| {
                            (
                                client_origin.0.saturating_add(ml),
                                client_origin.1.saturating_add(mt),
                                client_origin.0.saturating_add(mr),
                                client_origin.1.saturating_add(mb),
                            )
                        });
                        return dispatch_win32_frameless_nchittest(
                            hit,
                            e.kind == SubclassKind::Main,
                            is_zoomed,
                            &FramelessHitTestParams {
                                left: rect.left,
                                top: rect.top,
                                right: rect.right,
                                bottom: rect.bottom,
                                border_px: e.border_px,
                                corner_px: e.corner_px,
                                reserve_top_right_px: e.reserve_top_right_px,
                                title_reserve_h_px: e.title_reserve_h_px,
                            },
                            max_btn_screen_rect,
                            cx,
                            cy,
                        );
                    }
                }
            }
            return hit;
        }

        if entry.is_some_and(|e| e.kind == SubclassKind::Main) {
            let (hover_changed, arm_nc_leave, handled, toggle_max) = {
                let mut guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
                if let Some(e) = guard.iter_mut().find(|e| e.hwnd == hwnd) {
                    let (hover_changed, arm_nc_leave) =
                        step_win32_nc_max_hover(&mut e.max_btn_hovered, msg, w_param);
                    let (handled, toggle_max) =
                        step_win32_nc_max_button(&mut e.max_btn_pressed, msg, w_param);
                    (hover_changed, arm_nc_leave, handled, toggle_max)
                } else {
                    (false, false, false, false)
                }
            };
            if arm_nc_leave || hover_changed {
                // SAFETY: `hwnd` is a valid window handle and `tme` is stack-allocated with `cb_size`.
                unsafe {
                    if arm_nc_leave {
                        let mut tme = TrackMouseEventStruct {
                            cb_size: std::mem::size_of::<TrackMouseEventStruct>() as u32,
                            dw_flags: TME_NONCLIENT | TME_LEAVE,
                            hwnd_track: hwnd,
                            dw_hover_time: HOVER_DEFAULT,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                    }
                    if hover_changed {
                        let _ = RedrawWindow(hwnd, std::ptr::null(), 0, RDW_INTERNALPAINT);
                    }
                }
            }
            if toggle_max {
                let _ = set_window_maximized(hwnd, !is_window_maximized(hwnd));
            }
            if handled {
                return 0;
            }
        }

        let orig = if msg == WM_NCDESTROY {
            let removed = remove_entry(hwnd).map_or(orig, |e| e.orig_wndproc);
            if removed != 0 {
                // SAFETY: Restoring original `WndProc` on `WM_NCDESTROY` detaches subclass cleanly.
                let _ = unsafe { set_window_long_ptr(hwnd, GWLP_WNDPROC, removed as isize) };
            }
            removed
        } else {
            orig
        };

        if orig != 0 {
            let forwarded_lparam = if msg == WM_NCACTIVATE { -1 } else { l_param };
            // SAFETY: `orig` is the valid previous `WndProc` saved when this subclass was installed.
            unsafe { CallWindowProcW(orig, hwnd, msg, w_param, forwarded_lparam) }
        } else {
            0
        }
    }

    unsafe extern "system" fn enum_thread_window_cb(hwnd: usize, l_param: isize) -> i32 {
        // SAFETY: `l_param` points to stack-allocated `EnumSearchState` and `hwnd` is a valid thread `HWND`.
        let (state, is_top_level) = unsafe {
            (
                &mut *(l_param as *mut EnumSearchState),
                GetWindow(hwnd, GW_OWNER) == 0,
            )
        };
        if !is_top_level {
            return 1;
        }
        let Some(rect) = get_window_rect(hwnd) else {
            return 1;
        };
        if rect.width() < 400 || rect.height() < 300 {
            return 1;
        }
        // SAFETY: `hwnd` was enumerated by Win32 and verified non-null above.
        if unsafe { IsWindowVisible(hwnd) } != 0 {
            state.visible_match = hwnd;
            return 0;
        }
        if state.any_match == 0 {
            state.any_match = hwnd;
        }
        1
    }

    unsafe extern "system" fn enum_title_window_cb(hwnd: usize, l_param: isize) -> i32 {
        let mut buf = [0u16; 128];
        // SAFETY: `l_param` points to stack-allocated `EnumTitleState` and `buf` is a 128-unit stack buffer.
        let (state, len) = unsafe {
            (
                &mut *(l_param as *mut EnumTitleState<'_>),
                GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32),
            )
        };
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]);
            if title == state.target_title {
                state.matched = hwnd;
                return 0;
            }
        }
        1
    }

    fn find_thread_window_by_title(title: &str) -> usize {
        let mut state = EnumTitleState {
            target_title: title,
            matched: 0,
        };
        // SAFETY: `state` outlives the synchronous `EnumThreadWindows` call on this thread.
        unsafe {
            let tid = GetCurrentThreadId();
            let _ = EnumThreadWindows(
                tid,
                enum_title_window_cb,
                (&mut state as *mut EnumTitleState<'_>) as isize,
            );
        }
        state.matched
    }

    pub(in crate::gui) fn is_window_truly_foreground(hwnd: usize) -> bool {
        if hwnd == 0 {
            return false;
        }
        unsafe {
            IsWindow(hwnd) != 0
                && IsWindowVisible(hwnd) != 0
                && IsIconic(hwnd) == 0
                && GetForegroundWindow() == hwnd
        }
    }

    pub(super) fn is_valid_window(hwnd: usize) -> bool {
        if hwnd == 0 {
            return false;
        }
        // SAFETY: `IsWindow` safely validates arbitrary handle integers without dereferencing.
        unsafe { IsWindow(hwnd) != 0 }
    }

    pub(in crate::gui) fn find_window_hwnd() -> usize {
        // SAFETY: `wglGetCurrentDC` and `WindowFromDC` operate on thread-local GL state.
        let dc_hwnd = unsafe {
            let hdc = wglGetCurrentDC();
            if hdc == 0 {
                0
            } else {
                WindowFromDC(hdc)
            }
        };
        if dc_hwnd != 0
            && get_window_rect(dc_hwnd).is_some_and(|r| r.width() >= 400 && r.height() >= 300)
        {
            return dc_hwnd;
        }

        let by_title = find_thread_window_by_title("ctdozlite");
        if by_title != 0 {
            return by_title;
        }

        // SAFETY: `GetActiveWindow`/`GetWindow` inspect calling thread windows and `state` outlives `EnumThreadWindows`.
        let (active, is_top_level) = unsafe {
            let active = GetActiveWindow();
            let is_top_level = active != 0 && GetWindow(active, GW_OWNER) == 0;
            (active, is_top_level)
        };
        if active != 0
            && is_top_level
            && get_window_rect(active).is_some_and(|r| r.width() >= 400 && r.height() >= 300)
        {
            return active;
        }

        let mut state = EnumSearchState {
            visible_match: 0,
            any_match: 0,
        };
        // SAFETY: `state` outlives the synchronous `EnumThreadWindows` call on this thread.
        unsafe {
            let tid = GetCurrentThreadId();
            let _ = EnumThreadWindows(
                tid,
                enum_thread_window_cb,
                (&mut state as *mut EnumSearchState) as isize,
            );
        }
        if state.visible_match != 0 {
            state.visible_match
        } else {
            state.any_match
        }
    }

    fn sync_window_styles(hwnd: usize, kind: SubclassKind) -> bool {
        if !is_valid_window(hwnd) {
            return false;
        }
        // SAFETY: `hwnd` was just verified by `IsWindow` on the GUI thread.
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let desired_style = match kind {
                SubclassKind::Main => style | MAIN_REQUIRED_STYLE_MASK,
                SubclassKind::Popup => strip_popup_style_bits(style),
            };
            let desired_ex_style = desired_ex_style_bits(kind, ex_style);
            if desired_style == style && desired_ex_style == ex_style {
                return false;
            }
            if desired_style != style {
                let _ = SetWindowLongW(hwnd, GWL_STYLE, desired_style as i32);
            }
            if desired_ex_style != ex_style {
                let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, desired_ex_style as i32);
            }
            let _ = SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            true
        }
    }

    fn install_subclass_if_missing(entry: SubclassEntry) -> bool {
        if lookup_entry(entry.hwnd).is_some() {
            return false;
        }
        let sub_ptr = frameless_subclass_wndproc as *const () as usize;
        // SAFETY: `entry.hwnd` is a valid Win32 window created on this GUI thread.
        let prev =
            unsafe { set_window_long_ptr(entry.hwnd, GWLP_WNDPROC, sub_ptr as isize) } as usize;
        if prev != 0 && prev != sub_ptr {
            store_entry(SubclassEntry {
                orig_wndproc: prev,
                ..entry
            });
            return true;
        }
        false
    }

    /// Attaches the DWM-aware frameless subclass once for the main window and syncs
    /// Windows 11 corner rounding, dark mode, and hit-test bounds.
    pub(super) fn sync_main_window_state(
        hwnd: usize,
        dark_mode: bool,
        reserve_top_right_px: i32,
        title_reserve_h_px: i32,
        border_px: i32,
        corner_px: i32,
    ) -> (bool, bool) {
        if !is_valid_window(hwnd) {
            return (false, false);
        }
        let newly_subclassed = install_subclass_if_missing(SubclassEntry {
            hwnd,
            orig_wndproc: 0,
            kind: SubclassKind::Main,
            reserve_top_right_px,
            title_reserve_h_px,
            border_px,
            corner_px,
            dark_mode: Some(dark_mode),
            max_btn_rel_rect: None,
            max_btn_pressed: false,
            max_btn_hovered: false,
        });
        if newly_subclassed {
            apply_dwm_frame_and_corners(hwnd);
            apply_dwm_dark_mode(hwnd, dark_mode);
        } else if let Some(mut entry) = lookup_entry(hwnd) {
            let dark_changed = entry.dark_mode != Some(dark_mode);
            if dark_changed {
                apply_dwm_dark_mode(hwnd, dark_mode);
            }
            if dark_changed
                || entry.reserve_top_right_px != reserve_top_right_px
                || entry.title_reserve_h_px != title_reserve_h_px
                || entry.border_px != border_px
                || entry.corner_px != corner_px
            {
                entry.reserve_top_right_px = reserve_top_right_px;
                entry.title_reserve_h_px = title_reserve_h_px;
                entry.border_px = border_px;
                entry.corner_px = corner_px;
                entry.dark_mode = Some(dark_mode);
                store_entry(entry);
            }
        }
        let style_changed = sync_window_styles(hwnd, SubclassKind::Main);
        if style_changed {
            apply_dwm_frame_and_corners(hwnd);
        }
        (newly_subclassed, style_changed)
    }

    pub(super) fn is_main_max_button_hovered(hwnd: usize) -> bool {
        lookup_entry(hwnd).is_some_and(|e| e.kind == SubclassKind::Main && e.max_btn_hovered)
    }

    pub(super) fn sync_main_max_button_rect(
        hwnd: usize,
        rel_rect: Option<(i32, i32, i32, i32)>,
    ) {
        if !is_valid_window(hwnd) {
            return;
        }
        let mut guard = wndproc_map().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = guard.iter_mut().find(|e| e.hwnd == hwnd) {
            entry.max_btn_rel_rect = rel_rect;
        }
    }

    pub(in crate::gui) fn install_main_dwm_subclass(hwnd: usize, dark_mode: bool) -> (bool, bool) {
        sync_main_window_state(hwnd, dark_mode, 180, 34, 6, 10)
    }

    /// Protects secondary frameless viewports (such as the corner notification popup) identified by
    /// their exact title on the GUI thread, returning `true` when style/subclass was just applied.
    pub(in crate::gui) fn sync_frameless_window_by_title(title: &str, rounded_corners: bool) -> bool {
        let matched = find_thread_window_by_title(title);
        if matched == 0 {
            return false;
        }
        let newly_subclassed = install_subclass_if_missing(SubclassEntry {
            hwnd: matched,
            orig_wndproc: 0,
            kind: SubclassKind::Popup,
            reserve_top_right_px: 0,
            title_reserve_h_px: 0,
            border_px: 0,
            corner_px: 0,
            dark_mode: None,
            max_btn_rel_rect: None,
            max_btn_pressed: false,
            max_btn_hovered: false,
        });
        let style_changed = sync_window_styles(matched, SubclassKind::Popup);
        if rounded_corners && (newly_subclassed || style_changed) {
            let pref = DWMWCP_ROUND;
            // SAFETY: `matched` is a valid HWND and `pref` is a stack 4-byte DWORD.
            let _ = unsafe {
                DwmSetWindowAttribute(
                    matched,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &pref,
                    std::mem::size_of::<u32>() as u32,
                )
            };
        }
        newly_subclassed || style_changed
    }

    pub(super) fn is_window_maximized(hwnd: usize) -> bool {
        if !is_valid_window(hwnd) {
            return false;
        }
        // SAFETY: `IsZoomed` safely queries maximize state for a valid `HWND`.
        unsafe { IsZoomed(hwnd) != 0 }
    }

    pub(super) fn set_window_maximized(hwnd: usize, maximized: bool) -> bool {
        if !is_valid_window(hwnd) {
            return false;
        }
        let cmd = if maximized { SW_MAXIMIZE } else { SW_RESTORE };
        // SAFETY: `ShowWindow` on the owning GUI thread plays native Windows 11 DWM animations.
        unsafe {
            let _ = ShowWindow(hwnd, cmd);
        }
        true
    }

    pub(in crate::gui) fn restore_and_focus_window(hwnd: usize) {
        if !is_valid_window(hwnd) {
            return;
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }

    pub(super) fn get_window_rect(hwnd: usize) -> Option<WinRect> {
        if !is_valid_window(hwnd) {
            return None;
        }
        let mut raw = WinRect::default();
        // SAFETY: `hwnd` is a valid Win32 window and `raw` is a properly aligned output struct.
        let ok = unsafe { GetWindowRect(hwnd, &mut raw) != 0 };
        ok.then_some(raw)
    }

    pub(super) fn set_window_rect(hwnd: usize, rect: WinRect, frame_changed: bool) {
        if !is_valid_window(hwnd) {
            return;
        }
        let mut flags = SWP_NOZORDER | SWP_NOACTIVATE;
        if frame_changed {
            flags |= SWP_FRAMECHANGED;
        }
        // SAFETY: `hwnd` was verified by `IsWindow` and width/height are clamped positive.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                0,
                rect.left,
                rect.top,
                rect.width().max(1),
                rect.height().max(1),
                flags,
            );
        }
    }

    pub(in crate::gui) fn get_cursor_pos() -> Option<(i32, i32)> {
        let mut pt = RawPoint { x: 0, y: 0 };
        // SAFETY: `pt` is a stack-allocated Win32 `POINT` initialized to zero.
        let ok = unsafe { GetCursorPos(&mut pt) != 0 };
        ok.then_some((pt.x, pt.y))
    }

    pub(super) fn get_monitor_work_area(hwnd: usize) -> Option<WinRect> {
        if !is_valid_window(hwnd) {
            return None;
        }
        // SAFETY: `MonitorFromWindow` accepts valid `HWND` and `MonitorInfo` sets `cb_size` first.
        unsafe {
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if mon == 0 {
                return None;
            }
            let mut info = MonitorInfo {
                cb_size: std::mem::size_of::<MonitorInfo>() as u32,
                rc_monitor: WinRect::default(),
                rc_work: WinRect::default(),
                dw_flags: 0,
            };
            if GetMonitorInfoW(mon, &mut info) == 0 {
                return None;
            }
            (info.rc_work.width() > 0 && info.rc_work.height() > 0).then_some(info.rc_work)
        }
    }

    pub(in crate::gui) fn active_window_work_area() -> Option<WinRect> {
        // SAFETY: `GetActiveWindow` returns the thread's active `HWND` or zero.
        let active = unsafe { GetActiveWindow() };
        if let Some(work) = get_monitor_work_area(active) {
            return Some(work);
        }
        let hwnd = find_window_hwnd();
        if let Some(work) = get_monitor_work_area(hwnd) {
            return Some(work);
        }
        let mut primary_work = WinRect::default();
        // SAFETY: `primary_work` is a stack-allocated `RECT` passed to `SPI_GETWORKAREA`.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut primary_work as *mut WinRect, 0) != 0
        };
        (ok && primary_work.width() > 0 && primary_work.height() > 0).then_some(primary_work)
    }
}

/// Decide whether the signed-in display name may appear in the custom title bar.
fn title_bar_shows_user_name(
    compact_title_bar: bool,
    is_logged_in: bool,
    app_locked: bool,
    user_name: &str,
) -> bool {
    !compact_title_bar && is_logged_in && !app_locked && !user_name.is_empty()
}

/// Decide whether the "Xem lịch sử đã lưu" button may appear in the custom title bar.
fn title_bar_shows_saved_history_btn(
    app_locked: bool,
    is_logged_in: bool,
    has_threads: bool,
) -> bool {
    !app_locked && !is_logged_in && has_threads
}

/// Decide whether the update status pill may appear in the custom title bar.
fn title_bar_shows_update_pill(
    app_locked: bool,
    has_update: bool,
    _compact_title_bar: bool,
) -> bool {
    !app_locked && has_update
}

/// Decide whether the Quick-Lock button appears in the custom title bar.
fn title_bar_shows_lock_button(
    app_locked: bool,
    has_session_or_saved_creds: bool,
    _enabled: bool,
) -> bool {
    !app_locked && has_session_or_saved_creds
}

/// Right-side top-edge width reserved for title-bar control buttons in frameless resize hit-testing.
fn title_bar_controls_reserve_width(shows_lock_btn: bool) -> f32 {
    if shows_lock_btn {
        216.0
    } else {
        180.0
    }
}

impl ZaloGuiApp {
    #[cfg(not(target_os = "windows"))]
    fn resize_cursor_for(dir: egui::ResizeDirection) -> CursorIcon {
        match dir {
            egui::ResizeDirection::NorthWest | egui::ResizeDirection::SouthEast => {
                CursorIcon::ResizeNwSe
            }
            egui::ResizeDirection::NorthEast | egui::ResizeDirection::SouthWest => {
                CursorIcon::ResizeNeSw
            }
            egui::ResizeDirection::West | egui::ResizeDirection::East => {
                CursorIcon::ResizeHorizontal
            }
            egui::ResizeDirection::North | egui::ResizeDirection::South => {
                CursorIcon::ResizeVertical
            }
        }
    }

    #[cfg(target_os = "windows")]
    pub(super) fn resolve_windows_hwnd(&mut self) -> usize {
        if !win32_frameless::is_valid_window(self.win_hwnd) {
            self.win_hwnd = win32_frameless::find_window_hwnd();
        }
        self.win_hwnd
    }

    pub(super) fn ensure_windows_frameless_subclass(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "windows")]
        {
            let hwnd = self.resolve_windows_hwnd();
            if hwnd != 0 {
                let scale = ctx.pixels_per_point();
                if scale > 0.0 {
                    let reserve_w = title_bar_controls_reserve_width(title_bar_shows_lock_button(
                        self.app_locked,
                        self.is_logged_in || self.has_saved_credentials_cached,
                        self.app_lock_config.enabled,
                    ));
                    let (newly_subclassed, style_changed) = win32_frameless::sync_main_window_state(
                        hwnd,
                        self.dark_mode,
                        (reserve_w * scale).round() as i32,
                        (34.0 * scale).round() as i32,
                        (6.0 * scale).round().max(5.0) as i32,
                        (10.0 * scale).round().max(9.0) as i32,
                    );
                    if newly_subclassed || style_changed {
                        ctx.request_repaint();
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = ctx;
    }

    pub(super) fn is_window_maximized(&self, ctx: &egui::Context) -> bool {
        #[cfg(target_os = "windows")]
        if win32_frameless::is_window_maximized(self.win_hwnd) {
            return true;
        }
        ctx.input(|i| i.viewport().maximized.unwrap_or(false))
    }

    fn toggle_maximize(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "windows")]
        {
            let hwnd = self.resolve_windows_hwnd();
            if hwnd != 0 {
                let is_max = win32_frameless::is_window_maximized(hwnd);
                if win32_frameless::set_window_maximized(hwnd, !is_max) {
                    ctx.request_repaint();
                    return;
                }
            }
        }
        let is_max = self.is_window_maximized(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
    }

    pub(super) fn expand_window_from_narrow(&mut self, ctx: &egui::Context) {
        if self.sidebar_collapsed {
            self.sidebar_collapsed = false;
            self.settings.sidebar_collapsed = false;
            self.settings.save();
        }
        #[cfg(target_os = "windows")]
        {
            let hwnd = self.resolve_windows_hwnd();
            if hwnd != 0 {
                if win32_frameless::is_window_maximized(hwnd) {
                    ctx.request_repaint();
                    return;
                }
                if let Some(cur) = win32_frameless::get_window_rect(hwnd) {
                    let ppp = ctx.pixels_per_point().max(1.0);
                    let target_w = (1000.0 * ppp).round() as i32;
                    let target_h = cur.height().max((640.0 * ppp).round() as i32);
                    let mut next = WinRect {
                        left: cur.left,
                        top: cur.top,
                        right: cur.left + target_w.max(cur.width()),
                        bottom: cur.top + target_h,
                    };
                    if let Some(work) = win32_frameless::get_monitor_work_area(hwnd) {
                        if next.right > work.right {
                            let shift = next.right - work.right;
                            next.left = (next.left - shift).max(work.left);
                            next.right = (next.left + target_w.max(cur.width())).min(work.right);
                        }
                        if next.bottom > work.bottom {
                            let shift = next.bottom - work.bottom;
                            next.top = (next.top - shift).max(work.top);
                            next.bottom = (next.top + target_h).min(work.bottom);
                        }
                    }
                    win32_frameless::set_window_rect(hwnd, next, false);
                    ctx.request_repaint();
                    return;
                }
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1000.0, 680.0)));
        ctx.request_repaint();
    }

    fn restore_before_drag_if_maximized(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "windows")]
        {
            let hwnd = self.resolve_windows_hwnd();
            if hwnd != 0 && win32_frameless::is_window_maximized(hwnd) {
                win32_frameless::set_window_maximized(hwnd, false);
                let ppp = ctx.pixels_per_point().max(1.0);
                let fallback_w = (1000.0 * ppp).round() as i32;
                let fallback_h = (640.0 * ppp).round() as i32;
                let min_w = (480.0 * ppp).round() as i32;
                let min_h = (360.0 * ppp).round() as i32;
                let restored = win32_frameless::get_window_rect(hwnd);
                let rw = restored.map_or(fallback_w, |r| r.width()).max(min_w);
                let rh = restored.map_or(fallback_h, |r| r.height()).max(min_h);
                if let (Some((cx, cy)), Some(work)) = (
                    win32_frameless::get_cursor_pos(),
                    win32_frameless::get_monitor_work_area(hwnd),
                ) {
                    let frac =
                        ((cx - work.left) as f32 / work.width().max(1) as f32).clamp(0.05, 0.95);
                    let left = cx - (rw as f32 * frac).round() as i32;
                    let top = (cy - (16.0 * ppp).round() as i32).max(work.top);
                    win32_frameless::set_window_rect(
                        hwnd,
                        WinRect {
                            left,
                            top,
                            right: left + rw,
                            bottom: top + rh,
                        },
                        false,
                    );
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = ctx;
    }

    #[cfg(target_os = "windows")]
    pub(super) fn handle_frameless_resize(&mut self, _ctx: &egui::Context) {}

    #[cfg(not(target_os = "windows"))]
    pub(super) fn handle_frameless_resize(&mut self, ctx: &egui::Context) {
        if self.is_window_maximized(ctx) {
            return;
        }

        let screen = ctx.content_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        // Keep the top-right window control buttons (Close / Max / Min / Theme / Lock)
        // clickable even right up to the top-right corner of the frameless window.
        let reserve_w = title_bar_controls_reserve_width(title_bar_shows_lock_button(
            self.app_locked,
            self.is_logged_in || self.has_saved_credentials_cached,
            self.app_lock_config.enabled,
        ));
        if pos.y < screen.top() + 34.0 && pos.x >= screen.right() - reserve_w {
            return;
        }
        let border = 5.0_f32;
        let corner = 9.0_f32;
        let left = (pos.x - screen.left()).abs() <= border;
        let right = (screen.right() - pos.x).abs() <= border;
        let top = (pos.y - screen.top()).abs() <= border;
        let bottom = (screen.bottom() - pos.y).abs() <= border;

        let left_c = (pos.x - screen.left()).abs() <= corner;
        let right_c = (screen.right() - pos.x).abs() <= corner;
        let top_c = (pos.y - screen.top()).abs() <= corner;
        let bottom_c = (screen.bottom() - pos.y).abs() <= corner;

        let dir = if top_c && left_c && (top || left) {
            Some(egui::ResizeDirection::NorthWest)
        } else if top_c && right_c && (top || right) {
            Some(egui::ResizeDirection::NorthEast)
        } else if bottom_c && left_c && (bottom || left) {
            Some(egui::ResizeDirection::SouthWest)
        } else if bottom_c && right_c && (bottom || right) {
            Some(egui::ResizeDirection::SouthEast)
        } else if left {
            Some(egui::ResizeDirection::West)
        } else if right {
            Some(egui::ResizeDirection::East)
        } else if top {
            Some(egui::ResizeDirection::North)
        } else if bottom {
            Some(egui::ResizeDirection::South)
        } else {
            None
        };

        if let Some(dir) = dir {
            ctx.set_cursor_icon(Self::resize_cursor_for(dir));
            if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
            }
        }
    }

    pub(super) fn render_custom_title_bar(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let ctx = &ui.ctx().clone();
        let is_maximized = self.is_window_maximized(ctx);
        let mut toggle_max_requested = false;
        let mut drag_started = false;
        let resizing_now = false;
        let total_unread =
            self.global_unread_count() + self.background_unread.values().sum::<usize>();
        if self.last_synced_icon_unread != Some(total_unread) {
            self.last_synced_icon_unread = Some(total_unread);
            #[cfg(not(target_os = "windows"))]
            if let Some(icon) = crate::gui::theme::load_app_icon_with_badge(total_unread) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(icon))));
            }
            self.sync_window_title_unread(ctx);
        }

        egui::Panel::top("custom_title_bar")
            .exact_size(32.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg_app)
                    .inner_margin(Margin {
                        left: 12,
                        right: 0,
                        top: 0,
                        bottom: 0,
                    })
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show_inside(ui, |ui| {
                let bar_rect = ui.max_rect();
                let mut buttons_left_x = bar_rect.right();

                ui.horizontal_centered(|ui| {
                    let (logo_rect, _) =
                        ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::hover());
                    if let Some(tex) = &self.app_logo_texture {
                        ui.painter().image(
                            tex.id(),
                            logo_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter()
                            .rect_filled(logo_rect, CornerRadius::same(5), pal.primary);
                    }

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("ctdozlite")
                            .color(pal.text_primary)
                            .size(13.5)
                            .strong(),
                    );

                    let compact_title_bar = bar_rect.width() < 560.0;
                    if !compact_title_bar {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .color(pal.text_secondary)
                                .size(11.5),
                        );
                    }

                    if title_bar_shows_user_name(
                        compact_title_bar,
                        self.is_logged_in,
                        self.app_locked,
                        &self.user_name,
                    ) {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("·  {}", truncate_chars(&self.user_name, 18)))
                                .color(pal.text_secondary)
                                .size(12.0),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;

                        let (close_rect, close_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 32.0), Sense::click());
                        if close_resp.hovered() {
                            ui.painter().rect_filled(
                                close_rect,
                                CornerRadius::ZERO,
                                Color32::from_rgb(232, 17, 35),
                            );
                        }
                        let close_fg = if close_resp.hovered() {
                            Color32::WHITE
                        } else {
                            pal.text_secondary
                        };
                        let cc = close_rect.center();
                        let d = 4.6_f32;
                        ui.painter().line_segment(
                            [Pos2::new(cc.x - d, cc.y - d), Pos2::new(cc.x + d, cc.y + d)],
                            Stroke::new(1.4_f32, close_fg),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(cc.x + d, cc.y - d), Pos2::new(cc.x - d, cc.y + d)],
                            Stroke::new(1.4_f32, close_fg),
                        );
                        let to_tray = self.hides_to_tray();
                        let close_resp = close_resp.on_hover_text(if to_tray {
                            "Ẩn xuống khay hệ thống (thoát: menu icon khay hoặc Ctrl+Q)"
                        } else {
                            "Đóng ứng dụng (Ctrl+Q)"
                        });
                        if close_resp.clicked() {
                            #[cfg(windows)]
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                ctx.request_repaint();
                            }
                            #[cfg(not(windows))]
                            if to_tray {
                                self.try_trigger_lock(ctx);
                                #[cfg(target_os = "macos")]
                                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                                #[cfg(not(target_os = "macos"))]
                                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            } else {
                                self.allow_quit = true;
                                if let Some(tx) = WORKER_TX.get() {
                                    let _ = tx.send(WorkerCmd::EndCall);
                                }
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }

                        let (max_rect, max_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 32.0), Sense::click());
                        #[cfg(target_os = "windows")]
                        if self.win_hwnd != 0 {
                            let scale = ctx.pixels_per_point();
                            if scale > 0.0 {
                                win32_frameless::sync_main_max_button_rect(
                                    self.win_hwnd,
                                    Some((
                                        (max_rect.min.x * scale).round() as i32,
                                        (max_rect.min.y * scale).round() as i32,
                                        (max_rect.max.x * scale).round() as i32,
                                        (max_rect.max.y * scale).round() as i32,
                                    )),
                                );
                            }
                        }
                        #[cfg(target_os = "windows")]
                        let nc_max_hovered =
                            win32_frameless::is_main_max_button_hovered(self.win_hwnd);
                        #[cfg(not(target_os = "windows"))]
                        let nc_max_hovered = false;
                        let max_hovered = max_resp.hovered() || nc_max_hovered;
                        if max_hovered {
                            ui.painter()
                                .rect_filled(max_rect, CornerRadius::ZERO, pal.bg_hover);
                        }
                        let max_fg = if max_hovered {
                            pal.text_primary
                        } else {
                            pal.text_secondary
                        };
                        let mc = max_rect.center();
                        if is_maximized {
                            let back = Rect::from_center_size(
                                Pos2::new(mc.x + 1.2, mc.y - 1.2),
                                Vec2::splat(7.8),
                            );
                            let front = Rect::from_center_size(
                                Pos2::new(mc.x - 1.2, mc.y + 1.2),
                                Vec2::splat(7.8),
                            );
                            ui.painter()
                                .rect_stroke(back, CornerRadius::same(1), Stroke::new(1.25_f32, max_fg), egui::StrokeKind::Middle);
                            ui.painter().rect_filled(
                                front,
                                CornerRadius::same(1),
                                if max_hovered {
                                    pal.bg_hover
                                } else {
                                    pal.bg_app
                                },
                            );
                            ui.painter()
                                .rect_stroke(front, CornerRadius::same(1), Stroke::new(1.25_f32, max_fg), egui::StrokeKind::Middle);
                        } else {
                            let sq = Rect::from_center_size(mc, Vec2::splat(9.5));
                            ui.painter()
                                .rect_stroke(sq, CornerRadius::same(1), Stroke::new(1.3_f32, max_fg), egui::StrokeKind::Middle);
                        }
                        let max_tip = if is_maximized {
                            "Khôi phục kích thước"
                        } else {
                            "Phóng to toàn màn hình"
                        };
                        let max_resp = max_resp.on_hover_text(max_tip);
                        if nc_max_hovered && !max_resp.hovered() {
                            egui::Tooltip::always_open(
                                ctx.clone(),
                                ui.layer_id(),
                                max_resp.id.with("nc_tooltip"),
                                max_rect,
                            )
                            .show(|ui| {
                                ui.label(max_tip);
                            });
                        }
                        if max_resp.clicked() {
                            toggle_max_requested = true;
                        }

                        let (min_rect, min_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 32.0), Sense::click());
                        if min_resp.hovered() {
                            ui.painter()
                                .rect_filled(min_rect, CornerRadius::ZERO, pal.bg_hover);
                        }
                        let min_fg = if min_resp.hovered() {
                            pal.text_primary
                        } else {
                            pal.text_secondary
                        };
                        let mnc = min_rect.center();
                        ui.painter().line_segment(
                            [Pos2::new(mnc.x - 5.0, mnc.y), Pos2::new(mnc.x + 5.0, mnc.y)],
                            Stroke::new(1.4_f32, min_fg),
                        );
                        if min_resp.on_hover_text("Thu nhỏ").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        let (title_div, _) =
                            ui.allocate_exact_size(Vec2::new(11.0, 32.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(title_div.center().x, title_div.top() + 9.0),
                                Pos2::new(title_div.center().x, title_div.bottom() - 9.0),
                            ],
                            Stroke::new(1.0_f32, pal.border),
                        );

                        let (th_rect, th_resp) =
                            ui.allocate_exact_size(Vec2::new(36.0, 32.0), Sense::click());
                        if th_resp.hovered() {
                            ui.painter()
                                .rect_filled(th_rect, CornerRadius::ZERO, pal.bg_hover);
                        }
                        let th_icon = if self.dark_mode {
                            lucide::SUN
                        } else {
                            lucide::MOON
                        };
                        ui.painter().text(
                            th_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            th_icon,
                            FontId::proportional(13.5),
                            if th_resp.hovered() {
                                pal.text_primary
                            } else {
                                pal.text_muted
                            },
                        );
                        if th_resp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Chuyển đổi giao diện Sáng / Tối")
                            .clicked()
                        {
                            self.dark_mode = !self.dark_mode;
                            self.settings.theme_mode = if self.dark_mode {
                                "dark".to_string()
                            } else {
                                "light".to_string()
                            };
                            crate::os_theme::set_system_active(false);
                            let _ = self.settings.save();
                            self.theme_dirty = true;
                        }

                        buttons_left_x = th_rect.left();

                        if title_bar_shows_lock_button(
                            self.app_locked,
                            self.is_logged_in || self.has_saved_credentials_cached,
                            self.app_lock_config.enabled,
                        ) {
                            let (lock_rect, lock_resp) =
                                ui.allocate_exact_size(Vec2::new(36.0, 32.0), Sense::click());
                            if lock_resp.hovered() {
                                ui.painter()
                                    .rect_filled(lock_rect, CornerRadius::ZERO, pal.bg_hover);
                            }
                            let (lock_color, lock_tip) = if self.app_lock_config.enabled {
                                (
                                    if lock_resp.hovered() {
                                        pal.primary_hover
                                    } else {
                                        pal.primary
                                    },
                                    if cfg!(target_os = "macos") {
                                        "Khoá ứng dụng (Cmd+L)"
                                    } else {
                                        "Khoá ứng dụng (Ctrl+L)"
                                    },
                                )
                            } else {
                                (
                                    if lock_resp.hovered() {
                                        pal.text_primary
                                    } else {
                                        pal.text_muted
                                    },
                                    "Thiết lập khoá ứng dụng (App Lock)",
                                )
                            };
                            ui.painter().text(
                                lock_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                lucide::LOCK,
                                FontId::proportional(13.5),
                                lock_color,
                            );
                            if lock_resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(lock_tip)
                                .clicked()
                            {
                                if self.app_lock_config.enabled {
                                    self.refresh_saved_credentials_cache();
                                    if self.is_logged_in || self.has_saved_credentials_cached {
                                        self.lock_now(ctx);
                                    }
                                } else if self.is_logged_in {
                                    self.open_app_lock_setup_modal(ctx);
                                } else {
                                    self.show_toast("Đăng nhập để thiết lập Khoá ứng dụng");
                                }
                            }
                            buttons_left_x = lock_rect.left();
                        }

                        if self.is_logged_in && !self.app_locked {
                            let up_count = self
                                .active_uploads
                                .values()
                                .filter(|u| u.epoch == self.active_account_epoch)
                                .count();
                            let dl_origin = self.download_origin();
                            let dl_count = self
                                .active_downloads
                                .values()
                                .filter(|d| d.origin == dl_origin)
                                .count();
                            let sync_busy = crate::history_sync::PHONE_SYNC_RUNNING
                                .load(std::sync::atomic::Ordering::Relaxed)
                                || crate::history_sync::RUNNING
                                    .load(std::sync::atomic::Ordering::Relaxed);
                            let active_total = up_count + dl_count + usize::from(sync_busy);
                            let has_recent_err =
                                self.recent_transfers.iter().any(|r| r.error.is_some());

                            if active_total > 0 {
                                let mut frac_sum = 0.0_f32;
                                let mut frac_cnt = 0usize;
                                let mut any_indet = false;
                                for u in self
                                    .active_uploads
                                    .values()
                                    .filter(|u| u.epoch == self.active_account_epoch)
                                {
                                    if u.total == 0 || u.uploaded == 0 || u.finalizing {
                                        any_indet = true;
                                    } else {
                                        frac_sum += crate::chat::upload_progress_fraction(
                                            u.uploaded,
                                            u.total,
                                            u.finalizing,
                                        );
                                        frac_cnt += 1;
                                    }
                                }
                                for d in self
                                    .active_downloads
                                    .values()
                                    .filter(|d| d.origin == dl_origin)
                                {
                                    if let Some(tot) = d.total.filter(|&t| t > 0) {
                                        frac_sum += (d.received as f64 / tot as f64)
                                            .max(0.0)
                                            .min(1.0) as f32;
                                        frac_cnt += 1;
                                    } else {
                                        any_indet = true;
                                    }
                                }
                                if up_count == 0 && dl_count == 0 && sync_busy {
                                    let p = self.phone_sync_progress.max(0.0).min(1.0);
                                    if p > 0.01 {
                                        frac_sum += p;
                                        frac_cnt += 1;
                                    } else {
                                        any_indet = true;
                                    }
                                }
                                let avg_frac = if frac_cnt > 0 {
                                    frac_sum / frac_cnt as f32
                                } else {
                                    0.0
                                };
                                let pill_w = if compact_title_bar { 36.0 } else { 112.0 };
                                let (st_rect, st_resp) =
                                    ui.allocate_exact_size(Vec2::new(pill_w, 24.0), Sense::click());
                                let fill = if self.status_center_open {
                                    pal.bg_selected
                                } else if st_resp.hovered() {
                                    pal.primary.gamma_multiply(0.22)
                                } else {
                                    pal.soft_tint(pal.primary)
                                };
                                ui.painter().rect_filled(st_rect, CornerRadius::same(6), fill);
                                ui.painter().rect_stroke(
                                    st_rect,
                                    CornerRadius::same(6),
                                    Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)),
                                    egui::StrokeKind::Inside,
                                );
                                let badge_center = if compact_title_bar {
                                    st_rect.center()
                                } else {
                                    Pos2::new(st_rect.left() + 14.0, st_rect.center().y)
                                };
                                let badge_rect =
                                    Rect::from_center_size(badge_center, Vec2::splat(16.0));
                                let track_col = pal.border.gamma_multiply(0.55);
                                if any_indet && frac_cnt == 0 {
                                    let phase = (ctx.input(|i| i.time) * 0.85) as f32;
                                    paint_rounded_rect_indeterminate_arc(
                                        ui.painter(),
                                        badge_rect,
                                        4.0,
                                        phase,
                                        1.8,
                                        track_col,
                                        pal.primary,
                                    );
                                } else {
                                    paint_rounded_rect_progress_border(
                                        ui.painter(),
                                        badge_rect,
                                        4.0,
                                        avg_frac,
                                        1.8,
                                        track_col,
                                        pal.primary,
                                    );
                                }
                                let icon_glyph = if up_count > 0 && dl_count == 0 {
                                    lucide::FILE_TEXT
                                } else if dl_count > 0 && up_count == 0 {
                                    lucide::DOWNLOAD
                                } else {
                                    lucide::REFRESH
                                };
                                draw_lucide_icon(
                                    ui.painter(),
                                    badge_center,
                                    icon_glyph,
                                    9.0,
                                    pal.primary_hover,
                                );
                                if !compact_title_bar {
                                    let label = if up_count > 0 && dl_count == 0 && !sync_busy {
                                        if frac_cnt > 0 {
                                            format!("Tải lên {:.0}%", avg_frac * 100.0)
                                        } else {
                                            format!("Tải lên ({up_count})")
                                        }
                                    } else if dl_count > 0 && up_count == 0 && !sync_busy {
                                        if frac_cnt > 0 {
                                            format!("Đang tải {:.0}%", avg_frac * 100.0)
                                        } else {
                                            format!("Đang tải ({dl_count})")
                                        }
                                    } else if up_count == 0 && dl_count == 0 && sync_busy {
                                        "Đồng bộ…".to_string()
                                    } else {
                                        format!("Đang xử lý ({active_total})")
                                    };
                                    ui.painter().text(
                                        Pos2::new(st_rect.left() + 28.0, st_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        label,
                                        FontId::proportional(11.2),
                                        pal.text_primary,
                                    );
                                }
                                ctx.request_repaint_after(Duration::from_millis(80));
                                if st_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Trung tâm trạng thái (tải lên / tải xuống / đồng bộ)")
                                    .clicked()
                                {
                                    self.status_center_open = !self.status_center_open;
                                    if self.status_center_open {
                                        self.sync_popover_open = false;
                                        let opened_frame = ctx.cumulative_frame_nr();
                                        ctx.data_mut(|d| {
                                            d.insert_temp(
                                                Id::new("status_center_opened_frame"),
                                                opened_frame,
                                            );
                                        });
                                    }
                                }
                                buttons_left_x = st_rect.left() - 6.0;
                            } else {
                                let (st_rect, st_resp) =
                                    ui.allocate_exact_size(Vec2::new(36.0, 32.0), Sense::click());
                                if self.status_center_open {
                                    ui.painter().rect_filled(
                                        st_rect,
                                        CornerRadius::ZERO,
                                        pal.bg_selected,
                                    );
                                } else if st_resp.hovered() {
                                    ui.painter().rect_filled(
                                        st_rect,
                                        CornerRadius::ZERO,
                                        pal.bg_hover,
                                    );
                                }
                                ui.painter().text(
                                    st_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    lucide::BELL,
                                    FontId::proportional(13.5),
                                    if self.status_center_open {
                                        pal.primary
                                    } else if st_resp.hovered() {
                                        pal.text_primary
                                    } else {
                                        pal.text_muted
                                    },
                                );
                                if has_recent_err {
                                    ui.painter().circle_filled(
                                        Pos2::new(st_rect.center().x + 6.0, st_rect.center().y - 6.0),
                                        3.0,
                                        pal.danger,
                                    );
                                }
                                if st_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Trung tâm trạng thái")
                                    .clicked()
                                {
                                    self.status_center_open = !self.status_center_open;
                                    if self.status_center_open {
                                        self.sync_popover_open = false;
                                        let opened_frame = ctx.cumulative_frame_nr();
                                        ctx.data_mut(|d| {
                                            d.insert_temp(
                                                Id::new("status_center_opened_frame"),
                                                opened_frame,
                                            );
                                        });
                                    }
                                }
                                buttons_left_x = st_rect.left();
                            }
                        }

                        if !self.app_locked {
                            if let Some(ref upd) = self.update_info {
                                if title_bar_shows_update_pill(
                                    self.app_locked,
                                    upd.has_update,
                                    compact_title_bar,
                                ) {
                                    ui.add_space(6.0);
                                    let icon_only_update = bar_rect.width() < 760.0;
                                    let badge_txt = if icon_only_update {
                                        if self.update_downloading {
                                            lucide::REFRESH.to_string()
                                        } else {
                                            lucide::SPARKLES.to_string()
                                        }
                                    } else if self.update_downloading {
                                        let (dl, tot) = self.update_progress.unwrap_or((0, 0));
                                        if tot > 0 {
                                            let pct = ((dl as f64 / tot as f64) * 100.0).clamp(0.0, 100.0);
                                            format!("{} Đang cập nhật {pct:.0}%", lucide::REFRESH)
                                        } else {
                                            format!("{} Đang tải cập nhật…", lucide::REFRESH)
                                        }
                                    } else {
                                        format!("{} Cập nhật mới v{}", lucide::SPARKLES, upd.latest_version)
                                    };
                                    let mut upd_pill = egui::Button::new(
                                        RichText::new(badge_txt)
                                            .size(if icon_only_update { 12.5 } else { 11.2 })
                                            .color(pal.primary_fg)
                                            .strong(),
                                    )
                                    .fill(pal.primary)
                                    .corner_radius(CornerRadius::same(5));
                                    if icon_only_update {
                                        upd_pill = upd_pill.min_size(Vec2::new(26.0, 22.0));
                                    }
                                    let r = ui
                                        .add(upd_pill)
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text(format!(
                                            "Đã có phiên bản v{} trên GitHub Releases — Bấm để xem chi tiết & cập nhật tự động",
                                            upd.latest_version
                                        ));
                                    buttons_left_x = r.rect.left() - 8.0;
                                    if r.clicked() {
                                        self.update_modal_open = true;
                                        self.update_banner_dismissed = false;
                                    }
                                }
                            }
                        }

                        if title_bar_shows_saved_history_btn(
                            self.app_locked,
                            self.is_logged_in,
                            !self.threads.is_empty(),
                        ) {
                            ui.add_space(8.0);
                            let hist_btn = egui::Button::new(
                                RichText::new("Xem lịch sử đã lưu")
                                    .size(11.5)
                                    .color(pal.primary_hover)
                                    .strong(),
                            )
                            .fill(pal.soft_tint(pal.primary))
                            .stroke(Stroke::new(1.0_f32, pal.soft_stroke(pal.primary)))
                            .corner_radius(CornerRadius::same(5));
                            let r = ui
                                .add(hist_btn)
                                .on_hover_cursor(CursorIcon::PointingHand);
                            buttons_left_x = r.rect.left() - 8.0;
                            if r.clicked() {
                                self.is_logged_in = true;
                            }
                        }
                    });
                });

                // 3. Interactive drag / double-click region covering everything left of the control buttons
                let drag_rect = Rect::from_min_max(
                    bar_rect.min,
                    Pos2::new((buttons_left_x - 2.0).max(bar_rect.left() + 40.0), bar_rect.max.y),
                );
                let drag_resp = ui.interact(
                    drag_rect,
                    Id::new("custom_title_bar_drag"),
                    Sense::click_and_drag(),
                );
                if !resizing_now && drag_resp.double_clicked() {
                    toggle_max_requested = true;
                } else if !resizing_now && drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    drag_started = true;
                }
            });

        if toggle_max_requested {
            self.toggle_maximize(ctx);
        } else if drag_started {
            self.restore_before_drag_if_maximized(ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }
}
