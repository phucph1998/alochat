# Spec: macOS Voice Call & Video Call (`ZaloCall` Sidecar Bridge)

## 1. Objectives
Enable 1-1 and group Voice Call & Video Call on macOS in `ZingAloRust` by bridging `VoipBridge` to the native `ZaloCall` helper binary (`/Applications/Zalo.app/Contents/ZaloHelper.app/Contents/MacOS/ZaloCall`) over Unix domain sockets (`AF_UNIX`), matching Zalo Desktop's macOS IPC protocol.

## 2. Protocol & Architecture
- **Discovery (`discover_zalo_call_exe`)**:
  - On macOS (`#[cfg(target_os = "macos")]`), check in order:
    1. `ZALO_CALL_EXE` environment variable (if set and file exists)
    2. `/Applications/Zalo.app/Contents/ZaloHelper.app/Contents/MacOS/ZaloCall`
    3. `$HOME/Applications/Zalo.app/Contents/ZaloHelper.app/Contents/MacOS/ZaloCall`
    4. `<current_exe>/../ZaloHelper.app/Contents/MacOS/ZaloCall` and `<current_exe>/../Resources/ZaloHelper.app/Contents/MacOS/ZaloCall`
- **Transport (`unix_impl::spawn_unix_bridge`)**:
  - Bind two `AF_UNIX` stream listeners:
    - `/tmp/zingalo_call_recv_<pid>_<seq>.sock`
    - `/tmp/zingalo_call_send_<pid>_<seq>.sock`
  - Spawn `ZaloCall <recv_sock> <send_sock>` with working directory set to its parent folder.
  - **Recv stream (`ZaloCall -> Host`)**: Read bytes, split on `$` via `split_zcall_ipc_stream`, decrypt via `decode_zcall_ipc_frame`, parse via `parse_incoming_ipc_event`. On `NativeReady`, queue `build_init_payload(&cfg)` and flush pending pre-ready frames.
  - **Send stream (`Host -> ZaloCall`)**: Encrypt via `encode_zcall_ipc_frame` (strip trailing `$`), chunk via `build_unix_send_chunks(hex_payload, msg_id)`:
    - `<= 4000` chars: `["<hex>$"]`
    - `> 4000` chars: `["<chunk>#<msg_id>#<total>#<idx>#$"]`
    - After writing each chunk on `send_stream`, read the `ack` response from `ZaloCall` before writing the next chunk (mirroring `main.js`'s `W(e)` / `e.on("data")` flow control).
  - Clean up socket files and child process on `shutdown()` / `Drop`.
- **Metadata & Permissions**:
  - `collect_os_info()` reports `"platform": "darwin"` on macOS.
  - `default_voip_dump_dir()` falls back to `paths::app_data_dir()/voip_dumps` on macOS.
  - Add `NSCameraUsageDescription` to `scripts/package-macos.py` and `vendor/zalo-rust/packaging/macos/Info.plist`.

## 3. Affected Files
- `vendor/zalo-rust/crates/zalo-app/src/voip_bridge.rs`
- `vendor/zalo-rust/packaging/macos/Info.plist`
- `scripts/package-macos.py`

## 4. Acceptance & TDD Criteria
- Unit tests verify:
  - `build_unix_send_chunks` for short (`<= 4000`) and multi-chunk (`> 4000`) payloads.
  - `collect_os_info()` returns `"darwin"` on macOS.
  - `discover_zalo_call_exe_from_candidates` finds `ZaloCall` when present and skips missing paths.
  - Unix socket bridge roundtrip with a local `UnixListener`/`UnixStream` pair (receiving `NativeReady`, sending `init` + `ack`, receiving `CallStateChanged`, shutting down cleanly).
- `cargo test --locked` and `cargo clippy --locked` pass with zero errors.
- `cargo build --locked --release` and `python3 scripts/package-macos.py --mode release` succeed, producing `dist/ZingAlo.app`.
