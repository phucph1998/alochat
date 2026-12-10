#import <AVFoundation/AVFoundation.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <Foundation/Foundation.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct ZaloMacVideoDecoder {
    CFTypeRef asset_ref;
    CFTypeRef track_ref;
    CFTypeRef reader_ref;
    CFTypeRef output_ref;
    uint32_t dec_w;
    uint32_t dec_h;
    uint32_t out_w;
    uint32_t out_h;
    int32_t rot_deg;
    int64_t duration_ms;
} ZaloMacVideoDecoder;

static void write_err(char *buf, size_t cap, NSString *msg) {
    if (!buf || cap == 0) {
        return;
    }
    const char *utf8 = msg ? [msg UTF8String] : "Unknown macOS AVFoundation error";
    if (!utf8) {
        utf8 = "Unknown macOS AVFoundation error";
    }
    snprintf(buf, cap, "%s", utf8);
}

static NSDictionary *make_video_output_settings(uint32_t dec_w, uint32_t dec_h) {
    return @{
        (id)kCVPixelBufferPixelFormatTypeKey : @(kCVPixelFormatType_32BGRA),
        (id)kCVPixelBufferWidthKey : @(dec_w),
        (id)kCVPixelBufferHeightKey : @(dec_h),
    };
}

static int32_t start_reader_from_ms(ZaloMacVideoDecoder *dec, int64_t pos_ms, char *err_buf, size_t err_cap) {
    AVAsset *asset = (__bridge AVAsset *)dec->asset_ref;
    AVAssetTrack *track = (__bridge AVAssetTrack *)dec->track_ref;
    if (!asset || !track) {
        write_err(err_buf, err_cap, @"AVAsset/AVAssetTrack không hợp lệ.");
        return -1;
    }

    if (dec->reader_ref) {
        AVAssetReader *old_reader = (__bridge AVAssetReader *)dec->reader_ref;
        [old_reader cancelReading];
        CFRelease(dec->reader_ref);
        dec->reader_ref = NULL;
    }
    if (dec->output_ref) {
        CFRelease(dec->output_ref);
        dec->output_ref = NULL;
    }

    NSError *err = nil;
    AVAssetReader *reader = [[AVAssetReader alloc] initWithAsset:asset error:&err];
    if (!reader) {
        write_err(err_buf, err_cap, err ? err.localizedDescription : @"Không khởi tạo được AVAssetReader.");
        return -1;
    }

    if (pos_ms > 0) {
        CMTime start = CMTimeMakeWithSeconds((double)pos_ms / 1000.0, 600);
        reader.timeRange = CMTimeRangeMake(start, kCMTimePositiveInfinity);
    }

    NSDictionary *settings = make_video_output_settings(dec->dec_w, dec->dec_h);
    AVAssetReaderTrackOutput *output =
        [[AVAssetReaderTrackOutput alloc] initWithTrack:track outputSettings:settings];
    output.alwaysCopiesSampleData = NO;
    if (![reader canAddOutput:output]) {
        write_err(err_buf, err_cap, @"AVAssetReader không hỗ trợ giải mã track video này.");
        return -1;
    }
    [reader addOutput:output];
    if (![reader startReading]) {
        NSError *rerr = reader.error;
        write_err(err_buf, err_cap, rerr ? rerr.localizedDescription : @"Không thể bắt đầu đọc luồng video.");
        return -1;
    }

    dec->reader_ref = (__bridge_retained CFTypeRef)reader;
    dec->output_ref = (__bridge_retained CFTypeRef)output;
    return 0;
}

