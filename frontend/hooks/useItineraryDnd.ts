import React from "react";
import {
  closestCenter,
  CollisionDetection,
  DragEndEvent,
  DragOverEvent,
  DragStartEvent,
  MeasuringStrategy,
  PointerSensor,
  pointerWithin,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import { restrictToVerticalAxis } from "@dnd-kit/modifiers";
import { arrayMove } from "@dnd-kit/sortable";
import { Day } from "@birdplan/shared";
import { useTrip } from "hooks/useTrip";
import useTripMutation from "hooks/useTripMutation";
import { densifyItinerary, removeInvalidTravelData } from "lib/itinerary";

type Layout = Record<string, string[]>;

type MoveInput = { fromDayId: string; id: string; toDayId: string; index: number; dayIds: string[] };

export default function useItineraryDnd(tripDays: Day[]) {
  const { trip } = useTrip();
  const dayIds = tripDays.map((it) => it.id);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }));
  const [dayOrder, setDayOrder] = React.useState<string[] | null>(null);
  const [stopLayout, setStopLayout] = React.useState<Layout | null>(null);
  const [activeStop, setActiveStop] = React.useState<{ id: string; fromDayId: string } | null>(null);

  const stops = new Map(tripDays.flatMap((day) => day.locations || []).map((it) => [it.id, it]));
  const serverLayout: Layout = Object.fromEntries(
    tripDays.map((day) => [day.id, (day.locations || []).map((it) => it.id)])
  );
  const layoutIds = stopLayout ? Object.values(stopLayout).flat() : [];
  const isLayoutValid =
    !!stopLayout &&
    dayIds.every((id) => id in stopLayout) &&
    layoutIds.length === stops.size &&
    layoutIds.every((id) => stops.has(id));
  const layout = isLayoutValid ? stopLayout : serverLayout;

  const isDayOrderValid =
    !!dayOrder && dayOrder.length === dayIds.length && dayIds.every((id) => dayOrder.includes(id));
  const orderedDays = isDayOrderValid ? dayOrder.map((id) => tripDays.find((it) => it.id === id)!) : tripDays;
  const days = orderedDays.map((day) => ({ ...day, locations: layout[day.id].map((id) => stops.get(id)!) }));

  const findDayId = (stopId: string) => Object.keys(layout).find((dayId) => layout[dayId].includes(stopId));
  const dayPosition = (dayId: string) => days.findIndex((it) => it.id === dayId);

  const reorderDaysMutation = useTripMutation<{ ids: string[]; dayIds: string[] }, { itinerary: Day[] }>({
    url: `/trips/${trip?._id}/itinerary/reorder-days`,
    method: "PATCH",
    updateCache: (old, input) => {
      const days = densifyItinerary(old.itinerary, input.dayIds);
      return { ...old, itinerary: input.ids.flatMap((id) => days.find((it) => it.id === id) || []) };
    },
    reconcile: (old, response) => ({ ...old, itinerary: response.itinerary }),
  });

  const reorderStopsMutation = useTripMutation<{ dayId: string; ids: string[] }>({
    url: (input) => `/trips/${trip?._id}/itinerary/${input.dayId}/reorder-locations`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      itinerary:
        old.itinerary?.map((it) =>
          it.id === input.dayId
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

  const moveStopMutation = useTripMutation<MoveInput, { itinerary: Day[] }>({
    url: (input) => `/trips/${trip?._id}/itinerary/${input.fromDayId}/move-location`,
    method: "PATCH",
    updateCache: (old, input) => {
      const days = densifyItinerary(old.itinerary, input.dayIds);
      const moved = days.find((it) => it.id === input.fromDayId)?.locations?.find((it) => it.id === input.id);
      if (!moved) return old;
      return {
        ...old,
        itinerary: days.map((day) => {
          const locations = (day.locations || []).filter((it) => it.id !== input.id);
          if (day.id === input.toDayId) locations.splice(input.index, 0, moved);
          return day.id === input.fromDayId || day.id === input.toDayId
            ? { ...day, locations: removeInvalidTravelData(locations) }
            : day;
        }),
      };
    },
    reconcile: (old, response) => ({ ...old, itinerary: response.itinerary }),
  });

  const collisionDetection: CollisionDetection = (args) => {
    const ofType = (type: string) => args.droppableContainers.filter((it) => it.data.current?.type === type);
    if (args.active.data.current?.type !== "stop")
      return closestCenter({ ...args, droppableContainers: ofType("day") });

    const stopHits = pointerWithin({ ...args, droppableContainers: ofType("stop") });
    if (stopHits.length) return stopHits;

    const currentDayId = findDayId(String(args.active.id));
    const dayHits = pointerWithin({ ...args, droppableContainers: ofType("day") });
    if (dayHits.length && dayHits[0].id !== currentDayId) return dayHits;

    const currentStops = currentDayId ? layout[currentDayId] : [];
    return closestCenter({
      ...args,
      droppableContainers: ofType("stop").filter((it) => currentStops.includes(String(it.id))),
    });
  };

  const onDragStart = ({ active }: DragStartEvent) => {
    if (active.data.current?.type !== "stop") return;
    const fromDayId = findDayId(String(active.id));
    if (!fromDayId) return;
    setActiveStop({ id: String(active.id), fromDayId });
    setStopLayout(layout);
  };

  const onDragOver = ({ active, over }: DragOverEvent) => {
    if (active.data.current?.type !== "stop" || !over) return;
    const id = String(active.id);
    const fromDayId = findDayId(id);
    const isOverDay = over.data.current?.type === "day";
    const toDayId = isOverDay ? String(over.id) : findDayId(String(over.id));
    if (!fromDayId || !toDayId || fromDayId === toDayId) return;

    const locationId = stops.get(id)?.locationId;
    if (layout[toDayId].some((it) => stops.get(it)?.locationId === locationId)) return;

    const target = layout[toDayId];
    let index = dayPosition(toDayId) > dayPosition(fromDayId) ? 0 : target.length;
    if (!isOverDay) {
      const translated = active.rect.current.translated;
      const isBelow = !!translated && translated.top > over.rect.top + over.rect.height / 2;
      index = target.indexOf(String(over.id)) + (isBelow ? 1 : 0);
    }

    setStopLayout({
      ...layout,
      [fromDayId]: layout[fromDayId].filter((it) => it !== id),
      [toDayId]: [...target.slice(0, index), id, ...target.slice(index)],
    });
  };

  const onDragEnd = ({ active, over }: DragEndEvent) => {
    const id = String(active.id);

    if (active.data.current?.type !== "stop") {
      if (!over || active.id === over.id) return;
      const ids = days.map((it) => it.id);
      const newIds = arrayMove(ids, ids.indexOf(id), ids.indexOf(String(over.id)));
      setDayOrder(newIds);
      reorderDaysMutation.mutate({ ids: newIds, dayIds }, { onSettled: () => setDayOrder(null) });
      return;
    }

    const fromDayId = activeStop?.fromDayId;
    const toDayId = findDayId(id);
    setActiveStop(null);
    if (!fromDayId || !toDayId) return setStopLayout(null);

    const current = layout[toDayId];
    const overIndex = over ? current.indexOf(String(over.id)) : -1;
    const ids = overIndex >= 0 ? arrayMove(current, current.indexOf(id), overIndex) : current;
    const clearLayout = () => setStopLayout(null);

    if (fromDayId !== toDayId) {
      setStopLayout({ ...layout, [toDayId]: ids });
      moveStopMutation.mutate({ fromDayId, id, toDayId, index: ids.indexOf(id), dayIds }, { onSettled: clearLayout });
    } else if (ids.join() !== serverLayout[toDayId].join()) {
      setStopLayout({ ...layout, [toDayId]: ids });
      reorderStopsMutation.mutate({ dayId: toDayId, ids }, { onSettled: clearLayout });
    } else {
      clearLayout();
    }
  };

  const onDragCancel = () => {
    setActiveStop(null);
    setStopLayout(null);
  };

  return {
    days,
    activeStop: activeStop ? stops.get(activeStop.id) : undefined,
    dndProps: {
      sensors,
      collisionDetection,
      modifiers: [restrictToVerticalAxis],
      measuring: { droppable: { strategy: MeasuringStrategy.Always } },
      onDragStart,
      onDragOver,
      onDragEnd,
      onDragCancel,
    },
  };
}
