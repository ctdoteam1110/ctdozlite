# Tài liệu kỹ thuật ctdozlite

**[Trang chính (README gốc)](../README.md)** · **[English](i18n/README_EN.md)** · **[한국어](i18n/README_KO.md)** · **[日本語](i18n/README_JA.md)** · **[简体中文](i18n/README_ZH.md)**

![Cảnh báo miễn trừ trách nhiệm & an toàn](assets/warning-vi.svg)

![Cảnh báo bảo mật khóa phiên & dữ liệu](assets/security-vi.svg)

> [!CAUTION]
> Tuyệt đối không đính kèm `session.json`, `*.ctdo*`, `*.db*`, `app_settings.json`, `*.log` hoặc tin nhắn/UID thật vào GitHub Issues hay Pull Requests (xem [`SESSION_SECURITY.md`](../SESSION_SECURITY.md) & [`AGENTS.md`](../AGENTS.md)).

---

## 📚 Danh mục tài liệu người dùng & kiến trúc

| Tài liệu | Nội dung |
| :--- | :--- |
| [Ghi chú v0.2.2-beta](../CHANGELOG.md#022-beta---2026-12-30) | Bảo mật `.ctdo` AES-256-GCM vault & SQLCipher thuần Rust (`#446`), Chợ tiện ích & Plugin không phình binary (`#466`), `--features board-games` (`#392`/`#465`), thẻ Danh thiếp/Bản đồ Zalo PC (`#456`/`#457`), vòng upload FluentFlyout & Trung tâm trạng thái (`#455`) |
| [**Bắt đầu nhanh (Người dùng phổ thông)**](BAT_DAU_NHANH.md) | **Hướng dẫn dễ hiểu từng bước cài đặt, quét QR, đồng bộ & dùng hằng ngày (không cần biết kỹ thuật)** |
| [0. Tính năng & giới hạn](TINH_NANG.md) | Trạng thái hoạt động thực tế của từng tính năng kèm Issue theo dõi |
| [0b. Đã biết](DA_BIET.md) | Danh sách lỗi đã biết *(tự sinh từ GitHub Issues — không sửa tay)* |
| [1. Cài đặt](CAI_DAT.md) | Cài đặt trên Windows, macOS, Linux; kiểm tra SHA-256 & gỡ cài đặt |
| [2. Hướng dẫn sử dụng](HUONG_DAN_SU_DUNG.md) | Cờ CLI, thao tác GUI (`egui`), phím tắt TUI (`ratatui`) |
| [2b. Bảo mật & Mã hóa cục bộ (`.ctdo`)](BAO_MAT_VA_MA_HOA.md) | Cách bật/tắt mã hóa lịch sử SQLCipher `.ctdo`, AES-256-GCM vault & App Lock |
| [2c. Chợ tiện ích & Plugin](PLUGIN_MARKETPLACE.md) | Cài đặt, tạo/đóng gói plugin & gửi PR lên registry cộng đồng không phình binary |
| [3. Kiến trúc hệ thống](KIEN_TRUC_HE_THONG.md) | Phân tách luồng UI / Tokio worker, đồng bộ Dual Sync & SQLite WAL |
| [4. Đặc tả giao thức](GIAO_THUC_ZALO.md) | `ParamCipher v2`, `PasswordCipher`, `signkey` MD5 & mã hóa AES |
| [5. Xử lý sự cố](KHAC_PHUC_SU_CO.md) | Giải thích mã lỗi máy chủ (`18012`, `18060`, `18022`, `600`, `429`...) |
| [6. Danh sách kiểm chứng](FEATURE_CHECKLIST.md) | Checklist cổng invariants (`R1`–`R13`), đăng nhập, media & bảo mật |
| [7. Cầu nối Telegram ↔ Zalo](CAU_TELEGRAM_ZALO.md) | Cấu hình đồng bộ tin nhắn hai chiều giữa Telegram Bot và Zalo |

---

## 🛠️ Dựng trang tài liệu tĩnh (`mdBook`)

```bash
cargo install mdbook --locked   # cài một lần
./scripts/build-docs.sh         # sinh DA_BIET.md + xuất site ra book/index.html
```
