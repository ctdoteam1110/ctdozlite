# Bảo mật & Mã hóa dữ liệu cục bộ (`.ctdo`)

> [!NOTE]
> Tính năng mã hóa lịch sử SQLite (`accounts/<uin>_history.ctdo`) và gom vault JSON (`accounts/<uin>_vault.ctdo`, `secrets.ctdo`) đã hợp nhất vào nhánh `main` và phát hành từ bản **`v0.2.2-beta`** (tương thích ngược hoàn toàn với dữ liệu `v0.2.1` khi chưa bật mã hóa DB). Chi tiết xử lý khóa phiên xem thêm tại [`SESSION_SECURITY.md`](../SESSION_SECURITY.md).

Tài liệu này giải thích rõ **dữ liệu nào được mã hóa trên ổ đĩa**, **cách kích hoạt mã hóa lịch sử chat (`.ctdo`) chỉ bằng 1 cú bấm**, cách **giải mã ngược về `.db` thường**, cũng như **những giới hạn thực tế** để bạn yên tâm sử dụng.

---

## 1. Tổng quan bảo vệ dữ liệu trên ổ đĩa

| Tệp / Thư mục | Nội dung | Thuật toán mã hóa | Chế độ bật | Nơi lưu khóa |
| :--- | :--- | :--- | :--- | :--- |
| **`session.json` & `accounts/<uin>.json`** | Cookie, `zpw_sek`, `zpw_enk`, IMEI | **AES-256-GCM** (`session_vault`) | Tự động (từ `v0.1.7`) | Windows DPAPI / macOS Keychain / Linux Secret Service |
| **`accounts/<uin>_vault.ctdo`** | Summary hội thoại (`_threads`), khóa Sync V1 (RSA-2048) & Sync V2 (Curve25519), khóa DB `.ctdo` | **AES-256-GCM** (DEK 256-bit + IV 12B CSPRNG mới mỗi lần lưu, tag 16B + AAD gắn UIN) | **Tự động** khi mở app / đồng bộ | Windows DPAPI / macOS Keychain / Linux Secret Service |
| **`secrets.ctdo`** | `llm_api_key` của Trợ lý AI (tách khỏi `app_settings.json`) | **AES-256-GCM** (AAD `app-secrets`) | **Tự động** khi lưu hoặc migrate key cũ | Windows DPAPI / macOS Keychain / Linux Secret Service |
| **`accounts/<uin>_history.ctdo`** | Toàn bộ lịch sử tin nhắn, chỉ mục tìm kiếm **FTS5**, nháp, ghi chú nhóm, lịch sử sửa, tin đã lưu & nhắc hẹn | **SQLCipher 4.21 thuần Rust** (`AES-256-CBC` + `HMAC-SHA512`, trang 4 KB + WAL + `PRAGMA secure_delete = ON`) | **Tùy chọn (Opt-in)** trong Cài đặt | Khóa 256-bit ngẫu nhiên lưu trong `accounts/<uin>_vault.ctdo` |
| **`app_lock.json`** | Cấu hình khóa màn hình UI (PIN 4 số / mật khẩu) | **PBKDF2-HMAC-SHA256** (100.000 vòng + salt CSPRNG 16B) | Tùy chọn trong Cài đặt | Chỉ lưu hash xác thực UI |
| **`media/` & `cache/`** | Ảnh, video, tệp tải về, thumbnail/sticker cache | **Chưa mã hóa** (tệp gốc trên đĩa) | — | Khuyến nghị bật mã hóa toàn ổ đĩa OS (BitLocker / FileVault / LUKS) |

> **Lưu ý về tự động migrate JSON cũ:** Khi nâng cấp lên bản `v0.2.2-beta` trở lên, `ctdozlite` tự động chuyển `accounts/<uin>_threads.json`, `accounts/<uin>/sync_identity.json`, `accounts/<uin>/sync_rsa_identity.json` vào `accounts/<uin>_vault.ctdo`, và tách `llm_api_key` từ `app_settings.json` sang `secrets.ctdo`. Tệp plaintext cũ **chỉ bị xóa sau khi đã giải mã kiểm chứng lại từ đĩa thành công**.

