import { LngLat, Trip } from "@birdplan/shared";

type Bounds = Trip["bounds"];
type Located = { lat: number; lng: number };

export const getPolygonBounds = (polygon: LngLat[]): Bounds =>
  polygon.reduce<Bounds>(
    (acc, [lng, lat]) => ({
      minX: Math.min(acc.minX, lng),
      maxX: Math.max(acc.maxX, lng),
      minY: Math.min(acc.minY, lat),
      maxY: Math.max(acc.maxY, lat),
    }),
    { minX: Infinity, maxX: -Infinity, minY: Infinity, maxY: -Infinity },
  );

export const getPointsBounds = (points: Located[]): Bounds | null => {
  if (!points.length) return null;
  const bounds = getPolygonBounds(points.map((it) => [it.lng, it.lat]));
  if (bounds.maxX - bounds.minX <= 180) return bounds;
  const east = points.filter((it) => it.lng >= 0);
  const west = points.filter((it) => it.lng < 0);
  return getPointsBounds(east.length >= west.length ? east : west);
};

export const isPointInPolygon = (lng: number, lat: number, polygon: LngLat[]) => {
  let inside = false;
  for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i++) {
    const [xi, yi] = polygon[i];
    const [xj, yj] = polygon[j];
    if (yi > lat !== yj > lat && lng < ((xj - xi) * (lat - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
};

export const filterToArea = <T extends Located>(items: T[], area?: LngLat[] | null): T[] => {
  if (!area) return items;
  const { minX, maxX, minY, maxY } = getPolygonBounds(area);
  return items.filter(
    (it) =>
      it.lng >= minX && it.lng <= maxX && it.lat >= minY && it.lat <= maxY && isPointInPolygon(it.lng, it.lat, area),
  );
};

export const closeRing = (polygon: LngLat[]): LngLat[] => [...polygon, polygon[0]];
