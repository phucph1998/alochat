# Decisions — Zalo Rust

## ADR-001: Client dùng tài khoản Zalo thật
Status: accepted (2026-12-03, người dùng xác nhận trong chat)

Phát triển client desktop tương thích tài khoản Zalo hiện có. Ưu tiên macOS. Bản đầu tập trung QR login và tin nhắn văn bản; các chức năng khác theo từng đợt. Mỗi phần phải có bằng chứng từ mã gốc và kiểm chứng hành vi. Dữ liệu giả chỉ dùng trong kiểm thử được ghi rõ. Chưa có chứng cứ đăng nhập/gửi nhận thật.

Giả định đã được người dùng xác nhận: dùng cá nhân, một tài khoản; phiên đăng nhập lưu bằng cơ chế bảo mật macOS; không ghi token vào log. Giữ bộ cài và mã trích xuất làm tài liệu đối chiếu.

## ADR-002: Kiến trúc và đơn vị port đầu tiên
Status: accepted (2026-12-03, người dùng chọn phương án A trong chat)

Quyết định — A: lõi thư viện Rust độc lập, công cụ CLI để kiểm chứng giao thức, sau đó GUI native Rust. NAPI chỉ là cầu nối tạm (`end-state scaffold`) để Rust-Anything record/diff/gate; bản cuối không phụ thuộc Electron.

B: Tauri với lõi Rust và giao diện JavaScript, giảm chi phí UI nhưng bản cuối không thuần Rust.

Đợt đầu đề xuất port ba hàm thuần ở module Webpack fBUP: `_constructUrlParams`, `C.processStr`, `getErrorCode`. Chúng phục vụ tạo yêu cầu xác thực, chia chuỗi trong quá trình sinh khóa, và đọc lỗi phản hồi. Trích xuất nguyên thân hàm, chỉ đặt tên export và thêm annotation kiểu để công cụ chạy. Chưa port bí mật/khóa, chưa kết nối mạng, chưa thực thi module chứa side effect.

Kiểm chứng: lưu nguồn/hash/vị trí; lấy corpus từ mã gốc; Rust-Anything diff và gate đều phải đạt; kiểm tra Unicode, emoji, thứ tự key, encodeURIComponent và lỗi. Không xem primitive đạt gate là ứng dụng đã hoàn thành.

## Giới hạn của công cụ

Rust-Anything 5.1.1 nhận diện nhầm bundle Electron là server do `.listen()`/`createServer()`. Không làm theo đề xuất axum front door. Các chỉ số LOC/UI của bundle minified không đại diện độ phức tạp thực.

REA ghi nhận 50 mâu thuẫn integrity ở các companion native. Chế độ record-and-continue giữ các byte là observed-untrusted, không xác minh tính tương đương. Phân tích nguyên main/preload bundle chạm giới hạn alias/heap; các nguồn được tách theo AST với provenance riêng.

## ADR-003/004: Corpus và kích thước unit đầu tiên
Status: accepted (2026-12-03)

Người dùng giao quyền quyết định kỹ thuật và yêu cầu tính năng đúng. Quyết định chi tiết tại ../reference/auth-primitives/rust/DECISIONS.md. Ghi lại đầu vào -0 bằng marker chính thức, giữ bản ghi cũ, thêm ca đặc biệt. Cho phép 9x LOC riêng unit primitives.ts cộng allowance cố định 50 dòng của công cụ để thể hiện semantics JS tường minh và tests: trần 230 dòng, hiện 202 dòng Rust / 20 dòng JS. Không nới so sánh hành vi.

## ADR-005: Tái sử dụng client MIT và tích hợp phần đã kiểm chứng
Status: accepted (2026-12-04, người dùng giao quyết định kỹ thuật)

Dùng PhamTriHien/ZaloRust tại commit f3d352849642a8730071280bcdd7ea292e072bb6 làm nền desktop Rust (egui/wgpu), giữ giấy phép và attribution. Đã build macOS và chạy bộ test offline trước tích hợp. Đây là tái sử dụng có ghi nguồn, không tuyên bố toàn bộ mã là port trực tiếp từ DMG. Tích hợp URL serializer đã được REA/Rust-Anything kiểm chứng vào request chứa một trường params. Các form khác giữ semantics gốc, kể cả duplicate keys.

Bổ sung AES-GCM + master key trong macOS Keychain do vault upstream chỉ hỗ trợ Windows DPAPI. App có profile riêng cho ZingAlo; không nhập phiên đăng nhập từ app chính thức. Kiểm thử thật bắt đầu bằng QR hiển thị trực tiếp trong app và do người dùng tự quét.

