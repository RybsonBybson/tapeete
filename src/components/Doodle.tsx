import { DoodleIcon, type DoodleIconData } from "@oreo-design/doodle-icons";
import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

/**
 * A few glyphs are not part of the free OreoUI Doodle set (pause, battery,
 * volume, volume-x) and the set's "minimize"/"maximize" are four-corner crop
 * marks rather than standard Windows caption buttons. Those are drawn here
 * with the same 48x48 grid, round caps/joins and chunky stroke so they sit
 * naturally next to the OreoUI icons.
 */
const CUSTOM_ICONS: Record<string, DoodleIconData> = {
  "win-minimize": {
    name: "win-minimize",
    paths: ["M 13 24.2 C 19 23.8, 29 23.8, 35 24.1"],
  },
  "win-maximize": {
    name: "win-maximize",
    paths: [
      "M 13.3 12.9 C 20 12.5, 28 12.5, 34.8 12.8 C 35.2 19.5, 35.2 28.5, 34.9 35.2 C 28 35.6, 20 35.6, 13.2 35.2 C 12.8 28.5, 12.8 19.5, 13.3 12.9 Z",
    ],
  },
  pause: {
    name: "pause",
    paths: [
      "M 16.2 11.2 C 17.8 10.6, 19.7 10.6, 21.4 11.1 C 21.9 18.5, 21.8 28.6, 21.2 36.8 C 19.6 37.3, 17.7 37.3, 16.1 36.8 C 15.6 28.8, 15.7 18.7, 16.2 11.2 Z",
      "M 26.8 11.1 C 28.4 10.6, 30.3 10.6, 31.9 11.2 C 32.4 18.7, 32.4 28.8, 31.9 36.8 C 30.3 37.3, 28.4 37.3, 26.8 36.8 C 26.2 28.7, 26.3 18.7, 26.8 11.1 Z",
    ],
  },
  battery: {
    name: "battery",
    paths: [
      "M 9.5 16.8 C 9.4 15.1, 10.7 13.9, 12.4 13.9 C 18.4 13.6, 25.6 13.6, 31.8 14.0 C 33.5 14.0, 34.8 15.3, 34.8 17.0 C 35.1 21.5, 35.1 26.5, 34.8 31.0 C 34.8 32.7, 33.5 34.0, 31.8 34.0 C 25.6 34.3, 18.4 34.3, 12.4 34.0 C 10.7 34.0, 9.4 32.7, 9.4 31.0 C 9.1 26.4, 9.1 21.4, 9.5 16.8 Z",
      "M 37.6 20.4 C 39.4 20.6, 40.4 21.8, 40.3 24.0 C 40.2 26.1, 39.2 27.3, 37.6 27.5",
      "M 14.2 19.6 C 18.2 19.2, 22.3 19.3, 26.0 19.6 C 26.3 22.4, 26.2 25.5, 25.9 28.2 C 22.1 28.6, 18.1 28.6, 14.3 28.2 C 14.0 25.5, 13.9 22.4, 14.2 19.6 Z",
    ],
  },
  volume: {
    name: "volume",
    paths: [
      "M 7.5 19.7 C 9.9 19.6, 12.2 19.7, 14.5 19.6 C 16.8 17.0, 19.3 14.7, 22.1 12.7 C 22.7 19.2, 22.7 28.8, 22.1 35.3 C 19.3 33.3, 16.8 31.0, 14.5 28.4 C 12.2 28.3, 9.9 28.4, 7.5 28.3 C 7.1 25.4, 7.1 22.5, 7.5 19.7 Z",
      "M 27.4 18.2 C 29.7 20.2, 29.8 27.8, 27.4 29.8",
      "M 32.2 14.0 C 37.0 18.8, 37.0 29.2, 32.2 34.0",
    ],
  },
  "volume-x": {
    name: "volume-x",
    paths: [
      "M 6.5 19.8 C 8.8 19.7, 11.1 19.8, 13.3 19.7 C 15.5 17.2, 18.0 14.9, 20.7 13.0 C 21.3 19.2, 21.3 28.8, 20.7 35.0 C 18.0 33.1, 15.5 30.8, 13.3 28.3 C 11.1 28.2, 8.8 28.3, 6.5 28.2 C 6.1 25.4, 6.1 22.6, 6.5 19.8 Z",
      "M 28.0 19.4 C 30.4 21.7, 32.8 24.0, 35.3 26.4",
      "M 35.4 19.3 C 33.0 21.6, 30.5 24.0, 28.0 26.5",
    ],
  },
  restore: {
    name: "restore",
    paths: [
      "M 15.5 19.5 C 15.3 17.9, 16.3 16.8, 18 16.8 L 30.5 16.8 C 32.2 16.8, 33.2 17.9, 33.1 19.5 L 33.0 29.6 C 33.0 31.2, 32.0 32.2, 30.3 32.2 L 18.2 32.2 C 16.5 32.2, 15.5 31.2, 15.4 29.6 Z",
      "M 13.0 28.5 C 12.7 27.8, 12.6 27.0, 12.6 26.1 L 12.6 17.0 C 12.6 15.2, 13.7 14.0, 15.5 14.0 L 27.5 14.0 C 28.4 14.0, 29.1 14.2, 29.7 14.6",
    ],
  },
};

export type IconName = string;

type IconProps = Omit<ComponentProps<typeof DoodleIcon>, "name" | "icon" | "size"> & {
  name: IconName;
  size?: number;
};

export function Icon({ name, size = 20, strokeWidth = 3.4, className, ...rest }: IconProps) {
  const custom = CUSTOM_ICONS[name];
  return (
    <DoodleIcon
      {...(custom ? { icon: custom } : { name })}
      size={size}
      strokeWidth={strokeWidth}
      className={cn("shrink-0", className)}
      aria-hidden="true"
      focusable="false"
      {...rest}
    />
  );
}
