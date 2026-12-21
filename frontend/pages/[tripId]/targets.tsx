import { useTrip } from "hooks/useTrip";
import TripPanelContent from "components/TripPanelContent";
import EmptyState from "components/EmptyState";
import { Button } from "components/ui/button";
import useTargetView from "hooks/useTargetView";
import useTargetFilters from "hooks/useTargetFilters";
import useScrollRestore from "hooks/useScrollRestore";
import useMutualTargets from "hooks/useMutualTargets";
import TargetViewToggle from "components/TargetViewToggle";
import OptionsMenu from "components/OptionsMenu";
import KebabMenuTrigger from "components/KebabMenuTrigger";
import TargetRow from "components/TargetRow";
import SearchInput from "components/SearchInput";
import FilterChip from "components/FilterChip";
import SelectDropdown from "components/SelectDropdown";
import useDownloadTargets from "hooks/useDownloadTargets";
import useDownloadGroupLifelist from "hooks/useDownloadGroupLifelist";
import useFetchRecentSpecies from "hooks/useFetchRecentSpecies";
import useTripMutation from "hooks/useTripMutation";
import { useSpeciesImages } from "hooks/useSpeciesImages";
import Icon from "components/Icon";
import LoadingState from "components/LoadingState";
import { Download } from "lucide-react";
import type { Target } from "@birdplan/shared";
import type { TargetSort } from "stores/targetPreferences";

const PAGE_SIZE = 100;

const SORT_OPTIONS: { value: TargetSort; label: string }[] = [
  { value: "frequency", label: "Frequency" },
  { value: "recent", label: "Last seen" },
  { value: "name", label: "Name" },
];

