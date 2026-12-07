# Port map

Cập nhật 2026-12-04. Mục tiêu: client macOS Rust dùng tài khoản Zalo thật. Quyết định: [DECISIONS.md](DECISIONS.md).

| Đợt | Phần | Trạng thái | Bằng chứng cần đạt |
|---|---|---|---|
| 0 | Inventory, trích xuất và mapping | Đã trích 13.173 file; tách factory bằng AST | REA evidence + provenance; semantic coverage còn một phần |
| 1 | Auth primitives từ fBUP | Đã port ba hàm; tích hợp URL serializer | Gate 144/144; CLI Rust độc lập replay 144/144 |
| 2 | Crypto và endpoint | Có triển khai từ nền MIT ZaloRust | Test offline đạt; chưa chứng minh tương đương toàn bộ DMG |
| 3 | QR login và trạng thái phiên | Đã đăng nhập QR; đã khôi phục phiên thật từ Keychain | Sửa Origin WebSocket: live A/B 403 → 101; UI không còn báo mất kết nối sau mở lại |
| 4 | Gửi/nhận text, reconnect, local cache | Có triển khai từ upstream | Chưa kiểm thử hai chiều trên tài khoản thật |
| 5 | GUI native/macOS và đóng gói | Debug build chạy; ký ad-hoc và verify đạt | Chưa notarize, chưa build release, chưa kiểm thử mọi màn hình |
| 6 | Media, nhóm, E2EE, cloud | Có các phần từ upstream | Chưa kiểm chứng trên dịch vụ thật |
| 7 | Gọi thoại/video macOS | Chưa hỗ trợ | Upstream phụ thuộc sidecar Windows |

Không xem số test offline hoặc màn hình QR là bằng chứng hoàn tất ứng dụng. Whole-app obligations còn 22.484 mục uncovered và 6 nhóm blocking; đây là thống kê công cụ trên bundle, không phải số tính năng còn thiếu.

Giới hạn unit primitives: JSON và marker số/undefined/UTF-16 cho giá trị; tên thuộc tính phải Unicode hợp lệ. Không cam kết tương đương mọi object/getter/prototype JavaScript. Gate có ngoại lệ kích thước được ghi tại `reference/auth-primitives/rust/DECISIONS.md`; không nới so sánh hành vi.
