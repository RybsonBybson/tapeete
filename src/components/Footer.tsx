import { Icon } from "@/components/Doodle";

export function Footer({ version }: { version: string }) {
  return (
    <footer className="flex h-12 shrink-0 items-center justify-between border-t border-border bg-base px-5 text-xs text-ink-faint">
      <div className="flex items-center gap-2.5">
        <span className="font-semibold text-ink-muted">v{version}</span>
        <span className="h-1 w-1 rounded-full bg-ink-faint" />
        <span className="hidden sm:inline">MP4 Wallpaper Engine</span>
      </div>
      <div className="flex items-center gap-2">
        <Icon name="shield-check" size={15} className="text-emerald" />
        <span>Offline • Zero telemetry</span>
      </div>
    </footer>
  );
}
