export interface WallpaperItem {
  id: string;
  title: string;
  fileName: string;
  addedAt: number;
  width: number;
  height: number;
  durationMs: number;
  fps: number;
  sizeBytes: number;
  previewPath: string;
}

export interface MonitorInfo {
  id: string;
  name: string;
  label: string;
  x: number;
  y: number;
  width: number;
  height: number;
  isPrimary: boolean;
}

export interface WallpaperStatus {
  activeId: string | null;
  state: "idle" | "live" | "paused" | string;
  playing: boolean;
  userPaused: boolean;
  pausedReason: string | null;
  autoReasons: string[];
  target: string;
  monitors: string[];
  monitorCount: number;
  fps: number;
  startedAt: number | null;
  lastError: string | null;
}

export interface AppInfo {
  version: string;
  identifier: string;
  dataDir: string;
  libraryDir: string;
  platform: string;
}

export interface DiscoverItem {
  id: string;
  title: string;
  description: string;
  source: string;
  thumbnailUrl: string;
  previewUrl: string;
  downloadUrl: string;
  pageUrl: string;
  quality: string;
}

export interface DiscoverDownloadProgress {
  id: string;
  phase: "downloading" | "importing";
  received: number;
  total: number | null;
}

export type AppView = "library" | "discover";

export interface AppConfig {
  fps: number;
  muted: boolean;
  volume: number;
  monitor: string;
  pauseOnFullscreen: boolean;
  pauseOnLock: boolean;
  pauseOnBattery: boolean;
  autostart: boolean;
  startMinimized: boolean;
  autoUpdate: boolean;
  lastWallpaper: string | null;
}

export const IDLE_STATUS: WallpaperStatus = {
  activeId: null,
  state: "idle",
  playing: false,
  userPaused: false,
  pausedReason: null,
  autoReasons: [],
  target: "primary",
  monitors: [],
  monitorCount: 0,
  fps: 60,
  startedAt: null,
  lastError: null,
};

export const DEFAULT_CONFIG: AppConfig = {
  fps: 60,
  muted: true,
  volume: 60,
  monitor: "primary",
  pauseOnFullscreen: true,
  pauseOnLock: true,
  pauseOnBattery: false,
  autostart: false,
  startMinimized: false,
  autoUpdate: true,
  lastWallpaper: null,
};

export const FPS_OPTIONS = [24, 30, 60] as const;
