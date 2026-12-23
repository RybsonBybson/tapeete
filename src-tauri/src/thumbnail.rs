use crate::media::{ensure_media_foundation, wide_null};
use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, Rgb, RgbImage};
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaType, IMFSample, IMFSourceReader, MFCreateAttributes, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Video, MFP_POSITIONTYPE_100NS, MFVideoFormat_RGB32,
    MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
    MF_PD_DURATION, MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READER_MEDIASOURCE,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantToUInt64, PROPVARIANT};
use windows::Win32::System::Variant::VT_I8;

#[derive(Debug, Clone, Copy, Default)]
pub struct VideoMeta {
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub fps: f32,
}

/// Extracts a preview JPEG with Windows Media Foundation (hardware decoder when
/// available, SourceReader handles the conversion to RGB32).
///
/// The opening frame of a clip is often black, white or a single flat colour
/// (encoder warm-up, fade-in, blank leader). When that happens the reader seeks
/// a few seconds forward and uses the first frame that actually contains an
/// image, so the static wallpaper and library tile never show a black square.
/// No ffmpeg, no external process, no temp files.
pub fn extract_first_frame(video: &Path, preview: &Path) -> Result<VideoMeta, String> {
    ensure_media_foundation()?;
    let url = wide_null(video.as_os_str());

    unsafe {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 1).map_err(|e| format!("MFCreateAttributes: {e}"))?;
        let attrs = attrs.ok_or_else(|| "MFCreateAttributes returned no object".to_string())?;
        attrs
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(|e| format!("Source reader attributes: {e}"))?;

        let reader = MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()), &attrs)
            .map_err(|e| format!("Could not open the video with Media Foundation: {e}"))?;

        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

        // --- Metadata from the native stream ------------------------------------
        let mut meta = VideoMeta {
            fps: 30.0,
            ..Default::default()
        };
        if let Ok(native) = reader.GetNativeMediaType(stream, 0) {
            if let Ok(frame_size) = native.GetUINT64(&MF_MT_FRAME_SIZE) {
                meta.width = (frame_size >> 32) as u32;
                meta.height = (frame_size & 0xFFFF_FFFF) as u32;
            }
            if let Ok(rate) = native.GetUINT64(&MF_MT_FRAME_RATE) {
                let num = (rate >> 32) as u32;
                let den = (rate & 0xFFFF_FFFF) as u32;
                if den > 0 && num > 0 {
                    meta.fps = num as f32 / den as f32;
                }
            }
        }
        if let Ok(duration) =
            reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
        {
            if let Ok(hundred_ns) = PropVariantToUInt64(&duration) {
                meta.duration_ms = hundred_ns / 10_000;
            }
        }

        // --- Request RGB32 output so Media Foundation inserts the colour converter -
        let out_type: IMFMediaType =
            MFCreateMediaType().map_err(|e| format!("MFCreateMediaType: {e}"))?;
        out_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|e| format!("Output major type: {e}"))?;
        out_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(|e| format!("Output subtype: {e}"))?;
        reader
            .SetCurrentMediaType(stream, None, &out_type)
            .map_err(|e| format!("Unsupported video stream (RGB32 conversion failed): {e}"))?;

        let current = reader
            .GetCurrentMediaType(stream)
            .map_err(|e| format!("Current media type: {e}"))?;
        if let Ok(frame_size) = current.GetUINT64(&MF_MT_FRAME_SIZE) {
            let w = (frame_size >> 32) as u32;
            let h = (frame_size & 0xFFFF_FFFF) as u32;
            if w > 0 && h > 0 {
                meta.width = w;
                meta.height = h;
            }
        }
        if meta.width == 0 || meta.height == 0 {
            return Err("The file has no decodable video stream".to_string());
        }

        // Fix for the classic "first frame is upside down" bug: an RGB32 surface
        // can be stored top-down or bottom-up. Per MF_MT_DEFAULT_STRIDE the stride
        // is positive for top-down images and negative for bottom-up ones, so only
        // flip when the buffer really is bottom-up. When the attribute is missing we
        // assume top-down, matching MFGetAttributeUINT32(pType, MF_MT_DEFAULT_STRIDE, 1).
        let bottom_up = current
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map(|stride| (stride as i32) < 0)
            .unwrap_or(false);

        let width = meta.width as usize;
        let height = meta.height as usize;

        // Candidate timestamps (ms): start, then the points where a fade-in or
        // blank leader has normally finished. Capped to the real clip length.
        let duration_ms = meta.duration_ms;
        let max_scan_ms = if duration_ms > 0 {
            duration_ms.saturating_sub(250).min(9_000)
        } else {
            9_000
        };
        let mut timestamps = vec![0u64];
        for t in [350u64, 700, 1100, 1600, 2200, 3000, 4000, 5500, 7500, 9000] {
            if t <= max_scan_ms {
                timestamps.push(t);
            }
        }

        let mut chosen: Option<Vec<u8>> = None;
        let mut best: Option<(f32, Vec<u8>)> = None;

        for t in timestamps {
            if t > 0 {
                let position = i8_propvariant((t * 10_000) as i64);
                if reader
                    .SetCurrentPosition(&MFP_POSITIONTYPE_100NS, &position)
                    .is_err()
                {
                    break;
                }
            }
            let min_timestamp = (t * 10_000) as i64;
            let frame = match decode_next_sample(
                &reader,
                stream,
                width,
                height,
                bottom_up,
                min_timestamp,
            ) {
                Ok(Some(frame)) => frame,
                Ok(None) => break,
                Err(error) => return Err(error),
            };
            let (score, unusable) = frame_quality(&frame, width, height);
            if best.as_ref().is_none_or(|(best_score, _)| score > *best_score) {
                best = Some((score, frame.clone()));
            }
            if !unusable {
                chosen = Some(frame);
                break;
            }
        }

        let rgb = chosen
            .or_else(|| best.map(|(_, frame)| frame))
            .ok_or_else(|| "No video frame could be decoded".to_string())?;
        write_jpeg(preview, &rgb, meta.width, meta.height)?;
        Ok(meta)
    }
}

