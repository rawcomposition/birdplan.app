import React from "react";
import { Header, Body } from "components/Modal";
import { Button } from "components/ui/button";
import Field from "components/Field";
import { useModal } from "stores/modals";
import { useTrip } from "hooks/useTrip";
import { nanoId } from "lib/helpers";
import { CustomMarker, PlaceSearchResult } from "lib/types";
import MarkerWithIcon from "components/MarkerWithIcon";
import clsx from "clsx";
import toast from "react-hot-toast";
import PlaceSearch from "components/PlaceSearch";
import Icon from "components/Icon";
import { getGooglePlaceUrl } from "lib/helpers";
import { MarkerIconT, markerIcons, suggestMarkerIcon } from "lib/icons";
import useTripMutation from "hooks/useTripMutation";

export default function AddPlace() {
  const [icon, setIcon] = React.useState<MarkerIconT>();
  const [place, setPlace] = React.useState<PlaceSearchResult>();
  const { close } = useModal();
  const { trip } = useTrip();

  const handleSelectPlace = (result: PlaceSearchResult) => {
    setPlace(result);
    const suggested = suggestMarkerIcon(result.type);
    if (suggested) setIcon(suggested);
  };

  const addMarkerMutation = useTripMutation<CustomMarker>({
    url: `/trips/${trip?._id}/markers`,
    method: "POST",
    updateCache: (old, input) => ({
      ...old,
      markers: [...(old.markers || []), input],
    }),
  });

  const handleAddMarker = () => {
    if (!icon) return toast.error("Please choose an icon");
    if (!place) return toast.error("Please choose a place");
    addMarkerMutation.mutate({
      lat: place.lat,
      lng: place.lng,
      name: place.name,
      icon,
      id: nanoId(6),
      placeType: place.type,
      osmType: place.osmType,
      osmId: place.osmId,
    });
    close();
  };

  const googleUrl = place && getGooglePlaceUrl(place.lat, place.lng);

  return (
    <>
      <Header>Add Place</Header>
      <Body>
        <div className="flex gap-2 mb-2">
          <div className="flex flex-col gap-5 w-full">
            {!place && (
              <Field label="Find a place">
                <PlaceSearch
                  onChange={handleSelectPlace}
                  bounds={trip?.bounds}
                  restrictToBounds={!trip?.customArea}
                  focus
                />
                <p className="text-xs text-gray-500 mt-1">
                  Search for an airport, restaurant, hotel, or any other place.
                </p>
              </Field>
            )}
            {place && (
              <>
                <div className="flex gap-4 items-center justify-between text-left py-2 px-3 border bg-blue-100/40 rounded-md border-blue-100">
                  <div className="flex flex-col gap-0.5">
                    <span className="text-sm font-medium">{place.name}</span>
                    <span className="text-xs text-gray-500">
                      <a href={googleUrl} target="_blank" rel="noreferrer">
                        View on Google Maps
                      </a>
                    </span>
                  </div>
                  <button
                    className="flex flex-col text-gray-600 items-center text-sm"
                    onClick={() => setPlace(undefined)}
                  >
                    <Icon name="xMark" />
                    <span className="uppercase text-[9px]">Cancel</span>
                  </button>
                </div>
                <div>
                  <label>Choose icon</label>
                  <div className="flex gap-2 mt-2 flex-wrap">
                    {Object.keys(markerIcons).map((it) => (
                      <button
                        type="button"
                        key={it}
                        onClick={() => setIcon(it as MarkerIconT)}
                        className={clsx(
                          "border-2 p-1",
                          icon === it ? "border-primary rounded-md" : "border-transparent"
                        )}
                      >
                        <MarkerWithIcon icon={it as MarkerIconT} className="scale-125" />
                      </button>
                    ))}
                  </div>
                </div>

                <Button type="button" variant="default" className="mt-2" onClick={handleAddMarker}>
                  Add Place
                </Button>
              </>
            )}
          </div>
        </div>
      </Body>
    </>
  );
}
