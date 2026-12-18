import React from "react";
import { GripVertical } from "lucide-react";
import { cn } from "lib/utils";

export default function DragHandle({ className, ...props }: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      aria-label="Drag to reorder"
      data-base-ui-swipe-ignore
      className={cn(
        "absolute inset-y-0 left-0 z-10 flex w-4 touch-none cursor-grab items-center justify-center text-muted-foreground/50 hover:text-muted-foreground active:cursor-grabbing print:hidden",
        className
      )}
      {...props}
    >
      <GripVertical className="size-3.5" />
    </button>
  );
}
