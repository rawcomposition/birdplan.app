import React from "react";
import { useModal } from "stores/modals";
import useFetchSpeciesObs from "hooks/useFetchSpeciesObs";
import useCloseOnOutsideClick from "hooks/useCloseOnOutsideClick";
import toast from "react-hot-toast";
import { useTrip } from "hooks/useTrip";
import SpeciesMapOverlay from "components/SpeciesMapOverlay";
import { Card } from "components/ui/card";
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
  const { open } = useModal();
  const { trip, selectedSpecies, canEdit } = useTrip();
  const handleContainerClick = useCloseOnOutsideClick();
  const { obs, obsLayer } = useFetchSpeciesObs({
    region: trip?.region,
    customArea: trip?.customArea,
    code: selectedSpecies?.code,
  });

  // Filter options
  const { search, showStarred, showMutual, page, setSearch, setShowStarred, setShowMutual, setPage } =
    useTargetFilters(trip?._id);
  const scrollRestore = useScrollRestore(trip ? `targets-${trip._id}` : undefined);
  const showCount = page * PAGE_SIZE;

  // Fetch targets from OpenBirding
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

  // Filter targets
  const filteredTargets = targetSpecies?.filter(
    (it) =>
      it.name.toLowerCase().includes(search.toLowerCase()) &&
      (showStarred ? trip?.targetStars?.includes(it.code) : true) &&
      (showMutual && isGroup ? isMutual(it.code) : true),
  );

  const truncatedTargets = filteredTargets?.slice(0, showCount);

  const obsClick = (id: string) => {
    const observation = obs.find((it) => it.id === id);
    if (!observation) return toast.error("Observation not found");
    if (observation.isPersonal) {
      open("personalLocation", {
        hotspot: observation,
        speciesCode: selectedSpecies?.code,
        speciesName: selectedSpecies?.name,
      });
    } else {
      open("hotspot", {
        hotspot: observation,
        speciesName: selectedSpecies?.name,
      });
    }
  };

  return (
    <>
      {trip && <title>{`${trip.name} | BirdPlan.app`}</title>}
      <div className="h-full overflow-auto w-full" onClick={handleContainerClick} {...scrollRestore}>
        <div className="h-full grow flex sm:relative flex-col w-full">
          <div className="h-full w-full mx-auto max-w-6xl px-2 sm:px-6 py-2 sm:py-4">
            {isLoadingTargets && <LoadingState className="py-8" />}
            {!isLoadingTargets && !!trip && (
              <>
                <div className="flex flex-col sm:flex-row sm:items-center gap-2 sm:gap-3 mb-3 sm:mb-4">
                  <SearchInput
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Search species"
                    className="w-full sm:flex-1 sm:max-w-sm"
                  />
                  <div className="flex items-start gap-2 sm:items-center sm:ml-auto">
                    <div className="flex flex-1 flex-wrap items-center gap-2 sm:gap-3 sm:flex-none">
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
                </div>
                {!!regionData?.items?.length && (
                  <p className="mb-2 sm:mb-3 text-sm text-secondary-foreground">
                    Found <span className="font-semibold text-foreground tabular-nums">{filteredTargets?.length}</span>{" "}
                    species
                  </p>
                )}
              </>
            )}
            {targetsError && (
              <EmptyState
                className="mt-4"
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
                className="mt-4"
                title="No targets found"
                description={
                  showStarred || (showMutual && isGroup) || search
                    ? "Try clearing your filters."
                    : `It looks like you have already seen all the species in this ${trip?.customArea ? "area" : "region"}.`
                }
              />
            )}
            {!isLoadingTargets && !targetsError && !regionData?.items?.length && (
              <EmptyState
                className="mt-4"
                title={`No target data available for this ${trip?.customArea ? "area" : "region"}`}
              />
            )}
            {!!truncatedTargets?.length && (
              <Card className="overflow-hidden">
                <table className="w-full">
                  <thead className="hidden sm:table-header-group bg-muted/50 border-b border-border">
                    <tr>
                      <th className="text-left text-muted-foreground font-semibold uppercase tracking-wide text-[11px] py-2.5 px-4 w-0">
                        #
                      </th>
                      <th className="text-left text-muted-foreground font-semibold uppercase tracking-wide text-[11px] py-2.5 w-[4.3rem] lg:w-20">
                        Image
                      </th>
                      <th className="text-left text-muted-foreground font-semibold uppercase tracking-wide text-[11px] py-2.5">
                        Species
                      </th>
                      <th className="text-left text-muted-foreground font-semibold uppercase tracking-wide text-[11px] py-2.5 w-[150px] md:w-[200px] lg:w-[300px] hidden md:table-cell">
                        Notes
                      </th>
                      <th className="text-left text-muted-foreground font-semibold uppercase tracking-wide text-[11px] py-2.5 md:w-20 lg:w-24">
                        Frequency
                      </th>
                      <th className="text-left text-muted-foreground font-semibold uppercase tracking-wide text-[11px] py-2.5 md:w-32 lg:w-40 hidden md:table-cell">
                        Chart
                      </th>
                      {!trip?.customArea && (
                        <th className="text-left text-muted-foreground font-semibold uppercase tracking-wide text-[11px] py-2.5">
                          Last seen
                        </th>
                      )}
                      <th className="w-0" />
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border/60 [&>tr:first-child>td]:pt-1 [&>tr:last-child>td]:pb-1">
                    {truncatedTargets?.map((it, index) => (
                      <TargetRow
                        key={it.code}
                        {...it}
                        index={index}
                        samples={regionData?.samples}
                        isMutual={isMutual(it.code)}
                        tripId={trip?._id}
                        regionCode={regionCode}
                        startMonth={trip?.startMonth}
                        endMonth={trip?.endMonth}
                        canEdit={canEdit}
                        isStarred={trip?.targetStars?.includes(it.code)}
                        notes={trip?.targetNotes?.[it.code]}
                        img={getSpeciesImg(it.code)}
                        lastReport={recentByCode.get(it.code)}
                        loadingRecent={loadingRecent}
                        showLastSeen={!trip?.customArea}
                        addStar={addStarMutation.mutate}
                        removeStar={removeStarMutation.mutate}
                      />
                    ))}
                  </tbody>
                </table>
              </Card>
            )}

            <div className="my-4 text-center pb-4">
              {filteredTargets?.length > showCount && (
                <Button variant="link" type="button" className="text-sm" onClick={() => setPage(page + 1)}>
                  Show {Math.min(filteredTargets.length - showCount, PAGE_SIZE)} more
                </Button>
              )}
            </div>
            {regionData?.citation && (
              <p className="text-muted-foreground/70 text-xs text-center pb-6 px-4">{regionData.citation}</p>
            )}
          </div>
        </div>
      </div>
      <SpeciesMapOverlay onOutsideClick={handleContainerClick} onHotspotClick={obsClick} obsLayer={obsLayer} />
    </>
  );
}
