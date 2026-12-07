# AloChat

Ứng dụng nhắn tin desktop **native Rust** (`egui`) tối ưu cho macOS, tập trung vào hiệu năng cao, dung lượng nhẹ và trải nghiệm mượt mà.

---

## ⚠️ Tuyên bố miễn trừ trách nhiệm (Legal Disclaimer)

> **Vui lòng đọc kỹ trước khi sử dụng hoặc đóng góp mã nguồn:**
>
> 1. **Dự án độc lập & Phi thương mại:** **AloChat** là dự án mã nguồn mở độc lập do cộng đồng phát triển với mục đích nghiên cứu kỹ thuật, học tập ngôn ngữ Rust và tối ưu trải nghiệm desktop. Dự án **không liên kết, không được tài trợ, không được ủy quyền và không đại diện** cho Công ty Cổ phần VNG hay sản phẩm Zalo.
> 2. **Nhãn hiệu & Quyền sở hữu trí tuệ:** Mọi tên gọi, nhãn hiệu hoặc dịch vụ bên thứ ba (nếu được đề cập trong tài liệu) đều thuộc quyền sở hữu của chủ sở hữu hợp pháp tương ứng. Repository này **không chứa và không phân phối** bộ cài đặt gốc, thư viện nhị phân độc quyền, hay tài nguyên đồ họa/logo có bản quyền của VNG / Zalo.
> 3. **Trách nhiệm người dùng:** Phần mềm được cung cấp nguyên trạng (**"AS IS"**), không có bất kỳ bảo đảm nào. Người dùng tự chịu hoàn toàn trách nhiệm khi đăng nhập tài khoản cá nhân, tuân thủ Điều khoản sử dụng (Terms of Service) của nhà cung cấp dịch vụ, cũng như mọi rủi ro phát sinh trong quá trình sử dụng (bao gồm khả năng thay đổi giao thức hoặc hạn chế tài khoản từ phía máy chủ).
> 4. **Liên hệ bản quyền (Takedown Notice):** Nếu bạn là chủ sở hữu quyền hợp pháp và cho rằng nội dung nào trong repository cần điều chỉnh hoặc gỡ bỏ, vui lòng mở Issue hoặc liên hệ trực tiếp với người duy trì repository để được xử lý kịp thời.

---

## ✨ Tính năng chính

- **Giao diện Native Rust (`egui`):** Khởi động nhanh, tiêu thụ RAM thấp, hỗ trợ đa cửa sổ và chế độ sáng/tối.
- **Đăng nhập QR & Khôi phục phiên an toàn:**
  - Quét mã QR từ điện thoại để đăng nhập.
  - Phiên đăng nhập được mã hóa **AES-256-GCM** với khóa chính lưu trong **macOS Keychain**.
- **Đồng bộ dữ liệu tốc độ cao:**
  - Khởi tạo tài khoản, bạn bè, nhóm và xem trước hội thoại **song song** (`tokio::join!` + diff `version` nhóm + batch SQLite transaction).
  - Tự động đồng bộ lịch sử tin nhắn từ điện thoại sau khi đăng nhập QR, tải song song nhiều đợt dữ liệu và **tự động tiếp tục** khi điện thoại khóa màn hình hoặc tạm tắt ứng dụng rồi mở lại.
  - Tự động đối chiếu tên và ảnh đại diện cho hội thoại người lạ / Official Account và thành viên nhóm cộng đồng.
- **Nhắn tin & Đa phương tiện:**
  - Hỗ trợ nhắn tin 1-1, nhóm, tin nhắn ghim (kể cả nhảy tới tin nhắn ở lịch sử xa), mã hóa đầu cuối (E2EE), phản ứng, trả lời, chuyển tiếp.
  - **Kho lưu trữ & Xem tất cả:** Tự động nạp toàn bộ ảnh, video, tệp và liên kết từ bộ nhớ cục bộ lẫn máy chủ; trình xem ảnh & phát video tích hợp (hỗ trợ tốc độ phát, toàn màn hình, làm mới liên kết media cũ).
- **Tích hợp hệ điều hành macOS:**
  - Thông báo native (Notification Center), badge số tin chưa đọc trên Dock, phím tắt và kiểm tra quyền Microphone/Camera trước khi gọi.

---

## 📁 Cấu trúc dự án

