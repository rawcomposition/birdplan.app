import Icon from "components/Icon";
import SelectDropdown from "components/SelectDropdown";
import SegmentedControl from "components/SegmentedControl";
import FilterChip from "components/FilterChip";
import FilterField from "components/FilterField";
import FilterPopover from "components/FilterPopover";
import MinStepper from "components/MinStepper";
import PanelToolbar from "components/PanelToolbar";
import { useTrip } from "hooks/useTrip";
import {
  hasActiveSpeciesHotspotFilters,
  useSpeciesHotspotPreferences,
  type SpeciesHotspotSort,
} from "stores/speciesHotspotPreferences";
import { useTargetPreferencesStore } from "stores/targetPreferences";

const SORT_OPTIONS: { value: SpeciesHotspotSort; label: string }[] = [
  { value: "best", label: "Best" },
  { value: "freq", label: "Frequency" },
];

const MIN_OBS_STEPS = [1, 2, 5, 10, 25, 50, 100, 200, 300, 400];

type Props = {
  className?: string;
};

export default function SpeciesHotspotToolbar({ className }: Props) {
  const { dateRangeLabel } = useTrip();
  const { period, setPeriod } = useTargetPreferencesStore();
  const preferences = useSpeciesHotspotPreferences();
  const { scope, setScope, sort, setSort, minObservations, setMinObservations, recentDays, setRecentDays } =
    preferences;

  return (
    <PanelToolbar className={className}>
      <div className="flex items-center gap-2">
        <h2 className="flex-1 px-1 text-base font-bold text-foreground">Top hotspots</h2>
        <SelectDropdown value={sort} onChange={setSort} options={SORT_OPTIONS} label="Sort" variant="toolbar" />
        <FilterPopover
          title="Filter hotspots"
          isActive={hasActiveSpeciesHotspotFilters(preferences)}
          onClear={preferences.clearFilters}
        >
          <div className="flex flex-col gap-4">
            <FilterField label="Last seen (days)">
              <SegmentedControl
                value={recentDays}
                onChange={setRecentDays}
                options={[
                  { value: null, label: "Any" },
                  { value: 3, label: "3" },
                  { value: 7, label: "7" },
                  { value: 14, label: "14" },
                  { value: 30, label: "30" },
                ]}
              />
            </FilterField>
            <FilterField label="Minimum observations">
              <MinStepper value={minObservations} onChange={setMinObservations} steps={MIN_OBS_STEPS} min={1} />
            </FilterField>
          </div>
        </FilterPopover>
      </div>
      <div className="flex items-center gap-1.5">
        <FilterChip size="sm" active={scope === "all"} onClick={() => setScope("all")}>
          All
        </FilterChip>
        <FilterChip size="sm" active={scope === "saved"} onClick={() => setScope("saved")} className="pl-2">
          <Icon name="star" className="text-star" />
          Saved
        </FilterChip>
        {dateRangeLabel && (
          <SelectDropdown
            compact
            variant="toolbar"
            className="ml-auto"
            value={period}
            onChange={setPeriod}
            options={[
              { value: "all", label: "All year" },
              { value: "trip", label: dateRangeLabel },
            ]}
          />
        )}
      </div>
    </PanelToolbar>
  );
}
