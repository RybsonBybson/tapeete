import { Fragment, type ReactNode } from "react";
import { Icon } from "@/components/Doodle";
import { useUpdate } from "@/components/UpdateProvider";
import { Badge } from "@/components/ui/badge";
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
  version: string;
  onUpdate: (patch: Partial<AppConfig>) => void;
  onVolumePreview: (volume: number) => void;
  onVolumeCommit: (volume: number) => void;
  onOpenFolder: () => void;
  onOpenAbout: () => void;
}

function Group({ icon, title, children }: { icon: string; title: string; children: ReactNode }) {
  return (
    <section>
      <div className="mb-2 flex items-center gap-2 px-1">
        <Icon name={icon} size={15} className="text-cobalt" />
        <h3 className="text-[11px] font-semibold uppercase tracking-[0.16em] text-ink-faint">
          {title}
        </h3>
      </div>
      <div className="divide-y divide-border overflow-hidden rounded-2xl border border-border bg-sunken px-4">
        {children}
      </div>
    </section>
  );
}

function Row({
  label,
  htmlFor,
  title,
  children,
}: {
  label: string;
  htmlFor?: string;
  title?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex min-h-[46px] items-center justify-between gap-4 py-2.5" title={title}>
      {htmlFor ? (
        <label htmlFor={htmlFor} className="cursor-pointer select-none text-sm text-ink">
          {label}
        </label>
      ) : (
        <span className="text-sm text-ink">{label}</span>
      )}
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

function IconButton({
  label,
  icon,
  onClick,
}: {
  label: string;
  icon: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className="flex h-9 w-9 items-center justify-center rounded-full text-ink-muted outline-none transition-colors hover:bg-surface-2 hover:text-ink focus-visible:ring-2 focus-visible:ring-cobalt/70"
    >
      <Icon name={icon} size={18} />
    </button>
  );
}

function UpdatesGroup({
  version,
  autoUpdate,
  onAutoUpdateChange,
}: {
  version: string;
  autoUpdate: boolean;
  onAutoUpdateChange: (checked: boolean) => void;
}) {
  const { state, checkForUpdate, downloadUpdate, installUpdate } = useUpdate();
  const busy =
    state.phase === "checking" || state.phase === "downloading" || state.phase === "installing";
  const info = state.info;
  const showProgress =
    state.phase === "downloading" || state.phase === "ready" || state.phase === "installing";

  let summary = "Signed builds from GitHub Releases.";
  if (state.phase === "checking") {
    summary = "Checking GitHub Releases for a newer version…";
  } else if (state.phase === "up-to-date") {
    summary = "You are running the latest version.";
  } else if (state.phase === "available" && info) {
    summary = `Version ${info.version} is available (you have ${info.currentVersion}).`;
  } else if (state.phase === "downloading") {
    summary =
      state.progress >= 0
        ? `Downloading version ${info?.version ?? "update"}… ${state.progress}%`
        : `Downloading version ${info?.version ?? "update"}…`;
  } else if (state.phase === "ready" && info) {
    summary = `Version ${info.version} is downloaded. Restart to apply it.`;
  } else if (state.phase === "installing") {
    summary = "Installing the update…";
  } else if (state.phase === "error") {
    summary = state.error ?? "Could not check for updates.";
  }

  const progressWidth = Math.max(0, Math.min(100, state.progress < 0 ? 35 : state.progress));

  return (
    <Group icon="download" title="Updates">
      <Row
        label="Auto-download updates"
        htmlFor="setting-auto-update"
        title="Check GitHub Releases on launch and download newer signed builds in the background."
      >
        <Switch
          id="setting-auto-update"
          checked={autoUpdate}
          onCheckedChange={onAutoUpdateChange}
        />
      </Row>

      <div className="space-y-3 py-3">
        <div className="flex items-center justify-between gap-4">
          <span className="text-sm text-ink">Installed version</span>
          <Badge variant="cobalt" className="h-6 px-2.5 tabular-nums">
            v{version}
          </Badge>
        </div>

        <p
          className={cn(
            "text-[11px] leading-relaxed",
            state.phase === "error" ? "text-amber-light" : "text-ink-faint"
          )}
        >
          {summary}
        </p>

        {showProgress && (
          <div className="h-2 w-full overflow-hidden rounded-full bg-surface-3">
            <div
              className="h-full rounded-full bg-cobalt transition-[width] duration-200"
              style={{ width: `${progressWidth}%` }}
            />
          </div>
        )}

        <div className="flex flex-wrap gap-2 pt-0.5">
          {(state.phase === "idle" ||
            state.phase === "checking" ||
            state.phase === "up-to-date" ||
            state.phase === "error" ||
            state.phase === "available") && (
            <Button
              variant="secondary"
              size="sm"
              className="h-8 px-3.5"
              onClick={() => void checkForUpdate()}
              disabled={busy}
            >
              <Icon
                name="refresh-cw"
                size={15}
                className={state.phase === "checking" ? "animate-spin" : undefined}
              />
              Check for updates
            </Button>
          )}

          {state.phase === "available" && (
            <Button size="sm" className="h-8 px-3.5" onClick={() => void downloadUpdate()} disabled={busy}>
              <Icon name="download" size={15} />
              Download{info ? ` v${info.version}` : ""}
            </Button>
          )}

          {state.phase === "ready" && (
            <Button
              variant="success"
              size="sm"
              className="h-8 px-3.5"
              onClick={() => void installUpdate()}
              disabled={busy}
            >
              <Icon name="refresh-cw" size={15} />
              Restart &amp; install
            </Button>
          )}

          {(state.phase === "downloading" || state.phase === "installing") && (
            <Button variant="secondary" size="sm" className="h-8 px-3.5" disabled>
              <Icon name="refresh-cw" size={15} className="animate-spin" />
              {state.phase === "installing" ? "Installing…" : "Downloading…"}
            </Button>
          )}
        </div>
      </div>
    </Group>
  );
}

const SHORTCUTS: { label: string; keys: string[] }[] = [
  { label: "Library", keys: ["Ctrl", "1"] },
  { label: "Discover", keys: ["Ctrl", "2"] },
  { label: "Search Discover", keys: ["Ctrl", "K"] },
  { label: "Focus search or filter", keys: ["/"] },
  { label: "Clear or leave a search field", keys: ["Esc"] },
  { label: "Open settings", keys: ["Ctrl", ","] },
];

function ShortcutsGroup() {
  return (
    <Group icon="key" title="Shortcuts">
      {SHORTCUTS.map((shortcut) => (
        <div
          key={shortcut.label}
          className="flex min-h-[42px] items-center justify-between gap-4 py-2"
        >
          <span className="text-sm text-ink">{shortcut.label}</span>
          <span className="flex shrink-0 items-center gap-1">
            {shortcut.keys.map((key, index) => (
              <Fragment key={key}>
                {index > 0 && (
                  <span aria-hidden="true" className="text-[10px] font-semibold text-ink-faint">
                    +
                  </span>
                )}
                <kbd className="inline-flex h-6 min-w-6 items-center justify-center rounded-md border border-border bg-surface-2 px-1.5 font-sans text-[10px] font-semibold text-ink-muted">
                  {key}
                </kbd>
              </Fragment>
            ))}
          </span>
        </div>
      ))}
    </Group>
  );
}

export function SettingsSheet({
  open,
  onOpenChange,
  config,
  monitors,
  version,
  onUpdate,
  onVolumePreview,
  onVolumeCommit,
  onOpenFolder,
  onOpenAbout,
}: SettingsSheetProps) {
  const primary = monitors.find((m) => m.isPrimary) ?? monitors[0];
  const selectedTarget = config.monitor || "primary";

  const targets: { value: string; label: string }[] = [
    { value: "primary", label: "Primary" },
    { value: "all", label: "All displays" },
    ...monitors.map((monitor, index) => ({
      value: monitorTargetValue(monitor.id),
      label: monitor.name || `Display ${index + 1}`,
    })),
  ];

  const selectedMonitor =
    selectedTarget === "primary"
      ? primary
      : selectedTarget === "all"
        ? null
        : monitors.find((monitor) => monitorTargetValue(monitor.id) === selectedTarget);

  const displayHint =
    selectedTarget === "all"
      ? `${monitors.length || 1} display${monitors.length === 1 ? "" : "s"} mirrored`
      : selectedMonitor
        ? `${selectedMonitor.width} × ${selectedMonitor.height}${
            selectedMonitor.isPrimary ? " · primary" : ""
          }`
        : "The main monitor on this PC";

  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent className="w-full max-w-[430px] gap-0 p-0">
        <SheetHeader className="shrink-0 flex-row items-center justify-between gap-4 border-b border-border px-6 py-5">
          <div className="flex items-center gap-3">
            <span className="sketch-sm flex h-9 w-9 -rotate-2 items-center justify-center bg-cobalt-soft text-cobalt-light">
              <Icon name="gear" size={19} />
            </span>
            <div>
              <SheetTitle className="text-lg">Settings</SheetTitle>
              <SheetDescription className="mt-0.5 text-[11px] text-ink-faint">
                Changes save instantly.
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
          <div className="space-y-6 px-6 py-5">
            <Group icon="play" title="Playback">
              <div className="py-3">
                <div className="flex items-center justify-between gap-4">
                  <span className="text-sm text-ink">Frame rate</span>
                  <div
                    role="radiogroup"
                    aria-label="Target frame rate"
                    className="flex items-center gap-0.5 rounded-full border border-border bg-base p-0.5"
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
                            "h-7 rounded-full px-2.5 text-[11px] font-semibold outline-none transition-colors focus-visible:ring-2 focus-visible:ring-cobalt/70",
                            selected
                              ? "bg-cobalt text-white"
                              : "text-ink-muted hover:bg-surface-2 hover:text-ink"
                          )}
                        >
                          {fps}
                        </button>
                      );
                    })}
                  </div>
                </div>
                <p className="mt-1.5 text-[11px] leading-relaxed text-ink-faint">
                  Saved preference — playback keeps the clip&apos;s own pace.
                </p>
              </div>

              <Row label="Muted" htmlFor="setting-muted" title="Wallpapers start silent by default.">
                <Switch
                  id="setting-muted"
                  checked={config.muted}
                  onCheckedChange={(checked) => onUpdate({ muted: checked })}
                />
              </Row>

              {!config.muted && (
                <div className="flex items-center gap-3 py-3">
                  <Icon name="volume" size={16} className="text-ink-faint" />
                  <Slider
                    value={[config.volume]}
                    min={0}
                    max={100}
                    step={1}
                    aria-label="Wallpaper volume"
                    onValueChange={(values) => {
                      if (values.length > 0) onVolumePreview(values[0]);
                    }}
                    onValueCommit={(values) => {
                      if (values.length > 0) onVolumeCommit(values[0]);
                    }}
                    className="flex-1"
                  />
                  <span className="w-9 text-right text-xs font-semibold tabular-nums text-ink-muted">
                    {Math.round(config.volume)}%
                  </span>
                </div>
              )}
            </Group>

            <Group icon="monitor" title="Display">
              <div className="py-3">
                <div
                  role="radiogroup"
                  aria-label="Wallpaper display target"
                  className="flex flex-wrap gap-1.5"
                >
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
                          "h-8 max-w-full truncate rounded-full border px-3 text-xs font-medium outline-none transition-colors focus-visible:ring-2 focus-visible:ring-cobalt/70",
                          selected
                            ? "border-cobalt bg-cobalt-soft text-cobalt-light"
                            : "border-border text-ink-muted hover:bg-surface-2 hover:text-ink"
                        )}
                      >
                        {target.label}
                      </button>
                    );
                  })}
                </div>
                <p className="mt-2 text-[11px] text-ink-faint">{displayHint}</p>
              </div>
            </Group>

            <Group icon="shield-check" title="Auto-pause">
              <Row
                label="Fullscreen apps"
                htmlFor="setting-fullscreen"
                title="Games, videos and presentations that cover the whole screen."
              >
                <Switch
                  id="setting-fullscreen"
                  checked={config.pauseOnFullscreen}
                  onCheckedChange={(checked) => onUpdate({ pauseOnFullscreen: checked })}
                />
              </Row>
              <Row
                label="Lock or display off"
                htmlFor="setting-lock"
                title="Stops decoding while you are away and resumes on unlock."
              >
                <Switch
                  id="setting-lock"
                  checked={config.pauseOnLock}
                  onCheckedChange={(checked) => onUpdate({ pauseOnLock: checked })}
                />
              </Row>
              <Row
                label="On battery"
                htmlFor="setting-battery"
                title="Freeze the wallpaper while the laptop is unplugged."
              >
                <Switch
                  id="setting-battery"
                  checked={config.pauseOnBattery}
                  onCheckedChange={(checked) => onUpdate({ pauseOnBattery: checked })}
                />
              </Row>
            </Group>

            <Group icon="bolt" title="Startup">
              <Row
                label="Launch at sign-in"
                htmlFor="setting-autostart"
                title="Start automatically when you sign in to Windows."
              >
                <Switch
                  id="setting-autostart"
                  checked={config.autostart}
                  onCheckedChange={(checked) => onUpdate({ autostart: checked })}
                />
              </Row>
              <Row
                label="Start in tray"
                htmlFor="setting-start-minimized"
                title="Launch without opening this window."
              >
                <Switch
                  id="setting-start-minimized"
                  checked={config.startMinimized}
                  onCheckedChange={(checked) => onUpdate({ startMinimized: checked })}
                />
              </Row>
            </Group>

            <div className="flex items-start gap-2.5 rounded-2xl border border-border bg-sunken px-3.5 py-3 text-[11px] leading-relaxed text-ink-faint">
              <Icon name="info" size={15} className="mt-0.5 shrink-0 text-cobalt" />
              <span>
                Closing the window hides it to the tray; your wallpaper keeps playing. Quit from
                the tray stops it.
              </span>
            </div>

            <UpdatesGroup
              version={version}
              autoUpdate={config.autoUpdate}
              onAutoUpdateChange={(checked) => onUpdate({ autoUpdate: checked })}
            />

            <ShortcutsGroup />
          </div>
        </ScrollArea>

        <SheetFooter className="flex-row items-center justify-between gap-3 px-6 py-4">
          <div className="flex items-center gap-1">
            <IconButton label="Open library folder" icon="folder-open" onClick={onOpenFolder} />
            <IconButton label="About" icon="info" onClick={onOpenAbout} />
          </div>
          <SheetClose asChild>
            <Button size="sm" className="h-9 px-5">
              Done
            </Button>
          </SheetClose>
        </SheetFooter>
      </SheetContent>
    </Sheet>
  );
}
