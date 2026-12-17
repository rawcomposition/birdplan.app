import React from "react";
import { useParams } from "react-router-dom";
import TextareaAutosize from "react-textarea-autosize";
import { useDebounceCallback } from "usehooks-ts";
import { Alert } from "components/ui/alert";
import EmptyState from "components/EmptyState";
import LoadingState from "components/LoadingState";
import { Button } from "components/ui/button";
import { inputVariants } from "components/ui/input";
import TripPanelContent from "components/TripPanelContent";
import MonthlyFrequencyChart from "components/MonthlyFrequencyChart";
import SpeciesHeader from "components/SpeciesHeader";
import SpeciesPhoto from "components/SpeciesPhoto";
import SpeciesHotspotToolbar from "components/SpeciesHotspotToolbar";
import SpeciesHotspotList from "components/SpeciesHotspotList";
import { useTrip } from "hooks/useTrip";
import useMutualTargets from "hooks/useMutualTargets";
import { useModal } from "stores/modals";
import useTripMap from "hooks/useTripMap";
import useDownloadTargets from "hooks/useDownloadTargets";
import useSpeciesHotspots from "hooks/useSpeciesHotspots";
import useTripMutation from "hooks/useTripMutation";
import { formatFrequency } from "lib/helpers";
import { cn } from "lib/utils";
import { hasActiveSpeciesHotspotFilters, useSpeciesHotspotPreferences } from "stores/speciesHotspotPreferences";

export default function SpeciesDetail() {
  const { speciesCode = "" } = useParams();
  const { trip, canEdit, dateRangeLabel } = useTrip();
  const { isMutual } = useMutualTargets(trip);
  const { open } = useModal();
  const { reveal } = useTripMap();

  const preferences = useSpeciesHotspotPreferences();
  const { scope, clearFilters } = preferences;

  const { data: regionData } = useDownloadTargets({
    region: trip?.region,
    customArea: trip?.customArea,
    startMonth: trip?.startMonth,
    endMonth: trip?.endMonth,
    enabled: !!trip,
  });

  const target = regionData?.items?.find((it) => it.code === speciesCode);
  const speciesName = target?.name || "";

  const setNotesMutation = useTripMutation<{ code: string; notes: string }>({
    url: `/trips/${trip?._id}/targets/set-notes`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      targetNotes: { ...(old.targetNotes || {}), [input.code]: input.notes },
    }),
  });

  const { hotspots, regionCode, citation, isLoading, isLoadingObs, isFetching, isError, refetch } =
    useSpeciesHotspots(speciesCode);

  const canMutate = canEdit && !!target;

  const persistedNotes = trip?.targetNotes?.[speciesCode] || "";
  const notesKey = `${trip?._id}|${speciesCode}`;
  const [tempNotes, setTempNotes] = React.useState(persistedNotes);
  const [seededKey, setSeededKey] = React.useState(notesKey);

  if (notesKey !== seededKey) {
    setSeededKey(notesKey);
    setTempNotes(persistedNotes);
  }

  const saveNotes = React.useCallback(
    (notes: string) => {
      if (!canMutate || !speciesCode || notes === persistedNotes) return;
      setNotesMutation.mutate({ code: speciesCode, notes });
    },
    [canMutate, persistedNotes, setNotesMutation, speciesCode],
  );

  const debouncedSaveNotes = useDebounceCallback(saveNotes, 1500);

  const handleNotesChange = (e: React.ChangeEvent<HTMLTextAreaElement>) => {
    const nextNotes = e.target.value;
    setTempNotes(nextNotes);
    debouncedSaveNotes(nextNotes);
  };

  const handleNotesBlur = (e: React.FocusEvent<HTMLTextAreaElement>) => {
    const nextNotes = e.target.value;
    debouncedSaveNotes.cancel();
    saveNotes(nextNotes);
  };

  const monthly =
    target?.obs && regionData?.samples
      ? target.obs.map((o, i) => {
          const s = regionData.samples[i] || 0;
          return s > 0 ? Math.round((o / s) * 1000) / 10 : 0;
        })
      : Array(12).fill(0);

  const handleHotspotClick = (id: string) => {
    const hotspot = trip?.hotspots.find((it) => it.id === id) || hotspots.find((it) => it.id === id);
    if (!hotspot) return;
    open("hotspot", {
      hotspot,
      species: { code: speciesCode, name: speciesName || speciesCode },
    });
    reveal(hotspot);
  };

  return (
    <>
      {trip && speciesName && <title>{`${speciesName} | ${trip.name} | BirdPlan.app`}</title>}
      <TripPanelContent
        className="p-0"
        toolbar={
          <SpeciesHeader
            name={speciesName || speciesCode}
            code={speciesCode}
            scientificName={target?.sciName}
            mutual={isMutual(speciesCode)}
          />
        }
      >
        <SpeciesPhoto code={speciesCode} name={speciesName || speciesCode} />

        <div className="flex flex-col gap-4 border-b border-border p-4">
          {!target && regionData?.items && (
            <Alert variant="warning">Species not found in this {trip?.customArea ? "area" : "region"}&apos;s targets.</Alert>
          )}
          {target && (
            <div>
              <div className="mb-2 flex items-baseline justify-between gap-2 text-sm">
                <h2 className="font-semibold text-foreground">Frequency</h2>
                <span className="text-muted-foreground">
                  {dateRangeLabel}{" "}
                  <span className="font-bold tabular-nums text-foreground">{formatFrequency(target.frequency)}%</span>
                </span>
              </div>
              <MonthlyFrequencyChart
                monthly={monthly}
                startMonth={trip?.startMonth}
                endMonth={trip?.endMonth}
                className="h-20"
              />
            </div>
          )}
          {(canMutate || tempNotes) && (
            <TextareaAutosize
              aria-label="Notes"
              placeholder="Add notes about this species..."
              value={tempNotes}
              onChange={handleNotesChange}
              onBlur={handleNotesBlur}
              readOnly={!canMutate}
              minRows={1}
              maxRows={10}
              className={cn(inputVariants({ size: "sm" }), "block h-auto resize-none")}
            />
          )}
        </div>

        <div className="min-h-full">
          <SpeciesHotspotToolbar className="sticky top-0 z-10" />

          {hotspots.length > 0 && !isLoading ? (
            <SpeciesHotspotList
              hotspots={hotspots}
              regionCode={regionCode}
              onSelect={handleHotspotClick}
              loading={isFetching}
              loadingLastSeen={isLoadingObs}
            />
          ) : (
            <div className="p-4">
              {isLoading ? (
                <LoadingState label="Loading hotspot rankings…" className="py-4" />
              ) : scope === "saved" && !trip?.hotspots.length ? (
                <EmptyState
                  icon="mapFlatPin"
                  title="No saved hotspots yet"
                  description="Switch to All to see the top hotspots for this species."
                />
              ) : isError ? (
                <EmptyState
                  variant="destructive"
                  title="Failed to load hotspot rankings"
                  onRetry={() => refetch()}
                />
              ) : hasActiveSpeciesHotspotFilters(preferences) ? (
                <EmptyState
                  title="No hotspots match your filters"
                  action={
                    <Button variant="outline" size="sm" onClick={clearFilters}>
                      Clear filters
                    </Button>
                  }
                />
              ) : (
                <EmptyState title={`No ${scope === "saved" ? "saved hotspots" : "hotspots"} have this species.`} />
              )}
            </div>
          )}

          {citation && <p className="px-4 py-4 text-center text-xs text-muted-foreground/70">{citation}</p>}
        </div>
      </TripPanelContent>
    </>
  );
}
