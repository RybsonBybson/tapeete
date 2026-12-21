import { relaunch as relaunchProcess } from "@tauri-apps/plugin-process";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { useCallback, useEffect, useRef, useState } from "react";

/**
 * Auto-update bridge.
 *
 * The native Tauri updater plugin verifies an Ed25519 signature on every
 * download (the public key lives in `src-tauri/tauri.conf.json`), so an update
 * can only ever come from a release signed with the project's private key.
 * Nothing is installed without an explicit restart.
 */

export type UpdatePhase =
  | "idle"
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "ready"
  | "installing"
  | "error";

export interface UpdateInfo {
  version: string;
  currentVersion: string;
  notes: string | null;
  date: string | null;
}

export interface UpdateState {
  phase: UpdatePhase;
  info: UpdateInfo | null;
  /** 0..100, or -1 when the server does not report a content length. */
  progress: number;
  error: string | null;
  checkedAt: number | null;
}

const INITIAL: UpdateState = {
  phase: "idle",
  info: null,
  progress: 0,
  error: null,
  checkedAt: null,
};

function toMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return "Could not reach the update server";
}

export interface Updater {
  state: UpdateState;
  /** Returns the available update (or null). Safe to call repeatedly. */
  checkForUpdate: () => Promise<UpdateInfo | null>;
  /** Downloads the update that `checkForUpdate` found. */
  downloadUpdate: () => Promise<void>;
  /** Applies the downloaded update and relaunches the app. */
  installUpdate: () => Promise<void>;
}

export function useUpdater(): Updater {
  const [state, setState] = useState<UpdateState>(INITIAL);
  const updateRef = useRef<Update | null>(null);
  const busyRef = useRef(false);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const safeSet = useCallback((next: (prev: UpdateState) => UpdateState) => {
    if (mountedRef.current) setState(next);
  }, []);

  const checkForUpdate = useCallback(async (): Promise<UpdateInfo | null> => {
    if (busyRef.current) return null;
    // Plain browser preview (vite without Tauri) has no IPC bridge; stay quiet.
    if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
      return null;
    }
    busyRef.current = true;
    safeSet((prev) => ({ ...prev, phase: "checking", error: null }));
    try {
      const update = await check();
      if (!update) {
        updateRef.current = null;
        safeSet(() => ({
          phase: "up-to-date",
          info: null,
          progress: 0,
          error: null,
          checkedAt: Date.now(),
        }));
        return null;
      }

      updateRef.current = update;
      const info: UpdateInfo = {
        version: update.version,
        currentVersion: update.currentVersion,
        notes: update.body ?? null,
        date: update.date ?? null,
      };
      safeSet(() => ({
        phase: "available",
        info,
        progress: 0,
        error: null,
        checkedAt: Date.now(),
      }));
      return info;
    } catch (error) {
      updateRef.current = null;
      safeSet(() => ({
        phase: "error",
        info: null,
        progress: 0,
        error: toMessage(error),
        checkedAt: Date.now(),
      }));
      return null;
    } finally {
      busyRef.current = false;
    }
  }, [safeSet]);

  const downloadUpdate = useCallback(async () => {
    const update = updateRef.current;
    if (!update || busyRef.current) return;
    busyRef.current = true;
    safeSet((prev) => ({ ...prev, phase: "downloading", progress: 0, error: null }));

    let total = 0;
    let received = 0;
    try {
      await update.download((event: DownloadEvent) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
          received = 0;
          safeSet((prev) => ({ ...prev, progress: total > 0 ? 0 : -1 }));
        } else if (event.event === "Progress") {
          received += event.data.chunkLength;
          safeSet((prev) => ({
            ...prev,
            progress: total > 0 ? Math.min(100, Math.round((received / total) * 100)) : -1,
          }));
        } else {
          safeSet((prev) => ({ ...prev, progress: 100 }));
        }
      });
      safeSet((prev) => ({ ...prev, phase: "ready", progress: 100 }));
    } catch (error) {
      safeSet((prev) => ({ ...prev, phase: "error", error: toMessage(error) }));
    } finally {
      busyRef.current = false;
    }
  }, [safeSet]);

  const installUpdate = useCallback(async () => {
    const update = updateRef.current;
    if (!update || busyRef.current) return;
    busyRef.current = true;
    safeSet((prev) => ({ ...prev, phase: "installing", error: null }));
    try {
      await update.install();
      // On Windows the NSIS installer replaces the files and relaunches the
      // app itself; relaunch() is the documented cross-platform fallback.
      await relaunchProcess();
    } catch (error) {
      safeSet((prev) => ({ ...prev, phase: "error", error: toMessage(error) }));
    } finally {
      busyRef.current = false;
    }
  }, [safeSet]);

  return { state, checkForUpdate, downloadUpdate, installUpdate };
}
