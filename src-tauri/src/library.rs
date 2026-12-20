use crate::models::WallpaperItem;
use std::fs;
use std::path::{Path, PathBuf};

pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn item_dir(library_dir: &Path, id: &str) -> PathBuf {
    library_dir.join(id)
}

pub fn video_path(library_dir: &Path, id: &str) -> PathBuf {
    item_dir(library_dir, id).join("video.mp4")
}

fn read_meta(library_dir: &Path, id: &str) -> Option<WallpaperItem> {
    if !is_valid_id(id) {
        return None;
    }
    let dir = item_dir(library_dir, id);
    let video = dir.join("video.mp4");
    let preview = dir.join("preview.jpg");
    if !video.is_file() || !preview.is_file() {
        return None;
    }
    let raw = fs::read_to_string(dir.join("meta.json")).ok()?;
    let mut item: WallpaperItem = serde_json::from_str(&raw).ok()?;
    if item.id != id {
        item.id = id.to_string();
    }
    item.preview_path = preview.to_string_lossy().to_string();
    Some(item)
}

pub fn list(library_dir: &Path) -> Vec<WallpaperItem> {
    let mut items = Vec::new();
    let Ok(entries) = fs::read_dir(library_dir) else {
        return items;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(|s| s.to_string()) else {
            continue;
        };
        if let Some(item) = read_meta(library_dir, &name) {
            items.push(item);
        }
    }
    items.sort_by(|a, b| {
        b.added_at
            .cmp(&a.added_at)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    items
}

pub fn get(library_dir: &Path, id: &str) -> Result<WallpaperItem, String> {
    read_meta(library_dir, id).ok_or_else(|| format!("Wallpaper {id} was not found in the library"))
}

pub fn write_meta(library_dir: &Path, item: &WallpaperItem) -> Result<(), String> {
    let dir = item_dir(library_dir, &item.id);
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create the library entry: {e}"))?;
    let raw = serde_json::to_string_pretty(item).map_err(|e| format!("Could not serialize meta.json: {e}"))?;
    fs::write(dir.join("meta.json"), raw).map_err(|e| format!("Could not write meta.json: {e}"))
}

pub fn remove(library_dir: &Path, id: &str) -> Result<(), String> {
    if !is_valid_id(id) {
        return Err("Invalid wallpaper id".to_string());
    }
    let dir = item_dir(library_dir, id);
    if !dir.exists() {
        return Ok(());
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("Could not remove the wallpaper from disk: {e}"))
}

/// Removes leftover directories from interrupted imports.
pub fn cleanup_stale(library_dir: &Path) {
    let Ok(entries) = fs::read_dir(library_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if !is_dir {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_valid_id(&name) || read_meta(library_dir, &name).is_none() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
