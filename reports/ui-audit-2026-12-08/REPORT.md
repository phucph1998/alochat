Method: design review only (detector not applicable, native platform). Kèm audit kỹ thuật source và bằng chứng macOS AX.

# Audit giao diện ZingAloRust / AloChat — 08/12/2026

Đây là báo cáo của phiên audit trên ứng dụng có sẵn, **chưa phải xác nhận toàn bộ tổ hợp giao diện đã đạt**. Không sửa source giao diện, không commit hoặc upload ảnh.

## Kết quả và phạm vi

- Danh mục: **68 mục phạm vi**, gồm 10 nhóm màn hình/khung và 58 biến thể `ModalKind`. Đây không phải 68 route độc lập: S09 và M09 cùng Settings; ForwardMessage/ForwardMessages dùng chung renderer.
- **30/68 mục có quan sát runtime một phần**, gồm 28 mục có ảnh/thao tác và 2 mục chỉ có AX. Trong 30 mục có 21 biến thể modal; ScheduledMessages và ChangePassword chỉ xác nhận bằng AX/transcript, chưa có ảnh đúng modal. Phần còn lại có inventory và source/layout scan, không được đánh dấu đã test runtime.
- **78 capture gốc** kèm nhiều cây AX, lưu ngoài repo. Tên capture mô tả ý định; `runtime-cases.csv` đánh dấu ảnh trung gian hoặc chưa tới đích. Không dùng ảnh trung gian để tuyên bố đã kiểm tra modal đích.
- **14 mục hiệu chỉnh: P0 = 0, P1 = 2, P2 = 12, P3 = 0.** P0 = 0 chỉ có nghĩa chưa tìm thấy P0 trong phạm vi quan sát, không chứng minh các luồng chưa test an toàn.
- Runtime: `/Applications/AloChat.app` **v1.0.1**, cùng SHA-256 với `dist/AloChat.app`: `3419b6d5c81f688a4d73ba852544c35552deafb9da67782bd13f885c16bfba6a`. Bản build cũ hơn các sửa đổi source đang có. Mỗi finding ghi riêng runtime/source; cần kiểm tra lại trên build mới trước khi sửa một lỗi có thể đã được xử lý trong source.
- Cửa sổ chính được quan sát bằng ảnh **3600×2260 pixels**; ước tính 1800×1130 points cả chrome ở 2×, không phải xác nhận client viewport. Source đặt minimum client **820×560**. Đã thử resize/zoom/tile nhưng **không xác minh được cửa sổ chính ở 820×560 hoặc 1024×768**; các ô này là not_tested. Popout có capture 1040×1424 pixels nhưng nội dung trắng, xem mục cần xác minh.
- Đã đổi và khôi phục **Light, Tiếng Việt, cỡ chữ 100%**; đã xem Dark, GlassLight, GlassDark và preset chữ 130% trên Settings. Chưa test System, mọi accent, wallpaper, high contrast hoặc mọi tổ hợp màn hình × theme × ngôn ngữ.
- Theo giới hạn được người dùng chọn: chỉ mở chat/media **Cloud của tôi**, không mở hội thoại khác; không gửi tin, tạo nhóm, kết bạn, gọi điện hoặc xác nhận hành động xóa. Danh bạ và lời mời chỉ xem; các thao tác đọc có thể cập nhật cache/badge. Thử Mở một PDF Cloud có tải tệp vào cache; không chứng minh viewer nội bộ đã chạy.

## Tài liệu đi kèm

- [Danh mục màn hình và điểm vào source](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/inventory.csv)
- [Ma trận bao phủ theo màn hình, trạng thái, kích thước, theme, ngôn ngữ](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/coverage.csv)
- [Nhật ký capture và cờ ảnh chưa xác minh đích](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/runtime-cases.csv)
- [Danh sách hiệu chỉnh dạng bảng](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/findings.csv)
- [Dữ liệu đầy đủ của từng finding](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/findings.json)
- [Fingerprint source lúc tổng hợp](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/source-manifest.json)
- [Manifest ảnh — không chứa nội dung ảnh](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/evidence-manifest.json)
- [Phép đo tương phản token](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/palette-contrast.csv)
- [Probe độc lập cho lỗi ID của form công việc](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/probe-result.txt)
- [Ảnh và cây AX — chỉ lưu cục bộ ngoài repo](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/INDEX.md)

