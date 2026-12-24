import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { Icon } from "@/components/Doodle";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { toast } from "@/components/ui/sonner";
import * as api from "@/lib/api";
import type { DiscoverItem, DiscoverDownloadProgress, WallpaperItem } from "@/lib/types";
import { cn } from "@/lib/utils";

const QUALITY_OPTIONS = [
  { value: "", label: "All", title: "Each source's default pick" },
  { value: "720p", label: "720p", title: "Mixkit, Coverr, DesktopHut preview and NASA" },
  {
    value: "1080p",
    label: "1080p",
    title: "Mixkit, Coverr, LiveWallpapers4Free, MoeWalls, WallpaperWaifu, MotionBGs, Vidsplay, Cutestock, NASA",
  },
  { value: "2K", label: "2K", title: "LiveWallpapers4Free (HEVC) and WallpaperWaifu" },
  { value: "4K", label: "4K", title: "LiveWallpapers4Free (HEVC), MoeWalls, WallpaperWaifu and MotionBGs" },
  { value: "8K", label: "8K", title: "LiveWallpapers4Free 8K (HEVC)" },
] as const;

const SOURCE_DOT: Record<string, string> = {
  Mixkit: "bg-emerald",
  Coverr: "bg-cobalt",
  DesktopHut: "bg-amber",
  LiveWallpapers4Free: "bg-coral",
  MoeWalls: "bg-emerald",
  WallpaperWaifu: "bg-cobalt",
  MotionBGs: "bg-amber",
  Vidsplay: "bg-coral",
  "Cutestock Footage": "bg-emerald",
  "ISO Republic": "bg-cobalt",
  NASA: "bg-amber",
};

const MAX_PAGE = 16;

const SAVED_SEARCH_KEY = "tapeete.discover.lastSearch";

interface SavedSearch {
  query: string;
  quality: string;
}

/** The last search survives restarts (local only, never leaves this PC). */
function readSavedSearch(): SavedSearch {
  try {
    if (typeof window === "undefined") return { query: "", quality: "" };
    const raw = window.localStorage.getItem(SAVED_SEARCH_KEY);
    if (!raw) return { query: "", quality: "" };
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object") return { query: "", quality: "" };
    const record = parsed as { query?: unknown; quality?: unknown };
    const query =
      typeof record.query === "string" ? record.query.trim().slice(0, 120) : "";
    const rawQuality = typeof record.quality === "string" ? record.quality : "";
    const quality = QUALITY_OPTIONS.some((option) => option.value === rawQuality)
      ? rawQuality
      : "";
    return { query, quality };
  } catch {
    return { query: "", quality: "" };
  }
}

function writeSavedSearch(search: SavedSearch) {
  try {
    if (typeof window === "undefined") return;
    if (!search.query && !search.quality) {
      window.localStorage.removeItem(SAVED_SEARCH_KEY);
    } else {
      window.localStorage.setItem(SAVED_SEARCH_KEY, JSON.stringify(search));
    }
  } catch {
    // Storage can be unavailable; restoring the last search is best-effort.
  }
}

interface DownloadState {
  id: string;
  phase: DiscoverDownloadProgress["phase"];
  received: number;
  total: number | null;
}

interface DiscoverViewProps {
  active: boolean;
  focusSearchNonce: number;
  libraryIds: ReadonlySet<string>;
  onDownloaded: (item: WallpaperItem) => Promise<void>;
  onApplyExisting: (id: string) => Promise<void>;
}

function SkeletonGrid() {
  return (
    <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3" aria-hidden="true">
      {Array.from({ length: 9 }).map((_, index) => (
        <div
          key={index}
          className="sketch overflow-hidden border border-border bg-surface shadow-card"
        >
          <div className="aspect-video animate-pulse bg-surface-2" />
          <div className="space-y-2.5 px-4 pb-4 pt-4">
            <div className="h-3.5 w-4/5 animate-pulse rounded-full bg-surface-2" />
            <div className="h-3 w-3/5 animate-pulse rounded-full bg-surface-2" />
            <div className="mt-5 h-10 w-full animate-pulse rounded-full bg-surface-2" />
          </div>
        </div>
      ))}
    </div>
  );
}

