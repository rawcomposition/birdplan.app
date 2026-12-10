import React from "react";
import Map, { Layer, Source } from "react-map-gl/mapbox";
import type { Map as MapboxMap } from "mapbox-gl";
import {
  TerraDraw,
  TerraDrawModeUndoRedo,
  TerraDrawPolygonMode,
  TerraDrawSelectMode,
  TerraDrawUndoRedoKeyboardShortcuts,
  ValidateNotSelfIntersecting,
} from "terra-draw";
import { RotateCcw, Undo2 } from "lucide-react";
import { eBirdHotspot, LngLat } from "@birdplan/shared";
import { Button } from "components/ui/button";
import useMediaQuery from "hooks/useMediaQuery";
import { CUSTOM_AREA_COLOR, toAreaPolygon } from "lib/customArea";
import { closeRing, getPointsBounds, getPolygonBounds } from "lib/geo";
import { buildHotspotsLayer, markerColorExpression } from "lib/helpers";
import { TerraDrawMapboxGLAdapter } from "terra-draw-mapbox-gl-adapter";

type Props = {
  hotspots: eBirdHotspot[];
  initialArea: LngLat[] | null;
  area: LngLat[] | null;
  onAreaChange: (area: LngLat[] | null) => void;
  ref?: React.Ref<CustomAreaMapHandle>;
};

export type CustomAreaMapHandle = {
  cancelDrawing: () => boolean;
};

type DrawState = {
  isEditing: boolean;
  pointCount: number;
  canUndo: boolean;
};

const COMMIT_DELAY_MS = 150;
const FIT_PADDING = { top: 96, bottom: 40, left: 40, right: 40 };
const FIT_PADDING_AROUND_AREA = { top: 140, bottom: 90, left: 90, right: 90 };
const WHITE = "#ffffff";
const OUTSIDE_HOTSPOT_OPACITY = 0.45;
const DRAW_LAYER_PREFIX = "td";

const hotspotRadius = ["interpolate", ["linear"], ["zoom"], 4, 2, 7, 3.5, 10, 6, 13, 8];

const getDrawnPolygon = (draw: TerraDraw) => draw.getSnapshot().find((it) => it.geometry.type === "Polygon");

const getDrawnRing = (draw: TerraDraw): LngLat[] => {
  const polygon = getDrawnPolygon(draw);
  if (!polygon || polygon.geometry.type !== "Polygon") return [];
  return polygon.geometry.coordinates[0].slice(0, -1).map(([lng, lat]) => [lng, lat]);
};

const getPointCount = (draw: TerraDraw) => {
  const committed = getDrawnPolygon(draw)?.properties.committedCoordinateCount;
  return typeof committed === "number" ? committed : getDrawnRing(draw).length;
};

