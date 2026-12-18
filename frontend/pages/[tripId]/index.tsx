import React from "react";
import { useTrip } from "hooks/useTrip";
import useTripMap from "hooks/useTripMap";
import useRegionHotspots from "hooks/useRegionHotspots";
import useRecommendedHotspots from "hooks/useRecommendedHotspots";
import useLocationFilter from "hooks/useLocationFilter";
import { useModal } from "stores/modals";
import TripPanelContent from "components/TripPanelContent";
import SearchInput from "components/SearchInput";
import FilterChip from "components/FilterChip";
import FilterField from "components/FilterField";
import HotspotFilterPopover from "components/HotspotFilterPopover";
import Icon from "components/Icon";
import InfoPopover from "components/InfoPopover";
import SelectDropdown from "components/SelectDropdown";
import SegmentedControl from "components/SegmentedControl";
import TargetViewToggle from "components/TargetViewToggle";
import EmptyState from "components/EmptyState";
import LoadingState from "components/LoadingState";
import { Button } from "components/ui/button";
import PlaceRow from "components/PlaceRow";
import {
  DEFAULT_HOTSPOT_FILTERS,
  HotspotFilters,
  RECOMMENDED_FREQUENCIES,
  matchesHotspotFilters,
  useHotspotFilterPreferencesStore,
} from "stores/hotspotFilterPreferences";
import { useTargetPreferencesStore } from "stores/targetPreferences";
import { getHotspotImage, getPlaceImage, getSavedHotspotImage } from "lib/helpers";
import { cn } from "lib/utils";

type SortKey = "species" | "name";

type Place = {
  kind: "hotspot" | "marker";
  id: string;
  name: string;
  image: string;
  count?: number;
  note?: string;
  onSelect: () => void;
};

const SORT_OPTIONS: { value: SortKey; label: string }[] = [
  { value: "species", label: "Species" },
  { value: "name", label: "Name" },
];

const FREQUENCY_OPTIONS = RECOMMENDED_FREQUENCIES.map((it) => ({ value: String(it), label: `≥ ${it}%` }));

const RECOMMENDED_FILTER_KEYS: (keyof HotspotFilters)[] = ["minChecklists"];

const ALL_LIMIT = 500;

const byName = (a: Place, b: Place) => a.name.localeCompare(b.name);

