import React from "react";
import FilterPopover from "components/FilterPopover";
import HotspotFilterFields from "components/HotspotFilterFields";
import { HotspotFilters } from "stores/hotspotFilterPreferences";

type Props = {
  filters: HotspotFilters;
  onChange: (filters: Partial<HotspotFilters>) => void;
  keys?: (keyof HotspotFilters)[];
  isActive: boolean;
  onClear: () => void;
  children?: React.ReactNode;
};

export default function HotspotFilterPopover({ filters, onChange, keys, isActive, onClear, children }: Props) {
  return (
    <FilterPopover title="Filter hotspots" isActive={isActive} onClear={onClear}>
      <div className="flex flex-col gap-4">
        <HotspotFilterFields filters={filters} onChange={onChange} keys={keys} />
        {children}
      </div>
    </FilterPopover>
  );
}
