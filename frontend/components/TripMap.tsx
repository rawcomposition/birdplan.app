import React from "react";
import { useMatch } from "react-router-dom";
import toast from "react-hot-toast";
import MapBox from "components/Mapbox";
import MapButton from "components/MapButton";
import MapOverlay from "components/MapOverlay";
import Icon from "components/Icon";
import { Button } from "components/ui/button";
import { useModal } from "stores/modals";
import { useTrip } from "hooks/useTrip";
import useRegionHotspots from "hooks/useRegionHotspots";
import useSyncHotspots from "hooks/useSyncHotspots";
import useFetchSpeciesObs from "hooks/useFetchSpeciesObs";
import useDownloadTargets from "hooks/useDownloadTargets";
import { TRIP_MAP_ID } from "hooks/useTripMap";
import { DEFAULT_HOTSPOT_FILTERS, matchesHotspotFilters } from "stores/hotspotFilterPreferences";
import { getMarkerColorIndex, buildHotspotsLayer } from "lib/helpers";
import { Star, Utensils, MapPin, PanelLeftClose, PanelLeftOpen } from "lucide-react";

export default function TripMap() {
  const { open } = useModal();
  const {
    trip,
    canEdit,
    selectedMarkerId,
    isPanelOpen,
    setPanelOpen,
    showAllHotspots,
    showSatellite,
    setShowSatellite,
    hotspotFilters,
  } = useTrip();
  const [isAddingMarker, setIsAddingMarker] = React.useState(false);
  const speciesCode = useMatch("/:tripId/targets/:speciesCode")?.params.speciesCode;
  const isItinerary = !!useMatch("/:tripId/itinerary");
  const isPlaces = !!useMatch("/:tripId");
  const mapFilters = isPlaces ? hotspotFilters : DEFAULT_HOTSPOT_FILTERS;
  const isShowingAll = showAllHotspots && !isItinerary;

  const savedHotspots = trip?.hotspots || [];
  const customMarkers = trip?.markers || [];
  const { data: regionHotspots } = useRegionHotspots(trip?.region, {
    area: trip?.customArea,
  });
  useSyncHotspots();

  const { obs, obsLayer } = useFetchSpeciesObs({
    region: trip?.region,
    customArea: trip?.customArea,
    code: speciesCode,
  });
  const { data: targets } = useDownloadTargets({
    region: trip?.region,
    customArea: trip?.customArea,
    startMonth: trip?.startMonth,
    endMonth: trip?.endMonth,
    enabled: !!trip && !!speciesCode,
  });
  const species = speciesCode
    ? {
        code: speciesCode,
        name: targets?.items?.find((it) => it.code === speciesCode)?.name || speciesCode,
      }
    : undefined;

  const hotspotLayer = React.useMemo(
    () =>
      buildHotspotsLayer(
        (isShowingAll ? regionHotspots : regionHotspots?.filter((it) => it.id === selectedMarkerId)) || [],
        trip?.hotspots || [],
      ),
    [regionHotspots, trip?.hotspots, isShowingAll, selectedMarkerId],
  );

  const savedHotspotMarkers = savedHotspots
    .filter((it) => it.id === selectedMarkerId || matchesHotspotFilters(it, mapFilters))
    .map((it) => ({
      lat: it.lat,
      lng: it.lng,
      shade: getMarkerColorIndex(it.species || 0),
      id: it.id,
      deleted: !!it.deletedAt,
    }));

  const handleHotspotClick = (id: string) => {
    const observation = species ? obs.find((it) => it.id === id) : undefined;
    if (observation?.isPersonal) {
      return open("personalLocation", {
        hotspot: observation,
        speciesCode: species?.code,
      });
    }
    const hotspot =
      savedHotspots.find((it) => it.id === id) || regionHotspots?.find((it) => it.id === id) || observation;
    if (!hotspot) return toast.error("Hotspot not found");
    open("hotspot", { hotspot, species });
  };

  return (
    <div className="relative grow print:hidden">
      <div className="absolute top-4 right-4 sm:left-4 sm:right-auto flex flex-col gap-3 z-10">
        <MapButton
          onClick={() => setPanelOpen((prev) => !prev)}
          tooltip={isPanelOpen ? "Hide panel" : "Show panel"}
          className="hidden! md:flex!"
        >
          {isPanelOpen ? <PanelLeftClose className="size-5" /> : <PanelLeftOpen className="size-5" />}
        </MapButton>
        <MapButton onClick={() => setShowSatellite((prev) => !prev)} tooltip="Satellite view" active={showSatellite}>
          <Icon name="layers" />
        </MapButton>
        {canEdit && (
          <MapButton
            onClick={() => setIsAddingMarker((prev) => !prev)}
            tooltip={isAddingMarker ? "Cancel add marker" : "Add location"}
            active={isAddingMarker}
            childItems={[
              {
                label: "eBird Hotspot",
                onClick: () => open("addHotspot"),
                icon: <Star />,
              },
              {
                label: "Place",
                onClick: () => open("addPlace"),
                icon: <Utensils />,
              },
              {
                label: "Custom",
                onClick: () => setIsAddingMarker((prev) => !prev),
                icon: <MapPin />,
              },
            ]}
          >
            <Icon name="markerPlus" />
          </MapButton>
        )}
      </div>
      {trip?.bounds && (
        <MapBox
          key={trip._id}
          id={TRIP_MAP_ID}
          onHotspotClick={handleHotspotClick}
          markers={savedHotspotMarkers}
          customMarkers={customMarkers}
          hotspotLayer={species ? undefined : hotspotLayer}
          obsLayer={species ? obsLayer : undefined}
          hotspotFilters={mapFilters}
          bounds={trip.bounds}
          addingMarker={isAddingMarker}
          onDisableAddingMarker={() => setIsAddingMarker(false)}
          showSatellite={showSatellite}
        />
      )}
      {isAddingMarker && (
        <MapOverlay onClose={() => setIsAddingMarker(false)} title="Click to add marker">
          or{" "}
          <Button
            className="underline"
            variant="link"
            size="sm"
            onClick={() => {
              setIsAddingMarker(false);
              open("addMarker");
            }}
          >
            enter coordinates
          </Button>
        </MapOverlay>
      )}
    </div>
  );
}
