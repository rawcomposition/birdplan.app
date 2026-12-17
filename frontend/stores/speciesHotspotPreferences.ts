import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";

export type SpeciesHotspotScope = "saved" | "all";
export type SpeciesHotspotSort = "best" | "freq";

type SpeciesHotspotFilters = {
  minObservations: number;
  recentDays: number | null;
};

const DEFAULT_FILTERS: SpeciesHotspotFilters = { minObservations: 1, recentDays: null };

export const hasActiveSpeciesHotspotFilters = ({ minObservations, recentDays }: SpeciesHotspotFilters) =>
  minObservations !== DEFAULT_FILTERS.minObservations || recentDays !== DEFAULT_FILTERS.recentDays;

type SpeciesHotspotPreferencesState = SpeciesHotspotFilters & {
  scope: SpeciesHotspotScope;
  sort: SpeciesHotspotSort;
  setScope: (scope: SpeciesHotspotScope) => void;
  setSort: (sort: SpeciesHotspotSort) => void;
  setMinObservations: (minObservations: number) => void;
  setRecentDays: (recentDays: number | null) => void;
  clearFilters: () => void;
};

export const useSpeciesHotspotPreferences = create<SpeciesHotspotPreferencesState>()(
  persist(
    (set) => ({
      scope: "all",
      sort: "best",
      ...DEFAULT_FILTERS,
      setScope: (scope) => set({ scope }),
      setSort: (sort) => set({ sort }),
      setMinObservations: (minObservations) => set({ minObservations }),
      setRecentDays: (recentDays) => set({ recentDays }),
      clearFilters: () => set(DEFAULT_FILTERS),
    }),
    {
      name: "species-hotspot-preferences",
      storage: createJSONStorage(() => localStorage),
      partialize: ({ scope, sort, minObservations, recentDays }) => ({ scope, sort, minObservations, recentDays }),
    }
  )
);