## Nhìn từ Taste và Impeccable

Đây là giao diện **Operate** dùng để làm việc hằng ngày. Không áp yêu cầu hero, bốn ảnh, animation hay bố cục marketing lên app chat. Không coi màu xanh thương hiệu, các card đối tượng ngang hàng hoặc theme Kính do sản phẩm cung cấp là lỗi chỉ vì house style của Taste không thích chúng.

Giao diện có hệ thống rõ: rail cố định, danh sách và nội dung tách bạch, typography và palette khá nhất quán, Settings có 8 nhóm dễ nhận ra. Cần giữ cấu trúc này. Các điểm làm giảm chất lượng hiện nay nằm ở hành vi không khớp lời hứa, nội dung kỹ thuật lộ ra, nhãn sai nền tảng và toolbar quá nhiều lựa chọn. Ưu tiên khôi phục thao tác chính và khả năng truy cập trước khi chỉnh trang trí.

Ba thay đổi có tác động lớn nhất:

1. Sửa ID mở form công việc — thao tác chính hiện không đưa tới bước nhập liệu.
2. Build lại và xác minh cây AX danh bạ — nội dung chính nhìn thấy nhưng không được cây AX của bản chạy phản ánh.
3. Chuẩn hóa cách hiển thị dữ liệu và copy hệ thống: JSON tin nhanh, ID zCloud, lỗi API, bản dịch và nhãn phím tắt.

Điểm Nielsen tham khảo **21/40, chỉ cho phạm vi đã quan sát**, không phải điểm bao phủ cả sản phẩm:

| Heuristic | Điểm /4 | Cơ sở |
|---|---:|---|
| Trạng thái hệ thống | 3 | Có loading, progress, selected state; empty/error cần tách rõ |
| Ngôn ngữ quen thuộc | 2 | JSON, mã tệp và API error lọt vào UI |
| Kiểm soát và thoát | 3 | Escape đóng được nhiều modal/picker; chưa kiểm thử undo/destructive |
| Nhất quán | 2 | Tên app, Ctrl/Command và Windows/macOS chưa thống nhất |
| Ngăn lỗi | 2 | Có disabled actions; form và validation biên chưa phủ hết |
| Nhận biết thay vì ghi nhớ | 2 | Toolbar nhiều icon cùng mức ưu tiên |
| Hiệu quả sử dụng | 2 | Command+K/F hoạt động, hướng dẫn phím tắt gây nhầm |
| Tối giản thị giác | 3 | Khung nhất quán; toolbar và khoảng trống một số modal cần tinh chỉnh |
| Phục hồi lỗi | 1 | Lỗi quyền API thô đi cùng empty state |
| Trợ giúp | 1 | Có tooltip; chưa thấy hướng dẫn phục hồi phù hợp cho lỗi quan sát |

Không chấm tổng kỹ thuật /20: chưa có profiling hiệu năng, VoiceOver end-to-end và kiểm tra đủ kích thước. Các điểm này chưa có bằng chứng để cho điểm đạt.

## Danh sách hiệu chỉnh

Mức ưu tiên phản ánh tác động trong điều kiện nêu tại từng mục. Các nhận xét thẩm mỹ được ghi rõ là nhận xét thiết kế, không trộn thành vi phạm kỹ thuật.

### UI-001 · P1 · Nút tạo công việc đổi nhãn nhưng không mở biểu mẫu

- **Loại:** Behavior.
- **Bằng chứng/phạm vi:** Runtime v1.0.1 + source hiện tại + probe egui.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs:6322](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs:6322) — vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs:6322; :6336; :6415.
- **Tài liệu:** [24-task-create.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/24-task-create.png), [77-task-create-stable.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/77-task-create-stable.png), [77-task-create-stable.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/77-task-create-stable.ax.txt), [probe-result.txt](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/probe-result.txt).
- **Ảnh hưởng:** Không thể bắt đầu nhập công việc từ thao tác chính của màn hình Giao việc.
- **Đề xuất:** Dùng một ID ổn định chung hoặc truyền cờ mở form từ workspace xuống header. Đọc và ghi cờ trong cùng scope; không đổi cấu trúc giao diện ngoài phần này.
- **Nghiệm thu:** Bấm + Tạo công việc mới thấy trường tiêu đề, mô tả, người nhận, hạn và nút tạo; bấm Ẩn biểu mẫu đóng form. Giữ đúng qua nhiều frame và ở 820×560/1024×768.
- **Playbook sau audit:** `$impeccable harden`.