---

## 2. Cách kích hoạt mã hóa lịch sử chat (`.ctdo`)

Mặc định ứng dụng vẫn giữ `accounts/<uin>_history.db` (SQLite thường) để tương thích hoàn toàn với `v0.2.1` và dễ sao lưu/kiểm thử. Bạn có thể bật mã hóa toàn bộ lịch sử bất cứ lúc nào:

1. Mở **`ctdozlite`**.
2. Bấm biểu tượng **Cài đặt (`⚙`)** ở góc dưới thanh bên trái.
3. Chọn mục **Quyền riêng tư**.
4. Cuộn xuống thẻ **Mã hóa lịch sử cục bộ (.ctdo)**.
5. Bấm **Bật mã hóa lịch sử (.ctdo)**.

![Cài đặt Mã hóa lịch sử cục bộ (.ctdo)](assets/ctdo-vault-settings.png)

### Quy trình kiểm chứng tự động (chống mất dữ liệu)

Quá trình chuyển đổi chạy ở luồng nền (không làm treo giao diện) qua 6 bước chặt chẽ:

1. Checkpoint toàn bộ dữ liệu đang nằm trong WAL và đếm chính xác số dòng của cả 7 bảng (`messages`, `threads`, `drafts`, `saved_items`, `message_reminders`, `message_edits`, `group_notes`).
2. Xuất sang tệp tạm `accounts/<uin>_history.ctdo.migrating` bằng khóa SQLCipher 256-bit mới.
3. Kiểm tra dữ liệu thô trên đĩa **không** còn tiêu đề `SQLite format 3` và **không** chứa nội dung tin nhắn mẫu plaintext.
4. Thử mở tệp tạm bằng **khóa sai** để đảm bảo bị từ chối (`hmac check failed`).
5. Mở tệp tạm bằng **khóa đúng**, chạy `PRAGMA integrity_check == ok`, kiểm tra `user_version`, khởi tạo/kiểm tra **FTS5** và đối chiếu khớp tuyệt đối số dòng cả 7 bảng.
6. Đổi tên nguyên tử sang `accounts/<uin>_history.ctdo`, kiểm chứng mở lại lần cuối thành công rồi **mới xóa** `accounts/<uin>_history.db` (+ `-wal`/`-shm`). Nếu lỗi ở bất kỳ bước nào, tệp `.db` gốc được giữ nguyên 100%.

---

## 3. Giải mã ngược về `.db` thường (Quay lui về `v0.2.1`)

Nếu bạn muốn kiểm tra DB bằng công cụ SQLite thường hoặc quay lại phiên bản `v0.2.1`:

1. Vào **Cài đặt (`⚙`) → Quyền riêng tư → Mã hóa lịch sử cục bộ (.ctdo)**.
2. Bấm **Giải mã về .db thường**.
3. Chờ thông báo `Đã giải mã <N> tin nhắn (<M> hội thoại) về .db thường` (cùng quy trình kiểm chứng `integrity_check` + khớp 7 bảng trước khi xóa tệp `.ctdo`).

> [!WARNING]
> Nếu bạn chuyển ngược về bản `v0.2.1` hoặc cũ hơn **mà chưa bấm Giải mã về .db thường**, bản `v0.2.1` không có provider SQLCipher nên sẽ **không mở được** tệp `accounts/<uin>_history.ctdo`. Hãy luôn giải mã trước khi hạ phiên bản.

---

## 4. Khóa ứng dụng (App Lock PIN 4 số / Mật khẩu)

