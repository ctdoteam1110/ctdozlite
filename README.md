# ctdozlite-blood (`ctdozlite messenger`)

Zalo PC desktop client viết bằng **[Blood](https://github.com/anomalyco/blood)** (`v0.0.25`) với giao diện 2 cửa sổ hoài cổ (Buddy List + IM Conversation) — không Electron, không Node.js.

## Tính năng chính

- **Native GPU UI đa cửa sổ**: `pkg/ui` + `pkg/ui/app` (Direct3D 12 + DirectWrite trên Windows) gồm cửa sổ **Buddy List** (`320×680`) và cửa sổ **IM Conversation** (`670×550`) với 4 theme (`Vista Blue`, `Silver`, `Sakura`, `XP Purple`) và 23 icon RGBA tự rasterize (`ym_icons.blood`).
- **Frameless Vista/XP Glass Chrome**: `win_chrome.c` + `win_chrome.blood` (Win32 `WM_NCCALCSIZE` / `WM_NCHITTEST` + DWM rounded corners + kéo thanh tiêu đề + resize 6pt + nút `- □ ×` đồng bộ theme).
- **Đăng nhập & Đồng bộ Zalo thật**:
  - QR Login (`zalo_qr.blood`) + giải mã QR PNG 512×512 trực tiếp sang GPU texture (`pkg/image`).
  - Crypto & Protocol thuần Blood: FIPS-197 AES-128/256 CBC (`aes_cbc.blood`), `ParamCipher` v2, MD5 `sign_key`, WebSocket binary frame codec, Privacy Guard (`protocol.blood`).
  - WinHTTP native (`win_http.c` / `win_http.blood`, hỗ trợ cả TLS 1.2 + TLS 1.3): đồng bộ `getfriends`, nhóm (`getlg/v4` + `getmg-v2`), `get-last-msgs` + `clearUnreads`, lịch sử `Cloud của tôi` & nhóm (`/api/cm/getrecentv2`), resolve tên hiển thị (`/api/social/group/members`), long-polling `lp_chat`, gửi tin 1-1 (`/api/message/sms`) & gửi tin nhóm (`/api/group/sendmsg`), cache local (`blood_threads_cache.json`).

## Chạy thử (Windows x86-64)

Yêu cầu: Blood `0.0.25`, LLVM (`clang.exe`, `lld-link.exe`), MSVC Build Tools, Windows SDK.

```powershell
blood check
blood test
blood build ctdozlite_blood.main -o ctdozlite-blood.exe
.\ctdozlite-blood.exe           # Chạy app thật (QR login / tự khôi phục phiên)
.\ctdozlite-blood.exe --demo    # Xem nhanh giao diện mẫu
.\ctdozlite-blood.exe --sync-test # Kiểm tra đồng bộ CLI với blood_session.json
```