ZaloMacVideoDecoder *zalo_macos_video_open(
    const char *path_utf8,
    int64_t *out_duration_ms,
    uint32_t *out_w,
    uint32_t *out_h,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!path_utf8 || path_utf8[0] == '\0') {
            write_err(err_buf, err_cap, @"Đường dẫn video rỗng.");
            return NULL;
        }
        NSString *ns_path = [NSString stringWithUTF8String:path_utf8];
        if (!ns_path || ![[NSFileManager defaultManager] fileExistsAtPath:ns_path]) {
            write_err(err_buf, err_cap, @"Không tìm thấy tệp video trên máy.");
            return NULL;
        }

        NSURL *url = [NSURL fileURLWithPath:ns_path];
        NSDictionary *opts = @{AVURLAssetPreferPreciseDurationAndTimingKey : @YES};
        AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:opts];
        if (!asset) {
            write_err(err_buf, err_cap, @"Không mở được tệp video bằng AVURLAsset.");
            return NULL;
        }

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
        NSArray<AVAssetTrack *> *video_tracks = [asset tracksWithMediaType:AVMediaTypeVideo];
#pragma clang diagnostic pop
        if (!video_tracks || video_tracks.count == 0) {
            write_err(err_buf, err_cap, @"Tệp không chứa luồng video hợp lệ.");
            return NULL;
        }
        AVAssetTrack *track = video_tracks[0];

        CGSize nat = track.naturalSize;
        uint32_t raw_w = (nat.width > 1.0) ? (uint32_t)llround(nat.width) : 0;
        uint32_t raw_h = (nat.height > 1.0) ? (uint32_t)llround(nat.height) : 0;
        if (raw_w == 0 || raw_h == 0) {
            write_err(err_buf, err_cap, @"Kích thước khung hình video không hợp lệ.");
            return NULL;
        }

        // Clamp decoded dimensions to max 1280px edge while keeping even numbers for smooth software upload.
        uint32_t dec_w = raw_w;
        uint32_t dec_h = raw_h;
        uint32_t max_edge = dec_w > dec_h ? dec_w : dec_h;
        if (max_edge > 1280) {
            double scale = 1280.0 / (double)max_edge;
            dec_w = (uint32_t)llround((double)dec_w * scale);
            dec_h = (uint32_t)llround((double)dec_h * scale);
        }
        dec_w = (dec_w / 2) * 2;
        dec_h = (dec_h / 2) * 2;
        if (dec_w < 2) dec_w = 2;
        if (dec_h < 2) dec_h = 2;

        CGAffineTransform t = track.preferredTransform;
        double rad = atan2((double)t.b, (double)t.a);
        int deg = (int)llround(rad * 180.0 / M_PI);
        deg = ((deg % 360) + 360) % 360;
        if (deg >= 45 && deg < 135) {
            deg = 90;
        } else if (deg >= 135 && deg < 225) {
            deg = 180;
        } else if (deg >= 225 && deg < 315) {
            deg = 270;
        } else {
            deg = 0;
        }

        uint32_t disp_w = (deg == 90 || deg == 270) ? dec_h : dec_w;
        uint32_t disp_h = (deg == 90 || deg == 270) ? dec_w : dec_h;

        CMTime dur = asset.duration;
        int64_t duration_ms = 0;
        if (CMTIME_IS_NUMERIC(dur)) {
            double secs = CMTimeGetSeconds(dur);
            if (isfinite(secs) && secs > 0.0) {
                duration_ms = (int64_t)llround(secs * 1000.0);
            }
        }

        ZaloMacVideoDecoder *dec = (ZaloMacVideoDecoder *)calloc(1, sizeof(ZaloMacVideoDecoder));
        if (!dec) {
            write_err(err_buf, err_cap, @"Hết bộ nhớ khi mở bộ giải mã video.");
            return NULL;
        }
        dec->asset_ref = (__bridge_retained CFTypeRef)asset;
        dec->track_ref = (__bridge_retained CFTypeRef)track;
        dec->dec_w = dec_w;
        dec->dec_h = dec_h;
        dec->out_w = disp_w;
        dec->out_h = disp_h;
        dec->rot_deg = deg;
        dec->duration_ms = duration_ms;

        if (start_reader_from_ms(dec, 0, err_buf, err_cap) != 0) {
            CFRelease(dec->track_ref);
            CFRelease(dec->asset_ref);
            free(dec);
            return NULL;
        }

        if (out_duration_ms) *out_duration_ms = duration_ms;
        if (out_w) *out_w = disp_w;
        if (out_h) *out_h = disp_h;
        return dec;
    }
}

