# Sync-v2 crypto research (2026-12-04)

Status: native pure Rust decryption implemented in `vendor/zalo-rust/crates/zalo-proto/src/sync_crypto.rs`. No account material used.

Primary sources: original `pc-dist/libs/libzproto_wasm_bg.5ea0fb2c9af4a45bc7882b71307b6f83.wasm`; isolated glue `analysis/recovered/worker/566f7837-21.js`; caller `analysis/recovered/worker/43646d54-10.js:6880`. `analysis/sync-crypto-oracle.mjs` evaluates isolated glue and produces `analysis/sync-crypto-fixture.json` using generated synthetic keys. `analysis/sync-crypto-trace.mjs` instruments only this synthetic execution, retaining original algorithms while logging intermediate test data to `analysis/sync-crypto-trace.json`.

WABT npm 1.0.39 produces `analysis/sync-crypto.wat`; REA does not admit this WABT release, so REA inspection remains unavailable rather than claimed complete. WASM decompiler hit an out-of-bounds failure; WAT decoding and synthetic execution succeeded.

## Formats and algorithms

- Keys use Signal Curve25519 wire keys: private 32 bytes, public 33 bytes prefixed `05`. Existing `signal::{generate_random_key_pair,x25519_dh,xeddsa_verify}` can be reused.
- Metadata protobuf fields: `1 session_id:bytes32`, `2 ssk:bytes`, `3 signature:bytes64`, `4 identity_key:bytes33`, `5 encrypted_data:bytes`, `6 version:uint32`, `7 session_aad:uint64`.
- Session record protobuf fields: `1 session_id:bytes32`, `2 session_key:bytes32`, `3 session_aad:uint64`.
- RNG: ChaCha20Rng seeded using rand 0.8 `SeedableRng::seed_from_u64(session_aad)`. The first `next_u64().to_le_bytes()` is part of trusted-wrap HKDF info; the second is used as metadata AEAD AAD. Confirmed byte for byte against original synthetic trace.
- SSK: `salt32 || version1 || sender_ephemeral_pub_raw32 || nonce12 || ciphertext32 || Poly1305_tag16` (125 bytes for a 32-byte wrapped seed).
- Trusted 3DH: SHA256 of `DH(receiver_EK_private,sender_IK_public) || DH(receiver_IK_private,sender_IK_public) || DH(receiver_EK_private,sender_ephemeral_public)`; confirmed against original intermediate 32-byte IKM.
- Trusted-wrap key: HKDF-SHA256 with all-zero salt32, 3DH hash as IKM, info `01 || sender_IK_raw32 || receiver_IK_raw32 || receiver_EK_raw32 || sender_ephemeral_raw32 || rng_first_u64_le`; output32.
- Trusted unwrap: ChaCha20-Poly1305, AAD `01 || "ZaloTrustedSync"`, returning a 32-byte random seed.
- Metadata key: HKDF-SHA256 salt SSK first32, IKM seed32, info `ZaloSyncKey`, output32. Metadata AEAD blob `nonce12 || ciphertext || tag16`; AAD `session_id32 || rng_second_u64_le || 01`.
- Message blob `salt32 || nonce12 || ciphertext || tag16`; key HKDF-SHA256 salt first32, IKM session_key32, info `ZaloSyncMsgSecure`, output32; AAD `session_id32 || session_aad.to_le_bytes() || 01 || salt32`.
- Signature data confirmed by synthetic instrumentation: `06 03 || session_aad_le8 || ssk` (session ID is authenticated by metadata AEAD, not included in this signature domain).

## Native verification

`reference/auth-sync-crypto` path-includes the production source and existing Signal helpers. Test first returned the expected missing implementation error (`analysis/sync-crypto-native-red.log`). After implementation: 4 focused native tests passed, including 20 original-WASM cases with lengths 0,1,2,3,15,16,17,31,32,33,63,64,65,127,255,256,1024,4096 plus Vietnamese/emoji/NUL and repeated emoji. Native plaintext and session record match byte for byte. All 120 original-WASM metadata/message tamper probes were rejected by both implementations. Additional tests reject every truncated byte boundary of the first metadata, message and record, mismatched key pairs, wrong private keys, all-zero X25519 agreements and protobuf varint overflow. `analysis/sync-crypto-native-corpus.log` records the result. Harness clippy `--lib -- -D warnings` passed (`analysis/sync-crypto-native-clippy.log`).

Signature verification with the existing native Signal XEdDSA verifier succeeds on the original fixture and validates `06 03 || aad_le8 || ssk`. AEAD must succeed before plaintext is returned; malformed/unknown version or invalid key length is rejected. KeyPair Drop zeroizes private bytes; temporary DH/HKDF/seed values use Zeroizing. No original WASM is loaded by production Rust.

This is synthetic oracle verification of this crypto unit, not live phone transfer verification or a Rust-Anything gate claim. A native encrypt-to-original decrypt path is not implemented (production requires decryption only).
