# `registry/` — Mục lục Chợ Plugin `ctdozlite`

- Chỉ sửa [`extensions.json`](extensions.json) để đăng ký hoặc cập nhật tiện ích cộng đồng.
- **Không commit file `.zip` mới vào `packages/`** — hãy xuất bản `.zip` lên **GitHub Releases** ở repo của bạn rồi trỏ `download_url` + `sha256` (hoặc `platform_packages` cho plugin sidecar native).
- Xem hướng dẫn đầy đủ tại [`docs/PLUGIN_MARKETPLACE.md`](../docs/PLUGIN_MARKETPLACE.md).
- Kiểm tra cục bộ trước khi mở PR:

```bash
python3 scripts/validate_plugin_registry.py --offline
python3 scripts/validate_plugin_registry.py --verify-downloads
```
