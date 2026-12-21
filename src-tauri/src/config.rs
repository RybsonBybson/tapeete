use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppConfig {
    /// Target presentation rate: 24, 30 or 60 FPS.
    pub fps: u32,
    /// Wallpapers are muted by default.
    pub muted: bool,
    /// Audio volume in percent (0..100).
    pub volume: f32,
    /// "primary" | "all" | "monitor:\\\\.\\DISPLAY1"
    pub monitor: String,
    /// Pause while a fullscreen app / game is in the foreground.
    pub pause_on_fullscreen: bool,
    /// Pause while the session is locked or the display is off.
    pub pause_on_lock: bool,
    /// Pause while the machine runs on battery.
    pub pause_on_battery: bool,
    /// Launch the app when the user signs in to Windows.
    pub autostart: bool,
    /// Start hidden in the system tray.
    pub start_minimized: bool,
    /// Check for and download app updates automatically in the background.
    pub auto_update: bool,
    /// Last wallpaper that was set live, resumed on next launch.
    pub last_wallpaper: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            fps: 60,
            muted: true,
            volume: 60.0,
            monitor: "primary".to_string(),
            pause_on_fullscreen: true,
            pause_on_lock: true,
            pause_on_battery: false,
            autostart: false,
            start_minimized: false,
            auto_update: true,
            last_wallpaper: None,
        }
    }
}

impl AppConfig {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<AppConfig>(&raw).ok())
            .map(|mut cfg| {
                cfg.sanitize();
                cfg
            })
            .unwrap_or_default()
    }

    pub fn sanitize(&mut self) {
        if !matches!(self.fps, 24 | 30 | 60) {
            self.fps = 60;
        }
        if !self.volume.is_finite() {
            self.volume = 60.0;
        }
        self.volume = self.volume.clamp(0.0, 100.0);
        let monitor = self.monitor.trim().to_string();
        self.monitor = if monitor.is_empty() {
            "primary".to_string()
        } else {
            monitor
        };
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Could not create config directory: {e}"))?;
        }
        let raw = serde_json::to_string_pretty(self).map_err(|e| format!("Could not serialize config: {e}"))?;
        fs::write(path, raw).map_err(|e| format!("Could not write config: {e}"))
    }
}
