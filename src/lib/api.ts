import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppConfig,
  AppInfo,
  DiscoverDownloadProgress,
  DiscoverItem,
  MonitorInfo,
  WallpaperItem,
  WallpaperStatus,
} from "./types";
import { DEFAULT_CONFIG, IDLE_STATUS } from "./types";

/** True only when running inside the Tauri webview (not in a plain browser tab). */
export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function requireTauri(): void {
  if (!isTauriRuntime()) {
    throw new Error(
      "The native backend is not available in a browser tab. Run the desktop app (npm run tauri dev) or install the built app."
    );
  }
}

/* ------------------------------------------------------------------ */
/*  Library                                                            */
/* ------------------------------------------------------------------ */

export function getLibrary(): Promise<WallpaperItem[]> {
  if (!isTauriRuntime()) return Promise.resolve([]);
  return invoke<WallpaperItem[]>("get_library");
}

export function importMp4(path: string, apply: boolean): Promise<WallpaperItem> {
  requireTauri();
  return invoke<WallpaperItem>("import_mp4", { path, apply });
}

export function removeWallpaper(id: string): Promise<WallpaperStatus> {
  requireTauri();
  return invoke<WallpaperStatus>("remove_wallpaper", { id });
}

export function applyWallpaper(id: string): Promise<WallpaperStatus> {
  requireTauri();
  return invoke<WallpaperStatus>("apply_wallpaper", { id });
}

export function stopWallpaper(): Promise<WallpaperStatus> {
  requireTauri();
  return invoke<WallpaperStatus>("stop_wallpaper");
}

export function pauseWallpaper(): Promise<WallpaperStatus> {
  requireTauri();
  return invoke<WallpaperStatus>("pause_wallpaper");
}

export function resumeWallpaper(): Promise<WallpaperStatus> {
  requireTauri();
  return invoke<WallpaperStatus>("resume_wallpaper");
}

export function toggleWallpaper(): Promise<WallpaperStatus> {
  requireTauri();
  return invoke<WallpaperStatus>("toggle_wallpaper");
}

export function applyNext(): Promise<WallpaperStatus> {
  requireTauri();
  return invoke<WallpaperStatus>("apply_next");
}

/** Audible volume preview while the slider is dragged (not persisted). */
export function previewVolume(volume: number): Promise<void> {
  requireTauri();
  return invoke<void>("preview_volume", { volume });
}

/* ------------------------------------------------------------------ */
/*  Discover (online MP4 wallpapers)                                   */
/* ------------------------------------------------------------------ */

export function searchWallpapers(
  query: string,
  page: number,
  quality?: string
): Promise<DiscoverItem[]> {
  requireTauri();
  return invoke<DiscoverItem[]>("search_wallpapers", {
    query,
    page,
    quality: quality || null,
  });
}

export function downloadWallpaper(id: string, url: string, title: string): Promise<WallpaperItem> {
  requireTauri();
  return invoke<WallpaperItem>("download_wallpaper", { id, url, title });
}

export function openDiscoverSource(url: string): Promise<void> {
  requireTauri();
  return invoke<void>("open_source_url", { url });
}

export function onDiscoverDownload(
  cb: (progress: DiscoverDownloadProgress) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return Promise.resolve(() => {});
  return listen<DiscoverDownloadProgress>("discover://download", (event) => cb(event.payload));
}

/* ------------------------------------------------------------------ */
/*  Config / status / system                                           */
/* ------------------------------------------------------------------ */

export function getConfig(): Promise<AppConfig> {
  if (!isTauriRuntime()) return Promise.resolve(DEFAULT_CONFIG);
  return invoke<AppConfig>("get_config");
}

export function updateConfig(next: AppConfig): Promise<AppConfig> {
  requireTauri();
  return invoke<AppConfig>("update_config", { config: next });
}

export function getStatus(): Promise<WallpaperStatus> {
  if (!isTauriRuntime()) return Promise.resolve(IDLE_STATUS);
  return invoke<WallpaperStatus>("get_status");
}

export function getAppInfo(): Promise<AppInfo> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      version: "0.1.0",
      identifier: "com.tapeete.wallpaper",
      dataDir: "",
      libraryDir: "",
      platform: "Browser preview",
    });
  }
  return invoke<AppInfo>("get_app_info");
}

export function listMonitors(): Promise<MonitorInfo[]> {
  if (!isTauriRuntime()) return Promise.resolve([]);
  return invoke<MonitorInfo[]>("list_monitors");
}

export function openLibraryFolder(): Promise<void> {
  requireTauri();
  return invoke<void>("open_library_folder");
}

/* ------------------------------------------------------------------ */
/*  Dialogs + asset URLs                                               */
/* ------------------------------------------------------------------ */

export async function pickMp4Files(): Promise<string[]> {
  requireTauri();
  const selected = await open({
    title: "Choose MP4 videos",
    multiple: true,
    directory: false,
    filters: [{ name: "MP4 video", extensions: ["mp4"] }],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export function previewUrl(item: WallpaperItem): string {
  if (!item.previewPath) return "";
  if (!isTauriRuntime()) return "";
  return convertFileSrc(item.previewPath);
}

/* ------------------------------------------------------------------ */
/*  Backend events                                                     */
/* ------------------------------------------------------------------ */

export function onWallpaperStatus(cb: (status: WallpaperStatus) => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return Promise.resolve(() => {});
  return listen<WallpaperStatus>("wallpaper://status", (event) => cb(event.payload));
}

export function onOpenSettings(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return Promise.resolve(() => {});
  return listen("ui://open-settings", () => cb());
}

export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return "Something went wrong";
}
