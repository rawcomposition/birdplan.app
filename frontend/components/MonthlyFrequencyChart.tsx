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

export default function MonthlyFrequencyChart({ monthly, startMonth, endMonth, className }: Props) {
  return (
    <div className={cn("flex gap-1.5", className)}>
      {monthly.map((value, i) => {
        const inRange = isMonthInRange(i + 1, startMonth, endMonth);
        return (
          <Tooltip key={fullMonths[i]}>
            <TooltipTrigger render={<div className="flex min-w-0 flex-1 cursor-default flex-col gap-1" />}>
              <span className="flex min-h-0 flex-1 items-end">
                <span
                  className={cn("w-full rounded-sm", inRange ? "bg-primary" : "bg-primary/30")}
                  style={{ height: `${frequencyFraction(value) * 100}%` }}
                />
              </span>
              <span
                className={cn("text-center text-xs", inRange ? "font-bold text-primary-hover" : "text-muted-foreground")}
              >
                {fullMonths[i][0]}
              </span>
            </TooltipTrigger>
            <TooltipContent>
              {fullMonths[i]} · {formatFrequency(value)}%
            </TooltipContent>
          </Tooltip>
        );
      })}
    </div>
  );
}
