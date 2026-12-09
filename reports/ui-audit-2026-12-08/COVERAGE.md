# Danh mục và ma trận bao phủ — AloChat

Lập inventory trước khi bắt đầu chụp/điều hướng audit. Trạng thái cuối được cập nhật bằng bằng chứng. 68 mục là nhóm/biến thể, không phải 68 màn hình độc lập.

| ID | Phạm vi | Runtime | Source | Giới hạn |
|---|---|---|---|---|
| S01 | Đăng nhập QR / mật khẩu / OTP / khôi phục phiên | not_tested | partial_detailed | Phiên đang đăng nhập; không đăng xuất hoặc thêm phiên để ép luồng auth. Chỉ đọc source validation/countdown. |
| S02 | Shell / danh sách hội thoại / tìm kiếm / bộ lọc | observed_partial | structural | Shell/list/search, loaded và no-results; không mở hội thoại khác |
| S03 | Chat cá nhân / nhóm / OA / composer | observed_partial | partial_detailed | Chỉ chat Cloud; đã xem composer/search/picker, không gửi; chưa user/group/OA |
| S04 | Danh bạ: bạn bè / nhóm / yêu cầu / lời mời / OA | observed_partial | partial_detailed | Đã xem cả 5 mục; không mở chat, không chấp nhận/từ chối lời mời |
| S05 | Công việc: bộ lọc / danh sách / tạo / chi tiết | observed_partial | partial_detailed | Empty assigned-to-me; lỗi mở form; chưa có task mẫu để kiểm tra trạng thái đầy dữ liệu |
| S06 | Cloud workspace | observed_partial | partial_detailed | Có ảnh/văn bản và tab tệp trống; chưa upload/sửa/xóa |
| S07 | Drawer: hồ sơ / nhóm / media / riêng tư | observed_partial | partial_detailed | Chỉ drawer Cloud; chưa drawer cá nhân/nhóm, quyền quản trị |
| S08 | Menu tài khoản / công cụ / settings / theme | observed_partial | partial_detailed | Rail, Tools, profile và Settings; chưa toàn bộ menu con |
| S09 | Settings: General / Notifications / Appearance / Storage / Shortcuts / Privacy / QuickMessages / Account | observed_partial | partial_detailed | 8 tab đã xem; English 7/8 tab (Notifications chỉ VI); theme/scale chỉ kiểm tra đại diện ở Appearance |
| S10 | App lock / popout chat / toast / connection / sync banners | observed_partial | partial_detailed | Popout Cloud trắng trong capture; chưa khẳng định lỗi app vì có lỗi ScreenCaptureKit trong phiên |
| M01 | ProfileAndLogout | observed_partial | partial_detailed | Hồ sơ chính chủ; chỉ xem, không sửa/lưu/đăng xuất |
| M02 | AddFriend | observed_partial | partial_detailed | Form rỗng và nhập abc; không bấm tìm kiếm/kết bạn |
| M03 | CreateGroup | observed_partial | partial_detailed | Form rỗng; không chọn người và không tạo nhóm |
| M04 | AddGroupMembers | not_tested | layout_scan | Cần mở nhóm; ngoài phạm vi Cloud được cho phép. |
| M05 | RenameGroup | not_tested | layout_scan | Cần nhóm; ngoài phạm vi được cho phép. |
| M06 | ForwardMessage | not_tested | layout_scan | Cần chọn tin và luồng chuyển tiếp; không tạo/chuyển tin trong audit. |
| M07 | ForwardMessages | not_tested | layout_scan | Chưa chọn nhiều tin hay thực hiện luồng chuyển tiếp. |
| M08 | ImageLightbox | not_tested | layout_scan | Có ảnh Cloud nhưng chưa mở lightbox; không coi gallery là kiểm tra viewer. |
| M09 | Settings | observed_partial | partial_detailed | Alias của S09; không đếm như một màn hình độc lập |
| M10 | UserProfile | not_tested | layout_scan | Không mở hồ sơ người khác; chính chủ được xem qua M01/M11. |
| M11 | EditSelfProfile | observed_partial | partial_detailed | Form có dữ liệu hiện tại; không nhập/lưu |
| M12 | CreatePoll | not_tested | layout_scan | Cần ngữ cảnh bình chọn, thường là nhóm; chưa mở. |
| M13 | LabelManager | not_tested | layout_scan | Menu phân loại đã xem nhưng chưa mở đầy đủ manager. |
| M14 | GroupManagement | not_tested | layout_scan | Cần nhóm và quyền quản trị; ngoài phạm vi được cho phép. |
| M15 | JoinGroupByLink | not_tested | layout_scan | Chưa mở form tham gia nhóm; không thực hiện join. |
| M16 | CreateBoardItem | not_tested | layout_scan | Đã thử lối Tạo nhắc hẹn nhưng chưa có bằng chứng modal render; không đánh dấu pass. |
| M17 | EditTodo | not_tested | layout_scan | Chưa có task mẫu được chọn. |
| M18 | CreateTodoFromMessage | not_tested | layout_scan | Không chọn tin người khác để tạo task. |
| M19 | MediaGallery | observed_partial | layout_scan | Ảnh, tệp có dữ liệu, thoại rỗng; chưa mở viewer ảnh/video; Mở PDF chỉ xác nhận có tải xuống |
| M20 | HiddenPinSetup | not_tested | layout_scan | Chưa mở thiết lập PIN ẩn; không đổi thông tin bảo mật. |
| M21 | HiddenUnlockPrompt | not_tested | layout_scan | Chưa có chat ẩn/PIN test. |
| M22 | AliasEdit | not_tested | layout_scan | Không sửa bí danh người khác. |
| M23 | ReactionDetails | not_tested | layout_scan | Chưa mở chi tiết phản ứng. |
| M24 | StarredMessages | observed_partial | layout_scan | Empty state trong Cloud |
| M25 | ScreenshotCrop | not_tested | layout_scan | Không chụp toàn desktop hay tạo ảnh gửi. |
| M26 | VideoPlayer | not_tested | layout_scan | Chưa có video Cloud được mở; không kiểm thử playback/fullscreen thực tế. |
| M27 | DocumentPreview | not_tested | layout_scan | Thử Mở PDF tải tệp vào cache nhưng không có bằng chứng viewer nội bộ xuất hiện. |
| M28 | PollVoters | not_tested | layout_scan | Chưa có poll Cloud được chọn. |
| M29 | StickerStore | not_tested | layout_scan | Đã xem sticker picker; chưa mở store (hai surface khác nhau). |
| M30 | PendingImageEdit | not_tested | layout_scan | Không thêm ảnh nháp nên chưa có pending image editor. |
| M31 | AvatarHistory | observed_partial | layout_scan | Danh sách có dữ liệu; không đặt lại hoặc xóa avatar |
| M32 | ReportAbuse | not_tested | layout_scan | Không mở luồng báo xấu đối với người khác. |
| M33 | TodoDetail | not_tested | layout_scan | Chưa có task mẫu được chọn. |
| M34 | AutoReplyManager | not_tested | layout_scan | Chưa mở manager tự động trả lời. |
| M35 | LinkedDevices | observed_partial | layout_scan | Một thiết bị chính, không có phụ; không ngắt liên kết |
| M36 | BackupExport | not_tested | layout_scan | Chưa mở form backup/restore; không import/export dữ liệu tài khoản. |
| M37 | QrScanner | not_tested | layout_scan | Chưa mở scanner; không bật camera hoặc chấp nhận quyền OS mới. |
| M38 | IncomingCall | not_tested | layout_scan | Không gọi hoặc tạo cuộc gọi đến để kiểm thử. Trạng thái gọi xuất hiện do phiên sống không được coi là test. |
| M39 | Confirm | not_tested | layout_scan | Không gây hành động xóa/rời/chặn để mở confirmation. |
| M40 | CatalogManager | observed_partial | partial_detailed | Lỗi quyền API thật + empty state gây nhầm; không tạo/sửa sản phẩm |
| M41 | BroadcastComposer | observed_partial | partial_detailed | Chỉ xem form; không chọn người, không gửi |
| M42 | ScheduledMessages | observed_ax_only | layout_scan | AX được thấy trong transcript; capture 63 chưa có modal, nên chưa xác minh layout bằng ảnh |
| M43 | CalendarModal | observed_partial | layout_scan | Lịch tháng và agenda rỗng; chưa tạo/sửa/xóa sự kiện |
| M44 | WebcamCapture | not_tested | layout_scan | Không bật camera/micro hoặc chấp nhận quyền OS. |
| M45 | CustomStickerMaker | not_tested | layout_scan | Không tạo sticker hoặc tải ảnh mới. |
| M46 | AccountSwitcher | observed_partial | layout_scan | Tài khoản hiện tại; không đổi hoặc thêm tài khoản |
| M47 | ChangePassword | observed_ax_only | partial_detailed | AX được thấy trong transcript; ảnh 73 vẫn là Settings, chưa xác minh layout của form bằng ảnh; không nhập mật khẩu |
| M48 | AppLockSetup | observed_partial | layout_scan | Chỉ xem form rỗng; không tạo mật khẩu hoặc đổi bảo mật |
| M49 | TextFileEditor | observed_partial | layout_scan | Form rỗng và disabled Send; chưa nhập/lưu/gửi |
| M50 | BankTransfer | observed_partial | layout_scan | Không có thẻ đã lưu; không nhập dữ liệu ngân hàng hay giao dịch |
| M51 | MyDocuments | observed_partial | layout_scan | Danh sách loaded và loading trong AX; không mở nội dung nhạy cảm |
| M52 | MessageInfo | not_tested | layout_scan | Chưa chọn tin để mở thông tin. |
| M53 | OcrResult | not_tested | layout_scan | Không thực hiện OCR. |
| M54 | ExcelPastePrompt | not_tested | layout_scan | Không dán bảng tính để tạo nội dung gửi. |
| M55 | DownloadManager | observed_partial | layout_scan | Loaded/completed của PDF khi thử Mở trong Cloud; không xóa mục/lịch sử |
| M56 | MultiGroupMemberAction | not_tested | layout_scan | Cần nhóm/quyền quản trị; ngoài phạm vi được cho phép. |
| M57 | AppUpdateAvailable | not_tested | layout_scan | Có trạng thái phiên bản mới trong Settings nhưng chưa quan sát update modal; không cập nhật ứng dụng. |
| M58 | ZCloudManager | observed_partial | partial_detailed | Cả 4 tab; loaded/metadata thiếu/empty; không đồng bộ khóa, backup hay tải hàng loạt |

Xem [coverage.csv](coverage.csv) cho các cột kích thước/theme/ngôn ngữ/trạng thái. Mọi minimum/1024 còn not_tested; các theme ngoài Settings chưa được xác minh đầy đủ.