### UI-002 · P1 · Nội dung danh bạ nhìn thấy nhưng thiếu trong cây accessibility

- **Loại:** Accessibility.
- **Bằng chứng/phạm vi:** Đã tái hiện trên runtime v1.0.1; chưa xác nhận trên binary build từ source hiện tại.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs:91](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs:91) — vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs:91; :984; :1290.
- **Tài liệu:** [15-contacts-friends.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/15-contacts-friends.png), [78-contacts-accessibility-recheck.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/78-contacts-accessibility-recheck.png), [78-contacts-accessibility-recheck.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/78-contacts-accessibility-recheck.ax.txt).
- **Ảnh hưởng:** Cây AX ở lượt kiểm tra ổn định chỉ có rail và sidebar. Danh sách bạn, bộ lọc, sắp xếp và các nút hàng nhìn thấy trên ảnh không được công cụ AX truy cập. Chưa chạy VoiceOver end-to-end.
- **Đề xuất:** Build lại source hiện tại trước khi sửa vì source đã có widget_info ở các hàng. Đối chiếu AccessKit của phần nội dung chính, scope/panel và cây AX ở bản build mới; bổ sung role, tên, trạng thái và hành động còn thiếu.
- **Nghiệm thu:** Mỗi hàng nhìn thấy có tên truy cập được; thao tác hàng, bộ lọc và sắp xếp xuất hiện trong AX, có thứ tự focus hợp lý; xác minh riêng với VoiceOver và bàn phím.
- **Playbook sau audit:** `$impeccable audit`.

### UI-003 · P2 · Tin nhắn nhanh hiển thị nguyên JSON

- **Loại:** Content / data rendering.
- **Bằng chứng/phạm vi:** Runtime + source hiện tại.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:7623](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:7623) — vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:7623.
- **Tài liệu:** [13-settings-quickmessages-en.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/13-settings-quickmessages-en.png), [13-settings-quickmessages-en.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/13-settings-quickmessages-en.ax.txt).
- **Ảnh hưởng:** Người dùng phải đọc cấu trúc title/params để tìm nội dung mẫu. Chuỗi kỹ thuật chiếm diện tích và làm giảm khả năng nhận diện mẫu trả lời.
- **Đề xuất:** Chuẩn hóa payload tin nhanh thành văn bản hiển thị; tách title khỏi JSON khi đúng định dạng, giữ fallback cho tin văn bản thường. Áp dụng cùng cách chuẩn hóa cho xem trước và sửa mẫu.
- **Nghiệm thu:** Mẫu có message JSON hiển thị câu trong title; message plain text vẫn nguyên vẹn; params/null và dấu ngoặc JSON không xuất hiện trong phần nội dung người dùng đọc.
- **Playbook sau audit:** `$impeccable clarify`.

### UI-004 · P2 · Chế độ English còn nhiều chuỗi hệ thống tiếng Việt

- **Loại:** Localization.
- **Bằng chứng/phạm vi:** Runtime + kiểm tra dictionary/source.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:4477](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:4477) — vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:4477; :4487; :4495; ui/conversation_list.rs (banner sync); i18n.rs.
- **Tài liệu:** [08-settings-general-en.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/08-settings-general-en.png), [08-settings-general-en.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/08-settings-general-en.ax.txt), [translation-check.json](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/translation-check.json).
- **Ảnh hưởng:** Ngôn ngữ giao diện thiếu nhất quán. Banner đồng bộ, thông tin cập nhật và thông báo cập nhật ngôn ngữ vẫn tiếng Việt; đây là chuỗi hệ thống, không phải nội dung tin nhắn do người dùng viết.
- **Đề xuất:** Đưa toàn bộ chuỗi hệ thống và format động qua tr(), bổ sung key tiếng Anh; giữ nguyên tên, tin nhắn và nội dung người dùng.
- **Nghiệm thu:** Khi chọn English, banner sync, update status, nút update và toast của thao tác đổi ngôn ngữ đều là tiếng Anh. Thử lại ở cả cỡ chữ 100% và 130%.
- **Playbook sau audit:** `$impeccable clarify`.

