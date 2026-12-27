<div align="center">

<img src="./docs/assets/hero-banner.svg" alt="ctdozlite-blood — ctdozlite messenger" width="100%" />

<p align="center">
  <img src="https://img.shields.io/badge/Language-Blood%20v0.0.25-6d28d9?style=for-the-badge" alt="Blood v0.0.25" />
  <img src="https://img.shields.io/badge/Renderer-Direct3D%2012%20%2B%20DirectWrite-0078d4?style=for-the-badge" alt="Direct3D 12" />
  <img src="https://img.shields.io/badge/Platform-Windows%20x86--64-1e5aa8?style=for-the-badge" alt="Windows x64" />
  <img src="https://img.shields.io/badge/Runtime-Zero%20Electron%20%7C%20Zero%20Node.js-16a34a?style=for-the-badge" alt="Zero Electron" />
  <img src="https://img.shields.io/badge/Tests-8%2F8%20Passing-0ea5e9?style=for-the-badge" alt="Tests Passing" />
</p>

<h3>
  Zalo PC desktop client viết bằng <a href="https://github.com/anomalyco/blood">Blood</a> với giao diện 2 cửa sổ hoài cổ thập niên 2010 — biên dịch thẳng ra binary native, siêu nhẹ, không Electron, không Chromium.
</h3>

</div>

---

## Giao diện thực tế (Demo Preview)

> Ảnh chụp trực tiếp từ bản build native Direct3D 12 chạy ở chế độ `--demo` (dữ liệu mẫu hoàn toàn, không chứa thông tin cá nhân).

<div align="center">
  <img src="./docs/assets/preview-showcase.png" alt="ctdozlite messenger — Buddy List & Instant Message Showcase" width="96%" />
</div>

<details>
<summary><b>Xem cận cảnh từng cửa sổ độc lập (Buddy List &amp; IM Conversation)</b></summary>
<br/>
<table>
  <tr>
    <td align="center" width="38%">
      <img src="./docs/assets/preview-buddy.png" alt="Buddy List Window" width="100%" /><br/>
      <sub><b>WinId.BuddyList (320 × 680)</b> — Cửa sổ danh bạ dọc, 4 skin, tab Contacts / Updates</sub>
    </td>
    <td align="center" width="62%">
      <img src="./docs/assets/preview-chat.png" alt="IM Conversation Window" width="100%" /><br/>
      <sub><b>WinId.Chat (670 × 550)</b> — Cửa sổ chat độc lập, log từng dòng, BUZZ!!!, cột avatar đôi</sub>
    </td>
  </tr>
</table>
</details>

---

## Tính năng chính

| Nhóm | Chi tiết triển khai |
| :--- | :--- |
| **Native GPU UI đa cửa sổ** | `pkg/ui` + `pkg/ui/app` (Direct3D 12 + DirectWrite trên Windows) gồm 2 cửa sổ độc lập: **Buddy List** (`320×680`) và **IM Conversation** (`670×550`) hỗ trợ tab nhiều cuộc trò chuyện, log hội thoại theo dòng, `BUZZ!!!`, ghim tin nhắn, tìm kiếm nội bộ. |
| **4 Theme hoài cổ & 23 Icon RGBA** | Chuyển skin tức thì qua nút **Themes**: `Vista Blue`, `Silver`, `Sakura`, `XP Purple`. Toàn bộ 23 biểu tượng (logo `C!`, smiley online/offline, toolbar, nút `- □ ×`) được tự rasterize thuần mã nguồn trong [`ym_icons.blood`](./ym_icons.blood), không phụ thuộc emoji hệ thống. |
| **Frameless Vista/XP Glass Chrome** | [`win_chrome.c`](./win_chrome.c) + [`win_chrome.blood`](./win_chrome.blood): bỏ thanh tiêu đề trắng mặc định của Windows 11 bằng `WM_NCCALCSIZE` + `WM_NCHITTEST`, bo góc DWM, hỗ trợ kéo thả thanh tiêu đề, resize 6pt bốn cạnh và cụm nút `- □ ×` ăn khớp màu theme. |
| **Đăng nhập QR & Crypto thuần Blood** | Quét mã QR Zalo thật ([`zalo_qr.blood`](./zalo_qr.blood)) giải mã PNG `512×512` trực tiếp lên GPU texture (`pkg/image`). Bộ mã hóa viết thuần Blood: FIPS-197 AES-128/256 CBC ([`aes_cbc.blood`](./aes_cbc.blood)), `ParamCipher` v2, MD5 `sign_key`, WebSocket binary frame codec ([`protocol.blood`](./protocol.blood)). |
| **Đồng bộ Zalo đa nguồn (WinHTTP)** | [`win_http.c`](./win_http.c) + [`win_http.blood`](./win_http.blood) dùng Windows Schannel hỗ trợ cả **TLS 1.2 & TLS 1.3**, tự giải nén gzip/deflate và timeout chuẩn cho long-poll: đồng bộ bạn bè (`getfriends`), nhóm (`getlg/v4` + `getmg-v2`), hội thoại gần đây (`get-last-msgs` + `clearUnreads`), lịch sử **Cloud của tôi** (`isOA: 1`) & nhóm (`/api/cm/getrecentv2`), tự resolve tên OA/người lạ (`/api/social/group/members`), nhận tin live qua `lp_chat` mỗi 6 giây, gửi tin 1-1 (`/api/message/sms`) & gửi tin nhóm (`/api/group/sendmsg`). |
| **Privacy Guard & Cache cục bộ** | Tùy chọn chặn gửi trạng thái `Đang nhập (typing)` / `Đã nhận (delivered)` / `Đã xem (seen)` ngay phía client. Tự lưu phiên (`blood_session.json`) và bộ nhớ đệm hội thoại (`blood_threads_cache.json`) cục bộ để khởi động lại hiển thị tức thì. |

