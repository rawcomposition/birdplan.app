import { cn } from "lib/utils";
import Icon from "components/Icon";
import LastSeen from "components/LastSeen";
import { formatFrequency } from "lib/helpers";
import { useMapListItem } from "stores/tripMap";
import type { SpeciesHotspot } from "hooks/useSpeciesHotspots";

type Props = {
  hotspots: SpeciesHotspot[];
  regionCode: string;
  onSelect: (id: string) => void;
  loading?: boolean;
  loadingLastSeen?: boolean;
};

export default function SpeciesHotspotList({ hotspots, regionCode, onSelect, loading, loadingLastSeen }: Props) {
  return (
    <div className={cn("flex flex-col transition-opacity duration-200", loading && "opacity-50")} aria-busy={loading}>
      {hotspots.map((it, i) => (
        <SpeciesHotspotRow
          key={it.id}
          hotspot={it}
          rank={i + 1}
          regionCode={regionCode}
          loadingLastSeen={loadingLastSeen}
          onSelect={onSelect}
        />
      ))}
    </div>
  );
}

type RowProps = {
  hotspot: SpeciesHotspot;
  rank: number;
  regionCode: string;
  loadingLastSeen?: boolean;
  onSelect: (id: string) => void;
};

function SpeciesHotspotRow({ hotspot, rank, regionCode, loadingLastSeen, onSelect }: RowProps) {
  const { id, name, saved, frequency, samples, lastSeenDate } = hotspot;
  const { highlightClassName, listItemProps } = useMapListItem(id);

  return (
    <button
      type="button"
      onClick={() => onSelect(id)}
      {...listItemProps}
      className={cn(
        "flex min-h-13 w-full scroll-mt-24 items-center gap-2.5 border-b border-border/70 px-4 py-1.5 text-left transition-colors hover:bg-primary/5",
        highlightClassName
      )}
    >
      <span className="min-w-5 shrink-0 text-center text-sm tabular-nums text-muted-foreground">{rank}</span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5 text-sm font-medium text-foreground">
          <span className="truncate">{name}</span>
          {saved && <Icon name="star" className="shrink-0 text-star" />}
        </span>
        <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <LastSeen date={lastSeenDate} regionCode={regionCode} isLoading={loadingLastSeen} />
          <span className="shrink-0">· {samples.toLocaleString()} checklists</span>
        </span>
      </span>
      <span className="shrink-0 text-right text-sm font-bold tabular-nums text-foreground">
        {formatFrequency(frequency)}%
      </span>
    </button>
  );
}
