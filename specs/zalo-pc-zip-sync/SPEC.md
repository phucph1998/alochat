# SPEC — Chuyển đổi dữ liệu 2 chiều ZaloRust ⇄ Zalo Desktop gốc (`.zl.zip` / `.zip`)

## 1. Mục tiêu
Hỗ trợ **Xuất (Export)** dữ liệu từ `ZaloRust` sang tệp chuẩn Zalo Desktop gốc (`.zl.zip`) và **Nhập (Import)** tệp xuất từ Zalo Desktop gốc (`.zl.zip` / `.zip`) vào `ZaloRust`, giữ nguyên lịch sử hội thoại, tin nhắn, thông tin media và cho phép người dùng tuỳ chọn có kèm tệp đa phương tiện hay không.

## 2. Đặc tả kỹ thuật định dạng Zalo Desktop gốc (`26.11.20`)
- **Container chính (`.zl.zip`)**: Luồng TAR (POSIX `ustar`) mã hóa AES-256-CBC với PKCS#7 padding:
  - `key = SHA-256(uid_utf8)` (32 bytes).
  - `iv = ("zie" + uid[0..13])` (16 bytes ASCII).
- **Container cũ / phụ (`.zip`)**:
  - `.zip` dạng V0 AES-256-CBC không IV cố định (OpenSSL `EVP_BytesToKey` MD5, salt rỗng, key = `SHA-256(uid_utf8)` hex/raw tương ứng).
  - Standard PKZIP (`PK\x03\x04`) fallback (đọc được các file `.zip` giải nén/nén lại bằng công cụ ngoài với `Stored` hoặc `Deflate`).
- **Cấu trúc đường dẫn bên trong archive**:
  - `<uid>/ZaloDownloads/database/<uid>_zmessage.zdb` (hoặc `.zb`): NDJSON mỗi dòng là 1 JSON tin nhắn (với `.zb` thì trường `message` còn có lớp XOR theo `uid`).
  - `<uid>/ZaloDownloads/database/<uid>_zconversation.zdb` (hoặc `.zb`): NDJSON mỗi dòng là 1 JSON hội thoại.
  - Media (tuỳ chọn): `<uid>/ZaloDownloads/picture/...`, `<uid>/ZaloDownloads/resource/<conv_id>/picture/...`, `<uid>/ZaloDownloads/resource/<conv_id>/Cache/...`, `<uid>/ZaloDownloads/file/...`, `<uid>/ZaloDownloads/video/...`.

## 3. Input / Output & Hợp đồng dữ liệu
- **Export (`ExportZaloPcZip`)**:
  - Input: `path: PathBuf`, `include_media: bool`, tài khoản đang đăng nhập (`uid`), `ZaloDb`, `MediaCache` (`cache_dir`).
  - Output: Tệp `.zl.zip` (mặc định đặt tên `backup_zalo_DD_MM_YYYY.zl.zip`), trả về tổng số hội thoại, tin nhắn và tệp media đã đóng gói.
- **Import (`ImportBackupAuto`)**:
  - Input: `path: PathBuf`, `password: Option<String>` (chỉ dùng cho `.zbak`), `expected_uid: Option<String>`, `ZaloDb`, `MediaCache`.
  - Output: `(imported_conversations, imported_messages, imported_media_files)`, tự nhận diện `.zbak`, `.json`, `.zl.zip` (TAR+AES-CBC), hoặc PKZIP `.zip`.
  - **Merge an toàn**: Chỉ bổ sung bản ghi mới (`INSERT OR IGNORE` / merge không ghi đè tin nhắn và hội thoại đã có).

## 4. Các trường hợp chính & Biên (Edge Cases)
1. **Mapping 2 chiều Zalo PC JSON ⇄ `ZaloDb`**:
   - Thread ID nhóm: Zalo PC dùng `g<id>` trong `toUid`/`userId`, chuẩn hóa sang `thread_id = <id>` và `thread_type = 1 (Group)`, cá nhân `thread_type = 0 (User)`.
   - Chiều gửi `is_self`: `fromUid == "0"` hoặc `fromUid == self_uid`.
   - `msgType` Zalo PC (`webchat`, `chat.photo`, `chat.file`, `chat.video.msg`, `chat.voice`, `chat.recommended`, `chat.sticker`, `chat.gif`, `chat.location`, `chat.ecard`, `chat.doodle`, hoặc chuỗi/mã nội bộ) ⇄ `DbMessage.msg_type` & `content_json` & `text`.
   - Khi Export ra `.zdb`: chuyển đổi `DbMessage` thành JSON object tương thích schema `parseMessages` của Zalo PC (`msgId`, `cliMsgId`, `fromUid`, `toUid`, `msgType`, `sendDttm`, `message` / `content`, `status`, `staredDttm`, `ttl`, `quote`...).
2. **Import/Export Media**:
   - Export khi bật **"Kèm tệp đa phương tiện"**: với tin nhắn có ảnh/file đã lưu trong `MediaCache` (`cache.cached_path(url)`), ghi file tương ứng vào `<uid>/ZaloDownloads/picture/<conv_folder>/z<msg_id>_<md5>.<ext>` (hoặc `.jxl`/`.jpg`/`.png`).
   - Import media từ archive: kiểm tra chặt chẽ đường dẫn (chống `..` / path traversal), chỉ đọc ảnh/video/file hợp lệ theo `msg_id` / `cli_msg_id` khớp với tin nhắn đã import và ghi vào `MediaCache` theo `url_cache_key(url)` để xem offline ngay lập tức.
3. **Sai `uid` / Sai định dạng / File hỏng**:
   - Nếu không giải mã ra TAR header hợp lệ (`ustar`) với `uid` đang đăng nhập, báo lỗi rõ ràng bằng tiếng Việt (`"Không thể giải mã tệp Zalo PC — hãy kiểm tra tệp có đúng tài khoản Zalo hiện tại hay không"`).
4. **Hiệu năng & Concurrency**:
   - Toàn bộ đọc/giải mã/mã hóa/nạp DB thực thi trên `tokio::task::spawn_blocking`, ghi file đầu ra theo cơ chế atomic (ghi `.tmp` rồi rename).

## 5. Quyết định Giao diện (UI — Hướng 1: Minimalist Segmented Switcher)
Tích hợp trực tiếp vào `draw_backup_export_modal` (`ModalKind::BackupExport`):
- Giữ nguyên bố cục 2 card (`Sao lưu & Khôi phục dữ liệu`, `480px`).
- Card **Xuất dữ liệu**: Thêm Segmented Switcher `ZaloRust (.zbak / .json)` | `Zalo PC (.zl.zip)`.
  - Chọn `ZaloRust`: giữ checkbox mật khẩu + nhập mật khẩu + nút `Xuất bản sao lưu...`.
  - Chọn `Zalo PC`: hiển thị mô tả tương thích app gốc + checkbox `Kèm tệp đa phương tiện (ảnh/file/video)` + nút `Xuất tệp Zalo PC (.zl.zip)...`.
- Card **Khôi phục / Nhập dữ liệu**: Hỗ trợ chung `.zbak`, `.json`, `.zl.zip`, `.zip`; tự nhận diện định dạng, chỉ yêu cầu mật khẩu khi chọn `.zbak`.

## 6. Ngoài phạm vi
- Đọc trực tiếp SQLite đang chạy được mã hóa runtime của Zalo Desktop gốc.
- Đồng bộ khóa phiên E2EE Signal của app gốc (tin nhắn E2EE đã giải mã trong `.zdb` vẫn import được nội dung).
