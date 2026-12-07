# Tiếp tục kiểm thử — 2026-12-04

## Điểm dừng hiện tại

`dist/ZingAlo.app` đang chạy với tài khoản thật từ profile mặc định `~/Library/Application Support/ZingAloRust/ZaloRust`. Người dùng đã đăng nhập bằng QR khi mở từ Finder. Profile `run-data` ban đầu chưa có phiên; không chuyển sang profile đó khi kiểm thử tiếp.

Người dùng đã giao quyết định kỹ thuật cho agent. Không hỏi lại về marker -0, kiến trúc hay kích thước port. Giữ mọi ca kiểm thử, không sửa expected để khớp Rust. Đã xử lý lỗi WebSocket 403 sau login: thêm Origin cho desktop API type 24; live A/B 403 → 101. Đã restart, người dùng cho phép Keychain, cửa sổ khôi phục tài khoản và không còn báo mất kết nối. Chưa gửi tin thử.

## Quy trình xác nhận bản đầu

1. Người dùng quét QR trong app; nếu hết hạn, chọn Làm mới mã QR. Ghi nhận chuyển sang danh sách hội thoại hay lỗi cụ thể, không ghi token/cookie vào báo cáo.
2. Nếu Keychain yêu cầu xác nhận, để người dùng xử lý. Kiểm tra lưu phiên thành công bằng trạng thái app; không xuất plaintext credentials.
3. Người dùng chọn cuộc trò chuyện thử và tự gửi/nhận một tin văn bản, hoặc chỉ định rõ người nhận/nội dung cho agent. Chưa có chỉ định gửi tin cho bất kỳ liên hệ nào.
4. Kiểm tra tin xuất hiện trên điện thoại và desktop, Unicode tiếng Việt/emoji và không bị trùng. Ghi kết quả thực tế, không suy từ test offline.
5. Đóng/mở cùng profile, kiểm tra khôi phục phiên và lịch sử. Thử ngắt/kết nối mạng có kiểm soát, xác nhận reconnect và không gửi trùng.
6. Nếu lỗi: dùng systematic-debugging, CodeGraph ở `vendor/zalo-rust`, truy vết REA với nguồn gốc rõ; thêm ca tái hiện trước khi sửa. Không lấy địa chỉ staging làm production.

## Nguồn và bằng chứng

- Own port: `auth-primitives/src/port.rs`; CLI/library: `app/`.
- Original oracle: `../reference/auth-primitives/`; hash/ranges tại provenance.json.
- Desktop: `../vendor/zalo-rust/`; giữ nguyên MIT attribution; sửa local được ghi trong quyết định và notices.
- Test/gate: `../analysis/auth-primitives-gate.jsonl`, `standalone-replay.json`, `integrated-protocol-tests.log`.
- REA: `../analysis/evidence/`, `recovered/`, `rea-auth-input/`.
- Package: `../scripts/package-macos.py`, `../analysis/package-macos.json`.
- Tool patch: `../analysis/rust-anything-wire-marker.patch`; generator được sửa rồi refresh, không sửa tay wrapper.

Đã làm: QR login thật, đọc vault và khôi phục phiên qua Keychain, sửa handshake 403; bằng chứng `../analysis/ws-origin-verification.json`. Source probe giữ tại `../analysis/ws-diagnostic.rs`, không đóng vào app. Sau sửa bộ protocol/store vẫn 290 đạt, 2 ignored; regression red/green và clippy được lưu riêng.

Chưa làm xong: text hai chiều, reconnect sau gián đoạn mạng, release build và kiểm thử GUI rộng. Gọi thoại/video macOS chưa được triển khai. Không xem các chức năng upstream có sẵn là đã chạy đúng trên dịch vụ thật. Không gửi tin cho liên hệ nếu chưa được người dùng chỉ định người nhận/nội dung.


## Tiến độ Sync2 mới nhất

Đã port native crypto/codec và actor đồng bộ, thêm nút luôn thấy phía trên danh sách. Nguồn `message_sync.rs`, `sync_crypto.rs`, `sync_codec.rs`, `api/sync.rs`. 12 test actor/import đạt; 295 test proto/store đạt, 2 ignored; codec 30 ca original, crypto 20 fixture +120 tamper. Clippy không có warning mới. Chưa gate Rust-Anything riêng Sync2.

