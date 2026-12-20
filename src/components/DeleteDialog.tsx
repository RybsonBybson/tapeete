import { Icon } from "@/components/Doodle";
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
import type { WallpaperItem } from "@/lib/types";

interface DeleteDialogProps {
  item: WallpaperItem | null;
  busy: boolean;
  onOpenChange: (open: boolean) => void;
  onConfirm: () => void;
}

export function DeleteDialog({ item, busy, onOpenChange, onConfirm }: DeleteDialogProps) {
  return (
    <Dialog open={item !== null} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <div className="flex items-start gap-4">
          <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-coral-soft text-coral">
            <Icon name="trash" size={22} />
          </div>
          <DialogHeader>
            <DialogTitle>Remove wallpaper?</DialogTitle>
            <DialogDescription>
              <span className="font-medium text-ink">“{item?.title}”</span> will be deleted
              from your library, including the copied MP4 and its preview image. Your original
              file stays untouched.
            </DialogDescription>
          </DialogHeader>
        </div>
        <DialogFooter>
          <DialogClose asChild>
            <Button variant="ghost" disabled={busy}>
              Cancel
            </Button>
          </DialogClose>
          <Button variant="danger" onClick={onConfirm} disabled={busy}>
            <Icon
              name={busy ? "refresh-cw" : "trash"}
              size={16}
              className={busy ? "animate-spin" : undefined}
            />
            {busy ? "Removing…" : "Remove"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