### UI-005 · P2 · Lỗi danh mục sản phẩm lộ thông báo API thô

- **Loại:** Error recovery.
- **Bằng chứng/phạm vi:** Runtime lỗi thật + UI source.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:21448](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:21448) — vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:21448; :21503.
- **Tài liệu:** [49-catalog.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/49-catalog.png), [49-catalog.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/49-catalog.ax.txt).
- **Ảnh hưởng:** Hiển thị Zalo API error (Some(113)) và thông điệp quyền truy cập, đồng thời nói Chưa có danh mục nào. Người dùng khó phân biệt lỗi tải với danh sách thực sự trống và không biết thao tác tiếp theo.
- **Đề xuất:** Ánh xạ lỗi không được cấp quyền thành thông báo ngắn, đúng khả năng tài khoản; không hiển thị empty state thành công khi tải thất bại. Giữ retry hoặc hướng dẫn phù hợp, chi tiết kỹ thuật đưa vào log.
- **Nghiệm thu:** Với lỗi 113, UI nói rõ tính năng chưa được hỗ trợ/cấp quyền; không hiện mã Rust/API thô, không khẳng định danh sách trống; đường phục hồi có ý nghĩa.
- **Playbook sau audit:** `$impeccable harden`.

### UI-006 · P2 · zCloud dùng mã noise_id làm tên tệp

- **Loại:** Information architecture / content.
- **Bằng chứng/phạm vi:** Runtime + source hiện tại.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:27618](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:27618) — vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:27618.
- **Tài liệu:** [45-zcloud-media.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/45-zcloud-media.png), [45-zcloud-media.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/45-zcloud-media.ax.txt).
- **Ảnh hưởng:** Danh sách hiển thị chuỗi định danh khó đọc nên khó chọn đúng tệp trước khi tải, đặc biệt khi nhiều mục có cùng dung lượng/ngày.
- **Đề xuất:** Ưu tiên metadata đã giải mã; khi tên chưa có, hiển thị nhãn có nghĩa theo loại tệp, ngày và kích thước, cùng trạng thái cần đồng bộ nếu phù hợp. Không trình bày mã nội bộ như tên thật.
- **Nghiệm thu:** Mục thiếu metadata có tên fallback dễ phân biệt; sau đồng bộ tên được cập nhật. Mã kỹ thuật không là nội dung chính của hàng.
- **Playbook sau audit:** `$impeccable clarify`.

### UI-007 · P2 · Checkbox chọn tệp zCloud không có accessible name

- **Loại:** Accessibility.
- **Bằng chứng/phạm vi:** Runtime AX + source hiện tại.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:28193](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:28193) — vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:28193.
- **Tài liệu:** [45-zcloud-media.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/45-zcloud-media.ax.txt), [45-zcloud-media.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/45-zcloud-media.png).
- **Ảnh hưởng:** Các checkbox được AX đọc như off, không nói mục nào sẽ được chọn. Người dùng cần công nghệ hỗ trợ khó thực hiện chọn nhiều tệp chính xác.
- **Đề xuất:** Đặt accessible name theo tên hiển thị của tệp và liên kết rõ với hàng; giữ thông báo selected/unselected và tên riêng cho thao tác tải của từng hàng.
- **Nghiệm thu:** AX/VoiceOver đọc Chọn <tên tệp> cùng trạng thái; nhiều hàng có tên khác nhau; có thể chọn và bỏ chọn bằng bàn phím.
- **Playbook sau audit:** `$impeccable audit`.

### UI-008 · P2 · Hướng dẫn ghi Ctrl nhưng phím tắt thực tế dùng Command trên macOS

