# Báo cáo Hiệu chỉnh Giao diện ZingAloRust (AloChat) — 2026-12-09

## 1. Tóm tắt điều hành & Ngữ cảnh Workspace

- **Nhánh Git**: `fix/send-text-with-image`
- **Tài liệu gốc đối chiếu**: `reports/ui-audit-2026-12-08/REPORT.md`, `COVERAGE.md`, `findings.json` (giữ nguyên không chỉnh sửa các báo cáo này). `AGENTS.md` không tồn tại trong repo.
- **Thay đổi có sẵn được giữ nguyên**: `main.rs`, `platform/mod.rs`, `runtime.rs`, `theme.rs`, `ui/chat_view.rs`, `ui/conversation_list.rs`, `ui/modals.rs`, `zalo-proto/src/api/stickers.rs`, `zalo-store/src/media_cache.rs`, cùng submodule `tools/rust-anything`.
- **Phạm vi hoàn thành**:
  - Đã hiệu chỉnh toàn bộ **14 finding (`UI-001`..`UI-014`)** trong mã nguồn và xử lý **Q02** (`20634 ngày trước`).
  - Toàn bộ unit test (`zalo-app`: 281 passed, `zalo-proto`: 183 passed / 2 ignored, `zalo-store`: 119 passed), kiểm tra đóng gói (`scripts/test-package-macos.py`), đo tương phản palette (`measure-palette.py`), và build release `dist/AloChat.app` đều thành công sau lần sửa cuối cùng.
  - **Hạn chế môi trường**: Phiên terminal hiện tại không được cấp quyền macOS **Accessibility** (`AXIsProcessTrusted() == false`, `AXWindows err=-25211`) và **Screen Recording** (`screencapture: could not create image from window`), nên **chưa thể** kiểm tra cây AX trực tiếp, VoiceOver hoặc chụp ảnh kiểm chứng trực quan trên `dist/AloChat.app` đang chạy.

---

## 2. Bảng Trạng thái Xử lý `UI-001` – `UI-014`

