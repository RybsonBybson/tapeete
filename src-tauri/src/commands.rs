use crate::discover::DiscoverItem;
use crate::models::{AppInfo, MonitorInfo, WallpaperItem, WallpaperStatus};
use crate::state::{AppState, apply_auto_pauses};
use crate::{actions, config::AppConfig, discover, library, monitors};
use std::path::Path;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub async fn get_library(app: AppHandle) -> Result<Vec<WallpaperItem>, String> {
    let state = app.state::<AppState>();
    Ok(library::list(&state.library_dir))
}

#[tauri::command]
pub async fn import_mp4(app: AppHandle, path: String, apply: bool) -> Result<WallpaperItem, String> {
    tauri::async_runtime::spawn_blocking(move || actions::import_file(&app, Path::new(&path), apply))
        .await
        .map_err(|e| format!("Import task failed: {e}"))?
}

#[tauri::command]
pub async fn remove_wallpaper(app: AppHandle, id: String) -> Result<WallpaperStatus, String> {
    let state = app.state::<AppState>();
    let was_active = state.controller.status().active_id.as_deref() == Some(id.as_str());
    if was_active {
        let _ = state.controller.stop();
    }
    library::remove(&state.library_dir, &id)?;
    if was_active {
        let items = library::list(&state.library_dir);
        if let Some(next) = items.first() {
            if let Err(err) = actions::apply_id(&app, &next.id) {
                eprintln!("[tapeete] could not auto-apply next wallpaper: {err}");
            }
        }
    }
    Ok(state.controller.status())
}

#[tauri::command]
pub async fn apply_wallpaper(app: AppHandle, id: String) -> Result<WallpaperStatus, String> {
    actions::apply_id(&app, &id)
}

#[tauri::command]
pub async fn stop_wallpaper(app: AppHandle) -> Result<WallpaperStatus, String> {
    app.state::<AppState>().controller.stop()
}

#[tauri::command]
pub async fn pause_wallpaper(app: AppHandle) -> Result<WallpaperStatus, String> {
    app.state::<AppState>().controller.pause()
}

#[tauri::command]
pub async fn resume_wallpaper(app: AppHandle) -> Result<WallpaperStatus, String> {
    app.state::<AppState>().controller.resume()
}

#[tauri::command]
pub async fn toggle_wallpaper(app: AppHandle) -> Result<WallpaperStatus, String> {
    let state = app.state::<AppState>();
    if state.controller.status().user_paused {
        state.controller.resume()
    } else {
        state.controller.pause()
    }
}

#[tauri::command]
pub async fn apply_next(app: AppHandle) -> Result<WallpaperStatus, String> {
    actions::apply_next(&app)
}

#[tauri::command]
pub async fn get_config(app: AppHandle) -> Result<AppConfig, String> {
    let state = app.state::<AppState>();
    state
        .config
        .lock()
        .map(|c| c.clone())
        .map_err(|_| "Configuration lock poisoned".to_string())
}

#[tauri::command]
pub async fn update_config(app: AppHandle, mut config: AppConfig) -> Result<AppConfig, String> {
    let state = app.state::<AppState>();
    config.sanitize();

    let previous = state
        .config
        .lock()
        .map(|c| c.clone())
        .map_err(|_| "Configuration lock poisoned".to_string())?;

    // lastWallpaper is owned by the backend (updated on every successful
    // apply); never let a stale frontend copy overwrite it.
    config.last_wallpaper = previous.last_wallpaper.clone();

    // 1. Apply the autostart change first so a failure never leaves the saved
    //    config out of sync with the registry.
    if previous.autostart != config.autostart {
        let autolaunch = app.autolaunch();
        let result = if config.autostart {
            autolaunch.enable()
        } else {
            autolaunch.disable()
        };
        if let Err(err) = result {
            return Err(format!("Could not update Windows autostart: {err}"));
        }
    }

    // 2. Persist.
    if let Err(err) = config.save(&state.config_path) {
        if previous.autostart != config.autostart {
            let autolaunch = app.autolaunch();
            if previous.autostart {
                let _ = autolaunch.enable();
            } else {
                let _ = autolaunch.disable();
            }
        }
        return Err(err);
    }

    // 3. Swap in memory.
    {
        let mut guard = state
            .config
            .lock()
            .map_err(|_| "Configuration lock poisoned".to_string())?;
        *guard = config.clone();
    }

    // 4. Push playback options to the engine.
    let _ = state
        .controller
        .update_options(config.fps, config.muted, config.volume);

    // 5. Monitor target changed while a wallpaper is live -> rebuild surfaces.
    if previous.monitor != config.monitor && state.controller.status().active_id.is_some() {
        let _ = state.controller.update_target(config.monitor.clone());
    }

    // 6. Re-evaluate pause rules (fullscreen / battery toggles may have changed).
    apply_auto_pauses(&app);

    Ok(config)
}

/// Applies a volume change to the running player right away without touching
/// config.json, so dragging the Settings slider gives audible feedback. The
/// final value is still persisted through `update_config` on release.
#[tauri::command]
pub async fn preview_volume(app: AppHandle, volume: f32) -> Result<(), String> {
    let state = app.state::<AppState>();
    let (fps, muted) = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| "Configuration lock poisoned".to_string())?;
        (cfg.fps, cfg.muted)
    };
    state
        .controller
        .update_options(fps, muted, volume.clamp(0.0, 100.0))
        .map(|_| ())
}

#[tauri::command]
pub async fn get_status(app: AppHandle) -> Result<WallpaperStatus, String> {
    Ok(app.state::<AppState>().controller.status())
}

#[tauri::command]
pub async fn get_app_info(app: AppHandle) -> Result<AppInfo, String> {
    let state = app.state::<AppState>();
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        identifier: app.config().identifier.clone(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        library_dir: state.library_dir.to_string_lossy().to_string(),
        platform: format!("Windows · {}", std::env::consts::ARCH),
    })
}

#[tauri::command]
pub async fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    Ok(monitors::enumerate())
}

#[tauri::command]
pub async fn open_library_folder(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    std::process::Command::new("explorer")
        .arg(&state.library_dir)
        .spawn()
        .map_err(|e| format!("Could not open the library folder: {e}"))?;
    Ok(())
}

/* ------------------------------------------------------------------ */
/*  Discover (online MP4 wallpapers)                                   */
/* ------------------------------------------------------------------ */

#[tauri::command]
pub async fn search_wallpapers(
    query: String,
    page: Option<u32>,
    quality: Option<String>,
) -> Result<Vec<DiscoverItem>, String> {
    discover::search(&query, page.unwrap_or(1), quality.as_deref()).await
}

#[tauri::command]
pub async fn download_wallpaper(
    app: AppHandle,
    id: String,
    url: String,
    title: String,
) -> Result<WallpaperItem, String> {
    discover::download_and_apply(&app, &id, &url, &title).await
}

#[tauri::command]
pub async fn open_source_url(url: String) -> Result<(), String> {
    discover::open_source(&url)
}