- **Loại:** Platform conventions.
- **Bằng chứng/phạm vi:** Đã thao tác Ctrl+K và Command+K + source.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/app.rs:4076](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/app.rs:4076) — vendor/zalo-rust/crates/zalo-app/src/app.rs:4076; ui/modals.rs:6135; ui/chat_view.rs:1687.
- **Tài liệu:** [11-settings-shortcuts-en.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/11-settings-shortcuts-en.png), [55-keyboard-ctrl-k.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/55-keyboard-ctrl-k.ax.txt), [56-keyboard-command-k.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/56-keyboard-command-k.ax.txt), [58-cloud-in-chat-search.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/58-cloud-in-chat-search.ax.txt).
- **Ảnh hưởng:** Ctrl+K không mở tìm kiếm trong lượt kiểm tra; Command+K đưa focus vào ô tìm kiếm. Copy và tooltip hướng người dùng macOS tới tổ hợp khác với handler.
- **Đề xuất:** Sinh nhãn phím tắt theo nền tảng từ cùng định nghĩa handler: ⌘/Command trên macOS, Ctrl trên Windows/Linux. Rà soát cả rail, welcome, toolbar và bảng phím tắt.
- **Nghiệm thu:** Nhãn của tìm kiếm, chuyển tab, định dạng và mở cài đặt khớp tổ hợp hoạt động trên mỗi OS; Command+K/F được kiểm chứng trên macOS.
- **Playbook sau audit:** `$impeccable clarify`.

### UI-009 · P2 · Lựa chọn Follow Windows xuất hiện trên macOS

- **Loại:** Platform conventions.
- **Bằng chứng/phạm vi:** Runtime VI/EN + source hiện tại.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:5142](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:5142) — vendor/zalo-rust/crates/zalo-app/src/ui/modals.rs:5142.
- **Tài liệu:** [03-settings-appearance-light.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/03-settings-appearance-light.png), [09-settings-appearance-en.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/09-settings-appearance-en.png).
- **Ảnh hưởng:** Người dùng macOS không biết mục tự động đang theo thiết lập nào và liệu có tác dụng trên máy của mình.
- **Đề xuất:** Đổi nhãn theo nền tảng và khả năng thực tế. Chỉ cung cấp chế độ tự động theo OS khi tích hợp đã có; giữ Bật/Tắt thủ công rõ ràng.
- **Nghiệm thu:** macOS không thấy nhãn Windows. Thay đổi Accessibility/appearance của OS được phản ánh nếu UI quảng bá chế độ tự động; nếu chưa hỗ trợ, trạng thái được nói rõ.
- **Playbook sau audit:** `$impeccable adapt`.

### UI-010 · P2 · Tên ứng dụng trong shell và lời chào chưa thống nhất

- **Loại:** Brand / content.
- **Bằng chứng/phạm vi:** Runtime v1.0.1 + một số chuỗi còn trong source.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/main.rs:91](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/main.rs:91) — vendor/zalo-rust/crates/zalo-app/src/main.rs:91; app.rs:6872; ui/chat_view.rs:1670; ui/nav_rail.rs.
- **Tài liệu:** [01-settings-general-vi-light.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/01-settings-general-vi-light.png), [29-cloud-popout-chat.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/29-cloud-popout-chat.png), [41-tools-menu.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/41-tools-menu.png).
- **Ảnh hưởng:** README và bundle dùng AloChat nhưng tiêu đề chạy, lời chào, tên popout và menu khóa còn dùng Zalo; banner bản cũ còn ZingAlo. Nhận diện chủ thể ứng dụng không rõ.
- **Đề xuất:** Thống nhất tên sản phẩm AloChat trong shell/welcome/cửa sổ/cài đặt. Giữ Zalo ở nơi chỉ dịch vụ đăng nhập hoặc giao thức bên thứ ba; không thay tên trong nội dung người dùng.
- **Nghiệm thu:** Cài đặt bundle, cửa sổ chính, popout, welcome và menu khóa dùng cùng tên ứng dụng; thuật ngữ dịch vụ bên thứ ba được dùng đúng ngữ cảnh.
- **Playbook sau audit:** `$impeccable clarify`.

### UI-011 · P2 · Toolbar soạn tin có quá nhiều icon cùng mức nhấn

