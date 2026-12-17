import React from "react";
import { cn } from "lib/utils";

type Props = {
  className?: string;
  children: React.ReactNode;
};

export default function MapControls({ className, children }: Props) {
  return (
    <div
      role="group"
      aria-label="Map controls"
      className={cn(
        "absolute z-10 flex flex-col gap-px overflow-hidden rounded-lg border border-input bg-border shadow-md",
        className
      )}
    >
      {children}
    </div>
  );
}