---

## Kiến trúc & Luồng đồng bộ

<div align="center">
  <img src="./docs/assets/sync-flow.svg" alt="ctdozlite-blood Sync Architecture" width="100%" />
</div>

<details>
<summary><b>Cấu trúc mã nguồn (14 file chính)</b></summary>

| File | Vai trò |
| :--- | :--- |
| [`main.blood`](./main.blood) | Vòng lặp sự kiện đa cửa sổ `ui.app.Runner`, structured concurrency `scope`/`fork`, CLI `--demo` / `--smoke-test` / `--sync-test`. |
| [`ui_view.blood`](./ui_view.blood) | Giao diện Buddy List, QR Login, IM Conversation, 4 theme `YmSkin`, modal Privacy Guard & Đăng xuất. |
| [`ym_icons.blood`](./ym_icons.blood) | Bộ sinh 23 icon RGBA có khử răng cưa (procedural rasterizer) upload trực tiếp lên GPU. |
| [`model.blood`](./model.blood) | State machine (`AppState`, `Msg`, `BackendCmd`, `BackendEvent`), merge/chống trùng tin nhắn theo `msg_id` & sắp xếp thời gian. |
| [`backend.blood`](./backend.blood) | Worker chạy nền trên `std.sync.Channel`: đồng bộ toàn bộ nguồn dữ liệu, đồng bộ từng hội thoại, live polling và gửi tin. |
| [`zalo_api.blood`](./zalo_api.blood) | Client API Zalo đã xác thực: `getLoginInfo`, `getfriends`, `getlg/v4`, `getmg-v2`, `get-last-msgs`, `getrecentv2`, `group/members`, `lp_chat`, `sms`, `group/sendmsg`. |
| [`zalo_qr.blood`](./zalo_qr.blood) | Luồng đăng nhập QR (`reqqr`, `chk_wait_scan`, `chk_wait_cfirm`) và giải mã ảnh PNG. |
| [`aes_cbc.blood`](./aes_cbc.blood) & [`protocol.blood`](./protocol.blood) | FIPS-197 AES-128/256 CBC, PKCS#7, `ParamCipher` v2, MD5 `sign_key`, codec khung WebSocket, `PrivacyConfig`. |
| [`win_chrome.c`](./win_chrome.c) & [`win_chrome.blood`](./win_chrome.blood) | FFI Win32 tạo cửa sổ không viền (frameless) chuẩn Vista/XP glass. |
| [`win_http.c`](./win_http.c) & [`win_http.blood`](./win_http.blood) | FFI WinHTTP native (Schannel TLS 1.2 + TLS 1.3, gzip/deflate, timeout long-poll). |
| [`protocol_tests.blood`](./protocol_tests.blood) | 8 bài test unit & headless UI (`AES-128/256`, WS frame, `ParamCipher`, Privacy Guard, session/cache `MemFs`, merge/dedup). |

</details>

---

## Cài đặt & Chạy thử (Windows x86-64)

