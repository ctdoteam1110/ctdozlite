# 46 — Gửi tin nhóm có tag (`@Tên`, `@All`)

Nguồn: `app.asar` của Zalo PC 26.12.10, đọc tĩnh ngày 2026-12-23. Chưa đối chiếu với gói tin thật.

- `sendMentionMessage` (`cmd 11198`): `POST {domains.group}/api/group/mention?{common}`, tham số mã hoá như
  `sendmsg`: `grid`, `message`, `clientId`, `mentionInfo`, `language`, `visibility`, thêm `textProperties` khi có
  định dạng chữ. Không có `imei`. Client chỉ dùng đường này khi tin có tag; tin thường vẫn đi `/api/group/sendmsg`.
- `mentionInfo` là **chuỗi JSON** của mảng `{pos, len, uid, type}` (`getRealListMention`):
  - `pos`/`len` tính theo đơn vị UTF-16 trên `message` đã bỏ dấu định dạng, gồm cả ký tự `@`.
  - `uid` là chuỗi; `"-1"` (`MENTION_ALL_ID`) là cả nhóm. `type`: `0` là một người, `1` là cả nhóm.
- `sendGroupQuoteMessage` (`/api/group/quote`, `cmd 11197`): thêm `mentionInfo` cùng dạng khi có tag.
- `sendLinkMessage` nhóm (`/api/group/sendlink`, `cmd 11193`): luôn có `mentionInfo`, `"[]"` khi không tag.
- Chat 1-1 không có tag: `/api/message/link` gửi `mentionInfo: ""`, `sms` không có trường này.

Gửi `@Tên` qua `sendmsg` chỉ ra chữ thường: người nhận không thấy tag và người được nhắc không có thông báo.
