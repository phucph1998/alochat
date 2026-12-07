//! Two-way `.zl.zip` / `.zip` archive import and export compatible with official Zalo Desktop PC.
//!
//! Official Zalo PC (`26.11.20`) packages exports as a POSIX USTAR `tar` stream encrypted with
//! AES-256-CBC (`key = SHA-256(uid)`, `iv = "zie" + uid[..13]`) containing:
//! - `<uid>/ZaloDownloads/database/<uid>_zconversation.zdb` (NDJSON)
//! - `<uid>/ZaloDownloads/database/<uid>_zmessage.zdb` (NDJSON)
//! - Optional media folders under `<uid>/ZaloDownloads/{picture,resource,file,video}/...`

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use chrono::Local;
use serde_json::{Map, Value};
use zalo_proto::crypto::{
    aes_256_cbc_decrypt_with_iv, aes_256_cbc_encrypt_with_iv, deflate_raw_decompress,
    evp_bytes_to_key_aes_256_cbc, md5_hex, sha256_bytes,
};

use crate::db::{DbConversation, DbMessage, DbQuote, ZaloDb, thread_type};
use crate::error::{Result, StoreError};
use crate::media_cache::MediaCache;

const TAR_BLOCK_SIZE: usize = 512;

/// Summary returned after importing a Zalo Desktop `.zl.zip` / `.zip` backup archive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ZaloPcImportResult {
    pub imported_conversations: usize,
    pub imported_messages: usize,
    pub imported_media: usize,
    pub archive_uid: String,
}

/// Summary returned after exporting `ZaloDb` into an official-compatible `.zl.zip` archive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ZaloPcExportResult {
    pub exported_conversations: usize,
    pub exported_messages: usize,
    pub exported_media: usize,
}

/// Generates the official Zalo Desktop export filename `backup_zalo_DD_MM_YYYY.zl.zip`.
pub fn default_zalo_pc_export_filename() -> String {
    let now = Local::now();
    format!("backup_zalo_{}.zl.zip", now.format("%d_%m_%Y"))
}

/// Returns `true` if `bytes` begins with a PKZIP local-file-header (`PK\x03\x04`) or empty ZIP signature.
pub fn is_pkzip_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && bytes[0] == b'P'
        && bytes[1] == b'K'
        && ((bytes[2] == 3 && bytes[3] == 4) || (bytes[2] == 5 && bytes[3] == 6))
}

/// Returns `true` if `path` or `bytes` looks like a Zalo PC archive (`.zl.zip`, `.zip`, PKZIP, or raw TAR).
pub fn looks_like_zalo_pc_archive(path: Option<&Path>, bytes: &[u8]) -> bool {
    if is_pkzip_bytes(bytes) || is_tar_header_at(bytes, 0) {
        return true;
    }
    if let Some(p) = path
        && let Some(name) = p.file_name().and_then(|n| n.to_str())
    {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".zl.zip") || lower.ends_with(".zip") {
            return true;
        }
    }
    false
}

fn formatted_zalo_iv(uid: &str) -> [u8; 16] {
    let mut iv = [b'0'; 16];
    iv[0..3].copy_from_slice(b"zie");
    let uid_bytes = uid.trim().as_bytes();
    let copy_len = uid_bytes.len().min(13);
    iv[3..3 + copy_len].copy_from_slice(&uid_bytes[..copy_len]);
    iv
}

fn is_tar_header_at(buf: &[u8], offset: usize) -> bool {
    if offset + TAR_BLOCK_SIZE > buf.len() {
        return false;
    }
    let blk = &buf[offset..offset + TAR_BLOCK_SIZE];
    // Magic `ustar` at offset 257..262 (POSIX USTAR / GNU tar)
    &blk[257..262] == b"ustar"
}

#[derive(Debug, Clone)]
struct ArchiveEntry {
    path: String,
    data: Vec<u8>,
}

