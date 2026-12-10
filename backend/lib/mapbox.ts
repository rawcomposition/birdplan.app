import type { LngLat, Trip } from "@birdplan/shared";

type TravelTimeProps = {
  method: "driving" | "walking" | "cycling";
  lat1: number;
  lng1: number;
  lat2: number;
  lng2: number;
};

const get = async (url: string, params: Record<string, any>) => {
  const searchParams = new URLSearchParams();
  Object.entries(params).forEach(([key, value]) => {
    searchParams.append(key, String(value));
  });

  const response = await fetch(`${url}?${searchParams.toString()}`);
  if (!response.ok) {
    throw new Error(`HTTP error! status: ${response.status}`);
  }
  return response.json();
};

export const getTravelTime = async ({ method, lat1, lng1, lat2, lng2 }: TravelTimeProps) => {
  try {
    const url = `https://api.mapbox.com/directions-matrix/v1/mapbox/${method}/${lng1},${lat1};${lng2},${lat2}`;
    const response = await get(url, {
      sources: 0,
      annotations: "duration,distance",
      access_token: process.env.MAPBOX_SERVER_KEY || "",
    });
    const duration = response?.durations[0][1];
    const distance = response?.distances[0][1];

    if (!duration || !distance) {
      return null;
    }
    return { time: (duration as number) / 60, distance: distance as number };
  } catch (error) {
    console.log("Error getting travel time", error);
    return null;
  }
};

const encodePolyline = (points: LngLat[]) => {
  const encodeValue = (value: number) => {
    let remaining = value < 0 ? ~(value << 1) : value << 1;
    let encoded = "";
    while (remaining >= 0x20) {
      encoded += String.fromCharCode((0x20 | (remaining & 0x1f)) + 63);
      remaining >>= 5;
    }
    return encoded + String.fromCharCode(remaining + 63);
  };
  let prevLat = 0;
  let prevLng = 0;
  return points
    .map(([lng, lat]) => {
      const nextLat = Math.round(lat * 1e5);
      const nextLng = Math.round(lng * 1e5);
      const encoded = encodeValue(nextLat - prevLat) + encodeValue(nextLng - prevLng);
      prevLat = nextLat;
      prevLng = nextLng;
      return encoded;
    })
    .join("");
};

export const getTripImageUrl = (bounds: Trip["bounds"], customArea?: LngLat[] | null) => {
  const overlay = customArea
    ? `path-2+2563eb-0.9+2563eb-0.12(${encodeURIComponent(encodePolyline([...customArea, customArea[0]]))})/`
    : "";
  return `https://api.mapbox.com/styles/v1/mapbox/outdoors-v11/static/${overlay}[${bounds.minX},${bounds.minY},${bounds.maxX},${bounds.maxY}]/300x185@2x?access_token=${process.env.MAPBOX_SERVER_KEY}&padding=30`;
};
