import { cn } from "@/lib/utils";

/**
 * The project logo from images/logo.svg, redrawn inline so it inherits
 * currentColor (white on cobalt tiles, ink in text rows) at any size.
 */
export function Logo({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 36.634438 20.284462"
      fill="currentColor"
      aria-hidden="true"
      focusable="false"
      className={cn("block h-5 w-auto", className)}
    >
      <path d="M 36.634444 5.68928 L 16.925113 10.98399 L 26.22065 20.26755 L 0.000005 20.28445 L 13.814786 0 Z" />
    </svg>
  );
}
