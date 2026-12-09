# Audit giao diện ZingAloRust / AloChat — 2026-12-08

Phương pháp: native egui; đánh giá thiết kế bằng Taste app-screen và Impeccable critique, audit kỹ thuật bằng source và macOS Accessibility. Detector HTML/CSS, CDP và Taste browser inspector không áp dụng. Không sửa source giao diện.

Inventory và coverage được lập trước khi bắt đầu chụp/điều hướng audit. Ma trận cuối có 68 mục: 28 mục quan sát runtime một phần bằng ảnh/thao tác, 2 mục chỉ có AX và 38 mục chưa kiểm tra runtime. Chi tiết trong COVERAGE.md và coverage.csv.

Kích thước mục tiêu: minimum 820×560 theo main.rs; 1024×768, kích thước hiện tại và lớn/toàn màn hình nếu hệ thống cho phép. Không xác minh được cửa sổ chính ở hai kích thước nhỏ; ảnh chính là 3600×2260 pixels, không xác nhận client viewport. Popout minimum 380×420 chưa được kiểm tra. 390/768 px không thuộc phạm vi cửa sổ chính được hỗ trợ.

Themes trong source: Light, Dark, GlassLight, GlassDark, System. Ngôn ngữ: vi/en. Dữ liệu đang chạy là tài khoản thật; không gửi tin nhắn, kết bạn, tạo nhóm, gọi điện, thay đổi mật khẩu hoặc xác nhận thao tác phá hủy.

Bản dist và release được build trước một số thay đổi source; mọi bằng chứng runtime chỉ xác nhận bản đã chạy, source-only sẽ được ghi riêng.

Ảnh gốc và AX chỉ lưu ngoài repo tại thư mục riêng được liên kết trong REPORT.md. Không upload, commit hoặc push. Chỉ kiểm tra hội thoại Cloud của tôi theo phạm vi người dùng cho phép. Theme Light, Tiếng Việt và cỡ chữ 100% đã được khôi phục.
