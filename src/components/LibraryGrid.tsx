import { useEffect, useRef, useState } from "react";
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
  LIBRARY_FILTER_MIN,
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
  filterFocusNonce: number;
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
  retrying,
  onTogglePause,
  onStop,
  onRetry,
}: {
  item: WallpaperItem;
  status: WallpaperStatus;
  config: AppConfig;
  monitors: MonitorInfo[];
  retrying: boolean;
  onTogglePause: () => void;
  onStop: () => void;
  onRetry: () => void;
}) {
  const summary = statusSummary(status);
  const autoText =
    status.autoReasons.length > 0
      ? status.autoReasons.map(autoReasonLabel).join(", ")
      : null;

  return (
    <section className="sketch border border-border bg-surface p-5 shadow-card sm:p-6">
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
              <Badge variant="live" className="h-6 gap-1.5 px-2.5">
                <span className="h-1.5 w-1.5 rounded-full bg-emerald animate-pulse-dot" />
                Live
              </Badge>
            )}
            {summary.tone === "paused" && (
              <Badge variant="paused" className="h-6 gap-1.5 px-2.5">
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
          <h2
            className="mt-1.5 truncate text-xl font-semibold tracking-tight text-ink"
            title={item.title}
          >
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
            <p className="mt-2 inline-flex items-center gap-1.5 rounded-full border border-amber/30 bg-amber-soft px-2.5 py-1 text-[11px] font-medium text-amber-light">
              <Icon name="shield-check" size={13} />
              Auto-pause: {autoText}
            </p>
          )}

          {status.lastError && (
            <div
              role="alert"
              className="mt-3 flex flex-col gap-2.5 rounded-2xl border border-coral/30 bg-coral-soft px-3.5 py-3 sm:flex-row sm:items-start sm:justify-between"
            >
              <div className="flex min-w-0 items-start gap-2.5">
                <Icon name="circle-alert" size={16} className="mt-0.5 shrink-0 text-coral-light" />
                <div className="min-w-0">
                  <p className="text-xs font-semibold text-coral-light">
                    Playback could not start
                  </p>
                  <p className="mt-0.5 break-words text-xs leading-relaxed text-ink-muted">
                    {status.lastError}
                  </p>
                </div>
              </div>
              <Button
                variant="outline"
                size="sm"
                className="h-8 shrink-0 self-start px-3"
                onClick={onRetry}
                disabled={retrying}
              >
                <Icon
                  name="refresh-cw"
                  size={15}
                  className={retrying ? "animate-spin" : undefined}
                />
                {retrying ? "Trying…" : "Try again"}
              </Button>
            </div>
          )}

          <p className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[11px] text-ink-faint">
            <span className="inline-flex items-center gap-1.5">
              <Icon name="monitor" size={13} className="text-cobalt" />
              <span className="truncate" title={targetDisplayName(status.target, monitors)}>
                {targetDisplayName(status.target, monitors)}
              </span>
            </span>
            <span className="inline-flex items-center gap-1.5">
              <Icon name="gauge" size={13} className="text-emerald" />
              {config.fps} FPS preference
            </span>
            {status.startedAt && <span>Started {formatClock(status.startedAt)}</span>}
          </p>

          <div className="mt-4 flex flex-wrap gap-2">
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
  filterFocusNonce,
  onImport,
  onOpenFolder,
  onApply,
  onRemove,
  onTogglePause,
  onStop,
}: LibraryGridProps) {
  const [filter, setFilter] = useState("");
  const filterInputRef = useRef<HTMLInputElement>(null);

  const activeItem = items.find((item) => item.id === status.activeId) ?? null;
  const showFilter = items.length >= LIBRARY_FILTER_MIN;
  const activeFilter = showFilter ? filter.trim() : "";
  const normalizedFilter = activeFilter.toLowerCase();
  const filterActive = normalizedFilter.length > 0;
  const visibleItems = filterActive
    ? items.filter((item) => item.title.toLowerCase().includes(normalizedFilter))
    : items;

  /* The library can shrink below the filter threshold after removals. */
  useEffect(() => {
    if (!showFilter) setFilter("");
  }, [showFilter]);

  /* Focus request from the `/` shortcut handled in App. */
  useEffect(() => {
    if (filterFocusNonce === 0) return;
    const input = filterInputRef.current;
    if (!input) return;
    input.focus();
    input.select();
  }, [filterFocusNonce]);

  const clearFilter = () => {
    setFilter("");
    filterInputRef.current?.focus();
  };

  return (
    <div className="space-y-8">
      <div className="space-y-4">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <div className="flex items-center gap-2.5">
              <Icon name="library" size={24} className="text-cobalt" />
              <h1 className="text-2xl font-semibold tracking-tight text-ink">Your library</h1>
              <Badge variant="default" className="px-2.5 py-1 tabular-nums">
                {filterActive
                  ? `${visibleItems.length} of ${items.length}`
                  : items.length}{" "}
                {items.length === 1 ? "wallpaper" : "wallpapers"}
              </Badge>
            </div>
            <p className="mt-2 text-sm text-ink-muted">Pick a tile to send it live.</p>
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

        {showFilter && (
          <div className="relative w-full max-w-sm">
            <Icon
              name="search"
              size={17}
              className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-ink-faint"
            />
            <input
              ref={filterInputRef}
              type="search"
              value={filter}
              onChange={(event) => setFilter(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== "Escape") return;
                if (filter) {
                  event.preventDefault();
                  setFilter("");
                } else {
                  filterInputRef.current?.blur();
                }
              }}
              placeholder="Filter your library by title…"
              aria-label="Filter library by title"
              title="Filter your library by title (press / to focus, Esc to clear)"
              autoComplete="off"
              spellCheck={false}
              className="peer h-10 w-full rounded-full border border-border bg-surface pl-10 pr-11 text-sm text-ink outline-none transition-colors placeholder:text-ink-faint focus:border-cobalt [&::-webkit-search-cancel-button]:hidden"
            />
            {filter ? (
              <button
                type="button"
                aria-label="Clear library filter"
                title="Clear filter"
                onClick={clearFilter}
                className="absolute right-2.5 top-1/2 flex h-7 w-7 -translate-y-1/2 items-center justify-center rounded-full text-ink-faint outline-none transition-colors hover:bg-surface-2 hover:text-ink focus-visible:ring-2 focus-visible:ring-cobalt/70"
              >
                <Icon name="x" size={15} />
              </button>
            ) : (
              <kbd
                aria-hidden="true"
                className="pointer-events-none absolute right-3 top-1/2 hidden h-6 min-w-6 -translate-y-1/2 items-center justify-center rounded-md border border-border bg-surface-2 px-1.5 text-[10px] font-semibold text-ink-faint peer-focus:hidden sm:inline-flex"
              >
                /
              </kbd>
            )}
          </div>
        )}
        {filterActive && (
          <p className="sr-only" role="status" aria-live="polite">
            {visibleItems.length} of {items.length} wallpapers match {activeFilter}.
          </p>
        )}
      </div>

      {activeItem && (
        <NowLivePanel
          item={activeItem}
          status={status}
          config={config}
          monitors={monitors}
          retrying={applyingId === activeItem.id}
          onTogglePause={onTogglePause}
          onStop={onStop}
          onRetry={() => onApply(activeItem.id)}
        />
      )}

      {visibleItems.length === 0 ? (
        <div className="sketch flex flex-col items-center justify-center gap-4 border border-border bg-surface px-6 py-14 text-center">
          <div className="sketch-sm flex h-12 w-12 items-center justify-center bg-surface-2 text-ink-muted">
            <Icon name="search" size={24} />
          </div>
          <div>
            <h2 className="text-base font-semibold text-ink">
              No wallpapers match “{activeFilter}”
            </h2>
            <p className="mx-auto mt-1.5 max-w-md text-sm leading-relaxed text-ink-muted">
              Try a shorter or different word, or clear the filter to see all {items.length}{" "}
              {items.length === 1 ? "wallpaper" : "wallpapers"} again.
            </p>
          </div>
          <Button variant="secondary" onClick={clearFilter}>
            <Icon name="x" size={16} />
            Clear filter
          </Button>
        </div>
      ) : (
        <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
          {visibleItems.map((item) => {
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
      )}

      <p className="flex items-center justify-center gap-2 pt-1 text-center text-xs text-ink-faint">
        <Icon name="shield-check" size={14} />
        Stored locally on this PC.
      </p>
    </div>
  );
}
