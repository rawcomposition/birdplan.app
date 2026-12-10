import React from "react";
import { LngLat } from "@birdplan/shared";
import { Header, Body, Footer } from "components/Modal";
import { Button } from "components/ui/button";
import EmptyState from "components/EmptyState";
import LoadingState from "components/LoadingState";
import useRegionHotspots from "hooks/useRegionHotspots";
import { MAX_CUSTOM_AREA_POINTS } from "lib/customArea";
import { filterToArea } from "lib/geo";
import { cn } from "lib/utils";
import { useModal } from "stores/modals";

const CustomAreaMap = React.lazy(() => import("components/CustomAreaMap"));

type Props = {
  region: string;
  regionLabel: string;
  initialArea: LngLat[] | null;
  onSave: (area: LngLat[]) => void;
};

export default function CustomArea({ region, regionLabel, initialArea, onSave }: Props) {
  const { close } = useModal();
  const [area, setArea] = React.useState<LngLat[] | null>(initialArea);
  const { data: hotspots, isLoading, isError, refetch } = useRegionHotspots(region, { showLoading: false });

  const total = hotspots?.length ?? 0;
  const insideCount = area && hotspots ? filterToArea(hotspots, area).length : null;

  const problem = !area
    ? null
    : area.length > MAX_CUSTOM_AREA_POINTS
      ? "That outline has too many points. Start over with a simpler shape."
      : insideCount === 0
        ? `No hotspots in ${regionLabel} fall inside this area.`
        : null;

  const canSave = !!area && !problem;

  const handleSave = () => {
    if (!area || !canSave) return;
    onSave(area);
    close();
  };

  return (
    <>
      <Header>{initialArea ? "Edit custom area" : "Draw a custom area"}</Header>
      <p className="px-6 pt-1.5 pr-14 text-sm text-muted-foreground sm:px-7">
        Outline the part of {regionLabel} you plan to bird. Hotspots and targets outside it are left out of this trip.
      </p>
      <Body noPadding className="pt-4">
        <div className="relative h-[min(60vh,600px)] min-h-[320px] w-full border-y bg-muted">
          {isLoading && <LoadingState className="h-full py-0" />}
          {isError && (
            <div className="flex h-full items-center justify-center p-6">
              <EmptyState
                variant="destructive"
                title="Couldn't load hotspots for this region"
                onRetry={() => refetch()}
              />
            </div>
          )}
          {hotspots && total === 0 && (
            <div className="flex h-full items-center justify-center p-6">
              <EmptyState title="No hotspots found for this region" />
            </div>
          )}
          {hotspots && total > 0 && (
            <React.Suspense fallback={<LoadingState className="h-full py-0" />}>
              <CustomAreaMap hotspots={hotspots} initialArea={initialArea} area={area} onAreaChange={setArea} />
            </React.Suspense>
          )}
        </div>
      </Body>
      <Footer>
        <div className="flex w-full flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          <p className={cn("min-w-0 text-sm", problem ? "font-medium text-destructive" : "text-secondary-foreground")}>
            {problem ||
              (insideCount !== null ? (
                <>
                  <span className="font-semibold text-foreground tabular-nums">{insideCount.toLocaleString()}</span> of{" "}
                  <span className="tabular-nums">{total.toLocaleString()}</span> hotspots inside
                </>
              ) : total > 0 ? (
                <>
                  <span className="tabular-nums">{total.toLocaleString()}</span> hotspots in {regionLabel}
                </>
              ) : null)}
          </p>
          <div className="flex shrink-0 items-center justify-end gap-2">
            <Button variant="outline" onClick={close}>
              Cancel
            </Button>
            <Button onClick={handleSave} disabled={!canSave}>
              Use this area
            </Button>
          </div>
        </div>
      </Footer>
    </>
  );
}
