import { useTargetPreferencesStore, type TargetSort } from "stores/targetPreferences";

export default function useTargetFilters(tripId?: string) {
  const showStarred = useTargetPreferencesStore((state) => !!tripId && !!state.filtersByTrip[tripId]?.starred);
  const showMutual = useTargetPreferencesStore((state) => !!tripId && !!state.filtersByTrip[tripId]?.mutual);
  const search = useTargetPreferencesStore((state) => (tripId && state.listByTrip[tripId]?.search) || "");
  const page = useTargetPreferencesStore((state) => (tripId && state.listByTrip[tripId]?.page) || 1);
  const sort = useTargetPreferencesStore((state) => (tripId && state.listByTrip[tripId]?.sort) || "frequency");
  const setFilters = useTargetPreferencesStore((state) => state.setFilters);
  const setList = useTargetPreferencesStore((state) => state.setList);

  return {
    search,
    showStarred,
    showMutual,
    page,
    sort,
    setSearch: (value: string) => tripId && setList(tripId, { search: value }),
    setShowStarred: (value: boolean) => tripId && setFilters(tripId, { starred: value }),
    setShowMutual: (value: boolean) => tripId && setFilters(tripId, { mutual: value }),
    setSort: (value: TargetSort) => tripId && setList(tripId, { sort: value }),
    setPage: (value: number) => tripId && setList(tripId, { page: value }),
  };
}
