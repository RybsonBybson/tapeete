import type { ReactNode } from "react";
import { Icon } from "@/components/Doodle";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Sheet,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { FPS_OPTIONS, type AppConfig, type MonitorInfo } from "@/lib/types";
import { cn, monitorTargetValue } from "@/lib/utils";

interface SettingsSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  config: AppConfig;
  monitors: MonitorInfo[];
  onUpdate: (patch: Partial<AppConfig>) => void;
  onVolumePreview: (volume: number) => void;
  onVolumeCommit: (volume: number) => void;
  onOpenFolder: () => void;
  onOpenAbout: () => void;
}

function Section({
  icon,
  title,
  children,
}: {
  icon: string;
  title: string;
  children: ReactNode;
}) {
  return (
    <section>
      <div className="mb-3 flex items-center gap-2 px-1">
        <Icon name={icon} size={16} className="text-cobalt" />
        <h3 className="text-[11px] font-semibold uppercase tracking-[0.18em] text-ink-muted">
          {title}
        </h3>
      </div>
      <div className="divide-y divide-border overflow-hidden rounded-2xl border border-border bg-[#12151D] px-4">
        {children}
      </div>
    </section>
  );
}

function Row({
  id,
  icon,
  title,
  description,
  right,
  children,
}: {
  id?: string;
  icon: string;
  title: string;
  description: string;
  right?: ReactNode;
  children?: ReactNode;
}) {
  const text = (
    <>
      <span className="block text-sm font-medium text-ink">{title}</span>
      <span className="mt-0.5 block text-xs leading-relaxed text-ink-muted">{description}</span>
    </>
  );
  return (
    <div className="py-4">
      <div className="flex items-start justify-between gap-4">
        <div className="flex min-w-0 items-start gap-3">
          <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-border bg-surface-2 text-ink-muted">
            <Icon name={icon} size={18} />
          </span>
          {id ? (
            <label htmlFor={id} className="min-w-0 cursor-pointer select-none">
              {text}
            </label>
          ) : (
            <div className="min-w-0">{text}</div>
          )}
        </div>
        {right ? <div className="flex shrink-0 items-center pt-1">{right}</div> : null}
      </div>
      {children ? <div className="mt-3.5 pl-12">{children}</div> : null}
    </div>
  );
}