| Mã | Mức | Trạng thái | File đã sửa / liên quan | Bằng chứng & Tiêu chí nghiệm thu |
|---|---|---|---|---|
| **UI-001** | P1 | **Đã sửa** (chờ kiểm chứng runtime) | `vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs` | Hợp nhất ID trạng thái sang `egui::Id::unique("todo_create_form_expanded")` và truyền `&mut form_expanded` vào `draw_todo_header(...)` để nút `+ Tạo công việc` và form tạo cùng đọc/ghi một trạng thái trong cùng frame. |
| **UI-002** | P1 | **Đã có sẵn bản sửa một phần + đã bổ sung / Còn chặn AX** | `vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs` | Kiểm tra source cho thấy `row_resp`, `more_resp`, `msg_resp` đã có `widget_info`; đã bổ sung `widget_info` cho avatar bạn bè (`av_resp`). Bị chặn kiểm chứng cây AX runtime do thiếu quyền TCC Accessibility (`err=-25211`). |
| **UI-003** | P2 | **Đã sửa + có unit test** | `vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs` | Thêm `format_quick_message_preview(raw)` trích xuất `title`/`text`/`msg`/`message`/`description` từ payload JSON (fallback plain text) cho cả danh sách và khi nạp vào ô sửa. Unit test `quick_message_preview_extracts_json_text_and_falls_back_to_plain` PASS. |
| **UI-004** | P2 | **Đã sửa** (chờ kiểm chứng UI EN) | `modals.rs`, `conversation_list.rs`, `runtime.rs`, `i18n.rs` | Bọc chuỗi cập nhật ứng dụng, banner đồng bộ tin nhắn, toast `"Đã cập nhật ngôn ngữ hồ sơ."`, thông báo lỗi catalog và empty state Cloud qua `tr(&lang, ...)`; bổ sung cặp dịch EN tương ứng trong `i18n.rs`. |
| **UI-005** | P2 | **Đã sửa** (chờ kiểm chứng runtime) | `modals.rs`, `runtime.rs` | Ẩn nhãn trống `"Chưa có danh mục nào."` khi `state.catalog_mgr.error.is_some()`. Trong `UiCommand::LoadCatalogs`, ánh xạ mã lỗi `113`/quyền sang thông báo thân thiện và ghi log raw error qua `tracing::warn!`. |
| **UI-006** | P2 | **Đã sửa + có unit test** | `vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs` | Cập nhật `zcloud_item_display_name` tạo nhãn fallback `<Loại> · <DD/MM/YYYY> #<4 ký tự cuối>` (và `suggested_name` dạng `<prefix>_<last4>.<ext>`) khi thiếu metadata tên tệp. Unit test `zcloud_item_display_name_builds_readable_fallback_without_raw_id` PASS. |
| **UI-007** | P2 | **Đã sửa / Còn chặn AX** | `vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs` | Bổ sung `WidgetInfo::labeled(egui::Role::CheckBox, true, ...)` cho checkbox từng dòng zCloud và `WidgetInfo::labeled(egui::Role::Button, true, ...)` cho nút `Tải xuống`. Bị chặn kiểm chứng AX runtime. |
| **UI-008** | P2 | **Đã sửa** (chờ kiểm chứng UI) | `modals.rs`, `chat_view.rs`, `nav_rail.rs`, `i18n.rs` | Dùng `⌘` / `⌥` trên macOS (`cfg!(target_os = "macos")`) và `Ctrl +` / `Alt +` trên Windows/Linux cho bảng phím tắt, tooltip `nav_rail` (`⌘1`–`⌘4`) và màn hình chào mừng (`⌘K`). |
| **UI-009** | P2 | **Đã sửa** (chờ kiểm chứng UI) | `modals.rs`, `i18n.rs` | Nhãn chế độ High Contrast dùng `"Tự động theo macOS"` (`"Follow macOS"`) trên macOS thay cho `"Tự động theo Windows"`. |
| **UI-010** | P2 | **Đã sửa** (chờ kiểm chứng UI) | `chat_view.rs`, `app.rs`, `i18n.rs` | Cập nhật `"Chào mừng đến với AloChat"`, tiêu đề cửa sổ popout `"{} - AloChat"`, và tùy chọn `"Chụp không kèm cửa sổ AloChat"`. |
| **UI-011** | P2 | **Đã sửa** (chờ kiểm chứng UI) | `vendor/zalo-rust/crates/zalo-app/src/ui/chat_view.rs` | Chuẩn hóa `draw_composer_toolbar` luôn dùng bố cục gọn: giữ các thao tác chính (`Sticker`, `Biểu cảm`, `GIF`, `Gửi ảnh`, `Gửi tệp`, `Chụp màn hình`, `Ghi âm`) và gom tiện ích phụ vào menu `Thêm` có đầy đủ nhãn/tooltip/a11y. |
| **UI-012** | P2 | **Đã sửa** (chờ kiểm chứng UI) | `contacts_view.rs`, `i18n.rs` | Tách empty state trong Cloud workspace theo `active_tab` (`Ảnh/Video`, `Tệp`, `Liên kết`, `Thoại`, `Ghi chú`, `Tất cả`) và theo trạng thái tìm kiếm (`!query.is_empty()`). |
| **UI-013** | P2 | **Đã sửa + đã đo palette nguồn** | `vendor/zalo-rust/crates/zalo-app/src/theme.rs` | Chỉnh `control_border`: Light `#75859C` (`3.756` trên `card_bg`, `3.353` trên `input_bg`), Dark `#6E7887` (`3.405` trên `card_bg`, `3.946` trên `input_bg`) qua `measure-palette.py` (ngưỡng `3.0`). Chưa đo rendered trên GlassLight/GlassDark. |
| **UI-014** | P2 | **Đã sửa** (chờ kiểm chứng `820×560`) | `vendor/zalo-rust/crates/zalo-app/src/ui/chat_view.rs` | Ràng buộc `hard_max_bubble_w = (avail_w - 28.0).max(120.0)`, đưa `avail.width()` vào `sig_hash` cache của `measure_self_bubble_width`, thêm khoảng đệm `2.0px` bên phải và clamp `safe_bubble_w` khi vẽ bubble tự gửi. |