const createDraw = (map: MapboxMap, isTouch: boolean) => {
  const pointWidth = isTouch ? 9 : 6;
  const point = {
    color: CUSTOM_AREA_COLOR,
    outlineColor: WHITE,
    outlineWidth: 2,
  } as const;

  return new TerraDraw({
    adapter: new TerraDrawMapboxGLAdapter({ map, prefixId: DRAW_LAYER_PREFIX }),
    modes: [
      new TerraDrawPolygonMode({
        editable: true,
        showCoordinatePoints: true,
        pointerDistance: isTouch ? 44 : 30,
        validation: (feature, { updateType }) =>
          updateType === "finish" || updateType === "commit" ? ValidateNotSelfIntersecting(feature) : { valid: true },
        styles: {
          fillColor: CUSTOM_AREA_COLOR,
          fillOpacity: 0.15,
          outlineColor: CUSTOM_AREA_COLOR,
          outlineWidth: 2.5,
          closingPointColor: point.color,
          closingPointWidth: pointWidth,
          closingPointOutlineColor: point.outlineColor,
          closingPointOutlineWidth: point.outlineWidth,
          coordinatePointColor: point.color,
          coordinatePointWidth: pointWidth,
          coordinatePointOutlineColor: point.outlineColor,
          coordinatePointOutlineWidth: point.outlineWidth,
          editedPointColor: point.color,
          editedPointWidth: pointWidth + 1,
          editedPointOutlineColor: point.outlineColor,
          editedPointOutlineWidth: point.outlineWidth,
        },
      }),
      new TerraDrawSelectMode({
        allowManualDeselection: false,
        pointerDistance: isTouch ? 44 : 30,
        keyEvents: { deselect: null, delete: null, rotate: null, scale: null },
        flags: {
          polygon: {
            feature: {
              draggable: false,
              selfIntersectable: false,
              coordinates: { draggable: true, deletable: true, midpoints: { draggable: true } },
            },
          },
        },
        styles: {
          selectedPolygonColor: CUSTOM_AREA_COLOR,
          selectedPolygonFillOpacity: 0.15,
          selectedPolygonOutlineColor: CUSTOM_AREA_COLOR,
          selectedPolygonOutlineWidth: 2.5,
          selectionPointColor: point.color,
          selectionPointWidth: pointWidth,
          selectionPointOutlineColor: point.outlineColor,
          selectionPointOutlineWidth: point.outlineWidth,
          midPointColor: WHITE,
          midPointWidth: pointWidth - 2,
          midPointOutlineColor: CUSTOM_AREA_COLOR,
          midPointOutlineWidth: 2,
        },
      }),
    ],
    undoRedo: {
      modeLevel: new TerraDrawModeUndoRedo(),
      keyboardShortcuts: new TerraDrawUndoRedoKeyboardShortcuts(),
    },
  });
};

const getInstruction = ({ isEditing, pointCount }: DrawState, isTouch: boolean) => {
  if (isEditing)
    return isTouch
      ? "Drag the points to reshape your area"
      : "Drag points to reshape · right-click a point to remove it";
  if (pointCount === 0) return `${isTouch ? "Tap" : "Click"} the map to start outlining your area`;
  if (pointCount < 3) return "Keep adding points around your area";
  return isTouch ? "Tap the first point to finish" : "Click the first point or double-click to finish";
};

