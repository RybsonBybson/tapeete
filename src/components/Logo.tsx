import { cn } from "@/lib/utils";

/**
 * Hand-drawn monitor mark, matching images/tapeete.png and the app icon.
 * Chunky round strokes keep it in the same family as OreoUI Doodle Icons.
 */
export function Logo({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 64 64"
      fill="none"
      stroke="currentColor"
      strokeWidth={4.2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      className={cn("block h-6 w-6", className)}
    >
      <path d="M 8.8 13.6 C 19.2 12.3, 44.6 12.2, 55.1 13.5 C 56.3 22.8, 56.2 33.4, 54.9 43.2 C 43.9 44.5, 19.9 44.4, 8.9 43.1 C 7.6 33.2, 7.5 22.7, 8.8 13.6 Z" />
      <path d="M 24.4 24.9 C 27.3 24.5, 29.6 26.4, 29.8 29.2 C 30 32.1, 28 34.4, 25.2 34.6 C 22.3 34.8, 20.1 32.8, 19.9 30 C 19.7 27.1, 21.6 25.2, 24.4 24.9 Z" />
      <path d="M 15.5 40.7 C 20.6 37.2, 25.9 33.1, 30.2 30.1 C 32.2 28.8, 34 29.2, 35.8 30.8 C 40.2 34.6, 44.8 38.2, 48.5 40.4" />
      <path d="M 31.8 43.6 C 31.6 45.9, 31.5 48.2, 31.6 50.4" />
      <path d="M 24.2 52.6 C 28.8 51.8, 35.3 51.8, 39.9 52.5" />
    </svg>
  );
}
