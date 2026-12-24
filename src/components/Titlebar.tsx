import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState, type MouseEvent } from "react";
import { Icon } from "@/components/Doodle";
import { Logo } from "@/components/Logo";
import { useUpdate } from "@/components/UpdateProvider";
import type { AppView, MonitorInfo, WallpaperStatus } from "@/lib/types";
import { cn, statusSummary, targetDisplayName } from "@/lib/utils";
import { Badge } from "./ui/badge";

interface TitlebarProps {
  view: AppView;
  onViewChange: (view: AppView) => void;
  status: WallpaperStatus;
  monitors: MonitorInfo[];
  onOpenSettings: () => void;
  onOpenAbout: () => void;
}

const NAV_ITEMS: { value: AppView; label: string; icon: string; shortcut: string }[] = [
  { value: "library", label: "Library", icon: "library", shortcut: "Ctrl+1" },
  { value: "discover", label: "Discover", icon: "globe", shortcut: "Ctrl+2" },
];

function StatusPills({ status, monitors }: { status: WallpaperStatus; monitors: MonitorInfo[] }) {
  const summary = statusSummary(status);
  const hasDisplay = Boolean(status.activeId);

  return (
    <div className="flex items-center gap-2" aria-live="polite">
      {summary.tone === "live" && (
        <Badge variant="live" className="h-8 gap-2 px-3 text-xs">
          <span className="h-1.5 w-1.5 rounded-full bg-emerald animate-pulse-dot" />
          Live
        </Badge>
      )}
      {summary.tone === "paused" && (
        <Badge variant="paused" className="h-8 gap-2 px-3 text-xs" title={summary.label}>
          <span className="h-1.5 w-1.5 rounded-full bg-amber" />
          {summary.label}
        </Badge>
      )}
      {summary.tone === "idle" && (
        <Badge variant="default" className="h-8 gap-2 px-3 text-xs">
          <span className="h-1.5 w-1.5 rounded-full bg-ink-faint" />
          Idle
        </Badge>
      )}
      {hasDisplay && (
        <Badge
          variant="default"
          className="hidden h-8 max-w-[230px] gap-2 px-3 text-xs lg:inline-flex"
          title={targetDisplayName(status.target, monitors)}
        >
          <Icon name="monitor" size={15} className="text-ink-muted" />
          <span className="truncate">{targetDisplayName(status.target, monitors)}</span>
        </Badge>
      )}
    </div>
  );
}

function WindowButton({
  label,
  icon,
  onClick,
  danger = false,
}: {
  label: string;
  icon: string;
  onClick: () => void;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={cn(
        "flex h-8 w-9 items-center justify-center rounded-lg text-ink-muted outline-none transition-colors hover:bg-surface-2 hover:text-ink focus-visible:ring-2 focus-visible:ring-cobalt/70",
        danger && "hover:bg-coral hover:text-white"
      )}
    >
      <Icon name={icon} size={17} strokeWidth={3.2} />
    </button>
  );
}

