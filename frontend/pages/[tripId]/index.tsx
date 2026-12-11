import React from "react";
import MapBox from "components/Mapbox";
import { useModal } from "stores/modals";
import useRegionHotspots from "hooks/useRegionHotspots";
import useSyncHotspots from "hooks/useSyncHotspots";
import { getMarkerColorIndex, buildHotspotsLayer } from "lib/helpers";
import toast from "react-hot-toast";
import { useTrip } from "hooks/useTrip";
import MapButton from "components/MapButton";
import MapOverlay from "components/MapOverlay";
import Icon from "components/Icon";
import HotspotFilterMenu from "components/HotspotFilterMenu";
import { Star, Utensils, MapPin } from "lucide-react";
import { Button } from "components/ui/button";
import { useSearchParams } from "react-router-dom";

export default function Trip() {
  const { open } = useModal();
  const {
    trip,
    canEdit,
    selectedMarkerId,
    setSelectedSpecies,
    showAllHotspots,
    setShowAllHotspots,
    showSatellite,
    setShowSatellite,
    hotspotFilters,
    setHotspotFilters,
  } = useTrip();
  const [isAddingMarker, setIsAddingMarker] = React.useState(false);
  const [searchParams, setSearchParams] = useSearchParams();
  const linkedHotspotId = searchParams.get("hotspot");
  const linkedMarkerId = searchParams.get("marker");

  const savedHotspots = trip?.hotspots || [];
  const { data, isLoading } = useRegionHotspots(trip?.region, { area: trip?.customArea });
  const hotspots = data || [];
  useSyncHotspots();
  const hotspotLayer = React.useMemo(
    () =>
      buildHotspotsLayer(
        (showAllHotspots ? data : data?.filter((it) => it.id === selectedMarkerId)) || [],
        trip?.hotspots || []
      ),
    [data, trip?.hotspots, showAllHotspots, selectedMarkerId]
  );

  const savedHotspotMarkers = savedHotspots.map((it) => ({
    lat: it.lat,
    lng: it.lng,
    shade: getMarkerColorIndex(it.species || 0),
    id: it.id,
    deleted: !!it.deletedAt,
  }));

  const markers = [...savedHotspotMarkers];
  const customMarkers = trip?.markers || [];

  const linkedHotspot = linkedHotspotId
    ? savedHotspots.find((it) => it.id === linkedHotspotId) || hotspots.find((it) => it.id === linkedHotspotId)
    : undefined;
  const linkedMarker = linkedMarkerId ? customMarkers.find((it) => it.id === linkedMarkerId) : undefined;
  const isResolvingLink = !!linkedHotspotId && !linkedHotspot && isLoading;

  React.useEffect(() => {
    if (linkedHotspot) open("hotspot", { hotspot: linkedHotspot });
    else if (linkedMarker) open("viewMarker", { markerId: linkedMarker.id });
    else return;
    setSearchParams({}, { replace: true });
  }, [linkedHotspot, linkedMarker, open, setSearchParams]);

  const hotspotClick = (id: string) => {
    setSelectedSpecies(undefined);
    const hotspot = hotspots.find((it) => it.id === id) || savedHotspots.find((it) => it.id === id);
    if (!hotspot) return toast.error("Hotspot not found");
    open("hotspot", { hotspot });
  };

  return (
    <>
      {trip && <title>{`${trip.name} | BirdPlan.app`}</title>}
      <div className="absolute top-4 right-4 sm:left-4 sm:right-auto flex flex-col gap-3 z-10">
        <HotspotFilterMenu
          showAllHotspots={showAllHotspots}
          setShowAllHotspots={setShowAllHotspots}
          hotspotFilters={hotspotFilters}
          setHotspotFilters={setHotspotFilters}
        />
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
      <div className="h-full grow flex sm:relative flex-col w-full">
        <div className="w-full grow relative">
          {trip?.bounds && !isResolvingLink && (
            <MapBox
              key={trip._id}
              onHotspotClick={hotspotClick}
              markers={markers}
              customMarkers={customMarkers}
              hotspotLayer={hotspotLayer}
              hotspotFilters={hotspotFilters}
              bounds={trip.bounds}
              initialCenter={linkedHotspot || linkedMarker}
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
      </div>
    </>
  );
}
