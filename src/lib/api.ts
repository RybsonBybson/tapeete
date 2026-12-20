import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppConfig,
  AppInfo,
  MonitorInfo,
  WallpaperItem,
  WallpaperStatus,
} from "./types";

export const getLibrary = () => invoke<WallpaperItem[]>("get_library");

export const importMp4 = (path: string, apply: boolean) =>
  invoke<WallpaperItem>("import_mp4", { path, apply });

export const removeWallpaper = (id: string) =>
  invoke<WallpaperStatus>("remove_wallpaper", { id });

export const applyWallpaper = (id: string) =>
  invoke<WallpaperStatus>("apply_wallpaper", { id });

export const stopWallpaper = () => invoke<WallpaperStatus>("stop_wallpaper");

export const pauseWallpaper = () => invoke<WallpaperStatus>("pause_wallpaper");

export const resumeWallpaper = () => invoke<WallpaperStatus>("resume_wallpaper");

export const toggleWallpaper = () => invoke<WallpaperStatus>("toggle_wallpaper");

export const applyNext = () => invoke<WallpaperStatus>("apply_next");

export const getConfig = () => invoke<AppConfig>("get_config");

export const updateConfig = (config: AppConfig) =>
  invoke<AppConfig>("update_config", { config });

export const getStatus = () => invoke<WallpaperStatus>("get_status");

export const getAppInfo = () => invoke<AppInfo>("get_app_info");

export const listMonitors = () => invoke<MonitorInfo[]>("list_monitors");

export const openLibraryFolder = () => invoke<void>("open_library_folder");

export async function pickMp4Files(): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: false,
    title: "Choose MP4 videos",
    filters: [{ name: "MP4 video", extensions: ["mp4"] }],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export function previewUrl(item: WallpaperItem): string {
  return `${convertFileSrc(item.previewPath)}?v=${item.addedAt}`;
}

export function onWallpaperStatus(cb: (status: WallpaperStatus) => void): Promise<UnlistenFn> {
  return listen<WallpaperStatus>("wallpaper://status", (event) => cb(event.payload));
}

export function onOpenSettings(cb: () => void): Promise<UnlistenFn> {
  return listen("ui://open-settings", () => cb());
}

export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return "Something went wrong";
}