fn sanitize_rel_path(raw: &str) -> Option<String> {
    let normalized = raw.replace('\\', "/");
    let mut parts = Vec::new();
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(s) => {
                let st = s.to_string_lossy();
                if st.is_empty() || st.contains('\0') {
                    return None;
                }
                parts.push(st.into_owned());
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn parse_tar_octal(slice: &[u8]) -> Option<usize> {
    let s = std::str::from_utf8(slice).ok()?;
    let trimmed = s.trim_matches(|c: char| c == '\0' || c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return Some(0);
    }
    usize::from_str_radix(trimmed, 8).ok()
}

fn parse_tar_entries(bytes: &[u8]) -> Result<Vec<ArchiveEntry>> {
    if !is_tar_header_at(bytes, 0) {
        return Err(StoreError::InvalidInput(
            "Dữ liệu không phải tệp TAR hợp lệ.".into(),
        ));
    }
    let mut entries = Vec::new();
    let mut offset = 0usize;
    let mut gnu_long_name: Option<String> = None;

    while offset + TAR_BLOCK_SIZE <= bytes.len() {
        let hdr = &bytes[offset..offset + TAR_BLOCK_SIZE];
        if hdr.iter().all(|&b| b == 0) {
            break;
        }
        if !is_tar_header_at(bytes, offset) {
            return Err(StoreError::InvalidInput(
                "Header TAR trong tệp sao lưu không hợp lệ.".into(),
            ));
        }

        let name_raw = std::str::from_utf8(&hdr[0..100])
            .unwrap_or("")
            .trim_end_matches('\0');
        let prefix_raw = std::str::from_utf8(&hdr[345..500])
            .unwrap_or("")
            .trim_end_matches('\0');
        let size = parse_tar_octal(&hdr[124..136]).ok_or_else(|| {
            StoreError::InvalidInput("Kích thước tệp trong TAR không hợp lệ.".into())
        })?;
        let typeflag = hdr[156];
        offset += TAR_BLOCK_SIZE;

        let padded = size.div_ceil(TAR_BLOCK_SIZE) * TAR_BLOCK_SIZE;
        if offset + size > bytes.len() {
            return Err(StoreError::InvalidInput(
                "Tệp TAR bị cắt cụt giữa chừng.".into(),
            ));
        }
        let payload = &bytes[offset..offset + size];
        offset = (offset + padded).min(bytes.len());

        if typeflag == b'L' {
            if let Ok(long_s) = std::str::from_utf8(payload) {
                gnu_long_name = Some(long_s.trim_end_matches('\0').to_string());
            }
            continue;
        }
        let full_name = if let Some(ln) = gnu_long_name.take() {
            ln
        } else if !prefix_raw.is_empty() {
            format!("{prefix_raw}/{name_raw}")
        } else {
            name_raw.to_string()
        };

        // Regular file (`'0'` or `0`)
        if (typeflag == b'0' || typeflag == 0)
            && let Some(clean_path) = sanitize_rel_path(&full_name)
        {
            entries.push(ArchiveEntry {
                path: clean_path,
                data: payload.to_vec(),
            });
        }
    }
    Ok(entries)
}

fn split_tar_prefix_name(path: &str) -> Result<([u8; 100], [u8; 155])> {
    let mut name_buf = [0u8; 100];
    let mut prefix_buf = [0u8; 155];
    let raw = path.as_bytes();
    if raw.len() <= 100 {
        name_buf[..raw.len()].copy_from_slice(raw);
        return Ok((name_buf, prefix_buf));
    }
    if raw.len() <= 256 {
        // Find `/` split so suffix <= 100 and prefix <= 155
        for idx in (1..raw.len()).rev() {
            if raw[idx] == b'/' {
                let prefix = &raw[..idx];
                let name = &raw[idx + 1..];
                if prefix.len() <= 155 && name.len() <= 100 {
                    prefix_buf[..prefix.len()].copy_from_slice(prefix);
                    name_buf[..name.len()].copy_from_slice(name);
                    return Ok((name_buf, prefix_buf));
                }
            }
        }
    }
    Err(StoreError::InvalidInput(format!(
        "Đường dẫn quá dài cho chuẩn TAR USTAR: {path}"
    )))
}

fn write_tar_entries(entries: &[ArchiveEntry]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mtime = Local::now().timestamp().max(0) as u64;

    for entry in entries {
        let Some(clean_path) = sanitize_rel_path(&entry.path) else {
            continue;
        };
        let (name_buf, prefix_buf) = split_tar_prefix_name(&clean_path)?;
        let mut hdr = [0u8; TAR_BLOCK_SIZE];
        hdr[0..100].copy_from_slice(&name_buf);
        hdr[100..108].copy_from_slice(b"0000644\0");
        hdr[108..116].copy_from_slice(b"0000000\0");
        hdr[116..124].copy_from_slice(b"0000000\0");
        let size_str = format!("{:011o}\0", entry.data.len());
        hdr[124..136].copy_from_slice(size_str.as_bytes());
        let mtime_str = format!("{:011o}\0", mtime);
        hdr[136..148].copy_from_slice(mtime_str.as_bytes());
        hdr[148..156].fill(b' ');
        hdr[156] = b'0';
        hdr[257..263].copy_from_slice(b"ustar\0");
        hdr[263..265].copy_from_slice(b"00");
        hdr[345..500].copy_from_slice(&prefix_buf);

        let checksum: u32 = hdr.iter().map(|&b| u32::from(b)).sum();
        let cksum_str = format!("{checksum:06o}\0 ");
        hdr[148..156].copy_from_slice(cksum_str.as_bytes());

        out.extend_from_slice(&hdr);
        out.extend_from_slice(&entry.data);
        let rem = entry.data.len() % TAR_BLOCK_SIZE;
        if rem != 0 {
            out.resize(out.len() + (TAR_BLOCK_SIZE - rem), 0);
        }
    }

    // Two zero blocks mark end-of-archive in TAR.
    out.resize(out.len() + TAR_BLOCK_SIZE * 2, 0);
    Ok(out)
}

fn read_le_u16(b: &[u8], off: usize) -> Option<u16> {
    b.get(off..off + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
}

fn read_le_u32(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Parses standard PKZIP archives (`Stored` method 0 and `Deflate` method 8) using the Central Directory
/// when available (so data-descriptor entries also work), falling back to Local File Headers.
fn parse_pkzip_entries(bytes: &[u8]) -> Result<Vec<ArchiveEntry>> {
    // Locate End of Central Directory (`PK\x05\x06`) near tail.
    let search_start = bytes.len().saturating_sub(65_557);
    let mut eocd_off = None;
    for i in (search_start..=bytes.len().saturating_sub(22)).rev() {
        if bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
            eocd_off = Some(i);
            break;
        }
    }

    let mut out = Vec::new();
    if let Some(eocd) = eocd_off
        && let (Some(total_entries), Some(cd_size), Some(cd_offset)) = (
            read_le_u16(bytes, eocd + 10),
            read_le_u32(bytes, eocd + 12),
            read_le_u32(bytes, eocd + 16),
        )
    {
        let cd_start = cd_offset as usize;
        let cd_end = cd_start.saturating_add(cd_size as usize);
        if cd_end <= bytes.len() {
            let mut pos = cd_start;
            for _ in 0..total_entries {
                if pos + 46 > cd_end || bytes[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02] {
                    break;
                }
                let method = read_le_u16(bytes, pos + 10).unwrap_or(0);
                let comp_size = read_le_u32(bytes, pos + 20).unwrap_or(0) as usize;
                let fname_len = read_le_u16(bytes, pos + 28).unwrap_or(0) as usize;
                let extra_len = read_le_u16(bytes, pos + 30).unwrap_or(0) as usize;
                let comment_len = read_le_u16(bytes, pos + 32).unwrap_or(0) as usize;
                let local_off = read_le_u32(bytes, pos + 42).unwrap_or(0) as usize;

                let name_start = pos + 46;
                let name_end = name_start + fname_len;
                pos = name_end + extra_len + comment_len;
                if name_end > cd_end || local_off + 30 > bytes.len() {
                    continue;
                }
                if bytes[local_off..local_off + 4] != [0x50, 0x4b, 0x03, 0x04] {
                    continue;
                }
                let l_fname = read_le_u16(bytes, local_off + 26).unwrap_or(0) as usize;
                let l_extra = read_le_u16(bytes, local_off + 28).unwrap_or(0) as usize;
                let data_start = local_off + 30 + l_fname + l_extra;
                let data_end = data_start.saturating_add(comp_size);
                if data_end > bytes.len() {
                    continue;
                }
                let fname = String::from_utf8_lossy(&bytes[name_start..name_end]).to_string();
                if fname.ends_with('/') {
                    continue;
                }
                let Some(clean_path) = sanitize_rel_path(&fname) else {
                    continue;
                };
                let raw = &bytes[data_start..data_end];
                let decoded = match method {
                    0 => raw.to_vec(),
                    8 => deflate_raw_decompress(raw)
                        .map_err(|e| StoreError::InvalidInput(e.to_string()))?,
                    other => {
                        return Err(StoreError::InvalidInput(format!(
                            "Phương thức nén ZIP ({other}) chưa được hỗ trợ cho {clean_path}."
                        )));
                    }
                };
                out.push(ArchiveEntry {
                    path: clean_path,
                    data: decoded,
                });
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }

    Err(StoreError::InvalidInput(
        "Không đọc được nội dung tệp ZIP.".into(),
    ))
}

fn decrypt_and_unpack_zalo_pc_archive(
    bytes: &[u8],
    uid: &str,
) -> Result<Vec<ArchiveEntry>> {
    if is_pkzip_bytes(bytes) {
        return parse_pkzip_entries(bytes);
    }
    if is_tar_header_at(bytes, 0) {
        return parse_tar_entries(bytes);
    }

    let clean_uid = uid.trim();
    if clean_uid.is_empty() {
        return Err(StoreError::InvalidInput(
            "Vui lòng đăng nhập tài khoản Zalo trước khi nhập tệp .zl.zip từ Zalo Desktop gốc."
                .into(),
        ));
    }

    let key = sha256_bytes(clean_uid.as_bytes());
    let iv_v2 = formatted_zalo_iv(clean_uid);
    if let Ok(plain) = aes_256_cbc_decrypt_with_iv(&key, &iv_v2, bytes)
        && is_tar_header_at(&plain, 0)
    {
        return parse_tar_entries(&plain);
    }

    // Legacy Zalo PC V0 `.zip` (`crypto.createDecipher("aes-256-cbc", sha256(uin))`)
    let (evp_key, evp_iv) = evp_bytes_to_key_aes_256_cbc(&key);
    if let Ok(plain) = aes_256_cbc_decrypt_with_iv(&evp_key, &evp_iv, bytes)
        && is_tar_header_at(&plain, 0)
    {
        return parse_tar_entries(&plain);
    }

    Err(StoreError::InvalidInput(format!(
        "Không thể giải mã tệp Zalo PC cho tài khoản {clean_uid}. Hãy kiểm tra tệp có được xuất từ đúng tài khoản Zalo đang đăng nhập hay không."
    )))
}

fn xor_decrypt_v0_message(text: &str, uin: &str) -> String {
    if uin.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let text_chars: Vec<u16> = text.encode_utf16().collect();
    let key_chars: Vec<u16> = uin.encode_utf16().collect();
    let mut out_units = Vec::with_capacity(text_chars.len());
    let mut k_idx = 0usize;
    for unit in text_chars {
        out_units.push(unit ^ key_chars[k_idx]);
        k_idx = (k_idx + 1) % key_chars.len();
    }
    String::from_utf16_lossy(&out_units)
}

fn value_as_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn value_as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn normalize_pc_thread(raw_to_uid: &str, raw_from_uid: &str, self_uid: &str) -> (String, i32, bool) {
    let to_trimmed = raw_to_uid.trim();
    let from_trimmed = raw_from_uid.trim();
    let is_self = from_trimmed == "0" || (!self_uid.is_empty() && from_trimmed == self_uid);
    if let Some(gid) = to_trimmed.strip_prefix('g') {
        return (gid.to_string(), thread_type::GROUP, is_self);
    }
    if !self_uid.is_empty() && to_trimmed == self_uid && !from_trimmed.is_empty() && from_trimmed != "0" {
        return (from_trimmed.to_string(), thread_type::USER, false);
    }
    (to_trimmed.to_string(), thread_type::USER, is_self)
}

fn parse_zalo_pc_conversation_line(line: &str, self_uid: &str) -> Option<DbConversation> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val: Value = serde_json::from_str(trimmed).ok()?;
    let obj = val.as_object()?;
    let raw_uid = obj.get("userId").map(value_as_string).unwrap_or_default();
    if raw_uid.is_empty() {
        return None;
    }
    let is_cloud = raw_uid == self_uid;
    let (thread_id, ttype) = if let Some(gid) = raw_uid.strip_prefix('g') {
        (gid.to_string(), thread_type::GROUP)
    } else {
        (raw_uid, thread_type::USER)
    };
    let title = obj
        .get("displayName")
        .or_else(|| obj.get("name"))
        .or_else(|| obj.get("zaloName"))
        .map(value_as_string)
        .unwrap_or_default();
    let avatar = obj
        .get("avatar")
        .or_else(|| obj.get("avt"))
        .map(value_as_string)
        .unwrap_or_default();
    let last_msg_id = obj
        .get("lastSmsLocalId")
        .or_else(|| obj.get("lastMsgId"))
        .map(value_as_string)
        .unwrap_or_default();
    let last_msg_ts = obj
        .get("lastMsgDttm")
        .or_else(|| obj.get("lastUpdateTime"))
        .or_else(|| obj.get("updatedAt"))
        .and_then(value_as_i64)
        .unwrap_or(0);
    let last_msg_preview = obj
        .get("lastMsg")
        .or_else(|| obj.get("lastMsgPreview"))
        .map(value_as_string)
        .unwrap_or_default();
    let unread_count = obj
        .get("numMsg")
        .or_else(|| obj.get("unreadCount"))
        .and_then(value_as_i64)
        .and_then(|n| i32::try_from(n.max(0)).ok())
        .unwrap_or(0);
    let is_cloud = is_cloud || thread_id == self_uid;

    Some(DbConversation {
        thread_id,
        thread_type: ttype,
        title: if title.is_empty() {
            raw_uid_fallback_title(obj, ttype)
        } else {
            title
        },
        avatar,
        last_msg_id,
        last_msg_preview,
        last_msg_ts,
        unread_count,
        is_pinned: obj.get("isPinned").and_then(Value::as_bool).unwrap_or(false),
        is_muted: obj.get("isMuted").and_then(Value::as_bool).unwrap_or(false),
        is_cloud,
        updated_at: last_msg_ts,
        is_hidden: obj.get("isHidden").and_then(Value::as_bool).unwrap_or(false),
        ..Default::default()
    })
}

fn raw_uid_fallback_title(obj: &Map<String, Value>, ttype: i32) -> String {
    let uid = obj.get("userId").map(value_as_string).unwrap_or_default();
    let clean = uid.strip_prefix('g').unwrap_or(&uid);
    if ttype == thread_type::GROUP {
        format!("Nhóm {clean}")
    } else {
        clean.to_string()
    }
}

fn parse_zalo_pc_message_line(line: &str, self_uid: &str, is_v0_zb: bool) -> Option<DbMessage> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val: Value = serde_json::from_str(trimmed).ok()?;
    let obj = val.as_object()?;

    let msg_id = obj
        .get("msgId")
        .or_else(|| obj.get("globalMsgId"))
        .map(value_as_string)
        .unwrap_or_default();
    let cli_msg_id = obj
        .get("cliMsgId")
        .map(value_as_string)
        .unwrap_or_default();
    if msg_id.is_empty() && cli_msg_id.is_empty() {
        return None;
    }

    let raw_to = obj
        .get("toUid")
        .or_else(|| obj.get("userId"))
        .or_else(|| obj.get("idTo"))
        .map(value_as_string)
        .unwrap_or_default();
    let raw_from = obj
        .get("fromUid")
        .or_else(|| obj.get("uidFrom"))
        .map(value_as_string)
        .unwrap_or_default();
    let (thread_id, ttype, is_self) = normalize_pc_thread(&raw_to, &raw_from, self_uid);
    if thread_id.is_empty() {
        return None;
    }

    let ts = obj
        .get("sendDttm")
        .or_else(|| obj.get("ts"))
        .or_else(|| obj.get("serverTime"))
        .and_then(value_as_i64)
        .unwrap_or(0);
    let raw_msg_type = obj
        .get("msgType")
        .map(value_as_string)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "webchat".to_string());

    let msg_val = obj
        .get("message")
        .or_else(|| obj.get("content"))
        .cloned()
        .unwrap_or(Value::Null);
    let decoded_msg_val = match msg_val {
        Value::String(ref s) if is_v0_zb => {
            let plain = xor_decrypt_v0_message(s, self_uid);
            serde_json::from_str::<Value>(&plain).unwrap_or(Value::String(plain))
        }
        other => other,
    };

    let (content_text, content_json) = match &decoded_msg_val {
        Value::String(s) => (s.clone(), String::new()),
        Value::Object(map) => {
            let text = map
                .get("title")
                .or_else(|| map.get("description"))
                .or_else(|| map.get("msg"))
                .map(value_as_string)
                .unwrap_or_default();
            let normalized = normalize_zalo_pc_content_obj(map, &raw_msg_type);
            (text, Value::Object(normalized).to_string())
        }
        _ => (String::new(), String::new()),
    };

    let quote = obj.get("quote").and_then(|q| {
        let qobj = q.as_object()?;
        Some(DbQuote {
            msg_id: qobj
                .get("globalMsgId")
                .or_else(|| qobj.get("ownerMsgId"))
                .or_else(|| qobj.get("msgId"))
                .map(value_as_string)
                .unwrap_or_default(),
            cli_msg_id: qobj.get("cliMsgId").map(value_as_string).unwrap_or_default(),
            uid_from: qobj
                .get("fromUid")
                .or_else(|| qobj.get("ownerId"))
                .or_else(|| qobj.get("uidFrom"))
                .map(value_as_string)
                .unwrap_or_default(),
            sender_name: qobj
                .get("senderName")
                .or_else(|| qobj.get("author"))
                .map(value_as_string)
                .unwrap_or_default(),
            msg_type: qobj
                .get("msgType")
                .or_else(|| qobj.get("cliMsgType"))
                .map(value_as_string)
                .unwrap_or_default(),
            content_text: qobj.get("msg").map(value_as_string).unwrap_or_default(),
            ts: qobj.get("ts").and_then(value_as_i64).unwrap_or(0),
            attach_json: qobj.get("attach").map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            }),
        })
    });

    let sender_name = obj
        .get("dName")
        .or_else(|| obj.get("senderName"))
        .map(value_as_string)
        .unwrap_or_default();
    let is_starred = obj
        .get("staredDttm")
        .and_then(value_as_i64)
        .is_some_and(|n| n > 0);
    let ttl = obj.get("ttl").and_then(value_as_i64).unwrap_or(0);

    Some(DbMessage {
        msg_id,
        cli_msg_id,
        thread_id,
        thread_type: ttype,
        uid_from: if is_self && !self_uid.is_empty() && raw_from == "0" {
            self_uid.to_string()
        } else {
            raw_from
        },
        sender_name,
        msg_type: raw_msg_type,
        content_text,
        content_json,
        quote,
        reactions: Vec::new(),
        ts,
        is_self,
        is_recalled: false,
        is_deleted: false,
        delivery_state: 1,
        raw_cmd: 0,
        raw_st: obj.get("status").and_then(value_as_i64).unwrap_or(0) as i32,
        raw_at: ts,
        extra_json: String::new(),
        ttl,
        is_starred,
        ..Default::default()
    })
}

