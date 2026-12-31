import { Trip, Hotspot, CustomMarker, SavedHotspot, eBirdHotspot, TravelData } from "@birdplan/shared";
import dayjs from "dayjs";
import { customAlphabet } from "nanoid";
import relativeTime from "dayjs/plugin/relativeTime";
import utc from "dayjs/plugin/utc";
import timezone from "dayjs/plugin/timezone";
import { getTzByRegion } from "lib/tz";
import { markerIcons } from "lib/icons";
import type { SpeciesObs } from "hooks/useFetchSpeciesObs";
import type { SpeciesHotspot } from "hooks/useSpeciesHotspots";
dayjs.extend(relativeTime);
dayjs.extend(utc);
dayjs.extend(timezone);

export const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
export const fullMonths = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

export const formatFrequency = (percent: number): number => (percent > 1 ? Math.round(percent) : percent);

export const formatMonthRange = (startMonth: number, endMonth: number): string =>
  startMonth === endMonth ? fullMonths[startMonth - 1] : `${months[startMonth - 1]} – ${months[endMonth - 1]}`;

export const formatTripDateRange = (trip: Pick<Trip, "startDate" | "endDate" | "startMonth" | "endMonth">): string => {
  if (!trip.startDate) return formatMonthRange(trip.startMonth, trip.endMonth);
  const start = dayjs(trip.startDate);
  const end = trip.endDate ? dayjs(trip.endDate) : start;
  if (start.isSame(end, "day")) return start.format("MMM D, YYYY");
  if (!start.isSame(end, "year")) return `${start.format("MMM D, YYYY")} – ${end.format("MMM D, YYYY")}`;
  if (!start.isSame(end, "month")) return `${start.format("MMM D")} – ${end.format("MMM D, YYYY")}`;
  return `${start.format("MMM D")} – ${end.format("D, YYYY")}`;
};

export const tripDurationDays = (trip: Pick<Trip, "startDate" | "endDate">): number | null => {
  if (!trip.startDate) return null;
  const start = dayjs(trip.startDate).startOf("day");
  const end = (trip.endDate ? dayjs(trip.endDate) : start).startOf("day");
  return end.diff(start, "day") + 1;
};

export const tripDaysUntilStart = (trip: Pick<Trip, "startDate" | "endDate">): number | null => {
  if (!trip.startDate) return null;
  const today = dayjs().startOf("day");
  const end = (trip.endDate ? dayjs(trip.endDate) : dayjs(trip.startDate)).startOf("day");
  if (end.isBefore(today)) return null;
  return Math.max(0, dayjs(trip.startDate).startOf("day").diff(today, "day"));
};

export const englishCountries = [
  "US",
  "CA",
  "AU",
  "GB",
  "NZ",
  "IE",
  "GH",
  "SG",
  "BZ",
  "ZA",
  "IN",
  "DM",
  "MT",
  "AG",
  "KE",
  "JM",
  "GD",
  "GY",
  "BW",
  "LR",
  "BB",
  "CM",
  "NG",
  "GM",
  "TT",
  "BS",
];

export const isRegionEnglish = (region: string) => {
  const regionCode = region.split(",")[0];
  const countryCode = regionCode.split("-")[0];
  return englishCountries.includes(countryCode);
};

export function truncate(string: string, length: number): string {
  return string.length > length ? `${string.substring(0, length)}...` : string;
}

export const markerColors = [
  "#bcbcbc",
  "#8f9ca0",
  "#9bc4cf",
  "#aaddeb",
  "#c7e466",
  "#eaeb1f",
  "#fac500",
  "#e57701",
  "#ce0d02",
  "#ad0002",
];

export const getMarkerColor = (count: number) => {
  if (count === 0) return markerColors[0];
  if (count <= 15) return markerColors[1];
  if (count <= 50) return markerColors[2];
  if (count <= 100) return markerColors[3];
  if (count <= 150) return markerColors[4];
  if (count <= 200) return markerColors[5];
  if (count <= 250) return markerColors[6];
  if (count <= 300) return markerColors[7];
  if (count <= 400) return markerColors[8];
  return markerColors[9];
};

export const markerColorExpression = [
  "match",
  ["get", "shade"],
  ...markerColors.flatMap((color, index) => [index, color]),
  markerColors[0],
];

export const getMarkerColorIndex = (count: number) => {
  const color = getMarkerColor(count);
  return markerColors.indexOf(color);
};

export const getSavedHotspotImage = ({ species, deletedAt }: { species?: number; deletedAt?: string | null }) =>
  deletedAt ? "deleted-hotspot" : `saved-hotspot-${getMarkerColorIndex(species || 0)}`;

export const getHotspotImage = (species: number) => `hotspot-${getMarkerColorIndex(species)}`;

export const getPlaceImage = (icon: string) => `place-${icon in markerIcons ? icon : "hotspot"}`;

export const getLocationImage = (location: Hotspot | CustomMarker) =>
  "icon" in location ? getPlaceImage(location.icon) : getSavedHotspotImage(location);

export const BOTTOM_SORT_KEY = -1;

