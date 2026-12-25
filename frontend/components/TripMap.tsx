import React from "react";
import { useMatch } from "react-router-dom";
import toast from "react-hot-toast";
import MapBox from "components/Mapbox";
import MapButton from "components/MapButton";
import MapControls from "components/MapControls";
import MapOverlay from "components/MapOverlay";
import HotspotMapLegend from "components/HotspotMapLegend";
import SpeciesMapLegend from "components/SpeciesMapLegend";
import { Button } from "components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "components/ui/dropdown-menu";
import { useModal } from "stores/modals";
import { useTrip } from "hooks/useTrip";
import useRegionHotspots from "hooks/useRegionHotspots";
import useSyncHotspots from "hooks/useSyncHotspots";
import useSpeciesHotspots from "hooks/useSpeciesHotspots";
import useRecommendedHotspots from "hooks/useRecommendedHotspots";
import useDownloadTargets from "hooks/useDownloadTargets";
import { TRIP_MAP_ID } from "hooks/useTripMap";
import useMediaQuery from "hooks/useMediaQuery";
import { DESKTOP_PANEL_QUERY, PANEL_SNAP, useTripMapStore } from "stores/tripMap";
import { DEFAULT_HOTSPOT_FILTERS, matchesHotspotFilters } from "stores/hotspotFilterPreferences";
import { getLastSeenAge, getMarkerColorIndex, buildHotspotsLayer, buildSpeciesLayer } from "lib/helpers";
import { Layers, MapPin, MapPinPlus, PanelLeftClose, PanelLeftOpen, Star, Utensils } from "lucide-react";

