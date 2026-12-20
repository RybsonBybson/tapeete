use crate::state::AppState;
use crate::actions;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open MP4 Wallpaper Engine", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Pause / Resume wallpaper", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next wallpaper", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit MP4 Wallpaper Engine", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &next, &settings, &separator, &quit])?;

    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;

    TrayIconBuilder::with_id("tapeete-tray")
        .icon(icon)
        .tooltip("MP4 Wallpaper Engine")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "toggle" => toggle_wallpaper(app),
            "next" => {
                if let Err(err) = actions::apply_next(app) {
                    eprintln!("[tapeete] tray next failed: {err}");
                }
            }
            "settings" => {
                show_main_window(app);
                let _ = app.emit("ui://open-settings", ());
            }
            "quit" => {
                app.state::<AppState>().controller.shutdown();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn toggle_wallpaper(app: &AppHandle) {
    let state = app.state::<AppState>();
    let status = state.controller.status();
    if status.active_id.is_none() {
        if let Err(err) = actions::apply_next(app) {
            eprintln!("[tapeete] tray toggle failed: {err}");
        }
        return;
    }
    let result = if status.user_paused {
        state.controller.resume()
    } else {
        state.controller.pause()
    };
    if let Err(err) = result {
        eprintln!("[tapeete] tray toggle failed: {err}");
    }
}