export const buildHotspotsLayer = (
  hotspots: eBirdHotspot[],
  savedHotspots: Hotspot[],
  hiddenIds: Set<string> = new Set()
): GeoJSON.FeatureCollection | null => {
  if (hotspots.length === 0) return null;
  const savedIds = savedHotspots.map((it) => it.id);
  const visible = hotspots
    .filter((it) => !savedIds.includes(it.id))
    .sort((a, b) => (a.species || 0) - (b.species || 0));
  const toFeature = (hotspot: eBirdHotspot): GeoJSON.Feature => ({
    type: "Feature",
    geometry: {
      type: "Point",
      coordinates: [hotspot.lng, hotspot.lat],
    },
    properties: {
      shade: getMarkerColorIndex(hotspot.species || 0),
      sortKey: hiddenIds.has(hotspot.id) ? BOTTOM_SORT_KEY : getMarkerColorIndex(hotspot.species || 0),
      species: hotspot.species || 0,
      checklists: hotspot.checklists || 0,
      id: hotspot.id,
      hidden: hiddenIds.has(hotspot.id),
    },
  });
  return {
    type: "FeatureCollection",
    features: [
      ...visible.filter((it) => hiddenIds.has(it.id)).map(toFeature),
      ...visible.filter((it) => !hiddenIds.has(it.id)).map(toFeature),
    ],
  };
};

export const buildSpeciesLayer = (
  hotspots: Pick<SpeciesHotspot, "id" | "lat" | "lng" | "saved" | "lastSeenDate">[],
  personalObs: SpeciesObs[],
  regionCode: string
): GeoJSON.FeatureCollection => {
  const toFeature = (
    { lng, lat }: { lng: number; lat: number },
    properties: GeoJSON.GeoJsonProperties
  ): GeoJSON.Feature => ({
    type: "Feature",
    geometry: { type: "Point", coordinates: [lng, lat] },
    properties,
  });
  return {
    type: "FeatureCollection",
    features: [
      ...personalObs.map((it) => toFeature(it, { id: it.id, personal: true, age: getLastSeenAge(it.obsDt, regionCode) })),
      ...hotspots
        .filter((it) => !it.saved)
        .map((it) => toFeature(it, { id: it.id, age: getLastSeenAge(it.lastSeenDate, regionCode) }))
        .reverse(),
    ],
  };
};

export const radiusOptions = [
  { label: "20 mi", value: 20 },
  { label: "50 mi", value: 50 },
  { label: "100 mi", value: 100 },
  { label: "200 mi", value: 200 },
  { label: "300 mi", value: 300 },
  { label: "400 mi", value: 400 },
  { label: "500 mi", value: 500 },
];

export const getLatLngFromBounds = (bounds?: Trip["bounds"]) => {
  if (!bounds) return { lat: null, lng: null };
  const { minX, minY, maxX, maxY } = bounds;
  const lat = (minY + maxY) / 2;
  const lng = (minX + maxX) / 2;
  return { lat, lng };
};

export const nanoId = (length: number = 16) => {
  return customAlphabet("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", length)();
};

export const dateTimeToRelative = (date: string, regionCode: string, includeAgo?: boolean) => {
  const timezone = getTzByRegion(regionCode);
  if (!regionCode || !date) return "";

  const today = dayjs().tz(timezone).format("YYYY-MM-DD");
  const yesterday = dayjs().tz(timezone).subtract(1, "day").format("YYYY-MM-DD");
  const tomorrow = dayjs().tz(timezone).add(1, "day").format("YYYY-MM-DD");
  const dateFormatted = dayjs(date).tz(timezone).format("YYYY-MM-DD");
  if (dateFormatted === today || dateFormatted === tomorrow) return "Today";
  if (dateFormatted === yesterday) return "Yesterday";
  const result = dayjs
    .tz(date, timezone)
    .fromNow()
    .replace(includeAgo ? "" : " ago", "")
    .replace("an ", "1 ")
    .replace("a ", "1 ");

  return result;
};

export const getDaysSince = (date: string, regionCode: string) =>
  dayjs().diff(dayjs.tz(date, getTzByRegion(regionCode)), "day");

export const lastSeenColors = {
  week: "#1d6b00",
  month: "#f59f0a",
  older: "#b5b8bf",
};

export type LastSeenAge = keyof typeof lastSeenColors;

export const getLastSeenAge = (date: string | undefined, regionCode: string): LastSeenAge => {
  if (!date) return "older";
  return getDaysSince(date, regionCode) <= 7 ? "week" : "month";
};

//https://decipher.dev/30-seconds-of-typescript/docs/debounce/
export const debounce = (fn: (...args: any[]) => void, ms = 300) => {
  let timeoutId: ReturnType<typeof setTimeout>;
  return function (this: any, ...args: any[]) {
    clearTimeout(timeoutId);
    timeoutId = setTimeout(() => fn.apply(this, args), ms);
  };
};

export const formatTime = (time: number) => {
  const rounded = Math.round(time);
  const hours = Math.floor(rounded / 60);
  const minutes = rounded % 60;
  if (hours === 0) return `${minutes} min`;
  if (minutes === 0) return `${hours} hr`;
  return `${hours} hr ${minutes} min`;
};

