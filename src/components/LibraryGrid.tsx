import { Icon } from "@/components/Doodle";
import { WallpaperCard } from "@/components/WallpaperCard";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { previewUrl } from "@/lib/api";
import type { AppConfig, MonitorInfo, WallpaperItem, WallpaperStatus } from "@/lib/types";
import {
  autoReasonLabel,
  formatBytes,
  formatClock,
  formatDuration,
  formatResolution,
  formatSourceFps,
  statusSummary,
  targetDisplayName,
} from "@/lib/utils";

interface LibraryGridProps {
  items: WallpaperItem[];
  status: WallpaperStatus;
  config: AppConfig;
  monitors: MonitorInfo[];
  importing: boolean;
  applyingId: string | null;
  onImport: () => void;
  onOpenFolder: () => void;
  onApply: (id: string) => void;
  onRemove: (item: WallpaperItem) => void;
  onTogglePause: () => void;
  onStop: () => void;
}

function NowLivePanel({
  item,
  status,
  config,
  monitors,
  onTogglePause,
  onStop,
}: {
  item: WallpaperItem;
  status: WallpaperStatus;
  config: AppConfig;
  monitors: MonitorInfo[];
  onTogglePause: () => void;
  onStop: () => void;
}) {
  const summary = statusSummary(status);
  const autoText =
    status.autoReasons.length > 0
      ? status.autoReasons.map(autoReasonLabel).join(", ")
      : null;

  return (
    <section className="rounded-3xl border border-border bg-surface p-5 shadow-card sm:p-6">
      <div className="flex flex-col gap-5 lg:flex-row lg:items-center">
        <div className="relative aspect-video w-full shrink-0 overflow-hidden rounded-2xl border border-border bg-surface-2 lg:w-60">
          <img
            src={previewUrl(item)}
            alt={`Preview of ${item.title}`}
            decoding="async"
            draggable={false}
            className="h-full w-full object-cover"
          />
          <div className="absolute left-3 top-3">
            {summary.tone === "live" && (
              <Badge variant="live" className="h-6 gap-1.5 bg-[#0C2B22] px-2.5">
                <span className="h-1.5 w-1.5 rounded-full bg-emerald animate-pulse-dot" />
                Live
              </Badge>
            )}
            {summary.tone === "paused" && (
              <Badge variant="paused" className="h-6 gap-1.5 bg-[#2E230E] px-2.5">
                <span className="h-1.5 w-1.5 rounded-full bg-amber" />
                Paused
              </Badge>
            )}
          </div>
        </div>

        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-[11px] font-semibold uppercase tracking-[0.18em] text-ink-faint">
              On your desktop now
            </span>
            <span className="text-[11px] font-medium text-ink-faint" title={summary.label}>
              · {summary.label}
            </span>
          </div>
          <h2 className="mt-1.5 truncate text-xl font-semibold tracking-tight text-ink" title={item.title}>
            {item.title}
          </h2>
          <p className="mt-1.5 text-sm text-ink-muted">
            {formatResolution(item.width, item.height)}
            <span className="mx-1.5 text-ink-faint">·</span>
            {formatDuration(item.durationMs)}
            <span className="mx-1.5 text-ink-faint">·</span>
            {formatSourceFps(item.fps)} source
            <span className="mx-1.5 text-ink-faint">·</span>
            {formatBytes(item.sizeBytes)}
          </p>
          {autoText && (
            <p className="mt-2 inline-flex items-center gap-1.5 rounded-full border border-amber/30 bg-amber-soft px-2.5 py-1 text-[11px] font-medium text-[#FFC46B]">
              <Icon name="shield-check" size={13} />
              Auto-pause active: {autoText}
            </p>
          )}
          {status.startedAt && (
            <p className="mt-2 text-xs text-ink-faint">Started {formatClock(status.startedAt)}</p>
          )}

          <div className="mt-5 flex flex-wrap gap-2">
            <Button
              variant={status.userPaused ? "success" : "secondary"}
              size="sm"
              className="h-9 px-4"
              onClick={onTogglePause}
            >
              <Icon name={status.userPaused ? "play" : "pause"} size={16} />
              {status.userPaused ? "Resume" : "Pause"}
            </Button>
            <Button variant="outline" size="sm" className="h-9 px-4" onClick={onStop}>
              <Icon name="ban" size={16} />
              Stop
            </Button>
          </div>
        </div>

        <div className="grid shrink-0 grid-cols-2 gap-3 lg:w-56 lg:grid-cols-1">
          <div className="rounded-2xl border border-border bg-[#12151D] px-4 py-3">
            <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-ink-faint">
              Output
            </div>
            <div className="mt-1.5 flex items-center gap-2 text-sm font-semibold text-ink">
              <Icon name="monitor" size={16} className="text-cobalt" />
              <span className="truncate" title={targetDisplayName(status.target, monitors)}>
                {targetDisplayName(status.target, monitors)}
              </span>
            </div>
          </div>
          <div className="rounded-2xl border border-border bg-[#12151D] px-4 py-3">
            <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-ink-faint">
              Target rate
            </div>
            <div className="mt-1.5 flex items-center gap-2 text-sm font-semibold text-ink">
              <Icon name="gauge" size={16} className="text-emerald" />
              {config.fps} FPS preference
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

export function LibraryGrid({
  items,
  status,
  config,
  monitors,
  importing,
  applyingId,
  onImport,
  onOpenFolder,
  onApply,
  onRemove,
  onTogglePause,
  onStop,
}: LibraryGridProps) {
  const activeItem = items.find((item) => item.id === status.activeId) ?? null;

  return (
    <div className="space-y-8">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <Icon name="library" size={24} className="text-cobalt" />
            <h1 className="text-2xl font-semibold tracking-tight text-ink">Your library</h1>
            <Badge variant="default" className="px-2.5 py-1">
              {items.length} {items.length === 1 ? "wallpaper" : "wallpapers"}
            </Badge>
          </div>
          <p className="mt-2 text-sm text-ink-muted">
            Pick any tile to send it live behind your desktop icons. Thumbnails stay static to
            keep memory low.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <Button variant="ghost" size="sm" className="h-10 px-4" onClick={onOpenFolder}>
            <Icon name="folder-open" size={18} />
            Open folder
          </Button>
          <Button className="h-10 px-5" onClick={onImport} disabled={importing}>
            <Icon
              name={importing ? "refresh-cw" : "plus"}
              size={18}
              className={importing ? "animate-spin" : undefined}
            />
            {importing ? "Importing…" : "Import MP4"}
          </Button>
        </div>
      </div>

      {activeItem && (
        <NowLivePanel
          item={activeItem}
          status={status}
          config={config}
          monitors={monitors}
          onTogglePause={onTogglePause}
          onStop={onStop}
        />
      )}

      <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
        {items.map((item) => {
          const active = item.id === status.activeId;
          return (
            <WallpaperCard
              key={item.id}
              item={item}
              active={active}
              live={active && status.playing}
              userPaused={status.userPaused}
              busy={applyingId === item.id}
              onApply={() => onApply(item.id)}
              onRemove={() => onRemove(item)}
            />
          );
        })}
      </div>

      <p className="flex items-center justify-center gap-2 pt-1 text-center text-xs text-ink-faint">
        <Icon name="shield-check" size={14} />
        Videos are copied to your local AppData library folder and never leave this PC.
      </p>
    </div>
  );
}
