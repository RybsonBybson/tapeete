import { Icon } from "@/components/Doodle";

export function DropOverlay({ visible }: { visible: boolean }) {
  if (!visible) return null;
  return (
    <div className="pointer-events-none absolute inset-0 z-40 flex items-center justify-center bg-base/95 p-8 animate-fade-in">
      <div className="sketch flex w-full max-w-lg flex-col items-center border-2 border-dashed border-cobalt bg-surface px-8 py-12 text-center shadow-float">
        <div className="sketch-sm flex h-16 w-16 -rotate-2 items-center justify-center bg-cobalt-soft text-cobalt-light">
          <Icon name="file-plus" size={32} />
        </div>
        <h2 className="mt-6 text-2xl font-semibold tracking-tight text-ink">
          Drop MP4 to go live
        </h2>
        <p className="mt-3 max-w-sm text-sm leading-relaxed text-ink-muted">
          Your video is copied into the library, its first frame becomes the wallpaper
          instantly, then playback starts behind your icons.
        </p>
        <div className="mt-6 flex items-center gap-2 text-xs font-semibold uppercase tracking-[0.16em] text-ink-faint">
          <Icon name="videocam" size={15} />
          .mp4 files only
        </div>
      </div>
    </div>
  );
}