const MILE_REGIONS = ["US", "GB", "LR", "MM"];

let prefersMiles: boolean | null = null;

const usesMiles = () => {
  if (prefersMiles === null) {
    try {
      const region = new Intl.Locale(navigator.language).maximize().region;
      prefersMiles = !!region && MILE_REGIONS.includes(region);
    } catch {
      prefersMiles = false;
    }
  }
  return prefersMiles;
};

export const formatDistance = (meters: number, metric: boolean = !usesMiles()) => {
  const distance = metric ? meters / 1000 : meters / 1609;
  const units = metric ? "km" : "mi";
  const rounded =
    distance > 10
      ? Math.round(distance)
      : distance > 1
      ? Math.round(distance * 10) / 10
      : Math.round(distance * 100) / 100;
  return `${rounded} ${units}`;
};

const byteUnits = ["B", "KB", "MB", "GB", "TB"];

export const byteScale = (bytes: number) => {
  const index = Math.min(byteUnits.length - 1, Math.max(0, Math.floor(Math.log(Math.max(bytes, 1)) / Math.log(1024))));
  return { unit: byteUnits[index], divisor: 1024 ** index };
};

export const formatBytes = (bytes: number) => {
  const { unit, divisor } = byteScale(bytes);
  const value = bytes / divisor;
  return `${value >= 100 || unit === "B" ? Math.round(value) : value.toFixed(1)} ${unit}`;
};

export const getErrorMessage = (error: unknown, fallback: string) =>
  (error instanceof Error && error.message) || fallback;

export function getGooglePlaceUrl(lat: number, lng: number, placeId?: string) {
  return placeId
    ? `https://www.google.com/maps/search/?api=1&query=${lat},${lng}&query_place_id=${placeId}`
    : `https://www.google.com/maps/search/?api=1&query=${lat},${lng}`;
}

const GOOGLE_MAPS_MAX_STOPS = 11;

const GOOGLE_TRAVEL_MODES: Record<NonNullable<TravelData["method"]>, string> = {
  driving: "driving",
  walking: "walking",
  cycling: "bicycling",
};

export function getGoogleRouteUrl(points: { lat: number; lng: number }[], method: NonNullable<TravelData["method"]> = "driving") {
  if (points.length < 2) return null;
  const stops = points.slice(0, GOOGLE_MAPS_MAX_STOPS).map(({ lat, lng }) => `${lat},${lng}`);
  const params = new URLSearchParams({
    api: "1",
    origin: stops[0],
    destination: stops[stops.length - 1],
    travelmode: GOOGLE_TRAVEL_MODES[method],
  });
  if (stops.length > 2) params.set("waypoints", stops.slice(1, -1).join("|"));
  return `https://www.google.com/maps/dir/?${params.toString()}`;
}

export function withReturnTo(path: string, returnTo?: string): string {
  return returnTo ? `${path}?returnTo=${encodeURIComponent(returnTo)}` : path;
}

export function withQueryParams(path: string, params: Record<string, string | undefined>): string {
  const pairs = Object.entries(params).filter(([, value]) => value);
  if (!pairs.length) return path;
  const query = pairs.map(([key, value]) => `${key}=${encodeURIComponent(value as string)}`).join("&");
  return `${path}${path.includes("?") ? "&" : "?"}${query}`;
}

export type NavContext = { returnTo?: string; pathname: string; asPath: string };

const RESERVED_ROUTES = new Set([
  "login",
  "signup",
  "support",
  "trips",
  "account",
  "create",
  "whats-new",
  "reset-password",
  "forgot-password",
  "import-lifelist",
  "accept",
  "admin",
  "magic",
  "explore",
]);

export function getTripIdFromPath(pathname: string): string | undefined {
  const segment = pathname.split("/").filter(Boolean)[0];
  if (!segment || RESERVED_ROUTES.has(segment)) return undefined;
  return segment;
}

export function getForwardReturnTo({ returnTo, pathname, asPath }: NavContext): string | undefined {
  if (returnTo && returnTo.startsWith("/") && !returnTo.startsWith("//")) {
    return returnTo;
  }
  if (pathname === "/login" || pathname === "/signup") return undefined;
  return asPath;
}

export function getPostAuthDest(ctx: NavContext): string {
  return getForwardReturnTo(ctx) || "/trips";
}

export function getReturnLabel(returnTo?: string | null): string {
  if (!returnTo) return "trips";
  const path = returnTo.split("?")[0].replace(/\/+$/, "");
  if (path === "" || path === "/trips") return "trips";
  if (path === "/account") return "account";
  if (path.endsWith("/participants")) return "participants";
  if (path.endsWith("/settings")) return "settings";
  if (path.endsWith("/lifelist")) return "life list";
  if (path.endsWith("/targets")) return "targets";
  if (path.endsWith("/itinerary")) return "itinerary";
  if (/^\/[^/]+$/.test(path)) return "trip";
  return "back";
}

export const savedHotspotsInList = (savedHotspots: SavedHotspot[], listId: string) =>
  savedHotspots.filter((it) => it.listIds.includes(listId) && !it.deletedAt);
