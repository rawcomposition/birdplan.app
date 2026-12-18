import React from "react";
import { useQuery } from "@tanstack/react-query";
import type { eBirdHotspot, Hotspot, OpenBirdingBestHotspotsResponse } from "@birdplan/shared";
import { useTrip } from "hooks/useTrip";
import useRegionHotspots from "hooks/useRegionHotspots";
import useTargetView from "hooks/useTargetView";
import { OPENBIRDING_API_URL } from "lib/config";
import { filterToArea, getPolygonBounds } from "lib/geo";
import { getMonthRange } from "lib/targets";
import { useHotspotFilterPreferencesStore } from "stores/hotspotFilterPreferences";
import { useTargetPreferencesStore } from "stores/targetPreferences";

const FETCH_LIMIT = 500;
const RECOMMENDED_LIMIT = 100;

export type RecommendedHotspot = {
  hotspot: Hotspot | eBirdHotspot;
  saved: boolean;
  targets: number;
  checklists: number;
};

type Options = {
  enabled?: boolean;
};

export default function useRecommendedHotspots({ enabled = true }: Options = {}) {
  const { trip, hotspotFilters } = useTrip();
  const { lifelist } = useTargetView(trip);
  const period = useTargetPreferencesStore((s) => s.period);
  const frequency = useHotspotFilterPreferencesStore((s) => s.recommendedFrequency);

  const tripId = trip?._id;
  const area = trip?.customArea;
  const savedHotspots = trip?.hotspots;
  const { data: regionHotspots, isLoading: isLoadingRegion } = useRegionHotspots(trip?.region, { area });

  const areaBounds = area ? getPolygonBounds(area) : null;
  const queryBody = {
    region: trip?.region,
    frequency: frequency / 100,
    limit: FETCH_LIMIT,
    ...(period === "trip" && trip ? { months: getMonthRange(trip.startMonth, trip.endMonth) } : {}),
    ...(areaBounds
      ? {
          bbox: {
            minLng: areaBounds.minX,
            minLat: areaBounds.minY,
            maxLng: areaBounds.maxX,
            maxLat: areaBounds.maxY,
          },
        }
      : {}),
    ...(hotspotFilters.minChecklists > 0 ? { minChecklists: hotspotFilters.minChecklists } : {}),
  };

  const isEnabled = enabled && !!trip?.region && !!OPENBIRDING_API_URL;

  const { data, isLoading, isFetching, isError, refetch } = useQuery<OpenBirdingBestHotspotsResponse>({
    queryKey: ["openbirding-recommended-hotspots", tripId, queryBody, lifelist],
    queryFn: async () => {
      const res = await fetch(`${OPENBIRDING_API_URL}/api/v1/best-hotspots/hotspots`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ...queryBody, species: lifelist.map((code) => ({ code })) }),
      });
      if (!res.ok) throw new Error("Failed to fetch recommended hotspots");
      return res.json();
    },
    enabled: isEnabled,
    staleTime: 24 * 60 * 60 * 1000,
    gcTime: 60 * 60 * 1000,
    refetchOnWindowFocus: false,
    placeholderData: (prev, prevQuery) => (prevQuery?.queryKey[1] === tripId ? prev : undefined),
  });

  const items = isEnabled && !isError ? data?.items : undefined;

  const hotspots = React.useMemo(() => {
    const savedById = new Map((savedHotspots || []).map((it) => [it.id, it]));
    const regionById = new Map((regionHotspots || []).map((it) => [it.id, it]));
    return filterToArea(items || [], area)
      .flatMap((it): RecommendedHotspot[] => {
        const saved = savedById.get(it.id);
        const hotspot = saved || regionById.get(it.id);
        if (!hotspot) return [];
        return [{ hotspot, saved: !!saved, targets: it.lifers, checklists: it.checklists }];
      })
      .slice(0, RECOMMENDED_LIMIT);
  }, [items, area, savedHotspots, regionHotspots]);

  return {
    hotspots,
    citation: data?.citation,
    isLoading: isEnabled && (isLoading || isLoadingRegion),
    isFetching,
    isError,
    refetch,
  };
}
