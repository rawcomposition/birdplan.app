import React from "react";
import { useTrip } from "hooks/useTrip";
import useTripMap from "hooks/useTripMap";
import useRegionHotspots from "hooks/useRegionHotspots";
import { useModal } from "stores/modals";
import TripPanelContent from "components/TripPanelContent";
import SearchInput from "components/SearchInput";
import SegmentedControl from "components/SegmentedControl";
import SelectDropdown from "components/SelectDropdown";
import EmptyState from "components/EmptyState";
import PlaceRow from "components/PlaceRow";
import { getHotspotImage, getPlaceImage, getSavedHotspotImage } from "lib/helpers";
import { getLocationDayIndexes, getTripDays } from "lib/itinerary";

type ListMode = "saved" | "all";
type SortKey = "species" | "name";

type Place = {
  kind: "hotspot" | "marker";
  id: string;
  name: string;
  image: string;
  species: number;
  meta: string;
  onSelect: () => void;
};

const SORT_OPTIONS: { value: SortKey; label: string }[] = [
  { value: "species", label: "Most species" },
  { value: "name", label: "Name" },
];

const ALL_LIMIT = 100;

export default function TripHotspots() {
  const { trip, hotspotFilters } = useTrip();
  const { open } = useModal();
  const { reveal } = useTripMap();
  const { data: regionHotspots } = useRegionHotspots(trip?.region, { area: trip?.customArea });
  const [search, setSearch] = React.useState("");
  const [mode, setMode] = React.useState<ListMode>("saved");
  const [sort, setSort] = React.useState<SortKey>("species");
  const days = getTripDays(trip);

  const hotspots = trip?.hotspots || [];
  const markers = trip?.markers || [];
  const savedIds = new Set(hotspots.map((it) => it.id));

  const savedPlaces: Place[] = [
    ...hotspots.map((it) => ({
      kind: "hotspot" as const,
      id: it.id,
      name: it.name,
      image: getSavedHotspotImage(it),
      species: it.species || 0,
      meta: it.deletedAt ? "Deleted from eBird" : `${it.species || 0} species`,
      onSelect: () => {
        open("hotspot", { hotspot: it });
        reveal(it);
      },
    })),
    ...markers.map((it) => ({
      kind: "marker" as const,
      id: it.id,
      name: it.name,
      image: getPlaceImage(it.icon),
      species: -1,
      meta: "Marker",
      onSelect: () => {
        open("viewMarker", { markerId: it.id });
        reveal(it);
      },
    })),
  ];

  const unsavedPlaces: Place[] = (regionHotspots || [])
    .filter(
      (it) =>
        !savedIds.has(it.id) &&
        it.checklists >= hotspotFilters.minChecklists &&
        it.species >= hotspotFilters.minSpecies,
    )
    .map((it) => ({
      kind: "hotspot" as const,
      id: it.id,
      name: it.name,
      image: getHotspotImage(it.species),
      species: it.species,
      meta: `${it.species} species`,
      onSelect: () => {
        open("hotspot", { hotspot: it });
        reveal(it);
      },
    }));

  const allPlaces = [...savedPlaces, ...unsavedPlaces];
  const places = mode === "saved" ? savedPlaces : allPlaces;

  const query = search.trim().toLowerCase();
  const filtered = places
    .filter((it) => it.name.toLowerCase().includes(query))
    .sort((a, b) => (sort === "species" ? b.species - a.species : 0) || a.name.localeCompare(b.name));
  const isTruncated = mode === "all" && filtered.length > ALL_LIMIT;
  const visible = isTruncated ? filtered.slice(0, ALL_LIMIT) : filtered;

  return (
    <TripPanelContent>
      {trip && <title>{`${trip.name} | BirdPlan.app`}</title>}
      <div className="flex flex-col gap-3">
        <SearchInput value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Search places" />
        <SegmentedControl
          fullWidth
          value={mode}
          onChange={setMode}
          options={[
            { value: "saved", label: "Saved", count: savedPlaces.length },
            { value: "all", label: "All", count: allPlaces.length },
          ]}
        />
        <div className="flex items-center justify-between text-xs text-muted-foreground">
          <span>
            {isTruncated
              ? `Top ${ALL_LIMIT} of ${filtered.length} · search to find more`
              : `${filtered.length} ${filtered.length === 1 ? "place" : "places"}`}
          </span>
          <SelectDropdown compact value={sort} onChange={setSort} options={SORT_OPTIONS} label="Sort" />
        </div>
        {visible.length ? (
          <div className="-mx-2 flex flex-col">
            {visible.map((it) => (
              <PlaceRow
                key={`${it.kind}-${it.id}`}
                id={it.id}
                image={it.image}
                name={it.name}
                meta={it.meta}
                dayIndexes={getLocationDayIndexes(days, it.id)}
                onClick={it.onSelect}
              />
            ))}
          </div>
        ) : query && places.length ? (
          <EmptyState inline title="No places match your search." />
        ) : mode === "all" ? (
          <EmptyState inline title="No hotspots found in this region." />
        ) : (
          <EmptyState
            icon="mapFlatPin"
            title="No saved places yet"
            description="Click a hotspot on the map to save it to your trip, or add your own marker."
          />
        )}
      </div>
    </TripPanelContent>
  );
}