## ADR-006: Giới hạn Unicode ở biên truyền dữ liệu của primitive
Status: accepted (2026-12-04)

Giữ chuỗi UTF-16 có lone surrogate qua marker cho các giá trị; tên thuộc tính phải là Unicode hợp lệ. Bộ bridge hiện không thể biểu diễn tên thuộc tính chứa lone surrogate; đổi từ thay thế âm thầm bằng U+FFFD sang lỗi TypeError rõ ràng. Đây là giới hạn đã biết của hợp đồng biên, không tuyên bố tương đương mọi giá trị JavaScript. Các tên trường giao thức Zalo quan sát đều ASCII.

## ADR-007: Đồng bộ lịch sử bằng Sync2 native
Status: implementation and live verification in progress (2026-12-04)

Thay yêu cầu cũ dùng session secret làm publicKey bằng khóa identity/ephemeral Curve25519 thật và payload cmd 590 đúng cấu trúc Sync2. Nguồn đối chiếu là factory 3OF5 của main-startup và CdmT của shared-worker trong DMG 26.11.20, được tách AST với provenance. Dữ liệu tải xuống: khung u32 little-endian, metadata có chữ ký XEdDSA, 3DH/HKDF/ChaCha20-Poly1305, Zstandard, protobuf. Chạy oracle gốc chỉ với dữ liệu tổng hợp; app dùng Rust native, không nhúng WASM hoặc Node.

Chỉ báo hoàn tất sau khi mọi batch đã lưu, không dựa vào status 3 (WaitingConfirm). Giữ Unicode, ID 64-bit, metadata và raw protobuf; không tăng unread do nhập lịch sử. Nonpositive global message IDs dùng client ID làm khóa nhận diện cục bộ để không gộp mất tin. Kiểm tra error envelope của request, hủy khi đổi tài khoản, không lưu khóa giải mã vào SQLite, không in dữ liệu tin nhắn/cookie vào log chẩn đoán.

Global ID của điện thoại khác UID desktop. Dùng globalId từ profile/group info và /api/gid/decrypt để đối chiếu; không tự coi chúng bằng nhau. Định danh chưa giải được phải chặn import tương ứng; giữ bản nguồn đã xác thực cục bộ để nghiên cứu, không ghép nhầm hội thoại. Không thực thi native dbUtils để giải mã định dạng cũ; legacy transfer_msg snapshot chưa triển khai.

Codec: 30 ca serializer gốc và 8 test. Crypto: 20 fixture gốc và 120 ca tamper, 4 test; đây là bằng chứng differential trong phạm vi, chưa có Rust-Anything gate riêng cho Sync2 và chưa chứng minh tương đương toàn bộ chuyển lịch sử. Đã kiểm chứng tải và nhập lịch sử thật, gồm tin từ 2023; xem message-sync-live-counts.json. User đã yêu cầu đồng bộ và xác nhận sẵn sàng mở điện thoại. Không cần hỏi lại quyết định kỹ thuật.

Kết quả đồng bộ là Partial nếu còn hội thoại chưa đối chiếu hoặc định danh người gửi/trích dẫn/mention/danh thiếp chưa giải được. Hội thoại bị bỏ qua chưa được yêu cầu tải tin; archive của chúng chỉ có metadata danh sách. Raw frame của tin đã tải được lưu để có thể sửa ánh xạ về sau, không đồng nghĩa lịch sử của hội thoại bị bỏ qua đã có trên máy.


## ADR-008: Khôi phục transport khi mất kết nối và xác nhận phiên mã hóa

Luồng Sync2 đọc cặp client/WebSocket từ trạng thái dùng chung theo tài khoản. Khi ngắt kết nối, giữ trạng thái chưa sẵn sàng; chỉ cho yêu cầu mới tiếp tục khi runtime nhận sự kiện Connected. Cặp thuộc tài khoản khác sẽ hủy luồng hiện tại. Không phát lại tự động một lệnh chưa rõ đã được máy chủ chấp nhận hay chưa. Thông báo hủy cục bộ không chờ ACK dọn phiên của máy chủ.

ACK xử lý phiên mã hóa cmd545 phải dùng gid, cmd, subCmd, sid, deviceId như các call site gốc trong factory47707751-986.js. Wrapper data.queueName/info đã đúng. Mã upstream dùng msgId/uidFrom thiếu subCmd, khiến server đóng luồng ngay sau ACK trong thử nghiệm thực tế. Đã sửa và kiểm thử trước/sau; bản giao diện giữ kết nối qua ACK, nhận cmd590 và tiếp tục nhập lịch sử. Durable status trong kv_meta chỉ chứa phase, số đếm, thông báo chung và thời gian cập nhật.
