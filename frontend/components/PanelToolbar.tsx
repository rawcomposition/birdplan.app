import React from "react";
import { cn } from "lib/utils";

export default function PanelToolbar({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      className={cn(
        "flex shrink-0 flex-col gap-2 border-b border-border bg-background px-3 py-2.5 print:hidden",
        className
      )}
      {...props}
    />
  );
}