export default function TripMap() {
  const { open } = useModal();
  const {
    trip,
    canEdit,
    selectedMarkerId,
    isPanelOpen,
    setPanelOpen,
    placesView,
    showSatellite,
    setShowSatellite,
    hotspotFilters,
  } = useTrip();
  const [isAddingMarker, setIsAddingMarker] = React.useState(false);
  const isDesktop = useMediaQuery(DESKTOP_PANEL_QUERY);
  const panelSnapPoint = useTripMapStore((s) => s.panelSnapPoint);
  const drawerHeight = typeof panelSnapPoint === "number" ? `${panelSnapPoint * 100}%` : panelSnapPoint;
  const speciesCode = useMatch("/:tripId/targets/:speciesCode")?.params.speciesCode;
  const isItinerary = !!useMatch("/:tripId/itinerary");
  const isPlaces = !!useMatch("/:tripId");
  const isRecommended = placesView === "recommended" && isPlaces;
  const mapFilters = isPlaces && !isRecommended ? hotspotFilters : DEFAULT_HOTSPOT_FILTERS;
  const isShowingAll = placesView !== "saved" && !isItinerary && !isRecommended;

  const savedHotspots = trip?.hotspots || [];
  const customMarkers = trip?.markers || [];
  const { data: regionHotspots } = useRegionHotspots(trip?.region, {
    area: trip?.customArea,
  });
  useSyncHotspots();

  const {
    hotspots: speciesHotspots,
    lastSeenByLocId,
    personalObs,
    regionCode,
    isLoading,
    isError,
  } = useSpeciesHotspots(speciesCode);
  const recommended = useRecommendedHotspots({ enabled: isRecommended });
  const recommendedHotspots = recommended.hotspots;
  const isRecommendedReady = isRecommended && !recommended.isLoading && !recommended.isError;
  const listedIds =
    speciesCode && !isLoading && !isError
      ? new Set(speciesHotspots.map((it) => it.id))
      : isRecommendedReady
        ? new Set(recommendedHotspots.map((it) => it.hotspot.id))
        : undefined;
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

  const hotspotLayer = React.useMemo(() => {
    const recommendedIds = new Set(isRecommended ? recommendedHotspots.map((it) => it.hotspot.id) : []);
    return buildHotspotsLayer(
      (isShowingAll
        ? regionHotspots
        : regionHotspots?.filter((it) => it.id === selectedMarkerId || recommendedIds.has(it.id))) || [],
      trip?.hotspots || [],
    );
  }, [regionHotspots, trip?.hotspots, isShowingAll, selectedMarkerId, isRecommended, recommendedHotspots]);

  const savedHotspotMarkers = savedHotspots
    .filter(
      (it) =>
        it.id === selectedMarkerId || (listedIds ? listedIds.has(it.id) : matchesHotspotFilters(it, mapFilters)),
    )
    .map((it) => ({
      lat: it.lat,
      lng: it.lng,
      shade: getMarkerColorIndex(it.species || 0),
      species: it.species,
      lastSeenAge: species && getLastSeenAge(lastSeenByLocId[it.id], regionCode),
      id: it.id,
      deleted: !!it.deletedAt,
    }));

  const handleHotspotClick = (id: string) => {
    const personalLocation = personalObs.find((it) => it.id === id);
    if (personalLocation) {
      return open("personalLocation", {
        hotspot: personalLocation,
        speciesCode: species?.code,
      });
    }
    const hotspot =
      savedHotspots.find((it) => it.id === id) ||
      regionHotspots?.find((it) => it.id === id) ||
      speciesHotspots.find((it) => it.id === id);
    if (!hotspot) return toast.error("Hotspot not found");
    open("hotspot", { hotspot, species });
  };

  return (
    <div
      className="relative grow print:hidden"
      style={{ "--map-bottom-inset": isDesktop ? undefined : drawerHeight } as React.CSSProperties}
    >
      <MapControls className="top-3 right-3 sm:right-auto sm:left-3">
        <MapButton
          onClick={() => setPanelOpen((prev) => !prev)}
          label={isPanelOpen ? "Hide panel" : "Show panel"}
          className="hidden md:flex"
        >
          {isPanelOpen ? <PanelLeftClose /> : <PanelLeftOpen />}
        </MapButton>
        <MapButton
          onClick={() => setShowSatellite((prev) => !prev)}
          label="Satellite view"
          active={showSatellite}
          aria-pressed={showSatellite}
        >
          <Layers />
        </MapButton>
        {canEdit &&
          (isAddingMarker ? (
            <MapButton onClick={() => setIsAddingMarker(false)} label="Cancel add marker" active>
              <MapPinPlus />
            </MapButton>
          ) : (
            <DropdownMenu>
              <DropdownMenuTrigger render={<MapButton label="Add location" />}>
                <MapPinPlus />
              </DropdownMenuTrigger>
              <DropdownMenuContent side="right" sideOffset={8} className="w-auto">
                <DropdownMenuItem onClick={() => open("addHotspot")}>
                  <Star />
                  eBird Hotspot
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => open("addPlace")}>
                  <Utensils />
                  Place
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => setIsAddingMarker(true)}>
                  <MapPin />
                  Custom
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          ))}
      </MapControls>
      {trip?.bounds && (
        <MapBox
          key={trip._id}
          id={TRIP_MAP_ID}
          onHotspotClick={handleHotspotClick}
          markers={savedHotspotMarkers}
          customMarkers={customMarkers}
          hotspotLayer={species ? undefined : hotspotLayer}
          speciesLayer={species ? buildSpeciesLayer(speciesHotspots, personalObs, regionCode) : undefined}
          hotspotFilters={mapFilters}
          bounds={trip.bounds}
          coveredBottom={!isDesktop && panelSnapPoint === PANEL_SNAP.half ? PANEL_SNAP.half : 0}
          addingMarker={isAddingMarker}
          onDisableAddingMarker={() => setIsAddingMarker(false)}
          showSatellite={showSatellite}
        />
      )}
      {species ? <SpeciesMapLegend showPersonal={personalObs.length > 0} /> : <HotspotMapLegend />}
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
