import React from "react";
import { useMatch } from "react-router-dom";
import toast from "react-hot-toast";
import MapBox from "components/Mapbox";
import MapButton from "components/MapButton";
import MapControls from "components/MapControls";
import MapNotice from "components/MapNotice";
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
import useTripMutation from "hooks/useTripMutation";
import useTripMap, { TRIP_MAP_ID } from "hooks/useTripMap";
import useMediaQuery from "hooks/useMediaQuery";
import { DESKTOP_PANEL_QUERY, LatLng, PANEL_SNAP, useTripMapStore } from "stores/tripMap";
import { DEFAULT_HOTSPOT_FILTERS, matchesHotspotFilters } from "stores/hotspotFilterPreferences";
import { getLastSeenAge, getMarkerColorIndex, buildHotspotsLayer, buildSpeciesLayer } from "lib/helpers";
import { Layers, MapPin, MapPinPlus, PanelLeftClose, PanelLeftOpen, Star, Utensils } from "lucide-react";

export default function TripMap() {
  const { open, modalId } = useModal();
  const { reveal, keepInPlace } = useTripMap();
  const {
    trip,
    canEdit,
    selectedMarkerId,
    isPanelOpen,
    setPanelOpen,
    placesView,
    setPlacesView,
    showSatellite,
    setShowSatellite,
    hotspotFilters,
  } = useTrip();
  const pickMode = useTripMapStore((s) => s.pickMode);
  const setPickMode = useTripMapStore((s) => s.setPickMode);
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
  const isAddingMarker = pickMode?.type === "add";
  const move = pickMode?.type === "move" ? pickMode : undefined;
  const movingMarker = move && trip?.markers?.find((it) => it.id === move.markerId);
  const movedPosition = move?.position;
  const isMoveInterrupted = !!move && (!movingMarker || !!modalId);
  const customMarkers = (trip?.markers || []).map((it) =>
    it.id === movingMarker?.id ? { ...it, ...movedPosition } : it,
  );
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

  const isSelectedDrawn = [...savedHotspots, ...speciesHotspots].some((it) => it.id === selectedMarkerId);
  const unlistedSelection = isSelectedDrawn
    ? []
    : (regionHotspots || [])
        .filter((it) => it.id === selectedMarkerId)
        .map((it) => ({ ...it, saved: false, lastSeenDate: lastSeenByLocId[it.id] }));

  React.useEffect(() => {
    if (isMoveInterrupted) setPickMode(undefined);
  }, [isMoveInterrupted, setPickMode]);

  React.useEffect(() => () => setPickMode(undefined), [setPickMode]);

  const finishMove = ({ id, lat, lng }: LatLng & { id: string }) => {
    setPickMode(undefined);
    open("viewMarker", { markerId: id });
    reveal({ lat, lng });
  };

  const moveMarkerMutation = useTripMutation<LatLng & { id: string }>({
    url: ({ id }) => `/trips/${trip?._id}/markers/${id}`,
    method: "PATCH",
    updateCache: (old, { id, lat, lng }) => ({
      ...old,
      markers: old.markers.map((it) => (it.id === id ? { ...it, lat, lng } : it)),
    }),
    onCacheUpdate: finishMove,
  });

  const handlePickLocation = (position: LatLng) => {
    if (movingMarker) return setPickMode({ type: "move", markerId: movingMarker.id, position });
    open("addMarker", position);
    setPickMode(undefined);
  };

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
          onClick={() => keepInPlace(() => setPanelOpen((prev) => !prev))}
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
            <MapButton onClick={() => setPickMode(undefined)} label="Cancel add marker" active>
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
                <DropdownMenuItem onClick={() => setPickMode({ type: "add" })}>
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
          speciesLayer={
            species
              ? buildSpeciesLayer([...speciesHotspots, ...unlistedSelection], personalObs, regionCode)
              : undefined
          }
          hotspotFilters={mapFilters}
          bounds={trip.bounds}
          coveredBottom={!isDesktop && panelSnapPoint === PANEL_SNAP.half ? PANEL_SNAP.half : 0}
          onPickLocation={isAddingMarker || movingMarker ? handlePickLocation : undefined}
          showSatellite={showSatellite}
        />
      )}
      {species ? <SpeciesMapLegend showPersonal={personalObs.length > 0} /> : <HotspotMapLegend />}
      {trip && isRecommendedReady && !isAddingMarker && !movingMarker && (
        <MapNotice onDismiss={() => setPlacesView("all")} dismissLabel="Show all hotspots">
          <span className="hidden lg:inline">Showing </span>
          <strong className="text-foreground">{recommendedHotspots.length}</strong> recommended{" "}
          {recommendedHotspots.length === 1 ? "hotspot" : "hotspots"}
        </MapNotice>
      )}
      {isAddingMarker && (
        <MapOverlay onClose={() => setPickMode(undefined)} title="Click to add marker">
          or{" "}
          <Button
            className="underline"
            variant="link"
            size="sm"
            onClick={() => {
              setPickMode(undefined);
              open("addMarker");
            }}
          >
            enter coordinates
          </Button>
        </MapOverlay>
      )}
      {movingMarker && (
        <MapOverlay onClose={() => finishMove(movingMarker)} title={`Move "${movingMarker.name}"`}>
          {movedPosition ? "Click the map again to adjust" : "Click the map at the new location"}
          <div className="mt-3 flex gap-2">
            <Button
              size="sm"
              disabled={!movedPosition}
              onClick={() => movedPosition && moveMarkerMutation.mutate({ id: movingMarker.id, ...movedPosition })}
            >
              Save
            </Button>
            <Button variant="secondary" size="sm" onClick={() => finishMove(movingMarker)}>
              Cancel
            </Button>
          </div>
        </MapOverlay>
      )}
    </div>
  );
}