export function Titlebar({
  view,
  onViewChange,
  status,
  monitors,
  onOpenSettings,
  onOpenAbout,
}: TitlebarProps) {
  const [maximized, setMaximized] = useState(false);
  const { state: updateState } = useUpdate();

  const updateNotice = (() => {
    switch (updateState.phase) {
      case "available":
        return {
          label: updateState.info ? `Update ${updateState.info.version}` : "Update",
          icon: "download",
          spin: false,
        };
      case "downloading":
        return {
          label: updateState.progress >= 0 ? `Update ${updateState.progress}%` : "Update",
          icon: "download",
          spin: false,
        };
      case "ready":
        return { label: "Restart to update", icon: "check", spin: false };
      case "installing":
        return { label: "Installing…", icon: "refresh-cw", spin: true };
      default:
        return null;
    }
  })();

  useEffect(() => {
    let win: ReturnType<typeof getCurrentWindow>;
    try {
      win = getCurrentWindow();
    } catch {
      // Plain browser preview (vite without Tauri) - no native window bridge.
      return;
    }
    let alive = true;
    let unlisten: (() => void) | undefined;

    const sync = async () => {
      try {
        const value = await win.isMaximized();
        if (alive) setMaximized(value);
      } catch {
        // ignore
      }
    };

    void sync();
    win
      .onResized(() => {
        void sync();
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
  }, []);

  const withWindow = (action: (win: ReturnType<typeof getCurrentWindow>) => Promise<unknown>) => {
    try {
      void action(getCurrentWindow()).catch(() => {});
    } catch {
      // Not running inside Tauri.
    }
  };
  const minimize = () => withWindow((win) => win.minimize());
  const toggleMaximize = () => withWindow((win) => win.toggleMaximize());
  const closeToTray = () => {
    // The Rust side intercepts CloseRequested, hides the window to the tray
    // and keeps the native wallpaper running.
    withWindow((win) => win.close());
  };
  const onHeaderDoubleClick = (event: MouseEvent<HTMLElement>) => {
    if ((event.target as HTMLElement).hasAttribute("data-tauri-drag-region")) {
      toggleMaximize();
    }
  };

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={onHeaderDoubleClick}
      className="relative z-30 flex h-16 shrink-0 items-center gap-3 border-b border-border bg-base pl-5 pr-2.5"
    >
      <div className="flex min-w-0 items-center gap-3" data-tauri-drag-region>
        <div data-tauri-drag-region className="shrink-0 -rotate-2">
          <Logo className="h-9 w-9" />
        </div>
        <div className="min-w-0" data-tauri-drag-region>
          <div
            data-tauri-drag-region
            className="truncate text-sm font-semibold tracking-tight text-ink"
          >
            tapeete
          </div>
          <div
            data-tauri-drag-region
            className="hidden truncate text-[11px] text-ink-faint lg:block"
          >
            Live video behind your desktop icons
          </div>
        </div>
      </div>

      <nav
        aria-label="Main navigation"
        className="ml-1 flex shrink-0 items-center gap-1 rounded-full border border-border bg-surface p-1"
      >
        {NAV_ITEMS.map((item) => {
          const selected = view === item.value;
          return (
            <button
              key={item.value}
              type="button"
              aria-current={selected ? "page" : undefined}
              aria-keyshortcuts={item.value === "library" ? "Control+1" : "Control+2"}
              title={`${item.label} (${item.shortcut})`}
              onClick={() => onViewChange(item.value)}
              className={cn(
                "inline-flex h-8 items-center gap-1.5 rounded-full px-3 text-xs font-semibold outline-none transition-colors focus-visible:ring-2 focus-visible:ring-cobalt/70",
                selected
                  ? "bg-surface-3 text-ink"
                  : "text-ink-muted hover:bg-surface-2 hover:text-ink"
              )}
            >
              <Icon name={item.icon} size={15} />
              {item.label}
            </button>
          );
        })}
      </nav>

      <div className="h-full min-w-4 flex-1" data-tauri-drag-region />

      <div className="flex items-center gap-2">
        <StatusPills status={status} monitors={monitors} />
        {updateNotice && (
          <button
            type="button"
            onClick={onOpenSettings}
            title={updateNotice.label}
            aria-label={updateNotice.label}
            className="outline-none focus-visible:ring-2 focus-visible:ring-cobalt/70"
          >
            <Badge variant="cobalt" className="h-8 gap-1.5 px-3 text-xs">
              <Icon
                name={updateNotice.icon}
                size={15}
                className={updateNotice.spin ? "animate-spin" : undefined}
              />
              <span className="max-w-[150px] truncate">{updateNotice.label}</span>
            </Badge>
          </button>
        )}
        <button
          type="button"
          aria-label="Open settings"
          aria-keyshortcuts="Control+,"
          title="Settings (Ctrl+,)"
          onClick={onOpenSettings}
          className="flex h-8 w-8 items-center justify-center rounded-full text-ink-muted outline-none transition-colors hover:bg-surface-2 hover:text-ink focus-visible:ring-2 focus-visible:ring-cobalt/70"
        >
          <Icon name="gear" size={17} />
        </button>
        <button
          type="button"
          aria-label="About tapeete"
          title="About"
          onClick={onOpenAbout}
          className="flex h-8 w-8 items-center justify-center rounded-full text-ink-muted outline-none transition-colors hover:bg-surface-2 hover:text-ink focus-visible:ring-2 focus-visible:ring-cobalt/70"
        >
          <Icon name="info" size={17} />
        </button>
      </div>

      <div className="mx-1 h-6 w-px bg-border" />

      <div className="flex items-center gap-0.5">
        <WindowButton label="Minimize" icon="win-minimize" onClick={minimize} />
        <WindowButton
          label={maximized ? "Restore" : "Maximize"}
          icon={maximized ? "restore" : "win-maximize"}
          onClick={toggleMaximize}
        />
        <WindowButton label="Close to tray" icon="x" onClick={closeToTray} danger />
      </div>
    </header>
  );
}
