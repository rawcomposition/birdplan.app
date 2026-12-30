import React from "react";
import Map, { Source, Layer, GeolocateControl, type MapRef } from "react-map-gl/mapbox";
import type { Map as MapboxMap, Point } from "mapbox-gl";
import { Marker as MarkerT } from "lib/types";
import { Trip, CustomMarker } from "@birdplan/shared";
import { markerIcons } from "lib/icons";
import {
  BOTTOM_SORT_KEY,
  lastSeenColors,
  markerColors,
  markerColorExpression,
  getLatLngFromBounds,
  getPlaceImage,
} from "lib/helpers";
import clsx from "clsx";
import { useModal } from "stores/modals";
import { useTrip } from "hooks/useTrip";
import { LatLng, useTripMapStore } from "stores/tripMap";
import { HotspotFilters, DEFAULT_HOTSPOT_FILTERS } from "stores/hotspotFilterPreferences";

type Props = {
  id?: string;
  bounds: Trip["bounds"];
  initialCenter?: { lat: number; lng: number };
  coveredBottom?: number;
  markers?: MarkerT[];
  customMarkers?: CustomMarker[];
  hotspotLayer?: any;
  hotspotFilters?: HotspotFilters;
  speciesLayer?: GeoJSON.FeatureCollection;
  showSatellite?: boolean;
  onHotspotClick?: (id: string) => void;
  onPickLocation?: (location: LatLng) => void;
  onMoveEnd?: (bounds: Trip["bounds"], zoom: number) => void;
};

const markerImageIds = [
  ...markerColors.map((_, i) => `saved-hotspot-${i}`),
  ...Object.keys(lastSeenColors).map((age) => `saved-hotspot-${age}`),
  "deleted-hotspot",
  ...Object.keys(markerIcons).map((it) => `place-${it}`),
];

const loadMarkerImages = (map: MapboxMap) => {
  markerImageIds.forEach((id) => {
    if (map.hasImage(id)) return;
    map.loadImage(`/markers/${id}.png`, (error, image) => {
      if (error || !image || map.hasImage(id)) return;
      map.addImage(id, image, { pixelRatio: 2 });
      map.triggerRepaint();
    });
  });
};

const syncMarkerImages = (ref: MapRef | null) => {
  const map = ref?.getMap();
  if (!map) return;
  const handleStyleLoad = () => loadMarkerImages(map);
  map.on("style.load", handleStyleLoad);
  return () => {
    map.off("style.load", handleStyleLoad);
  };
};

const clickableLayerIds = ["markers", "hotspots", "species"];
const INITIAL_CENTER_ZOOM = 13;
const EMPTY_LAYER: GeoJSON.FeatureCollection = { type: "FeatureCollection", features: [] };

const HIDDEN_HOTSPOT_COLOR = "#4b5563";
const HIDDEN_HOTSPOT_STROKE = "#1f2937";
const HIDDEN_HOTSPOT_SCALE = 0.8;
const TOP_SORT_KEY = Number.MAX_SAFE_INTEGER;
const lastSeenColorExpression = [
  "match",
  ["get", "age"],
  ...Object.entries(lastSeenColors).flat(),
  lastSeenColors.older,
];
const isHiddenHotspot = ["boolean", ["get", "hidden"], false];

// queryRenderedFeatures ignores symbol-sort-key and, across tiles, circle-sort-key
const getTopFeature = (map: MapboxMap, point: Point) => {
  const layers = clickableLayerIds.filter((id) => map.getLayer(id));
  if (layers.length === 0) return undefined;
  const features = map.queryRenderedFeatures(point, { layers });
  const sortKey = (feature: (typeof features)[number]) => feature.properties?.sortKey ?? 0;
  return features
    .filter((it) => it.layer?.id === features[0].layer?.id)
    .reduce<(typeof features)[number] | undefined>(
      (top, it) => (!top || sortKey(it) > sortKey(top) ? it : top),
      undefined
    );
};

const markerImage = (marker: MarkerT) =>
  marker.deleted ? "deleted-hotspot" : `saved-hotspot-${marker.lastSeenAge ?? marker.shade ?? 0}`;

