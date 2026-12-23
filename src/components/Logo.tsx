import appIcon from "@/assets/app-icon.png";
import { cn } from "@/lib/utils";

/**
 * The real app icon (the hand-drawn monitor with colour blobs from
 * images/icon.png), so the titlebar, About dialog and loading state match
 * the Windows taskbar, installer and tray icon.
 */
export function Logo({ className }: { className?: string }) {
  return (
    <img
      src={appIcon}
      alt=""
      aria-hidden="true"
      draggable={false}
      className={cn("block shrink-0 rounded-[22%] object-cover", className)}
    />
  );
}