int32_t zalo_macos_video_seek_ms(ZaloMacVideoDecoder *dec, int64_t pos_ms, char *err_buf, size_t err_cap) {
    if (!dec) {
        return -1;
    }
    @autoreleasepool {
        return start_reader_from_ms(dec, pos_ms < 0 ? 0 : pos_ms, err_buf, err_cap);
    }
}

int32_t zalo_macos_video_read_next_frame(
    ZaloMacVideoDecoder *dec,
    int64_t *out_pts_ms,
    uint8_t **out_rgba,
    size_t *out_len,
    uint32_t *out_w,
    uint32_t *out_h,
    char *err_buf,
    size_t err_cap
) {
    if (!dec || !dec->output_ref || !dec->reader_ref) {
        return -1;
    }
    @autoreleasepool {
        AVAssetReader *reader = (__bridge AVAssetReader *)dec->reader_ref;
        AVAssetReaderTrackOutput *output = (__bridge AVAssetReaderTrackOutput *)dec->output_ref;

        for (;;) {
            CMSampleBufferRef sample = [output copyNextSampleBuffer];
            if (!sample) {
                if (reader.status == AVAssetReaderStatusFailed) {
                    NSError *err = reader.error;
                    write_err(err_buf, err_cap, err ? err.localizedDescription : @"Lỗi giải mã khung hình video.");
                    return -1;
                }
                return 0; // EOF
            }

            CVImageBufferRef img = CMSampleBufferGetImageBuffer(sample);
            if (!img) {
                CFRelease(sample);
                continue;
            }

            CMTime pts = CMSampleBufferGetPresentationTimeStamp(sample);
            int64_t pts_ms = 0;
            if (CMTIME_IS_NUMERIC(pts)) {
                double s = CMTimeGetSeconds(pts);
                if (isfinite(s) && s >= 0.0) {
                    pts_ms = (int64_t)llround(s * 1000.0);
                }
            }

            CVPixelBufferLockBaseAddress(img, kCVPixelBufferLock_ReadOnly);
            size_t src_w = CVPixelBufferGetWidth(img);
            size_t src_h = CVPixelBufferGetHeight(img);
            size_t bpr = CVPixelBufferGetBytesPerRow(img);
            const uint8_t *base = (const uint8_t *)CVPixelBufferGetBaseAddress(img);

            if (!base || src_w == 0 || src_h == 0) {
                CVPixelBufferUnlockBaseAddress(img, kCVPixelBufferLock_ReadOnly);
                CFRelease(sample);
                continue;
            }

            uint32_t dst_w = (dec->rot_deg == 90 || dec->rot_deg == 270) ? (uint32_t)src_h : (uint32_t)src_w;
            uint32_t dst_h = (dec->rot_deg == 90 || dec->rot_deg == 270) ? (uint32_t)src_w : (uint32_t)src_h;
            size_t buf_len = (size_t)dst_w * (size_t)dst_h * 4;
            uint8_t *rgba = (uint8_t *)malloc(buf_len);
            if (!rgba) {
                CVPixelBufferUnlockBaseAddress(img, kCVPixelBufferLock_ReadOnly);
                CFRelease(sample);
                write_err(err_buf, err_cap, @"Hết bộ nhớ khung hình video.");
                return -1;
            }

            if (dec->rot_deg == 0) {
                for (size_t y = 0; y < src_h; y++) {
                    const uint8_t *src_row = base + y * bpr;
                    uint8_t *dst_row = rgba + y * (size_t)dst_w * 4;
                    for (size_t x = 0; x < src_w; x++) {
                        size_t i = x * 4;
                        dst_row[i] = src_row[i + 2];
                        dst_row[i + 1] = src_row[i + 1];
                        dst_row[i + 2] = src_row[i];
                        dst_row[i + 3] = 255;
                    }
                }
            } else if (dec->rot_deg == 90) {
                for (size_t y = 0; y < src_h; y++) {
                    const uint8_t *src_row = base + y * bpr;
                    size_t dx = src_h - 1 - y;
                    for (size_t x = 0; x < src_w; x++) {
                        size_t dy = x;
                        size_t si = x * 4;
                        size_t di = (dy * (size_t)dst_w + dx) * 4;
                        rgba[di] = src_row[si + 2];
                        rgba[di + 1] = src_row[si + 1];
                        rgba[di + 2] = src_row[si];
                        rgba[di + 3] = 255;
                    }
                }
            } else if (dec->rot_deg == 180) {
                for (size_t y = 0; y < src_h; y++) {
                    const uint8_t *src_row = base + y * bpr;
                    size_t dy = src_h - 1 - y;
                    uint8_t *dst_row = rgba + dy * (size_t)dst_w * 4;
                    for (size_t x = 0; x < src_w; x++) {
                        size_t dx = src_w - 1 - x;
                        size_t si = x * 4;
                        size_t di = dx * 4;
                        dst_row[di] = src_row[si + 2];
                        dst_row[di + 1] = src_row[si + 1];
                        dst_row[di + 2] = src_row[si];
                        dst_row[di + 3] = 255;
                    }
                }
            } else { // 270
                for (size_t y = 0; y < src_h; y++) {
                    const uint8_t *src_row = base + y * bpr;
                    size_t dx = y;
                    for (size_t x = 0; x < src_w; x++) {
                        size_t dy = src_w - 1 - x;
                        size_t si = x * 4;
                        size_t di = (dy * (size_t)dst_w + dx) * 4;
                        rgba[di] = src_row[si + 2];
                        rgba[di + 1] = src_row[si + 1];
                        rgba[di + 2] = src_row[si];
                        rgba[di + 3] = 255;
                    }
                }
            }

            CVPixelBufferUnlockBaseAddress(img, kCVPixelBufferLock_ReadOnly);
            CFRelease(sample);

            dec->out_w = dst_w;
            dec->out_h = dst_h;
            if (out_pts_ms) *out_pts_ms = pts_ms;
            if (out_rgba) *out_rgba = rgba;
            if (out_len) *out_len = buf_len;
            if (out_w) *out_w = dst_w;
            if (out_h) *out_h = dst_h;
            return 1;
        }
    }
}

