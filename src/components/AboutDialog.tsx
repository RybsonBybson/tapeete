import { Icon } from "@/components/Doodle";
import { Logo } from "@/components/Logo";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { AppInfo } from "@/lib/types";

interface AboutDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  appInfo: AppInfo | null;
}

const FACTS: { icon: string; text: string }[] = [
  { icon: "monitor", text: "Plays your .mp4 files right behind Windows desktop icons." },
  { icon: "bolt", text: "Native Media Foundation playback and frame grab — no ffmpeg sidecar." },
  { icon: "shield-check", text: "100% offline. Zero telemetry, zero network calls." },
  { icon: "image", text: "Icons by OreoUI Doodle Icons (MIT), with matching custom strokes." },
];

export function AboutDialog({ open, onOpenChange, appInfo }: AboutDialogProps) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <div className="flex flex-col items-center text-center">
          <div className="flex h-16 w-16 items-center justify-center rounded-[22px] bg-cobalt text-white">
            <Logo className="h-8 w-auto" />
          </div>
          <DialogHeader className="mt-4 items-center gap-1">
            <DialogTitle className="text-xl">MP4 Wallpaper Engine</DialogTitle>
            <p className="text-xs font-medium text-ink-faint">
              Version {appInfo?.version ?? "0.1.0"} · {appInfo?.platform ?? "Windows"}
            </p>
          </DialogHeader>
        </div>

        <DialogDescription className="text-center">
          A feather-light live wallpaper host for Windows that turns your own MP4 videos
          into the desktop background.
        </DialogDescription>

        <div className="space-y-2 rounded-2xl border border-border bg-[#12151D] p-4">
          {FACTS.map((fact) => (
            <div key={fact.text} className="flex items-center gap-3 text-sm leading-snug text-ink-muted">
              <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-surface-2 text-[#9FB2FF]">
                <Icon name={fact.icon} size={17} />
              </span>
              <span>{fact.text}</span>
            </div>
          ))}
        </div>

        {appInfo && (
          <div className="rounded-2xl border border-border bg-[#12151D] px-4 py-3 text-[11px] leading-relaxed text-ink-faint">
            <div className="font-semibold text-ink-muted">Library folder</div>
            <div className="mt-0.5 break-all font-mono">{appInfo.libraryDir}</div>
          </div>
        )}

        <DialogFooter className="sm:justify-center">
          <DialogClose asChild>
            <Button variant="secondary" className="min-w-28">
              Close
            </Button>
          </DialogClose>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
