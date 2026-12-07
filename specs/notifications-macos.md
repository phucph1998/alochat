# Thông báo macOS

Phạm vi được triển khai theo yêu cầu hoàn thiện tính năng sau bản đánh giá ngày 2026-12-07: P0 và P1 trong `analysis/FEATURES-AND-NOTIFICATIONS-2026-12-07.md`.

## Quyết định

- Dùng UserNotifications/AppKit qua cầu Objective-C nhỏ, theo cách dự án đã tích hợp AVFoundation; không thêm runtime hoặc thư viện Rust mới.
- Dùng executable Mach-O thật trong Contents/MacOS để macOS nhận đúng bundle. Giữ nguyên profile mặc định và override thư mục dữ liệu.
- Cấp quyền thông qua thao tác trong cài đặt; hiển thị trạng thái quyền và nút thử. Không hỏi quyền trên mỗi tin đến.
- Callback chỉ mở hội thoại; kiểm tra khóa app/PIN bằng đường xử lý hiện có. Callback từ phiên tài khoản cũ bị bỏ qua.
- Gom tin trong cửa sổ ngắn theo hội thoại, giới hạn âm báo toàn cục, giữ số chưa đọc làm nguồn chính xác. Dùng lại chính sách mute/DND/hidden/app lock và thống nhất mention E2EE.
- Lưu dấu nhắc hẹn theo hội thoại, ID và lần đến hạn trong SQLite. Xử lý nhắc hẹn bị lỡ trong vòng 24 giờ sau sleep/restart; không báo trước giờ, không phát lặp cùng lần hẹn. DND/khóa không đánh dấu đã báo để có thể báo khi hết chặn trong khoảng này.
- Riêng tư: ẩn preview phải ẩn tên/avatar/ảnh; route nội bộ không phụ thuộc preview. Không ghi nội dung hoặc credentials vào log.
- App phải còn chạy để nhận tin. Agent nền khi Quit và trả lời nhanh là mở rộng sau này, không phải điều kiện của bản này.

## Trình tự và kiểm chứng

1. Backend native, vòng đời quyền, callback, badge và đóng gói. Kiểm tra bằng bundle thật và thông báo thử cục bộ.
2. Cài đặt quyền/thử thông báo; nối mọi loại thông báo và xử lý tài khoản/khóa.
3. Gom tin, mention, preview; kiểm thử hồi quy các quy tắc và luồng nhận.
4. Nhắc hẹn bền sau restart/sleep, kết quả đồng bộ; kiểm thử SQLite và chính sách.
5. Toàn bộ test liên quan, build, clippy, ký/verify bundle, kiểm tra GUI và ghi bằng chứng.

Không tự gửi tin cho liên hệ để kiểm tra. Chỉ dùng thông báo thử cục bộ và test mô phỏng luồng nhận.

## Triển khai và bằng chứng

Đã triển khai cầu Objective-C/Rust, quyền/trạng thái/thử thông báo, định tuyến callback, badge và xóa thông báo. Bundle dùng Mach-O trực tiếp và giữ umask 077/profile cũ. Hàng đợi tin theo phiên gom trong 600ms, giới hạn mỗi hội thoại/âm báo 3 giây và kiểm tra lại quyền riêng tư trước khi giao.

Nhắc hẹn dùng ledger pending/delivered ở SQLite; chỉ chốt sau native acknowledgement. Lần gửi lỗi được thử lại, lỗi lưu acknowledgement giữ lại receipt để thử commit. ID gồm loại thông báo, hội thoại, ID hẹn và lần đến hạn. Native generation ngẫu nhiên theo tiến trình, tăng đồng bộ khi khóa/xóa phiên để bỏ thông báo/callback cũ.

Bằng chứng tự động: 273/273 desktop tests; 119/119 store tests; test bundle Mach-O/ký verify đạt; probe thật Granted/accepted/Notification Center=1/badge=7/invalidated_send_blocked=true. Build/clippy hoàn tất, còn warning đã có ở code khác. Đã kiểm tra trực tiếp cài đặt quyền, nút thử và nội dung thông báo trong Notification Center bằng CUA. Người dùng đã xác nhận bấm thông báo mở lại ZingAlo; nghiệm thu cục bộ hoàn tất. Không gửi/nhận tin thật để nghiệm thu theo lựa chọn của người dùng.

## Sửa nguồn icon thông báo — 2026-12-07

Bản release có ICNS đã được NSWorkspace và NSRunningApplication nhận đúng icon, nhưng Notification Center vẫn dùng icon mặc định cho định danh cũ `local.zingalo.rust`. Đã thử bản release cùng tài nguyên ở Applications, mở qua Launch Services, thêm CFBundleIconName và làm mới NotificationCenter/usernoted; người dùng vẫn thấy icon mặc định. Phép thử tách biệt với cùng binary và icon dưới định danh `local.zingalo.iconcheck` hiển thị đúng logo theo xác nhận người dùng. Vì vậy bản chính dùng định danh ổn định mới `local.zingalo.desktop`, build 6. Không sửa DB thông báo hệ thống.

Đường dẫn profile và dịch vụ Keychain `com.zingalo.session-vault` không phụ thuộc bundle ID và được giữ nguyên; macOS yêu cầu cấp quyền thông báo cho nguồn mới, và có thể hỏi lại quyền Keychain cho code signature mới. App cài tại `~/Applications/ZingAlo.app`; `dist/ZingAlo.app` là liên kết tới bản cài duy nhất.

Nghiệm thu cuối: người dùng đã cho phép thông báo cho `local.zingalo.desktop`, probe báo Granted/accepted/presented=1/Notification Center=1 và người dùng xác nhận logo chữ Z xanh trên banner của bản chính. Bản release tối ưu đã build thành công (5m17s), binary 51.198.416 bytes; đóng gói, icon metadata và chữ ký đều được kiểm tra.