void zalo_macos_video_close(ZaloMacVideoDecoder *dec) {
    if (!dec) {
        return;
    }
    @autoreleasepool {
        if (dec->reader_ref) {
            AVAssetReader *reader = (__bridge AVAssetReader *)dec->reader_ref;
            [reader cancelReading];
            CFRelease(dec->reader_ref);
        }
        if (dec->output_ref) {
            CFRelease(dec->output_ref);
        }
        if (dec->track_ref) {
            CFRelease(dec->track_ref);
        }
        if (dec->asset_ref) {
            CFRelease(dec->asset_ref);
        }
        free(dec);
    }
}

int32_t zalo_macos_extract_audio_wav(const char *path_utf8, uint8_t **out_wav, size_t *out_len) {
    if (!path_utf8 || !out_wav || !out_len) {
        return -1;
    }
    *out_wav = NULL;
    *out_len = 0;
    @autoreleasepool {
        NSString *ns_path = [NSString stringWithUTF8String:path_utf8];
        if (!ns_path || ![[NSFileManager defaultManager] fileExistsAtPath:ns_path]) {
            return -1;
        }
        NSURL *url = [NSURL fileURLWithPath:ns_path];
        AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:@{AVURLAssetPreferPreciseDurationAndTimingKey : @YES}];
        if (!asset) {
            return -1;
        }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
        NSArray<AVAssetTrack *> *audio_tracks = [asset tracksWithMediaType:AVMediaTypeAudio];
#pragma clang diagnostic pop
        if (!audio_tracks || audio_tracks.count == 0) {
            return 0;
        }
        NSError *err = nil;
        AVAssetReader *reader = [[AVAssetReader alloc] initWithAsset:asset error:&err];
        if (!reader) {
            return -1;
        }
        NSDictionary *audio_settings = @{
            AVFormatIDKey : @(kAudioFormatLinearPCM),
            AVSampleRateKey : @44100,
            AVNumberOfChannelsKey : @2,
            AVLinearPCMBitDepthKey : @16,
            AVLinearPCMIsFloatKey : @NO,
            AVLinearPCMIsBigEndianKey : @NO,
            AVLinearPCMIsNonInterleaved : @NO,
        };
        AVAssetReaderTrackOutput *output =
            [[AVAssetReaderTrackOutput alloc] initWithTrack:audio_tracks[0] outputSettings:audio_settings];
        output.alwaysCopiesSampleData = NO;
        if (![reader canAddOutput:output]) {
            return -1;
        }
        [reader addOutput:output];
        if (![reader startReading]) {
            return -1;
        }

        // Standard 44-byte WAV header + capped PCM data (up to 128 MB)
        const size_t max_pcm = 128 * 1024 * 1024;
        NSMutableData *wav = [[NSMutableData alloc] initWithLength:44];
        for (;;) {
            CMSampleBufferRef sample = [output copyNextSampleBuffer];
            if (!sample) {
                break;
            }
            CMBlockBufferRef block = CMSampleBufferGetDataBuffer(sample);
            if (block) {
                size_t total_len = 0;
                char *data_ptr = NULL;
                if (CMBlockBufferGetDataPointer(block, 0, NULL, &total_len, &data_ptr) == noErr
                    && data_ptr && total_len > 0) {
                    size_t cur_pcm = wav.length - 44;
                    if (cur_pcm < max_pcm) {
                        size_t take = total_len;
                        if (cur_pcm + take > max_pcm) {
                            take = max_pcm - cur_pcm;
                        }
                        [wav appendBytes:data_ptr length:take];
                    }
                }
            }
            CFRelease(sample);
            if (wav.length - 44 >= max_pcm) {
                break;
            }
        }
        [reader cancelReading];

        if (wav.length <= 44) {
            return 0;
        }

        uint32_t data_size = (uint32_t)(wav.length - 44);
        uint32_t riff_size = data_size + 36;
        uint32_t sample_rate = 44100;
        uint16_t channels = 2;
        uint16_t bits = 16;
        uint32_t byte_rate = sample_rate * channels * (bits / 8);
        uint16_t block_align = channels * (bits / 8);
        uint32_t fmt_chunk_size = 16;
        uint16_t audio_fmt = 1;

        uint8_t hdr[44];
        memcpy(hdr + 0, "RIFF", 4);
        memcpy(hdr + 4, &riff_size, 4);
        memcpy(hdr + 8, "WAVE", 4);
        memcpy(hdr + 12, "fmt ", 4);
        memcpy(hdr + 16, &fmt_chunk_size, 4);
        memcpy(hdr + 20, &audio_fmt, 2);
        memcpy(hdr + 22, &channels, 2);
        memcpy(hdr + 24, &sample_rate, 4);
        memcpy(hdr + 28, &byte_rate, 4);
        memcpy(hdr + 32, &block_align, 2);
        memcpy(hdr + 34, &bits, 2);
        memcpy(hdr + 36, "data", 4);
        memcpy(hdr + 40, &data_size, 4);
        [wav replaceBytesInRange:NSMakeRange(0, 44) withBytes:hdr];

        uint8_t *buf = (uint8_t *)malloc(wav.length);
        if (!buf) {
            return -1;
        }
        memcpy(buf, wav.bytes, wav.length);
        *out_wav = buf;
        *out_len = wav.length;
        return 1;
    }
}

