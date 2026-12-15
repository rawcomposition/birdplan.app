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
import useDownloadTargets from "hooks/useDownloadTargets";
import useDownloadGroupLifelist from "hooks/useDownloadGroupLifelist";
import useFetchRecentSpecies from "hooks/useFetchRecentSpecies";
import useTripMutation from "hooks/useTripMutation";
import { useSpeciesImages } from "hooks/useSpeciesImages";
import Icon from "components/Icon";
import LoadingState from "components/LoadingState";
import { Download } from "lucide-react";

const PAGE_SIZE = 100;

export default function TripTargets() {
  const { trip, canEdit } = useTrip();

  const { search, showStarred, showMutual, page, setSearch, setShowStarred, setShowMutual, setPage } = useTargetFilters(
    trip?._id,
  );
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

  const { lifelist } = useTargetView(trip);
  const { isGroup, isMutual } = useMutualTargets(trip);
  const { isGroup: isGroupList, download: downloadGroupList } = useDownloadGroupLifelist(trip);

  const { getSpeciesImg } = useSpeciesImages();
  const { allSpecies, isLoading: loadingRecent } = useFetchRecentSpecies(trip?.customArea ? undefined : trip?.region);
  const recentByCode = new Map((allSpecies ?? []).map((it) => [it.code, it]));
  const regionCode = trip?.region.split(",")[0] || "";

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

  const filteredTargets = targetSpecies?.filter(
    (it) =>
      it.name.toLowerCase().includes(search.toLowerCase()) &&
      (showStarred ? trip?.targetStars?.includes(it.code) : true) &&
      (showMutual && isGroup ? isMutual(it.code) : true),
  );

  const truncatedTargets = filteredTargets?.slice(0, showCount);

  return (
    <TripPanelContent {...scrollRestore}>
      {trip && <title>{`${trip.name} | BirdPlan.app`}</title>}
      {isLoadingTargets && <LoadingState className="py-8" />}
      {!isLoadingTargets && !!trip && (
        <div className="mb-3 flex flex-col gap-3">
          <SearchInput value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Search species" />
          <div className="flex items-center gap-2">
            <div className="flex flex-1 flex-wrap items-center gap-2">
              <FilterChip tone="amber" active={showStarred} onClick={() => setShowStarred(!showStarred)}>
                <Icon
                  name={showStarred ? "star" : "starOutline"}
                  className={showStarred ? "text-star" : "text-muted-foreground"}
                />
                Starred
              </FilterChip>
              {isGroup && (
                <FilterChip
                  tone="emerald"
                  active={showMutual}
                  onClick={() => setShowMutual(!showMutual)}
                  title="Show only targets that everyone in your group still needs"
                >
                  <Icon
                    name={showMutual ? "userFriends" : "userFriendsOutline"}
                    className={showMutual ? "text-success" : "text-muted-foreground"}
                  />
                  Mutual
                </FilterChip>
              )}
              <TargetViewToggle trip={trip} align="left" />
            </div>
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
              <KebabMenuTrigger title="Options" />
            </OptionsMenu>
          </div>
          {!!regionData?.items?.length && (
            <p className="text-xs text-muted-foreground">
              Found <span className="font-semibold text-foreground tabular-nums">{filteredTargets?.length}</span>{" "}
              species
            </p>
          )}
        </div>
      )}
      {targetsError && (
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
      )}
      {!!regionData?.items?.length && !truncatedTargets?.length && (
        <EmptyState
          title="No targets found"
          description={
            showStarred || (showMutual && isGroup) || search
              ? "Try clearing your filters."
              : `It looks like you have already seen all the species in this ${trip?.customArea ? "area" : "region"}.`
          }
        />
      )}
      {!isLoadingTargets && !targetsError && !regionData?.items?.length && (
        <EmptyState title={`No target data available for this ${trip?.customArea ? "area" : "region"}`} />
      )}
      {!!truncatedTargets?.length && (
        <div className="-mx-2 flex flex-col">
          {truncatedTargets.map((it) => (
            <TargetRow
              key={it.code}
              {...it}
              samples={regionData?.samples}
              isMutual={isMutual(it.code)}
              tripId={trip?._id}
              regionCode={regionCode}
              startMonth={trip?.startMonth}
              endMonth={trip?.endMonth}
              canEdit={canEdit}
              isStarred={trip?.targetStars?.includes(it.code)}
              img={getSpeciesImg(it.code)}
              lastReport={recentByCode.get(it.code)}
              loadingRecent={loadingRecent}
              showLastSeen={!trip?.customArea}
              addStar={addStarMutation.mutate}
              removeStar={removeStarMutation.mutate}
            />
          ))}
        </div>
      )}
      {filteredTargets?.length > showCount && (
        <div className="my-4 text-center">
          <Button variant="link" type="button" className="text-sm" onClick={() => setPage(page + 1)}>
            Show {Math.min(filteredTargets.length - showCount, PAGE_SIZE)} more
          </Button>
        </div>
      )}
      {regionData?.citation && (
        <p className="text-muted-foreground/70 text-xs text-center py-4">{regionData.citation}</p>
      )}
    </TripPanelContent>
  );
}