---

## 3. Điều tra `Q01` – `Q04`

| Mã | Kết quả điều tra & xử lý |
|---|---|
| **Q01 (Popout Cloud trắng)** | **Chưa xác nhận / Còn chặn**: Không thể chụp màn hình hoặc đọc cây AX cửa sổ popout `380×420` từ shell vì thiếu quyền Screen Recording & Accessibility. |
| **Q02 (`20634 ngày trước`)** | **Đã xác nhận nguyên nhân & đã sửa + có unit test**: Trong `state.rs`, `format_last_online_i18n_at` chỉ kiểm tra `last_online_ms <= 0`, nên các giá trị sentinel dương gần epoch (ví dụ `1`, `1000`, `86_400_000`) bị tính ra ~20.634 ngày. Đã thêm guard `ts_ms < 1_104_537_600_000` (trước 2005-01-01Z) trả về chuỗi rỗng, kèm unit test `format_last_online_ignores_epoch_sentinels_and_formats_valid_timestamps` PASS. |
| **Q03 (Hiệu năng danh bạ)** | **Chưa kiểm chứng**: Chưa chạy benchmark danh bạ 1.000/10.000 mục hoặc đo frame timing thực tế. |
| **Q04 (Ổn định đa cửa sổ / chuyển tab nhanh)** | **Chưa kiểm chứng**: Phụ thuộc vào kiểm tra AX/runtime nhiều lần liên tiếp trên phiên có quyền TCC Accessibility. |

---

## 4. Kết quả Kiểm tra Tự động (sau lần sửa cuối cùng)

1. **`cargo test --locked --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-proto -p zalo-store -p zalo-app -- --test-threads=4`**:
   - `zalo-app`: **281 passed; 0 failed; 0 ignored**
   - `zalo-proto`: **183 passed; 0 failed; 2 ignored**
   - `zalo-store`: **119 passed; 0 failed; 0 ignored**
2. **`python3 scripts/test-package-macos.py`**: **OK** (`Ran 1 test in 1.006s`).
3. **`python3 reports/ui-audit-2026-12-08/measure-palette.py`**: 30 cặp màu nguồn đạt kiểm tra (`control_border` Light/Dark đạt `>= 3.0`).
4. **`cargo build --release --locked --manifest-path vendor/zalo-rust/Cargo.toml -p zalo-app && python3 scripts/package-macos.py release`**: Thành công, tạo & ký ad-hoc `dist/AloChat.app`.

---

## 5. Phần chưa kiểm tra & Rủi ro còn lại

- **Kiểm chứng trực quan & cây AX trên `dist/AloChat.app` (Bị chặn bởi TCC macOS)**:
  - Chưa kiểm tra được bằng mắt và screenshot thực tế tại các kích thước cửa sổ chính `820×560`, `1024×768`, kích thước lớn và popout `380×420`.
  - Chưa kiểm tra runtime trên 4 theme (`Light`/`Dark`/`GlassLight`/`GlassDark`), 2 ngôn ngữ (`VI`/`EN`), 2 mức cỡ chữ (`100%`/`130%`), các trạng thái `loaded/empty/error/disabled/focus`, bàn phím, cây AX (đặc biệt `UI-002` Danh bạ, `UI-007` zCloud) và VoiceOver.
  - **Khuyến nghị bước tiếp theo**: Chạy lại `dist/AloChat.app` từ phiên Terminal/IDE đã được cấp quyền **Accessibility** và **Screen Recording** trong *System Settings → Privacy & Security* để hoàn tất kiểm chứng runtime + AX cho `UI-001`, `UI-002`, `UI-007`, `UI-011`, `UI-014` và `Q01`.
- **Rủi ro hiệu năng danh bạ (`Q03`)**: Đường dẫn vẽ danh bạ vẫn chưa được đo benchmark ở quy mô lớn (1.000–10.000 liên hệ).