void zalo_macos_free_buf(uint8_t *ptr) {
    free(ptr);
}

static int32_t check_or_request_media_type(AVMediaType media_type) {
    AVAuthorizationStatus status = [AVCaptureDevice authorizationStatusForMediaType:media_type];
    if (status == AVAuthorizationStatusAuthorized) {
        return 1;
    }
    if (status == AVAuthorizationStatusNotDetermined) {
        __block BOOL granted = NO;
        dispatch_semaphore_t sem = dispatch_semaphore_create(0);
        [AVCaptureDevice requestAccessForMediaType:media_type completionHandler:^(BOOL ok) {
            granted = ok;
            dispatch_semaphore_signal(sem);
        }];
        dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(120 * NSEC_PER_SEC)));
        return granted ? 1 : 0;
    }
    return 0;
}

int32_t zalo_macos_ensure_av_permission(int32_t require_video) {
    @autoreleasepool {
        if (!check_or_request_media_type(AVMediaTypeAudio)) {
            return -1;
        }
        if (require_video != 0 && !check_or_request_media_type(AVMediaTypeVideo)) {
            return -2;
        }
        return 0;
    }
}

static void rec_set_err(char *err_buf, size_t err_cap, const char *msg) {
    if (err_buf && err_cap > 0) {
        snprintf(err_buf, err_cap, "%s", msg ? msg : "");
    }
}

