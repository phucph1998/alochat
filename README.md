<div align="center">

# AloChat

**Ứng dụng nhắn tin desktop native Rust cho macOS & Windows — nhẹ, nhanh, riêng tư.**

Giao diện `egui` vẽ bằng GPU, lõi mạng & lưu trữ Rust (`Tokio` + `SQLite WAL`).<br>
Không Electron, không Chromium, không Node.js.

[![Phiên bản](https://img.shields.io/github/v/tag/phucph1998/alochat?label=phi%C3%AAn%20b%E1%BA%A3n&color=0068ff)](https://github.com/phucph1998/alochat/tags)
[![Nền tảng](https://img.shields.io/badge/n%E1%BB%81n%20t%E1%BA%A3ng-macOS%2014%2B%20%C2%B7%20Windows%2010%2F11-111)](#build-và-đóng-gói)
[![Rust](https://img.shields.io/badge/Rust-1.95%2B%20(Edition%202024)-000?logo=rust)](vendor/zalo-rust/Cargo.toml)
[![Giấy phép](https://img.shields.io/badge/gi%E1%BA%A5y%20ph%C3%A9p-MIT-2ea44f)](vendor/zalo-rust/LICENSE)

[Tính năng](#tính-năng) ·
[Kiến trúc](#kiến-trúc) ·
[Build trên macOS](#1-trên-macos) ·
[Build trên Windows](#2-trên-windows) ·
[Kiểm thử](#kiểm-thử) ·
[Đóng góp](#đóng-góp) ·
[Báo lỗi](https://github.com/phucph1998/alochat/issues)

</div>

---

## Vì sao là AloChat?

| | |
| :--- | :--- |
| ⚡ **Nhẹ & Mượt** | Biên dịch native bằng Rust (`egui`), khởi động tức thì, tiêu thụ RAM thấp; không kèm trình duyệt nhúng. |
| 🎨 **Giao diện thích ứng** | Hỗ trợ 4 chế độ màu (`Light`, `Dark`, `GlassLight`, `GlassDark`), đa cửa sổ (chính + popout), thu phóng cỡ chữ (`100%`/`130%`) và `VI`/`EN`. |
| 💻 **Đa nền tảng thật sự** | Tích hợp trực tiếp cho cả **macOS** (`⌘`, Keychain, Notification Center, Dock badge) và **Windows** (`Ctrl`, Windows Toast, High Contrast, khay hệ thống). |
| 🔒 **Riêng tư & Cục bộ** | Kết nối trực tiếp, không qua máy chủ trung gian. Session mã hóa **AES-256-GCM**, khóa lưu trong **macOS Keychain** (trên macOS); lịch sử nằm hoàn toàn trên máy bạn. |
| 🗂️ **Đồng bộ & Lưu trữ** | Khởi tạo song song danh bạ/nhóm/hội thoại, đồng bộ lịch sử từ điện thoại, hỗ trợ sao lưu/khôi phục và `Cloud của tôi` (`zCloud`). |

---

## Tính năng

### 💬 Nhắn tin & Cộng tác
- Nhắn tin 1-1 và nhóm theo thời gian thực qua WebSocket; hỗ trợ mã hóa đầu cuối (**E2EE**).
- Trả lời trích dẫn, chuyển tiếp, thả cảm xúc, thu hồi, chọn nhiều tin nhắn, tin nhắn ghim (nhảy tới lịch sử xa) và tin nhắn nhanh.
- Hỗ trợ tạo **nhắc hẹn**, **bình chọn** nhóm và **giao việc** trực tiếp trong workspace.

### 🖼️ Đa phương tiện & Lưu trữ
- Gửi ảnh, video, tệp, thư mục, danh thiếp, GIF/Sticker/Emoji và ghi âm tin nhắn thoại.
- Trình xem ảnh và trình phát video tích hợp (tốc độ phát, toàn màn hình), chụp màn hình và `Cloud của tôi` (`zCloud`).

### 🔐 Đăng nhập & Bảo mật
- Đăng nhập bằng **quét mã QR** từ điện thoại hoặc khôi phục phiên đã mã hóa.
- Khóa ứng dụng cục bộ, ẩn trạng thái truy cập và tách biệt dữ liệu theo tài khoản.

---

## Kiến trúc

```text
┌──────────────────────────────────┐   UiCommand / AppEvent   ┌──────────────────────────────────┐
│      zalo-app (egui + OS)        │ ◀──────────────────────▶ │     Runtime & Services (Tokio)   │
│ • Danh sách hội thoại, Chat view │                          │ • zalo-proto: HTTP/WS & E2EE     │
│ • Popout, Modals, i18n, Theme    │                          │ • zalo-store: SQLite WAL & Vault │
│ • macOS / Windows native bridges │                          │ • Media cache & Sync lịch sử     │
└──────────────────────────────────┘                          └──────────────────────────────────┘
```

| Thư mục / Crate | Vai trò |
| :--- | :--- |
| [`vendor/zalo-rust/crates/zalo-app`](vendor/zalo-rust/crates/zalo-app) | Giao diện desktop `egui`, `AppState`, runtime async, i18n (`VI`/`EN`), theme và tích hợp macOS/Windows |
| [`vendor/zalo-rust/crates/zalo-proto`](vendor/zalo-rust/crates/zalo-proto) | Giao thức mạng, xác thực, WebSocket, upload/download media và giải mã sync |
| [`vendor/zalo-rust/crates/zalo-store`](vendor/zalo-rust/crates/zalo-store) | Lưu trữ SQLite (WAL), FTS tìm kiếm và mã hóa session vault (`AES-256-GCM`) |
| [`scripts`](scripts) | Script đóng gói và kiểm thử đóng gói cô lập cho macOS (`package-macos.py`) & Windows (`package-windows.py`) |
| [`reports`](reports) | Báo cáo kiểm tra và hiệu chỉnh UI/UX |

---

## Build và Đóng gói

### Yêu cầu chung
- **Rust toolchain:** **1.95 trở lên** (Rust Edition 2024, khai báo tại [vendor/zalo-rust/Cargo.toml](vendor/zalo-rust/Cargo.toml)).
- **Python 3.10+:** Dùng cho các script đóng gói và kiểm thử trong `scripts/`.

### 1. Trên macOS

**Yêu cầu:** macOS 14.0+ (Apple Silicon hoặc Intel) và Xcode Command Line Tools (`xcode-select --install`).

```sh
# 1. Chạy thử ở chế độ dev
cargo run --locked --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-app

# 2. Biên dịch bản release tối ưu
cargo build --locked --release --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-app

# 3. Đóng gói ra dist/AloChat.app
python3 scripts/package-macos.py release

# 4. (Tùy chọn) Cài đặt vào /Applications
ditto dist/AloChat.app /Applications/AloChat.app
```

> **Lưu ý cho người dùng macOS (cài từ GitHub Releases & build local):**
> - Bản phát hành cộng đồng và bản build cục bộ hiện được ký **ad-hoc** (`codesign --sign -`), chưa qua Apple Notarization. Lần mở đầu tiên có thể cần vào **System Settings → Privacy & Security → Open Anyway** (hoặc chạy `xattr -cr /Applications/AloChat.app`).
> - **Khi cập nhật lên phiên bản mới:** Do chữ ký binary (CDHash) thay đổi, macOS có thể hỏi lại quyền **Keychain**, **Thông báo**, **Micro/Camera**. Riêng với quyền **Chụp màn hình (Screen Recording)**, nếu đã bật sẵn mà vẫn báo lỗi sau khi cập nhật: hãy thoát hẳn AloChat (`⌘Q`), vào **System Settings → Privacy & Security → Screen & System Audio Recording**, bấm `-` **xóa hẳn** mục AloChat cũ rồi bấm `+` thêm lại `/Applications/AloChat.app` (hoặc chạy `tccutil reset ScreenCapture io.github.alochat.desktop`).

### 2. Trên Windows

**Yêu cầu:** Windows 10 / 11 (64-bit), **Visual Studio Build Tools 2022** (workload *Desktop development with C++* + Windows 10/11 SDK) và toolchain `x86_64-pc-windows-msvc` qua [rustup.rs](https://rustup.rs).

```powershell
# 1. Chạy thử ở chế độ dev
cargo run --locked --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-app

# 2. Biên dịch bản release tối ưu
cargo build --locked --release --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-app

# 3. Đóng gói ra dist/AloChat-Windows/AloChat.exe
python scripts/package-windows.py release
```

> **Lưu ý cho người dùng Windows (cài từ GitHub Releases & build local):**
> - Gói phát hành tại `dist/AloChat-Windows/AloChat.exe` đi kèm `VERSION`, `ZaloRust-MIT-LICENSE.txt` và `THIRD_PARTY_NOTICES.md` — cần giữ các tệp này cùng thư mục khi cài đặt hoặc cập nhật để auto-update nhận diện đúng phiên bản.
> - Lần đầu chạy bản chưa ký số Authenticode (hoặc sau khi cập nhật bản mới), Windows SmartScreen có thể hiện *Windows protected your PC*: chọn **More info → Run anyway**. Nếu gọi thoại/ghi âm chưa nhận thiết bị, kiểm tra quyền trong **Windows Settings → Privacy & security → Microphone / Camera**.

---

## Kiểm thử

Chạy toàn bộ unit test của workspace và script kiểm thử đóng gói trước khi mở Pull Request:

```sh
# Kiểm thử unit test toàn workspace (zalo-proto, zalo-store, zalo-app)
cargo test --locked --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-proto -p zalo-store -p zalo-app

# Kiểm thử đóng gói macOS (trên macOS)
python3 scripts/test-package-macos.py

# Kiểm thử đóng gói Windows (trên mọi nền tảng có Python 3)
python3 scripts/test-package-windows.py

# Kiểm thử sinh latest.json & SHA256SUMS.txt
python3 scripts/test-generate-latest-json.py
```

---

## Phát hành & Tự cập nhật (Auto-Update)

Khi push tag `v*` (ví dụ `v1.0.8`), workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) tự động biên dịch cho **macOS** và **Windows**, sinh `latest.json` + `SHA256SUMS.txt` qua [`scripts/generate-latest-json.py`](scripts/generate-latest-json.py) và xuất bản GitHub Release.

- Ứng dụng kiểm tra cập nhật qua file tĩnh `releases/latest/download/latest.json` (fallback sang GitHub API nếu bản phát hành cũ chưa có `latest.json`) và đối chiếu **SHA-256** trước khi cài đặt.
- Để bật xác thực chữ ký số **Ed25519**, cấu hình 2 GitHub Secrets trong repo:
  - `UPDATER_SIGNING_KEY`: khóa bí mật Ed25519 (seed 32 byte Base64 hoặc PEM) dùng để ký mã SHA-256 trong `latest.json`.
  - `UPDATER_PUBLIC_KEY`: khóa công khai Ed25519 (32 byte Base64) được nhúng vào binary qua biến môi trường biên dịch `ALOCHAT_UPDATER_PUBKEY`.

---

## Quyền riêng tư và Bảo mật

- AloChat kết nối trực tiếp tới máy chủ dịch vụ, **không gửi dữ liệu cá nhân hay telemetry** tới bất kỳ máy chủ trung gian nào.
- Tin nhắn, danh bạ và media cache được lưu **cục bộ trên máy người dùng** (SQLite WAL + thư mục profile ứng dụng).
- Thông tin phiên đăng nhập nhạy cảm được mã hóa bằng **AES-256-GCM** (trên macOS, khóa chính được bảo vệ bởi **macOS Keychain**).

---

## Đóng góp

Rất hoan nghênh cộng đồng đóng góp Pull Request, báo lỗi (Issue), tối ưu hiệu năng hoặc hoàn thiện trải nghiệm trên cả **macOS** và **Windows**:

1. **Báo lỗi / Đề xuất:** Mở [Issue](https://github.com/phucph1998/alochat/issues/new/choose), ghi rõ hệ điều hành (`macOS` / `Windows`), phiên bản app và các bước tái hiện. **Che toàn bộ thông tin cá nhân** trong ảnh chụp màn hình hoặc log.
2. **Nhánh làm việc & PR:** Tạo nhánh từ `main` với tên rõ ràng (`feat/...`, `fix/...`, `docs/...`, `chore/...`). Giữ phạm vi thay đổi gọn, dễ review.
3. **Chuẩn đa nền tảng (macOS & Windows):**
   - Kiểm tra tách biệt hành vi theo `cfg!(target_os = "macos")` và `cfg!(target_os = "windows")` cho phím tắt (`⌘`/`⌥` vs `Ctrl`/`Alt`), thông báo hệ thống, cửa sổ, chụp màn hình và High Contrast.
   - Mọi chuỗi giao diện mới phải đi qua `crate::i18n::tr(...)` và có đủ bản dịch `VI`/`EN` trong [`i18n.rs`](vendor/zalo-rust/crates/zalo-app/src/i18n.rs).
   - Các nút/control tương tác phải có nhãn Accessibility (`widget_info`) và độ tương phản đạt chuẩn.
4. **Kiểm chứng bắt buộc:** `cargo test` (kèm unit test hồi quy cho bug logic/parser đã sửa) + `test-package-macos.py` / `test-package-windows.py` đều phải PASS.
5. **Không bao giờ commit:**
   - Dữ liệu cá nhân (`*.db`, `session.dat`, `accounts.dat`, `cookies.json`, ảnh chụp màn hình hoặc dump AX chứa dữ liệu tài khoản thật).
   - Thư mục build (`target/`, `dist/`) hoặc tài nguyên/binary độc quyền của bên thứ ba (`*.dmg`, `*.node`, logo thương hiệu gốc).

---

## Giấy phép, Ghi nhận và Miễn trừ trách nhiệm

- Phần lõi desktop `vendor/zalo-rust` kế thừa và phát triển trên nền tảng [PhamTriHien/ZaloRust](https://github.com/PhamTriHien/ZaloRust) theo giấy phép **MIT** — xem [vendor/zalo-rust/LICENSE](vendor/zalo-rust/LICENSE).
- Danh sách công cụ và ghi nhận bên thứ ba xem tại [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

> [!IMPORTANT]
> **Tuyên bố miễn trừ trách nhiệm (Legal Disclaimer):**
> 1. **AloChat** là dự án mã nguồn mở độc lập, phi thương mại, nhằm mục đích nghiên cứu kỹ thuật Rust và tối ưu trải nghiệm desktop; **không liên kết, không được tài trợ, không được ủy quyền và không đại diện** cho Công ty Cổ phần VNG hay sản phẩm Zalo.
> 2. Repository này **không chứa và không phân phối** bộ cài đặt gốc, thư viện nhị phân độc quyền hay tài nguyên/logo có bản quyền của VNG / Zalo. Mọi nhãn hiệu (nếu được nhắc tới) thuộc quyền sở hữu của chủ sở hữu hợp pháp tương ứng.
> 3. Phần mềm được cung cấp nguyên trạng (**"AS IS"**), không có bất kỳ bảo đảm nào. Người dùng tự chịu trách nhiệm khi đăng nhập và sử dụng phù hợp với Điều khoản dịch vụ của nhà cung cấp.
> 4. Nếu bạn là chủ sở hữu quyền hợp pháp và cần yêu cầu điều chỉnh/gỡ bỏ nội dung (Takedown Notice), vui lòng mở Issue hoặc liên hệ trực tiếp với người duy trì repository.