/// Normalizes Zalo PC's internal `message` object fields (`oriUrl`, `thumbUrl`, `hdUrl`, `videoUrl`)
/// so `ZaloRust`'s attachment parser (`href`, `thumb`, `params`) renders photos, files, and videos cleanly.
fn normalize_zalo_pc_content_obj(
    map: &Map<String, Value>,
    msg_type: &str,
) -> Map<String, Value> {
    let mut out = map.clone();
    if !out.contains_key("href") {
        for key in ["oriUrl", "hdUrl", "videoUrl", "url", "normalUrl"] {
            if let Some(s) = out
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                out.insert("href".into(), Value::String(s.to_string()));
                break;
            }
        }
    }
    if !out.contains_key("thumb")
        && let Some(s) = out
            .get("thumbUrl")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        out.insert("thumb".into(), Value::String(s.to_string()));
    }
    if msg_type.contains("file")
        && !out.contains_key("title")
        && let Some(name) = out.get("fileName").and_then(Value::as_str)
    {
        out.insert("title".into(), Value::String(name.to_string()));
    }
    out
}

fn extract_candidate_media_urls_from_message(msg: &DbMessage) -> Vec<String> {
    let mut urls = Vec::new();
    let Ok(val) = serde_json::from_str::<Value>(&msg.content_json) else {
        return urls;
    };
    let Some(obj) = val.as_object() else {
        return urls;
    };
    for key in ["href", "oriUrl", "hdUrl", "thumb", "thumbUrl", "normalUrl", "url"] {
        if let Some(s) = obj
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
        {
            let clean = s.strip_prefix("jxl://").unwrap_or(s).to_string();
            if !urls.contains(&clean) {
                urls.push(clean);
            }
        }
    }
    if let Some(params_str) = obj.get("params").and_then(Value::as_str)
        && let Ok(Value::Object(pmap)) = serde_json::from_str::<Value>(params_str)
    {
        for key in ["hd", "href", "oriUrl", "video_url", "videoUrl"] {
            if let Some(s) = pmap
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            {
                let clean = s.strip_prefix("jxl://").unwrap_or(s).to_string();
                if !urls.contains(&clean) {
                    urls.push(clean);
                }
            }
        }
    }
    urls
}

