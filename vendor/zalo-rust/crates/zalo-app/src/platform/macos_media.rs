use std::ffi::{CStr, CString};
use std::io::Read;
use std::os::raw::c_char;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone)]
pub struct DecodedVideoFrame {
    pub pts_ms: i64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[repr(C)]
struct ZaloMacVideoDecoder {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn zalo_macos_video_open(
        path_utf8: *const c_char,
        out_duration_ms: *mut i64,
        out_w: *mut u32,
        out_h: *mut u32,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> *mut ZaloMacVideoDecoder;
    fn zalo_macos_video_seek_ms(
        dec: *mut ZaloMacVideoDecoder,
        pos_ms: i64,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> i32;
    fn zalo_macos_video_read_next_frame(
        dec: *mut ZaloMacVideoDecoder,
        out_pts_ms: *mut i64,
        out_rgba: *mut *mut u8,
        out_len: *mut usize,
        out_w: *mut u32,
        out_h: *mut u32,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> i32;
    fn zalo_macos_video_close(dec: *mut ZaloMacVideoDecoder);
    fn zalo_macos_extract_audio_wav(
        path_utf8: *const c_char,
        out_wav: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn zalo_macos_free_buf(ptr: *mut u8);
    fn zalo_macos_ensure_av_permission(require_video: i32) -> i32;
    pub(crate) fn zalo_macos_voice_rec_start(
        out_path: *const c_char,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> *mut std::ffi::c_void;
    pub(crate) fn zalo_macos_voice_rec_pause(handle: *mut std::ffi::c_void);
    pub(crate) fn zalo_macos_voice_rec_resume(handle: *mut std::ffi::c_void) -> i32;
    pub(crate) fn zalo_macos_voice_rec_peak(handle: *mut std::ffi::c_void) -> f32;
    pub(crate) fn zalo_macos_voice_rec_stop(handle: *mut std::ffi::c_void) -> i64;
}

/// Checks and requests macOS Microphone (and optionally Camera) TCC permissions before starting a call.
pub fn ensure_call_av_permissions(require_video: bool) -> Result<(), String> {
    let rc = unsafe { zalo_macos_ensure_av_permission(i32::from(require_video)) };
    match rc {
        0 => Ok(()),
        -1 => {
            let _ = std::process::Command::new("open")
                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
                .spawn();
            Err("Vui lòng bật quyền Micro trong Cài đặt hệ thống -> Quyền riêng tư & Bảo mật -> Micro trước khi gọi.".to_string())
        }
        -2 => {
            let _ = std::process::Command::new("open")
                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Camera")
                .spawn();
            Err("Vui lòng bật quyền Camera trong Cài đặt hệ thống -> Quyền riêng tư & Bảo mật -> Camera trước khi gọi video.".to_string())
        }
        _ => Err("Không thể kiểm tra quyền Micro/Camera trên macOS.".to_string()),
    }
}

static SYMLINK_SEQ: AtomicU64 = AtomicU64::new(1);

fn infer_video_extension(path: &Path) -> &'static str {
    let mut head = [0u8; 16];
    let n = std::fs::File::open(path)
        .and_then(|mut f| f.read(&mut head))
        .unwrap_or(0);
    if n >= 12 && &head[4..8] == b"ftyp" {
        if &head[8..10] == b"qt" {
            return "mov";
        }
        return "mp4";
    }
    if n >= 4 && head[..4] == [0x1a, 0x45, 0xdf, 0xa3] {
        return "mkv";
    }
    if n >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"AVI " {
        return "avi";
    }
    "mp4"
}

struct AliasFile {
    path: PathBuf,
    cleanup: bool,
}

impl AliasFile {
    /// Ensures `AVURLAsset` always receives a path with a valid container extension
    /// even when `MediaCache` stores cached files under extensionless MD5 keys.
    fn resolve_for_avfoundation(orig: &Path) -> Result<Self, String> {
        if !orig.is_file() {
            return Err("Không tìm thấy tệp video trên máy.".to_string());
        }
        let has_known_ext = orig
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                matches!(
                    e.to_ascii_lowercase().as_str(),
                    "mp4" | "mov" | "m4v" | "3gp" | "m4a" | "mpv"
                )
            });
        if has_known_ext {
            return Ok(Self {
                path: orig.to_path_buf(),
                cleanup: false,
            });
        }

        let canon = std::fs::canonicalize(orig).unwrap_or_else(|_| orig.to_path_buf());
        let ext = infer_video_extension(&canon);
        let seq = SYMLINK_SEQ.fetch_add(1, Ordering::Relaxed);
        let link_path = std::env::temp_dir().join(format!(
            "zalo_mac_vid_{}_{}.{}",
            std::process::id(),
            seq,
            ext
        ));
        let _ = std::fs::remove_file(&link_path);
        std::os::unix::fs::symlink(&canon, &link_path)
            .map_err(|e| format!("Không tạo được liên kết tạm mở video: {e}"))?;
        Ok(Self {
            path: link_path,
            cleanup: true,
        })
    }
}

impl Drop for AliasFile {
    fn drop(&mut self) {
        if self.cleanup {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn c_err_to_string(buf: &[c_char]) -> String {
    let raw = unsafe { CStr::from_ptr(buf.as_ptr()) };
    let msg = raw.to_string_lossy().trim().to_string();
    if msg.is_empty() {
        "Không thể giải mã video trên macOS.".to_string()
    } else {
        msg
    }
}

pub struct VideoPlayerDecoder {
    raw: *mut ZaloMacVideoDecoder,
    _alias: AliasFile,
    duration_ms: i64,
    width: u32,
    height: u32,
}

unsafe impl Send for VideoPlayerDecoder {}

impl Drop for VideoPlayerDecoder {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe {
                zalo_macos_video_close(self.raw);
            }
            self.raw = std::ptr::null_mut();
        }
    }
}

impl VideoPlayerDecoder {
    pub fn open(path: &Path) -> Result<Self, String> {
        let alias = AliasFile::resolve_for_avfoundation(path)?;
        let c_path = CString::new(alias.path.to_string_lossy().as_bytes())
            .map_err(|_| "Đường dẫn video chứa ký tự không hợp lệ.".to_string())?;
        let mut duration_ms = 0i64;
        let mut width = 0u32;
        let mut height = 0u32;
        let mut err_buf = vec![0 as c_char; 512];
        let raw = unsafe {
            zalo_macos_video_open(
                c_path.as_ptr(),
                &mut duration_ms,
                &mut width,
                &mut height,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if raw.is_null() {
            return Err(c_err_to_string(&err_buf));
        }
        Ok(Self {
            raw,
            _alias: alias,
            duration_ms,
            width,
            height,
        })
    }

    pub fn duration_ms(&self) -> i64 {
        self.duration_ms
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn seek_ms(&mut self, pos_ms: i64) -> Result<(), String> {
        let mut err_buf = vec![0 as c_char; 512];
        let rc = unsafe {
            zalo_macos_video_seek_ms(self.raw, pos_ms, err_buf.as_mut_ptr(), err_buf.len())
        };
        if rc != 0 {
            return Err(c_err_to_string(&err_buf));
        }
        Ok(())
    }

    pub fn read_next_frame(&mut self) -> Result<Option<DecodedVideoFrame>, String> {
        let mut pts_ms = 0i64;
        let mut rgba_ptr: *mut u8 = std::ptr::null_mut();
        let mut rgba_len = 0usize;
        let mut width = self.width;
        let mut height = self.height;
        let mut err_buf = vec![0 as c_char; 512];
        let rc = unsafe {
            zalo_macos_video_read_next_frame(
                self.raw,
                &mut pts_ms,
                &mut rgba_ptr,
                &mut rgba_len,
                &mut width,
                &mut height,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if rc == 0 {
            return Ok(None);
        }
        if rc < 0 {
            return Err(c_err_to_string(&err_buf));
        }
        if rgba_ptr.is_null() || rgba_len == 0 {
            return Ok(None);
        }
        let rgba = unsafe {
            let slice = std::slice::from_raw_parts(rgba_ptr, rgba_len);
            let vec = slice.to_vec();
            zalo_macos_free_buf(rgba_ptr);
            vec
        };
        self.width = width;
        self.height = height;
        Ok(Some(DecodedVideoFrame {
            pts_ms,
            width,
            height,
            rgba,
        }))
    }
}

pub fn extract_video_audio_wav(path: &Path) -> Option<Vec<u8>> {
    let alias = AliasFile::resolve_for_avfoundation(path).ok()?;
    let c_path = CString::new(alias.path.to_string_lossy().as_bytes()).ok()?;
    let mut wav_ptr: *mut u8 = std::ptr::null_mut();
    let mut wav_len = 0usize;
    let rc = unsafe { zalo_macos_extract_audio_wav(c_path.as_ptr(), &mut wav_ptr, &mut wav_len) };
    if rc != 1 || wav_ptr.is_null() || wav_len <= 44 {
        if !wav_ptr.is_null() {
            unsafe { zalo_macos_free_buf(wav_ptr) };
        }
        return None;
    }
    let wav = unsafe {
        let slice = std::slice::from_raw_parts(wav_ptr, wav_len);
        let vec = slice.to_vec();
        zalo_macos_free_buf(wav_ptr);
        vec
    };
    Some(wav)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_video_returns_error_and_none_audio() {
        let missing = Path::new("/tmp/zalo_nonexistent_test_video_9999.mp4");
        assert!(VideoPlayerDecoder::open(missing).is_err());
        assert!(extract_video_audio_wav(missing).is_none());
    }

    #[test]
    fn decodes_mp4_and_extensionless_cached_mp4_on_macos() {
        let dir = std::env::temp_dir().join(format!("zalo_mac_vid_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mp4_path = dir.join("sample.mp4");
        let ffmpeg_bin = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "ffmpeg"]
            .into_iter()
            .find(|p| std::path::Path::new(p).is_file());
        if let Some(ffmpeg) = ffmpeg_bin {
            let ok = std::process::Command::new(ffmpeg)
                .args([
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=blue:s=160x120:d=0.6:r=15",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=0.6",
                    "-c:v",
                    "libx264",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:a",
                    "aac",
                    "-shortest",
                ])
                .arg(&mp4_path)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if ok {
                let mut dec = VideoPlayerDecoder::open(&mp4_path).expect("open sample.mp4");
                assert_eq!((dec.width(), dec.height()), (160, 120));
                assert!(dec.duration_ms() >= 400);
                let frame = dec
                    .read_next_frame()
                    .expect("read frame")
                    .expect("at least 1 video frame");
                assert_eq!(frame.rgba.len(), 160 * 120 * 4);
                dec.seek_ms(200).expect("seek to 200ms");
                assert!(dec.read_next_frame().expect("frame after seek").is_some());

                // Verify extensionless MediaCache file works identically!
                let cached_path = dir.join("d41d8cd98f00b204e9800998ecf8427e");
                std::fs::copy(&mp4_path, &cached_path).unwrap();
                let mut cached_dec =
                    VideoPlayerDecoder::open(&cached_path).expect("open extensionless cache");
                assert_eq!((cached_dec.width(), cached_dec.height()), (160, 120));
                assert!(cached_dec.read_next_frame().unwrap().is_some());

                let wav = extract_video_audio_wav(&cached_path).expect("extract wav audio");
                assert!(wav.starts_with(b"RIFF") && wav.len() > 44);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
