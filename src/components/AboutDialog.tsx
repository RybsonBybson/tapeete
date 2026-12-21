import { Icon } from "@/components/Doodle";
import { Logo } from "@/components/Logo";
import { useUpdate } from "@/components/UpdateProvider";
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

const FACTS: { icon: string; tint: string; text: string }[] = [
  {
    icon: "monitor",
    tint: "bg-cobalt-soft text-cobalt-light",
    text: "Plays your .mp4 files right behind Windows desktop icons.",
  },
  {
    icon: "bolt",
    tint: "bg-emerald-soft text-emerald-light",
    text: "Native Media Foundation playback and frame grab — no ffmpeg sidecar.",
  },
  {
    icon: "shield-check",
    tint: "bg-coral-soft text-coral-light",
    text: "100% offline. Zero telemetry, zero network calls.",
  },
  {
    icon: "image",
    tint: "bg-amber-soft text-amber-light",
    text: "Hand-drawn icons by OreoUI Doodle Icons (MIT) with matching custom strokes.",
  },
];

export function AboutDialog({ open, onOpenChange, appInfo }: AboutDialogProps) {
  const { state: updateState, checkForUpdate, installUpdate } = useUpdate();

  const updateSummary = (() => {
    switch (updateState.phase) {
      case "checking":
        return "Checking for updates…";
      case "up-to-date":
        return "You are on the latest version.";
      case "available":
        return updateState.info
          ? `Version ${updateState.info.version} is available.`
          : "An update is available.";
      case "downloading":
        return "Downloading the update…";
      case "ready":
        return updateState.info
          ? `Version ${updateState.info.version} is ready to install.`
          : "Update ready to install.";
      case "installing":
        return "Installing the update…";
      case "error":
        return updateState.error ?? "Could not check for updates.";
      default:
        return "Signed builds from GitHub Releases.";
    }
  })();

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <div className="flex flex-col items-center text-center">
          <div className="sketch flex h-16 w-16 -rotate-2 items-center justify-center bg-cobalt text-white">
            <Logo className="h-10 w-10" />
          </div>
          <DialogHeader className="mt-4 items-center gap-1">
            <DialogTitle className="text-xl">MP4 Wallpaper Engine</DialogTitle>
            <p className="text-xs font-medium text-ink-faint">
              Version {appInfo?.version ?? "0.1.0"} · {appInfo?.platform ?? "Windows"}
            </p>
          </DialogHeader>
        </div>

        <DialogDescription className="text-center">
          A tiny live wallpaper host that turns your own MP4 videos into the desktop background.
        </DialogDescription>

        <div className="space-y-2 rounded-2xl border border-border bg-sunken p-4">
          {FACTS.map((fact) => (
            <div
              key={fact.text}
              className="flex items-center gap-3 text-sm leading-snug text-ink-muted"
            >
              <span
                className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-xl ${fact.tint}`}
              >
                <Icon name={fact.icon} size={17} />
              </span>
              <span>{fact.text}</span>
            </div>
          ))}
        </div>

        {appInfo && (
          <div className="rounded-2xl border border-border bg-sunken px-4 py-3 text-[11px] leading-relaxed text-ink-faint">
            <div className="font-semibold text-ink-muted">Library folder</div>
            <div className="mt-0.5 break-all font-mono">{appInfo.libraryDir}</div>
          </div>
        )}

        <div className="flex items-center justify-between gap-3 rounded-2xl border border-border bg-sunken px-4 py-3">
          <div className="min-w-0">
            <div className="flex items-center gap-2 text-xs font-semibold text-ink">
              <Icon name="download" size={15} className="text-cobalt" />
              Updates
            </div>
            <p
              className={`mt-0.5 text-[11px] leading-snug ${
                updateState.phase === "error" ? "text-amber-light" : "text-ink-faint"
              }`}
            >
              {updateSummary}
            </p>
          </div>
          {updateState.phase === "ready" ? (
            <Button
              variant="success"
              size="sm"
              className="h-8 shrink-0 px-3.5"
              onClick={() => void installUpdate()}
            >
              <Icon name="refresh-cw" size={15} />
              Restart
            </Button>
          ) : (
            <Button
              variant="secondary"
              size="sm"
              className="h-8 shrink-0 px-3.5"
              onClick={() => void checkForUpdate()}
              disabled={updateState.phase === "checking" || updateState.phase === "downloading"}
            >
              <Icon
                name="refresh-cw"
                size={15}
                className={updateState.phase === "checking" ? "animate-spin" : undefined}
              />
              Check
            </Button>
          )}
        </div>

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