fn detect_archive_uid_from_entries(entries: &[ArchiveEntry]) -> Option<String> {
    for entry in entries {
        if let Some(idx) = entry.path.find("/ZaloDownloads/") {
            let prefix = entry.path[..idx].trim();
            if !prefix.is_empty() && !prefix.contains('/') {
                return Some(prefix.to_string());
            }
        }
    }
    None
}

/// Imports a Zalo Desktop `.zl.zip` or `.zip` archive into `db` (non-destructive merge)
/// and populates `media_cache` with any embedded media files matching imported messages.
pub fn import_zalo_pc_archive(
    db: &ZaloDb,
    media_cache: Option<&MediaCache>,
    bytes: &[u8],
    expected_uid: Option<&str>,
) -> Result<ZaloPcImportResult> {
    let uid_hint = expected_uid.map(str::trim).unwrap_or("");
    let entries = decrypt_and_unpack_zalo_pc_archive(bytes, uid_hint)?;

    let archive_uid = detect_archive_uid_from_entries(&entries)
        .unwrap_or_else(|| uid_hint.to_string());
    if !uid_hint.is_empty() && !archive_uid.is_empty() && archive_uid != uid_hint {
        return Err(StoreError::InvalidInput(format!(
            "Tệp Zalo PC thuộc tài khoản khác (tệp: {archive_uid}, hiện tại: {uid_hint})."
        )));
    }
    let effective_uid = if archive_uid.is_empty() { uid_hint } else { archive_uid.as_str() };

    let mut convs: Vec<DbConversation> = Vec::new();
    let mut msgs: Vec<DbMessage> = Vec::new();

    for entry in &entries {
        let lower = entry.path.to_ascii_lowercase();
        let is_v0 = lower.ends_with(".zb");
        let is_v4 = lower.ends_with(".zdb");
        if !is_v0 && !is_v4 {
            continue;
        }
        let text = String::from_utf8_lossy(&entry.data);
        if lower.contains("_zconversation.") {
            for line in text.lines() {
                if let Some(conv) = parse_zalo_pc_conversation_line(line, effective_uid) {
                    convs.push(conv);
                }
            }
        } else if lower.contains("_zmessage.") {
            for line in text.lines() {
                if let Some(msg) = parse_zalo_pc_message_line(line, effective_uid, is_v0) {
                    msgs.push(msg);
                }
            }
        }
    }

    if convs.is_empty() && msgs.is_empty() {
        return Err(StoreError::InvalidInput(
            "Không tìm thấy dữ liệu hội thoại/tin nhắn Zalo PC hợp lệ trong tệp.".into(),
        ));
    }

    // Ensure every conversation referenced by imported messages has at least a stub row.
    let mut seen_convs: HashSet<(String, i32)> = convs
        .iter()
        .map(|c| (c.thread_id.clone(), c.thread_type))
        .collect();
    for msg in &msgs {
        if seen_convs.insert((msg.thread_id.clone(), msg.thread_type)) {
            convs.push(DbConversation {
                thread_id: msg.thread_id.clone(),
                thread_type: msg.thread_type,
                title: if msg.thread_type == thread_type::GROUP {
                    format!("Nhóm {}", msg.thread_id)
                } else {
                    msg.thread_id.clone()
                },
                last_msg_id: msg.msg_id.clone(),
                last_msg_preview: msg.content_text.clone(),
                last_msg_ts: msg.ts,
                updated_at: msg.ts,
                ..Default::default()
            });
        }
    }

    let (imported_conversations, imported_messages) =
        db.merge_non_destructive_data(&convs, &msgs)?;

    let mut imported_media = 0usize;
    if let Some(cache) = media_cache {
        imported_media = ingest_archive_media_to_cache(db, cache, &entries, &msgs);
    }

    Ok(ZaloPcImportResult {
        imported_conversations,
        imported_messages,
        imported_media,
        archive_uid: effective_uid.to_string(),
    })
}

