import React from "react";
import { Badge } from "components/ui/badge";
import { cn } from "lib/utils";

type Option<T> = { value: T; label: string; icon?: React.ReactNode; count?: number };

type Props<T> = {
  options: Option<T>[];
  value: T;
  onChange: (value: T) => void;
  fullWidth?: boolean;
  className?: string;
};

export default function SegmentedControl<T extends string | number | null>({
  options,
  value,
  onChange,
  fullWidth,
  className,
}: Props<T>) {
  return (
    <div
      className={cn(
        "h-9 items-center rounded-lg border border-border bg-muted p-0.5",
        fullWidth ? "flex w-full" : "inline-flex",
        className
      )}
    >
      {options.map((option) => (
        <button
          key={String(option.value)}
          type="button"
          onClick={() => onChange(option.value)}
          className={cn(
            "inline-flex h-full items-center gap-1.5 whitespace-nowrap rounded-md px-3 text-xs font-medium",
            fullWidth && "flex-1 justify-center",
            value === option.value ? "bg-card text-foreground shadow-xs" : "text-secondary-foreground hover:text-foreground"
          )}
        >
          {option.icon}
          {option.label}
          {option.count != null && (
            <Badge variant="secondary" className="h-4 bg-foreground/10 px-1.5 tabular-nums">
              {option.count}
            </Badge>
          )}
        </button>
      ))}
    </div>
  );
}