/// Reads forward from the current position until a frame at or after
/// `min_timestamp` (100 ns units) is returned, then converts it to RGB24.
unsafe fn decode_next_sample(
    reader: &IMFSourceReader,
    stream: u32,
    width: usize,
    height: usize,
    bottom_up: bool,
    min_timestamp: i64,
) -> Result<Option<Vec<u8>>, String> {
    unsafe {
        for _ in 0..240 {
            let mut actual_stream = 0u32;
            let mut flags = 0u32;
            let mut timestamp = 0i64;
            let mut next_sample: Option<IMFSample> = None;
            reader
                .ReadSample(
                    stream,
                    0,
                    Some(&mut actual_stream),
                    Some(&mut flags),
                    Some(&mut timestamp),
                    Some(&mut next_sample),
                )
                .map_err(|e| format!("Could not read a video frame: {e}"))?;

            if let Some(sample) = next_sample {
                if timestamp < min_timestamp {
                    continue;
                }
                return convert_sample(&sample, width, height, bottom_up).map(Some);
            }
            if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                return Ok(None);
            }
        }
        Ok(None)
    }
}

/// Converts a decoded BGRX sample into tightly packed RGB24 rows.
unsafe fn convert_sample(
    sample: &IMFSample,
    width: usize,
    height: usize,
    bottom_up: bool,
) -> Result<Vec<u8>, String> {
    unsafe {
        let buffer = sample
            .ConvertToContiguousBuffer()
            .map_err(|e| format!("Contiguous buffer: {e}"))?;
        let stride = width * 4;
        let mut raw: *mut u8 = std::ptr::null_mut();
        let mut max_len = 0u32;
        let mut cur_len = 0u32;
        buffer
            .Lock(&mut raw, Some(&mut max_len), Some(&mut cur_len))
            .map_err(|e| format!("Could not lock the decoded frame: {e}"))?;

        let result = if raw.is_null() || (cur_len as usize) < stride * height {
            Err("Decoded frame buffer has an unexpected size".to_string())
        } else {
            let src = std::slice::from_raw_parts(raw, stride * height);
            let mut rgb = vec![0u8; width * height * 3];
            // Media Foundation RGB32 frames are BGRX. Rows are copied top-down
            // into the JPEG; only bottom-up surfaces are flipped vertically.
            for y in 0..height {
                let src_row = if bottom_up {
                    (height - 1 - y) * stride
                } else {
                    y * stride
                };
                let dst_row = y * width * 3;
                for x in 0..width {
                    let s = src_row + x * 4;
                    let d = dst_row + x * 3;
                    rgb[d] = src[s + 2];
                    rgb[d + 1] = src[s + 1];
                    rgb[d + 2] = src[s];
                }
            }
            Ok(rgb)
        };
        let _ = buffer.Unlock();
        result
    }
}