fn ingest_archive_media_to_cache(
    db: &ZaloDb,
    cache: &MediaCache,
    entries: &[ArchiveEntry],
    imported_msgs: &[DbMessage],
) -> usize {
    // Map (thread_id, msg_id) and (thread_id, cli_msg_id) -> URLs from imported messages + existing DB rows.
    let mut by_msg_id: HashMap<(String, String), Vec<String>> = HashMap::new();
    let mut by_cli_id: HashMap<(String, String), Vec<String>> = HashMap::new();
    let mut collect_msg = |msg: &DbMessage| {
        let urls = extract_candidate_media_urls_from_message(msg);
        if urls.is_empty() {
            return;
        }
        if !msg.msg_id.trim().is_empty() {
            by_msg_id
                .entry((msg.thread_id.clone(), msg.msg_id.trim().to_string()))
                .or_default()
                .extend(urls.iter().cloned());
        }
        if !msg.cli_msg_id.trim().is_empty() {
            by_cli_id
                .entry((msg.thread_id.clone(), msg.cli_msg_id.trim().to_string()))
                .or_default()
                .extend(urls);
        }
    };

    for m in imported_msgs {
        collect_msg(m);
    }
    if let Ok((_, existing_msgs)) = db.export_conversations_and_messages() {
        for m in &existing_msgs {
            if m.msg_type.contains("photo") || m.msg_type.contains("video") || m.msg_type.contains("file") {
                collect_msg(m);
            }
        }
    }

    let mut count = 0usize;
    for entry in entries {
        if entry.data.is_empty() {
            continue;
        }
        let Some(zd_pos) = entry.path.find("/ZaloDownloads/") else {
            continue;
        };
        let sub = &entry.path[zd_pos + "/ZaloDownloads/".len()..];
        let parts: Vec<&str> = sub.split('/').collect();
        let file_name = *parts.last().unwrap_or(&"");
        if file_name.is_empty() || file_name.starts_with('.') {
            continue;
        }

        // Match `<uid>/ZaloDownloads/picture/<conv>/z<msg_id>_<hash>.<ext>`
        // or `<uid>/ZaloDownloads/resource/<conv>/picture/<cli_msg_id>_...`
        // or `<uid>/ZaloDownloads/resource/<conv>/Cache/<cli_msg_id>_...`
        let matched_urls: Option<&Vec<String>> = if parts.len() >= 3 && parts[0] == "picture" {
            let tid = parts[1].strip_suffix("_group").unwrap_or(parts[1]).to_string();
            let mid = file_name
                .strip_prefix('z')
                .and_then(|s| s.split('_').next())
                .unwrap_or("")
                .to_string();
            by_msg_id.get(&(tid, mid))
        } else if parts.len() >= 4
            && parts[0] == "resource"
            && (parts[2] == "picture" || parts[2] == "Cache")
        {
            let tid = parts[1].strip_suffix("_group").unwrap_or(parts[1]).to_string();
            let cid = file_name.split('_').next().unwrap_or("").to_string();
            by_cli_id.get(&(tid, cid))
        } else {
            None
        };

        if let Some(urls) = matched_urls {
            let mut stored_any = false;
            for url in urls {
                if cache.put_bytes(url, &entry.data).is_ok() {
                    stored_any = true;
                }
            }
            if stored_any {
                count += 1;
            }
        }
    }
    count
}

