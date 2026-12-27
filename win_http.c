#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <winhttp.h>
#include <stdint.h>
#include <stddef.h>
#include <string.h>

typedef struct CtdoHttpMeta {
    int32_t status;
    uint64_t body_len;
    uint64_t cookie_len;
} CtdoHttpMeta;

static wchar_t* utf8_to_wide(const uint8_t* ptr, size_t len, int* out_chars) {
    if (!ptr || len == 0) {
        wchar_t* empty = (wchar_t*)HeapAlloc(GetProcessHeap(), 0, sizeof(wchar_t));
        if (empty) empty[0] = 0;
        if (out_chars) *out_chars = 0;
        return empty;
    }
    int needed = MultiByteToWideChar(CP_UTF8, 0, (const char*)ptr, (int)len, NULL, 0);
    if (needed <= 0) return NULL;
    wchar_t* buf = (wchar_t*)HeapAlloc(GetProcessHeap(), 0, (size_t)(needed + 1) * sizeof(wchar_t));
    if (!buf) return NULL;
    MultiByteToWideChar(CP_UTF8, 0, (const char*)ptr, (int)len, buf, needed);
    buf[needed] = 0;
    if (out_chars) *out_chars = needed;
    return buf;
}

static void extract_zpw_sek_from_header(const wchar_t* hdr, uint8_t* out_cookie, size_t out_cap, uint64_t* out_len) {
    if (!hdr || !out_cookie || out_cap == 0 || !out_len || *out_len > 0) return;
    int utf8_len = WideCharToMultiByte(CP_UTF8, 0, hdr, -1, NULL, 0, NULL, NULL);
    if (utf8_len <= 1) return;
    char* tmp = (char*)HeapAlloc(GetProcessHeap(), 0, (size_t)utf8_len);
    if (!tmp) return;
    WideCharToMultiByte(CP_UTF8, 0, hdr, -1, tmp, utf8_len, NULL, NULL);

    const char* p = tmp;
    while (*p == ' ' || *p == '\t') p++;
    if (strncmp(p, "zpw_sek=", 8) == 0) {
        const char* val = p + 8;
        const char* end = val;
        while (*end && *end != ';' && *end != '\r' && *end != '\n') end++;
        size_t n = (size_t)(end - val);
        if (n > 0 && !(n == 7 && strncmp(val, "EXPIRED", 7) == 0)) {
            if (n > out_cap) n = out_cap;
            memcpy(out_cookie, val, n);
            *out_len = (uint64_t)n;
        }
    }
    HeapFree(GetProcessHeap(), 0, tmp);
}