```text
.
├── README.md
├── THIRD_PARTY_NOTICES.md
├── scripts/
│   ├── package-macos.py          # Đóng gói bundle AloChat.app (debug/release) & ký ad-hoc
│   └── test-package-macos.py     # Kiểm thử đóng gói macOS trong môi trường cô lập
├── rust/                         # Workspace/tài liệu nghiên cứu giao thức Rust thuần
└── vendor/zalo-rust/
    ├── Cargo.toml
    ├── Cargo.lock
    ├── LICENSE                   # Giấy phép MIT của dự án nền ZaloRust
    └── crates/
        ├── zalo-proto/           # Giao thức mạng, xác thực, WebSocket, giải mã sync
        ├── zalo-store/           # Lưu trữ SQLite (WAL) & mã hóa session vault
        └── zalo-app/             # Ứng dụng desktop egui, runtime & đồng bộ
```

---

## 🚀 Yêu cầu & Hướng dẫn Build / Cài đặt (macOS)

### Yêu cầu hệ thống
- **macOS 14.0+** (Apple Silicon / Intel)
- **Xcode Command Line Tools** (`xcode-select --install`)
- **Rust toolchain** (khuyến nghị bản ổn định mới nhất, đi kèm `cargo`)
- **Python 3** (dùng cho script đóng gói `AloChat.app`)

### Build bản Release & Đóng gói `.app`

```sh
# 1. Biên dịch bản release tối ưu
cargo build --locked --release --manifest-path vendor/zalo-rust/Cargo.toml

# 2. Đóng gói ra dist/AloChat.app
python3 scripts/package-macos.py release

# 3. (Tuỳ chọn) Cài vào thư mục Applications
cp -R dist/AloChat.app /Applications/AloChat.app
```

> **Lưu ý khi build local (ad-hoc codesign):**  
> Bản build cục bộ được ký ad-hoc (`codesign --sign -`), chưa qua Apple Notarization. Mỗi lần thay đổi binary mới, macOS có thể yêu cầu bạn cấp lại quyền **Keychain** hoặc **Thông báo / Micro / Camera** một lần.

---

## 🧪 Kiểm thử (Testing)

Chạy các bộ kiểm thử đơn vị và kiểm thử đóng gói:

```sh
# Kiểm thử giao thức & lưu trữ SQLite
cargo test --locked --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-proto -p zalo-store

# Kiểm thử runtime & đồng bộ tin nhắn trên app
cargo test --locked --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-app runtime::tests
cargo test --locked --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-app message_sync::tests

# Kiểm thử quy trình đóng gói macOS bundle
python3 scripts/test-package-macos.py
```

---

## 🔒 Dữ liệu cục bộ & Quyền riêng tư

- Toàn bộ tin nhắn, danh bạ và cache media được lưu **cục bộ trên máy người dùng** (SQLite WAL + thư mục profile ứng dụng).
- Thông tin đăng nhập nhạy cảm được mã hóa bằng **AES-256-GCM** trước khi ghi xuống đĩa; khóa mã hóa được bảo vệ bởi **macOS Keychain**.
- Ứng dụng không gửi dữ liệu cá nhân hay telemetry tới bất kỳ máy chủ trung gian nào của bên thứ ba.

---

## 🤝 Đóng góp (Contributing)

Rất hoan nghênh cộng đồng đóng góp Pull Request, báo lỗi (Issue) hoặc đề xuất tối ưu hiệu năng/giao diện!

Khi đóng góp mã nguồn, vui lòng tuân thủ:
1. Chạy `cargo test` và `python3 scripts/test-package-macos.py` trước khi gửi PR.
2. **Tuyệt đối không commit** bất kỳ tệp nào chứa dữ liệu cá nhân (`*.db`, `session.dat`, `accounts.dat`, `cookies.json`) hoặc tài nguyên/binary/bộ cài độc quyền của bên thứ ba (`*.dmg`, `*.node`, logo thương hiệu gốc).
3. Giữ nguyên các thông báo bản quyền và giấy phép mã nguồn mở hiện có.

---

## 📄 Bản quyền & Ghi nhận bên thứ ba

- Phần lõi desktop `vendor/zalo-rust` kế thừa và phát triển trên nền tảng [PhamTriHien/ZaloRust](https://github.com/PhamTriHien/ZaloRust) theo giấy phép **MIT** — xem chi tiết tại [vendor/zalo-rust/LICENSE](vendor/zalo-rust/LICENSE).
- Danh sách đầy đủ các công cụ và ghi nhận bên thứ ba xem tại [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
