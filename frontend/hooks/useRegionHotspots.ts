import React from "react";
import { eBirdHotspot, LngLat, OpenBirdingRegionHotspotsResponse } from "@birdplan/shared";
import { useQuery } from "@tanstack/react-query";
import { OPENBIRDING_API_URL } from "lib/config";
import { filterToArea } from "lib/geo";

type Options = {
  enabled?: boolean;
  area?: LngLat[] | null;
  showLoading?: boolean;
};

export default function useRegionHotspots(
  region: string | null | undefined,
  { enabled = true, area, showLoading = true }: Options = {},
) {
  const select = React.useCallback((data: OpenBirdingRegionHotspotsResponse) => filterToArea(data.items, area), [area]);

  return useQuery<OpenBirdingRegionHotspotsResponse, Error, eBirdHotspot[]>({
    queryKey: [`${OPENBIRDING_API_URL}/api/v1/hotspots/region/${region}`],
    enabled: !!region && enabled,
    select,
    meta: {
      errorMessage: "Failed to load hotspots",
      showLoading,
    },
    staleTime: 24 * 60 * 60 * 1000,
    gcTime: 60 * 60 * 1000,
    refetchOnWindowFocus: false,
    retry: 2,
  });
}
