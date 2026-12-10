import { HTTPException } from "hono/http-exception";
import type { Context } from "hono";
import { customAlphabet } from "nanoid";
import type { Trip, Hotspot, Session, LngLat } from "@birdplan/shared";
import { validateSessionToken } from "lib/session.js";
import { INVITE_EXPIRATION_DAYS } from "lib/config.js";

export const nanoId = (length: number = 16) => {
  return customAlphabet("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", length)();
};

export const parseClientId = (value: unknown): string => {
  if (typeof value !== "string" || !/^[A-Za-z0-9]{16}$/.test(value)) throw new HTTPException(400, { message: "Invalid ID" });
  return value;
};

export const newInviteToken = () => ({
  inviteToken: nanoId(40),
  inviteExpiresAt: new Date(Date.now() + INVITE_EXPIRATION_DAYS * 24 * 60 * 60 * 1000),
});

export const isDuplicateKeyError = (err: unknown): boolean => (err as { code?: number })?.code === 11000;

export const validateTripDates = (data: { startDate?: string; endDate?: string }): void => {
  if (!data.startDate) throw new HTTPException(400, { message: "A start date is required" });
  if (!data.endDate) throw new HTTPException(400, { message: "An end date is required" });
  if (data.endDate < data.startDate) {
    throw new HTTPException(400, { message: "End date must be on or after the start date" });
  }
};

function getBearerToken(c: Context): string {
  const authHeader = c.req.header("authorization");
  if (!authHeader?.startsWith("Bearer ")) return "";
  return authHeader.slice("Bearer ".length).trim();
}

export async function authenticate(c: Context): Promise<Session> {
  const token = getBearerToken(c);
  if (!token) throw new HTTPException(401, { message: "Unauthorized" });

  const session = await validateSessionToken(token);
  if (!session) throw new HTTPException(401, { message: "Unauthorized" });

  return session;
}

export async function authenticateOptional(c: Context): Promise<Session | null> {
  const token = getBearerToken(c);
  if (!token) return null;

  return await validateSessionToken(token);
}

export const getBounds = async (regionString: string) => {
  const regions = regionString.split(",");
  const boundsPromises = regions.map((region) =>
    fetch(`https://api.ebird.org/v2/ref/region/info/${region}?key=${process.env.EBIRD_API_KEY}`).then((res) =>
      res.json()
    )
  );
  const boundsResults = await Promise.all(boundsPromises);
  const combinedBounds = boundsResults.reduce(
    (acc, bounds) => {
      return {
        minX: Math.min(acc.minX, bounds.bounds.minX),
        maxX: Math.max(acc.maxX, bounds.bounds.maxX),
        minY: Math.min(acc.minY, bounds.bounds.minY),
        maxY: Math.max(acc.maxY, bounds.bounds.maxY),
      };
    },
    { minX: Infinity, maxX: -Infinity, minY: Infinity, maxY: -Infinity }
  );
  return combinedBounds;
};

const MAX_CUSTOM_AREA_POINTS = 200;

const isLngLat = (value: unknown): value is LngLat =>
  Array.isArray(value) &&
  value.length === 2 &&
  value.every((n) => typeof n === "number" && Number.isFinite(n)) &&
  Math.abs(value[0]) <= 180 &&
  Math.abs(value[1]) <= 90;

export const parseCustomArea = (value: unknown): LngLat[] | null => {
  if (value == null) return null;
  if (!Array.isArray(value) || value.length < 3 || value.length > MAX_CUSTOM_AREA_POINTS || !value.every(isLngLat)) {
    throw new HTTPException(400, { message: "Invalid custom area" });
  }
  const round = (n: number) => Math.round(n * 1e5) / 1e5;
  return value.map(([lng, lat]) => [round(lng), round(lat)]);
};

export const getAreaBounds = (area: LngLat[]): Trip["bounds"] => {
  const lngs = area.map(([lng]) => lng);
  const lats = area.map(([, lat]) => lat);
  return { minX: Math.min(...lngs), maxX: Math.max(...lngs), minY: Math.min(...lats), maxY: Math.max(...lats) };
};

export function getGooglePlaceUrl(lat: number, lng: number, placeId?: string) {
  return placeId
    ? `https://www.google.com/maps/search/?api=1&query=${lat},${lng}&query_place_id=${placeId}`
    : `https://www.google.com/maps/search/?api=1&query=${lat},${lng}`;
}

