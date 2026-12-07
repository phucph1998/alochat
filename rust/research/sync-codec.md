# Sync2 message codec — primary-source research (2026-12-04)

Scope: data framing and protobuf after cryptographic decryption / Zstandard decompression. This module does not implement crypto, network requests, account mapping or persistence.

## Primary sources

All source paths are relative to the project root; provenance manifests beside recovered modules trace byte ranges and SHA-256 to user-supplied Zalo 26.11.20.

- `analysis/recovered/worker/43646d54-10.js:11566`: outer binary reader consumes 4-byte unsigned **little-endian** length then that many bytes. These outer bytes are encrypted pieces, not protobuf directly. Native parser validates complete input and explicit size/count limits, unlike the original permissive slicing.
- `analysis/recovered/worker/43646d54-10.js:7008`: encoder compresses/decompresses using Zstandard; message and conversation serializers call the generated protobuf types.
- `analysis/recovered/worker/31793552-3.js:120`: Message fields 1 senderId string, 2 clientId uint64, 3 status enum, 4 message type int32, 5 timestamp uint64, 6 globalId **signed int64 decimal string**, 7 content string, 8 metadata message. Metadata preserves attachments, mentions, quote, reference, property and optional TTL. Attach fields 13/14 (zinstantData/zinstantMsg) exist in the schema even though the high-level serializer adapter shown at line 7008 omits them.
- `analysis/recovered/worker/486f3159-12.js:60`: Conversation fields: convId string, convType enum, respondedByMe bool, lastTs uint64, lastGlobalId **unsigned uint64 decimal string**, lastClientId uint64. Schema enum values are **0 unspecified, 1 one-to-one, 2 group**. Do not confuse this with application thread_type 0/1 or other normalized enums.
- `analysis/recovered/worker/43646d54-10.js:7326`: request partition prefix `g` is treated as a group. However `:10326` maps received convId values through global-noised → PC-noised ID resolver before persistence. Codec intentionally preserves IDs unchanged; it cannot infer the account-specific mapping. Stripping a prefix is not sufficient evidence of correct mapping.
- `analysis/recovered/worker/43646d54-10.js:9094`: download → split pieces → decrypt → Zstandard → protobuf → partition/message processing. Input to `decode_message_chunk` / `decode_conversation_chunk` must already have passed the prior stages.

## Oracle and verification

`reference/auth-sync-codec/oracle.cjs` invokes unchanged generated protobuf factories with unchanged bundled runtime hRO2. The adapter sets synthetic fields then calls original `serializeBinary()` and `toObject()`. It includes all attachment fields, quotes, mentions, property, optional defaults, signed global IDs at min/max i64, max u64 quote/conversation IDs, Unicode, NUL and multiline text. Thirty synthetic fixtures and SHA-256 provenance are retained; no real account content is used. Eight Rust tests pass, including all fixtures, native full-width uint64, malformed/truncated payloads, limits, unknown fields, and deterministic arbitrary-byte no-panic checks; clippy with warnings denied passes.

Run:

```sh
node reference/auth-sync-codec/oracle.cjs
cargo test --offline --manifest-path reference/auth-sync-codec/Cargo.toml
cargo clippy --offline --manifest-path reference/auth-sync-codec/Cargo.toml --all-targets -- -D warnings
```

The independent harness compiles the production source via `#[path]`, allowing tests before parent wires the module. Red test evidence in `analysis/sync-codec-red.log`; green and clippy in neighboring files. This is a custom differential harness, **not a Rust-Anything gate pass**.

## Native API and boundaries

- `split_frames(bytes, CodecLimits)` returns borrowed slices only after validating the full stream; default total 64 MiB, frame 16 MiB, frame count 4096.
- `decode_message_chunk` and `decode_conversation_chunk` return typed structs. Metadata stays a structured JSON Value with every known schema field. `to_wire_json()` matches original generated toObject naming, retaining native u64 JSON integers exactly rather than f64. Optional fields remain absent versus explicit zero/empty where applicable.
- Default total protobuf size 64 MiB, field count 1,000,000 across nested objects, nesting 16. Input fails explicitly on overflow, truncation, invalid UTF-8, unsupported group wire types and mismatched known wire types. Valid unknown fixed32/fixed64/varint/bytes fields are skipped by the known schema, but the full original `raw_protobuf` bytes are retained in each chunk for archival/forward compatibility.
- Generated JS uses Number for some uint64 fields and can round above 2^53. Native code keeps schema uint64 exactly; fixtures use safe JS numbers for those fields and string-backed global IDs for full-width examples. This is an explicit precision-preserving boundary, not a claim of JS rounding equivalence.
- Codec errors contain fixed descriptions, never payload bytes, account identifiers or private message content.