export default function CustomAreaMap({ hotspots, initialArea, area, onAreaChange, ref }: Props) {
  const isTouch = useMediaQuery("(pointer: coarse)");
  const drawRef = React.useRef<TerraDraw | null>(null);
  const commitTimer = React.useRef<number | undefined>(undefined);
  const [isReady, setIsReady] = React.useState(false);
  const [drawState, setDrawState] = React.useState<DrawState>({
    isEditing: !!initialArea,
    pointCount: initialArea?.length ?? 0,
    canUndo: false,
  });
  const [initialBounds] = React.useState(() =>
    initialArea ? getPolygonBounds(initialArea) : getPointsBounds(hotspots),
  );
  const hotspotLayer = React.useMemo(() => buildHotspotsLayer(hotspots, []), [hotspots]);

  React.useEffect(
    () => () => {
      window.clearTimeout(commitTimer.current);
      drawRef.current?.stop();
      drawRef.current = null;
    },
    [],
  );

  const handleLoad = (map: MapboxMap) => {
    map.dragRotate.disable();
    map.touchZoomRotate.disableRotation();

    const draw = createDraw(map, isTouch);
    draw.start();
    drawRef.current = draw;

    const commit = () => {
      window.clearTimeout(commitTimer.current);
      const ring = getDrawnRing(draw);
      onAreaChange(draw.getMode() === "select" && ring.length >= 3 ? ring : null);
    };

    const editPolygon = (id: string | number) => {
      draw.setMode("select");
      draw.selectFeature(id);
    };

    draw.on("change", () => {
      setDrawState({
        isEditing: draw.getMode() === "select",
        pointCount: getPointCount(draw),
        canUndo: draw.canUndo(),
      });
      window.clearTimeout(commitTimer.current);
      commitTimer.current = window.setTimeout(commit, COMMIT_DELAY_MS);
    });

    draw.on("finish", (id, context) => {
      if (context.action === "draw") editPolygon(id);
      commit();
    });

    const [added] = initialArea
      ? draw.addFeatures([
          {
            type: "Feature",
            geometry: { type: "Polygon", coordinates: [closeRing(initialArea)] },
            properties: { mode: "polygon" },
          },
        ])
      : [];
    if (added?.valid && added.id !== undefined) editPolygon(added.id);
    else draw.setMode("polygon");

    setIsReady(true);
  };

  const handleUndo = () => drawRef.current?.undo();

  const handleStartOver = () => {
    const draw = drawRef.current;
    if (!draw) return;
    window.clearTimeout(commitTimer.current);
    draw.clear();
    draw.setMode("polygon");
    setDrawState({ isEditing: false, pointCount: 0, canUndo: false });
    onAreaChange(null);
  };

  React.useImperativeHandle(ref, () => ({
    cancelDrawing: () => {
      if (drawState.isEditing || drawState.pointCount === 0) return false;
      handleStartOver();
      return true;
    },
  }));

  if (!initialBounds) return null;

  const showUndo = !drawState.isEditing && drawState.canUndo;
  const showStartOver = drawState.pointCount > 0;

  return (
    <div className="relative h-full w-full">
      <Map
        initialViewState={{
          bounds: [
            [initialBounds.minX, initialBounds.minY],
            [initialBounds.maxX, initialBounds.maxY],
          ],
          fitBoundsOptions: { padding: initialArea ? FIT_PADDING_AROUND_AREA : FIT_PADDING, maxZoom: 12 },
        }}
        style={{ width: "100%", height: "100%" }}
        mapStyle="mapbox://styles/mapbox/outdoors-v11"
        mapboxAccessToken={import.meta.env.VITE_MAPBOX_KEY}
        doubleClickZoom={false}
        renderWorldCopies={false}
        pitchWithRotate={false}
        onLoad={(e) => handleLoad(e.target)}
      >
        {isReady && hotspotLayer && (
          <Source id="area-hotspots" type="geojson" data={hotspotLayer}>
            <Layer
              id="area-hotspots-outside"
              type="circle"
              beforeId={`${DRAW_LAYER_PREFIX}-polygon`}
              paint={{
                // @ts-expect-error react-map-gl expression typing mismatch
                "circle-radius": hotspotRadius,
                // @ts-expect-error react-map-gl expression typing mismatch
                "circle-color": markerColorExpression,
                "circle-opacity": OUTSIDE_HOTSPOT_OPACITY,
                "circle-stroke-width": 0.6,
                "circle-stroke-color": "#555",
                "circle-stroke-opacity": OUTSIDE_HOTSPOT_OPACITY,
              }}
            />
            <Layer
              id="area-hotspots-inside"
              type="circle"
              beforeId={`${DRAW_LAYER_PREFIX}-polygon`}
              filter={area ? ["within", toAreaPolygon(area)] : ["all"]}
              paint={{
                // @ts-expect-error react-map-gl expression typing mismatch
                "circle-radius": hotspotRadius,
                // @ts-expect-error react-map-gl expression typing mismatch
                "circle-color": markerColorExpression,
                "circle-stroke-width": 0.6,
                "circle-stroke-color": "#555",
              }}
            />
          </Source>
        )}
      </Map>

      <div className="pointer-events-none absolute inset-x-3 top-3 z-10 flex flex-col items-center gap-2">
        <p className="rounded-full border bg-card px-4 py-2 text-center text-[13px] font-medium text-foreground shadow-lg">
          {getInstruction(drawState, isTouch)}
        </p>
        {(showUndo || showStartOver) && (
          <div className="pointer-events-auto flex items-center gap-2">
            {showUndo && (
              <Button variant="outline-white" size="xs" className="shadow-lg" onClick={handleUndo}>
                <Undo2 className="size-3.5" />
                Undo
              </Button>
            )}
            {showStartOver && (
              <Button variant="outline-white" size="xs" className="shadow-lg" onClick={handleStartOver}>
                <RotateCcw className="size-3.5" />
                Start over
              </Button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
