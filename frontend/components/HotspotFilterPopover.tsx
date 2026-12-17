import { SlidersHorizontal } from "lucide-react";
import FilterChip from "components/FilterChip";
import HotspotFilterFields from "components/HotspotFilterFields";
import { Button } from "components/ui/button";
import { Popover, PopoverClose, PopoverContent, PopoverTitle, PopoverTrigger } from "components/ui/popover";
import { DEFAULT_HOTSPOT_FILTERS, hasActiveHotspotFilters, HotspotFilters } from "stores/hotspotFilterPreferences";

type Props = {
  filters: HotspotFilters;
  onChange: (filters: Partial<HotspotFilters>) => void;
};

export default function HotspotFilterPopover({ filters, onChange }: Props) {
  const isActive = hasActiveHotspotFilters(filters);

  return (
    <Popover>
      <PopoverTrigger
        render={<FilterChip active={isActive} aria-label="Filter hotspots" title="Filters" className="rounded-lg" />}
      >
        <SlidersHorizontal className="size-4" />
      </PopoverTrigger>
      <PopoverContent align="end" className="w-56">
        <div className="mb-4 flex items-center justify-between">
          <PopoverTitle>Filter hotspots</PopoverTitle>
          {isActive && (
            <PopoverClose render={<Button variant="link" />} onClick={() => onChange(DEFAULT_HOTSPOT_FILTERS)}>
              Clear
            </PopoverClose>
          )}
        </div>
        <HotspotFilterFields filters={filters} onChange={onChange} />
      </PopoverContent>
    </Popover>
  );
}
