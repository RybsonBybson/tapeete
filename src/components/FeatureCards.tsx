import { Icon } from "@/components/Doodle";
import { Card } from "@/components/ui/card";

interface Feature {
  index: string;
  icon: string;
  tint: string;
  title: string;
  description: string;
}

const FEATURES: Feature[] = [
  {
    index: "01",
    icon: "monitor",
    tint: "bg-cobalt-soft text-[#9FB2FF]",
    title: "Plays behind your icons",
    description:
      "Your MP4 loops on the real Windows desktop layer, so shortcuts, the taskbar and every window keep working exactly as before.",
  },
  {
    index: "02",
    icon: "bolt",
    tint: "bg-emerald-soft text-[#5FE3B9]",
    title: "Feather-light by design",
    description:
      "Powered by native Media Foundation — no ffmpeg sidecar, no bundled browser engine. Closing the window hides it to the tray and frees the UI.",
  },
  {
    index: "03",
    icon: "shield-check",
    tint: "bg-amber-soft text-[#FFC46B]",
    title: "Knows when to pause",
    description:
      "Pauses itself for fullscreen games, the lock screen, display-off and battery saver — then picks the video right back up where it stopped.",
  },
];

export function FeatureCards() {
  return (
    <div className="grid gap-6 md:grid-cols-3">
      {FEATURES.map((feature) => (
        <Card key={feature.index} className="flex flex-col p-6">
          <div className="flex items-start justify-between">
            <div
              className={`flex h-12 w-12 items-center justify-center rounded-2xl ${feature.tint}`}
            >
              <Icon name={feature.icon} size={24} />
            </div>
            <span className="text-xs font-semibold tracking-[0.18em] text-ink-faint">
              {feature.index}
            </span>
          </div>
          <h3 className="mt-6 text-base font-semibold tracking-tight text-ink">
            {feature.title}
          </h3>
          <p className="mt-2.5 text-sm leading-relaxed text-ink-muted">{feature.description}</p>
        </Card>
      ))}
    </div>
  );
}