Lần thử thật đã nhận và giải mã list269 hội thoại (223 cá nhân,46 nhóm), nhưng một ID không ánh xạ từng chặn cả đợt. Bản mới giữ raw archive trước normalization, tách các hội thoại không đối chiếu được và báo Partial, không tự báo Complete. Tin nhắn sender/quote/mention/card được chuẩn hóa, unknown sender không gán sang một người khác. Một profile SQLite snapshot trước thử tại analysis/baselines/pre-mobile-sync.

Phiên thật đã qua Keychain và điện thoại xác nhận. App chính PID98496 vẫn đang đồng bộ (kiểm tra comm trước khi thao tác). Đã lưu hơn50.000 tin, gồm tin từ2023; baseline29. Không bấm Đồng bộ lại hoặc restart khi active. CUA đã mở hội thoại có26.658 tin import, hiển thị lịch sử/trích dẫn/ngày tháng; một số sender chưa đối chiếu, không suy là đầy đủ.

Hai finding review cuối: thiếu participant IDs từng vẫn có thể Complete; thông báo Partial từng gây hiểu nhầm skipped message history đã được giữ. Đã sửa qua regression red/green: normalize_sync_message ghi unmapped_users, completed_progress báo Partial nếu còn conversation hoặc participant thiếu; nói rõ skipped conversations chưa đồng bộ.14 test actor/import đạt, build/clippy đạt (7 inherited warnings), focused reviewer không còn finding mới. Bản sửa được đóng gói/verify tại dist/staged/ZingAlo.app; app chính đang chạy bản trước sửa thông báo. Chờ terminal trước khi thay app chính; không ghi đè Mach-O đang chạy. Sau terminal ghi số lượng/tồn đọng và chuyển staged sang app chính khi đã đóng tiến trình.

User không cần xác nhận thêm quyết định kỹ thuật. Không gửi tin cho liên hệ. Không tự đọc/điều khiển SecurityAgent; chỉ user cho phép Keychain nếu bản staged yêu cầu.

Archive nằm trong kv_meta với key mobile_sync_archive_*. Base64 protobuf đã giải nén. Không in giá trị/ID; chỉ thống kê. Bảng chính messages/conversations. Profile root app chính `~/Library/Application Support/ZingAloRust/ZaloRust`; UID subfolder được app quản lý. Định dạng legacy transfer_msg snapshot chưa hỗ trợ.


### Cập nhật sau sửa GID envelope

Đợt cũ đã hủy thành công qua UI và quit (PID98496 đã hết), giữ >60.000 tin. Phát hiện api/gid/decrypt trả lớp chứa data map: original helper6b434f4b-2462.js trả inner.data, caller77636156-3103.js đọc t.data. api/sync.rs trước đó đọc nhầm lớp ngoài. Đã sửa parse_global_id_map qua test fail→pass; protocol/store296 đạt2ignored, build/clippy đạt; reviewer xác nhận chuỗi original. Đã package lại dist/ZingAlo.app và mở bằng CUA. User đã xác nhận yêu cầu chuyển lịch sử mới. Phiên mới đang tải:115tin ban đầu, SQLite đã62.184tin/309hội thoại (tăng từ173hội thoại), chứng minh map bổ sung có hiệu lực. Bản staged trước đó đã cũ, không dùng nó để ghi đè app chính. Tiếp tục theo dõi phiên mới đến terminal, kiểm tra thiếu sender giảm và UI; không bấm Đồng bộ lại khi active.


Checkpoint 09:47 giờ VN: phiên sửa GID còn active, UI22.214tin xử lý. SQLite62.398tin tổng,62.348history,309hội thoại tổng,53hội thoại đã có history,16.219historycònuidrỗng (giảm từ25.462). Có lịch sử từ2021-10-04 UTC. CUA đã kiểm tra lại cùng chat: sau chờ asyncload, tên+ảnh+role người gửi đúng, không còn placeholder trên vùng đang xem. Dữ liệu không mất; countUI là đợt mới reset0, DBgiữold>60k. Chưa terminal. Script đọc số thống kê an toàn: python3 analysis/check-sync-counts.py (cần sandbox escalation để đọc profile). CUA chỉ đọc filteredstatus, không gửi tin. dist/staged cũ đã xóa; app chính đang đúngbuildGIDmới.