- **Loại:** Taste / cognitive load.
- **Bằng chứng/phạm vi:** Đánh giá thiết kế từ screenshot và cây AX, không phải lỗi chức năng.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/chat_view.rs](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/chat_view.rs) — vendor/zalo-rust/crates/zalo-app/src/ui/chat_view.rs (composer toolbar, khoảng :18000 trở đi).
- **Tài liệu:** [29-cloud-popout-chat.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/29-cloud-popout-chat.png), [69-formatting-toolbar.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/69-formatting-toolbar.png).
- **Ảnh hưởng:** Khoảng 20 thao tác cùng hàng, nhiều icon ít quen thuộc; bật định dạng thêm một hàng nữa. Tác vụ gửi ảnh/tệp phải cạnh tranh với thẻ ngân hàng, danh mục và các tiện ích ít dùng.
- **Đề xuất:** Giữ một nhóm thao tác thường dùng, gom tiện ích vào menu có nhãn Thêm, giữ thứ tự ổn định và lối truy cập bằng bàn phím. Giữ tooltip và accessible name đang có.
- **Nghiệm thu:** Người mới nhận ra gửi ảnh/tệp mà không phải dò toàn bộ hàng icon; tiện ích vẫn truy cập được; xác minh không mất thao tác ở 820px và popout 380px.
- **Playbook sau audit:** `$impeccable distill`.

### UI-012 · P2 · Empty state của bộ lọc Cloud nói toàn bộ Cloud trống

- **Loại:** UX copy / states.
- **Bằng chứng/phạm vi:** Đối chiếu All có dữ liệu với Files trống trong runtime.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs) — vendor/zalo-rust/crates/zalo-app/src/ui/contacts_view.rs (Cloud workspace empty state).
- **Tài liệu:** [27-cloud-workspace.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/27-cloud-workspace.png), [28-cloud-empty-files.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/28-cloud-empty-files.png), [28-cloud-empty-files.ax.txt](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/28-cloud-empty-files.ax.txt).
- **Ảnh hưởng:** Khi chỉ tab Tệp không có dữ liệu, thông điệp Cloud của tôi chưa có nội dung lưu trữ dễ khiến người dùng hiểu các mục khác cũng mất hoặc chưa tải.
- **Đề xuất:** Dùng thông báo theo phạm vi: Chưa có tệp trong Cloud hoặc Không có kết quả cho bộ lọc này; giữ đường bỏ lọc và trạng thái đang tải/phân trang riêng.
- **Nghiệm thu:** All có dữ liệu nhưng Files trống thì copy chỉ nói Files; tìm kiếm không có kết quả khác với tài khoản mới; số đếm và phạm vi hiển thị rõ.
- **Playbook sau audit:** `$impeccable clarify`.

### UI-013 · P2 · Token viền control chưa đạt mốc tương phản 3:1

- **Loại:** Contrast / design tokens.
- **Bằng chứng/phạm vi:** Đo source palette hiện tại, chưa phải chứng nhận WCAG của runtime.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/theme.rs:127](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/theme.rs:127) — vendor/zalo-rust/crates/zalo-app/src/theme.rs:127; :175; :738.
- **Tài liệu:** [palette-contrast.csv](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/palette-contrast.csv), [measure-palette.py](/Users/newtech/Desktop/ZingAloRust/reports/ui-audit-2026-12-08/measure-palette.py).
- **Ảnh hưởng:** Light: control_border/card_bg = 2.564, /input_bg = 2.289. Dark: 2.214 và 2.565. Khi viền là dấu hiệu cần thiết để nhận diện control, mức này thấp hơn benchmark 3:1.
- **Đề xuất:** Tăng tương phản viền control cần thiết hoặc cung cấp dấu hiệu thay thế đạt mốc. Không tăng tương phản mọi đường phân cách trang trí. Kiểm tra pixel của control sau khi build, cả focus/disabled.
- **Nghiệm thu:** Các ranh giới cần thiết đạt ≥3:1 trên nền kề; text chính/phụ vẫn ≥4.5:1 khi áp dụng. Đo riêng Glass với nền thực tế, không suy ra từ RGB chưa composite.
- **Playbook sau audit:** `$impeccable colorize`.

### UI-014 · P2 · Thẻ tin nhắn Cloud bị cắt ở mép phải

