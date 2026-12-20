import { Icon } from "@/components/Doodle";
import { Card } from "@/components/ui/card";

interface Feature {
  icon: string;
  tint: string;
  title: string;
  description: string;
}

const FEATURES: Feature[] = [
  {
    icon: "monitor",
    tint: "bg-cobalt-soft text-cobalt-light",
    title: "Behind your icons",
    description:
      "Loops on the real Windows desktop layer. Shortcuts, the taskbar and windows keep working.",
  },
  {
    icon: "bolt",
    tint: "bg-emerald-soft text-emerald-light",
    title: "Feather-light",
    description:
      "Native Media Foundation playback. No ffmpeg sidecar, no bundled browser engine.",
  },
  {
    icon: "shield-check",
    tint: "bg-coral-soft text-coral-light",
    title: "Pauses itself",
    description:
      "Fullscreen apps, lock screen, display-off and battery. Resumes right where it stopped.",
  },
];

export function FeatureCards() {
  return (
    <div className="grid gap-6 md:grid-cols-3">
      {FEATURES.map((feature) => (
        <Card key={feature.title} className="sketch flex flex-col p-6">
          <div
            className={`sketch-sm flex h-12 w-12 -rotate-2 items-center justify-center ${feature.tint}`}
          >
            <Icon name={feature.icon} size={24} />
          </div>
          <h3 className="mt-5 text-base font-semibold tracking-tight text-ink">
            {feature.title}
          </h3>
          <p className="mt-2 text-sm leading-relaxed text-ink-muted">{feature.description}</p>
        </Card>
      ))}
    </div>
  );
}
