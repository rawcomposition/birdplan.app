import { SlidersHorizontal } from "lucide-react";
import { cn } from "lib/utils";
import MapButton from "components/MapButton";
import HotspotFilterFields from "components/HotspotFilterFields";
import { Button } from "components/ui/button";
import { Popover, PopoverClose, PopoverContent, PopoverTitle, PopoverTrigger } from "components/ui/popover";
import { Switch } from "components/ui/switch";
import { DEFAULT_HOTSPOT_FILTERS, hasActiveHotspotFilters, HotspotFilters } from "stores/hotspotFilterPreferences";

type Props = {
  showAllHotspots: boolean;
  setShowAllHotspots: (show: boolean) => void;
  hotspotFilters: HotspotFilters;
  setHotspotFilters: (filters: Partial<HotspotFilters>) => void;
};

export default function HotspotFilterMenu({
  showAllHotspots,
  setShowAllHotspots,
  hotspotFilters,
  setHotspotFilters,
}: Props) {
  const isActive = !showAllHotspots || hasActiveHotspotFilters(hotspotFilters);

  const handleClear = () => {
    setShowAllHotspots(true);
    setHotspotFilters(DEFAULT_HOTSPOT_FILTERS);
  };

  return (
    <Popover>
      <PopoverTrigger render={<MapButton label="Filter hotspots" active={isActive} />}>
        <SlidersHorizontal />
      </PopoverTrigger>
      <PopoverContent side="right" align="start" sideOffset={8}>
        <div className="mb-4 flex items-center justify-between">
          <PopoverTitle>Filter hotspots</PopoverTitle>
          {isActive && (
            <PopoverClose render={<Button variant="link" />} onClick={handleClear}>
              Clear
            </PopoverClose>
          )}
        </div>
        <label className="mb-4 flex cursor-pointer items-center justify-between gap-3">
          <span className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">Show saved only</span>
          <Switch checked={!showAllHotspots} onCheckedChange={(checked) => setShowAllHotspots(!checked)} />
        </label>
        <div className={cn(!showAllHotspots && "pointer-events-none opacity-40")}>
          <HotspotFilterFields filters={hotspotFilters} onChange={setHotspotFilters} />
        </div>
      </PopoverContent>
    </Popover>
  );
}
