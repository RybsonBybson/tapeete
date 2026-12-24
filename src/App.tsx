import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AboutDialog } from "@/components/AboutDialog";
import { DeleteDialog } from "@/components/DeleteDialog";
import { DiscoverView } from "@/components/DiscoverView";
import { DropOverlay } from "@/components/DropOverlay";
import { FeatureCards } from "@/components/FeatureCards";
import { Footer } from "@/components/Footer";
import { Hero } from "@/components/Hero";
import { LibraryGrid } from "@/components/LibraryGrid";
import { Logo } from "@/components/Logo";
import { SettingsSheet } from "@/components/SettingsSheet";
import { Titlebar } from "@/components/Titlebar";
import { useUpdate } from "@/components/UpdateProvider";
import { Toaster, toast } from "@/components/ui/sonner";
import * as api from "@/lib/api";
import {
  DEFAULT_CONFIG,
  IDLE_STATUS,
  type AppConfig,
  type AppInfo,
  type AppView,
  type MonitorInfo,
  type WallpaperItem,
  type WallpaperStatus,
} from "@/lib/types";
import { isMp4Path, LIBRARY_FILTER_MIN, targetDisplayName } from "@/lib/utils";

function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export default function App() {
  const [library, setLibraryState] = useState<WallpaperItem[]>([]);
  const [status, setStatus] = useState<WallpaperStatus>(IDLE_STATUS);
  const [config, setConfigState] = useState<AppConfig | null>(null);
  const [monitors, setMonitorsState] = useState<MonitorInfo[]>([]);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [ready, setReady] = useState(false);

  const [importing, setImporting] = useState(false);
  const [applyingId, setApplyingId] = useState<string | null>(null);
  const [removing, setRemoving] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<WallpaperItem | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [dragActive, setDragActive] = useState(false);
  const [view, setView] = useState<AppView>("library");
  const [searchFocusNonce, setSearchFocusNonce] = useState(0);
  const [libraryFocusNonce, setLibraryFocusNonce] = useState(0);

  const configRef = useRef<AppConfig | null>(null);
  const libraryRef = useRef<WallpaperItem[]>([]);
  const monitorsRef = useRef<MonitorInfo[]>([]);
  const importingRef = useRef(false);
  const applyingRef = useRef<string | null>(null);
  const saveChainRef = useRef<Promise<void>>(Promise.resolve());
  const autoUpdateRanRef = useRef(false);
  const { checkForUpdate, downloadUpdate } = useUpdate();

  const setConfig = useCallback((next: AppConfig) => {
    configRef.current = next;
    setConfigState(next);
  }, []);

  const setLibrary = useCallback((items: WallpaperItem[]) => {
    libraryRef.current = items;
    setLibraryState(items);
  }, []);

  const setMonitors = useCallback((items: MonitorInfo[]) => {
    monitorsRef.current = items;
    setMonitorsState(items);
  }, []);

  /* ------------------------------------------------------------------ */
  /*  Initial load + backend event listeners                             */
  /* ------------------------------------------------------------------ */
  useEffect(() => {
    let alive = true;
    let unlistenStatus: UnlistenFn | undefined;
    let unlistenSettings: UnlistenFn | undefined;

    const registerListeners = async () => {
      try {
        const first = await api.onWallpaperStatus((next) => {
          if (alive) setStatus(next);
        });
        if (!alive) {
          first();
          return;
        }
        unlistenStatus = first;

        const second = await api.onOpenSettings(() => {
          if (alive) setSettingsOpen(true);
        });
        if (!alive) {
          second();
          return;
        }
        unlistenSettings = second;
      } catch {
        // Running outside Tauri (plain browser preview) - events are unavailable.
      }
    };

    const load = async () => {
      try {
        const [lib, st, cfg, info, mons] = await Promise.all([
          api.getLibrary(),
          api.getStatus(),
          api.getConfig(),
          api.getAppInfo(),
          api.listMonitors(),
        ]);
        if (!alive) return;
        setLibrary(lib);
        setStatus(st);
        setConfig(cfg);
        setAppInfo(info);
        setMonitors(mons);
      } catch (error) {
        if (alive) {
          toast.error("Could not reach the wallpaper service", {
            description: api.errorMessage(error),
          });
        }
      } finally {
        if (alive) setReady(true);
      }
    };

    void load();
    void registerListeners();

    return () => {
      alive = false;
      unlistenStatus?.();
      unlistenSettings?.();
    };
  }, [setConfig, setLibrary, setMonitors]);

  /* Refresh the display list whenever the settings sheet opens. */
  useEffect(() => {
    if (!settingsOpen) return;
    let alive = true;
    api
      .listMonitors()
      .then((mons) => {
        if (alive) setMonitors(mons);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [settingsOpen, setMonitors]);

  /* ------------------------------------------------------------------ */
  /*  Auto-update: check on launch and pre-download when enabled          */
  /* ------------------------------------------------------------------ */
  useEffect(() => {
    if (!ready || !config?.autoUpdate || autoUpdateRanRef.current) return;
    autoUpdateRanRef.current = true;
    void (async () => {
      const info = await checkForUpdate();
      if (info) await downloadUpdate();
    })();
  }, [ready, config?.autoUpdate, checkForUpdate, downloadUpdate]);

  /* ------------------------------------------------------------------ */
  /*  Config persistence (serialized so the last change always wins)     */
  /* ------------------------------------------------------------------ */
  const saveConfig = useCallback(
    (patch: Partial<AppConfig>) => {
      const current = configRef.current;
      if (!current) return;
      const next = { ...current, ...patch };
      setConfig(next);

      saveChainRef.current = saveChainRef.current.then(async () => {
        try {
          const saved = await api.updateConfig(next);
          if (configRef.current === next) setConfig(saved);
        } catch (error) {
          if (configRef.current === next) setConfig(current);
          toast.error("Could not save settings", {
            description: api.errorMessage(error),
          });
        }
      });
    },
    [setConfig]
  );

  const handleVolumePreview = useCallback(
    (volume: number) => {
      const current = configRef.current;
      if (!current) return;
      setConfig({ ...current, volume });
      // Audible feedback while dragging; the committed value is saved on release.
      if (api.isTauriRuntime()) {
        void api.previewVolume(volume).catch(() => {});
      }
    },
    [setConfig]
  );

  const handleVolumeCommit = useCallback(
    (volume: number) => {
      saveConfig({ volume });
    },
    [saveConfig]
  );

  /* ------------------------------------------------------------------ */
  /*  Import flow: copy -> first frame -> static wallpaper -> live       */
  /* ------------------------------------------------------------------ */
  const runImport = useCallback(
    async (paths: string[]) => {
      if (importingRef.current) {
        toast.message("Still importing", {
          description: "Wait for the current import to finish.",
        });
        return;
      }

      const mp4s = paths.filter(isMp4Path);
      const skipped = paths.length - mp4s.length;
      if (skipped > 0) {
        toast.warning(`Skipped ${skipped} non-MP4 file${skipped === 1 ? "" : "s"}`, {
          description: "tapeete only plays .mp4 videos.",
        });
      }
      if (mp4s.length === 0) return;

      importingRef.current = true;
      setImporting(true);
      try {
        for (let index = 0; index < mp4s.length; index += 1) {
          const path = mp4s[index];
          const isLast = index === mp4s.length - 1;
          try {
            const item = await api.importMp4(path, isLast);
            setLibrary(await api.getLibrary());
            const st = await api.getStatus();
            setStatus(st);

            if (isLast) {
              if (st.lastError) {
                toast.error(`"${item.title}" imported, but playback could not start`, {
                  description: st.lastError,
                });
              } else {
                toast.success(`"${item.title}" is now live`, {
                  description: `Playing on ${targetDisplayName(st.target, monitorsRef.current)}.`,
                });
              }
            } else {
              toast.success(`"${item.title}" added to library`);
            }
          } catch (error) {
            toast.error(`Could not import "${baseName(path)}"`, {
              description: api.errorMessage(error),
            });
          }
        }
      } finally {
        try {
          setLibrary(await api.getLibrary());
        } catch {
          // keep the previous list
        }
        try {
          setStatus(await api.getStatus());
        } catch {
          // keep the previous status
        }
        importingRef.current = false;
        setImporting(false);
      }
    },
    [setLibrary]
  );

  const handleImportClick = useCallback(async () => {
    if (importingRef.current) return;
    try {
      const files = await api.pickMp4Files();
      if (files.length > 0) await runImport(files);
    } catch (error) {
      toast.error("Could not open the file picker", {
        description: api.errorMessage(error),
      });
    }
  }, [runImport]);

  /* Drag & drop anywhere on the window (Tauri webview drag-drop events). */
  useEffect(() => {
    let alive = true;
    let unlisten: UnlistenFn | undefined;
    let webview: ReturnType<typeof getCurrentWebview>;
    try {
      webview = getCurrentWebview();
    } catch {
      // Not running inside Tauri.
      return;
    }
    webview
      .onDragDropEvent((event) => {
        if (!alive) return;
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setDragActive(true);
        } else if (payload.type === "drop") {
          setDragActive(false);
          if (payload.paths.length > 0) {
            setView("library");
            void runImport(payload.paths);
          }
        } else {
          setDragActive(false);
        }
      })
      .then((fn) => {
        if (alive) unlisten = fn;
        else fn();
      })
      .catch(() => {});
    return () => {
      alive = false;
      unlisten?.();
    };
  }, [runImport]);

  /* ------------------------------------------------------------------ */
  /*  Keyboard shortcuts: Ctrl+1/2 views, Ctrl+K Discover search, `/`    */
  /*  contextual search/filter, Ctrl+, settings. `/` ignores text        */
  /*  fields; every shortcut pauses while a dialog/sheet is open.        */
  /* ------------------------------------------------------------------ */
  useEffect(() => {
    const isEditable = (target: EventTarget | null) => {
      if (!(target instanceof HTMLElement)) return false;
      if (target.isContentEditable) return true;
      return target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT";
    };
    const hasOpenModal = () =>
      document.querySelector(
        '[role="dialog"][data-state="open"], [role="alertdialog"][data-state="open"]'
      ) !== null;

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || hasOpenModal()) return;
      const key = event.key.toLowerCase();

      if (event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey) {
        if (key === "1") {
          event.preventDefault();
          setView("library");
          return;
        }
        if (key === "2") {
          event.preventDefault();
          setView("discover");
          return;
        }
        if (key === "k") {
          event.preventDefault();
          setView("discover");
          setSearchFocusNonce((nonce) => nonce + 1);
          return;
        }
        if (event.code === "Comma" || key === ",") {
          event.preventDefault();
          setSettingsOpen(true);
        }
        return;
      }

      if (event.ctrlKey || event.altKey || event.metaKey) return;
      if (isEditable(event.target)) return;

      if (key === "/") {
        if (view === "discover") {
          event.preventDefault();
          setSearchFocusNonce((nonce) => nonce + 1);
        } else if (ready && libraryRef.current.length >= LIBRARY_FILTER_MIN) {
          event.preventDefault();
          setLibraryFocusNonce((nonce) => nonce + 1);
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [view, ready]);

  /* ------------------------------------------------------------------ */
  /*  Library actions                                                    */
  /* ------------------------------------------------------------------ */
  const handleApply = useCallback(async (id: string) => {
    if (applyingRef.current) return;
    applyingRef.current = id;
    setApplyingId(id);
    try {
      const st = await api.applyWallpaper(id);
      setStatus(st);
      const item = libraryRef.current.find((entry) => entry.id === id);
      toast.success(`"${item?.title ?? "Wallpaper"}" is now live`, {
        description: `Playing on ${targetDisplayName(st.target, monitorsRef.current)}.`,
      });
    } catch (error) {
      toast.error("Could not start that wallpaper", {
        description: api.errorMessage(error),
      });
      try {
        setStatus(await api.getStatus());
      } catch {
        // keep the previous status
      }
    } finally {
      applyingRef.current = null;
      setApplyingId(null);
    }
  }, []);

  const handleTogglePause = useCallback(async () => {
    try {
      const st = await api.toggleWallpaper();
      setStatus(st);
    } catch (error) {
      toast.error("Could not pause or resume playback", {
        description: api.errorMessage(error),
      });
    }
  }, []);

  const handleStop = useCallback(async () => {
    try {
      const st = await api.stopWallpaper();
      setStatus(st);
      toast("Live wallpaper stopped", {
        description: "Your desktop keeps the last preview as a static image.",
      });
    } catch (error) {
      toast.error("Could not stop playback", {
        description: api.errorMessage(error),
      });
    }
  }, []);

  const handleConfirmRemove = useCallback(async () => {
    if (!deleteTarget || removing) return;
    const target = deleteTarget;
    setRemoving(true);
    try {
      const st = await api.removeWallpaper(target.id);
      setStatus(st);
      setLibrary(await api.getLibrary());
      toast.success(`Removed "${target.title}"`, {
        description: st.activeId
          ? "The next wallpaper in your library is now live."
          : undefined,
      });
      setDeleteTarget(null);
    } catch (error) {
      toast.error("Could not remove that wallpaper", {
        description: api.errorMessage(error),
      });
    } finally {
      setRemoving(false);
    }
  }, [deleteTarget, removing, setLibrary]);

  const handleOpenFolder = useCallback(async () => {
    try {
      await api.openLibraryFolder();
    } catch (error) {
      toast.error("Could not open the library folder", {
        description: api.errorMessage(error),
      });
    }
  }, []);

  /* Discover download -> backend imports and applies it; refresh the shared state. */
  const handleDiscoverDownloaded = useCallback(
    async (item: WallpaperItem) => {
      try {
        const [lib, st] = await Promise.all([api.getLibrary(), api.getStatus()]);
        setLibrary(lib);
        setStatus(st);
        if (st.lastError) {
          toast.error(`"${item.title}" downloaded, but playback could not start`, {
            description: st.lastError,
          });
        } else {
          toast.success(`"${item.title}" is now live`, {
            description: `Playing on ${targetDisplayName(st.target, monitorsRef.current)}.`,
          });
        }
      } catch {
        toast.success(`"${item.title}" downloaded to your library`);
      }
    },
    [setLibrary]
  );

  const effectiveConfig = config ?? DEFAULT_CONFIG;
  const version = appInfo?.version ?? "0.1.0";
  const libraryIds = useMemo(() => new Set(library.map((item) => item.id)), [library]);

  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-base text-ink">
      <Titlebar
        view={view}
        onViewChange={setView}
        status={status}
        monitors={monitors}
        onOpenSettings={() => setSettingsOpen(true)}
        onOpenAbout={() => setAboutOpen(true)}
      />

      <main className="relative min-h-0 flex-1 overflow-hidden">
        <div
          hidden={view !== "library"}
          className="scroll-slim h-full overflow-y-auto overflow-x-hidden"
        >
          <div className="mx-auto w-full max-w-5xl px-8 py-10">
          {!ready ? (
            <div className="flex min-h-[52vh] flex-col items-center justify-center gap-5 text-center">
              <Logo className="h-14 w-14 -rotate-2" />
              <div>
                <div className="text-sm font-semibold text-ink">
                  Waking up the wallpaper engine…
                </div>
                <div className="mt-1 text-xs text-ink-faint">
                  Loading your library and native playback status
                </div>
              </div>
            </div>
          ) : library.length === 0 ? (
            <div className="space-y-12">
              <Hero
                importing={importing}
                onImport={handleImportClick}
                onDiscover={() => setView("discover")}
              />
              <FeatureCards />
            </div>
          ) : (
            <LibraryGrid
              items={library}
              status={status}
              config={effectiveConfig}
              monitors={monitors}
              importing={importing}
              applyingId={applyingId}
              filterFocusNonce={libraryFocusNonce}
              onImport={handleImportClick}
              onOpenFolder={handleOpenFolder}
              onApply={handleApply}
              onRemove={setDeleteTarget}
              onTogglePause={handleTogglePause}
              onStop={handleStop}
            />
          )}
          </div>
        </div>

        <div
          hidden={view !== "discover"}
          className="scroll-slim h-full overflow-y-auto overflow-x-hidden"
        >
          <div className="mx-auto w-full max-w-6xl px-8 py-10">
            <DiscoverView
              active={ready && view === "discover"}
              focusSearchNonce={searchFocusNonce}
              libraryIds={libraryIds}
              onDownloaded={handleDiscoverDownloaded}
              onApplyExisting={handleApply}
            />
          </div>
        </div>
      </main>

      <Footer version={version} />
      <DropOverlay visible={dragActive} />

      {config && (
        <SettingsSheet
          open={settingsOpen}
          onOpenChange={setSettingsOpen}
          config={config}
          monitors={monitors}
          version={version}
          onUpdate={saveConfig}
          onVolumePreview={handleVolumePreview}
          onVolumeCommit={handleVolumeCommit}
          onOpenFolder={handleOpenFolder}
          onOpenAbout={() => {
            setSettingsOpen(false);
            setAboutOpen(true);
          }}
        />
      )}

      <AboutDialog open={aboutOpen} onOpenChange={setAboutOpen} appInfo={appInfo} />

      <DeleteDialog
        item={deleteTarget}
        busy={removing}
        onOpenChange={(open) => {
          if (!open && !removing) setDeleteTarget(null);
        }}
        onConfirm={handleConfirmRemove}
      />

      <Toaster />
    </div>
  );
}
