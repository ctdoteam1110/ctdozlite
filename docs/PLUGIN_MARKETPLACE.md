# Chợ tiện ích & Plugin cộng đồng (`ctdozlite`)

`ctdozlite` dùng chính file mục lục [`registry/extensions.json`](../registry/extensions.json) trên GitHub làm chợ tiện ích **cookieless** (không gửi cookie Zalo, không làm phình binary cốt lõi).

## Nguyên tắc tránh phình to app & git

1. **Không thêm mã plugin vào binary chính**: mọi tiện ích cộng đồng tải theo nhu cầu vào `plugin/extension/<id>/`.
2. **Không commit file `.zip` mới vào `registry/packages/`**: tác giả lưu gói `.zip` ở **GitHub Releases** trên repo riêng của mình rồi mở PR chỉ thêm vài dòng JSON vào `registry/extensions.json`.
   - 3 gói mẫu cũ (`quick-replies-vi.zip`, `cyberpunk-neon.zip`, `halloween-night.zip`) được giữ nguyên để tương thích ngược với các bản đã phát hành.
   - CI (`scripts/validate_plugin_registry.py`) tự động chặn mọi file `.zip` mới trong `registry/packages/`.
3. **2 cấp độ tiện ích**:
   - **Tier-1 (`declarative`)**: giao diện `theme.json`, mẫu trả lời nhanh `quick_replies.json` — **0 tiến trình, 0 MB RAM nền**, dùng chung 1 gói `download_url`.
   - **Tier-2 (`sidecar`)**: tiến trình phụ ngoài app (JSON-RPC 2.0 qua stdio, yêu cầu người dùng xác nhận quyền trước khi bật). Dùng `platform_packages` theo từng hệ điều hành để mỗi máy chỉ tải đúng bản cần dùng.

## Cấu trúc gói `.zip` tối thiểu

```text
my-plugin.zip
├── manifest.json
├── theme.json            # tuỳ chọn (declarative)
├── quick_replies.json    # tuỳ chọn (declarative)
└── bin/my-plugin(.exe)   # tuỳ chọn (sidecar, tự chmod +x trên Linux/macOS)
```

- Giới hạn: gói nén `<= 5 MiB`, tổng dung lượng giải nén `<= 16 MiB`, không chứa symlink hoặc đường dẫn `../` (zip-slip).
- `manifest.json` bắt buộc đặt ở thư mục gốc và phải khớp `id`, `tier`, và không được khai báo thêm `permissions` vượt quá entry trong `registry/extensions.json`.

Ví dụ `manifest.json`:

```json
{
  "manifest_version": 1,
  "id": "my-theme",
  "name": "My Theme",
  "version": "1.0.0",
  "author": "your-github-handle",
  "description": "Giao diện tối gọn nhẹ.",
  "tier": "declarative",
  "permissions": [],
  "contributes": {
    "theme": "theme.json"
  }
}
```

## Các quyền (`permissions`) được hỗ trợ

- `ui.tab`
- `ui.toast`
- `storage.local`
- `network`
- `chat.read_current`
- `chat.send_draft`

Khi plugin nâng cấp thêm quyền mới hoặc đổi `tier`, app tự từ chối cài gói sai lệch so với mục lục và yêu cầu người dùng duyệt lại trước khi bật.

## Cách tính SHA-256 & đăng ký vào chợ

```bash
# Linux / macOS
sha256sum my-plugin-1.0.0.zip

# Windows PowerShell
(Get-FileHash .\my-plugin-1.0.0.zip -Algorithm SHA256).Hash.ToLower()
```

Thêm 1 mục vào `registry/extensions.json` (chỉ chấp nhận host HTTPS GitHub: `raw.githubusercontent.com`, `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`):

### Ví dụ Tier-1 (đa nền tảng)

```json
{
  "id": "my-theme",
  "name": "My Theme",
  "version": "1.0.0",
  "author": "your-github-handle",
  "description": "Giao diện tối gọn nhẹ.",
  "category": "theme",
  "homepage": "https://github.com/<user>/<repo>",
  "min_app_version": "0.2.1",
  "tier": "declarative",
  "permissions": [],
  "download_url": "https://github.com/<user>/<repo>/releases/download/v1.0.0/my-theme-1.0.0.zip",
  "sha256": "<64-hex-lowercase>",
  "preview_colors": ["#0F172A", "#2563EB", "#22C55E"]
}
```

### Ví dụ Tier-2 (`platform_packages` theo OS)

```json
{
  "id": "my-sidecar",
  "name": "My Sidecar",
  "version": "1.0.0",
  "author": "your-github-handle",
  "description": "Tiện ích chạy ngoài tiến trình chính.",
  "category": "sidecar",
  "homepage": "https://github.com/<user>/<repo>",
  "min_app_version": "0.2.1",
  "tier": "sidecar",
  "permissions": ["ui.tab", "ui.toast"],
  "platform_packages": {
    "windows-x86_64": {
      "download_url": "https://github.com/<user>/<repo>/releases/download/v1.0.0/my-sidecar-windows-x86_64.zip",
      "sha256": "<64-hex-lowercase>"
    },
    "linux-x86_64": {
      "download_url": "https://github.com/<user>/<repo>/releases/download/v1.0.0/my-sidecar-linux-x86_64.zip",
      "sha256": "<64-hex-lowercase>"
    }
  }
}
```

Khóa nền tảng hợp lệ: `windows-x86_64`, `windows-aarch64`, `linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `macos-x86_64`.

## Tự kiểm tra trước khi mở PR

```bash
python3 scripts/validate_plugin_registry.py --offline
python3 scripts/validate_plugin_registry.py --verify-downloads
```
