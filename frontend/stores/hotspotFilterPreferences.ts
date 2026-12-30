import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";
import { HOTSPOT_TARGET_CUTOFF } from "lib/config";

export type HotspotFilters = {
  minChecklists: number;
  minSpecies: number;
};

export type HotspotFilterScope = "explore" | "trip";

export type PlacesView = "all" | "saved" | "recommended";

export const RECOMMENDED_FREQUENCIES = [5, 10, 20, 30, 50];

export const DEFAULT_RECOMMENDED_FREQUENCY = HOTSPOT_TARGET_CUTOFF;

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
  placesViewByTrip: Record<string, PlacesView>;
  recommendedFrequency: number;
  setFilters: (scope: HotspotFilterScope, filters: Partial<HotspotFilters>) => void;
  setExploreShowAll: (show: boolean) => void;
  setTripPlacesView: (tripId: string, view: PlacesView) => void;
  setRecommendedFrequency: (frequency: number) => void;
};

type LegacyState = { showAllByTrip?: Record<string, boolean> };

const fromLegacyShowAll = (showAllByTrip: Record<string, boolean> = {}): Record<string, PlacesView> =>
  Object.fromEntries(Object.entries(showAllByTrip).map(([tripId, showAll]) => [tripId, showAll ? "all" : "saved"]));

export const useHotspotFilterPreferencesStore = create<HotspotFilterPreferencesState>()(
  persist(
    (set) => ({
      filters: { explore: DEFAULT_HOTSPOT_FILTERS, trip: DEFAULT_HOTSPOT_FILTERS },
      exploreShowAll: true,
      placesViewByTrip: {},
      recommendedFrequency: DEFAULT_RECOMMENDED_FREQUENCY,
      setFilters: (scope, filters) =>
        set((state) => ({ filters: { ...state.filters, [scope]: { ...state.filters[scope], ...filters } } })),
      setExploreShowAll: (exploreShowAll) => set({ exploreShowAll }),
      setTripPlacesView: (tripId, view) =>
        set((state) => ({ placesViewByTrip: { ...state.placesViewByTrip, [tripId]: view } })),
      setRecommendedFrequency: (recommendedFrequency) => set({ recommendedFrequency }),
    }),
    {
      name: "hotspot-filter-preferences",
      storage: createJSONStorage(() => localStorage),
      partialize: ({ filters, exploreShowAll, placesViewByTrip, recommendedFrequency }) => ({
        filters,
        exploreShowAll,
        placesViewByTrip,
        recommendedFrequency,
      }),
      merge: (persisted, current) => {
        const stored = persisted as (Partial<HotspotFilterPreferencesState> & LegacyState) | undefined;
        return {
          ...current,
          exploreShowAll: stored?.exploreShowAll ?? current.exploreShowAll,
          placesViewByTrip: stored?.placesViewByTrip ?? fromLegacyShowAll(stored?.showAllByTrip),
          recommendedFrequency: stored?.recommendedFrequency ?? current.recommendedFrequency,
          filters: {
            explore: { ...DEFAULT_HOTSPOT_FILTERS, ...stored?.filters?.explore },
            trip: { ...DEFAULT_HOTSPOT_FILTERS, ...stored?.filters?.trip },
          },
        };
      },
    }
  )
);

export const useTripPlacesView = (tripId?: string) => {
  const placesView = useHotspotFilterPreferencesStore(
    (s): PlacesView => (tripId ? s.placesViewByTrip[tripId] : undefined) ?? "all"
  );
  const setTripPlacesView = useHotspotFilterPreferencesStore((s) => s.setTripPlacesView);
  return {
    placesView,
    setPlacesView: (view: PlacesView) => {
      if (tripId) setTripPlacesView(tripId, view);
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
