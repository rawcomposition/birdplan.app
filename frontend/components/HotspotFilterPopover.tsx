import FilterPopover from "components/FilterPopover";
import HotspotFilterFields from "components/HotspotFilterFields";
import { DEFAULT_HOTSPOT_FILTERS, hasActiveHotspotFilters, HotspotFilters } from "stores/hotspotFilterPreferences";

type Props = {
  filters: HotspotFilters;
  onChange: (filters: Partial<HotspotFilters>) => void;
};

export default function HotspotFilterPopover({ filters, onChange }: Props) {
  return (
    <FilterPopover
      title="Filter hotspots"
      isActive={hasActiveHotspotFilters(filters)}
      onClear={() => onChange(DEFAULT_HOTSPOT_FILTERS)}
      className="w-56"
    >
      <HotspotFilterFields filters={filters} onChange={onChange} />
    </FilterPopover>
  );
}
