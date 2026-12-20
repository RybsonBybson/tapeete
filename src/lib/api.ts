import type {
  AppConfig,
  AppInfo,
  MonitorInfo,
  WallpaperItem,
  WallpaperStatus,
} from "./types";
import { DEFAULT_CONFIG } from "./types";

const now = Date.now();
let config: AppConfig = { ...DEFAULT_CONFIG, volume: 65 };
let status: WallpaperStatus = {
  activeId: "a",
  state: "live",
  playing: true,
  userPaused: false,
  pausedReason: null,
  autoReasons: [],
  target: "primary",
  monitors: ["primary"],
  monitorCount: 2,
  fps: 60,
  startedAt: now - 65000,
  lastError: null,
};

const LIB: WallpaperItem[] = [
  { id: "a", title: "Neon Rain — Tokyo Alley", fileName: "neon-rain.mp4", addedAt: now - 86400000, width: 1920, height: 1080, durationMs: 42100, fps: 30, sizeBytes: 48234496, previewPath: "a" },
  { id: "b", title: "Mountain Lake Loop", fileName: "lake.mp4", addedAt: now - 172800000, width: 3840, height: 2160, durationMs: 18200, fps: 60, sizeBytes: 104857600, previewPath: "b" },
  { id: "c", title: "Pixel City Drive", fileName: "pixel-city.mp4", addedAt: now - 259200000, width: 2560, height: 1440, durationMs: 60000, fps: 24, sizeBytes: 73400320, previewPath: "c" },
  { id: "d", title: "Abstract Ink", fileName: "ink.mp4", addedAt: now - 345600000, width: 1920, height: 1080, durationMs: 12000, fps: 30, sizeBytes: 25165824, previewPath: "d" },
];

const MONITORS: MonitorInfo[] = [
  { id: "m1", name: "DELL U2720Q", label: "DELL U2720Q (Primary)", x: 0, y: 0, width: 3840, height: 2160, isPrimary: true },
  { id: "m2", name: "LG UltraGear", label: "LG UltraGear", x: 3840, y: 0, width: 2560, height: 1440, isPrimary: false },
];

const wait = <T,>(value: T) => Promise.resolve(value);

export const getLibrary = () =>
  wait(localStorage.getItem("mock-empty") ? [] : LIB);
export const importMp4 = (_path: string, _apply: boolean) => wait(LIB[0]);
export const removeWallpaper = (_id: string) => wait(status);
export const applyWallpaper = (id: string) => {
  status = { ...status, activeId: id, state: "live", playing: true, userPaused: false };
  return wait(status);
};
export const stopWallpaper = () => {
  status = { ...status, activeId: null, state: "idle", playing: false };
  return wait(status);
};
export const pauseWallpaper = () => wait(status);
export const resumeWallpaper = () => wait(status);
export const toggleWallpaper = () => {
  status = {
    ...status,
    userPaused: !status.userPaused,
    playing: status.userPaused,
    state: status.userPaused ? "paused" : "live",
  };
  return wait(status);
};
export const applyNext = () => wait(status);
export const getConfig = () => wait(config);
export const updateConfig = (next: AppConfig) => {
  config = next;
  return wait(config);
};
export const getStatus = () => wait(status);
export const getAppInfo = () =>
  wait<AppInfo>({
    version: "0.1.0",
    identifier: "com.tapeete.wallpaper",
    dataDir: "C:\\Users\\demo\\AppData\\Roaming\\com.tapeete.wallpaper",
    libraryDir: "C:\\Users\\demo\\AppData\\Roaming\\com.tapeete.wallpaper\\library",
    platform: "Windows 11",
  });
export const listMonitors = () => wait(MONITORS);
export const openLibraryFolder = () => wait(undefined);
export async function pickMp4Files(): Promise<string[]> {
  return [];
}
export function previewUrl(item: WallpaperItem): string {
  const colors = ["#4276C4", "#289443", "#B5348E", "#C45C43"];
  const c = colors[item.id.charCodeAt(0) % colors.length];
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 9"><rect width="16" height="9" fill="${c}"/><circle cx="8" cy="4.5" r="2" fill="#F4F2EE"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
export function onWallpaperStatus(_cb: (status: WallpaperStatus) => void) {
  return Promise.resolve(() => {});
}
export function onOpenSettings(_cb: () => void) {
  return Promise.resolve(() => {});
}
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return "Something went wrong";
}
