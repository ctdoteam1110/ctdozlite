# Kiến trúc hệ thống ctdozlite

Tài liệu mô tả cách phân tách luồng xử lý, **21 tệp module giao diện `src/gui/`**, cơ chế lưu trữ 3 tầng (kèm vault `.ctdo`), Chợ Plugin zero-bloat và các cổng chất lượng tự động của `ctdozlite` (`v0.2.2-beta`, `eframe`/`egui 0.38.1`).

---

## 1. Sơ đồ tổng thể

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│                              TẦNG GIAO DIỆN (UI)                             │
│                                                                              │
│  ┌────────────────────────────────────┐  ┌────────────────────────────────┐  │
│  │ GUI (src/gui.rs + 21 src/gui/*)    │  │ TUI (src/tui.rs)               │  │
│  │ • eframe/egui 0.38.1 + LRU 64 MB   │  │ • ratatui / crossterm          │  │
│  │ • App Lock + Tray + Extension UI   │  │ • LLM Agent Loop (agent/llm)   │  │
│  └──────────────────┬─────────────────┘  └───────────────┬────────────────┘  │
└─────────────────────┼────────────────────────────────────┼───────────────────┘
                      │ WorkerCmd (mpsc)                   │
                      ▼                                    ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│                 LUỒNG NỀN DUY NHẤT (SHARED TOKIO RUNTIME)                    │
│                                                                              │
│  • WebSocket (`zpw_ws` + pre-auth buffer) & HTTP Poller (`get_last_msgs`)    │
│  • Dual History Sync: Pure-Rust iOS V2 (sync_v2_crypto) ⇄ Android V1 fallback│
│  • CallBridge (`src/call.rs`): VoIP ZRTP + RTP/RTCP H.264/Opus               │
│  • Automation: Local REST/MCP (`api_mcp`), Rhai (`thread_script`), Telegram  │
└─────────────────────┬────────────────────────────────────┬───────────────────┘
                      │                                    │
                      ▼                                    ▼
┌──────────────────────────────────────┐  ┌────────────────────────────────────┐
│     LƯU TRỮ & QUẢN LÝ BỘ NHỚ 3 TẦNG   │  │      MẬT MÃ, KHÓA & ĐA NỀN TẢNG    │
│                                      │  │                                    │
│ • accounts/<uin>_vault.ctdo (GCM)    │  │ • session_vault + ParamCipher v2   │
│ • accounts/<uin>_history.{db,ctdo}   │  │ • SQLCipher 4.21 thuần Rust        │
│ • StorageManager (root/media/cache)  │  │ • mem_compact + ExtensionHost      │
└──────────────────────────────────────┘  └────────────────────────────────────┘
```

---

## 2. Tổ chức module GUI (`src/gui/`)

Phần giao diện đồ họa gồm `src/gui.rs` và **21 tệp module con** (trong đó `board_games_ui.rs` chỉ biên dịch khi bật `--features board-games`) phân tách rõ trách nhiệm:

- `src/gui.rs`: Khởi tạo `ZaloGuiApp`, vòng lặp sự kiện `GuiEvent`/`GuiTx`, thanh tiêu đề cửa sổ, Trung tâm trạng thái, đăng nhập và điều phối close-to-tray.
- `src/gui/workspace.rs`: Bố cục 3 cột gồm thanh điều hướng, danh sách hội thoại (tab/thư mục cuộn ngang), vùng khung chat chính và ngăn thông tin chi tiết bên phải.
- `src/gui/messages.rs` & `src/gui/messages/photo_album.rs`: Render bong bóng tin nhắn, album lưới, kích thước media giữ tỷ lệ, thẻ Danh thiếp/Bản đồ Zalo PC, nút thả tim nhanh `❤️`, highlight `@mention` theo UTF-16 `pos`/`len`, trích dẫn, reaction và menu chuột phải.
- `src/gui/modals.rs`: Các màn hình & modal phụ: Danh bạ, Nhật ký Social, Hẹn giờ, Cài đặt (gồm bật/tắt mã hóa `.ctdo`), Trình quản lý bộ nhớ 3 tầng, Quản lý tài khoản, Cuộc gọi, `ImageViewerModal`, trình xem bản đồ 2 dòng + dock nổi và Dev Inspector.
- `src/gui/worker.rs`: Định nghĩa `WorkerCmd`, luồng nền Tokio thống nhất (`spawn_session_worker`), upload song song 4 chunk, tải tile bản đồ đa mirror và tải trước sticker/thumbnail.
- `src/gui/app_lock_ui.rs`: Màn hình khóa mã PIN 4 số / mật khẩu tùy chỉnh, khóa nhanh `Ctrl+L` và theo dõi idle/sleep.
- `src/gui/stickers.rs` & `src/gui/emoji_suggest.rs`: Bảng chọn nhãn dán (`StickerPicker`), tab GIF, gợi ý nhãn dán và gợi ý `:emoji` shortcode.
- `src/gui/extension_ui.rs`: Giao diện Chợ tiện ích & Plugin cộng đồng (tìm kiếm, lọc danh mục, badge quyền, cài/gỡ/nâng cấp).
- `src/gui/i18n.rs`: Bản địa hóa giao diện (`Tiếng Việt` / `English`).
- `src/gui/screenshot_helper.rs` & `src/gui/screenshot_overlay.rs`: Tiến trình chụp màn hình toàn cục và overlay chú thích (Windows).
- `src/gui/theme.rs` & `src/gui/texture_sizes.rs`: Bảng màu `ThemePalette` (Dark/Light), bộ icon vector `lucide`, tính kích thước texture theo màn hình và nạp font tiếng Việt/CJK/`Open Sans`.
- `src/gui/attachments.rs`: Xử lý đính kèm nhiều tệp, khay đính kèm đồng bộ, chế độ dán Excel, dán ảnh clipboard (`CF_DIB`, `NSImage` + `Cmd+V` trên macOS `#273`, Linux X11 `arboard`) và kéo thả tệp.
- `src/gui/poll_card.rs`: Thẻ hiển thị và tương tác bình chọn nhóm (Group Polls).
- `src/gui/windows_tray.rs` & `src/gui/tray.rs`: Khay hệ thống thuần Win32 (`windows-sys`) và Linux D-Bus StatusNotifierItem (`ksni`).
- `src/gui/color_emoji.rs`: Giải mã và render bộ emoji màu Twemoji (`twemoji72.pack`).
- `src/gui/reactions_dialog.rs`: Hộp thoại chi tiết danh sách người thả cảm xúc.
- `src/gui/board_games_ui.rs` *(tùy chọn `--features board-games`)*: Giao diện plugin trò chơi bàn cờ P2P (`Caro`, `Cờ Tướng`, `Cờ Vua`).

---

## 3. Cơ chế đồng bộ, Bộ nhớ & Tích hợp hệ thống

### 3.1. Tách biệt luồng UI và Shared Tokio Runtime
- Luồng giao diện (UI thread) không bao giờ gọi trực tiếp hàm mạng chặn hoặc `std::thread::sleep`. Mọi lệnh được gửi qua `tokio::sync::mpsc::unbounded_channel` (`WorkerCmd`).
- Chế độ GUI sử dụng một Tokio runtime dùng chung (giảm số thread nền), xử lý WebSocket `zpw_ws` (kèm bộ đệm gói trước khi `authed`), HTTP fallback, Dual Sync và giải mã ảnh nền. Kết quả trả về qua `GuiTx` tự động gọi `egui_ctx.request_repaint()`.

### 3.2. Dual Sync di động (Pure-Rust iOS V2 + Android V1 fallback)
- `src/sync_v2_crypto.rs`, `src/sync_proto.rs` và `src/sync_state.rs` triển khai **Pure-Rust iOS Sync V2** (`#274`: X25519/Curve25519, AES-GCM, bộ giải mã protobuf và state machine thuần Rust). Runtime Wasmtime cũ (`src/zproto_host.rs`) chỉ còn là feature tùy chọn (`--features wasm-zproto`, tắt mặc định).
- `src/history_sync.rs` thử Sync V2 (`cmd 590`) trong 5,5 giây; nếu điện thoại Android không phản hồi sẽ tự dọn phiên (`cmd 591`) và chuyển sang Sync V1 (`pull_mobile_msg` `cmd 12000`).

### 3.3. ResourceLru 64 MB, `mem_compact.rs`, Media Sizing & Vanish Tombstone
- `src/media_resources.rs` quản lý `ResourceLru` ngân sách **64 MB**, bảo vệ toàn bộ texture đang dùng trong khung hình (`FRAME_TOUCHED_TEXTURES`), kết hợp giới hạn độ phân giải giải mã ảnh (`128px` avatar, `720px` thường, `2048px` HD) và `Semaphore(4)` cho sticker.
- `src/mem_compact.rs` chủ động thu gọn working set định kỳ và sau tác vụ nặng; kết hợp `eframe`/`egui 0.38.1`, giải phóng texture chat ngoài viewport (`#445`) và giải mã ảnh JXL thuần Rust (`#439`), giữ RAM chờ thực tế khoảng **~10,6 – 12,9 MB Private WS (~25,7 – 30 MB Total WS)** trên Windows 11.
- `ChatMessage::media_size` được lưu vào SQLite để giữ đúng tỷ lệ ảnh/video trong lúc chờ tải; `apply_vanish_expiry` kết hợp `VANISH_TOMBSTONE_JSON` ngăn phục hồi dữ liệu tin nhắn tự xóa.

### 3.4. Lưu trữ 3 tầng, Cô lập đa tài khoản & Cổng kiểm tra chất lượng
1. **Vault AES-256-GCM (`accounts/<uin>_vault.ctdo` & `secrets.ctdo`, `src/ctdo_vault.rs`)**: Tự động bọc summary hội thoại (trước đây là `accounts/<uin>_threads.json`), khóa Sync V1/V2 và `llm_api_key` với DEK/IV mới mỗi lần lưu và AAD gắn UIN, chỉ xóa plaintext sau khi giải mã kiểm chứng thành công.
2. **SQLite WAL v8 & SQLCipher 4.21 thuần Rust (`accounts/<uin>_history.{db,ctdo}`, `src/sqlcipher_provider.rs`)**: Lược đồ `PRAGMA user_version = 8` gắn khóa chủ sở hữu `owner_uin` trong `storage_meta`, khử trùng bằng `msg_id`/`cli_msg_id`; hỗ trợ bật opt-in mã hóa toàn bộ DB/FTS5/WAL theo trang 4 KB (**0 OpenSSL ngoài**, xem [BAO_MAT_VA_MA_HOA.md](BAO_MAT_VA_MA_HOA.md)).
3. **Bảo mật, cô lập trạng thái & Chợ Plugin zero-bloat**: `src/session_vault.rs` mã hóa tệp phiên (DPAPI / Keychain / Secret Service); luồng UI/worker lọc sự kiện theo `(account, epoch)`; `src/extension_store.rs` và `src/extension_host.rs` tải/xác thực SHA-256 & manifest cho plugin cộng đồng theo OS mà không phình binary gốc.
4. **Storage Manager (`src/storage_manager.rs`)**: Thống kê dung lượng root / media / cache / system, hỗ trợ dọn dẹp và di chuyển thư mục dữ liệu (`relocate_storage_root`).
5. **Invariants & Testing (`scripts/check_invariants.py`, `scripts/validate_plugin_registry.py`, `tests/`)**: Toàn bộ **13 rule tự động (`R1`–`R13`)**, unit test kiểm chứng rule (`tests/check_invariants_rules.py`), validator registry plugin và **110+ tệp integration tests** đặt tập trung trong `tests/`.