Checkpoint09:58VN: tiến trình hiện22079 (kiểm tra comm trước thao tác). CUA đôi lúctimeoutresetkernel; gọi cua.getApp bundleID để lấybinding lại, không mởshellthêmapp. Có gián đoạnWSthật ở32.214tin; UIbáoMấtkếtnối, đãclickKếtnốilại,30sgiữaphépđọcqua clocksleep. UIhếtbanner vàcount34.214, chứng minhphiênnàytựtiếptụckhiphụchồitrướctimeout, chưaphảithửreconnecttoàndiện. SQLite09:55 có62.402tin/309conv,62.348history/53convvớihistory,8.267uidrỗng. Chưa terminal. Không cancel/restart nếu còn active. User đang dùng app; tránh đổi chat khi không cần.

CodeGraph vendor index đã sync lại bằng codegraph sync (17 changed files, thêm8), nên các symbol mới completed_progress/parse_global_id_map đã query được. Trước đó DBindexDec3 không có fileSync2; hiện đã cập nhật.


## Checkpoint quan trọng 10:09 giờ VN

Phiên hiện tại chưa được xác nhận kết thúc. App chính PID22079 đang chạy; KHÔNG ghi đè file Mach-O đang chạy. Latest SQLite03:08UTC:62.446messages tổng,62.391history,309conversations tổng,62conversationscóhistory,6.458historyuidrỗng (đã giảm từ25.462); earliest2021-10-04UTC;129archiveframes. Counts/archive đứng từ03:02UTC. NetworkHTTPS200 và app4TCPconnections; không suy ra actor còn active chỉ từ đó.

CUA liên tục timeout/reset. Sau đó công cụ CUA không còn được cung cấp trong toolset của agent; không dùng AppleScript/Accessibility/osascript hay capture_screen_context để né giới hạn. Đã hỏi async user: dòng trạng thái Đồng bộ hiện ghi gì và số tin hiển thị. CHỜ trả lời để biết terminal error/active. User chưa trả lời ở checkpoint này. Không bấm sync mới hay kill app khi chưa biết trạng thái.

Trong lúc chờ đã bổ sung durable status để lần sau không phụ thuộc CUA: SyncPhase/SyncProgress Serialize, Transfer.report ghi kv_meta.mobile_sync_progress gồm phase/counts/detail/timestamp rồi notify UI; Complete và Cancel/Fail cùng dùng đường này. Test cancellation đọc lại terminal status đã fail trước sửa, nay14message_sync tests pass. Build thành công, bản này ký/verify tại dist/staged/ZingAlo.app, CHƯA MỞ và CHƯA thay appchính. Vì vậy code source/targetbinary mới hơn appchính đang chạy (appchính vẫn có GIDfix và Partialfix, chỉ thiếu durable status). Nếu cần thay bản sau terminal/đóngapp, có thể package-macos.py debug bình thường rồi mở đúngbundlebằngCUA nếu công cụ đã trở lại.

Bằng chứng: message-sync-persistent-status-{red,green}.log, message-sync-observable-build.log, message-sync-observable-clippy.log. Không gửi tin cho liên hệ. Toàn bộ tiến độ và limitations tại message-sync-verification.json, stats script check-sync-counts.py.


### Tiếp tục sau khi user yêu cầu thực hiện

CUA đã đọc được trạng thái: phiên cũ Failed với “Không gửi được yêu cầu đồng bộ”, kèm mất kết nối. Tìm ra root cause trong replace_session_client_and_restart_ws: thayclient/ws chỉ rebindE2EE+ZCloud, actorSync2giữclonecũ. Đã sửa shared SyncTransport qua watch; suspend trước stop/disconnected/closed, wait_ready có timeout180s, rebind đúngaccount, networkcalls lấy snapshot mới; runtime mobile_sync_state dùng std::sync::Mutex vì không giữ guard quaawait. Reviewer finding “reconnect gap” đã tái hiện và sửa bằng wait_ready. Thêm fixủy: cleanupACK5s chạy riêng nên cancel không trì hoãn terminalstatus. Full255desktoptestsđạt (test-threads4),15Sync2tests; Clippy7upstreamwarnings. Build đang chạy (Cargo PID79935/rustc80219 lúc10:48VN), log message-sync-rebind-build.log, tools.exec session38197. Appchính vẫn là bản trước các fixnày, còn profile hiện62.391history/309conv/6458unknownsender; chưa động đến appchính trong turnnày. Cần đợibuilddone, quit app quaCUA khi xác nhậnfailed, package bản mới, mở bằngCUA và bấmSync kiểm chứng, có thể cần userphoneconfirm. Không gửi tin cho liên hệ.


