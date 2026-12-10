import { LngLat } from "@birdplan/shared";
import { closeRing, getPolygonBounds } from "lib/geo";

const WORLD_RING: LngLat[] = [
  [-180, -85],
  [180, -85],
  [180, 85],
  [-180, 85],
  [-180, -85],
];

export const CUSTOM_AREA_COLOR = "#2563eb";
export const MAX_CUSTOM_AREA_POINTS = 200;

export const getAreaOutlinePoints = (area: LngLat[], width: number, height: number, padding: number) => {
  const { minX, maxX, minY, maxY } = getPolygonBounds(area);
  const lngScale = Math.cos((((minY + maxY) / 2) * Math.PI) / 180);
  const spanX = (maxX - minX) * lngScale || 1e-6;
  const spanY = maxY - minY || 1e-6;
  const scale = Math.min((width - padding * 2) / spanX, (height - padding * 2) / spanY);
  const offsetX = (width - spanX * scale) / 2;
  const offsetY = (height - spanY * scale) / 2;
  return area
    .map(([lng, lat]) => {
      const x = offsetX + (lng - minX) * lngScale * scale;
      const y = offsetY + (maxY - lat) * scale;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
};

export const toAreaPolygon = (area: LngLat[]): GeoJSON.Polygon => ({ type: "Polygon", coordinates: [closeRing(area)] });

export const buildAreaLayer = (area: LngLat[]): GeoJSON.FeatureCollection => ({
  type: "FeatureCollection",
  features: [
    { type: "Feature", properties: {}, geometry: { type: "Polygon", coordinates: [WORLD_RING, closeRing(area)] } },
    { type: "Feature", properties: {}, geometry: { type: "LineString", coordinates: closeRing(area) } },
  ],
});