void *zalo_macos_voice_rec_start(const char *out_path, char *err_buf, size_t err_cap) {
    @autoreleasepool {
        if (!out_path) {
            rec_set_err(err_buf, err_cap, "Đường dẫn ghi âm không hợp lệ");
            return NULL;
        }
        if (!check_or_request_media_type(AVMediaTypeAudio)) {
            rec_set_err(err_buf, err_cap, "Chưa được cấp quyền Microphone trong System Settings → Privacy & Security.");
            return NULL;
        }
        NSString *path = [NSString stringWithUTF8String:out_path];
        NSURL *url = [NSURL fileURLWithPath:path];
        NSDictionary *settings = @{
            AVFormatIDKey: @(kAudioFormatMPEG4AAC),
            AVSampleRateKey: @(44100.0),
            AVNumberOfChannelsKey: @(1),
            AVEncoderBitRateKey: @(64000),
            AVEncoderAudioQualityKey: @(AVAudioQualityMedium)
        };
        NSError *err = nil;
        AVAudioRecorder *rec = [[AVAudioRecorder alloc] initWithURL:url settings:settings error:&err];
        if (!rec || err) {
            NSString *msg = err ? err.localizedDescription : @"Không khởi tạo được bộ ghi âm";
            rec_set_err(err_buf, err_cap, msg.UTF8String);
            return NULL;
        }
        rec.meteringEnabled = YES;
        if (![rec prepareToRecord] || ![rec record]) {
            rec_set_err(err_buf, err_cap, "Không thể bắt đầu ghi âm từ micro");
            return NULL;
        }
        return (void *)CFBridgingRetain(rec);
    }
}

void zalo_macos_voice_rec_pause(void *handle) {
    if (!handle) return;
    @autoreleasepool {
        AVAudioRecorder *rec = (__bridge AVAudioRecorder *)handle;
        [rec pause];
    }
}

int32_t zalo_macos_voice_rec_resume(void *handle) {
    if (!handle) return -1;
    @autoreleasepool {
        AVAudioRecorder *rec = (__bridge AVAudioRecorder *)handle;
        return [rec record] ? 0 : -1;
    }
}

float zalo_macos_voice_rec_peak(void *handle) {
    if (!handle) return 0.0f;
    @autoreleasepool {
        AVAudioRecorder *rec = (__bridge AVAudioRecorder *)handle;
        [rec updateMeters];
        float db = [rec averagePowerForChannel:0];
        if (db < -60.0f) return 0.0f;
        if (db >= 0.0f) return 1.0f;
        return powf(10.0f, db / 20.0f);
    }
}

int64_t zalo_macos_voice_rec_stop(void *handle) {
    if (!handle) return 0;
    @autoreleasepool {
        AVAudioRecorder *rec = (AVAudioRecorder *)CFBridgingRelease(handle);
        NSTimeInterval cur = rec.currentTime;
        [rec stop];
        return (int64_t)(cur * 1000.0);
    }
}