- **Loại:** Layout / overflow.
- **Bằng chứng/phạm vi:** Đã thấy trên bản v1.0.1 ở cả khi đóng và mở drawer; chưa xác định nguyên nhân trên source mới.
- **Vị trí:** [vendor/zalo-rust/crates/zalo-app/src/ui/chat_view.rs:13368](/Users/newtech/Desktop/ZingAloRust/vendor/zalo-rust/crates/zalo-app/src/ui/chat_view.rs:13368) — vendor/zalo-rust/crates/zalo-app/src/ui/chat_view.rs:13368; :13431.
- **Tài liệu:** [29-cloud-popout-chat.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/29-cloud-popout-chat.png), [31-cloud-drawer-open.png](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/31-cloud-drawer-open.png), [29-cloud-popout-chat-detail.jpg](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/29-cloud-popout-chat-detail.jpg), [31-cloud-drawer-open-detail.jpg](/Users/newtech/.codex/visualizations/2026/12/08/01a254a6-0e4e-71f0-b83c-004568366f1b/zingalo-ui-audit/31-cloud-drawer-open-detail.jpg).
- **Ảnh hưởng:** Một phần card/ảnh bên phải nằm ngoài clip của vùng chat, viền phải không khép kín; mở drawer làm vùng nhìn thấy của card hẹp hơn.
- **Đề xuất:** Đo và giới hạn kích thước toàn bộ bubble + frame + margin theo vùng chat thực tế trước khi căn phải; kiểm tra lại sau ảnh tải xong và sau đóng/mở drawer. Xác minh trên build hiện tại trước khi thay đổi.
- **Nghiệm thu:** Toàn bộ card, ảnh, chữ và các nút nằm trong vùng chat; không bị clip ở mép phải ở các kích thước hỗ trợ, cả trước/sau tải ảnh và khi mở drawer.
- **Playbook sau audit:** `$impeccable layout`.

## Cần xác minh thêm — không tính vào 14 finding

- **Q01 — Popout Cloud trắng:** capture 60/61 trắng và AX chỉ có chrome ở cửa sổ lớn/khôi phục. Chưa tách được lỗi render app khỏi hạn chế capture Metal/ScreenCaptureKit; phiên có một lỗi capture audio/video (-3811). Cần kiểm tra bằng mắt trên build mới, thử nhập/focus/resize, rồi đối chiếu capture riêng. Chưa gọi đây là P0/P1 đã xác nhận. Cửa sổ phụ đã đóng.
- **Q02 — “20634 ngày trước” ở OA:** có trong AX của bản chạy. Source hiện tại đã bỏ timestamp ≤0 nhưng chưa xác định giá trị đầu vào thực và sentinel khác. Cần kiểm tra dữ liệu presence đúng loại tài khoản và không hiển thị ngày từ epoch khi thông tin không có.
- **Q03 — Hiệu năng danh bạ:** source lọc/clone/sort và duyệt bạn bè mỗi lượt vẽ; chưa có benchmark 1.000/10.000 mục hoặc frame timing. Đây là rủi ro cần đo, không phải kết luận app đang giật.
- **Q04 — Độ ổn định khi nhiều cửa sổ/đổi tab nhanh:** một số cây AX/capture xuất hiện trễ so với thao tác. Chưa xác định phần do app hay công cụ tự động hóa; không coi các modal rỗng ở frame đầu là lỗi accessibility đã xác nhận. UI-002 dùng lần kiểm tra danh bạ ổn định riêng.

## Phần chưa kiểm tra và thứ tự hoàn thiện

1. **Build đúng source hiện tại**, dùng profile/fixture thử nghiệm tách biệt, rồi chạy lại UI-001/UI-002/UI-014 trước khi chỉnh code tương ứng. Không dùng tình trạng của v1.0.1 để khẳng định source mới vẫn hỏng.
2. **Cửa sổ chính 820×560, 1024×768 và client lớn**, từng screen và modal, cả 100%/130%/150%; popout ở minimum 380×420. Không giả lập bằng cách co ảnh chụp.
3. **Auth**: QR generating/ready/scanned/expired/declined/rate-limit, password, captcha, OTP, restore/network error. Không đăng xuất tài khoản thật để ép trạng thái.
4. **Chat cá nhân/nhóm/OA và quản trị nhóm**: cần fixture hoặc phạm vi mới được phép; hiện chỉ chat Cloud. Bao gồm reply/forward/reaction/poll, app lock/unlock, hidden chat/PIN và các confirmation.
5. **Media**: lightbox, video/audio playback, document viewer, editor/crop, OCR, camera, screenshot, paste Excel. Gallery loaded không thay thế kiểm thử các viewer/editor.
6. **State coverage**: loaded/empty/loading/error/disabled/success/focus/hover, dữ liệu dài/nhiều bản ghi và role khác. Chưa tạo lỗi gửi tin, thao tác xóa, quyền camera/micro, 2FA hoặc giao dịch để kiểm tra.
7. **A11y/performance**: VoiceOver, toàn bộ flow keyboard, focus trap/return, OS text scaling, reduced motion, frame time, CPU/RAM/startup và tải lớn. Không áp Lighthouse/HTML detector lên egui.
8. **Theme/i18n**: System, accent còn lại, high contrast, wallpaper, English ngoài các tab đã xem và mọi tổ hợp trên màn hình nhỏ.

