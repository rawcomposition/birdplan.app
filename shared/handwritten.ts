export type LngLat = [number, number];

export type Target = {
  code: string;
  name: string;
  frequency: number;
  obs?: number[];
};

export type eBirdHotspot = {
  id: string;
  name: string;
  lat: number;
  lng: number;
  species: number;
  checklists: number;
};

export type OpenBirdingRegionTarget = {
  code: string;
  name: string;
  sciName?: string;
  frequency: number;
  obs: number[];
};

export type OpenBirdingRegionResponse = {
  items: OpenBirdingRegionTarget[];
  samples: number[];
  citation: string;
  queryTime: string;
};

export type OpenBirdingLocationTarget = {
  code: string;
  name: string;
  obs: number[];
};

export type OpenBirdingLocationResponse = {
  items: OpenBirdingLocationTarget[];
  samples: number[];
  citation: string;
  queryTime: string;
};

export type OpenBirdingHotspotRanking = {
  id: string;
  name: string;
  region: string;
  lat: number;
  lng: number;
  frequency: number;
  samples: number;
  score?: number;
};

export type OpenBirdingHotspotRankingResponse = {
  items: OpenBirdingHotspotRanking[];
  citation: string;
  queryTime: string;
};

export type OpenBirdingBestHotspot = {
  id: string;
  name: string;
  lat: number;
  lng: number;
  regionCode: string;
  regionName: string | null;
  lifers: number;
  totalSpecies: number;
  checklists: number;
};

export type OpenBirdingBestHotspotsResponse = {
  items: OpenBirdingBestHotspot[];
  citation: string;
  queryTime: string;
};

export type OpenBirdingHotspotBBoxResponse = {
  items: [string, number, number, number][];
};

export type OpenBirdingRegionHotspotsResponse = {
  items: eBirdHotspot[];
};

export type RegionTz = {
  code: string;
  tz: string | null;
  subregions?: RegionTz[];
};
