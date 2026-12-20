import { Icon } from "@/components/Doodle";
import { Badge } from "@/components/ui/badge";
import { previewUrl } from "@/lib/api";
import type { WallpaperItem } from "@/lib/types";
import { cn, formatBytes, formatDuration, formatResolution } from "@/lib/utils";

interface WallpaperCardProps {
  item: WallpaperItem;
  active: boolean;
  live: boolean;
  userPaused: boolean;
  busy: boolean;
  onApply: () => void;
  onRemove: () => void;
}

export function WallpaperCard({
  item,
  active,
  live,
  userPaused,
  busy,
  onApply,
  onRemove,
}: WallpaperCardProps) {
  return (
    <article
      className={cn(
        "group flex flex-col overflow-hidden rounded-3xl border bg-surface shadow-card transition-colors duration-150",
        active ? "border-cobalt" : "border-border hover:border-[#2F3648]"
      )}
    >
      {/* Static first-frame preview only: the library never mounts a video element. */}
      <div className="relative aspect-video overflow-hidden bg-surface-2">
        <img
          src={previewUrl(item)}
          alt={`First frame of ${item.title}`}
          loading="lazy"
          decoding="async"
          draggable={false}
          className="h-full w-full object-cover"
        />

        <div className="pointer-events-none absolute inset-x-3 top-3 flex items-start justify-between gap-2">
          <div className="flex flex-wrap gap-1.5">
            {active && live && (
              <Badge variant="live" className="h-6 gap-1.5 bg-[#0C2B22] px-2.5">
                <span className="h-1.5 w-1.5 rounded-full bg-emerald animate-pulse-dot" />
                Live
              </Badge>
            )}
            {active && !live && (
              <Badge variant="paused" className="h-6 gap-1.5 bg-[#2E230E] px-2.5">
                <span className="h-1.5 w-1.5 rounded-full bg-amber" />
                {userPaused ? "Paused" : "Auto-paused"}
              </Badge>
            )}
          </div>
          <span className="rounded-full bg-[#0B0D12]/80 px-2.5 py-1 text-[11px] font-semibold leading-none text-ink">
            {formatDuration(item.durationMs)}
          </span>
        </div>

        <div className="absolute inset-0 flex items-center justify-center bg-[#0B0D12]/70 opacity-0 transition-opacity duration-150 group-hover:opacity-100 group-focus-within:opacity-100">
          <button
            type="button"
            onClick={onApply}
            disabled={busy}
            className={cn(
              "inline-flex h-10 items-center gap-2 rounded-full px-5 text-sm font-semibold leading-none outline-none transition-colors focus-visible:ring-2 focus-visible:ring-white/70 disabled:opacity-60",
              active
                ? "border border-border bg-surface-2 text-ink hover:bg-surface-3"
                : "bg-white text-[#0B0D12] hover:bg-[#E6E9F2]"
            )}
          >
            <Icon
              name={busy ? "refresh-cw" : active ? "refresh-cw" : "play"}
              size={17}
              className={busy ? "animate-spin" : undefined}
            />
            {busy ? "Starting…" : active ? "Restart" : "Set live"}
          </button>
        </div>
      </div>

      <div className="flex items-start justify-between gap-3 px-4 py-4">
        <div className="min-w-0 flex-1">
          <h3 className="truncate text-sm font-semibold text-ink" title={item.title}>
            {item.title}
          </h3>
          <p className="mt-1.5 truncate text-xs text-ink-muted">
            {formatResolution(item.width, item.height)}
            <span className="mx-1.5 text-ink-faint">·</span>
            {formatDuration(item.durationMs)}
            <span className="mx-1.5 text-ink-faint">·</span>
            {formatBytes(item.sizeBytes)}
          </p>
        </div>
        <button
          type="button"
          onClick={onRemove}
          aria-label={`Remove ${item.title} from library`}
          title="Remove from library"
          className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-ink-faint outline-none transition-colors hover:bg-coral-soft hover:text-[#FFA69B] focus-visible:ring-2 focus-visible:ring-coral/70"
        >
          <Icon name="trash" size={17} />
        </button>
      </div>
    </article>
  );
}
