import React from "react";
import { useMapListItem } from "stores/tripMap";
import PlaceIcon from "components/PlaceIcon";
import Icon from "components/Icon";
import { cn } from "lib/utils";

type Props = Omit<React.ComponentProps<"div">, "id" | "onClick"> & {
  id: string;
  image?: string;
  name: string;
  species?: number;
  note?: React.ReactNode;
  divided?: boolean;
  start?: React.ReactNode;
  end?: React.ReactNode;
  onClick?: () => void;
};

export default function PlaceRow({
  id,
  image,
  name,
  species,
  note,
  divided = true,
  start,
  end,
  onClick,
  className,
  ...props
}: Props) {
  const { highlightClassName, listItemProps } = useMapListItem(id);

  return (
    <div
      {...props}
      {...listItemProps}
      className={cn(
        "relative flex min-h-10 w-full items-center gap-2.5 px-4 py-1.5 text-left transition-colors",
        divided && "border-b border-border/70",
        onClick && "hover:bg-primary/5",
        highlightClassName,
        className
      )}
    >
      {start}
      {image ? <PlaceIcon image={image} /> : <Icon name="warning" className="shrink-0 text-destructive" />}
      <span className="min-w-0 flex-1 leading-tight">
        {onClick ? (
          <button
            type="button"
            onClick={onClick}
            className="block text-left text-sm font-medium text-foreground after:absolute after:inset-0"
          >
            {name}
          </button>
        ) : (
          <span className="block text-sm font-medium text-foreground">{name}</span>
        )}
        {note && <span className="block truncate text-xs text-muted-foreground">{note}</span>}
      </span>
      {species != null && (
        <span className="w-8 shrink-0 text-right text-sm font-bold tabular-nums text-foreground">{species}</span>
      )}
      {end && <span className="relative flex shrink-0 items-center">{end}</span>}
    </div>
  );
}
