import { useQuery } from "@tanstack/react-query";
import { EBIRD_BASE_URL } from "lib/config";
import { filterToArea } from "lib/geo";
import type { LngLat } from "@birdplan/shared";

export type SpeciesObs = {
  id: string;
  lat: number;
  lng: number;
  name: string; // Hotspot name
  isPersonal: boolean;
  obsDt: string; // Most recent observation date at this location
};

type EbirdObs = {
  lat: number;
  lng: number;
  locId: string;
  locName: string;
  locationPrivate: boolean;
  obsDt: string;
};

type Props = {
  region?: string;
  customArea?: LngLat[] | null;
  code?: string;
};

export default function useFetchSpeciesObs({ region, customArea, code }: Props) {
  const { data, isLoading } = useQuery<EbirdObs[]>({
    queryKey: [`${EBIRD_BASE_URL}/data/obs/${region}/recent/${code}`, { back: 30, includeProvisional: true }],
    enabled: !!region && !!code,
    meta: {
      errorMessage: "Failed to load observations",
    },
    staleTime: 30 * 60 * 1000, // 30 minutes
    gcTime: 60 * 60 * 1000, // 60 minutes
    refetchOnWindowFocus: false,
    retry: 2,
  });

  const allObs: SpeciesObs[] = (data || []).map(({ lat, lng, locId, locationPrivate, locName, obsDt }) => ({
    lat,
    lng,
    id: locId,
    name: locName,
    isPersonal: locationPrivate,
    obsDt,
  }));
  const obs = filterToArea(allObs, customArea);

  return { obs, allObs, isLoading };
}
