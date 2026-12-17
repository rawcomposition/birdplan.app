import React from "react";
import clsx from "clsx";
import { formatFrequency, fullMonths } from "lib/helpers";
import { frequencyFraction, isMonthInRange } from "lib/targets";

const MONTH_INITIALS = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];

type Props = {
  monthly: number[];
  startMonth?: number;
  endMonth?: number;
  className?: string;
};

export default function MonthlyFrequencyChart({ monthly, startMonth, endMonth, className }: Props) {
  const [hover, setHover] = React.useState<number | null>(null);
  const fractions = monthly.map(frequencyFraction);

  return (
    <div className={clsx("flex flex-col", className)}>
      <div
        className="flex relative cursor-default gap-1.5 flex-1 min-h-0"
        onMouseLeave={() => setHover(null)}
      >
        {monthly.map((v, i) => {
          const inRange = isMonthInRange(i + 1, startMonth, endMonth);
          const isHover = hover === i;
          return (
            <div
              key={i}
              onMouseEnter={() => setHover(i)}
              className="flex-1 flex flex-col items-center min-w-0 gap-1.5"
            >
              <div className="w-full flex items-end h-40 sm:h-auto sm:flex-1">
                <div className="w-full relative" style={{ height: `${fractions[i] * 100}%` }}>
                  <div
                    className={clsx(
                      "w-full h-full transition-colors rounded-md",
                      inRange ? (isHover ? "bg-primary-hover" : "bg-primary") : isHover ? "bg-gray-600" : "bg-gray-300"
                    )}
                  />
                  {isHover && (
                    <div
                      className={clsx(
                        "absolute bottom-full mb-1.5 pointer-events-none whitespace-nowrap bg-gray-900 text-white text-[11px] font-medium rounded px-2 py-1 shadow-md z-10",
                        i > 1 && i < 10 ? "left-1/2 -translate-x-1/2" : i <= 1 ? "left-0" : "right-0"
                      )}
                    >
                      {fullMonths[i]} · {formatFrequency(monthly[i])}%
                    </div>
                  )}
                </div>
              </div>
              <div
                className={clsx(
                  "text-[10.5px] mt-1.5",
                  inRange ? "text-primary-hover font-bold" : "text-gray-500 font-medium"
                )}
              >
                {MONTH_INITIALS[i]}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
