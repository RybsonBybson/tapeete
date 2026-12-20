use serde::{Deserialize, Serialize};

/// Environment driven pause reasons. Sent from the watcher to the wallpaper thread.
pub const AUTO_FULLSCREEN: u8 = 1 << 0;
pub const AUTO_LOCKED: u8 = 1 << 1;
pub const AUTO_DISPLAY_OFF: u8 = 1 << 2;
pub const AUTO_BATTERY: u8 = 1 << 3;
pub const AUTO_SUSPENDED: u8 = 1 << 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperItem {
    pub id: String,
    pub title: String,
    pub file_name: String,
    pub added_at: u64,
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub fps: f32,
    pub size_bytes: u64,
    /// Absolute path of preview.jpg (frontend turns it into an asset:// URL).
    pub preview_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    /// Device id, e.g. `\\.\DISPLAY1`.
    pub id: String,
    /// Friendly name, e.g. `Display 1`.
    pub name: String,
    /// Short description, e.g. `Display 1 · 1920 × 1080`.
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperStatus {
    pub active_id: Option<String>,
    /// "idle" | "live" | "paused"
    pub state: String,
    pub playing: bool,
    pub user_paused: bool,
    pub paused_reason: Option<String>,
    pub auto_reasons: Vec<String>,
    pub target: String,
    pub monitors: Vec<String>,
    pub monitor_count: usize,
    pub fps: u32,
    pub started_at: Option<u64>,
    pub last_error: Option<String>,
}

impl Default for WallpaperStatus {
    fn default() -> Self {
        Self {
            active_id: None,
            state: "idle".to_string(),
            playing: false,
            user_paused: false,
            paused_reason: None,
            auto_reasons: Vec::new(),
            target: "primary".to_string(),
            monitors: Vec::new(),
            monitor_count: 0,
            fps: 60,
            started_at: None,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub identifier: String,
    pub data_dir: String,
    pub library_dir: String,
    pub platform: String,
}

#[derive(Debug, Clone, Default)]
pub struct EnvState {
    pub fullscreen: bool,
    pub locked: bool,
    pub display_off: bool,
    pub suspended: bool,
    pub on_battery: bool,
}