Chi tiết mỗi mục nằm trong `coverage.csv`; `not_tested` không đồng nghĩa đạt, `source_only/layout_scan` không đồng nghĩa đã thao tác runtime.

## Kiểm tra đã chạy và nguồn

- CodeGraph dùng để xác định cấu trúc/entry point; các tệp Rust UI lớn không nằm trong cây index được đọc trực tiếp theo đường dẫn đã xác định. `source-modal-layout.json` quét phần geometry/scroll của các renderer modal, không tuyên bố đọc toàn bộ logic 28.000 dòng.
- Probe headless egui 0.37.0 **exit 0**: `ids_equal=false; header_expanded=true; body_expanded=false`. Probe khớp nesting liên quan và không mở cửa sổ, không nạp dữ liệu tài khoản. Phép thử hỗ trợ nguyên nhân UI-001; screenshot runtime độc lập tái hiện kết quả.
- `measure-palette.py`: **30 cặp token opaque**. 24 cặp text/nền và 2 cặp nhãn trắng/primary đạt benchmark 4.5:1 trong tập này. 4 cặp viền control/nền dưới 3:1. Chưa kiểm chứng mọi chỗ dùng token, glass compositing, accent hoặc mọi pixel runtime.
- Kiểm tra dictionary xác nhận thiếu các key cập nhật app được nêu ở UI-004; kết quả trong `translation-check.json`. Đây là tập key được kiểm tra, không phải thống kê đầy đủ mọi bản dịch còn thiếu.
- Đã xem các contact sheet của ảnh: Settings, 4 sheet surface và 3 sheet cuối; xem crop riêng cho task/card/popout.
- Không chạy unit suite/build sản phẩm vì không thay đổi mã ứng dụng; binary cài sẵn vẫn v1.0.1. Probe audit riêng được biên dịch và chạy.
- [Taste Skill](https://github.com/leonxlnx/taste-skill) và [Impeccable](https://github.com/pbakaus/impeccable); dùng bản skill local đã đọc trong phiên. Khung kiểm tra native được điều chỉnh cho desktop egui, không áp tiêu chuẩn kích thước chạm iOS/Android lên mọi nút desktop.

## Run notes

- Native method: đánh giá trong một context; sub-agent/detector HTML không áp dụng cho phương pháp native. Không tạo overlay và không có dev/live server để dọn.
- Không có `.impeccable/critique/ignore.md`, PRODUCT.md hoặc DESIGN.md ở root khi bắt đầu. Không tạo brand/spec mới trong audit.
- Không dùng critique snapshot engine/trend cho nhóm 68 mục; báo cáo này cùng JSON/CSV là snapshot có fingerprint riêng. Không sửa cấu hình Impeccable hoặc cài/update skill.
- Ảnh gốc và AX ở ngoài repo theo yêu cầu. Không tải chúng lên dịch vụ khác. Thư mục `reports/.../evidence/` trong repo không chứa ảnh.
- Giữ nguyên source đang sửa trước phiên; chỉ thêm tài liệu, dữ liệu đo và probe trong thư mục báo cáo. Không commit/push.
- Theme Light, ngôn ngữ VI, preset cỡ chữ 100% đã được khôi phục trong quá trình kiểm tra; đóng modal/picker và popout do audit mở. Không tuyên bố khôi phục trạng thái dữ liệu sống, badge, cache hoặc scroll mà app tự cập nhật.
- Không xác nhận resize chính thành công: mọi capture chính vẫn cùng kích thước; các thử kéo/zoom/tile không được tính thành pass ở minimum.

**Questions skipped:** người dùng yêu cầu audit và chưa chỉnh sửa giao diện; các phần cần fixture/phạm vi khác đã được ghi vào ma trận thay vì tự mở hội thoại hoặc thay đổi tài khoản thật.
