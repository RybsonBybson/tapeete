use crate::media::wide_null;
use crate::models::EnvState;
use crate::state::{AppState, apply_auto_pauses};
use std::sync::OnceLock;
use std::thread;
use tauri::{AppHandle, Manager};
use windows::core::w;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    GetSystemPowerStatus, POWERBROADCAST_SETTING, RegisterPowerSettingNotification,
    SYSTEM_POWER_STATUS,
};
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
};
use windows::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, GUID_CONSOLE_DISPLAY_STATE,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Shared {
    app: AppHandle,
}

static WATCHER: OnceLock<Shared> = OnceLock::new();
const TIMER_ID: usize = 1;

pub fn spawn(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("tapeete-watcher".to_string())
        .spawn(move || {
            let _ = WATCHER.set(Shared { app: app.clone() });
            unsafe {
                let Ok(module) = GetModuleHandleW(None) else {
                    return;
                };
                let hinstance = windows::Win32::Foundation::HINSTANCE(module.0);
                let class = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(watcher_proc),
                    hInstance: hinstance,
                    lpszClassName: w!("TapeetePowerWatcher"),
                    ..Default::default()
                };
                RegisterClassExW(&class);
                let Ok(hwnd) = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    w!("TapeetePowerWatcher"),
                    w!(""),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(hinstance),
                    None,
                ) else {
                    return;
                };

                let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
                let _ = RegisterPowerSettingNotification(
                    HANDLE(hwnd.0),
                    &GUID_CONSOLE_DISPLAY_STATE,
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                );
                let _ = RegisterPowerSettingNotification(
                    HANDLE(hwnd.0),
                    &GUID_ACDC_POWER_SOURCE,
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                );

                refresh_environment(&app);
                let _ = SetTimer(Some(hwnd), TIMER_ID, 1200, None);

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
}

fn mutate_env(app: &AppHandle, f: impl FnOnce(&mut EnvState)) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut env) = state.env.lock() {
            f(&mut env);
        }
    }
    apply_auto_pauses(app);
}

fn refresh_environment(app: &AppHandle) {
    let fullscreen = unsafe { is_fullscreen_foreground() };
    let on_battery = unsafe { is_on_battery() };
    let mut changed = false;
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut env) = state.env.lock() {
            if env.fullscreen != fullscreen {
                env.fullscreen = fullscreen;
                changed = true;
            }
            if env.on_battery != on_battery {
                env.on_battery = on_battery;
                changed = true;
            }
        }
    }
    if changed {
        apply_auto_pauses(app);
    }
}

unsafe fn is_on_battery() -> bool {
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut status).is_err() {
            return false;
        }
        // 0 = on battery, 1 = AC power, 255 = unknown
        status.ACLineStatus == 0
    }
}

unsafe fn is_fullscreen_foreground() -> bool {
    unsafe {
        // The shell API knows about fullscreen Direct3D games, presentations
        // and "busy" fullscreen apps.
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_BUSY
                || state == QUNS_PRESENTATION_MODE
            {
                return true;
            }
        }

        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() {
            return false;
        }
        // Never pause because of our own settings window.
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return false;
        }

        let mut class_buf = [0u16; 96];
        let class_len = GetClassNameW(fg, &mut class_buf);
        if class_len > 0 {
            let class = String::from_utf16_lossy(&class_buf[..class_len as usize]);
            if matches!(
                class.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "SHELLDLL_DefView"
                    | "SysListView32"
            ) {
                return false;
            }
        }

        let mut rect = RECT::default();
        if GetWindowRect(fg, &mut rect).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let mon = info.rcMonitor;
        rect.left <= mon.left + 1
            && rect.top <= mon.top + 1
            && rect.right >= mon.right - 1
            && rect.bottom >= mon.bottom - 1
    }
}

unsafe extern "system" fn watcher_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_WTSSESSION_CHANGE => {
                if let Some(shared) = WATCHER.get() {
                    let code = wparam.0 as u32;
                    let locked = matches!(
                        code,
                        WTS_SESSION_LOCK
                            | WTS_CONSOLE_DISCONNECT
                            | WTS_REMOTE_DISCONNECT
                            | WTS_SESSION_LOGOFF
                    );
                    let unlocked = matches!(
                        code,
                        WTS_SESSION_UNLOCK
                            | WTS_CONSOLE_CONNECT
                            | WTS_REMOTE_CONNECT
                            | WTS_SESSION_LOGON
                    );
                    if locked {
                        mutate_env(&shared.app, |env| env.locked = true);
                    } else if unlocked {
                        mutate_env(&shared.app, |env| {
                            env.locked = false;
                            env.display_off = false;
                        });
                    }
                }
            }
            WM_POWERBROADCAST => {
                let event = wparam.0 as u32;
                if let Some(shared) = WATCHER.get() {
                    if event == PBT_APMSUSPEND {
                        mutate_env(&shared.app, |env| env.suspended = true);
                    } else if event == PBT_APMRESUMEAUTOMATIC || event == PBT_APMRESUMESUSPEND {
                        mutate_env(&shared.app, |env| {
                            env.suspended = false;
                            env.display_off = false;
                        });
                    } else if event == PBT_POWERSETTINGCHANGE && lparam.0 != 0 {
                        let setting = &*(lparam.0 as *const POWERBROADCAST_SETTING);
                        let value = if setting.DataLength > 0 {
                            setting.Data[0]
                        } else {
                            0
                        };
                        if setting.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                            // 0 = off, 1 = on, 2 = dimmed
                            mutate_env(&shared.app, |env| env.display_off = value == 0);
                        } else if setting.PowerSetting == GUID_ACDC_POWER_SOURCE {
                            // 0 = AC, 1/2 = battery
                            mutate_env(&shared.app, |env| env.on_battery = value != 0);
                        }
                    }
                }
            }
            WM_TIMER => {
                if wparam.0 == TIMER_ID {
                    if let Some(shared) = WATCHER.get() {
                        refresh_environment(&shared.app);
                    }
                }
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

#[allow(dead_code)]
fn _unused_wide() {
    let _ = wide_null("x");
}
