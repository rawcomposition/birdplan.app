import React from "react";
import { Tooltip, TooltipTrigger, TooltipContent } from "components/ui/tooltip";
import { formatFrequency, fullMonths } from "lib/helpers";
import { frequencyFraction, isMonthInRange } from "lib/targets";
import { cn } from "lib/utils";

type Props = {
  monthly: number[];
  startMonth?: number;
  endMonth?: number;
  className?: string;
};

export default function MiniFrequencyChart({ monthly, startMonth, endMonth, className }: Props) {
  const [hovered, setHovered] = React.useState(0);

  return (
    <Tooltip>
      <TooltipTrigger render={<span className={cn("flex h-7.5 w-11.75 gap-px", className)} />}>
        {monthly.map((value, i) => (
          <span key={i} onMouseEnter={() => setHovered(i)} className="flex flex-1 items-end">
            <span
              className={cn("w-full", isMonthInRange(i + 1, startMonth, endMonth) ? "bg-primary" : "bg-primary/30")}
              style={{ height: `${frequencyFraction(value) * 100}%` }}
            />
          </span>
        ))}
      </TooltipTrigger>
      <TooltipContent>
        {fullMonths[hovered]} · {formatFrequency(monthly[hovered])}%
      </TooltipContent>
    </Tooltip>
  );
}