int32_t ctdo_http_request(
    const uint8_t* method_ptr, size_t method_len,
    const uint8_t* url_ptr, size_t url_len,
    const uint8_t* cookie_ptr, size_t cookie_len,
    const uint8_t* body_ptr, size_t body_len,
    int32_t timeout_ms,
    uint8_t* out_buf, size_t out_cap,
    uint8_t* out_cookie, size_t out_cookie_cap,
    CtdoHttpMeta* meta
) {
    if (!meta) return -1;
    meta->status = 0;
    meta->body_len = 0;
    meta->cookie_len = 0;

    int w_method_len = 0, w_url_len = 0, w_cookie_len = 0;
    wchar_t* w_method = utf8_to_wide(method_ptr, method_len, &w_method_len);
    wchar_t* w_url = utf8_to_wide(url_ptr, url_len, &w_url_len);
    wchar_t* w_cookie = utf8_to_wide(cookie_ptr, cookie_len, &w_cookie_len);

    if (!w_method || !w_url || w_url_len == 0) {
        if (w_method) HeapFree(GetProcessHeap(), 0, w_method);
        if (w_url) HeapFree(GetProcessHeap(), 0, w_url);
        if (w_cookie) HeapFree(GetProcessHeap(), 0, w_cookie);
        return -2;
    }

    URL_COMPONENTSW uc;
    memset(&uc, 0, sizeof(uc));
    uc.dwStructSize = sizeof(uc);
    uc.dwHostNameLength = (DWORD)-1;
    uc.dwUrlPathLength = (DWORD)-1;
    uc.dwExtraInfoLength = (DWORD)-1;

    if (!WinHttpCrackUrl(w_url, (DWORD)w_url_len, 0, &uc)) {
        HeapFree(GetProcessHeap(), 0, w_method);
        HeapFree(GetProcessHeap(), 0, w_url);
        if (w_cookie) HeapFree(GetProcessHeap(), 0, w_cookie);
        return -3;
    }

    wchar_t* w_host = (wchar_t*)HeapAlloc(GetProcessHeap(), 0, (size_t)(uc.dwHostNameLength + 1) * sizeof(wchar_t));
    size_t path_total = (size_t)uc.dwUrlPathLength + (size_t)uc.dwExtraInfoLength;
    wchar_t* w_path = (wchar_t*)HeapAlloc(GetProcessHeap(), 0, (path_total + 2) * sizeof(wchar_t));
    if (!w_host || !w_path) {
        if (w_host) HeapFree(GetProcessHeap(), 0, w_host);
        if (w_path) HeapFree(GetProcessHeap(), 0, w_path);
        HeapFree(GetProcessHeap(), 0, w_method);
        HeapFree(GetProcessHeap(), 0, w_url);
        if (w_cookie) HeapFree(GetProcessHeap(), 0, w_cookie);
        return -4;
    }
    memcpy(w_host, uc.lpszHostName, (size_t)uc.dwHostNameLength * sizeof(wchar_t));
    w_host[uc.dwHostNameLength] = 0;

    if (path_total == 0) {
        w_path[0] = L'/';
        w_path[1] = 0;
    } else {
        size_t pos = 0;
        if (uc.dwUrlPathLength > 0) {
            memcpy(w_path + pos, uc.lpszUrlPath, (size_t)uc.dwUrlPathLength * sizeof(wchar_t));
            pos += uc.dwUrlPathLength;
        }
        if (uc.dwExtraInfoLength > 0) {
            memcpy(w_path + pos, uc.lpszExtraInfo, (size_t)uc.dwExtraInfoLength * sizeof(wchar_t));
            pos += uc.dwExtraInfoLength;
        }
        w_path[pos] = 0;
    }

    int32_t ret = 0;
    HINTERNET hSession = NULL;
    HINTERNET hConnect = NULL;
    HINTERNET hRequest = NULL;

    hSession = WinHttpOpen(
        L"Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) ZaloPC/26.11.12 Chrome/128.0.0.0 Electron/32.0.0 Safari/537.36",
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_NO_PROXY_NAME,
        WINHTTP_NO_PROXY_BYPASS,
        0
    );
    if (!hSession) {
        ret = -10;
        goto cleanup;
    }

    int tmo = timeout_ms > 0 ? timeout_ms : 15000;
    WinHttpSetTimeouts(hSession, tmo, tmo, tmo, tmo);

    DWORD decomp = WINHTTP_DECOMPRESSION_FLAG_ALL;
    WinHttpSetOption(hSession, WINHTTP_OPTION_DECOMPRESSION, &decomp, sizeof(decomp));

    hConnect = WinHttpConnect(hSession, w_host, uc.nPort, 0);
    if (!hConnect) {
        ret = -11;
        goto cleanup;
    }

    DWORD flags = (uc.nScheme == INTERNET_SCHEME_HTTPS) ? WINHTTP_FLAG_SECURE : 0;
    hRequest = WinHttpOpenRequest(
        hConnect,
        w_method,
        w_path,
        NULL,
        L"https://chat.zalo.me/",
        WINHTTP_DEFAULT_ACCEPT_TYPES,
        flags
    );
    if (!hRequest) {
        ret = -12;
        goto cleanup;
    }

    WinHttpAddRequestHeaders(hRequest, L"Origin: https://chat.zalo.me\r\n", (DWORD)-1, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
    WinHttpAddRequestHeaders(hRequest, L"Accept: application/json, text/plain, */*\r\n", (DWORD)-1, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);

    if (w_method_len == 4 && w_method[0] == L'P' && w_method[1] == L'O') {
        WinHttpAddRequestHeaders(hRequest, L"Content-Type: application/x-www-form-urlencoded\r\n", (DWORD)-1, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
    }

    if (w_cookie && w_cookie_len > 0) {
        size_t hdr_chars = (size_t)w_cookie_len + 12;
        wchar_t* cookie_hdr = (wchar_t*)HeapAlloc(GetProcessHeap(), 0, hdr_chars * sizeof(wchar_t));
        if (cookie_hdr) {
            memcpy(cookie_hdr, L"Cookie: ", 8 * sizeof(wchar_t));
            memcpy(cookie_hdr + 8, w_cookie, (size_t)w_cookie_len * sizeof(wchar_t));
            cookie_hdr[8 + w_cookie_len] = L'\r';
            cookie_hdr[9 + w_cookie_len] = L'\n';
            cookie_hdr[10 + w_cookie_len] = 0;
            WinHttpAddRequestHeaders(hRequest, cookie_hdr, (DWORD)-1, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
            HeapFree(GetProcessHeap(), 0, cookie_hdr);
        }
    }

    LPVOID send_ptr = (body_ptr && body_len > 0) ? (LPVOID)body_ptr : WINHTTP_NO_REQUEST_DATA;
    DWORD send_len = (body_ptr && body_len > 0) ? (DWORD)body_len : 0;

    if (!WinHttpSendRequest(hRequest, WINHTTP_NO_ADDITIONAL_HEADERS, 0, send_ptr, send_len, send_len, 0)) {
        DWORD err = GetLastError();
        ret = (err == ERROR_WINHTTP_TIMEOUT) ? -100 : -(int32_t)(1000 + (err & 0xFFFF));
        goto cleanup;
    }

    if (!WinHttpReceiveResponse(hRequest, NULL)) {
        DWORD err = GetLastError();
        ret = (err == ERROR_WINHTTP_TIMEOUT) ? -100 : -(int32_t)(2000 + (err & 0xFFFF));
        goto cleanup;
    }

    DWORD status = 0;
    DWORD status_sz = sizeof(status);
    if (WinHttpQueryHeaders(hRequest, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_HEADER_NAME_BY_INDEX, &status, &status_sz, WINHTTP_NO_HEADER_INDEX)) {
        meta->status = (int32_t)status;
    }

    // Extract zpw_sek Set-Cookie if server refreshed it
    DWORD ck_idx = 0;
    for (;;) {
        wchar_t ck_buf[1024];
        DWORD ck_sz = sizeof(ck_buf);
        if (!WinHttpQueryHeaders(hRequest, WINHTTP_QUERY_SET_COOKIE, WINHTTP_HEADER_NAME_BY_INDEX, ck_buf, &ck_sz, &ck_idx)) {
            break;
        }
        extract_zpw_sek_from_header(ck_buf, out_cookie, out_cookie_cap, &meta->cookie_len);
        if (meta->cookie_len > 0) break;
    }

    uint64_t total = 0;
    for (;;) {
        DWORD avail = 0;
        if (!WinHttpQueryDataAvailable(hRequest, &avail)) break;
        if (avail == 0) break;
        DWORD to_read = avail;
        if (total >= (uint64_t)out_cap) {
            uint8_t sink[1024];
            DWORD got = 0;
            if (!WinHttpReadData(hRequest, sink, to_read > sizeof(sink) ? (DWORD)sizeof(sink) : to_read, &got) || got == 0) break;
            continue;
        }
        if ((uint64_t)to_read > (uint64_t)out_cap - total) {
            to_read = (DWORD)((uint64_t)out_cap - total);
        }
        DWORD got = 0;
        if (!WinHttpReadData(hRequest, out_buf + total, to_read, &got) || got == 0) break;
        total += (uint64_t)got;
    }
    meta->body_len = total;
    ret = meta->status;

cleanup:
    if (hRequest) WinHttpCloseHandle(hRequest);
    if (hConnect) WinHttpCloseHandle(hConnect);
    if (hSession) WinHttpCloseHandle(hSession);
    HeapFree(GetProcessHeap(), 0, w_host);
    HeapFree(GetProcessHeap(), 0, w_path);
    HeapFree(GetProcessHeap(), 0, w_method);
    HeapFree(GetProcessHeap(), 0, w_url);
    if (w_cookie) HeapFree(GetProcessHeap(), 0, w_cookie);
    return ret;
}
