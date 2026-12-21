import { HotspotObservation } from "@birdplan/shared";
import { useQuery } from "@tanstack/react-query";

export default function useFetchHotspotObs(hotspotId: string, speciesCode?: string) {
  const { data, isLoading, error, refetch } = useQuery<HotspotObservation[]>({
    queryKey: [`/hotspots/${hotspotId}/obs`, { speciesCode }],
    enabled: !!hotspotId && !!speciesCode,
    staleTime: 60 * 60 * 1000, // 1 hour
    gcTime: 2 * 60 * 60 * 1000, // 2 hours
    refetchOnWindowFocus: false,
    retry: 2,
  });

  return { data, isLoading, error, refetch };
}
