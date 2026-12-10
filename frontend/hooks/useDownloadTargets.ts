import { useQuery } from "@tanstack/react-query";
import { OPENBIRDING_API_URL } from "lib/config";
import { getMonthRange } from "lib/targets";
import type { LngLat, OpenBirdingRegionResponse } from "@birdplan/shared";

const AREA_TARGETS_URL = `${OPENBIRDING_API_URL}/api/v1/targets/area`;

type PropsT = {
  region?: string;
  customArea?: LngLat[] | null;
  startMonth?: number;
  endMonth?: number;
  enabled: boolean;
};

class AreaTooLargeError extends Error {}

const fetchAreaTargets = async (
  region: string,
  polygon: LngLat[],
  months: number[],
): Promise<OpenBirdingRegionResponse> => {
  const res = await fetch(AREA_TARGETS_URL, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ region, polygon, months }),
  });
  if (res.status === 400) throw new AreaTooLargeError();
  if (!res.ok) throw new Error("Failed to load targets");
  return res.json();
};

export default function useDownloadTargets({ region, customArea, startMonth, endMonth, enabled }: PropsT) {
  const months = getMonthRange(startMonth || 1, endMonth || 12);

  const { data, isLoading, isRefetching, isFetching, error, refetch } = useQuery<OpenBirdingRegionResponse>({
    ...(customArea && region
      ? {
          queryKey: [AREA_TARGETS_URL, region, customArea, months],
          queryFn: () => fetchAreaTargets(region, customArea, months),
          retry: (failureCount: number, error: Error) => !(error instanceof AreaTooLargeError) && failureCount < 1,
        }
      : { queryKey: [`${OPENBIRDING_API_URL}/api/v1/targets/region/${region}?months=${months.join(",")}`] }),
    refetchOnWindowFocus: false,
    staleTime: 24 * 60 * 60 * 1000,
    enabled: !!region && !!OPENBIRDING_API_URL && enabled,
  });

  return {
    data,
    isLoading,
    error,
    isAreaTooLarge: error instanceof AreaTooLargeError,
    isRefetching,
    isFetching,
    refetch,
  };
}
