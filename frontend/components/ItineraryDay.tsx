import React from "react";
import { Button } from "components/ui/button";
import {
  Combobox,
  ComboboxTrigger,
  ComboboxContent,
  ComboboxInput,
  ComboboxList,
  ComboboxItem,
  ComboboxEmpty,
} from "components/ui/combobox";
import { useTrip } from "hooks/useTrip";
import dayjs from "dayjs";
import { useModal } from "stores/modals";
import useTripMap from "hooks/useTripMap";
import PlaceIcon from "components/PlaceIcon";
import TravelTime from "components/TravelTime";
import InlineNotes from "components/InlineNotes";
import PlaceRow from "components/PlaceRow";
import DragHandle from "components/DragHandle";
import { Plus, Route, X } from "lucide-react";
import useTripMutation from "hooks/useTripMutation";
import { useMutationState } from "@tanstack/react-query";
import { Day } from "@birdplan/shared";
import { formatDistance, formatTime, getGoogleRouteUrl, getLocationImage, nanoId } from "lib/helpers";
import { densifyItinerary, removeInvalidTravelData } from "lib/itinerary";
import { cn } from "lib/utils";
import { closestCenter, DndContext, DragEndEvent, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import { restrictToVerticalAxis } from "@dnd-kit/modifiers";
import { arrayMove, SortableContext, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";

type PropsT = {
  day: Day;
  dayIndex: number;
  dayIds: string[];
  dragHandle?: React.ReactNode;
};

export default function ItineraryDay({ day, dayIndex, dayIds, dragHandle }: PropsT) {
  const { trip, canEdit, isFetching: isFetchingTrip } = useTrip();
  const { open } = useModal();
  const { reveal } = useTripMap();
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }));

  const isAddingLocation = useMutationState({
    filters: { mutationKey: [`/trips/${trip?._id}/itinerary/${day.id}/add-location`] },
    select: (mutation) => mutation?.state.status === "pending",
  })?.some(Boolean);

  const isCalculatingTravelTime = useMutationState({
    filters: { mutationKey: [`/trips/${trip?._id}/itinerary/${day.id}/calc-travel-time`] },
    select: (mutation) => mutation?.state.status === "pending",
  })?.some(Boolean);

  const removeLocationMutation = useTripMutation<{ id: string }>({
    url: `/trips/${trip?._id}/itinerary/${day.id}/remove-location`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      itinerary:
        old.itinerary?.map((it) =>
          it.id === day.id
            ? { ...it, locations: removeInvalidTravelData(it.locations?.filter((loc) => loc.id !== input.id) || []) }
            : it
        ) || [],
    }),
  });

  const reorderMutation = useTripMutation<{ ids: string[] }>({
    url: `/trips/${trip?._id}/itinerary/${day.id}/reorder-locations`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      itinerary:
        old.itinerary?.map((it) =>
          it.id === day.id
            ? {
                ...it,
                locations: removeInvalidTravelData(
                  input.ids.flatMap((id) => it.locations?.find((loc) => loc.id === id) || [])
                ),
              }
            : it
        ) || [],
    }),
  });

  const setNotesMutation = useTripMutation<{ notes: string; dayIds: string[] }, { itinerary: Day[] }>({
    url: `/trips/${trip?._id}/itinerary/${day.id}/set-notes`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      itinerary: densifyItinerary(old.itinerary, input.dayIds).map((it) =>
        it.id === day.id ? { ...it, notes: input.notes } : it
      ),
    }),
    reconcile: (old, response) => ({ ...old, itinerary: response.itinerary }),
  });

  const addLocationMutation = useTripMutation<
    { type: "hotspot" | "marker"; locationId: string; id: string; dayIds: string[] },
    { itinerary: Day[] }
  >({
    url: `/trips/${trip?._id}/itinerary/${day.id}/add-location`,
    method: "POST",
    mutationKey: [`/trips/${trip?._id}/itinerary/${day.id}/add-location`],
    updateCache: (old, input) => ({
      ...old,
      itinerary: densifyItinerary(old.itinerary, input.dayIds).map((it) =>
        it.id === day.id
          ? {
              ...it,
              locations: [...(it.locations || []), { type: input.type, locationId: input.locationId, id: input.id }],
            }
          : it
      ),
    }),
    reconcile: (old, response) => ({ ...old, itinerary: response.itinerary }),
  });

  const serverLocations = day.locations || [];

  const [order, setOrder] = React.useState<string[] | null>(null);

  const orderValid =
    !!order && order.length === serverLocations.length && serverLocations.every((loc) => order.includes(loc.id));
  const locations = orderValid ? order!.map((id) => serverLocations.find((loc) => loc.id === id)!) : serverLocations;

  const handleDragEnd = ({ active, over }: DragEndEvent) => {
    if (!over || active.id === over.id) return;
    const ids = locations.map((it) => it.id);
    const newIds = arrayMove(ids, ids.indexOf(String(active.id)), ids.indexOf(String(over.id)));
    setOrder(newIds);
    reorderMutation.mutate({ ids: newIds });
  };

  const isLoading =
    reorderMutation.isPending ||
    removeLocationMutation.isPending ||
    isCalculatingTravelTime ||
    isAddingLocation ||
    isFetchingTrip;

  const isStructuralPending = isAddingLocation || removeLocationMutation.isPending;
  const dragDisabled = !canEdit || isStructuralPending;

  const date = trip?.startDate ? dayjs(trip.startDate).add(dayIndex, "day").format("ddd, MMM D") : "";
  const { notes } = day;

  const findLocation = (locationId: string) =>
    trip?.hotspots?.find((h) => h.id === locationId) || trip?.markers?.find((m) => m.id === locationId);

  const travelLegs = locations.slice(1).flatMap((it) => (it.travel && !it.travel.isDeleted ? [it.travel] : []));
  const travelTime = travelLegs.reduce((total, it) => total + it.time, 0);
  const travelDistance = travelLegs.reduce((total, it) => total + it.distance, 0);
  const travelSummary = travelTime ? `${formatTime(travelTime)} · ${formatDistance(travelDistance)}` : "";

  const methods = new Set(travelLegs.map((it) => it.method));
  const routeMethod = methods.size === 1 ? [...methods][0] : "driving";
  const routeUrl = getGoogleRouteUrl(
    locations.flatMap(({ locationId }) => {
      const location = findLocation(locationId);
      return location ? [{ lat: location.lat, lng: location.lng }] : [];
    }),
    routeMethod
  );

  const [addOpen, setAddOpen] = React.useState(false);
  const [addQuery, setAddQuery] = React.useState("");

  const addedIds = new Set((locations || []).map((it) => it.locationId));
  const addOptions: AddOption[] = [
    ...(trip?.markers
      .filter((it) => !addedIds.has(it.id))
      .sort((a, b) => a.name.localeCompare(b.name))
      .map((m) => ({ id: m.id, name: m.name, type: "marker" as const, image: getLocationImage(m) })) ?? []),
    ...(trip?.hotspots
      .filter((it) => !addedIds.has(it.id))
      .sort((a, b) => a.name.localeCompare(b.name))
      .map((h) => ({ id: h.id, name: h.name, type: "hotspot" as const, image: getLocationImage(h) })) ?? []),
  ];

  const addOptionsEmpty =
    trip?.hotspots.length || trip?.markers.length ? "No more places to add" : "Save places from the Places tab first";

  return (
    <section className="print:break-inside-avoid">
      <header className="sticky top-0 z-20 flex h-10 items-center gap-2 border-b border-border/70 bg-muted px-4 print:static">
        {dragHandle}
        <h3 className="shrink-0 text-sm font-semibold text-foreground">Day {dayIndex + 1}</h3>
        {date && <span className="truncate text-sm text-muted-foreground">{date}</span>}
        {travelSummary && (
          <span className="ml-auto shrink-0 text-xs text-muted-foreground tabular-nums">{travelSummary}</span>
        )}
        {routeUrl && (
          <Button
            variant="ghost"
            size="icon"
            href={routeUrl}
            target="_blank"
            rel="noreferrer"
            title="View route in Google Maps"
            aria-label="View route in Google Maps"
            className={cn("-mr-2 shrink-0 print:hidden", !travelSummary && "ml-auto")}
          >
            <Route className="size-4" />
          </Button>
        )}
      </header>
      <InlineNotes
        value={notes}
        onSave={(value) => setNotesMutation.mutate({ notes: value, dayIds })}
        canEdit={canEdit}
        placeholder="Add notes for this day"
        className="px-4 py-2"
      />
      {!!locations.length && (
        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          modifiers={[restrictToVerticalAxis]}
          onDragEnd={handleDragEnd}
        >
          <SortableContext
            items={locations.map((it) => it.id)}
            strategy={verticalListSortingStrategy}
            disabled={dragDisabled}
          >
            <ol className="flex flex-col">
              {locations.map(({ locationId, type, id }, index) => {
                const location = findLocation(locationId);

                return (
                  <React.Fragment key={id}>
                    {index !== 0 && (
                      <li>
                        <TravelTime isLoading={isLoading} dayId={day.id} id={id} />
                      </li>
                    )}
                    <SortableLocationRow
                      id={id}
                      locationId={locationId}
                      image={location && getLocationImage(location)}
                      name={location?.name || "Unknown location"}
                      note={location?.notes}
                      showHandle={canEdit && locations.length > 1}
                      disabled={dragDisabled}
                      onClick={
                        location &&
                        (() => {
                          if (type === "hotspot") open("hotspot", { hotspot: location });
                          else open("viewMarker", { markerId: location.id });
                          reveal(location);
                        })
                      }
                      end={
                        canEdit && (
                          <Button
                            variant="ghost"
                            size="icon"
                            aria-label="Remove from day"
                            className="-mr-2 print:hidden"
                            onClick={() => removeLocationMutation.mutate({ id })}
                          >
                            <X className="size-4 text-muted-foreground" />
                          </Button>
                        )
                      }
                    />
                  </React.Fragment>
                );
              })}
            </ol>
          </SortableContext>
        </DndContext>
      )}
      {!canEdit && !locations.length && !notes && (
        <p className="px-4 py-2 text-sm text-muted-foreground">Nothing planned</p>
      )}
      {canEdit && (
        <Combobox<AddOption>
          items={addOptions}
          itemToStringLabel={(option) => option.name}
          autoHighlight
          value={null}
          open={addOpen}
          onOpenChange={(next) => {
            setAddOpen(next);
            if (!next) setAddQuery("");
          }}
          inputValue={addQuery}
          onInputValueChange={setAddQuery}
          onValueChange={(option) => {
            if (!option) return;
            addLocationMutation.mutate({ type: option.type, locationId: option.id, id: nanoId(6), dayIds });
            setAddOpen(false);
          }}
        >
          <ComboboxTrigger className="flex h-10 w-full items-center gap-2.5 px-4 text-sm font-medium text-link transition-colors hover:bg-primary/5 data-popup-open:bg-primary/5 print:hidden">
            <span className="flex w-4.5 shrink-0 justify-center">
              <Plus className="size-4" />
            </span>
            Add place
          </ComboboxTrigger>
          <ComboboxContent className="w-80">
            <ComboboxInput placeholder="Search saved places..." />
            <ComboboxList>
              {(option: AddOption) => (
                <ComboboxItem key={option.id} value={option}>
                  <PlaceIcon image={option.image} />
                  <span className="truncate">{option.name}</span>
                </ComboboxItem>
              )}
            </ComboboxList>
            <ComboboxEmpty>{addOptionsEmpty}</ComboboxEmpty>
          </ComboboxContent>
        </Combobox>
      )}
    </section>
  );
}

type AddOption = {
  id: string;
  name: string;
  type: "hotspot" | "marker";
  image: string;
};

type SortableLocationRowProps = Omit<React.ComponentProps<typeof PlaceRow>, "id" | "start"> & {
  id: string;
  locationId: string;
  showHandle: boolean;
  disabled: boolean;
};

function SortableLocationRow({ id, locationId, showHandle, disabled, ...props }: SortableLocationRowProps) {
  const { attributes, listeners, setNodeRef, setActivatorNodeRef, transform, transition, isDragging } = useSortable({
    id,
    disabled,
    animateLayoutChanges: () => false,
  });

  return (
    <li
      ref={setNodeRef}
      style={{ transform: CSS.Transform.toString(transform), transition }}
      className={cn(isDragging && "relative z-10 bg-card shadow-md")}
    >
      <PlaceRow
        {...props}
        id={locationId}
        divided={false}
        className="scroll-mt-12"
        start={showHandle && <DragHandle ref={setActivatorNodeRef} {...attributes} {...listeners} />}
      />
    </li>
  );
}
