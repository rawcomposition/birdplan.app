import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";

export type TargetView = "group" | "personal";
export type TargetPeriod = "trip" | "all";
export type TargetFilters = { starred?: boolean; mutual?: boolean };
export type TargetSort = "frequency" | "recent" | "name";
export type TargetListState = { search?: string; page?: number; sort?: TargetSort };

type TargetPreferencesState = {
  viewByTrip: Record<string, TargetView>;
  period: TargetPeriod;
  filtersByTrip: Record<string, TargetFilters>;
  listByTrip: Record<string, TargetListState>;
  setView: (tripId: string, view: TargetView) => void;
  setPeriod: (period: TargetPeriod) => void;
  setFilters: (tripId: string, filters: TargetFilters) => void;
  setList: (tripId: string, list: TargetListState) => void;
};

export const useTargetPreferencesStore = create<TargetPreferencesState>()(
  persist(
    (set) => ({
      viewByTrip: {},
      period: "all",
      filtersByTrip: {},
      listByTrip: {},
      setView: (tripId, view) => set((state) => ({ viewByTrip: { ...state.viewByTrip, [tripId]: view } })),
      setPeriod: (period) => set({ period }),
      setFilters: (tripId, filters) =>
        set((state) => ({
          filtersByTrip: { ...state.filtersByTrip, [tripId]: { ...state.filtersByTrip[tripId], ...filters } },
        })),
      setList: (tripId, list) =>
        set((state) => ({
          listByTrip: { ...state.listByTrip, [tripId]: { ...state.listByTrip[tripId], ...list } },
        })),
    }),
    {
      name: "target-preferences",
      storage: createJSONStorage(() => localStorage),
      partialize: ({ viewByTrip, period, filtersByTrip }) => ({ viewByTrip, period, filtersByTrip }),
    }
  )
);