## Live disconnect investigation — 2026-12-04, 11:20VN

User said new app still disconnected and Sync disabled. Runningmain thenPID85755, stopped for isolated probes. Standardprobe35sconnected+cipher+queues stable. Added local example ws_connection_probe.rs in vendor/zalo-rust/crates/zalo-app/examples, only states/commands no credentials. Modes --queues and --e2ee on COPYSQLite also held connection. Main logs in actual profile logs/zalo-rust.log (main always writes there, stdoutempty). Read log via filtered/sanitized Python, not raw! Main app logged TLSunexpectedEOF within~0.1s after cmd545 every reconnect. Added safe debug metadata cmd/subcmd at send branch in zalo-proto/ws.rs.

Root mismatch: E2eeService.handle_control_sessions ACKentries had msgId/cmd/uidFrom/deviceId. Original47707751-986.js:3558,3686,4009,6645,6946,7408 uses gid/cmd/subCmd:0/sid/deviceId. Corrected helper control_session_ack in e2ee_service.rs with regressionred ws-control-ack-red.log. Two mockservers updated only field used to extract ackIDs; no expected processing behavior removed. Full256desktoptests passed ws-control-ack-full-tests.log. Main currentlyPID7866 running buildBEFOREACKfix with debugmetadata; still loopsdisconnected. Must verifycomm beforestop then package/buildnew andopen. Do NOT claim liveEOF fixed yet.

Review lastfinding: do not mark mobile transport ready as soon as WsHandleinstalled. stage_transport now sets pair readyfalse; only runtime existing WsEvent::Connected calls rebindreadytrue. Testhandshakegapfailed ws-handshake-ready-red.log; greenrunning execsession74753. Subsequent build needed (not startedyet). Fullapp256tests alreadypassedbeforethis readinessrefinement; run targeted15Sync2tests thenbuild/clippy. User shouldn't be asked to keep clicking Sync until WSstable.

Existingphonehistory profile62388rows afterstartupTTLcleanup, backups pre-reconnect-fix retained. App's cleanup_ghost_conversations removes empty namelessconversations onstartup, so200vs309convs doesn't mean loss of downloaded messages. SQLite closed readonly may need immutable=1 because WAL/SHM creation outsideworkspace fails; only use immutablewhenappclosed.


## ACKfix deployed and live success —11:23VN

Build+packageACKfixdone, app PID14039 current (verifycommbeforeanysignal), launched04:22:06UTC;userallowedKeychain+clickedSync. SAFELOG mainprofile log confirms04:22:43Connected/QueueCommands/cmd545 at43.572, noEOFthen cmd590accepted. Durablekvstatus04:23:05 Downloading115messages/270conversations. SQLite62.452total,310convtotal,62.388history,6.458missinguid,139archiveframes. Transfer active: DO NOT restart/packageoverapp. Continue monitor python3 analysis/check-sync-counts.py elevated. CUA unavailableagain; durablestatusnowworksso no userdisplayrequired. User has confirmedphonewhenasked; do not prompt againunlessnewphoneactionrequired. Full256desktoptestspass beforelastreadinessrefinement; targeted15Sync2testspassafter;Clippynonewwarnings. ACKregressionredprovesoldfieldswrong; originalreferences inresearchsync-runtime. LiveWSfixsupportedby sameguilogbeforeACKfixEOFimmediatevsafterACKfixstableimport. Need monitoruntilterminalthenfinalcounts+updateJSON/docs.


### Active monitoring checkpoint11:32VN

PID14039 bản cuối đang live sync. At04:31:56UTC phaseDownloading16.214processed/270mappedconversations;62.391uniquehistory/310convtotal,6.458oldrowsuidempty. Connection1connected/0disconnects/0errorssince04:22:43. Baseline alreadyhad~62khistory, so currentroundfirst16kareupserts not newrows. Do not conclude stuck because unique countflat. Authenticatedarchiveframes164growing. Native actor waitsphonebatches2000each~60s, persistphaseandcountsafterbatchstart. Monitor functions.exec cellg33:620 (12iterations45seach) still running, functions.wait to getnext; willstopterminalphaseorafter12cycles. Need continue if active aftercellends. Logsnormalwarning7upstreamonly;256fulltests beforehandshakereadiness tweak+15focusedtestsafter; ACKschemafixliveconfirmed stableWSandSync2. No more useractioncurrentlyneeded; originalphoneconfirmationstillworks.


