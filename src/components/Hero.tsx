import { Icon } from "@/components/Doodle";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";

interface HeroProps {
  importing: boolean;
  onImport: () => void;
  onDiscover: () => void;
}

export function Hero({ importing, onImport, onDiscover }: HeroProps) {
  return (
    <section className="flex flex-col items-center pt-6 text-center">
      <Badge variant="cobalt" className="gap-2 px-3 py-1.5 text-[11px] uppercase tracking-[0.16em]">
        <Icon name="videocam" size={14} />
        MP4 only · live wallpaper
      </Badge>

      <h1 className="mt-7 max-w-3xl text-balance text-5xl font-bold leading-[1.06] tracking-tight text-ink sm:text-6xl">
        Bring your desktop{" "}
        <span className="relative inline-block font-display font-normal text-cobalt">
          to life.
          <svg
            viewBox="0 0 200 16"
            fill="none"
            stroke="currentColor"
            strokeWidth={4}
            strokeLinecap="round"
            aria-hidden="true"
            focusable="false"
            className="absolute -bottom-3 left-0 h-3 w-full text-amber"
          >
            <path d="M 5 10 C 30 3, 57 12, 86 7 C 116 2, 141 11, 195 5" />
          </svg>
        </span>
      </h1>

      <p className="mt-7 max-w-lg text-pretty text-base leading-relaxed text-ink-muted">
        Drop in an .mp4. It becomes your wallpaper instantly, then loops behind your desktop
        icons.
      </p>

      <div className="mt-9 flex flex-wrap items-center justify-center gap-3">
        <Button size="lg" className="shadow-card" onClick={onImport} disabled={importing}>
          <Icon
            name={importing ? "refresh-cw" : "plus"}
            size={20}
            className={importing ? "animate-spin" : undefined}
          />
          {importing ? "Importing…" : "Import MP4"}
        </Button>
        <Button variant="secondary" size="lg" onClick={onDiscover}>
          <Icon name="globe" size={19} />
          Discover wallpapers
        </Button>
      </div>

      <p className="mt-5 flex items-center gap-2 text-xs text-ink-faint">
        <Icon name="file-plus" size={15} />
        or drag &amp; drop .mp4 files anywhere
      </p>
    </section>
  );
}
