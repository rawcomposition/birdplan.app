import { Day, Trip } from "@birdplan/shared";
import dayjs from "dayjs";

export const getTripDays = (trip?: Trip | null): Day[] => {
  const persisted = trip?.itinerary || [];
  if (!trip?.startDate || !trip?.endDate) return persisted;
  const dayCount = dayjs(trip.endDate).diff(dayjs(trip.startDate), "day") + 1;
  const persistedIds = new Set(persisted.map((it) => it.id));
  const unusedDayId = (index: number) => {
    let id = `${trip._id}-d${index}`;
    while (persistedIds.has(id)) id += "x";
    return id;
  };
  return Array.from({ length: dayCount }, (_, i) => persisted[i] || { id: unusedDayId(i), locations: [] });
};

export const densifyItinerary = (itinerary: Day[] | undefined, dayIds: string[]): Day[] => {
  const existing = itinerary || [];
  const length = Math.max(existing.length, dayIds.length);
  return Array.from({ length }, (_, i) => existing[i] || { id: dayIds[i], locations: [] });
};

export const removeInvalidTravelData = (locations: Day["locations"]) => {
  return (
    locations?.map(({ travel, ...it }, index) => {
      const prev = index > 0 ? locations[index - 1] : null;
      if (!prev || !travel) return it;
      if (travel.locationId !== prev.locationId) return it;
      return { ...it, travel };
    }) || []
  );
};

export const findTripLocation = (trip: Trip | null | undefined, locationId?: string) =>
  trip?.hotspots?.find((it) => it.id === locationId) || trip?.markers?.find((it) => it.id === locationId);