### Yêu cầu môi trường
- **[Blood `v0.0.25`](https://github.com/anomalyco/blood)** (`blood.exe` trong `PATH`)
- **LLVM** (`clang.exe`, `lld-link.exe`, `LLVM-C.dll`)
- **MSVC Build Tools** + **Windows 10/11 SDK** (`user32.lib`, `dwmapi.lib`, `winhttp.lib`)

### Kiểm tra, biên dịch & khởi chạy

```powershell
# 1. Kiểm tra kiểu & quyền sở hữu (typecheck + ownership)
blood check

# 2. Chạy toàn bộ 8 bài test offline (crypto, protocol, cache, headless UI)
blood test

# 3. Biên dịch ra file thực thi native độc lập (~4.9 MB)
blood build ctdozlite_blood.main -o ctdozlite-blood.exe

# 4. Chạy ứng dụng
.\ctdozlite-blood.exe             # Chạy bản thật (quét QR / tự khôi phục phiên)
.\ctdozlite-blood.exe --demo      # Mở nhanh chế độ xem thử giao diện mẫu (không cần đăng nhập)
.\ctdozlite-blood.exe --smoke-test # Kiểm tra kết nối lấy mã QR 512x512 qua HTTPS
.\ctdozlite-blood.exe --sync-test  # Kiểm tra đồng bộ CLI với blood_session.json cục bộ
```

---

## Quyền riêng tư & An toàn dữ liệu cục bộ

- **Không máy chủ trung gian (Zero Relay / Zero Telemetry):** Ứng dụng kết nối trực tiếp từ máy người dùng tới các máy chủ chính thức qua HTTPS (TLS 1.2/1.3). Không gửi log, không thu thập dữ liệu phân tích.
- **Lưu trữ hoàn toàn tại máy cá nhân:** Tệp phiên đăng nhập (`blood_session.json`) và bộ nhớ đệm hội thoại (`blood_threads_cache.json`) chỉ nằm cục bộ trong thư mục chạy app và đã được chặn tuyệt đối trong [`.gitignore`](./.gitignore). Khi bấm **Sign Out**, ứng dụng tự xóa cả 2 tệp này khỏi đĩa.

---

## Tuyên bố miễn trừ trách nhiệm & Pháp lý (Legal & Trademark Disclaimer)

> [!IMPORTANT]
> **Vui lòng đọc kỹ trước khi sử dụng hoặc phân phối lại mã nguồn này.**

1. **Dự án độc lập, không chính thức:** `ctdozlite-blood` (`ctdozlite messenger`) là dự án mã nguồn mở độc lập phục vụ mục đích **nghiên cứu kỹ thuật phần mềm, học tập ngôn ngữ lập trình Blood và trải nghiệm cá nhân**. Dự án **không liên kết, không được tài trợ, không được chứng thực và không đại diện** cho **Zalo / VNG Corporation** hay bất kỳ đơn vị sở hữu phần mềm nhắn tin nào khác.
2. **Sở hữu trí tuệ & Nhãn hiệu:**
   - Tên gọi **Zalo** và các nhãn hiệu liên quan thuộc quyền sở hữu của chủ sở hữu tương ứng.
   - Mọi yếu tố nhận diện trong dự án này (`ctdozlite messenger`, biểu tượng `C!`, bố cục, bảng màu và toàn bộ 23 biểu tượng sinh bằng thuật toán trong [`ym_icons.blood`](./ym_icons.blood)) đều được **tự thiết kế và viết mới hoàn toàn từ đầu** theo phong cách giao diện máy tính cổ điển thập niên 2006–2011; dự án **không sử dụng lại logo, tài nguyên đồ họa, mã nguồn hay tệp nhị phân có bản quyền** của bất kỳ bên thứ ba nào.
3. **Miễn trừ bảo đảm ("AS IS"):** Phần mềm được cung cấp theo nguyên trạng (**"AS IS"**), không kèm bất kỳ cam kết hay bảo đảm nào (rõ ràng hay ngụ ý). Nhóm phát triển không chịu trách nhiệm đối với mọi rủi ro phát sinh trong quá trình sử dụng, bao gồm nhưng không giới hạn ở việc gián đoạn dịch vụ, mất dữ liệu hoặc hạn chế tài khoản.
4. **Trách nhiệm người dùng & Điều khoản dịch vụ:** Người dùng tự chịu hoàn toàn trách nhiệm tuân thủ pháp luật hiện hành cũng như Điều khoản sử dụng (Terms of Service) của nền tảng khi sử dụng phần mềm; nghiêm cấm mọi hành vi sử dụng dự án vào mục đích spam, tự động hóa trái phép, thu thập dữ liệu trái phép hoặc xâm phạm quyền riêng tư của người khác.
5. **Yêu cầu gỡ bỏ / Liên hệ bản quyền:** Nếu bạn là chủ sở hữu quyền hợp pháp và nhận thấy bất kỳ nội dung nào cần điều chỉnh hoặc gỡ bỏ, vui lòng mở Issue trên repository này để được xử lý ngay lập tức.
