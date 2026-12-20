import { cva, type VariantProps } from "class-variance-authority";
import * as React from "react";
import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1.5 whitespace-nowrap rounded-full border px-2.5 py-1 text-[11px] font-semibold leading-none tracking-wide",
  {
    variants: {
      variant: {
        default: "border-border bg-surface-2 text-ink-muted",
        outline: "border-border bg-transparent text-ink-muted",
        cobalt: "border-cobalt/30 bg-cobalt-soft text-cobalt-light",
        live: "border-emerald/30 bg-emerald-soft text-emerald-light",
        paused: "border-amber/30 bg-amber-soft text-amber-light",
        danger: "border-coral/30 bg-coral-soft text-coral-light",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  }
);

export interface BadgeProps
  extends React.HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {}

function Badge({ className, variant, ...props }: BadgeProps) {
  return <span className={cn(badgeVariants({ variant }), className)} {...props} />;
}

export { Badge, badgeVariants };
