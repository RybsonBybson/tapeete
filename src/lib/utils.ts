import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";
import type { WallpaperStatus } from "./types";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 MB";
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "—";
  const total = Math.round(ms / 1000);
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export function formatResolution(width: number, height: number): string {
  if (!width || !height) return "Unknown size";
  return `${width} × ${height}`;
}

export function formatSourceFps(fps: number): string {
  if (!Number.isFinite(fps) || fps <= 0) return "—";
  return `${Math.round(fps * 100) / 100} fps`;
}

export function formatClock(unixSeconds: number): string {
  if (!unixSeconds) return "";
  const date = new Date(unixSeconds * 1000);
  const now = new Date();
  const sameDay =
    date.getFullYear() === now.getFullYear() &&
    date.getMonth() === now.getMonth() &&
    date.getDate() === now.getDate();
  const time = date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  if (sameDay) return `Today at ${time}`;
  return `${date.toLocaleDateString(undefined, { day: "numeric", month: "short" })} · ${time}`;
}

export function pauseReasonLabel(reason: string | null): string | null {
  switch (reason) {
    case "user":
      return "Paused by you";
    case "locked":
      return "Paused · Session locked";
    case "display":
      return "Paused · Display off";
    case "fullscreen":
      return "Paused · Fullscreen app";
    case "battery":
      return "Paused · On battery";
    default:
      return reason ? `Paused · ${reason}` : null;
  }
}

export interface StatusSummary {
  tone: "idle" | "live" | "paused";
  /** Full label, e.g. "Live" or "Paused · Fullscreen app". */
  label: string;
  /** Compact label for badges on cards. */
  shortLabel: string;
}

export function statusSummary(status: WallpaperStatus): StatusSummary {
  if (!status.activeId) {
    return { tone: "idle", label: "Idle", shortLabel: "Idle" };
  }
  if (status.playing) {
    return { tone: "live", label: "Live", shortLabel: "Live" };
  }
  const reason = status.pausedReason;
  const label = pauseReasonLabel(reason) ?? "Paused";
  const shortLabel = reason === "user" ? "Paused" : "Auto-paused";
  return { tone: "paused", label, shortLabel };
}

export function autoReasonLabel(reason: string): string {
  switch (reason) {
    case "locked":
      return "session locked";
    case "suspended":
      return "PC sleeping";
    case "display":
      return "display off";
    case "fullscreen":
      return "fullscreen app";
    case "battery":
      return "on battery";
    default:
      return reason;
  }
}

export function monitorTargetValue(monitorId: string): string {
  return `monitor:${monitorId}`;
}

export function targetDisplayName(
  target: string,
  monitors: { id: string; name: string; width: number; height: number }[]
): string {
  if (!target || target === "primary") return "Primary display";
  if (target === "all") return "All displays";
  const id = target.startsWith("monitor:") ? target.slice("monitor:".length) : target;
  const found = monitors.find((m) => m.id === id);
  return found ? `${found.name} · ${found.width}×${found.height}` : "Primary display";
}

export function isMp4Path(path: string): boolean {
  return path.toLowerCase().endsWith(".mp4");
}

/** Show the library title filter once the collection grows past a few entries. */
export const LIBRARY_FILTER_MIN = 6;