/// Rough "is this a real picture?" score. Sampled pixels only, so it stays cheap
/// even for 4K clips. Frames that are almost entirely black, almost entirely
/// white or a single flat colour are rejected as preview candidates.
fn frame_quality(rgb: &[u8], width: usize, height: usize) -> (f32, bool) {
    let step = 4usize;
    let mut count = 0u64;
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut near_black = 0u64;
    let mut near_white = 0u64;

    let mut y = 0usize;
    while y < height {
        let mut x = 0usize;
        while x < width {
            let i = (y * width + x) * 3;
            let r = rgb[i] as f64;
            let g = rgb[i + 1] as f64;
            let b = rgb[i + 2] as f64;
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            sum += luma;
            sum_sq += luma * luma;
            if luma < 14.0 {
                near_black += 1;
            }
            if luma > 242.0 {
                near_white += 1;
            }
            count += 1;
            x += step;
        }
        y += step;
    }

    if count == 0 {
        return (0.0, true);
    }
    let n = count as f64;
    let mean = sum / n;
    let variance = (sum_sq / n - mean * mean).max(0.0);
    let black_ratio = near_black as f64 / n;
    let white_ratio = near_white as f64 / n;
    let unusable = black_ratio > 0.90 || white_ratio > 0.94 || variance < 4.0;
    let score = (variance + mean * 0.25) as f32;
    (score, unusable)
}

fn i8_propvariant(value: i64) -> PROPVARIANT {
    let mut pv = PROPVARIANT::default();
    unsafe {
        let inner = &mut *pv.Anonymous.Anonymous;
        inner.vt = VT_I8;
        inner.Anonymous.hVal = value;
    }
    pv
}

fn write_jpeg(path: &Path, rgb: &[u8], width: u32, height: u32) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("Could not create preview.jpg: {e}"))?;
    let mut writer = BufWriter::new(file);
    {
        let mut encoder = JpegEncoder::new_with_quality(&mut writer, 88);
        encoder
            .encode(rgb, width, height, ExtendedColorType::Rgb8)
            .map_err(|e| format!("JPEG encode failed: {e}"))?;
    }
    use std::io::Write;
    writer
        .flush()
        .map_err(|e| format!("Could not flush preview.jpg: {e}"))
}

/// Used when a video can be imported but no frame can be decoded.
pub fn write_placeholder(preview: &Path) -> Result<(), String> {
    let img = RgbImage::from_fn(640, 360, |x, y| {
        // Flat two-tone checker, no gradients.
        let chequer = ((x / 40) + (y / 40)) % 2 == 0;
        if chequer {
            Rgb([20, 21, 25])
        } else {
            Rgb([27, 28, 34])
        }
    });
    write_jpeg(preview, img.as_raw(), 640, 360)
}
