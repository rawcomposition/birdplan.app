import { useTrip } from "hooks/useTrip";
import Icon from "components/Icon";
import { Button } from "components/ui/button";
import { PersonStanding, Car, Bike } from "lucide-react";
import { formatTime, formatDistance, getGoogleRouteUrl } from "lib/helpers";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "components/ui/dropdown-menu";
import useTripMutation from "hooks/useTripMutation";

type Props = {
  dayId: string;
  id: string;
  isLoading: boolean;
};

const METHOD_ICONS = { walking: "walking", driving: "car", cycling: "cycling" } as const;

export default function TravelTime({ dayId, id, isLoading }: Props) {
  const { trip, canEdit } = useTrip();
  const locations = trip?.itinerary?.find((day) => day.id === dayId)?.locations || [];
  const index = locations.findIndex((it) => it.id === id);
  const from = locations[index - 1];
  const to = locations[index];
  const travel = to?.travel && !to.travel.isDeleted ? to.travel : undefined;

  const removeTravelTimeMutation = useTripMutation<{ id: string }>({
    url: `/trips/${trip?._id}/itinerary/${dayId}/remove-travel-time`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      itinerary:
        old.itinerary?.map((it) =>
          it.id === dayId
            ? {
                ...it,
                locations: it.locations?.map((loc) =>
                  loc.id === input.id
                    ? { ...loc, travel: loc.travel ? { ...loc.travel, isDeleted: true } : undefined }
                    : loc
                ),
              }
            : it
        ) || [],
    }),
  });

  const calcTravelTimeMutation = useTripMutation<{ id: string; method: string }>({
    url: `/trips/${trip?._id}/itinerary/${dayId}/calc-travel-time`,
    mutationKey: [`/trips/${trip?._id}/itinerary/${dayId}/calc-travel-time`],
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      itinerary: old.itinerary?.map((it) =>
        it.id === dayId
          ? {
              ...it,
              locations: it.locations?.map((loc) => (loc.id === input.id ? { ...loc, travel: undefined } : loc)),
            }
          : it
      ),
    }),
  });

  const findLocation = (locationId?: string) =>
    trip?.hotspots?.find((h) => h.id === locationId) || trip?.markers?.find((m) => m.id === locationId);
  const routeUrl = getGoogleRouteUrl(
    [findLocation(from?.locationId), findLocation(to?.locationId)].flatMap((it) =>
      it ? [{ lat: it.lat, lng: it.lng }] : []
    ),
    travel?.method
  );

  const travelInfo = travel && (
    <>
      <Icon name={METHOD_ICONS[travel.method]} />
      <span className="font-medium text-secondary-foreground">{formatTime(travel.time)}</span>
      <span>· {formatDistance(travel.distance)}</span>
    </>
  );

  const isCalculating = isLoading && !to?.travel;

  return (
    <div className="group flex h-7 items-center gap-2.5 px-4 text-xs text-muted-foreground">
      <span className="flex w-4.5 shrink-0 justify-center self-stretch">
        <span className="border-l border-dashed border-input" />
      </span>
      {canEdit ? (
        <>
          <DropdownMenu>
            <DropdownMenuTrigger
              disabled={isCalculating}
              className="flex items-center gap-1.5 hover:text-foreground data-popup-open:text-foreground"
            >
              {isCalculating ? "Calculating..." : travelInfo || <span className="print:hidden">Add travel time</span>}
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-32">
              <DropdownMenuItem onClick={() => calcTravelTimeMutation.mutate({ id, method: "walking" })}>
                <PersonStanding /> Walk
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => calcTravelTimeMutation.mutate({ id, method: "driving" })}>
                <Car /> Drive
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => calcTravelTimeMutation.mutate({ id, method: "cycling" })}>
                <Bike /> Bike
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          {travel && (
            <Button
              variant="ghost"
              size="icon"
              aria-label="Remove travel time"
              className="transition-opacity focus-visible:opacity-100 group-hover:opacity-100 sm:opacity-0 print:hidden"
              onClick={() => removeTravelTimeMutation.mutate({ id })}
            >
              <Icon name="xMark" />
            </Button>
          )}
        </>
      ) : (
        travel && (
          <a
            href={routeUrl || undefined}
            target="_blank"
            rel="noreferrer"
            className="flex items-center gap-1.5 hover:text-foreground"
          >
            {travelInfo}
          </a>
        )
      )}
    </div>
  );
}
