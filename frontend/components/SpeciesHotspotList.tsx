import React from "react";
import clsx from "clsx";
import { cn } from "lib/utils";
import Icon from "components/Icon";
import { Spinner } from "components/ui/spinner";
import { Card } from "components/ui/card";
import FrequencyBar from "components/FrequencyBar";
import SelectDropdown from "components/SelectDropdown";
import { formatFrequency } from "lib/helpers";
import { useMapListItem } from "stores/tripMap";
import type { OpenBirdingHotspotRanking } from "@birdplan/shared";
import type { TargetPeriod } from "stores/targetPreferences";

export type HotspotItem = OpenBirdingHotspotRanking & {
  saved: boolean;
  lastSeen?: string;
};

type Props = {
  hotspots: HotspotItem[];
  onSelect: (id: string) => void;
  monthMode: TargetPeriod;
  setMonthMode: (m: TargetPeriod) => void;
  tripRangeLabel: string;
  loading?: boolean;
};

export default function SpeciesHotspotList({
  hotspots,
  onSelect,
  monthMode,
  setMonthMode,
  tripRangeLabel,
  loading,
}: Props) {
  return (
    <Card className="overflow-hidden">
      <div className="px-4 py-3 border-b border-border flex items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <div className="text-base font-bold text-gray-800">Top hotspots</div>
          {tripRangeLabel && (
            <SelectDropdown
              compact
              align="left"
              value={monthMode}
              onChange={setMonthMode}
              options={[
                { value: "all", label: "All Year" },
                { value: "trip", label: tripRangeLabel },
              ]}
            />
          )}
        </div>
        {loading ? (
          <div className="flex items-center gap-1.5 text-xs text-gray-500 whitespace-nowrap">
            <Spinner className="size-3.5" />
            Updating…
          </div>
        ) : (
          <div className="text-xs text-muted-foreground whitespace-nowrap">{hotspots.length} results</div>
        )}
      </div>
      <div className={clsx("transition-opacity duration-200", loading && "opacity-50")}>
        {hotspots.map((h, i) => (
          <SpeciesHotspotRow key={h.id} h={h} rank={i + 1} onSelect={onSelect} />
        ))}
      </div>
    </Card>
  );
}

function SpeciesHotspotRow({ h, rank, onSelect }: { h: HotspotItem; rank: number; onSelect: (id: string) => void }) {
  const { highlightClassName, listItemProps } = useMapListItem(h.id);
  return (
    <button
      type="button"
      onClick={() => onSelect(h.id)}
      {...listItemProps}
      className={cn(
        "flex w-full items-start gap-3 border-b border-border/60 px-4 py-3 text-left transition-colors last:border-b-0 hover:bg-primary/5",
        highlightClassName,
      )}
    >
      <span className="w-5 shrink-0 pt-px text-right text-sm font-medium tabular-nums text-muted-foreground">
        {rank}.
      </span>
      <span className="flex min-w-0 flex-1 flex-col gap-1.5">
        <span className="flex items-center gap-2">
          <span className="truncate text-sm font-semibold text-foreground">{h.name}</span>
          {h.saved && <Icon name="star" className="shrink-0 text-star text-sm" />}
        </span>
        <span className="flex items-center justify-between gap-2 text-xs text-secondary-foreground">
          <span>
            <span className="font-bold tabular-nums text-foreground">{formatFrequency(h.frequency)}%</span> of{" "}
            {h.samples} checklists
          </span>
          <LastSeen value={h.lastSeen} />
        </span>
        <FrequencyBar percent={h.frequency} />
      </span>
    </button>
  );
}

function LastSeen({ value }: { value?: string }) {
  if (!value) return <span className="text-gray-500">—</span>;
  const lower = value.toLowerCase();
  const isRecent = lower === "today" || lower === "yesterday";
  const isOld = value.includes("> 30");
  const dot = isRecent ? "bg-success" : "bg-warning";
  const text = isRecent ? "text-success" : isOld ? "text-gray-500" : "text-gray-700";
  return (
    <span className={clsx("inline-flex items-center gap-1.5 whitespace-nowrap", text)}>
      {!isOld && <span className={clsx("w-1.5 h-1.5 rounded-full", dot)} />}
      {value}
    </span>
  );
}
