import React from "react";
import { useMapListItem } from "stores/tripMap";
import { cn } from "lib/utils";

type Props = {
  id: string;
  image: string;
  name: string;
  species?: number;
  note?: React.ReactNode;
  onClick: () => void;
};

export default function PlaceRow({ id, image, name, species, note, onClick }: Props) {
  const { highlightClassName, listItemProps } = useMapListItem(id);

  return (
    <button
      type="button"
      onClick={onClick}
      {...listItemProps}
      className={cn(
        "flex min-h-10 w-full items-center gap-2.5 border-b border-border/70 px-4 py-1.5 text-left transition-colors hover:bg-primary/5",
        highlightClassName
      )}
    >
      <img src={`/markers/${image}.png`} alt="" className="size-4.5 shrink-0" />
      <span className="min-w-0 flex-1 leading-tight">
        <span className="block text-sm font-medium text-foreground">{name}</span>
        {note && <span className="block truncate text-xs text-muted-foreground">{note}</span>}
      </span>
      <span className="w-8 shrink-0 text-right text-sm font-bold tabular-nums text-foreground">{species}</span>
    </button>
  );
}
