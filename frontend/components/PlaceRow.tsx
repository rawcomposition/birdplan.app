import React from "react";
import { CalendarDays } from "lucide-react";
import { useMapListItem } from "stores/tripMap";
import { cn } from "lib/utils";

type Props = {
  id: string;
  image: string;
  name: string;
  meta?: React.ReactNode;
  dayIndexes?: number[];
  onClick: () => void;
};

export default function PlaceRow({ id, image, name, meta, dayIndexes = [], onClick }: Props) {
  const { highlightClassName, listItemProps } = useMapListItem(id);

  return (
    <button
      type="button"
      onClick={onClick}
      {...listItemProps}
      className={cn(
        "flex w-full items-center gap-3 rounded-lg px-2 py-2.5 text-left transition-colors hover:bg-primary/5",
        highlightClassName,
      )}
    >
      <img src={`/markers/${image}.png`} alt="" className="size-4.5 shrink-0" />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-sm font-semibold text-foreground">{name}</span>
        {(meta || dayIndexes.length > 0) && (
          <span className="mt-0.5 flex min-w-0 items-center gap-1.5">
            {meta && <span className="truncate text-xs text-muted-foreground">{meta}</span>}
            {meta && dayIndexes.length > 0 && <span className="text-xs text-muted-foreground">·</span>}
            {dayIndexes.length > 0 && (
              <span className="flex shrink-0 items-center gap-1 text-xs text-muted-foreground">
                <CalendarDays className="size-3" />
                {dayIndexes.length === 1 ? "Day" : "Days"} {dayIndexes.map((index) => index + 1).join(", ")}
              </span>
            )}
          </span>
        )}
      </span>
    </button>
  );
}
