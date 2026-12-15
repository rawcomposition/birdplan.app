import { create } from "zustand";
import { Trip, ParticipantView } from "@birdplan/shared";
import { useLocation } from "react-router-dom";
import { useUser } from "hooks/useUser";
import { useSessionToken } from "lib/sessionToken";
import { HttpError } from "lib/http";
import { formatMonthRange, getTripIdFromPath } from "lib/helpers";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useHotspotFilters, useTripShowAllHotspots } from "stores/hotspotFilterPreferences";
import { useTripMapStore } from "stores/tripMap";

type SetState<T> = T | ((prev: T) => T);

type TripUiState = {
  showSatellite: boolean;
  isPanelOpen: boolean;
  setShowSatellite: (show: SetState<boolean>) => void;
  setPanelOpen: (open: SetState<boolean>) => void;
};

const resolve = <T,>(value: SetState<T>, prev: T): T =>
  typeof value === "function" ? (value as (prev: T) => T)(prev) : value;

const useTripUiStore = create<TripUiState>((set) => ({
  showSatellite: false,
  isPanelOpen: true,
  setShowSatellite: (show) => set((s) => ({ showSatellite: resolve(show, s.showSatellite) })),
  setPanelOpen: (open) => set((s) => ({ isPanelOpen: resolve(open, s.isPanelOpen) })),
}));

export const useTrip = () => {
  const { pathname } = useLocation();
  const id = getTripIdFromPath(pathname);
  const queryClient = useQueryClient();

  const {
    data: trip,
    isFetching,
    isLoading,
    error,
    refetch,
  } = useQuery<Trip>({
    queryKey: [`/trips/${id}`],
    enabled: !!id,
    refetchInterval: 1000 * 60 * 2,
    refetchOnMount: () => queryClient.isMutating() === 0,
    retryOnMount: false,
    retry: (failureCount, err) =>
      !(err instanceof HttpError && (err.status === 404 || err.status === 403)) && failureCount < 1,
  });

  const { user } = useUser();
  const token = useSessionToken();
  const canEdit = !!trip?.viewer;
  const isOwner = !!(user?._id && trip?.ownerId === user._id);

  const { data: participants } = useQuery<ParticipantView[]>({
    queryKey: [`/trips/${id}/participants`],
    enabled: !!id && !!token && !!trip,
  });

  const ui = useTripUiStore();
  const selectedMarkerId = useTripMapStore((s) => s.selectedId);
  const setSelectedMarkerId = useTripMapStore((s) => s.setSelectedId);
  const { hotspotFilters, setHotspotFilters } = useHotspotFilters("trip");
  const { showAllHotspots, setShowAllHotspots } = useTripShowAllHotspots(id);
  const errorStatus = error instanceof HttpError ? error.status : undefined;
  const is404 = !!id && !trip && !isLoading && (errorStatus === 404 || errorStatus === 403);

  const dateRangeLabel = trip?.startMonth && trip?.endMonth ? formatMonthRange(trip.startMonth, trip.endMonth) : "";

  return {
    trip: trip || null,
    isFetching,
    participants: participants || null,
    canEdit,
    isOwner,
    is404,
    selectedMarkerId,
    dateRangeLabel,
    showAllHotspots,
    showSatellite: ui.showSatellite,
    isPanelOpen: ui.isPanelOpen,
    hotspotFilters,
    setSelectedMarkerId,
    setShowAllHotspots,
    setShowSatellite: ui.setShowSatellite,
    setPanelOpen: ui.setPanelOpen,
    setHotspotFilters,
    refetch,
  };
};
