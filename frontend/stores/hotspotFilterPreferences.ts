import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";

export type HotspotFilters = {
  minChecklists: number;
  minSpecies: number;
};

export type HotspotFilterScope = "explore" | "trip";

export const DEFAULT_HOTSPOT_FILTERS: HotspotFilters = {
  minChecklists: 0,
  minSpecies: 0,
};

export const hasActiveHotspotFilters = ({ minChecklists, minSpecies }: HotspotFilters) =>
  minChecklists !== DEFAULT_HOTSPOT_FILTERS.minChecklists || minSpecies !== DEFAULT_HOTSPOT_FILTERS.minSpecies;

export const matchesHotspotFilters = (
  { checklists = 0, species = 0 }: { checklists?: number; species?: number },
  { minChecklists, minSpecies }: HotspotFilters
) => checklists >= minChecklists && species >= minSpecies;

type HotspotFilterPreferencesState = {
  filters: Record<HotspotFilterScope, HotspotFilters>;
  exploreShowAll: boolean;
  showAllByTrip: Record<string, boolean>;
  setFilters: (scope: HotspotFilterScope, filters: Partial<HotspotFilters>) => void;
  setExploreShowAll: (show: boolean) => void;
  setTripShowAll: (tripId: string, show: boolean) => void;
};

export const useHotspotFilterPreferencesStore = create<HotspotFilterPreferencesState>()(
  persist(
    (set) => ({
      filters: { explore: DEFAULT_HOTSPOT_FILTERS, trip: DEFAULT_HOTSPOT_FILTERS },
      exploreShowAll: true,
      showAllByTrip: {},
      setFilters: (scope, filters) =>
        set((state) => ({ filters: { ...state.filters, [scope]: { ...state.filters[scope], ...filters } } })),
      setExploreShowAll: (exploreShowAll) => set({ exploreShowAll }),
      setTripShowAll: (tripId, show) =>
        set((state) => ({ showAllByTrip: { ...state.showAllByTrip, [tripId]: show } })),
    }),
    {
      name: "hotspot-filter-preferences",
      storage: createJSONStorage(() => localStorage),
      partialize: ({ filters, exploreShowAll, showAllByTrip }) => ({
        filters,
        exploreShowAll,
        showAllByTrip,
      }),
      merge: (persisted, current) => {
        const stored = persisted as Partial<HotspotFilterPreferencesState> | undefined;
        return {
          ...current,
          exploreShowAll: stored?.exploreShowAll ?? current.exploreShowAll,
          showAllByTrip: stored?.showAllByTrip ?? current.showAllByTrip,
          filters: {
            explore: { ...DEFAULT_HOTSPOT_FILTERS, ...stored?.filters?.explore },
            trip: { ...DEFAULT_HOTSPOT_FILTERS, ...stored?.filters?.trip },
          },
        };
      },
    }
  )
);

export const useTripShowAllHotspots = (tripId?: string) => {
  const showAllHotspots = useHotspotFilterPreferencesStore(
    (s) => (tripId ? s.showAllByTrip[tripId] : undefined) ?? true
  );
  const setTripShowAll = useHotspotFilterPreferencesStore((s) => s.setTripShowAll);
  return {
    showAllHotspots,
    setShowAllHotspots: (show: boolean) => {
      if (tripId) setTripShowAll(tripId, show);
    },
  };
};

export const useHotspotFilters = (scope: HotspotFilterScope) => {
  const hotspotFilters = useHotspotFilterPreferencesStore((s) => s.filters[scope]);
  const setFilters = useHotspotFilterPreferencesStore((s) => s.setFilters);
  return {
    hotspotFilters,
    setHotspotFilters: (filters: Partial<HotspotFilters>) => setFilters(scope, filters),
  };
};
