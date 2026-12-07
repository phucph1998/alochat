# Native Sync2 orchestration — 2026-12-04

Sources: recovered startup factory 3OF5 (`analysis/recovered/startup/334f4635-11.js`:25768 for ID conversion, :87768 for event acts) and worker CdmT (`analysis/recovered/worker/43646d54-10.js`:8350 for request, :8402 for indexed batches, :11565 for framing). Extraction provenance is retained with each factory directory.

Request cmd590 wraps `data`; includes syncId, syncType=0, ik/ek public keys, toDevice=0, tempKey empty for manual request, deviceName, req.type conversation/message, priority=1, queries(partition,from,to,limit), batchSize=2000, ver=1, ussidx. Global IDs require profile/group maps; missing one-to-one IDs use encrypted GET /api/gid/decrypt with globalUids serialized as a JSON string. Raw global IDs must never be treated as desktop IDs.

Actual transfer on account reached phone confirmation and authenticated metadata decoding. Received conversation list: 269 rows (223 one-to-one,46 group), global IDs 32 characters, no direct local-ID matches. First implementation correctly blocked unresolved mapping but blocked all history; follow-up separates known and unresolved IDs, retains authenticated raw source in local SQLite, and reports Partial instead of Complete if any unresolved items remain.

Phone status3 means WaitingConfirm, not completion. BatchTracker requires each index from zero through isLast, marked only after persistence. Cancellation disables the active transfer and cancels on logout/account switch. No session secret is sent as a public key. No Node/WASM runtime in production.

Boundaries: legacy transfer_msg snapshots unsupported; max64MiB per compressed/decompressed batch, max256 pending out-of-order descriptors, max10000 batches/session. No arbitrary fallback ID mapping. SQLite raw archives remain local beside normal local history, no secrets in diagnostic logs.

### Unresolved IDs and truthful partial outcomes (2026-12-04)

The original `NoiseIdConverter` delegates one-to-one IDs to `getUserIdsFromGlobalIdsAsync` and groups to `getGroupIdsFromGlobalIdsAsync` (startup factory `334f4635-11.js:25768`). User lookup uses a cache/DB plus `/api/gid/decrypt` (`77636156-3103.js:66`); group lookup only walks the group cache (`476d3179-983.js:886`), with no reverse endpoint in that function. The native implementation uses account/friends/group info plus the user endpoint. Remaining historical entities cannot safely be guessed.

Mapped conversations proceed. Unmapped conversations are omitted from message queries, so only their conversation-list metadata has been archived. Downloaded authenticated message frames are preserved before normalization. Missing participant, quote, mention or contact-card IDs are explicitly counted and make the terminal result Partial as well. Two reporting regressions failed before the fixes and now pass; final focused review found no further actionable issue.

### Correct nested GID response envelope

Live first-pass attribution exposed missing sender IDs. Original `77636156-3103.js:66-81` calls `getUidFromGlobalNoiseId(...).then(l.a)` and then reads `t.data`. `l.a` is factory `6b434f4b-2462.js`: after decrypting the outer response it resolves **inner.data**. Therefore the REST payload returned by native `get_encrypted_value` still has a nested `data` member containing the global→desktop map. Reading its outer object silently returns no usable mappings (and can mistake scalar metadata for IDs). `api/sync.rs::parse_global_id_map` now reads exactly this nested map. A synthetic nested envelope failed before the fix and passes afterward. The ongoing first transfer was cancelled and the app closed at >60,000 saved messages to deploy the corrected build; existing messages remain in SQLite.

### Reconnect transport replacement (2026-12-04)

Live observation found a terminal “Không gửi được yêu cầu đồng bộ” after reconnection. `replace_session_client_and_restart_ws` stops the old `WsHandle` and installs a new client/socket pair. Existing E2EE and ZCloud services were rebound, but the mobile-history actor retained its original clone. In-flight mobile batches could still arrive through runtime forwarding, while the next cmd590 was sent through the stopped handle.

Sync now reads its client/socket from an account-scoped shared transport. It is suspended before a reconnect stops the old socket and on Disconnected/Closed events. Requests and HTTP operations await a ready replacement, with a bounded wait and the actor's existing cancellation select. Foreign-account rebinding cancels the actor instead of crossing account boundaries. A failed restart keeps transport suspended; it does not mark the old socket ready. Terminal sync progress is saved separately to account-scoped kv_meta for reliable diagnosis.

Regressions failed with the retained old credentials/socket and with immediate return inside the reconnect gap; both pass with the replacement/readiness implementation. This is not an automatic replay of ambiguously acknowledged network commands, and an expired mobile transfer can still require a new phone confirmation.

