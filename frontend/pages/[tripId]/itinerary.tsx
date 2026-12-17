import React from "react";
import dayjs from "dayjs";
import toast from "react-hot-toast";
import { Button } from "components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "components/ui/card";
import { Input } from "components/ui/input";
import EmptyState from "components/EmptyState";
import { useTrip } from "hooks/useTrip";
import TripPanelContent from "components/TripPanelContent";
import Field from "components/Field";
import OptionsMenu from "components/OptionsMenu";
import KebabMenuTrigger from "components/KebabMenuTrigger";
import DragHandle from "components/DragHandle";
import { CalendarDays, Printer } from "lucide-react";
import useTripMutation from "hooks/useTripMutation";
import ItineraryDay from "components/ItineraryDay";
import { densifyItinerary, getTripDays } from "lib/itinerary";
import { cn } from "lib/utils";
import { Day } from "@birdplan/shared";
import { useIsMutating } from "@tanstack/react-query";
import { closestCenter, DndContext, DragEndEvent, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import { restrictToVerticalAxis } from "@dnd-kit/modifiers";
import { arrayMove, SortableContext, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";

export default function Itinerary() {
  const { trip, canEdit } = useTrip();
  const isDateRange = !!(trip?.startDate && trip?.endDate);
  const tripDays = getTripDays(trip);
  const dayIds = tripDays.map((d) => d.id);
  const [dayOrder, setDayOrder] = React.useState<string[] | null>(null);
  const dayOrderValid =
    !!dayOrder && dayOrder.length === tripDays.length && tripDays.every((d) => dayOrder.includes(d.id));
  const renderDays = dayOrderValid ? dayOrder.map((id) => tripDays.find((d) => d.id === id)!) : tripDays;
  const hasDays = renderDays.length > 0;
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }));
  const isSaving = useIsMutating() > 0;
  const [startDraft, setStartDraft] = React.useState("");
  const [endDraft, setEndDraft] = React.useState("");

  const datesMutation = useTripMutation<{ startDate: string; endDate: string }>({
    url: `/trips/${trip?._id}/dates`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      startDate: input.startDate,
      endDate: input.endDate,
      startMonth: Number(input.startDate.slice(5, 7)),
      endMonth: Number(input.endDate.slice(5, 7)),
    }),
  });

  const reorderDaysMutation = useTripMutation<{ ids: string[]; dayIds: string[] }, { itinerary: Day[] }>({
    url: `/trips/${trip?._id}/itinerary/reorder-days`,
    method: "PATCH",
    updateCache: (old, input) => {
      const days = densifyItinerary(old.itinerary, input.dayIds);
      return { ...old, itinerary: input.ids.flatMap((id) => days.find((it) => it.id === id) || []) };
    },
    reconcile: (old, response) => ({ ...old, itinerary: response.itinerary }),
  });

  const handleDayDragEnd = ({ active, over }: DragEndEvent) => {
    if (!over || active.id === over.id) return;
    const ids = renderDays.map((d) => d.id);
    const newIds = arrayMove(ids, ids.indexOf(String(active.id)), ids.indexOf(String(over.id)));
    setDayOrder(newIds);
    reorderDaysMutation.mutate({ ids: newIds, dayIds }, { onSettled: () => setDayOrder(null) });
  };

  const handleSetDates = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (!startDraft || !endDraft) return toast.error("Please choose start and end dates");
    if (endDraft < startDraft) return toast.error("End date must be on or after the start date");
    datesMutation.mutate({ startDate: startDraft, endDate: endDraft });
  };

  const dateRange =
    trip?.startDate &&
    `${dayjs(trip.startDate).format("MMM D")}${
      trip.endDate ? ` – ${dayjs(trip.endDate).format("MMM D, YYYY")}` : `, ${dayjs(trip.startDate).format("YYYY")}`
    }`;

  const toolbar = hasDays && (
    <div className="flex items-center gap-2">
      <p className="min-w-0 flex-1 truncate px-1 text-sm">
        {dateRange && <span className="font-semibold text-foreground">{dateRange}</span>}
        <span className="text-muted-foreground">
          {dateRange && " · "}
          {renderDays.length} {renderDays.length === 1 ? "day" : "days"}
        </span>
      </p>
      <OptionsMenu
        items={[
          { name: "Print itinerary", icon: <Printer />, onClick: () => window.print() },
          { name: "Change dates", icon: <CalendarDays />, href: `/${trip?._id}/settings`, hidden: !canEdit },
        ]}
      >
        <KebabMenuTrigger title="Options" size="icon-toolbar" />
      </OptionsMenu>
    </div>
  );

  return (
    <TripPanelContent toolbar={toolbar} className="p-0">
      {trip && <title>{`${trip.name} | BirdPlan.app`}</title>}
      <div className="hidden print:mb-6 print:block">
        <h1 className="text-2xl font-bold">{trip?.name}</h1>
        {dateRange && <p className="text-sm text-muted-foreground">{dateRange}</p>}
      </div>
      {canEdit && !isDateRange && (
        <div className="p-4">
          <Card>
            <CardHeader>
              <CardTitle className="text-lg">Set your trip dates</CardTitle>
              <CardDescription>
                Your day-by-day itinerary is built from your travel dates. You can change them anytime in trip settings.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form className="flex flex-wrap items-end gap-3" onSubmit={handleSetDates}>
                <Field label="Start date">
                  <Input
                    type="date"
                    size="sm"
                    name="startDate"
                    value={startDraft}
                    onChange={(e) => setStartDraft(e.target.value)}
                    required
                  />
                </Field>
                <Field label="End date">
                  <Input
                    type="date"
                    size="sm"
                    name="endDate"
                    value={endDraft}
                    onChange={(e) => setEndDraft(e.target.value)}
                    min={startDraft || undefined}
                    required
                  />
                </Field>
                <Button type="submit" size="sm" loading={datesMutation.isPending} loadingText="Saving...">
                  Save dates
                </Button>
              </form>
            </CardContent>
          </Card>
        </div>
      )}
      {!canEdit && !hasDays && (
        <div className="p-4">
          <EmptyState
            title="No itinerary yet"
            description="The trip organizer hasn't planned any days for this trip."
            icon="calendar"
          />
        </div>
      )}
      <DndContext
        sensors={sensors}
        collisionDetection={closestCenter}
        modifiers={[restrictToVerticalAxis]}
        onDragEnd={handleDayDragEnd}
      >
        <SortableContext items={renderDays.map((d) => d.id)} strategy={verticalListSortingStrategy}>
          {renderDays.map((day, index) => (
            <SortableDay
              key={day.id}
              id={day.id}
              showHandle={canEdit && renderDays.length > 1}
              disabled={!canEdit || isSaving}
            >
              {(dragHandle) => <ItineraryDay day={day} dayIndex={index} dayIds={dayIds} dragHandle={dragHandle} />}
            </SortableDay>
          ))}
        </SortableContext>
      </DndContext>
    </TripPanelContent>
  );
}

type SortableDayProps = {
  id: string;
  showHandle: boolean;
  disabled: boolean;
  children: (dragHandle: React.ReactNode) => React.ReactNode;
};

function SortableDay({ id, showHandle, disabled, children }: SortableDayProps) {
  const { attributes, listeners, setNodeRef, setActivatorNodeRef, transform, transition, isDragging } = useSortable({
    id,
    disabled,
    animateLayoutChanges: () => false,
  });

  const dragHandle = showHandle && (
    <DragHandle ref={setActivatorNodeRef} aria-label="Drag to reorder day" {...attributes} {...listeners} />
  );

  return (
    <div
      ref={setNodeRef}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      className={cn(isDragging && "relative z-30 bg-card shadow-lg")}
    >
      {children(dragHandle)}
    </div>
  );
}
