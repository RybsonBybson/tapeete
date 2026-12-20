use crate::models::MonitorInfo;
use std::mem::size_of;
use windows::core::BOOL;
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

pub fn enumerate() -> Vec<MonitorInfo> {
    let mut list: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_proc),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    list.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then(a.x.cmp(&b.x))
            .then(a.y.cmp(&b.y))
    });
    for (idx, mon) in list.iter_mut().enumerate() {
        let number = mon
            .id
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>();
        let n = if number.is_empty() {
            (idx + 1).to_string()
        } else {
            number
        };
        mon.name = format!("Display {n}");
        mon.label = format!("{} · {} × {}", mon.name, mon.width, mon.height);
    }
    list
}

unsafe extern "system" fn enum_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        szDevice: [0; 32],
    };
    if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut MONITORINFO).as_bool() {
        let end = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let id = String::from_utf16_lossy(&info.szDevice[..end]);
        let m = &info.monitorInfo;
        list.push(MonitorInfo {
            id: id.clone(),
            name: id.clone(),
            label: id,
            x: m.rcMonitor.left,
            y: m.rcMonitor.top,
            width: m.rcMonitor.right - m.rcMonitor.left,
            height: m.rcMonitor.bottom - m.rcMonitor.top,
            is_primary: (m.dwFlags & MONITORINFOF_PRIMARY) != 0,
        });
    }
    BOOL(1)
}

#[derive(Debug, Clone)]
pub enum MonitorTarget {
    Primary,
    All,
    Specific(String),
}

impl MonitorTarget {
    pub fn parse(raw: &str) -> Self {
        let value = raw.trim();
        match value {
            "" | "primary" => MonitorTarget::Primary,
            "all" => MonitorTarget::All,
            other => {
                if let Some(id) = other.strip_prefix("monitor:") {
                    MonitorTarget::Specific(id.to_string())
                } else {
                    MonitorTarget::Specific(other.to_string())
                }
            }
        }
    }
}

pub fn resolve(target: &MonitorTarget, all: &[MonitorInfo]) -> Vec<MonitorInfo> {
    if all.is_empty() {
        return Vec::new();
    }
    let primary = all
        .iter()
        .find(|m| m.is_primary)
        .unwrap_or(&all[0])
        .clone();
    match target {
        MonitorTarget::Primary => vec![primary],
        MonitorTarget::All => all.to_vec(),
        MonitorTarget::Specific(id) => all
            .iter()
            .find(|m| &m.id == id)
            .cloned()
            .map(|m| vec![m])
            .unwrap_or_else(|| vec![primary]),
    }
}
