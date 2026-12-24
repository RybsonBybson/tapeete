mod actions;
mod commands;
mod config;
mod desktop;
mod discover;
mod library;
mod media;
mod models;
mod monitors;
mod state;
mod thumbnail;
mod tray;
mod wallpaper;
mod watcher;

use config::AppConfig;
use models::EnvState;
use state::AppState;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::Manager;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use wallpaper::WallpaperController;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir()?;
            let library_dir = data_dir.join("library");
            std::fs::create_dir_all(&library_dir)?;
            library::cleanup_stale(&library_dir);
            // Leftover download scratch files from an interrupted Discover download.
            let _ = std::fs::remove_dir_all(data_dir.join("tmp"));

            let config_path: PathBuf = data_dir.join("config.json");
            let mut cfg = AppConfig::load(&config_path);
            cfg.sanitize();

            // Keep the Windows Run registry entry in sync with the saved config.
            let autolaunch = handle.autolaunch();
            if cfg.autostart {
                let _ = autolaunch.enable();
            } else {
                let _ = autolaunch.disable();
            }

            let controller = WallpaperController::spawn(handle.clone());
            let start_minimized = cfg.start_minimized;
            let last_wallpaper = cfg.last_wallpaper.clone();

            app.manage(AppState {
                config: Mutex::new(cfg),
                config_path,
                library_dir,
                data_dir,
                controller,
                env: Mutex::new(EnvState::default()),
            });

            tray::create(&handle)?;
            watcher::spawn(handle.clone());

            // Resume the last live wallpaper shortly after launch so Explorer
            // has finished creating WorkerW.
            if let Some(last_id) = last_wallpaper {
                let resume_handle = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(800));
                    if let Err(err) = actions::apply_id(&resume_handle, &last_id) {
                        eprintln!("[tapeete] could not resume last wallpaper: {err}");
                    }
                });
            }

            // The window starts hidden in tauri.conf.json so "start minimized"
            // never flashes on screen. Show it here unless the user asked for a
            // tray-only launch.
            if let Some(window) = app.get_webview_window("main") {
                if start_minimized {
                    let _ = window.hide();
                } else {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    // Zero-bloat UI: closing the settings window releases the
                    // view and keeps the lightweight native wallpaper running.
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_library,
            commands::import_mp4,
            commands::remove_wallpaper,
            commands::apply_wallpaper,
            commands::stop_wallpaper,
            commands::pause_wallpaper,
            commands::resume_wallpaper,
            commands::toggle_wallpaper,
            commands::apply_next,
            commands::get_config,
            commands::update_config,
            commands::preview_volume,
            commands::get_status,
            commands::get_app_info,
            commands::list_monitors,
            commands::open_library_folder,
            commands::search_wallpapers,
            commands::download_wallpaper,
            commands::open_source_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tapeete");
}