export function SettingsSheet({
  open,
  onOpenChange,
  config,
  monitors,
  onUpdate,
  onVolumePreview,
  onVolumeCommit,
  onOpenFolder,
  onOpenAbout,
}: SettingsSheetProps) {
  const primary = monitors.find((m) => m.isPrimary) ?? monitors[0];

  const targets: { value: string; title: string; subtitle: string; icon: string }[] = [
    {
      value: "primary",
      title: "Primary display",
      subtitle: primary ? primary.label : "The main monitor on this PC",
      icon: "monitor",
    },
    {
      value: "all",
      title: "All displays",
      subtitle:
        monitors.length > 1
          ? `Mirror the MP4 across all ${monitors.length} connected displays`
          : "Mirror the MP4 across every connected display",
      icon: "layers",
    },
    ...monitors.map((monitor) => ({
      value: monitorTargetValue(monitor.id),
      title: `${monitor.name}${monitor.isPrimary ? " · Primary" : ""}`,
      subtitle: `${monitor.width} × ${monitor.height} · ${monitor.id}`,
      icon: "monitor",
    })),
  ];
  const selectedTarget = config.monitor || "primary";

  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent className="gap-0 p-0">
        <SheetHeader className="shrink-0 flex-row items-center justify-between gap-4 border-b border-border pb-5">
          <div className="flex items-center gap-3">
            <span className="flex h-10 w-10 items-center justify-center rounded-2xl bg-cobalt-soft text-[#9FB2FF]">
              <Icon name="gear" size={21} />
            </span>
            <div>
              <SheetTitle>Settings</SheetTitle>
              <SheetDescription className="mt-0.5 text-xs text-ink-muted">
                Playback, displays and auto-pause rules. Changes save instantly.
              </SheetDescription>
            </div>
          </div>
          <SheetClose asChild>
            <button
              type="button"
              aria-label="Close settings"
              className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-ink-muted outline-none transition-colors hover:bg-surface-2 hover:text-ink focus-visible:ring-2 focus-visible:ring-cobalt/70"
            >
              <Icon name="x" size={18} />
            </button>
          </SheetClose>
        </SheetHeader>

        <ScrollArea className="min-h-0 flex-1">
          <div className="space-y-7 px-7 py-6">
            <Section icon="play" title="Playback">
              <Row
                icon="gauge"
                title="Target frame rate"
                description="Saved and sent to the engine. Native MFPlay keeps the clip's own source cadence; a hard per-frame cap needs a custom EVR presenter."
              >
                <div
                  role="radiogroup"
                  aria-label="Target frame rate"
                  className="grid grid-cols-3 gap-1.5 rounded-full border border-border bg-base p-1"
                >
                  {FPS_OPTIONS.map((fps) => {
                    const selected = config.fps === fps;
                    return (
                      <button
                        key={fps}
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        onClick={() => onUpdate({ fps })}
                        className={cn(
                          "h-8 rounded-full text-xs font-semibold outline-none transition-colors focus-visible:ring-2 focus-visible:ring-cobalt/70",
                          selected
                            ? "bg-cobalt text-white"
                            : "text-ink-muted hover:bg-surface-2 hover:text-ink"
                        )}
                      >
                        {fps} FPS
                      </button>
                    );
                  })}
                </div>
              </Row>

              <Row
                id="setting-muted"
                icon={config.muted ? "volume-x" : "volume"}
                title="Muted"
                description="Wallpapers start silent by default. Turn this off to hear the video."
                right={
                  <Switch
                    id="setting-muted"
                    checked={config.muted}
                    onCheckedChange={(checked) => onUpdate({ muted: checked })}
                  />
                }
              />

              <Row
                icon="volume"
                title="Volume"
                description={
                  config.muted
                    ? "Unmute to adjust playback volume."
                    : `Playback volume: ${Math.round(config.volume)}%.`
                }
              >
                <div className={cn("flex items-center gap-3", config.muted && "opacity-45")}>
                  <Icon name="volume" size={17} className="text-ink-faint" />
                  <Slider
                    value={[config.volume]}
                    min={0}
                    max={100}
                    step={1}
                    disabled={config.muted}
                    aria-label="Wallpaper volume"
                    onValueChange={(values) => {
                      if (values.length > 0) onVolumePreview(values[0]);
                    }}
                    onValueCommit={(values) => {
                      if (values.length > 0) onVolumeCommit(values[0]);
                    }}
                    className="flex-1"
                  />
                  <span className="w-10 text-right text-xs font-semibold tabular-nums text-ink-muted">
                    {Math.round(config.volume)}%
                  </span>
                </div>
              </Row>
            </Section>

            <Section icon="monitor" title="Display">
              <div className="py-4">
                <div className="mb-3 text-sm font-medium text-ink">Play wallpaper on</div>
                <div role="radiogroup" aria-label="Wallpaper display target" className="space-y-2">
                  {targets.map((target) => {
                    const selected = selectedTarget === target.value;
                    return (
                      <button
                        key={target.value}
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        onClick={() => onUpdate({ monitor: target.value })}
                        className={cn(
                          "flex w-full items-center gap-3 rounded-2xl border px-3.5 py-3 text-left outline-none transition-colors focus-visible:ring-2 focus-visible:ring-cobalt/70",
                          selected
                            ? "border-cobalt bg-cobalt-soft"
                            : "border-border bg-surface-2 hover:border-[#2E3547]"
                        )}
                      >
                        <span
                          className={cn(
                            "flex h-4 w-4 shrink-0 items-center justify-center rounded-full border-2",
                            selected ? "border-cobalt" : "border-ink-faint"
                          )}
                        >
                          {selected && <span className="h-1.5 w-1.5 rounded-full bg-cobalt" />}
                        </span>
                        <Icon
                          name={target.icon}
                          size={18}
                          className={selected ? "text-[#9FB2FF]" : "text-ink-muted"}
                        />
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-sm font-medium text-ink">
                            {target.title}
                          </span>
                          <span className="mt-0.5 block truncate text-xs text-ink-muted">
                            {target.subtitle}
                          </span>
                        </span>
                      </button>
                    );
                  })}
                </div>
                {monitors.length === 0 && (
                  <p className="mt-3 text-xs text-ink-faint">
                    No monitors were reported yet — the primary display will be used.
                  </p>
                )}
              </div>
            </Section>

            <Section icon="shield-check" title="Auto-pause">
              <Row
                id="setting-fullscreen"
                icon="maximize"
                title="Pause on fullscreen apps"
                description="Games, videos and presentations that cover the whole screen."
                right={
                  <Switch
                    id="setting-fullscreen"
                    checked={config.pauseOnFullscreen}
                    onCheckedChange={(checked) => onUpdate({ pauseOnFullscreen: checked })}
                  />
                }
              />
              <Row
                id="setting-lock"
                icon="lock"
                title="Pause when locked or display is off"
                description="Stops decoding while you are away and resumes on unlock."
                right={
                  <Switch
                    id="setting-lock"
                    checked={config.pauseOnLock}
                    onCheckedChange={(checked) => onUpdate({ pauseOnLock: checked })}
                  />
                }
              />
              <Row
                id="setting-battery"
                icon="battery"
                title="Pause on battery power"
                description="Saves battery by freezing the wallpaper while unplugged."
                right={
                  <Switch
                    id="setting-battery"
                    checked={config.pauseOnBattery}
                    onCheckedChange={(checked) => onUpdate({ pauseOnBattery: checked })}
                  />
                }
              />
            </Section>

            <Section icon="bolt" title="Startup">
              <Row
                id="setting-autostart"
                icon="bolt"
                title="Launch at sign-in"
                description="Start MP4 Wallpaper Engine automatically when you sign in to Windows."
                right={
                  <Switch
                    id="setting-autostart"
                    checked={config.autostart}
                    onCheckedChange={(checked) => onUpdate({ autostart: checked })}
                  />
                }
              />
              <Row
                id="setting-start-minimized"
                icon="minimize"
                title="Start minimized to tray"
                description="Launch straight to the system tray without opening this window."
                right={
                  <Switch
                    id="setting-start-minimized"
                    checked={config.startMinimized}
                    onCheckedChange={(checked) => onUpdate({ startMinimized: checked })}
                  />
                }
              />
            </Section>
          </div>
        </ScrollArea>

        <SheetFooter className="flex-row items-center justify-between gap-3">
          <Button variant="ghost" size="sm" className="h-9 px-3.5" onClick={onOpenFolder}>
            <Icon name="folder-open" size={17} />
            Library folder
          </Button>
          <div className="flex items-center gap-2">
            <Button variant="ghost" size="sm" className="h-9 px-3.5" onClick={onOpenAbout}>
              <Icon name="info" size={17} />
              About
            </Button>
            <SheetClose asChild>
              <Button variant="secondary" size="sm" className="h-9 px-4">
                Done
              </Button>
            </SheetClose>
          </div>
        </SheetFooter>
      </SheetContent>
    </Sheet>
  );
}
