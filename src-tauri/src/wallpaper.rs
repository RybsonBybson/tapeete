use crate::media::{ensure_media_foundation, init_com_thread, now_unix, wide_null};
use crate::models::*;
use crate::monitors::{self, MonitorTarget};
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::core::{BOOL, w, PCWSTR};
use windows::Win32::Foundation::{
    COLORREF, ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::Media::MediaFoundation::{
    IMFPMediaItem, IMFPMediaPlayer, IMFPMediaPlayerCallback, MFP_POSITIONTYPE_100NS,
    MFVideoARMode_PreservePicture, MFP_MEDIAPLAYER_STATE_PLAYING,
    MFP_MEDIAPLAYER_STATE_STOPPED, MFP_OPTION_NONE, MFPCreateMediaPlayer,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Variant::VT_I8;
use windows::Win32::UI::WindowsAndMessaging::*;

const WALLPAPER_CLASS: PCWSTR = w!("TapeeteWallpaperEngineHost");
const WM_SPAWN_WORKER: u32 = 0x052C;

/// Where the wallpaper windows have to live in the desktop shell hierarchy.
///
/// Classic Windows 10 / early Windows 11: `SHELLDLL_DefView` (icons) lives in
/// a top-level `WorkerW`, and a second top-level `WorkerW` sits behind it. We
/// parent our host windows to that second `WorkerW`.
///
/// Windows 11 24H2+ (build 26100+): `SHELLDLL_DefView` stays inside `Progman`
/// (as a layered child) and `Progman` is created with WS_EX_NOREDIRECTIONBITMAP.
/// A host must be a **layered** child of `Progman`, z-ordered directly below
/// `SHELLDLL_DefView` and above the child `WorkerW` (see Microsoft's guidance
/// quoted in lively-community/lively#2074).
#[derive(Clone)]
struct WallpaperHost {
    parent: HWND,
    /// `SHELLDLL_DefView` in the modern (24H2+) layout; insert directly below it.
    defview: Option<HWND>,
    /// Child `WorkerW` of `Progman` in the modern layout; keep it below our host.
    workerw: Option<HWND>,
    modern: bool,
}

pub enum WallpaperCommand {
    Apply {
        id: String,
        path: PathBuf,
        target: String,
        fps: u32,
        muted: bool,
        volume: f32,
        reply: SyncSender<Result<WallpaperStatus, String>>,
    },
    Stop {
        reply: SyncSender<Result<WallpaperStatus, String>>,
    },
    Pause {
        reply: SyncSender<Result<WallpaperStatus, String>>,
    },
    Resume {
        reply: SyncSender<Result<WallpaperStatus, String>>,
    },
    UpdateOptions {
        fps: u32,
        muted: bool,
        volume: f32,
        reply: SyncSender<Result<WallpaperStatus, String>>,
    },
    UpdateTarget {
        target: String,
        reply: SyncSender<Result<WallpaperStatus, String>>,
    },
    SetAuto {
        mask: u8,
        reply: Option<SyncSender<Result<WallpaperStatus, String>>>,
    },
    Shutdown,
}

#[derive(Clone)]
pub struct WallpaperController {
    tx: Sender<WallpaperCommand>,
    status: Arc<Mutex<WallpaperStatus>>,
    last_auto: Arc<Mutex<u8>>,
}

impl WallpaperController {
    pub fn spawn(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel::<WallpaperCommand>();
        let status = Arc::new(Mutex::new(WallpaperStatus::default()));
        let last_auto = Arc::new(Mutex::new(0u8));
        let thread_status = status.clone();
        let _ = thread::Builder::new()
            .name("tapeete-wallpaper".to_string())
            .spawn(move || {
                if let Err(err) = wallpaper_thread(rx, app.clone(), thread_status.clone()) {
                    if let Ok(mut s) = thread_status.lock() {
                        s.last_error = Some(err);
                        s.state = "idle".to_string();
                        s.playing = false;
                        s.active_id = None;
                        let snap = s.clone();
                        drop(s);
                        crate::tray::sync_tooltip(&app, &snap);
                        let _ = app.emit("wallpaper://status", &snap);
                    }
                }
            });
        Self {
            tx,
            status,
            last_auto,
        }
    }

    pub fn status(&self) -> WallpaperStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    fn request<F>(&self, build: F) -> Result<WallpaperStatus, String>
    where
        F: FnOnce(SyncSender<Result<WallpaperStatus, String>>) -> WallpaperCommand,
    {
        let (reply_tx, reply_rx) = mpsc::sync_channel::<Result<WallpaperStatus, String>>(1);
        self.tx
            .send(build(reply_tx))
            .map_err(|_| "Wallpaper engine thread is not running".to_string())?;
        match reply_rx.recv_timeout(Duration::from_secs(8)) {
            Ok(result) => result,
            Err(_) => Err("Wallpaper engine did not respond in time".to_string()),
        }
    }

    pub fn apply(
        &self,
        id: &str,
        path: PathBuf,
        target: String,
        fps: u32,
        muted: bool,
        volume: f32,
    ) -> Result<WallpaperStatus, String> {
        let id = id.to_string();
        self.request(move |reply| WallpaperCommand::Apply {
            id,
            path,
            target,
            fps,
            muted,
            volume,
            reply,
        })
    }

    pub fn stop(&self) -> Result<WallpaperStatus, String> {
        self.request(|reply| WallpaperCommand::Stop { reply })
    }

    pub fn pause(&self) -> Result<WallpaperStatus, String> {
        self.request(|reply| WallpaperCommand::Pause { reply })
    }

    pub fn resume(&self) -> Result<WallpaperStatus, String> {
        self.request(|reply| WallpaperCommand::Resume { reply })
    }

    pub fn update_options(
        &self,
        fps: u32,
        muted: bool,
        volume: f32,
    ) -> Result<WallpaperStatus, String> {
        self.request(move |reply| WallpaperCommand::UpdateOptions {
            fps,
            muted,
            volume,
            reply,
        })
    }

    pub fn update_target(&self, target: String) -> Result<WallpaperStatus, String> {
        self.request(move |reply| WallpaperCommand::UpdateTarget { target, reply })
    }

    /// Fire-and-forget: called by the watcher when environment pause flags change.
    pub fn set_auto(&self, mask: u8) {
        let mut last = match self.last_auto.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        if *last == mask {
            return;
        }
        *last = mask;
        drop(last);
        let _ = self.tx.send(WallpaperCommand::SetAuto { mask, reply: None });
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(WallpaperCommand::Shutdown);
    }
}

struct Surface {
    hwnd: HWND,
    monitor_id: String,
    player: Option<IMFPMediaPlayer>,
}

struct Active {
    id: String,
    path: PathBuf,
    target: String,
    host: WallpaperHost,
    surfaces: Vec<Surface>,
}

struct Engine {
    app: AppHandle,
    status: Arc<Mutex<WallpaperStatus>>,
    active: Option<Active>,
    user_paused: bool,
    auto_mask: u8,
    fps: u32,
    muted: bool,
    volume: f32,
    last_play_attempt: Option<Instant>,
    last_attach_check: Instant,
}

impl Engine {
    fn new(app: AppHandle, status: Arc<Mutex<WallpaperStatus>>) -> Self {
        Self {
            app,
            status,
            active: None,
            user_paused: false,
            auto_mask: 0,
            fps: 60,
            muted: true,
            volume: 60.0,
            last_play_attempt: None,
            last_attach_check: Instant::now() - Duration::from_secs(5),
        }
    }

    fn should_play(&self) -> bool {
        self.active.is_some() && !self.user_paused && self.auto_mask == 0
    }

    fn publish(&self) {
        let active = self.active.as_ref();
        let Ok(mut s) = self.status.lock() else {
            return;
        };
        let previous = s.clone();
        if let Some(active) = active {
            let reason = primary_pause_reason(self.user_paused, self.auto_mask);
            s.active_id = Some(active.id.clone());
            s.target = active.target.clone();
            s.monitors = active
                .surfaces
                .iter()
                .map(|surface| surface.monitor_id.clone())
                .collect();
            s.monitor_count = s.monitors.len();
            s.fps = self.fps;
            s.user_paused = self.user_paused;
            s.playing = reason.is_none();
            s.state = if s.playing { "live" } else { "paused" }.to_string();
            s.paused_reason = reason.map(str::to_string);
            s.auto_reasons = auto_reason_names(self.auto_mask);
        } else {
            s.active_id = None;
            s.state = "idle".to_string();
            s.playing = false;
            s.user_paused = false;
            s.paused_reason = None;
            s.auto_reasons.clear();
            s.monitors.clear();
            s.monitor_count = 0;
            s.fps = self.fps;
        }
        // The playback loop calls publish() on every tick; only wake the
        // webview when something actually changed (keeps idle CPU near zero
        // and avoids flooding the UI while the window is hidden in the tray).
        if *s == previous {
            return;
        }
        let snapshot = s.clone();
        drop(s);
        crate::tray::sync_tooltip(&self.app, &snapshot);
        let _ = self.app.emit("wallpaper://status", &snapshot);
    }

    fn clear_error(&mut self) {
        if let Ok(mut s) = self.status.lock() {
            s.last_error = None;
        }
    }

    fn set_error(&mut self, message: &str) {
        if let Ok(mut s) = self.status.lock() {
            s.last_error = Some(message.to_string());
        }
    }

    fn teardown(&mut self) {
        if let Some(active) = self.active.take() {
            for surface in active.surfaces {
                if let Some(player) = surface.player {
                    unsafe {
                        let _ = player.Stop();
                        let _ = player.Shutdown();
                    }
                }
                unsafe {
                    let _ = DestroyWindow(surface.hwnd);
                }
            }
        }
    }

    fn register_class(&self) -> Result<(), String> {
        unsafe {
            let module = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
            let hinstance = windows::Win32::Foundation::HINSTANCE(module.0);
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wallpaper_wnd_proc),
                hInstance: hinstance,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: WALLPAPER_CLASS,
                ..Default::default()
            };
            let atom = RegisterClassExW(&class);
            if atom == 0 {
                let err = GetLastError();
                if err != ERROR_CLASS_ALREADY_EXISTS {
                    return Err(format!("RegisterClassExW failed: {err:?}"));
                }
            }
        }
        Ok(())
    }

    fn start_wallpaper(&mut self, id: &str, path: &Path, target: &str) -> Result<(), String> {
        self.teardown();
        let all = monitors::enumerate();
        if all.is_empty() {
            let msg = "No display monitors were detected".to_string();
            self.set_error(&msg);
            return Err(msg);
        }
        let selected = monitors::resolve(&MonitorTarget::parse(target), &all);
        if selected.is_empty() {
            let msg = "The selected display could not be resolved".to_string();
            self.set_error(&msg);
            return Err(msg);
        }
        self.register_class()?;

        let mut host = unsafe { find_wallpaper_parent(true) };
        if host.is_none() {
            thread::sleep(Duration::from_millis(350));
            host = unsafe { find_wallpaper_parent(true) };
        }
        let Some(host) = host else {
            let msg = "Could not locate the Windows desktop layer (Progman/WorkerW)".to_string();
            self.set_error(&msg);
            return Err(msg);
        };

        let mut surfaces: Vec<Surface> = Vec::new();
        let mut last_err: Option<String> = None;
        for mon in &selected {
            match unsafe { create_surface(mon, &host, path, self.muted, self.volume) } {
                Ok(surface) => surfaces.push(surface),
                Err(err) => last_err = Some(err),
            }
        }
        if surfaces.is_empty() {
            let msg = last_err.unwrap_or_else(|| "Could not start video playback".to_string());
            self.set_error(&msg);
            self.publish();
            return Err(msg);
        }

        let monitor_ids: Vec<String> = surfaces.iter().map(|s| s.monitor_id.clone()).collect();
        let monitor_count = monitor_ids.len();
        self.active = Some(Active {
            id: id.to_string(),
            path: path.to_path_buf(),
            target: target.to_string(),
            host,
            surfaces,
        });
        if let Ok(mut s) = self.status.lock() {
            s.active_id = Some(id.to_string());
            s.target = target.to_string();
            s.monitors = monitor_ids;
            s.monitor_count = monitor_count;
            s.started_at = Some(now_unix());
            s.fps = self.fps;
            s.last_error = last_err;
        }
        self.last_play_attempt = None;
        self.last_attach_check = Instant::now();
        self.refresh_playback(true);
        Ok(())
    }

    fn refresh_playback(&mut self, force: bool) {
        let should_play = self.should_play();
        if let Some(active) = &self.active {
            for surface in &active.surfaces {
                let Some(player) = &surface.player else {
                    continue;
                };
                unsafe {
                    let state = player.GetState().ok();
                    if should_play {
                        let playing = state
                            .map(|s| s == MFP_MEDIAPLAYER_STATE_PLAYING)
                            .unwrap_or(false);
                        if playing {
                            continue;
                        }
                        let allow = self
                            .last_play_attempt
                            .map(|t| t.elapsed() >= Duration::from_millis(200))
                            .unwrap_or(true);
                        if !allow && !force {
                            continue;
                        }
                        if state.map(|s| s == MFP_MEDIAPLAYER_STATE_STOPPED).unwrap_or(false) {
                            // The clip reached its end (MFPlay has no built-in loop):
                            // rewind to the first frame and play again.
                            let position = zero_position();
                            let _ = player.SetPosition(&MFP_POSITIONTYPE_100NS, &position);
                        }
                        let _ = player.Play();
                        self.last_play_attempt = Some(Instant::now());
                    } else {
                        let playing = state
                            .map(|s| s == MFP_MEDIAPLAYER_STATE_PLAYING)
                            .unwrap_or(true);
                        if force || playing {
                            let _ = player.Pause();
                        }
                    }
                }
            }
        }
        self.publish();
    }

    fn tick(&mut self) {
        if self.active.is_none() {
            return;
        }
        self.ensure_embedded();
        if self.should_play() {
            self.refresh_playback(false);
        } else if let Some(active) = &self.active {
            // If a freshly created player finishes loading after the pause
            // request, make sure it does not start playing behind our back.
            for surface in &active.surfaces {
                if let Some(player) = &surface.player {
                    unsafe {
                        if player
                            .GetState()
                            .map(|s| s == MFP_MEDIAPLAYER_STATE_PLAYING)
                            .unwrap_or(false)
                        {
                            let _ = player.Pause();
                        }
                    }
                }
            }
        }
    }

    fn ensure_embedded(&mut self) {
        if self.last_attach_check.elapsed() < Duration::from_millis(1200) {
            return;
        }
        self.last_attach_check = Instant::now();
        let Some(active) = &self.active else {
            return;
        };
        let host_alive = unsafe {
            IsWindow(Some(active.host.parent)).as_bool()
                && active
                    .host
                    .defview
                    .map(|h| IsWindow(Some(h)).as_bool())
                    .unwrap_or(true)
                && active
                    .host
                    .workerw
                    .map(|h| IsWindow(Some(h)).as_bool())
                    .unwrap_or(true)
                && active
                    .surfaces
                    .iter()
                    .all(|s| IsWindow(Some(s.hwnd)).as_bool())
        };
        let mut needs_attach = !host_alive;
        if !needs_attach {
            for surface in &active.surfaces {
                let current = unsafe { GetParent(surface.hwnd).ok() };
                let reparented = current.map(|p| p != active.host.parent).unwrap_or(true);
                let z_bad = active.host.modern
                    && !unsafe { modern_z_order_ok(surface.hwnd, &active.host) };
                if reparented || z_bad {
                    needs_attach = true;
                    break;
                }
            }
        }
        if !needs_attach {
            return;
        }
        let Some(new_host) = (unsafe { find_wallpaper_parent(false) }) else {
            return;
        };
        if !host_alive {
            // Explorer recreated Progman/WorkerW (e.g. explorer.exe restart), which
            // also destroyed our old child windows: rebuild the whole wallpaper.
            let id = active.id.clone();
            let path = active.path.clone();
            let target = active.target.clone();
            let _ = self.start_wallpaper(&id, &path, &target);
            return;
        }
        let all = monitors::enumerate();
        if let Some(active) = &mut self.active {
            for surface in &mut active.surfaces {
                if let Some(mon) = all.iter().find(|m| m.id == surface.monitor_id) {
                    unsafe {
                        embed_window(surface.hwnd, &new_host, mon);
                    }
                }
            }
            active.host = new_host;
        }
        self.last_play_attempt = None;
        self.refresh_playback(true);
    }

    fn handle(&mut self, command: WallpaperCommand, closed: &mut bool) {
        match command {
            WallpaperCommand::Apply {
                id,
                path,
                target,
                fps,
                muted,
                volume,
                reply,
            } => {
                self.fps = fps;
                self.muted = muted;
                self.volume = volume;
                self.user_paused = false;
                self.clear_error();
                let result = self.start_wallpaper(&id, &path, &target);
                self.publish();
                let _ = reply.send(result.map(|_| self.snapshot()));
            }
            WallpaperCommand::Stop { reply } => {
                self.teardown();
                self.user_paused = false;
                self.clear_error();
                self.publish();
                let _ = reply.send(Ok(self.snapshot()));
            }
            WallpaperCommand::Pause { reply } => {
                self.user_paused = true;
                self.refresh_playback(true);
                let _ = reply.send(Ok(self.snapshot()));
            }
            WallpaperCommand::Resume { reply } => {
                self.user_paused = false;
                self.last_play_attempt = None;
                self.refresh_playback(true);
                let _ = reply.send(Ok(self.snapshot()));
            }
            WallpaperCommand::UpdateOptions {
                fps,
                muted,
                volume,
                reply,
            } => {
                self.fps = fps;
                self.muted = muted;
                self.volume = volume;
                if let Some(active) = &self.active {
                    for surface in &active.surfaces {
                        if let Some(player) = &surface.player {
                            unsafe {
                                let _ = player.SetMute(muted);
                                let _ = player.SetVolume((volume / 100.0).clamp(0.0, 1.0));
                            }
                        }
                    }
                }
                self.publish();
                let _ = reply.send(Ok(self.snapshot()));
            }
            WallpaperCommand::UpdateTarget { target, reply } => {
                let result = if let Some(active) = &self.active {
                    let id = active.id.clone();
                    let path = active.path.clone();
                    self.start_wallpaper(&id, &path, &target)
                } else {
                    if let Ok(mut s) = self.status.lock() {
                        s.target = target.clone();
                    }
                    self.publish();
                    Ok(())
                };
                self.publish();
                let _ = reply.send(result.map(|_| self.snapshot()));
            }
            WallpaperCommand::SetAuto { mask, reply } => {
                self.auto_mask = mask;
                self.last_play_attempt = None;
                self.refresh_playback(true);
                if let Some(reply) = reply {
                    let _ = reply.send(Ok(self.snapshot()));
                }
            }
            WallpaperCommand::Shutdown => {
                self.teardown();
                self.publish();
                *closed = true;
            }
        }
    }

    fn snapshot(&self) -> WallpaperStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }
}

