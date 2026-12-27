// Custom frameless Win32 window chrome for ctdozlite messenger (Blood C FFI).
// - Removes default OS titlebar cleanly via WM_NCCALCSIZE + WS_THICKFRAME
// - Preserves native resize edges, Aero Snap, double-click maximize, and Win11 rounded corners
// - Maps top 30pt titlebar (excluding right-side custom controls) to HTCAPTION for smooth native drag

#ifdef _WIN32

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <dwmapi.h>
#include <stdint.h>
#include <stddef.h>

#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif
#ifndef DWMWCP_ROUND
#define DWMWCP_ROUND 2
#endif

typedef struct {
    HWND hwnd;
    WNDPROC orig_proc;
    int caption_h_pt;
    int right_controls_w_pt;
} SubclassEntry;

#define MAX_SUBCLASSED 8
static SubclassEntry g_entries[MAX_SUBCLASSED];
static int g_entry_count = 0;

static SubclassEntry* find_entry(HWND hwnd) {
    for (int i = 0; i < g_entry_count; i++) {
        if (g_entries[i].hwnd == hwnd) return &g_entries[i];
    }
    return NULL;
}

static void remove_entry(HWND hwnd) {
    for (int i = 0; i < g_entry_count; i++) {
        if (g_entries[i].hwnd == hwnd) {
            g_entries[i] = g_entries[g_entry_count - 1];
            g_entry_count--;
            return;
        }
    }
}

static UINT window_dpi(HWND hwnd) {
    typedef UINT (WINAPI *GetDpiForWindowFn)(HWND);
    static GetDpiForWindowFn fn = NULL;
    static int resolved = 0;
    if (!resolved) {
        resolved = 1;
        HMODULE u32 = GetModuleHandleW(L"user32.dll");
        if (u32) fn = (GetDpiForWindowFn)GetProcAddress(u32, "GetDpiForWindow");
    }
    if (fn) {
        UINT d = fn(hwnd);
        if (d >= 72) return d;
    }
    return 96;
}