The full 255-test desktop suite exposed a deterministic cancellation delay: terminal state was held behind the optional server cleanup ACK. A focused test now starts the transfer before cancellation and keeps the mock socket listener alive without a server response; it failed at the two-second deadline. Cleanup is now a separate bounded task holding only the socket and public sync ID. The import future is dropped and the terminal local state is emitted immediately; full desktop suite passes 255/255 with four test threads.

### Subsequent live disconnect: E2EE control ACK schema

After deploying the transport fix, GUI startup still disconnected after authentication. Isolated Rust probes held the socket through authentication, standard queue requests and E2EE initialization. Main-app command metadata showed cmd545 immediately preceding repeated server EOF/TLS close_notify errors. Original factory47707751-986.js:3558,3686,4009,6645,6946,7408 constructs entries with gid,cmd,subCmd:0,sid,deviceId. The upstream Rust service instead emitted msgId,cmd,uidFrom,deviceId. The wrapper shape in66646e39-2247.js:98 is data:{queueName:"",info:[...]}, already matched. A synthetic regression for the original entry schema is being run before correcting the fields. No message content or credentials are logged by the command metadata diagnostic.

Live confirmation after deploying ACK fix: GUI at04:22:43UTC authenticated, emitted545, retained connection and accepted590 at04:22:52UTC. By04:24:17UTC durableSync2stateprocessed2,115messages/270conversations,1connection/0disconnects/0WSerrors. Source build includes cancellation and readiness fixes; binary is signed local debug. Live evidence ws-control-ack-live-status.json, ws-control-ack-live-events.log and message-sync-live-counts.json. Whole-transfer completion still pending.

### Measured import performance bottleneck

User reported Electron client much faster. Sampling live sync PID14039 for5seconds found1909/2049 samples of the sync thread inside sync_message_fts_entry_tx. DELETE FROM messages_fts WHERE rowid=? OR msg_key=? forces a scan because msg_key is UNINDEXED. Each message upsert repeated that scan, so replay of existing history worsened with history size. All production FTS inserts/backfills use messages.id as rowid; duplicate merges explicitly remove discarded-row FTS entries.

Changed deletion to rowid only, retaining insertion/update/search semantics. Regression with20,000 syntheticFTSdocs counts SQLite VM work: old one-rowupdate280,000instructions, fixedunder2,000; asserts unchangedcount, replacement term indexed, oldtermremoved. Hooks are dev-only.297protocol/storetests passed,2ignored; focused review found no invariant issue. Live database check showed0rowid/thread identity violations. Python microbenchmark500updates20kdocs1.2115s→0.0027s, not whole-appspeedclaim. Native optimized build deployedPID41849at04:49:16UTC, awaiting Keychain/clickSync for measurement. Backup pre-fts-fix retained; slow run had46,895processed before switch.

### Failure at next-session request after performance fix

Live last run reached50,796processed; a cmd590 at05:19:34UTC was followed by a transport reset and Connected2seconds later. Actor previously failed the entire run immediately. Original builder/session-manager supports re-preparing undelivered scopes (CdmT:8549-8591,8868). Added bounded two-retry recovery at initial read-history request boundary only: retain completed groups, use a fresh syncId/keypair for the failed group, monotonic request index, and wait a newer authenticated transport revision after socket failure. API refusal, corrupt crypto, import errors and batch failures are not reclassified as transport errors. Outer account-scoped cancellation still cancels waiting. Regressionbudget/epochfailedbeforefix;257desktoptests passedafter. Live validation pending.

### Second performance bottleneck, corrected without restart

AfterFTSfix, newlive5secondsamplePID74486CPU100% found1388/1404importsamples ininitialdedupequerySELECTcli_msg_id WHEREthread_id/thread_type/msg_id. SQLitechoseidx_messages_thread_type, scanningeveryexistingrowinthatconversation. Partialindexidx_messages_msg_id_partialwasnoteligiblebecausequerydoesnotexplicitlystatemsg_id!=''. Addedfullcoveringindexidx_messages_dedupe_lookup(thread_id,thread_type,msg_id,cli_msg_id). Regression20krowconversationold100kVMopspermiss,now<2kwithcorrecthits.298proto/storetests pass2ignored.

Savedonlinebackupandcreatedsameindexlivein0.418seconds, nomessagecontentmutation,norestart. EXPLAIN changedtothree-equalitycoveringlookup. Followingsegmentcount57,716→86,444between05:54:08and05:54:32(~28,728/24s)indicateslargerspeedup;scope/contentmixdiffersso notwholetransferbenchmark. Bythenall270mappedconversationseachhadhistory;209,497uniquehistoryrows,0missingsender. Awaitterminalphasebeforeclaimingfullsuccess.