fn auto_reason_names(mask: u8) -> Vec<String> {
    let mut out = Vec::new();
    if mask & AUTO_LOCKED != 0 {
        out.push("locked".to_string());
    }
    if mask & AUTO_SUSPENDED != 0 {
        out.push("suspended".to_string());
    }
    if mask & AUTO_DISPLAY_OFF != 0 {
        out.push("display".to_string());
    }
    if mask & AUTO_FULLSCREEN != 0 {
        out.push("fullscreen".to_string());
    }
    if mask & AUTO_BATTERY != 0 {
        out.push("battery".to_string());
    }
    out
}

fn primary_pause_reason(user_paused: bool, mask: u8) -> Option<&'static str> {
    if user_paused {
        return Some("user");
    }
    if mask & (AUTO_LOCKED | AUTO_SUSPENDED) != 0 {
        return Some("locked");
    }
    if mask & AUTO_DISPLAY_OFF != 0 {
        return Some("display");
    }
    if mask & AUTO_FULLSCREEN != 0 {
        return Some("fullscreen");
    }
    if mask & AUTO_BATTERY != 0 {
        return Some("battery");
    }
    None
}

fn zero_position() -> PROPVARIANT {
    let mut pv = PROPVARIANT::default();
    unsafe {
        let inner = &mut *pv.Anonymous.Anonymous;
        inner.vt = VT_I8;
        inner.Anonymous.hVal = 0;
    }
    pv
}

