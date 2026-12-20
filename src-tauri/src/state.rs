use crate::config::AppConfig;
use crate::models::{
    AUTO_BATTERY, AUTO_DISPLAY_OFF, AUTO_FULLSCREEN, AUTO_LOCKED, AUTO_SUSPENDED, EnvState,
};
use crate::wallpaper::WallpaperController;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub config_path: PathBuf,
    pub library_dir: PathBuf,
    pub data_dir: PathBuf,
    pub controller: WallpaperController,
    pub env: Mutex<EnvState>,
}

/// Recomputes which automatic pause reasons apply from the current config and
/// environment, then tells the wallpaper thread. Cheap and idempotent: the
/// controller ignores masks that did not change.
pub fn apply_auto_pauses(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let mask = {
        let Ok(cfg) = state.config.lock() else {
            return;
        };
        let Ok(env) = state.env.lock() else {
            return;
        };
        let mut mask = 0u8;
        if cfg.pause_on_fullscreen && env.fullscreen {
            mask |= AUTO_FULLSCREEN;
        }
        if cfg.pause_on_lock {
            if env.locked {
                mask |= AUTO_LOCKED;
            }
            if env.display_off {
                mask |= AUTO_DISPLAY_OFF;
            }
            if env.suspended {
                mask |= AUTO_SUSPENDED;
            }
        }
        if cfg.pause_on_battery && env.on_battery {
            mask |= AUTO_BATTERY;
        }
        mask
    };
    state.controller.set_auto(mask);
}