export function sanitizeFileName(fileName: string): string {
  let sanitized = fileName.replace(/[^a-zA-Z0-9_-]/g, " ");
  sanitized = sanitized.replace(/\s+/g, " ");
  return sanitized.trim();
}

const targetsToHtml = (items?: { name: string; frequency: number; code?: string }[]) => {
  if (!items?.length) {
    return "";
  }
  let html = "<b>Targets</b><br/>";
  items.forEach((it) => {
    const freq = it.frequency > 1 ? Math.round(it.frequency) : it.frequency;
    html += `<b>${it.name}</b> (${freq}%)<br/>`;
    const numBlocks = Math.round(freq / 10);
    const blocks = "🟩".repeat(numBlocks) + "⬜".repeat(10 - numBlocks);
    const code = it.code ? `<a href='merlinbirdid://species/${it.code}' style="text-decoration:none">${blocks} ℹ️</a>` : blocks;
    html += `${code}<br/><br/>`;
  });
  return html;
};

const favsToHtml = (favs: Hotspot["favs"]) => {
  if (!favs?.length) {
    return "";
  }
  const sortedFavs = favs.sort((a, b) => b.percent - a.percent);
  let html = "<b>Favorites</b><br/>";
  sortedFavs.forEach((it) => {
    const percent = it.percent > 1 ? Math.round(it.percent) : it.percent;
    html += `<b>${it.name}</b> (${percent}% ${it.range})<br/>`;
    const numBlocks = Math.round(percent / 10) * 1;
    const blocks = "🟩".repeat(numBlocks) + "⬜".repeat(10 - numBlocks);
    html += `<a href='merlinbirdid://species/${it.code}' style="text-decoration:none">${blocks} ℹ️</a><br/><br/>`;
  });
  return html + "<br/><br/>";
};

export const tripToGeoJson = (
  trip: Trip,
  hotspotTargets: Record<string, { name: string; frequency: number; code?: string }[]>
) => {
  const hotspots = trip?.hotspots || [];
  const markers = trip?.markers || [];

  const geojson = {
    type: "FeatureCollection",
    features: [
      ...hotspots.map((it) => ({
        type: "Feature",
        properties: {
          name: it.name,
          description: `<b>Links</b><br/><a href=${getGooglePlaceUrl(
            it.lat,
            it.lng
          )}>Directions</a> • <a href='https://ebird.org/targets?r1=${
            it.id
          }&bmo=1&emo=12&r2=world&t2=life'>Targets</a><br/><br/><b>Notes</b><br/>${
            it.notes || "None"
          }<br/><br/>${favsToHtml(it.favs)}${targetsToHtml(hotspotTargets[it.id])}<br/><br/>`,
        },
        geometry: {
          type: "Point",
          coordinates: [it.lng, it.lat],
        },
      })),
      ...markers.map((it) => ({
        type: "Feature",
        properties: {
          name: it.name,
          description: `<b>Links</b><br/><a href=${getGooglePlaceUrl(
            it.lat,
            it.lng
          )}>Directions</a><br/><br/><b>Notes</b><br/>${it.notes || "None"}`,
        },
        geometry: {
          type: "Point",
          coordinates: [it.lng, it.lat],
        },
      })),
    ],
  };
  return geojson;
};

export function getMonthRange(startMonth: number, endMonth: number): number[] {
  const months: number[] = [];
  let m = startMonth;
  while (true) {
    months.push(m);
    if (m === endMonth) break;
    m = m === 12 ? 1 : m + 1;
  }
  return months;
}

export function computeFrequency(obs: number[], samples: number[], months: number[]): number {
  const totalObs = months.reduce((sum, m) => sum + (obs[m - 1] || 0), 0);
  const totalSamples = months.reduce((sum, m) => sum + (samples[m - 1] || 0), 0);
  if (totalSamples === 0) return 0;
  return Number(((totalObs / totalSamples) * 100).toFixed(1));
}

export function generateOpenBirdingCode(): string {
  const num = Math.floor(Math.random() * 1000000);
  return num.toString().padStart(6, "0");
}

export const mostFrequentValue = (arr: any[]) => {
  const filteredArr = arr.filter(Boolean);
  if (!filteredArr.length) return null;
  const counts: any = {};
  filteredArr.forEach((it) => {
    counts[it] = counts[it] ? counts[it] + 1 : 1;
  });
  const sorted = Object.keys(counts).sort((a, b) => counts[b] - counts[a]);
  return sorted[0];
};