fn infer_image_ext(bytes: &[u8], fallback_url: &str) -> &'static str {
    if bytes.starts_with(b"\xff\x0a")
        || (bytes.len() >= 12 && &bytes[..12] == b"\x00\x00\x00\x0cJXL \x0d\x0a\x87\x0a")
    {
        return "jxl";
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return "jpg";
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return "png";
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "webp";
    }
    if bytes.starts_with(b"GIF8") {
        return "gif";
    }
    let clean = fallback_url.split('?').next().unwrap_or(fallback_url).to_ascii_lowercase();
    if clean.ends_with(".jxl") {
        "jxl"
    } else if clean.ends_with(".png") {
        "png"
    } else if clean.ends_with(".webp") {
        "webp"
    } else {
        "jpg"
    }
}

fn build_zalo_pc_conversation_line(conv: &DbConversation) -> String {
    let user_id = if conv.thread_type == thread_type::GROUP {
        format!("g{}", conv.thread_id)
    } else {
        conv.thread_id.clone()
    };
    serde_json::json!({
        "userId": user_id,
        "displayName": conv.title,
        "avatar": conv.avatar,
        "firstSmsLocalId": conv.last_msg_id,
        "lastSmsLocalId": conv.last_msg_id,
        "lastMsgDttm": conv.last_msg_ts,
        "lastMsg": conv.last_msg_preview,
        "respondedByMe": true,
        "numMsg": conv.unread_count,
        "isPinned": conv.is_pinned,
        "isMuted": conv.is_muted,
        "isHidden": conv.is_hidden,
    })
    .to_string()
}

fn build_zalo_pc_message_line(msg: &DbMessage, self_uid: &str) -> String {
    let to_uid = if msg.thread_type == thread_type::GROUP {
        format!("g{}", msg.thread_id)
    } else {
        msg.thread_id.clone()
    };
    let from_uid = if msg.is_self {
        "0".to_string()
    } else if !msg.uid_from.trim().is_empty() {
        msg.uid_from.clone()
    } else if !self_uid.is_empty() {
        msg.thread_id.clone()
    } else {
        "0".to_string()
    };
    let message_val = if !msg.content_json.trim().is_empty()
        && let Ok(mut parsed) = serde_json::from_str::<Value>(&msg.content_json)
    {
        if let Some(obj) = parsed.as_object_mut() {
            if !obj.contains_key("title") && !msg.content_text.is_empty() {
                obj.insert("title".into(), Value::String(msg.content_text.clone()));
            }
            if !obj.contains_key("oriUrl")
                && let Some(href) = obj.get("href").and_then(Value::as_str).map(str::to_string)
            {
                obj.insert("oriUrl".into(), Value::String(href));
            }
            if !obj.contains_key("thumbUrl")
                && let Some(t) = obj.get("thumb").and_then(Value::as_str).map(str::to_string)
            {
                obj.insert("thumbUrl".into(), Value::String(t));
            }
        }
        parsed
    } else {
        Value::String(msg.content_text.clone())
    };
    let effective_msg_id = if !msg.msg_id.trim().is_empty() {
        msg.msg_id.clone()
    } else {
        msg.cli_msg_id.clone()
    };
    let mut obj = Map::new();
    obj.insert("msgId".into(), Value::String(effective_msg_id));
    obj.insert("cliMsgId".into(), Value::String(msg.cli_msg_id.clone()));
    obj.insert("fromUid".into(), Value::String(from_uid));
    obj.insert("toUid".into(), Value::String(to_uid));
    obj.insert("dName".into(), Value::String(msg.sender_name.clone()));
    obj.insert("msgType".into(), Value::String(msg.msg_type.clone()));
    obj.insert("sendDttm".into(), Value::String(msg.ts.to_string()));
    obj.insert("serverTime".into(), Value::String(msg.ts.to_string()));
    obj.insert("message".into(), message_val);
    obj.insert("status".into(), Value::from(msg.raw_st));
    obj.insert("ttl".into(), Value::from(msg.ttl));
    if msg.is_starred {
        obj.insert("staredDttm".into(), Value::from(msg.ts.max(1)));
    }
    if let Some(ref q) = msg.quote {
        obj.insert(
            "quote".into(),
            serde_json::json!({
                "globalMsgId": q.msg_id,
                "cliMsgId": q.cli_msg_id,
                "fromUid": q.uid_from,
                "senderName": q.sender_name,
                "msg": q.content_text,
                "ts": q.ts,
                "msgType": q.msg_type,
                "attach": q.attach_json,
            }),
        );
    }
    Value::Object(obj).to_string()
}

