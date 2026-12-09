# Bằng chứng giao diện sửa lịch gửi

Hai ảnh được chụp từ renderer eframe/egui chạy thật với dữ liệu giả, hoàn toàn offline. Không dùng tài khoản Zalo thật hoặc gửi tin nhắn ra ngoài.

- `synthetic-offline-schedule-before.png`: đang mở chat A và sửa lịch của B, nhưng hộp thoại hiển thị người nhận A.
- `synthetic-offline-schedule-after.png`: cùng tình huống, hộp thoại hiển thị đúng người nhận B.

Ảnh được tạo trên nền `main@5655fec` bằng bản sao nguồn có fixture riêng. Bản sửa sau đó được tích hợp với `main@97f6707`; phần chọn người nhận trong hộp thoại giữ cùng logic đã chụp.

Kiểm thử hồi quy tương ứng nằm trong `tests/modal_interaction_regressions.rs`. Các ảnh xác nhận nội dung hiển thị; chúng không xác nhận gửi lịch thành công trên dịch vụ Zalo thật.

## Giữ riêng nội dung sửa lịch và bản nháp

Ba ảnh bổ sung chụp ngày 07/12/2026 từ bản sửa trong PR #268, vẫn dùng renderer eframe/egui thật và dữ liệu giả:

- `synthetic-offline-schedule-isolated-edit.png`: đang sửa lịch B bằng bộ đệm riêng; nháp của chat A vẫn nằm trong composer phía dưới.
- `synthetic-offline-schedule-disappeared.png`: lịch B không còn trong danh sách, modal đã đóng và nháp A vẫn còn nguyên.
- `synthetic-offline-account-switch-pending.png`: đang chờ kết quả chuyển tài khoản; nháp được hiển thị chỉ đọc, Enter và thả file không phát lệnh gửi.

Fixture dùng bản sao nguồn production, chỉ tắt khởi động worker mạng/settings writer trong constructor của bản sao và thêm mã truy cập trạng thái giả. Channel worker giả ghi lại lệnh; session, account, thread, nội dung và thư mục dữ liệu đều giả lập/riêng biệt. Modal, phương thức chuyển tài khoản, xử lý sự kiện và workspace giữ nguyên mã production. Không sửa nguồn production để chụp ảnh.

Chạy fixture kết thúc với exit 0, stderr rỗng. Các assertion xác nhận chuyển tài khoản thất bại giữ text/attachment/trạng thái sửa, kết quả chuẩn bị file cũ bị bỏ, chuyển thành công xóa composer cũ, mất lịch giữ nháp A, thao tác gửi bị chặn khi đang chuyển và channel đóng không làm mất nháp.

Đây là bằng chứng giao diện và ranh giới GUI/channel; không xác nhận nhánh worker lỗi snapshot, queue retry SQLite hoặc gửi mạng thật. Retry SQLite được kiểm tra riêng trong `tests/scheduled_account_download_regressions.rs`.

Các ảnh và assertion mô tả tại đây là bằng chứng lịch sử của fixture ngày 07/12/2026, không xác nhận những bản sửa bổ sung sau đó. “Xóa composer cũ” nghĩa là nội dung A không hiển thị trong B; các kiểm thử mới xác nhận nháp A được lưu và khôi phục khi quay lại.

Bộ kiểm thử hiện tại được mô tả tại [`tests/fixtures/README-gui-flows.md`](../../../tests/fixtures/README-gui-flows.md), bao gồm khôi phục nháp khi quay lại tài khoản, completion đến muộn, lỗi channel/SQLite và vòng đời attachment recovery. Các ảnh cũ không kiểm chứng giới hạn số lô đang chờ, thu hồi recovery khi đăng xuất/xóa credential/xóa tài khoản, hay hoạt động mạng, microphone và camera thật.