static LRESULT CALLBACK ctdo_frameless_wndproc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    SubclassEntry* ent = find_entry(hwnd);
    if (!ent) return DefWindowProcW(hwnd, msg, wParam, lParam);
    WNDPROC orig = ent->orig_proc;

    if (msg == WM_NCCALCSIZE && wParam == TRUE) {
        // When maximized, inset by resize frame so content never spills off-monitor
        if (IsZoomed(hwnd)) {
            NCCALCSIZE_PARAMS* p = (NCCALCSIZE_PARAMS*)lParam;
            int fx = GetSystemMetrics(SM_CXFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
            int fy = GetSystemMetrics(SM_CYFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
            p->rgrc[0].left += fx;
            p->rgrc[0].right -= fx;
            p->rgrc[0].top += fy;
            p->rgrc[0].bottom -= fy;
        }
        return 0;
    }

    if (msg == WM_NCHITTEST) {
        POINT pt = { (int)(short)LOWORD(lParam), (int)(short)HIWORD(lParam) };
        RECT wr;
        GetWindowRect(hwnd, &wr);
        UINT dpi = window_dpi(hwnd);
        int border = (int)((6 * dpi + 48) / 96);
        int cap_h = (int)((ent->caption_h_pt * (int)dpi + 48) / 96);
        int right_w = (int)((ent->right_controls_w_pt * (int)dpi + 48) / 96);

        if (!IsZoomed(hwnd)) {
            int on_l = pt.x < wr.left + border;
            int on_r = pt.x >= wr.right - border;
            int on_t = pt.y < wr.top + border;
            int on_b = pt.y >= wr.bottom - border;
            if (on_t && on_l) return HTTOPLEFT;
            if (on_t && on_r) return HTTOPRIGHT;
            if (on_b && on_l) return HTBOTTOMLEFT;
            if (on_b && on_r) return HTBOTTOMRIGHT;
            if (on_l) return HTLEFT;
            if (on_r) return HTRIGHT;
            if (on_t) return HTTOP;
            if (on_b) return HTBOTTOM;
        }

        // Top custom titlebar drag zone (excluding right-side interactive buttons)
        if (pt.y >= wr.top && pt.y < wr.top + cap_h) {
            if (pt.x < wr.right - right_w) {
                return HTCAPTION;
            }
            return HTCLIENT;
        }
    }

    if (msg == WM_NCDESTROY) {
        SetWindowLongPtrW(hwnd, GWLP_WNDPROC, (LONG_PTR)orig);
        remove_entry(hwnd);
        return CallWindowProcW(orig, hwnd, msg, wParam, lParam);
    }

    return CallWindowProcW(orig, hwnd, msg, wParam, lParam);
}

typedef struct {
    const wchar_t* target;
    int match_suffix;
    HWND found;
} FindCtx;

static BOOL CALLBACK enum_thread_cb(HWND hwnd, LPARAM lp) {
    FindCtx* ctx = (FindCtx*)lp;
    if (!IsWindowVisible(hwnd)) return TRUE;
    wchar_t buf[256];
    int len = GetWindowTextW(hwnd, buf, 256);
    if (len <= 0) return TRUE;
    size_t tlen = wcslen(ctx->target);
    if (ctx->match_suffix) {
        if ((size_t)len >= tlen && wcscmp(buf + (len - (int)tlen), ctx->target) == 0) {
            ctx->found = hwnd;
            return FALSE;
        }
    } else {
        if (wcscmp(buf, ctx->target) == 0) {
            ctx->found = hwnd;
            return FALSE;
        }
    }
    return TRUE;
}

static HWND find_window_by_kind(int32_t kind) {
    // kind 0 = BuddyList ("ctdozlite messenger"), kind 1 = Chat (ends with "- Instant Message")
    FindCtx ctx;
    ctx.target = (kind == 0) ? L"ctdozlite messenger" : L"Instant Message";
    ctx.match_suffix = (kind == 0) ? 0 : 1;
    ctx.found = NULL;
    EnumThreadWindows(GetCurrentThreadId(), enum_thread_cb, (LPARAM)&ctx);
    return ctx.found;
}

int32_t ctdo_win_make_frameless(int32_t kind, int32_t caption_h_pt, int32_t right_controls_w_pt) {
    HWND hwnd = find_window_by_kind(kind);
    if (!hwnd) return 0;

    SubclassEntry* existing = find_entry(hwnd);
    if (existing) {
        existing->caption_h_pt = caption_h_pt;
        existing->right_controls_w_pt = right_controls_w_pt;
        return 1;
    }
    if (g_entry_count >= MAX_SUBCLASSED) return 0;

    LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    LONG_PTR new_style = (style & ~WS_CAPTION) | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_VISIBLE;
    SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);

    DWORD corner = DWMWCP_ROUND;
    DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner, sizeof(corner));

    WNDPROC orig = (WNDPROC)SetWindowLongPtrW(hwnd, GWLP_WNDPROC, (LONG_PTR)ctdo_frameless_wndproc);
    g_entries[g_entry_count].hwnd = hwnd;
    g_entries[g_entry_count].orig_proc = orig;
    g_entries[g_entry_count].caption_h_pt = caption_h_pt;
    g_entries[g_entry_count].right_controls_w_pt = right_controls_w_pt;
    g_entry_count++;

    SetWindowPos(hwnd, NULL, 0, 0, 0, 0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    return 1;
}

void ctdo_win_minimize(int32_t kind) {
    HWND hwnd = find_window_by_kind(kind);
    if (hwnd) ShowWindow(hwnd, SW_MINIMIZE);
}

void ctdo_win_toggle_maximize(int32_t kind) {
    HWND hwnd = find_window_by_kind(kind);
    if (hwnd) ShowWindow(hwnd, IsZoomed(hwnd) ? SW_RESTORE : SW_MAXIMIZE);
}

#else

#include <stdint.h>
int32_t ctdo_win_make_frameless(int32_t kind, int32_t caption_h_pt, int32_t right_controls_w_pt) {
    (void)kind; (void)caption_h_pt; (void)right_controls_w_pt;
    return 0;
}
void ctdo_win_minimize(int32_t kind) { (void)kind; }
void ctdo_win_toggle_maximize(int32_t kind) { (void)kind; }

#endif