fn wallpaper_thread(
    rx: Receiver<WallpaperCommand>,
    app: AppHandle,
    status: Arc<Mutex<WallpaperStatus>>,
) -> Result<(), String> {
    init_com_thread();
    ensure_media_foundation()?;

    // Seed the engine with the options currently stored in the status snapshot.
    let (fps, target) = {
        let s = status.lock().map(|s| s.clone()).unwrap_or_default();
        (s.fps, s.target)
    };

    let mut engine = Engine::new(app, status);
    engine.fps = fps;
    engine.active = None;
    let _ = target;

    let mut closed = false;
    while !closed {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // Commands use the channel directly, so polling is only needed for
        // loop restart and state sync. 100 ms keeps clip-restart snappy without
        // burning CPU; paused/idle sleeps longer.
        let timeout = if engine.should_play() {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(250)
        };
        match rx.recv_timeout(timeout) {
            Ok(command) => {
                engine.handle(command, &mut closed);
                // Drain anything queued right away.
                while let Ok(command) = rx.try_recv() {
                    engine.handle(command, &mut closed);
                }
            }
            Err(RecvTimeoutError::Timeout) => engine.tick(),
            Err(RecvTimeoutError::Disconnected) => {
                closed = true;
            }
        }
    }
    engine.teardown();
    Ok(())
}