Checkpoint11:40VN: bản hiện tạiPID14039 vẫnDownload30.214processed/270conv. Connection1/0disconnects/0errorssince04:22:43UTC. Currentmonitorexecg33:627 runs20iterations45s each, emitscompactphase/counts; waititthencontinueifstillactive. Usernoactionneeded. CurrentSQLiteuniquehistory62.391,missinguid6.458(oldnotreachedyet); countsflatwhileupsertingknownfirst~60k. Fullsyncnotterminalyet. No newcodechanges/buildpending. Avoidadditionalpackage/restartwhilesyncactive.


## User asked why sync much slower than Electron —11:53VN

Measured live stack sample(sync-performance-sample.txt)1909/2049Sync2samplesinFTSsync. DELETE WHERE rowid=? OR msg_key=? scansallFTSbecausemsg_keyUNINDEXED. Fixed to rowidonly, provenallinserts/backfill usemessages.id andduplicatemergesremoveoldFTS. Reviewer nofindings. Added SQLiteprogress_handler devonlyhookregression20kdocs old280kVMinstructions→fixed<2k, countandsearchtermschecked.297protocol/storetestspass2ignored,clippy7inheritedwarnings,builddone.

Prechange live46895messages processed~1550s≈30.17/s. Synthetic500updates20kdocs1.2115s→.0027s (notwholeappspeedup). Backupanalysis/baselines/pre-fts-fix/profile.db retained,oldactorstoppedPID14039,updatedappPID41849launched04:49:16UTC. UserallowedKeychainandclickedSync. Therewereseveralmultiplequickrequests, one transientdisconnect04:50:28cmd590→Failed6779processed,restored04:50:30;userapparentlystartednewround04:50:41andnowrunning. NOclaimreconnectbugallfixed: failedrequestnotreplayedautomatically. Currentround20.214processed04:52:56UTC;62.459uniquehistory,70convwithhistory,6206missingsender. Live6kadditionalin66.12s≈90.75/s~3x old segment. Measuredcomparisonanalysis/sync-fts-live-comparison.json; seriesjsonl.

Continuecurrentroundto terminal; DO NOTrestart/rebuildcurrentapp. PID41849verifycomm. Durablephase worksreadscript. No ongoingmonitorcellnow (g33:653finished). Usernoactionneeded. Needfinalcounts+truthfullimitations. Desiredscope270mappedconv. Appnowfastenough(~2000batch/13-20s)wouldfinishreasonabletime; uniquehistoryflatuntilpastolddata. CUAintermittent/unavailable,donotneedUItofollowphase.


## Checkpoint12:27VN — no monitorcellactive

CurrentappPID41849pre-recoverycodephaseFailedat50.796processed270conv05:19:34UTC;62.462uniquehistory,71historyconv,5982oldsenderempty. Socketreset8msaftercmd590nextgroup, reconnectafter2s. Useraskedwhyslow; respondedevidenceFTSfullscan+synth+live~3xsegmentspeedup. Boundeddelayedtransportrecoveryadded: onlycmd590transporterrorsretry2x,newsession+ephemeral+monotonicussidx,awaitnewConnectedrevisionforWSerror; API/crypto/importerrorsnotretried. Originalre-preparesundeliveredscopeprovenreferencesCdmT8549ff/8868.16Sync2testsand257fulldesktoptestspass;clippy7upstreamwarnings. Reviewer noactionablefindings;optionalwrapperendtoendtestnotwritten. Nativebuildinprogress tools.execsession54185,analysis/sync-request-retry-build.log. NeedwaitbuildthenstopPID41849ONLYafterverifycomm(phasealreadyFailed),package/opennewbuildanduserallowKeychain+clicksynconceifCUAunavailable. Keepdatasetbackups. CurrentCLIstatsdurablegood. Nootherbackgroundagentwork. DoNOTclaimwholesyncdone.


Checkpoint12:29VN: new buildrunningPID74486,mainappcontainsFTSfix+ACKfix+requestrecovery. UserallowedKeychainclickedSync. At6779processedtwoWSresetslive05:28:01and14, automatedretrywaitedConnected05:28:18thennewcmd59005:28:19, count10214after, nofullreset. Live recovery therefore verified. OriginalreleaseenumSCpg53437067-1535confirmscancel0/success1/error2/outdated3correct. Monitoringexecg33:686 nowrunning24iterations30s,waitit. Continueuntilterminal. Do notchangeappagainwhileactive.