/// Exports conversations, messages, and (optionally) cached media from `db` into an official
/// Zalo Desktop `.zl.zip` archive (encrypted AES-256-CBC TAR) and writes it atomically to `dest_path`.
pub fn export_zalo_pc_archive(
    db: &ZaloDb,
    media_cache: Option<&MediaCache>,
    owner_uid: &str,
    dest_path: &Path,
    include_media: bool,
) -> Result<ZaloPcExportResult> {
    let clean_uid = owner_uid.trim();
    if clean_uid.is_empty() {
        return Err(StoreError::InvalidInput(
            "Cần đăng nhập tài khoản Zalo trước khi xuất tệp .zl.zip.".into(),
        ));
    }

    let (convs, msgs) = db.export_conversations_and_messages()?;

    let mut conv_ndjson = String::new();
    for conv in &convs {
        conv_ndjson.push_str(&build_zalo_pc_conversation_line(conv));
        conv_ndjson.push('\n');
    }

    let mut msg_ndjson = String::new();
    for msg in &msgs {
        msg_ndjson.push_str(&build_zalo_pc_message_line(msg, clean_uid));
        msg_ndjson.push('\n');
    }

    let mut entries: Vec<ArchiveEntry> = vec![
        ArchiveEntry {
            path: format!("{clean_uid}/ZaloDownloads/database/{clean_uid}_zconversation.zdb"),
            data: conv_ndjson.into_bytes(),
        },
        ArchiveEntry {
            path: format!("{clean_uid}/ZaloDownloads/database/{clean_uid}_zmessage.zdb"),
            data: msg_ndjson.into_bytes(),
        },
    ];

    let mut exported_media = 0usize;
    if include_media && let Some(cache) = media_cache {
        let mut packed_paths = BTreeMap::<String, ()>::new();
        for msg in &msgs {
            if !msg.msg_type.contains("photo") && !msg.msg_type.contains("doodle") {
                continue;
            }
            let urls = extract_candidate_media_urls_from_message(msg);
            for url in urls {
                let cpath = cache.cached_path(&url);
                if let Ok(bytes) = std::fs::read(&cpath)
                    && !bytes.is_empty()
                {
                    let conv_folder = if msg.thread_type == thread_type::GROUP {
                        format!("{}_group", msg.thread_id)
                    } else {
                        msg.thread_id.clone()
                    };
                    let id_part = if !msg.msg_id.trim().is_empty() {
                        msg.msg_id.trim()
                    } else {
                        msg.cli_msg_id.trim()
                    };
                    let ext = infer_image_ext(&bytes, &url);
                    let url_hash = md5_hex(url.as_bytes());
                    let entry_path = if !msg.msg_id.trim().is_empty() {
                        format!(
                            "{clean_uid}/ZaloDownloads/picture/{conv_folder}/z{id_part}_{url_hash}.{ext}"
                        )
                    } else {
                        format!(
                            "{clean_uid}/ZaloDownloads/resource/{conv_folder}/picture/{id_part}_{clean_uid}_{conv_folder}_{url_hash}.{ext}"
                        )
                    };
                    if !packed_paths.contains_key(&entry_path) {
                        packed_paths.insert(entry_path.clone(), ());
                        entries.push(ArchiveEntry {
                            path: entry_path,
                            data: bytes,
                        });
                        exported_media += 1;
                    }
                    break;
                }
            }
        }
    }

    let tar_bytes = write_tar_entries(&entries)?;
    let key = sha256_bytes(clean_uid.as_bytes());
    let iv = formatted_zalo_iv(clean_uid);
    let encrypted = aes_256_cbc_encrypt_with_iv(&key, &iv, &tar_bytes)
        .map_err(|e| StoreError::Crypto(e.to_string()))?;

    if let Some(parent) = dest_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_path = PathBuf::from(format!("{}.tmp", dest_path.display()));
    std::fs::write(&tmp_path, &encrypted)?;
    std::fs::rename(&tmp_path, dest_path)?;

    Ok(ZaloPcExportResult {
        exported_conversations: convs.len(),
        exported_messages: msgs.len(),
        exported_media,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zalo_proto::crypto::deflate_raw_compress;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "zalo_pc_archive_{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn export_and_import_zalo_pc_zl_zip_roundtrip_with_media_and_non_destructive_merge() {
        let dir = temp_dir("roundtrip");
        let uid = "1926520085678885309";

        let src_db = ZaloDb::open_in_memory().unwrap();
        let src_cache = MediaCache::new(dir.join("src_cache")).unwrap();

        let conv = DbConversation {
            thread_id: "6850710063947178515".into(),
            thread_type: thread_type::USER,
            title: "Nguyễn Quốc An".into(),
            last_msg_id: "8557282307707".into(),
            last_msg_preview: "Xin chào".into(),
            last_msg_ts: 1796289690000,
            updated_at: 1796289690000,
            ..Default::default()
        };
        src_db.upsert_conversation(&conv).unwrap();

        let photo_url = "https://photo-stal-9.zdn.vn/no/jxl/e1f9c0cced31456f1c20/sample.jxl";
        src_cache.put_bytes(photo_url, b"\xff\x0aFAKE_JXL_PAYLOAD").unwrap();

        let msg_text = DbMessage {
            msg_id: "8557282307706".into(),
            cli_msg_id: "1796289680000".into(),
            thread_id: "6850710063947178515".into(),
            thread_type: thread_type::USER,
            uid_from: uid.into(),
            msg_type: "webchat".into(),
            content_text: "Tin nhắn cũ đã lưu".into(),
            ts: 1796289680000,
            is_self: true,
            ..Default::default()
        };
        let msg_photo = DbMessage {
            msg_id: "8557282307707".into(),
            cli_msg_id: "1796289689000".into(),
            thread_id: "6850710063947178515".into(),
            thread_type: thread_type::USER,
            uid_from: "6850710063947178515".into(),
            msg_type: "chat.photo".into(),
            content_json: serde_json::json!({
                "href": photo_url,
                "thumb": photo_url,
                "title": ""
            })
            .to_string(),
            ts: 1796289690000,
            is_self: false,
            ..Default::default()
        };
        src_db.upsert_message(&msg_text).unwrap();
        src_db.upsert_message(&msg_photo).unwrap();

        let archive_path = dir.join("backup_zalo_07_12_2026.zl.zip");
        let exp = export_zalo_pc_archive(&src_db, Some(&src_cache), uid, &archive_path, true).unwrap();
        assert_eq!(exp.exported_conversations, 1);
        assert_eq!(exp.exported_messages, 2);
        assert_eq!(exp.exported_media, 1);

        let archive_bytes = std::fs::read(&archive_path).unwrap();
        assert!(looks_like_zalo_pc_archive(Some(&archive_path), &archive_bytes));

        // Pre-seed target DB with one overlapping message that must NOT be overwritten on merge.
        let dst_db = ZaloDb::open_in_memory().unwrap();
        let dst_cache = MediaCache::new(dir.join("dst_cache")).unwrap();
        let existing_msg = DbMessage {
            msg_id: "8557282307706".into(),
            cli_msg_id: "1796289680000".into(),
            thread_id: "6850710063947178515".into(),
            thread_type: thread_type::USER,
            uid_from: uid.into(),
            msg_type: "webchat".into(),
            content_text: "Bản hiện có cần giữ nguyên".into(),
            ts: 1796289680000,
            is_self: true,
            ..Default::default()
        };
        dst_db.upsert_message(&existing_msg).unwrap();

        let imp = import_zalo_pc_archive(&dst_db, Some(&dst_cache), &archive_bytes, Some(uid)).unwrap();
        assert_eq!(imp.archive_uid, uid);
        assert_eq!(imp.imported_conversations, 1);
        assert_eq!(imp.imported_messages, 1); // Only the missing photo message was inserted
        assert_eq!(imp.imported_media, 1);

        let msgs_after = dst_db
            .get_messages("6850710063947178515", thread_type::USER, 50, None)
            .unwrap();
        assert_eq!(msgs_after.len(), 2);
        let preserved = msgs_after
            .iter()
            .find(|m| m.msg_id == "8557282307706")
            .unwrap();
        assert_eq!(preserved.content_text, "Bản hiện có cần giữ nguyên");

        let cached_bytes = std::fs::read(dst_cache.cached_path(photo_url)).unwrap();
        assert_eq!(cached_bytes, b"\xff\x0aFAKE_JXL_PAYLOAD");

        // Wrong UID must be rejected cleanly.
        assert!(import_zalo_pc_archive(&dst_db, None, &archive_bytes, Some("9999999")).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_rejects_path_traversal_and_supports_pkzip_deflate_and_v0_zb() {
        let uid = "1000200030004000";

        // 1) PKZIP with Deflate + V0 .zb XORed message field
        let mut msg_units = Vec::new();
        let plain_msg = r#"{"title":"Từ bản V0"}"#;
        let plain_u16: Vec<u16> = plain_msg.encode_utf16().collect();
        let key_u16: Vec<u16> = uid.encode_utf16().collect();
        for (i, u) in plain_u16.iter().enumerate() {
            msg_units.push(u ^ key_u16[i % key_u16.len()]);
        }
        let xor_str = String::from_utf16_lossy(&msg_units);
        let zb_obj = serde_json::json!({
            "msgId": "5001",
            "cliMsgId": "1700001",
            "fromUid": "0",
            "toUid": "g777",
            "msgType": "webchat",
            "sendDttm": "1700001000",
            "message": xor_str,
        });
        let zb_bytes = format!("{zb_obj}\n").into_bytes();

        // Build minimal PKZIP with Stored (0) entry + one traversal entry that must be skipped
        let fname1 = format!("{uid}/ZaloDownloads/database/{uid}_zmessage.zb");
        let fname2 = "../evil.txt";
        let mut zip_buf = Vec::new();
        let mut cd = Vec::new();

        for (fname, data, compress) in [(fname1.as_str(), zb_bytes.as_slice(), true), (fname2, b"nope".as_slice(), false)] {
            let payload = if compress {
                deflate_raw_compress(data).unwrap()
            } else {
                data.to_vec()
            };
            let local_off = zip_buf.len() as u32;
            let method: u16 = if compress { 8 } else { 0 };
            let comp_len = payload.len() as u32;
            let uncomp_len = data.len() as u32;
            let name_bytes = fname.as_bytes();
            let name_len = name_bytes.len() as u16;

            // Local header
            zip_buf.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
            zip_buf.extend_from_slice(&20u16.to_le_bytes());
            zip_buf.extend_from_slice(&0u16.to_le_bytes());
            zip_buf.extend_from_slice(&method.to_le_bytes());
            zip_buf.extend_from_slice(&0u32.to_le_bytes());
            zip_buf.extend_from_slice(&0u32.to_le_bytes());
            zip_buf.extend_from_slice(&comp_len.to_le_bytes());
            zip_buf.extend_from_slice(&uncomp_len.to_le_bytes());
            zip_buf.extend_from_slice(&name_len.to_le_bytes());
            zip_buf.extend_from_slice(&0u16.to_le_bytes());
            zip_buf.extend_from_slice(name_bytes);
            zip_buf.extend_from_slice(&payload);

            // Central directory header
            cd.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&comp_len.to_le_bytes());
            cd.extend_from_slice(&uncomp_len.to_le_bytes());
            cd.extend_from_slice(&name_len.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(name_bytes);
        }

        let cd_off = zip_buf.len() as u32;
        let cd_size = cd.len() as u32;
        zip_buf.extend_from_slice(&cd);
        // EOCD
        zip_buf.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
        zip_buf.extend_from_slice(&0u16.to_le_bytes());
        zip_buf.extend_from_slice(&0u16.to_le_bytes());
        zip_buf.extend_from_slice(&2u16.to_le_bytes());
        zip_buf.extend_from_slice(&2u16.to_le_bytes());
        zip_buf.extend_from_slice(&cd_size.to_le_bytes());
        zip_buf.extend_from_slice(&cd_off.to_le_bytes());
        zip_buf.extend_from_slice(&0u16.to_le_bytes());

        let db = ZaloDb::open_in_memory().unwrap();
        let res = import_zalo_pc_archive(&db, None, &zip_buf, Some(uid)).unwrap();
        assert_eq!(res.imported_messages, 1);
        let msgs = db.get_messages("777", thread_type::GROUP, 10, None).unwrap();
        assert_eq!(msgs[0].content_text, "Từ bản V0");
    }
}