unsafe fn create_surface(
    mon: &MonitorInfo,
    host: &WallpaperHost,
    path: &Path,
    muted: bool,
    volume: f32,
) -> Result<Surface, String> {
    unsafe {
        let module = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let hinstance = windows::Win32::Foundation::HINSTANCE(module.0);
        let ex_style = if host.modern {
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW
        } else {
            WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW
        };
        // Always create as a hidden top-level popup first. Passing Progman as
        // the parent to CreateWindowExW is cross-process and can stall in
        // Explorer's window procedure; we convert the window to WS_CHILD and
        // re-parent it ourselves in embed_window().
        let hwnd = CreateWindowExW(
            ex_style,
            WALLPAPER_CLASS,
            w!(""),
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(hinstance),
            None,
        )
        .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

        embed_window(hwnd, host, mon);

        match start_player(hwnd, path, muted, volume) {
            Ok(player) => Ok(Surface {
                hwnd,
                monitor_id: mon.id.clone(),
                player: Some(player),
            }),
            Err(err) => {
                let _ = DestroyWindow(hwnd);
                Err(err)
            }
        }
    }
}

/// Parents the host window into the desktop shell and stretches it over the
/// selected monitor. Child coordinates are relative to the parent, so we map
/// the monitor rectangle through MapWindowPoints.
///
/// Modern layout (Windows 11 24H2+): the host is a layered child of Progman
/// immediately below `SHELLDLL_DefView`; the shell's child `WorkerW` (static
/// wallpaper layer) is kept behind the host.
/// Classic layout: the host is parented to the top-level `WorkerW` that sits
/// behind the desktop icons.
unsafe fn embed_window(hwnd: HWND, host: &WallpaperHost, mon: &MonitorInfo) {
    unsafe {
        if host.modern {
            // Windows 11 24H2+: Progman uses WS_EX_NOREDIRECTIONBITMAP and only
            // composites layered child windows; the host must be a real
            // WS_CHILD so it participates in Progman's child z-order.
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if style & WS_CHILD.0 == 0 {
                let child_style = (style & !WS_POPUP.0) | WS_CHILD.0 | WS_CLIPSIBLINGS.0;
                SetWindowLongW(hwnd, GWL_STYLE, child_style as i32);
            }
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        }
        let _ = SetParent(hwnd, Some(host.parent));
        let mut points = [
            POINT {
                x: mon.x,
                y: mon.y,
            },
            POINT {
                x: mon.x + mon.width,
                y: mon.y + mon.height,
            },
        ];
        let _ = MapWindowPoints(None, Some(host.parent), &mut points);
        let x = points[0].x;
        let y = points[0].y;
        let w = (points[1].x - points[0].x).max(1);
        let h = (points[1].y - points[0].y).max(1);
        let insert_after = match (host.defview, host.modern) {
            (Some(defview), _) => Some(defview),
            (None, true) => Some(HWND_TOP),
            (None, false) => Some(HWND_BOTTOM),
        };
        let _ = SetWindowPos(
            hwnd,
            insert_after,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        );
        if let Some(workerw) = host.workerw {
            // Keep the static wallpaper layer behind the video surface.
            let _ = SetWindowPos(
                workerw,
                Some(hwnd),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }
}

/// True when `upper` is somewhere above `lower` in the sibling z-order.
unsafe fn z_order_precedes(upper: HWND, lower: HWND) -> bool {
    unsafe {
        let mut current = lower;
        for _ in 0..64 {
            let prev = match GetWindow(current, GW_HWNDPREV) {
                Ok(h) => h,
                Err(_) => return false,
            };
            if prev.0.is_null() {
                return false;
            }
            if prev == upper {
                return true;
            }
            current = prev;
        }
        false
    }
}

unsafe fn modern_z_order_ok(hwnd: HWND, host: &WallpaperHost) -> bool {
    unsafe {
        if let Some(defview) = host.defview {
            if !z_order_precedes(defview, hwnd) {
                return false;
            }
        }
        if let Some(workerw) = host.workerw {
            if !z_order_precedes(hwnd, workerw) {
                return false;
            }
        }
        true
    }
}

unsafe fn start_player(
    hwnd: HWND,
    path: &Path,
    muted: bool,
    volume: f32,
) -> Result<IMFPMediaPlayer, String> {
    unsafe {
        let mut player: Option<IMFPMediaPlayer> = None;
        MFPCreateMediaPlayer(
            PCWSTR::null(),
            false,
            MFP_OPTION_NONE,
            None::<&IMFPMediaPlayerCallback>,
            Some(hwnd),
            Some(&mut player),
        )
        .map_err(|e| format!("MFPlay could not create a player: {e}"))?;
        let player = player.ok_or_else(|| "MFPlay returned no player object".to_string())?;

        let url = wide_null(path.as_os_str());
        let mut item: Option<IMFPMediaItem> = None;
        player
            .CreateMediaItemFromURL(PCWSTR(url.as_ptr()), true, 0, Some(&mut item))
            .map_err(|e| format!("Could not open the video file: {e}"))?;
        let item = item.ok_or_else(|| "Media Foundation returned no media item".to_string())?;

        player
            .SetMediaItem(&item)
            .map_err(|e| format!("Could not prepare the video for playback: {e}"))?;
        let _ = player.SetAspectRatioMode(MFVideoARMode_PreservePicture.0 as u32);
        let _ = player.SetMute(muted);
        let _ = player.SetVolume((volume / 100.0).clamp(0.0, 1.0));
        let _ = player.Play();
        Ok(player)
    }
}

/// Locates the desktop shell layer where host windows have to live.
///
/// `raise_desktop` asks Explorer to enter its "raised desktop" state; it is
/// only done when attaching a fresh wallpaper, never while re-checking the
/// shell layout (sending 0x052C repeatedly can make Explorer recreate WorkerW).
unsafe fn find_wallpaper_parent(raise_desktop: bool) -> Option<WallpaperHost> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), PCWSTR::null())
            .ok()
            .filter(|h| !h.0.is_null())?;

        if !raise_desktop {
            if let Some(host) = modern_host(progman) {
                return Some(host);
            }
            if let Some(worker) = find_workerw() {
                return Some(classic_host(worker));
            }
            return Some(fallback_host(progman));
        }

        // Ask Explorer to raise the desktop (classic WorkerW split + modern
        // raised-desktop state, which makes SHELLDLL_DefView layered/transparent).
        let _ = SendMessageTimeoutW(
            progman,
            WM_SPAWN_WORKER,
            WPARAM(0),
            LPARAM(0),
            SMTO_NORMAL,
            2000,
            None,
        );
        if let Some(host) = modern_host(progman) {
            return Some(host);
        }
        if let Some(worker) = find_workerw() {
            return Some(classic_host(worker));
        }

        // Windows 11 24H2+ alternative message arguments used by other hosts.
        let _ = SendMessageTimeoutW(
            progman,
            WM_SPAWN_WORKER,
            WPARAM(0xD),
            LPARAM(1),
            SMTO_NORMAL,
            2000,
            None,
        );
        let _ = SendMessageTimeoutW(
            progman,
            WM_SPAWN_WORKER,
            WPARAM(0xD),
            LPARAM(0),
            SMTO_NORMAL,
            2000,
            None,
        );
        if let Some(host) = modern_host(progman) {
            return Some(host);
        }
        if let Some(worker) = find_workerw() {
            return Some(classic_host(worker));
        }

        Some(fallback_host(progman))
    }
}