Checkpoint12:40VN: UseraskedE2EEchatVợ❤️empty. Checkedexactusers.alias match1 local0historyat05:38UTC; doNOTdiagnosecryptoerrorfromemptystate. At05:40userreportedhistoryvisible. SafeSQLitecountconfirmed18,000historyrows,0opaquechat.e2ee/group.e2eeplaceholder. Wholetransfer170,045processed/270mappedconv,170,041uniquehistory/257convwithhistory,unknownsender0. Cellg33:686stillrunninguntil24checksorstop; continueuntilterminal. LiveE2EEnewsendstillunverified; thisisphonehistoryrestore.


## User still reports slow — second measured bottleneck fixed LIVE

05:48 sample currentPID74486 CPU100%:1388/1404importsamples inexecute_message_upsert_with_tag initialmsgIdlookup. EXPLAIN showedSQLitechoosingidx_messages_thread_type scanningallrowsinlargeconversation; existingpartialmsgIdindexnoteligiblequerywithoutmsg_id!=''. Added nonpartialcoveringindexidx_messages_dedupe_lookup ONmessages(thread_id,thread_type,msg_id,cli_msg_id). Regression20kdocsmissinglookupold100kVMinstructions,fix<2k; existinghitcorrect.298proto/storetests pass2ignored. SourceDDLupdated. Liveconsistentbackupanalysis/baselines/pre-dedupe-index/profile.db thenCREATEINDEXcompleted0.418s WITHOUTRESTART ormessagemutation, EXPLAINnowcovering3equalities. NativeappcurrentMachOdoesNOTcontainDDLyetbutliveDBindexexistsandpreparedstatementswillrecompile. Do notpackage/restartjustforthis.

At05:52:31UTC currentphaseDownloading208619processed,208602uniquehistory,260convwithhistory/270mapped,unknownsender0. Latestcmd59005:50:50lastgroup(no morethan10queries)acceptedbutnodatahascome;CPU0sinceindexso currentlywaitingphone notimportslow. Durabletimer180smeansmayfailat05:53:50ifphone silent. Needcheckterminal; do notassumeFullComplete. Cellg33:710finished,noneactive; previousg33:694terminated. Existinglong-monitor ended. WehaveuserconfirmedE2EEwifehistoryvisible;count18000checkedearlier. Continuewatchlastgroup, possiblyneedphoneopen/wakeup for lastgroup. No requestsendmessages.


## FINAL CHECKPOINT —Completed phone history sync

At05:55:26.514UTC(12:55VN), durablephaseComplete,209515processed/270conversations. FinalSQLite05:56:22:209501uniquehistory/270conversationswithhistory/0missingsender;runtimecountschangeandshouldnotbeconfusedwithprocessedcounter. InspecteduserE2EEwifeconversation56481history/0opaqueplaceholders, userconfirmedrendered. CurrentnativeappPID74486stillopen, nofurtheruseractionneeded. LastWSreset05:28recovered; noresetssince.

SecondSQLbottleneckfixedLIVEviaidx_messages_dedupe_lookup(thread_id,thread_type,msg_id,cli_msg_id), afteronlinebackup pre-dedupe-index. Indexcreation0.418s,EXPLAINnowcoveringlookup. SourceDDLupdated/tested298proto/storepass2ignored;257appfulltestspassbeforethisindexDDL,allcurrentstoretestsplusregressionspass. CurrentbinarywasbuiltbeforenewindexDDL; liveDBhasindexpersistently, futurebuildincludesit. Do notoverwriteMachOcurrentlyrunningjusttorepackage; norestartneeded. Existingbackupsrawarchivepreserved.

Allcurrentmonitorcellsendedorwereterminated;functions.execnoneactiveaftercheckpoint. Codegraphsyncsession86509mayalreadydone; canpollifneeded. FinalreportshouldemphasizemeasuredSQLrootcausesandcompletedhistory, notclaimfullapp/E2EEnewmessagecoverage. EvidenceJSONanalysis/message-sync-verification.json,latestcountssafe,performance samples/benchmarks/DDLmigrationJSON. No credentials/messagescontentinreports.
