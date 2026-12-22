# Roadmap full 2026-12-22: trạng thái triển khai

Nhánh: `roadmap/full-20261222`, nền `upstream/main` 97984a4.

## Đã làm và có test

- Sync/perf: cherry-pick bản sửa cắt vòng sync thừa, kéo lịch sử cũ, backfill riêng nhóm; port khóa sắp xếp danh sách và MuteIndex lên upstream mới.
- Markdown/LaTeX: parser tài liệu thuần (`src/markdown_doc.rs`) gồm heading, list, checkbox, quote, callout Obsidian, bảng, code block, footnote, wikilink, inline/display math, kiểm tra LaTeX, mục lục, cache key; bubble render thêm callout, display math dạng Unicode, checkbox. Bảng và code block đã có sẵn ở upstream.
- Theme/emoji/workspace: gói theme manifest + theme.toml, kiểm tra tương phản WCAG, preset workspace, command palette tìm không dấu, gói emoji tùy biến có manifest, kiểm tra hash, giới hạn dung lượng, shortcode và fallback.
- Zalo CLI: `status`, `threads`, `messages`, `search`, `export`, `doctor`, `sync-status`, `completions`, `send` dạng lập kế hoạch có dry-run, allowlist, idempotency ledger. Lệnh đọc mở database chỉ đọc, không cần GUI.
- AI nhúng: approval outbox bền, allowlist theo hội thoại, quota, giờ yên lặng, kill switch, nhật ký quyết định, catch-up digest truy vết message ID, rào chống prompt injection.
- P2P bí mật tách khỏi Zalo: identity X25519, fingerprint, invite QR một lần có hạn, phiên AEAD ChaCha20-Poly1305, chống replay, transport LAN TCP có khung, hàng đợi bản mã TTL/quota, RAM-only, xóa khẩn cấp.

## Chưa làm, nói rõ

- GUI panel cho trình đọc `.md`, composer preview, theme/emoji picker, command palette, AI outbox, phòng P2P: lõi đã có, chưa nối giao diện.
- LaTeX mới render Unicode gần đúng trong bubble, chưa phải engine vector Computer Modern.
- P2P chưa có relay xa nhà, Tor/Nostr, Bluetooth mesh, nhóm bí mật xoay khóa, chưa audit mật mã. Invite là bearer payload, phải đối chiếu fingerprint qua kênh tin cậy.
- CLI `send` chưa gửi thật qua giao thức Zalo; nó lập kế hoạch, ghi ledger, chặn gửi trùng. Gửi thật cần nối API gửi hiện có và duyệt riêng.
- Theme Yahoo/Obsidian của fork (`ba5ad8a`) chưa port trọn: commit đó phụ thuộc các commit YM trước và conflict 22 hunk với upstream mới. Lõi theme package mới đã thay phần nền; port YM là việc riêng.

## Kiểm chứng

- Test mới và liên quan: 105 test đạt (markdown 42, CLI 17, P2P 15, AI 14, mute 12, theme/emoji 5).
- Invariant repo R1 đến R13 đạt.
