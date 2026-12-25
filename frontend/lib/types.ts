import type { LastSeenAge } from "lib/helpers";
import { MarkerIconT } from "lib/icons";

export type Marker = {
  lat: number;
  lng: number;
  id: string;
  shade?: number;
  species?: number;
  lastSeenAge?: LastSeenAge;
  deleted?: boolean;
};

export type CustomMarker = {
  name: string;
  lat: number;
  lng: number;
  icon: MarkerIconT;
  id: string;
  notes?: string;
  placeId?: string;
  placeType?: string;
  osmType?: string;
  osmId?: number;
};

export type KeyValue = {
  [key: string]: unknown;
};

export type Bounds = {
  swLat: number;
  swLng: number;
  neLat: number;
  neLng: number;
};

export type Option = {
  value: string;
  label: string;
};

export type RecentChecklist = {
  locId: string;
  subId: string;
  userDisplayName: string;
  numSpecies: number;
  isoObsDate: string;
  obsDt: string;
  obsTime: string;
  subID: string;
  loc: {
    locId: string;
    name: string;
    latitude: number;
    longitude: number;
    countryCode: string;
    countryName: string;
    subnational1Name: string;
    subnational1Code: string;
    subnational2Code: string;
    subnational2Name: string;
    isHotspot: boolean;
    locName: string;
    lat: number;
    lng: number;
    hierarchicalName: string;
    locID: string;
  };
};

export type PlaceSearchResult = {
  name: string;
  lat: number;
  lng: number;
  type?: string;
  osmType?: string;
  osmId?: number;
};
