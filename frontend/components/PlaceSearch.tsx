import React from "react";
import { Autocomplete } from "@base-ui/react/autocomplete";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import SearchInput from "components/SearchInput";
import { ComboboxContent, ComboboxEmpty, ComboboxItem, ComboboxList } from "components/ui/combobox";
import { Spinner } from "components/ui/spinner";
import { PlaceSearchResult } from "lib/types";
import { FieldContext } from "lib/fieldContext";
import useDebouncedValue from "hooks/useDebouncedValue";

const PHOTON_TAGS = ["aeroway", "tourism", "leisure", "natural", "amenity", "railway", "highway:bus_stop"];
const PHOTON_API_URL = `https://photon.komoot.io/api/?${PHOTON_TAGS.map((tag) => `osm_tag=${tag}`).join("&")}`;

type PhotonFeature = {
  properties: {
    osm_id: number;
    osm_type: string;
    osm_value?: string;
    name?: string;
    street?: string;
    city?: string;
    state?: string;
    country?: string;
  };
  geometry: { coordinates: [number, number] };
};

type Bounds = { minX: number; minY: number; maxX: number; maxY: number };

type Props = {
  className?: string;
  bounds?: Bounds;
  restrictToBounds?: boolean;
  focus?: boolean;
  onChange: (value: PlaceSearchResult) => void;
};

const formatContext = ({ street, city, state, country }: PhotonFeature["properties"]) =>
  [street, city, state, country].filter(Boolean).join(", ");

const boundsToParams = ({ minX, minY, maxX, maxY }: Bounds, restrictToBounds: boolean) => ({
  ...(restrictToBounds ? { bbox: `${minX},${minY},${maxX},${maxY}` } : {}),
  lat: (minY + maxY) / 2,
  lon: (minX + maxX) / 2,
});

export default function PlaceSearch({ className, bounds, restrictToBounds = true, onChange, focus }: Props) {
  const field = React.useContext(FieldContext);
  const [search, setSearch] = React.useState("");
  const [open, setOpen] = React.useState(false);
  const query = useDebouncedValue(search.trim());

  const { data, isFetching, isPlaceholderData } = useQuery<{ features: PhotonFeature[] }>({
    queryKey: [
      PHOTON_API_URL,
      { q: query, limit: 10, lang: "en", ...(bounds ? boundsToParams(bounds, restrictToBounds) : {}) },
    ],
    enabled: query.length >= 2,
    staleTime: 5 * 60 * 1000,
    placeholderData: keepPreviousData,
  });

  const seen = new Set<string>();
  const results = (data?.features || []).filter((feature) => {
    const { name, street, city, state } = feature.properties;
    const key = [name, street, city, state].join("|");
    if (!name || seen.has(key)) return false;
    seen.add(key);
    return true;
  });

  const selectPlace = (feature: PhotonFeature) => {
    const [lng, lat] = feature.geometry.coordinates;
    onChange({
      name: feature.properties.name || search,
      lat: parseFloat(lat.toFixed(7)),
      lng: parseFloat(lng.toFixed(7)),
      type: feature.properties.osm_value,
      osmType: feature.properties.osm_type,
      osmId: feature.properties.osm_id,
    });
  };

  const isOutdated = isPlaceholderData || search.trim() !== query;

  return (
    <Autocomplete.Root
      items={results}
      filter={null}
      itemToStringValue={(feature) => feature.properties.name || ""}
      value={search}
      onValueChange={setSearch}
      open={open && search.trim().length >= 2 && !!data}
      onOpenChange={setOpen}
      openOnInputClick
      autoHighlight="always"
    >
      <div className="relative">
        <Autocomplete.Input
          {...field}
          autoFocus={focus}
          placeholder="Search for a place..."
          className={className}
          onKeyDown={(e) => {
            if (e.key !== "Enter") return;
            e.preventDefault();
            if (isOutdated) e.preventBaseUIHandler();
          }}
          render={<SearchInput />}
        />
        {isFetching && <Spinner className="absolute right-3 top-2.5" />}
      </div>
      <ComboboxContent className="w-(--anchor-width)">
        {!isOutdated && <ComboboxEmpty>No places found</ComboboxEmpty>}
        <ComboboxList className="max-h-none min-h-0">
          {(feature: PhotonFeature) => (
            <ComboboxItem
              key={`${feature.properties.osm_type}${feature.properties.osm_id}`}
              value={feature}
              onClick={() => selectPlace(feature)}
            >
              <span className="min-w-0">
                <span className="block truncate font-medium">{feature.properties.name}</span>
                <span className="block truncate text-xs text-muted-foreground">
                  {formatContext(feature.properties)}
                </span>
              </span>
            </ComboboxItem>
          )}
        </ComboboxList>
      </ComboboxContent>
    </Autocomplete.Root>
  );
}
