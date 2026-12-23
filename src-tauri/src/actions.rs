use crate::models::WallpaperItem;
use crate::{desktop, library, thumbnail};
use crate::media::now_unix;
use crate::state::AppState;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// Starts the live wallpaper for a library entry. First sets its first frame as
/// the static Windows wallpaper (instant visual feedback), then hands the MP4
/// to the native playback thread.
pub fn apply_id(app: &AppHandle, id: &str) -> Result<crate::models::WallpaperStatus, String> {
    let state = app.state::<AppState>();
    let item = library::get(&state.library_dir, id)?;
    let video = library::video_path(&state.library_dir, id);
    if !video.is_file() {
        return Err("The video file is missing from the library".to_string());
    }

    let preview = PathBuf::from(&item.preview_path);
    if let Err(err) = desktop::set_wallpaper(&preview) {
        eprintln!("[tapeete] static wallpaper fallback failed: {err}");
    }

    let (target, fps, muted, volume) = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| "Configuration lock poisoned".to_string())?;
        (cfg.monitor.clone(), cfg.fps, cfg.muted, cfg.volume)
    };

    let status = state
        .controller
        .apply(id, video, target, fps, muted, volume)?;

    if let Ok(mut cfg) = state.config.lock() {
        cfg.last_wallpaper = Some(id.to_string());
        let snapshot = cfg.clone();
        drop(cfg);
        if let Err(err) = snapshot.save(&state.config_path) {
            eprintln!("[tapeete] could not persist last wallpaper: {err}");
        }
    }
    Ok(status)
}

/// Copies an MP4 into the managed library, extracts frame t=0 as preview.jpg,
/// instantly sets it as the static desktop wallpaper and optionally starts
/// live playback.
pub fn import_file(app: &AppHandle, source: &Path, apply: bool) -> Result<WallpaperItem, String> {
    import_file_named(app, source, apply, None)
}

/// Same import flow as [`import_file`], with an optional display title for
/// videos fetched from the Discover tab (their temporary file has no useful stem).
pub fn import_file_named(
    app: &AppHandle,
    source: &Path,
    apply: bool,
    title_override: Option<&str>,
) -> Result<WallpaperItem, String> {
    let state = app.state::<AppState>();

    let file_name = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "video.mp4".to_string());
    let extension = source
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if extension != "mp4" {
        return Err(format!(
            "\"{file_name}\" is not an .mp4 file. tapeete only plays MP4 videos."
        ));
    }
    if !source.is_file() {
        return Err(format!("File not found: {}", source.display()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    let dir = library::item_dir(&state.library_dir, &id);
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create library folder: {e}"))?;

    let video = dir.join("video.mp4");
    if let Err(err) = fs::copy(source, &video) {
        let _ = fs::remove_dir_all(&dir);
        return Err(format!("Could not copy the video into the library: {err}"));
    }

    let size_bytes = fs::metadata(&video).map(|m| m.len()).unwrap_or(0);
    let preview = dir.join("preview.jpg");

    let meta = match thumbnail::extract_first_frame(&video, &preview) {
        Ok(meta) => meta,
        Err(err) => {
            eprintln!("[tapeete] first-frame extraction failed: {err}");
            if let Err(placeholder_err) = thumbnail::write_placeholder(&preview) {
                let _ = fs::remove_dir_all(&dir);
                return Err(format!(
                    "Could not create a preview image ({err}; {placeholder_err})"
                ));
            }
            thumbnail::VideoMeta::default()
        }
    };

    let title = title_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            source
                .file_stem()
                .map(|s| s.to_string_lossy().trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| "Untitled video".to_string());

    let item = WallpaperItem {
        id: id.clone(),
        title,
        file_name,
        added_at: now_unix(),
        width: meta.width,
        height: meta.height,
        duration_ms: meta.duration_ms,
        fps: if meta.fps > 0.0 { meta.fps } else { 30.0 },
        size_bytes,
        preview_path: preview.to_string_lossy().to_string(),
    };

    if let Err(err) = library::write_meta(&state.library_dir, &item) {
        let _ = fs::remove_dir_all(&dir);
        return Err(err);
    }

    // Step 3 of the import flow: preview.jpg becomes the static wallpaper at once.
    if let Err(err) = desktop::set_wallpaper(&preview) {
        eprintln!("[tapeete] could not set preview as desktop wallpaper: {err}");
    }

    // Step 4: start live playback behind the icons.
    if apply {
        if let Err(err) = apply_id(app, &id) {
            eprintln!("[tapeete] imported, but live playback failed: {err}");
        }
    }

    Ok(item)
}

/// Advances to the next wallpaper in the library (used by the tray menu).
pub fn apply_next(app: &AppHandle) -> Result<crate::models::WallpaperStatus, String> {
    let state = app.state::<AppState>();
    let items = library::list(&state.library_dir);
    if items.is_empty() {
        return Err("Your library is empty. Import an MP4 first.".to_string());
    }
    let current = state.controller.status().active_id;
    let next_index = current
        .as_deref()
        .and_then(|id| items.iter().position(|item| item.id == id))
        .map(|index| (index + 1) % items.len())
        .unwrap_or(0);
    apply_id(app, &items[next_index].id)
}