export default function TripHotspots() {
  const { trip, dateRangeLabel, placesView, setPlacesView, hotspotFilters, setHotspotFilters } = useTrip();
  const { open } = useModal();
  const { reveal } = useTripMap();
  const { data: regionHotspots } = useRegionHotspots(trip?.region, { area: trip?.customArea });
  const [search, setSearch] = React.useState("");
  const [sort, setSort] = React.useState<SortKey>("species");
  const matchesLocation = useLocationFilter();
  const showAll = placesView === "all";
  const isRecommended = placesView === "recommended";
  const recommended = useRecommendedHotspots({ enabled: isRecommended });
  const { period, setPeriod } = useTargetPreferencesStore();
  const frequency = useHotspotFilterPreferencesStore((s) => s.recommendedFrequency);
  const setFrequency = useHotspotFilterPreferencesStore((s) => s.setRecommendedFrequency);

  const hotspots = trip?.hotspots || [];
  const markers = trip?.markers || [];
  const savedIds = new Set(hotspots.map((it) => it.id));

  const markerPlaces: Place[] = markers.map((it) => ({
    kind: "marker",
    id: it.id,
    name: it.name,
    image: getPlaceImage(it.icon),
    onSelect: () => {
      open("viewMarker", { markerId: it.id });
      reveal(it);
    },
  }));

  const savedPlaces: Place[] = [
    ...hotspots
      .filter((it) => matchesHotspotFilters(it, hotspotFilters))
      .map((it) => ({
        kind: "hotspot" as const,
        id: it.id,
        name: it.name,
        image: getSavedHotspotImage(it),
        count: it.species || 0,
        note: it.deletedAt ? "Deleted from eBird" : undefined,
        onSelect: () => {
          open("hotspot", { hotspot: it });
          reveal(it);
        },
      })),
    ...markerPlaces,
  ];

  const unsavedPlaces: Place[] = (regionHotspots || [])
    .filter((it) => !savedIds.has(it.id) && matchesHotspotFilters(it, hotspotFilters))
    .map((it) => ({
      kind: "hotspot" as const,
      id: it.id,
      name: it.name,
      image: getHotspotImage(it.species),
      count: it.species,
      onSelect: () => {
        open("hotspot", { hotspot: it });
        reveal(it);
      },
    }));

  const recommendedPlaces: Place[] = recommended.hotspots.map(({ hotspot, saved, targets, checklists }) => ({
    kind: "hotspot",
    id: hotspot.id,
    name: hotspot.name,
    image: saved ? getSavedHotspotImage(hotspot) : getHotspotImage(hotspot.species || 0),
    count: targets,
    note: `${checklists.toLocaleString()} checklists`,
    onSelect: () => {
      open("hotspot", { hotspot });
      reveal(hotspot);
    },
  }));

  const allPlaces = [...savedPlaces, ...unsavedPlaces];
  const places = isRecommended ? recommendedPlaces : showAll ? allPlaces : savedPlaces;
  const isFilteredOut = isRecommended
    ? hotspotFilters.minChecklists > DEFAULT_HOTSPOT_FILTERS.minChecklists
    : !places.length && (hotspots.length > 0 || (showAll && !!regionHotspots?.length));

  const matchesSearch = (it: Place) => matchesLocation(it, search);
  const matching = places.filter(matchesSearch);
  const filtered = isRecommended
    ? matching
    : matching.sort((a, b) => (sort === "species" ? (b.count ?? -1) - (a.count ?? -1) : 0) || byName(a, b));
  const customPlaces = isRecommended ? markerPlaces.filter(matchesSearch).sort(byName) : [];
  const isTruncated = showAll && filtered.length > ALL_LIMIT;
  const visible = isTruncated ? filtered.slice(0, ALL_LIMIT) : filtered;
  const isSearching = !!search.trim();
  const showEmptyState = !visible.length && !(isSearching && customPlaces.length);

  const clearFilters = (
    <Button
      variant="outline"
      size="sm"
      onClick={() =>
        setHotspotFilters(
          isRecommended ? { minChecklists: DEFAULT_HOTSPOT_FILTERS.minChecklists } : DEFAULT_HOTSPOT_FILTERS
        )
      }
    >
      Clear filters
    </Button>
  );

  const renderRow = (it: Place) => (
    <PlaceRow
      key={`${it.kind}-${it.id}`}
      id={it.id}
      image={it.image}
      name={it.name}
      count={it.count}
      note={it.note}
      onClick={it.onSelect}
    />
  );

  return (
    <TripPanelContent
      className="p-0"
      toolbar={
        <>
          <div className="flex gap-2">
            <SearchInput
              className="flex-1"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={
                isRecommended
                  ? "Search places"
                  : showAll
                    ? `Search ${allPlaces.length} places`
                    : "Search saved places"
              }
            />
            {!isRecommended && (
              <SelectDropdown
                value={sort}
                onChange={setSort}
                options={SORT_OPTIONS}
                label="Sort"
                variant="toolbar"
              />
            )}
            <HotspotFilterPopover
              filters={hotspotFilters}
              onChange={setHotspotFilters}
              keys={isRecommended ? RECOMMENDED_FILTER_KEYS : undefined}
            >
              {isRecommended && (
                <FilterField label="Target period">
                  <SegmentedControl
                    fullWidth
                    value={period}
                    onChange={setPeriod}
                    options={[
                      { value: "all", label: "All Year" },
                      { value: "trip", label: dateRangeLabel },
                    ]}
                  />
                </FilterField>
              )}
            </HotspotFilterPopover>
          </div>
          <div className="flex items-center gap-1.5">
            <FilterChip size="sm" active={showAll} onClick={() => setPlacesView("all")}>
              All {allPlaces.length}
            </FilterChip>
            <FilterChip
              size="sm"
              active={placesView === "saved"}
              onClick={() => setPlacesView("saved")}
              className="pl-2"
            >
              <Icon name="star" className="text-star" />
              Saved {savedPlaces.length}
            </FilterChip>
            <FilterChip size="sm" active={isRecommended} onClick={() => setPlacesView("recommended")}>
              Recommended
            </FilterChip>
            {!isRecommended && (
              <span className="ml-auto translate-y-0.5 pr-1 text-xs text-muted-foreground">Species</span>
            )}
          </div>
          {isRecommended && (
            <div className="flex items-center gap-1.5">
              <TargetViewToggle trip={trip} compact align="left" />
              <SelectDropdown
                compact
                align="left"
                value={String(frequency)}
                onChange={(value) => setFrequency(Number(value))}
                options={FREQUENCY_OPTIONS}
                label="Frequency"
              />
              <span className="ml-auto flex items-center gap-1.5 pr-1 text-xs text-muted-foreground">
                Targets
                <InfoPopover label="About target counts">
                  Targets seen on at least {frequency}% of checklists. Frequencies are adjusted for the number of
                  checklists, so a hotspot with few checklists needs a higher frequency for a species to count. A
                  hotspot&apos;s own target list isn&apos;t adjusted and can show more species.
                </InfoPopover>
              </span>
            </div>
          )}
        </>
      }
    >
      {trip && <title>{`${trip.name} | BirdPlan.app`}</title>}
      {visible.length > 0 && (
        <div
          className={cn("flex flex-col transition-opacity duration-200", recommended.isFetching && "opacity-50")}
          aria-busy={recommended.isFetching}
        >
          {visible.map(renderRow)}
          {isTruncated && (
            <p className="px-4 py-2.5 text-xs text-muted-foreground">
              Showing {ALL_LIMIT} of {filtered.length}
            </p>
          )}
        </div>
      )}
      {showEmptyState && (
        <div className="p-4">
          {isSearching && places.length ? (
            <EmptyState inline title="No places match your search." />
          ) : isRecommended && recommended.isLoading ? (
            <LoadingState inline label="Finding recommended hotspots…" className="py-4" />
          ) : isRecommended && recommended.isError ? (
            <EmptyState
              variant="destructive"
              title="Failed to load recommended hotspots"
              onRetry={() => recommended.refetch()}
            />
          ) : isFilteredOut ? (
            <EmptyState title="No hotspots match your filters" action={clearFilters} />
          ) : isRecommended ? (
            <EmptyState
              inline
              title={`No hotspots with ≥ ${frequency}% targets${period === "trip" ? ` in ${dateRangeLabel}` : ""}.`}
            />
          ) : showAll ? (
            <EmptyState inline title="No hotspots found in this region." />
          ) : (
            <EmptyState
              icon="mapFlatPin"
              title="No saved places yet"
              description="Switch to All to find hotspots to save, or add a custom location from the map."
            />
          )}
        </div>
      )}
      {customPlaces.length > 0 && (
        <>
          <h3 className="border-b border-border/70 bg-muted px-4 py-1.5 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            Custom places
          </h3>
          <div className="flex flex-col">{customPlaces.map(renderRow)}</div>
        </>
      )}
      {isRecommended && recommended.citation && (
        <p className="px-4 py-4 text-center text-xs text-muted-foreground/70">{recommended.citation}</p>
      )}
    </TripPanelContent>
  );
}
