import React from "react";
import { Tooltip, TooltipContent, TooltipTrigger } from "components/ui/tooltip";
import { cn } from "lib/utils";

type Props = React.ComponentProps<"button"> & {
  label: string;
  active?: boolean;
};

export default function MapButton({ label, active, className, children, ...props }: Props) {
  return (
    <Tooltip>
      <TooltipTrigger
        type="button"
        aria-label={label}
        className={cn(
          "flex size-10 items-center justify-center bg-card hover:bg-muted focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring md:size-9 [&_svg]:size-4.5",
          active ? "text-primary" : "text-secondary-foreground",
          className
        )}
        {...props}
      >
        {children}
      </TooltipTrigger>
      <TooltipContent side="right" sideOffset={8}>
        {label}
      </TooltipContent>
    </Tooltip>
  );
}
