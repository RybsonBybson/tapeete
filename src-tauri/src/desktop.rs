use crate::media::wide_null;
use std::path::Path;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
};

/// Instantly replaces the Windows desktop wallpaper with a static image.
/// Used right after import so the new wallpaper is visible before the first
/// video frame is even decoded.
pub fn set_wallpaper(image: &Path) -> Result<(), String> {
    if !image.is_file() {
        return Err(format!("Wallpaper image not found: {}", image.display()));
    }
    let wide = wide_null(image.as_os_str());
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut core::ffi::c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| format!("Could not set the desktop wallpaper: {e}"))
    }
}