export default function TripTargets() {
  const { trip, canEdit } = useTrip();

  const {
    search,
    showStarred,
    showMutual,
    page,
    sort: preferredSort,
    setSearch,
    setShowStarred,
    setShowMutual,
    setPage,
    setSort,
  } = useTargetFilters(trip?._id);
  const scrollRestore = useScrollRestore(trip ? `targets-${trip._id}` : undefined);
  const showCount = page * PAGE_SIZE;

  const {
    data: regionData,
    isLoading: isLoadingTargets,
    error: targetsError,
    isAreaTooLarge,
    refetch: refetchTargets,
  } = useDownloadTargets({
    region: trip?.region,
    customArea: trip?.customArea,
    startMonth: trip?.startMonth,
    endMonth: trip?.endMonth,
    enabled: !!trip,
  });

  const { lifelist, view } = useTargetView(trip);
  const { isGroup, isMutual } = useMutualTargets(trip);
  const { isGroup: isGroupList, download: downloadGroupList } = useDownloadGroupLifelist(trip);

  const { getSpeciesImg } = useSpeciesImages();
  const { allSpecies, isLoading: loadingRecent } = useFetchRecentSpecies(trip?.customArea ? undefined : trip?.region);
  const recentByCode = new Map((allSpecies ?? []).map((it) => [it.code, it]));
  const regionCode = trip?.region.split(",")[0] || "";
  const hasLastSeen = !trip?.customArea && (loadingRecent || !!allSpecies);
  const sortOptions = SORT_OPTIONS.filter((it) => it.value !== "recent" || hasLastSeen);
  const sort = preferredSort === "recent" && !hasLastSeen ? "frequency" : preferredSort;

  const addStarMutation = useTripMutation<{ code: string }>({
    url: `/trips/${trip?._id}/targets/add-star`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      targetStars: [...(old.targetStars ?? []), input.code],
    }),
  });

  const removeStarMutation = useTripMutation<{ code: string }>({
    url: `/trips/${trip?._id}/targets/remove-star`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      targetStars: (old.targetStars || []).filter((it) => it !== input.code),
    }),
  });

  const targetSpecies = regionData?.items?.filter((it) => !lifelist.includes(it.code)) || [];

  const matchesFilters = (it: Target) =>
    it.name.toLowerCase().includes(search.toLowerCase()) &&
    (showStarred ? !!trip?.targetStars?.includes(it.code) : true) &&
    (showMutual && isGroup ? isMutual(it.code) : true);

  const compareTargets = (a: Target, b: Target) => {
    if (sort === "name") return a.name.localeCompare(b.name);
    if (sort === "recent") {
      const aDate = recentByCode.get(a.code)?.date ?? "";
      const bDate = recentByCode.get(b.code)?.date ?? "";
      return bDate.localeCompare(aDate);
    }
    return 0;
  };

  const filteredTargets = targetSpecies.filter(matchesFilters).sort(compareTargets);
  const seenMatches = search.trim()
    ? (regionData?.items ?? []).filter((it) => lifelist.includes(it.code) && matchesFilters(it)).sort(compareTargets)
    : [];

  const truncatedTargets = filteredTargets.slice(0, showCount);
  const truncatedSeen = seenMatches.slice(0, showCount - truncatedTargets.length);
  const remainingCount = filteredTargets.length + seenMatches.length - showCount;

  const getSeenLabel = () => {
    if (isGroup && view === "group") return "Seen by everyone";
    if (!trip?.viewer) return "On this trip's life list";
    return trip.viewer.listMode === "custom" ? "On your trip list" : "On your life list";
  };

  const toolbar = !isLoadingTargets && !!trip && (
    <>
      <div className="flex gap-2">
        <SearchInput
          className="flex-1"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder={targetSpecies.length ? `Search ${targetSpecies.length} species` : "Search species"}
        />
        <SelectDropdown value={sort} onChange={setSort} options={sortOptions} label="Sort" variant="toolbar" />
        <OptionsMenu
          items={[
            {
              name: "Download group life list",
              icon: <Download />,
              onClick: downloadGroupList,
              hidden: !isGroupList,
            },
          ]}
          className="min-w-[220px]"
        >
          <KebabMenuTrigger title="Options" size="icon-toolbar" />
        </OptionsMenu>
      </div>
      <div className="flex items-center gap-1.5">
        <TargetViewToggle trip={trip} variant="heading" align="left" className="mr-auto" />
        <FilterChip
          size="sm"
          tone="amber"
          active={showStarred}
          onClick={() => setShowStarred(!showStarred)}
          className="pl-2"
        >
          <Icon
            name={showStarred ? "star" : "starOutline"}
            className={showStarred ? "text-star" : "text-muted-foreground"}
          />
          Starred
        </FilterChip>
        {isGroup && (
          <FilterChip
            size="sm"
            tone="emerald"
            active={showMutual}
            onClick={() => setShowMutual(!showMutual)}
            title="Show only targets that everyone in your group still needs"
            className="pl-2"
          >
            <Icon name={showMutual ? "userFriends" : "userFriendsOutline"} className="text-success" />
            Mutual
          </FilterChip>
        )}
      </div>
    </>
  );

  const renderTarget = (it: Target, seenLabel?: string) => (
    <TargetRow
      key={it.code}
      {...it}
      samples={regionData?.samples}
      isMutual={isMutual(it.code)}
      seenLabel={seenLabel}
      tripId={trip?._id}
      regionCode={regionCode}
      startMonth={trip?.startMonth}
      endMonth={trip?.endMonth}
      canEdit={canEdit}
      isStarred={trip?.targetStars?.includes(it.code)}
      img={getSpeciesImg(it.code)}
      lastReport={recentByCode.get(it.code)}
      loadingRecent={loadingRecent}
      showLastSeen={hasLastSeen}
      addStar={addStarMutation.mutate}
      removeStar={removeStarMutation.mutate}
    />
  );

  return (
    <TripPanelContent {...scrollRestore} toolbar={toolbar} className="p-0">
      {trip && <title>{`${trip.name} | BirdPlan.app`}</title>}
      {isLoadingTargets && <LoadingState className="py-8" />}
      {targetsError && (
        <div className="p-4">
          <EmptyState
            variant="destructive"
            title={isAreaTooLarge ? "Custom area is too large" : "Error loading targets"}
            description={
              isAreaTooLarge
                ? "Targets can't be loaded for an area this big. Make it smaller in trip settings."
                : undefined
            }
            action={
              !isAreaTooLarge && (
                <Button variant="outline-destructive" onClick={() => refetchTargets()}>
                  Try Again
                </Button>
              )
            }
          />
        </div>
      )}
      {!!regionData?.items?.length && !truncatedTargets.length && !truncatedSeen.length && (
        <div className="p-4">
          <EmptyState
            title="No targets found"
            description={
              showStarred || (showMutual && isGroup) || search
                ? "Try clearing your filters."
                : `It looks like you have already seen all the species in this ${trip?.customArea ? "area" : "region"}.`
            }
          />
        </div>
      )}
      {!isLoadingTargets && !targetsError && !regionData?.items?.length && (
        <div className="p-4">
          <EmptyState title={`No target data available for this ${trip?.customArea ? "area" : "region"}`} />
        </div>
      )}
      {!!truncatedTargets.length && (
        <div className="flex flex-col">{truncatedTargets.map((it) => renderTarget(it))}</div>
      )}
      {!!truncatedSeen.length && (
        <section className="flex flex-col">
          <h2 className="px-4 pt-4 pb-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            Already seen
          </h2>
          {truncatedSeen.map((it) => renderTarget(it, getSeenLabel()))}
        </section>
      )}
      {remainingCount > 0 && (
        <div className="my-4 text-center">
          <Button variant="link" type="button" className="text-sm" onClick={() => setPage(page + 1)}>
            Show {Math.min(remainingCount, PAGE_SIZE)} more
          </Button>
        </div>
      )}
      {regionData?.citation && (
        <p className="text-muted-foreground/70 text-xs text-center px-4 py-4">{regionData.citation}</p>
      )}
    </TripPanelContent>
  );
}
