# Runtime analysis findings

REA artifact inventory: 13,173 regular members extracted with provenance. 50 companion native files have declared-vs-observed digest contradictions; bytes remain observed-untrusted. ASAR SHA-256: ebf1e3e46ae6019b99faafcc63019b637cf067bb72325f3e0e46ef0a10f7aad1.

REA full main/preload analysis hit alias-state and heap limits. This is a coverage limit, not evidence that no IPC exists. A local Babel AST extractor recovered the largest literal Webpack factory table without execution: main 1,999 factories, shared bundle 3,289 factories. Each file's raw byte range, input hash, factory hash, generated hash and literal dependency IDs are in analysis/recovered/*/provenance.json. External dependencies and runtime reachability are unverified. REA then parsed six fixed recovered modules successfully (51,902 AST nodes, 273 findings); semantic graph remains partial.

Auth module fBUP statically contains QR generation request `/api/login/reqqr` with command 11133, login-state request `/api/login/getLoginInfo` with command 11134, AES-256-CBC calls through `$znode.crypto`, key derivation and response decoding. Fields include IMEI/client identifier, language, computer_name, logged_uids, self_g, qr_form and timestamps. No login request has been sent.

Configuration uses a runtime domain manager, rather than one fixed production hostname. Literal domains include staging/autotest environments, so blindly selecting a URL from string scanning is incorrect. Account sessions, device attestation, refresh/reconnect, message framing and E2EE remain to be implemented and tested. No keys or session credentials are included in this note.

Rust-Anything analyze classified Electron as a server and recommends debug-guard as a start unit. Those heuristics are not the migration design: auth-related pure functions were explicitly selected and approved. The original script's anti-debug policy is left as reference; no debugger unlock/bypass was implemented.

The selected oracle exports unchanged bodies from fBUP with names/TS annotations only. The original parent module is never run. Supported port boundary: JSON-compatible values plus Rust-Anything numeric/UTF16/undefined markers; arbitrary getters, prototypes, functions, symbols and cycles are outside this boundary.