export default function Mapbox({
  id,
  bounds,
  initialCenter,
  coveredBottom = 0,
  markers,
  customMarkers,
  onHotspotClick,
  hotspotLayer,
  hotspotFilters = DEFAULT_HOTSPOT_FILTERS,
  speciesLayer,
  showSatellite,
  onPickLocation,
  onMoveEnd,
}: Props) {
  const { open, closeAll } = useModal();
  const { selectedMarkerId } = useTrip();
  const hoveredId = useTripMapStore((s) => s.hoveredId);
  const setHoveredId = useTripMapStore((s) => s.setHoveredId);
  const isOpeningModal = React.useRef(false);
  const [container, setContainer] = React.useState<HTMLDivElement | null>(null);

  const handleHotspotClick = (id: string) => {
    isOpeningModal.current = true;
    onHotspotClick?.(id);
    setTimeout(() => {
      isOpeningModal.current = false;
    }, 500);
  };

  const handleMarkerClick = (markerId: string) => {
    isOpeningModal.current = true;
    open("viewMarker", { markerId });
    setTimeout(() => {
      isOpeningModal.current = false;
    }, 500);
  };

  const isMobile = React.useMemo(() => {
    if (typeof window === "undefined") return false;
    return window.innerWidth < 768;
  }, []);

  const visibleHotspotCount = (hotspotLayer?.features || []).filter(
    (f: any) =>
      f.properties.checklists >= hotspotFilters.minChecklists &&
      f.properties.species >= hotspotFilters.minSpecies
  ).length;
  const isSparse = visibleHotspotCount < 50;

  const hsRadius = (scale = 1, offset = 0) => {
    const px = (v: number) => v * scale + offset;
    const stop = (min: number, max: number) => [
      "case",
      isHiddenHotspot,
      px(min * HIDDEN_HOTSPOT_SCALE),
      ["interpolate", ["linear"], ["get", "species"], 0, px(min), 300, px(max)],
    ];
    return [
      "interpolate",
      ["linear"],
      ["zoom"],
      6,
      isSparse ? stop(3.5, 7) : stop(3, 5),
      9,
      stop(4.5, 9),
      12,
      stop(7, isMobile ? 10 : 9),
    ];
  };
  const isSelected = ["==", ["get", "id"], selectedMarkerId ?? ""];
  const isHighlighted = ["any", isSelected, ["==", ["get", "id"], hoveredId ?? ""]];
  const hsFilter = [
    "any",
    isSelected,
    [
      "all",
      [">=", ["get", "checklists"], hotspotFilters.minChecklists],
      [">=", ["get", "species"], hotspotFilters.minSpecies],
    ],
  ];

  const hsLayerStyle = {
    id: "hotspots",
    type: "circle",
    filter: hsFilter,
    layout: {
      "circle-sort-key": ["get", "sortKey"],
    },
    paint: {
      "circle-radius": hsRadius(),
      "circle-stroke-width": ["interpolate", ["linear"], ["zoom"], 6, 0.3, 12, 0.75],
      "circle-stroke-color": ["case", isHiddenHotspot, HIDDEN_HOTSPOT_STROKE, "#555"],
      "circle-color": [
        "case",
        isHiddenHotspot,
        HIDDEN_HOTSPOT_COLOR,
        markerColorExpression,
      ],
    },
  };

  const hsHaloLayerStyle = {
    id: "hotspot-halo",
    type: "circle",
    filter: isHighlighted,
    paint: {
      "circle-radius": hsRadius(1.6, 1),
      "circle-color": "rgba(255,255,255,0.7)",
      "circle-stroke-width": 2,
      "circle-stroke-color": "#fff",
    },
  };

  const hsSelectedLayerStyle = { ...hsLayerStyle, id: "hotspot-selected", filter: isHighlighted };

  const markerLayer: GeoJSON.FeatureCollection = {
    type: "FeatureCollection",
    features: [
      ...(markers || []).map((it) => ({
        ...it,
        type: "hotspot",
        image: markerImage(it),
        sortKey: it.deleted ? BOTTOM_SORT_KEY : it.species || 0,
      })),
      ...(customMarkers || []).map((it) => ({
        ...it,
        type: "place",
        image: getPlaceImage(it.icon),
        sortKey: TOP_SORT_KEY,
      })),
    ].map(({ lat, lng, id, type, image, sortKey }) => ({
      type: "Feature",
      geometry: { type: "Point", coordinates: [lng, lat] },
      properties: { id, type, image, sortKey },
    })),
  };
  const markerLayerStyle = {
    id: "markers",
    type: "symbol",
    layout: {
      "icon-image": ["get", "image"],
      "icon-size": ["interpolate", ["linear"], ["zoom"], 7, 0.7, 12, 0.9],
      "icon-allow-overlap": true,
      "icon-ignore-placement": true,
      "symbol-sort-key": ["get", "sortKey"],
    },
  };
  const markerHaloLayerStyle = {
    id: "marker-halo",
    type: "circle",
    filter: isHighlighted,
    paint: {
      "circle-radius": ["interpolate", ["linear"], ["zoom"], 7, 16, 12, 20],
      "circle-color": "rgba(255,255,255,0.7)",
      "circle-stroke-width": 2,
      "circle-stroke-color": "#fff",
    },
  };
  const markerSelectedLayerStyle = { ...markerLayerStyle, id: "marker-selected", filter: isHighlighted };

  const isPersonal = ["boolean", ["get", "personal"], false];
  const speciesRadius = (offset = 0) => {
    const stop = (personal: number, other: number) => ["case", isPersonal, personal + offset, other + offset];
    return ["interpolate", ["linear"], ["zoom"], 7, stop(3, 5), 12, stop(5, 8)];
  };
  const speciesLayerStyle = {
    id: "species",
    type: "circle",
    paint: {
      "circle-radius": speciesRadius(),
      "circle-stroke-width": showSatellite ? 1.25 : 0.75,
      "circle-stroke-color": showSatellite ? "#fff" : "#555",
      "circle-color": lastSeenColorExpression,
    },
  };
  const speciesHaloLayerStyle = {
    id: "species-halo",
    type: "circle",
    filter: isHighlighted,
    paint: { ...markerHaloLayerStyle.paint, "circle-radius": speciesRadius(5) },
  };
  const speciesSelectedLayerStyle = { ...speciesLayerStyle, id: "species-selected", filter: isHighlighted };

  const { lat, lng } = initialCenter ?? getLatLngFromBounds(bounds);
  if (lat == null || lng == null) return null;

  return (
    <div ref={setContainer} className={clsx("relative w-full h-full", onPickLocation && "mapboxPickMode")}>
      {container && (
        <Map
          ref={syncMarkerImages}
          id={id}
          initialViewState={{
            longitude: lng,
            latitude: lat,
            zoom: initialCenter ? INITIAL_CENTER_ZOOM : undefined,
            fitBoundsOptions: {
              padding: { top: 0, left: 0, right: 0, bottom: container.clientHeight * coveredBottom },
            },
          }}
          style={{ width: "100%", height: "100%" }}
          mapStyle={
            showSatellite ? "mapbox://styles/mapbox/satellite-streets-v11" : "mapbox://styles/mapbox/outdoors-v11"
          }
          mapboxAccessToken={import.meta.env.VITE_MAPBOX_KEY}
          interactiveLayerIds={clickableLayerIds}
          dragRotate={false}
          touchPitch={false}
          onLoad={(e) => {
            e.target.touchZoomRotate.disableRotation();
            e.target.on("mousemove", (ev) => {
              const map = ev.target;
              if (map.isMoving()) return;
              const isPicking = !!useTripMapStore.getState().pickMode;
              const feature = isPicking ? undefined : getTopFeature(map, ev.point);
              map.getCanvas().style.cursor = feature ? "pointer" : "";
              setHoveredId(feature?.properties?.id);
            });
            e.target.on("mouseout", () => setHoveredId(undefined));
            const resizeObserver = new ResizeObserver(() => e.target.resize());
            resizeObserver.observe(e.target.getContainer());
            e.target.on("remove", () => resizeObserver.disconnect());
            const b = e.target.getBounds();
            onMoveEnd?.({ minX: b.getWest(), minY: b.getSouth(), maxX: b.getEast(), maxY: b.getNorth() }, e.target.getZoom());
          }}
          onMoveEnd={(e) => {
            const b = e.target.getBounds();
            onMoveEnd?.({ minX: b.getWest(), minY: b.getSouth(), maxX: b.getEast(), maxY: b.getNorth() }, e.viewState.zoom);
          }}
          onClick={(e) => {
            if (onPickLocation) {
              const lat = Math.round(e.lngLat.lat * 1000000) / 1000000;
              const lng = Math.round(e.lngLat.lng * 1000000) / 1000000;
              onPickLocation({ lat, lng });
              return;
            }
            const feature = getTopFeature(e.target, e.point);
            if (feature?.properties?.type === "place") {
              handleMarkerClick(feature.properties.id);
            } else if (feature) {
              handleHotspotClick(feature.properties?.id);
            } else if (!isOpeningModal.current) {
              closeAll();
            }
          }}
          // @ts-expect-error react-map-gl bounds prop typing mismatch
          bounds={
            initialCenter
              ? undefined
              : [
                  [bounds.minX, bounds.minY],
                  [bounds.maxX, bounds.maxY],
                ]
          }
        >
          <GeolocateControl
            positionOptions={{ enableHighAccuracy: true }}
            trackUserLocation={true}
            position="bottom-right"
            style={{
              borderRadius: "var(--radius)",
              boxShadow: "0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)",
              border: "1px solid var(--input)",
              padding: 0,
              marginRight: "1rem",
              marginBottom: "0.25rem",
            }}
          />
          <Source id="hotspot-layer" type="geojson" data={hotspotLayer || EMPTY_LAYER}>
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...hsLayerStyle} />
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...hsHaloLayerStyle} />
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...hsSelectedLayerStyle} />
          </Source>
          <Source id="species-layer" type="geojson" data={speciesLayer || EMPTY_LAYER}>
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...speciesLayerStyle} />
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...speciesHaloLayerStyle} />
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...speciesSelectedLayerStyle} />
          </Source>
          <Source id="marker-layer" type="geojson" data={markerLayer}>
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...markerLayerStyle} />
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...markerHaloLayerStyle} />
            {/* @ts-expect-error react-map-gl Layer style spread typing mismatch */}
            <Layer {...markerSelectedLayerStyle} />
          </Source>
        </Map>
      )}
      <div className="absolute bottom-0 left-16 right-16 h-4 sm:hidden">
        {/* Prevents map from panning when close PWA on iOS with no home button */}
      </div>
    </div>
  );
}
