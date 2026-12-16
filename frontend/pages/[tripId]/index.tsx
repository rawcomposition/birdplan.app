import React from "react";
import { useTrip } from "hooks/useTrip";
import useTripMap from "hooks/useTripMap";
import useRegionHotspots from "hooks/useRegionHotspots";
import { useModal } from "stores/modals";
import TripPanelContent from "components/TripPanelContent";
import SearchInput from "components/SearchInput";
import FilterChip from "components/FilterChip";
import Icon from "components/Icon";
import SelectDropdown from "components/SelectDropdown";
import EmptyState from "components/EmptyState";
import PlaceRow from "components/PlaceRow";
import { getHotspotImage, getPlaceImage, getSavedHotspotImage } from "lib/helpers";

type ListMode = "saved" | "all";
type SortKey = "species" | "name";

type Place = {
  kind: "hotspot" | "marker";
  id: string;
  name: string;
  image: string;
  species: number;
  note?: string;
  onSelect: () => void;
};

const SORT_OPTIONS: { value: SortKey; label: string }[] = [
  { value: "species", label: "Species" },
  { value: "name", label: "Name" },
];

const ALL_LIMIT = 500;

export default function TripHotspots() {
  const { trip, hotspotFilters } = useTrip();
  const { open } = useModal();
  const { reveal } = useTripMap();
  const { data: regionHotspots } = useRegionHotspots(trip?.region, { area: trip?.customArea });
  const [search, setSearch] = React.useState("");
  const [mode, setMode] = React.useState<ListMode>("saved");
  const [sort, setSort] = React.useState<SortKey>("species");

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
      note: it.deletedAt ? "Deleted from eBird" : undefined,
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
      onSelect: () => {
        open("viewMarker", { markerId: it.id });
        reveal(it);
      },
    })),
  ];

  const unsavedPlaces: Place[] = (regionHotspots || [])
    .filter(
      (it) =>
        !savedIds.has(it.id) && it.checklists >= hotspotFilters.minChecklists && it.species >= hotspotFilters.minSpecies
    )
    .map((it) => ({
      kind: "hotspot" as const,
      id: it.id,
      name: it.name,
      image: getHotspotImage(it.species),
      species: it.species,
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
    <TripPanelContent
      className="p-0"
      toolbar={
        <>
          <div className="flex gap-2">
            <SearchInput
              className="flex-1"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={mode === "saved" ? "Search saved places" : `Search ${allPlaces.length} places`}
            />
            <SelectDropdown
              value={sort}
              onChange={setSort}
              options={SORT_OPTIONS}
              label="Sort"
              className="rounded-lg"
            />
          </div>
          <div className="flex items-center gap-1.5">
            <FilterChip size="sm" active={mode === "all"} onClick={() => setMode("all")}>
              All {allPlaces.length}
            </FilterChip>
            <FilterChip size="sm" active={mode === "saved"} onClick={() => setMode("saved")} className="pl-2">
              <Icon name="star" className="text-star" />
              Saved {savedPlaces.length}
            </FilterChip>
            <span className="ml-auto translate-y-0.5 pr-1 text-xs text-muted-foreground">Species</span>
          </div>
        </>
      }
    >
      {trip && <title>{`${trip.name} | BirdPlan.app`}</title>}
      {visible.length ? (
        <div className="flex flex-col">
          {visible.map((it) => (
            <PlaceRow
              key={`${it.kind}-${it.id}`}
              id={it.id}
              image={it.image}
              name={it.name}
              species={it.species >= 0 ? it.species : undefined}
              note={it.note}
              onClick={it.onSelect}
            />
          ))}
          {isTruncated && (
            <p className="px-4 py-2.5 text-xs text-muted-foreground">
              Showing {ALL_LIMIT} of {filtered.length}
            </p>
          )}
        </div>
      ) : (
        <div className="p-4">
          {query && places.length ? (
            <EmptyState inline title="No places match your search." />
          ) : mode === "all" ? (
            <EmptyState inline title="No hotspots found in this region." />
          ) : (
            <EmptyState
              icon="mapFlatPin"
              title="No saved places yet"
              description="Click a hotspot on the map to save it to your trip, or add a custom location."
            />
          )}
        </div>
      )}
    </TripPanelContent>
  );
}
