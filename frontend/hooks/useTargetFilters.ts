import { useTargetPreferencesStore } from "stores/targetPreferences";

export default function useTargetFilters(tripId?: string) {
  const showStarred = useTargetPreferencesStore((state) => !!tripId && !!state.filtersByTrip[tripId]?.starred);
  const showMutual = useTargetPreferencesStore((state) => !!tripId && !!state.filtersByTrip[tripId]?.mutual);
  const search = useTargetPreferencesStore((state) => (tripId && state.listByTrip[tripId]?.search) || "");
  const page = useTargetPreferencesStore((state) => (tripId && state.listByTrip[tripId]?.page) || 1);
  const setFilters = useTargetPreferencesStore((state) => state.setFilters);
  const setList = useTargetPreferencesStore((state) => state.setList);

  return {
    search,
    showStarred,
    showMutual,
    page,
    setSearch: (value: string) => tripId && setList(tripId, { search: value }),
    setShowStarred: (value: boolean) => tripId && setFilters(tripId, { starred: value }),
    setShowMutual: (value: boolean) => tripId && setFilters(tripId, { mutual: value }),
    setPage: (value: number) => tripId && setList(tripId, { page: value }),
  };
}
