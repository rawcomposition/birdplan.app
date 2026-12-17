import React from "react";
import { cn } from "lib/utils";
import Icon from "components/Icon";
import MapButton from "components/MapButton";
import HotspotFilterFields from "components/HotspotFilterFields";
import { Button } from "components/ui/button";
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
  const [open, setOpen] = React.useState(false);
  const isActive = !showAllHotspots || hasActiveHotspotFilters(hotspotFilters);

  return (
    <div className="relative">
      <MapButton onClick={() => setOpen((o) => !o)} tooltip={open ? undefined : "Hotspots"} active={isActive}>
        <Icon name="sliders" />
      </MapButton>
      {open && (
        <>
          <div onClick={() => setOpen(false)} className="fixed inset-0 z-30" />
          <div className="absolute top-0 left-14 z-40 w-[300px] bg-card border rounded-xl shadow-lg p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="text-sm font-semibold text-foreground">Filters</div>
              <Button
                variant="link"
                onClick={() => {
                  setShowAllHotspots(true);
                  setHotspotFilters(DEFAULT_HOTSPOT_FILTERS);
                  setOpen(false);
                }}
                className={cn("text-[11px] font-semibold hover:opacity-80", !isActive && "invisible")}
              >
                Clear
              </Button>
            </div>
            <label className="flex items-center justify-between gap-3 mb-4 cursor-pointer">
              <span className="text-[11px] uppercase tracking-wide text-muted-foreground font-semibold">
                Show saved only
              </span>
              <Switch checked={!showAllHotspots} onCheckedChange={(checked) => setShowAllHotspots(!checked)} />
            </label>
            <div className={cn(!showAllHotspots && "opacity-40 pointer-events-none")}>
              <HotspotFilterFields filters={hotspotFilters} onChange={setHotspotFilters} />
            </div>
          </div>
        </>
      )}
    </div>
  );
}
