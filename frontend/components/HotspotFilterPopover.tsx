import React from "react";
import FilterPopover from "components/FilterPopover";
import HotspotFilterFields from "components/HotspotFilterFields";
import { DEFAULT_HOTSPOT_FILTERS, HotspotFilters } from "stores/hotspotFilterPreferences";

const ALL_KEYS = Object.keys(DEFAULT_HOTSPOT_FILTERS) as (keyof HotspotFilters)[];

type Props = {
  filters: HotspotFilters;
  onChange: (filters: Partial<HotspotFilters>) => void;
  keys?: (keyof HotspotFilters)[];
  children?: React.ReactNode;
};

export default function HotspotFilterPopover({ filters, onChange, keys = ALL_KEYS, children }: Props) {
  return (
    <FilterPopover
      title="Filter hotspots"
      isActive={keys.some((key) => filters[key] !== DEFAULT_HOTSPOT_FILTERS[key])}
      onClear={() => onChange(Object.fromEntries(keys.map((key) => [key, DEFAULT_HOTSPOT_FILTERS[key]])))}
      className="w-56"
    >
      <div className="flex flex-col gap-4">
        <HotspotFilterFields filters={filters} onChange={onChange} keys={keys} />
        {children}
      </div>
    </FilterPopover>
  );
}
