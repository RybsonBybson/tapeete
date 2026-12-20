use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Media::MediaFoundation::{MFSTARTUP_FULL, MFStartup, MF_VERSION};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

static MF_INIT: OnceLock<Result<(), String>> = OnceLock::new();

/// Initializes Media Foundation exactly once per process. Each calling thread still
/// initializes COM on its own (cheap, idempotent).
pub fn ensure_media_foundation() -> Result<(), String> {
    MF_INIT
        .get_or_init(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)
                .map_err(|e| format!("Media Foundation could not start: {e}"))
        })
        .clone()
}

/// Thread-local COM initialization for Media Foundation / MFPlay workers.
pub fn init_com_thread() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/// NUL terminated UTF-16 buffer for Win32 W APIs.
pub fn wide_null(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}