export function DiscoverView({
  active,
  focusSearchNonce,
  libraryIds,
  onDownloaded,
  onApplyExisting,
}: DiscoverViewProps) {
  const [initialSearch] = useState(readSavedSearch);
  const [input, setInput] = useState(initialSearch.query);
  const [query, setQuery] = useState(initialSearch.query);
  const [quality, setQuality] = useState(initialSearch.quality);
  const [items, setItems] = useState<DiscoverItem[]>([]);
  const [page, setPage] = useState(1);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [exhausted, setExhausted] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [download, setDownload] = useState<DownloadState | null>(null);
  const [applied, setApplied] = useState<Record<string, string>>({});
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  const [brokenPreviews, setBrokenPreviews] = useState<Record<string, boolean>>({});

  const startedRef = useRef(false);
  const requestRef = useRef(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const runSearch = useCallback(
    async (nextQuery: string, nextQuality: string, reset: boolean) => {
      if (reset) writeSavedSearch({ query: nextQuery, quality: nextQuality });

      if (!api.isTauriRuntime()) {
        setQuery(nextQuery);
        setQuality(nextQuality);
        setLoading(false);
        setLoadingMore(false);
        setItems([]);
        setExhausted(true);
        setError(
          "Online search is available in the desktop app. Start tapeete natively to browse and download wallpapers."
        );
        return;
      }

      const request = ++requestRef.current;
      const pageToLoad = reset ? 1 : page + 1;

      if (reset) {
        setQuery(nextQuery);
        setQuality(nextQuality);
        setLoading(true);
        setLoadingMore(false);
        setError(null);
        setItems([]);
        setExhausted(false);
        setPage(1);
        setHoveredId(null);
      } else {
        setLoadingMore(true);
      }

      try {
        const results = await api.searchWallpapers(nextQuery, pageToLoad, nextQuality);
        if (request !== requestRef.current) return;
        if (reset) {
          setItems(results);
          setExhausted(results.length === 0 || pageToLoad >= MAX_PAGE);
        } else {
          setItems((previous) => {
            const seen = new Set(previous.map((item) => item.id));
            return [...previous, ...results.filter((item) => !seen.has(item.id))];
          });
          setExhausted(results.length === 0 || pageToLoad >= MAX_PAGE);
        }
        setPage(pageToLoad);
      } catch (caught) {
        if (request !== requestRef.current) return;
        if (reset) {
          setError(api.errorMessage(caught));
          setItems([]);
        } else {
          toast.error("Could not load more wallpapers", {
            description: api.errorMessage(caught),
          });
        }
      } finally {
        if (request === requestRef.current) {
          setLoading(false);
          setLoadingMore(false);
        }
      }
    },
    [page]
  );

  /* Start with the last search, or popular picks on first run, once visible. */
  useEffect(() => {
    if (!active || startedRef.current) return;
    startedRef.current = true;
    void runSearch(initialSearch.query, initialSearch.quality, true);
  }, [active, initialSearch, runSearch]);

  /* `/` or Ctrl+K puts the cursor in the search box. */
  useEffect(() => {
    if (!active || focusSearchNonce === 0) return;
    const field = inputRef.current;
    if (!field) return;
    field.focus();
    field.select();
  }, [active, focusSearchNonce]);

  /* Never decode a hover preview while the Discover tab is hidden. */
  useEffect(() => {
    if (!active) setHoveredId(null);
  }, [active]);

  /* Live download progress emitted by the Rust backend. */
  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    api
      .onDiscoverDownload((progress) => {
        if (!alive) return;
        setDownload((current) =>
          current && current.id === progress.id
            ? {
                ...current,
                phase: progress.phase,
                received: progress.received,
                total: progress.total,
              }
            : current
        );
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

  const submitSearch = (event?: FormEvent) => {
    event?.preventDefault();
    void runSearch(input.trim(), quality, true);
  };

  const chooseQuality = (nextQuality: string) => {
    if (nextQuality === quality) return;
    void runSearch(input.trim(), nextQuality, true);
  };

  const showPopular = () => {
    setInput("");
    void runSearch("", "", true);
  };

  const clearInput = () => {
    setInput("");
    inputRef.current?.focus();
  };

  const loadMore = () => {
    if (loading || loadingMore || exhausted) return;
    void runSearch(query, quality, false);
  };

  const openSource = async (item: DiscoverItem) => {
    try {
      await api.openDiscoverSource(item.pageUrl);
    } catch (caught) {
      toast.error("Could not open the source page", {
        description: api.errorMessage(caught),
      });
    }
  };

  const handleDownload = async (item: DiscoverItem) => {
    if (download) return;
    setDownload({ id: item.id, phase: "downloading", received: 0, total: null });
    try {
      const imported = await api.downloadWallpaper(item.id, item.downloadUrl, item.title);
      setApplied((previous) => ({ ...previous, [item.id]: imported.id }));
      await onDownloaded(imported);
    } catch (caught) {
      toast.error(`Could not download "${item.title}"`, {
        description: api.errorMessage(caught),
      });
    } finally {
      setDownload((current) => (current?.id === item.id ? null : current));
    }
  };

  const qualityLabel = QUALITY_OPTIONS.find((option) => option.value === quality)?.label ?? "All";
  const showEmpty = !loading && !error && items.length === 0;

  return (
    <div className="space-y-7">
      <div>
        <div className="flex flex-wrap items-center gap-2.5">
          <Icon name="globe" size={24} className="text-cobalt" />
          <h1 className="text-2xl font-semibold tracking-tight text-ink">Discover</h1>
          <Badge variant="cobalt" className="px-2.5 py-1">
            Free MP4 wallpapers
          </Badge>
        </div>
        <p className="mt-2 max-w-2xl text-sm text-ink-muted">
          Search free clips from 11 sources: Mixkit, Coverr, DesktopHut, LiveWallpapers4Free,
          MoeWalls, WallpaperWaifu, MotionBGs, Vidsplay, Cutestock Footage, ISO Republic and NASA.
          Download one and it starts playing on your desktop right away.
        </p>
      </div>

      <form
        onSubmit={submitSearch}
        className="sketch border border-border bg-surface p-4 shadow-card"
      >
        <div className="flex flex-col gap-3 sm:flex-row">
          <div className="relative min-w-0 flex-1">
            <Icon
              name="search"
              size={18}
              className="pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-ink-faint"
            />
            <input
              ref={inputRef}
              type="search"
              value={input}
              onChange={(event) => setInput(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== "Escape") return;
                if (input) {
                  event.preventDefault();
                  setInput("");
                } else {
                  inputRef.current?.blur();
                }
              }}
              placeholder="Search wallpapers (neon city, space, rain...)"
              aria-label="Search free MP4 wallpapers"
              title="Search free MP4 wallpapers (press / to focus, Ctrl+K from anywhere, Esc to clear)"
              autoComplete="off"
              spellCheck={false}
              className="peer h-11 w-full rounded-full border border-border bg-sunken pl-11 pr-11 text-sm text-ink outline-none transition-colors placeholder:text-ink-faint focus:border-cobalt [&::-webkit-search-cancel-button]:hidden"
            />
            {input ? (
              <button
                type="button"
                aria-label="Clear search"
                title="Clear (Esc)"
                onClick={clearInput}
                className="absolute right-3 top-1/2 flex h-7 w-7 -translate-y-1/2 items-center justify-center rounded-full text-ink-faint outline-none transition-colors hover:bg-surface-2 hover:text-ink focus-visible:ring-2 focus-visible:ring-cobalt/70"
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
          <Button type="submit" className="h-11 px-6" disabled={loading}>
            <Icon
              name={loading ? "refresh-cw" : "search"}
              size={17}
              className={loading ? "animate-spin" : undefined}
            />
            {loading ? "Searching" : "Search"}
          </Button>
        </div>

        <div className="mt-3.5 flex flex-wrap items-center gap-1.5">
          <span className="mr-1 text-[11px] font-semibold uppercase tracking-[0.14em] text-ink-faint">
            Quality
          </span>
          {QUALITY_OPTIONS.map((option) => {
            const isActive = quality === option.value;
            return (
              <button
                key={option.label}
                type="button"
                title={option.title}
                aria-pressed={isActive}
                onClick={() => chooseQuality(option.value)}
                className={cn(
                  "rounded-full border px-3 py-1.5 text-xs font-medium leading-none outline-none transition-colors focus-visible:ring-2 focus-visible:ring-cobalt/70",
                  isActive
                    ? "border-cobalt/50 bg-cobalt-soft text-cobalt-light"
                    : "border-border bg-surface-2 text-ink-muted hover:border-border-strong hover:text-ink"
                )}
              >
                {option.label}
              </button>
            );
          })}
        </div>
      </form>

      {loading ? (
        <SkeletonGrid />
      ) : error ? (
        <div className="sketch flex flex-col items-center justify-center gap-4 border border-border bg-surface px-6 py-16 text-center">
          <div className="sketch-sm flex h-12 w-12 items-center justify-center bg-coral-soft text-coral-light">
            <Icon name="globe" size={24} />
          </div>
          <div>
            <h2 className="text-base font-semibold text-ink">
              Could not reach the wallpaper sources
            </h2>
            <p className="mx-auto mt-1.5 max-w-lg text-sm leading-relaxed text-ink-muted">{error}</p>
          </div>
          <Button variant="secondary" onClick={() => void runSearch(query, quality, true)}>
            <Icon name="refresh-cw" size={16} />
            Try again
          </Button>
        </div>
      ) : showEmpty ? (
        <div className="sketch flex flex-col items-center justify-center gap-4 border border-border bg-surface px-6 py-16 text-center">
          <div className="sketch-sm flex h-12 w-12 items-center justify-center bg-surface-2 text-ink-muted">
            <Icon name="search" size={24} />
          </div>
          <div>
            <h2 className="text-base font-semibold text-ink">
              No wallpapers found{query ? ` for "${query}"` : ""}
            </h2>
            <p className="mt-1.5 text-sm text-ink-muted">
              {quality
                ? `No ${qualityLabel} clips came back for this search. Try another quality or a broader query.`
                : "Try a different or simpler word — for example neon, space, rain, ocean or abstract."}
            </p>
          </div>
          <Button variant="secondary" onClick={showPopular}>
            <Icon name="arrow-right" size={16} />
            Show popular picks
          </Button>
        </div>
      ) : (
        <>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-xs text-ink-faint" aria-live="polite">
              <span className="font-semibold text-ink-muted">{items.length}</span>{" "}
              {items.length === 1 ? "wallpaper" : "wallpapers"}
              {query ? (
                <>
                  {" "}
                  for <span className="font-medium text-ink-muted">“{query}”</span>
                </>
              ) : (
                " · popular picks"
              )}
              {quality && (
                <>
                  {" "}
                  · <span className="font-medium text-ink-muted">{qualityLabel}</span>
                </>
              )}
            </p>
            <span className="inline-flex items-center gap-1.5 text-[11px] text-ink-faint">
              <Icon name="videocam" size={13} />
              11 sources · hover a tile for a preview
            </span>
          </div>

          <div
            className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3"
            aria-busy={loadingMore}
          >
            {items.map((item) => {
              const appliedId =
                applied[item.id] && libraryIds.has(applied[item.id])
                  ? applied[item.id]
                  : undefined;
              return (
                <DiscoverCard
                  key={item.id}
                  item={item}
                  appliedId={appliedId}
                  download={download}
                  anyDownloadActive={download !== null}
                  showPreview={
                    hoveredId === item.id && !brokenPreviews[item.id] && Boolean(item.previewUrl)
                  }
                  onHover={(hovering) =>
                    setHoveredId((current) =>
                      hovering ? item.id : current === item.id ? null : current
                    )
                  }
                  onPreviewError={() =>
                    setBrokenPreviews((previous) => ({ ...previous, [item.id]: true }))
                  }
                  onDownload={() => void handleDownload(item)}
                  onApplyExisting={() => {
                    if (appliedId) void onApplyExisting(appliedId);
                  }}
                  onOpenSource={() => void openSource(item)}
                />
              );
            })}
          </div>

          <div className="flex flex-col items-center gap-2 pt-1">
            {!exhausted ? (
              <Button
                variant="secondary"
                className="h-11 px-6"
                onClick={loadMore}
                disabled={loadingMore}
              >
                <Icon
                  name={loadingMore ? "refresh-cw" : "plus"}
                  size={17}
                  className={loadingMore ? "animate-spin" : undefined}
                />
                {loadingMore ? "Loading more" : "Load more"}
              </Button>
            ) : (
              <p className="text-xs text-ink-faint">That&apos;s everything for this search.</p>
            )}
          </div>
        </>
      )}

      <p className="flex flex-wrap items-center justify-center gap-x-2 gap-y-1 text-center text-[11px] text-ink-faint">
        <span className="inline-flex items-center gap-2">
          <Icon name="shield-check" size={13} />
          Clips come from Mixkit, Coverr, DesktopHut, LiveWallpapers4Free, MoeWalls, WallpaperWaifu,
          MotionBGs, Vidsplay, Cutestock Footage, ISO Republic and NASA. Filters only show qualities
          each source really offers: native MP4 variants from 720p to 4K, 1080p–8K from
          LiveWallpapers4Free (2K and up are HEVC), and 720p/1080p NASA renditions. Downloads stay
          in your local library.
        </span>
        <span>Check each source&apos;s license before commercial use.</span>
      </p>
    </div>
  );
}

interface DiscoverCardProps {
  item: DiscoverItem;
  appliedId?: string;
  download: DownloadState | null;
  anyDownloadActive: boolean;
  showPreview: boolean;
  onHover: (hovering: boolean) => void;
  onPreviewError: () => void;
  onDownload: () => void;
  onApplyExisting: () => void;
  onOpenSource: () => void;
}

function DiscoverCard({
  item,
  appliedId,
  download,
  anyDownloadActive,
  showPreview,
  onHover,
  onPreviewError,
  onDownload,
  onApplyExisting,
  onOpenSource,
}: DiscoverCardProps) {
  const isDownloading = download?.id === item.id;
  const phase = isDownloading ? download.phase : null;
  const percent =
    isDownloading && download.total && download.total > 0
      ? Math.min(99, Math.max(0, Math.round((download.received / download.total) * 100)))
      : null;

  const buttonLabel = isDownloading
    ? phase === "importing"
      ? "Setting live…"
      : percent !== null
        ? `Downloading ${percent}%`
        : "Downloading…"
    : appliedId
      ? "Set live"
      : "Download";

  const buttonDisabled = anyDownloadActive;
  const buttonTitle = isDownloading
    ? "Downloading and setting your wallpaper"
    : anyDownloadActive
      ? "Wait for the current download to finish"
      : appliedId
        ? "Already downloaded. Click to set it live again."
        : "Download the MP4 and set it live";

  return (
    <article className="sketch group flex flex-col overflow-hidden border border-border bg-surface shadow-card transition-colors hover:border-border-strong">
      <div
        className="relative aspect-video overflow-hidden bg-surface-2"
        onMouseEnter={() => onHover(true)}
        onMouseLeave={() => onHover(false)}
      >
        <img
          src={item.thumbnailUrl}
          alt={`Preview of ${item.title}`}
          loading="lazy"
          decoding="async"
          draggable={false}
          referrerPolicy="no-referrer"
          className="h-full w-full object-cover"
        />

        {showPreview && (
          <video
            key={item.previewUrl}
            src={item.previewUrl}
            poster={item.thumbnailUrl}
            autoPlay
            muted
            loop
            playsInline
            preload="metadata"
            onCanPlay={(event) => {
              const video = event.currentTarget;
              void video.play().catch(() => {});
            }}
            onError={onPreviewError}
            className="absolute inset-0 h-full w-full object-cover"
          />
        )}

        <div className="pointer-events-none absolute inset-x-3 top-3 flex items-start justify-between gap-2">
          <span className="inline-flex items-center gap-1.5 rounded-full border border-border bg-base/85 px-2.5 py-1 text-[11px] font-semibold leading-none text-ink">
            <span
              className={cn(
                "h-1.5 w-1.5 rounded-full",
                SOURCE_DOT[item.source] ?? "bg-coral"
              )}
            />
            {item.source}
          </span>
          <span className="rounded-full border border-border bg-base/85 px-2.5 py-1 text-[11px] font-semibold leading-none text-ink-muted">
            {item.quality}
          </span>
        </div>

        {appliedId && !isDownloading && (
          <div className="pointer-events-none absolute bottom-3 left-3">
            <Badge variant="live" className="h-6 gap-1.5 px-2.5">
              <Icon name="check" size={12} />
              In library
            </Badge>
          </div>
        )}

        {isDownloading && phase === "downloading" && (
          <div className="pointer-events-none absolute inset-x-0 bottom-0 h-1 bg-base/60">
            <div
              className="h-full bg-cobalt transition-[width] duration-200"
              style={{ width: percent !== null ? `${percent}%` : "35%" }}
            />
          </div>
        )}
      </div>

      <div className="flex flex-1 flex-col px-4 pb-4 pt-3.5">
        <div className="flex items-start justify-between gap-2">
          <h3
            className="line-clamp-2 text-sm font-semibold leading-snug text-ink"
            title={item.title}
          >
            {item.title}
          </h3>
          <button
            type="button"
            onClick={onOpenSource}
            aria-label={`Open source page for ${item.title}`}
            title={`View on ${item.source}`}
            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-ink-faint outline-none transition-colors hover:bg-surface-2 hover:text-ink focus-visible:ring-2 focus-visible:ring-cobalt/70"
          >
            <Icon name="external-link" size={15} />
          </button>
        </div>

        {item.description ? (
          <p className="mt-1.5 line-clamp-2 text-xs leading-relaxed text-ink-muted">
            {item.description}
          </p>
        ) : (
          <p className="mt-1.5 text-xs leading-relaxed text-ink-faint">
            {item.quality} MP4 · loops full screen
          </p>
        )}

        <div className="mt-auto pt-4">
          <Button
            variant={appliedId ? "success" : "primary"}
            className="h-10 w-full"
            disabled={buttonDisabled}
            title={buttonTitle}
            onClick={appliedId ? onApplyExisting : onDownload}
          >
            <Icon
              name={
                isDownloading
                  ? phase === "importing"
                    ? "refresh-cw"
                    : "download"
                  : appliedId
                    ? "check"
                    : "download"
              }
              size={17}
              className={isDownloading && phase === "importing" ? "animate-spin" : undefined}
            />
            {buttonLabel}
          </Button>
        </div>
      </div>
    </article>
  );
}
