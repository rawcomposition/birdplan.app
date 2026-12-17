import React from "react";
import { useQuery } from "@tanstack/react-query";
import { useTrip } from "hooks/useTrip";
import useFetchSpeciesObs from "hooks/useFetchSpeciesObs";
import { OPENBIRDING_API_URL } from "lib/config";
import { filterToArea, getPolygonBounds } from "lib/geo";
import { getMonthRange } from "lib/targets";
import { useSpeciesHotspotPreferences, type SpeciesHotspotSort } from "stores/speciesHotspotPreferences";
import { useTargetPreferencesStore } from "stores/targetPreferences";
import type { OpenBirdingHotspotRanking, OpenBirdingHotspotRankingResponse } from "@birdplan/shared";

export type SpeciesHotspot = OpenBirdingHotspotRanking & {
  saved: boolean;
  lastSeenDate?: string;
};

const sorters: Record<SpeciesHotspotSort, (a: SpeciesHotspot, b: SpeciesHotspot) => number> = {
  best: (a, b) => (b.score ?? -Infinity) - (a.score ?? -Infinity),
  freq: (a, b) => b.frequency - a.frequency,
};

export default function useSpeciesHotspots(speciesCode?: string) {
  const { trip } = useTrip();
  const [nowMs] = React.useState(() => Date.now());
  const period = useTargetPreferencesStore((s) => s.period);
  const { scope, sort, minObservations, recentDays } = useSpeciesHotspotPreferences();

  const customArea = trip?.customArea;
  const regionCode = trip?.region.split(",")[0] || "";
  const { obs, allObs, isLoading: isLoadingObs } = useFetchSpeciesObs({
    region: trip?.region,
    customArea,
    code: speciesCode,
  });

  const lastSeenByLocId: Record<string, string> = {};
  allObs.forEach((o) => {
    if (!o.obsDt) return;
    const existing = lastSeenByLocId[o.id];
    if (!existing || o.obsDt > existing) lastSeenByLocId[o.id] = o.obsDt;
  });

  const savedHotspots = trip?.hotspots || [];
  const savedNameById = new Map(savedHotspots.map((it) => [it.id, it.name]));

  const cutoff =
    recentDays != null ? new Date(nowMs - recentDays * 24 * 60 * 60 * 1000).toISOString().slice(0, 10) : "";
  const scopedObs = scope === "saved" ? allObs.filter((it) => savedNameById.has(it.id)) : obs;
  const recentObs = scopedObs.filter((it) => (it.obsDt || "") >= cutoff);

  let locationIds: string[] | null = null;
  if (recentDays != null) locationIds = [...new Set(recentObs.map((it) => it.id))];
  else if (scope === "saved") locationIds = [...savedNameById.keys()];

  const areaBbox = customArea ? getPolygonBounds(customArea) : null;
  const areaBounds = areaBbox && {
    minLng: areaBbox.minX,
    minLat: areaBbox.minY,
    maxLng: areaBbox.maxX,
    maxLat: areaBbox.maxY,
  };

  const queryBody = {
    sortBy: sort === "freq" ? "frequency" : "best",
    ...(period === "trip" && trip ? { months: getMonthRange(trip.startMonth, trip.endMonth) } : {}),
    ...(minObservations > 1 ? { minObservations } : {}),
    ...(locationIds
      ? { locationIds }
      : {
          region: trip?.region,
          limit: 500,
          ...(areaBounds ? { bbox: areaBounds } : {}),
        }),
  };

  const enabled = !!speciesCode && !!OPENBIRDING_API_URL && (locationIds ? locationIds.length > 0 : !!trip?.region);

  const { data, isLoading, isFetching, isError, refetch } = useQuery<OpenBirdingHotspotRankingResponse>({
    queryKey: ["openbirding-best-hotspots", speciesCode, scope, queryBody],
    queryFn: async () => {
      const res = await fetch(`${OPENBIRDING_API_URL}/api/v1/hotspots/species/${speciesCode}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(queryBody),
      });
      if (!res.ok) throw new Error("Failed to fetch hotspot rankings");
      return res.json();
    },
    enabled,
    staleTime: 24 * 60 * 60 * 1000,
    refetchOnWindowFocus: false,
    placeholderData: (prev, prevQuery) => (prevQuery?.queryKey[1] === speciesCode ? prev : undefined),
  });

  const items = enabled && !isError ? data?.items || [] : [];
  const hotspots: SpeciesHotspot[] = (locationIds ? items : filterToArea(items, customArea))
    .map((it) => ({
      ...it,
      name: savedNameById.get(it.id) || it.name,
      saved: savedNameById.has(it.id),
      lastSeenDate: lastSeenByLocId[it.id],
    }))
    .sort(sorters[sort]);

  return {
    hotspots,
    lastSeenByLocId,
    personalObs: recentObs.filter((it) => it.isPersonal),
    regionCode,
    citation: data?.citation,
    isLoading: !trip || (recentDays != null && isLoadingObs) || isLoading,
    isLoadingObs,
    isFetching,
    isError,
    refetch,
  };
}