- Vào **Cài đặt (`⚙`) → Quyền riêng tư → Khoá bảo mật ứng dụng** để đặt **PIN 4 số** hoặc **mật khẩu tùy chỉnh (4–32 ký tự)**.
- Phím tắt khóa nhanh: **`Ctrl+L`** (Windows/Linux) hoặc **`Cmd+L`** (macOS).
- Hỗ trợ tự khóa khi máy ngủ/hibernate, tự khóa khi không thao tác, và ẩn nội dung thông báo khi đang khóa.
- **Phân biệt quan trọng:** App Lock bảo vệ **màn hình giao diện** (xác thực qua `PBKDF2-HMAC-SHA256` 100.000 vòng trong `app_lock.json`), còn khóa giải mã `.ctdo` hiện được bảo vệ bởi **kho khóa hệ điều hành** (DPAPI / Keychain / Secret Service).

---

## 5. Kiến trúc mật mã & Giới hạn thực tế

### Tại sao không cần OpenSSL ngoài?
`ctdozlite` tích hợp `rusqlite` `bundled-sqlcipher` (`sqlcipher-src 421.0.0`) kèm **`SQLCIPHER_CRYPTO_CUSTOM` thuần Rust** (`src/sqlcipher_provider.rs`) sử dụng các crate RustCrypto đã có sẵn (`aes`, `cbc`, `sha2`, `getrandom`, `zeroize`). `Cargo.lock` giữ nguyên **0 phụ thuộc `openssl-sys` / `openssl-src`**.

### Bảo vệ được gì?
- Copy trộm thư mục dữ liệu, đánh cắp file backup, hoặc tài khoản OS khác đọc lén ổ đĩa sẽ **không thể đọc** `session.json`, `accounts/<uin>_vault.ctdo`, `secrets.ctdo` hay `accounts/<uin>_history.ctdo`.
- Gửi nhầm tệp qua Local **MCP Server** (`zalo_send_file`): bị chặn toàn bộ phần mở rộng `.ctdo`, `.ctdo-wal`, `.ctdo-shm`, `.db*`, `session.json`, `app_settings*`.
- Sửa đổi dù chỉ 1 byte trong tệp `.ctdo` hoặc tráo file sang tài khoản UIN khác: bị từ chối ngay bởi auth tag AES-256-GCM / HMAC-SHA512 và AAD ràng buộc UIN.
- Xóa tin nhắn / bản ghi trong `.ctdo` sẽ ghi đè sạch page nhờ `PRAGMA secure_delete = ON`.

### Giới hạn cần biết (minh bạch)
- **Mã độc (RAT/stealer) chạy cùng tài khoản OS đang đăng nhập:** Vẫn có thể gọi API kho khóa của hệ điều hành (ví dụ DPAPI trên Windows) hoặc đọc RAM lúc app đang mở. Khả năng gắn trực tiếp khóa `.ctdo` vào mật khẩu người dùng (kiểu *Local Passcode* của Telegram) được dự kiến cho chặng tiếp theo.
- **Tệp media/cache (`media/`, `cache/`):** Hiện vẫn lưu dạng tệp gốc để phát/xem nhanh; trên máy dùng chung hoặc laptop mang đi lại, nên bật **BitLocker** (Windows), **FileVault** (macOS) hoặc **LUKS** (Linux).
- **Chuyển máy / cài lại OS:** Các tệp `.ctdo` và `session.json` gắn chặt với máy & tài khoản OS gốc nên **không thể copy sang máy khác để mở**. Khi đổi máy, chỉ cần quét QR đăng nhập lại và đồng bộ tin nhắn từ điện thoại.

---

## 6. Nguyên tắc vệ sinh dữ liệu

- Tuyệt đối **không chia sẻ, đính kèm lên GitHub Issues hay commit** các tệp: `session.json`, `*.ctdo`, `*.ctdo-wal`, `*.ctdo-shm`, `*.db`, `*.db-wal`, `*.db-shm`, `app_settings.json`, `app_lock.json`, `*.log`.
- Nếu nghi ngờ lộ phiên đăng nhập, mở ngay ứng dụng **Zalo trên điện thoại → Cài đặt → Tài khoản và bảo mật → Lịch sử đăng nhập** để đăng xuất thiết bị từ xa.