fn classic_host(worker: HWND) -> WallpaperHost {
    WallpaperHost {
        parent: worker,
        defview: None,
        workerw: None,
        modern: false,
    }
}

/// Last resort: layered child of Progman, placed directly below
/// SHELLDLL_DefView when it is available.
unsafe fn fallback_host(progman: HWND) -> WallpaperHost {
    unsafe {
        let defview = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null())
            .ok()
            .filter(|h| !h.0.is_null());
        let workerw = FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null())
            .ok()
            .filter(|h| !h.0.is_null());
        WallpaperHost {
            parent: progman,
            defview,
            workerw,
            modern: true,
        }
    }
}

/// Windows 11 24H2+: `SHELLDLL_DefView` is a direct child of `Progman` and a
/// `WorkerW` child of `Progman` sits directly behind it.
unsafe fn modern_host(progman: HWND) -> Option<WallpaperHost> {
    unsafe {
        let defview = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null())
            .ok()
            .filter(|h| !h.0.is_null())?;
        let workerw = FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null())
            .ok()
            .filter(|h| !h.0.is_null());
        Some(WallpaperHost {
            parent: progman,
            defview: Some(defview),
            workerw,
            modern: true,
        })
    }
}

struct WorkerSearch {
    found: Option<HWND>,
}

unsafe fn find_workerw() -> Option<HWND> {
    unsafe {
        let mut search = WorkerSearch { found: None };
        let _ = EnumWindows(Some(enum_workerw), LPARAM(&mut search as *mut _ as isize));
        search.found
    }
}

unsafe extern "system" fn enum_workerw(tophwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let search = &mut *(lparam.0 as *mut WorkerSearch);
        if let Ok(defview) = FindWindowExW(Some(tophwnd), None, w!("SHELLDLL_DefView"), PCWSTR::null()) {
            if !defview.0.is_null() {
                if let Ok(worker) =
                    FindWindowExW(None, Some(tophwnd), w!("WorkerW"), PCWSTR::null())
                {
                    if !worker.0.is_null() {
                        search.found = Some(worker);
                        return BOOL(0);
                    }
                }
            }
        }
        BOOL(1)
    }
}

unsafe extern "system" fn wallpaper_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
