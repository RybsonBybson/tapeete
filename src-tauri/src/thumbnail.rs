use crate::media::{ensure_media_foundation, wide_null};
use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, Rgb, RgbImage};
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaType, IMFSample, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MF_SOURCE_READER_MEDIASOURCE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_PD_DURATION, MFMediaType_Video, MFVideoFormat_RGB32,
    MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromURL,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToUInt64;
use windows::core::PCWSTR;

#[derive(Debug, Clone, Copy, Default)]
pub struct VideoMeta {
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub fps: f32,
}

/// Decodes the frame at t=0 with Windows Media Foundation (hardware decoder when
/// available, SourceReader handles the conversion to RGB32) and writes a JPEG.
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
        if let Ok(duration) = reader.GetPresentationAttribute(
            MF_SOURCE_READER_MEDIASOURCE.0 as u32,
            &MF_PD_DURATION,
        ) {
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

        // --- Pull the first frame at t=0 ----------------------------------------
        let mut sample: Option<IMFSample> = None;
        for _ in 0..40 {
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
                .map_err(|e| format!("Could not read the first video frame: {e}"))?;
            if let Some(s) = next_sample {
                sample = Some(s);
                break;
            }
            if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                break;
            }
        }
        let sample = sample.ok_or_else(|| "No video frame could be decoded".to_string())?;

        let buffer = sample
            .ConvertToContiguousBuffer()
            .map_err(|e| format!("Contiguous buffer: {e}"))?;
        let width = meta.width as usize;
        let height = meta.height as usize;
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
            // Media Foundation RGB32 frames are BGRX. Rows are copied top-down into
            // the JPEG; only bottom-up surfaces (negative stride) are flipped
            // vertically. This keeps the preview upright for every source.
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
            write_jpeg(preview, &rgb, meta.width, meta.height)
        };
        let _ = buffer.Unlock();
        result?;
        Ok(meta)
    }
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
    writer.flush().map_err(|e| format!("Could not flush preview.jpg: {e}"))
}

/// Used when a video can be imported but its first frame cannot be decoded.
pub fn write_placeholder(preview: &Path) -> Result<(), String> {
    let img = RgbImage::from_fn(640, 360, |x, y| {
        // Solid flat tile with a subtle, non-gradient checker of two solid tones.
        let chequer = ((x / 40) + (y / 40)) % 2 == 0;
        if chequer {
            Rgb([18, 21, 29])
        } else {
            Rgb([23, 27, 38])
        }
    });
    write_jpeg(preview, img.as_raw(), 640, 360)
}


