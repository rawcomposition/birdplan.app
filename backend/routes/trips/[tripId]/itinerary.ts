import { Hono } from "hono";
import { HTTPException } from "hono/http-exception";
import { authenticate } from "lib/utils.js";
import { connect, Trip } from "lib/db.js";
import { isTripEditor } from "lib/participants.js";
import { updateDayTravelTimes, densifyItinerary } from "lib/itinerary.js";
import type {
  ItineraryNotesInput,
  MoveLocationInput,
  ReorderLocationsInput,
  ReorderDaysInput,
  RemoveLocationInput,
  AddLocationInput,
  CalcTravelTimeInput,
} from "@birdplan/shared";

const itinerary = new Hono();

itinerary.patch("/reorder-days", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });

  const { ids, dayIds } = await c.req.json<ReorderDaysInput>();

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  const days = densifyItinerary(trip.itinerary, dayIds);
  const isSameSet =
    Array.isArray(ids) && new Set(ids).size === days.length && days.every((it) => ids.includes(it.id));
  if (!isSameSet) throw new HTTPException(400, { message: "ids must match the trip's days" });

  const updatedItinerary = ids.map((id) => days.find((it) => it.id === id)!);
  await Trip.updateOne({ _id: tripId }, { $set: { itinerary: updatedItinerary } });

  return c.json({ itinerary: updatedItinerary });
});

itinerary.patch("/:dayId/move-location", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  const dayId = c.req.param("dayId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });
  if (!dayId) throw new HTTPException(400, { message: "Day ID is required" });

  const { id, toDayId, index, dayIds } = await c.req.json<MoveLocationInput>();
  if (toDayId === dayId) throw new HTTPException(400, { message: "Location is already on that day" });

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  const existingDays = trip.itinerary || [];
  const itinerary = densifyItinerary(existingDays, dayIds);
  const fromDay = itinerary.find((it) => it.id === dayId);
  const toDay = itinerary.find((it) => it.id === toDayId);
  if (!fromDay || !toDay) throw new HTTPException(404, { message: "Day not found" });

  const location = fromDay.locations?.find((it) => it.id === id);
  if (!location) throw new HTTPException(404, { message: "Location not found" });
  if (toDay.locations?.some((it) => it.locationId === location.locationId)) {
    throw new HTTPException(400, { message: "This place is already on that day" });
  }

  const missingDays = itinerary.slice(existingDays.length);
  if (missingDays.some((it) => it.id === toDayId)) {
    await Trip.updateOne(
      { _id: tripId, "itinerary.id": { $nin: missingDays.map((it) => it.id) } },
      { $push: { itinerary: { $each: missingDays } } }
    );
  }

  const movedLocation = { id: location.id, type: location.type, locationId: location.locationId };
  const moved = await Trip.updateOne(
    {
      _id: tripId,
      $and: [
        { itinerary: { $elemMatch: { id: dayId, "locations.id": id } } },
        { itinerary: { $elemMatch: { id: toDayId, "locations.locationId": { $ne: location.locationId } } } },
      ],
    },
    {
      $pull: { "itinerary.$[from].locations": { id } },
      $push: {
        "itinerary.$[to].locations": { $each: [movedLocation], $position: Math.max(0, Math.trunc(index) || 0) },
      },
    },
    { arrayFilters: [{ "from.id": dayId }, { "to.id": toDayId }] }
  );
  if (!moved.modifiedCount) throw new HTTPException(409, { message: "The itinerary changed. Please try again." });

  const movedTrip = await Trip.findById(tripId).lean();
  const movedDays = (movedTrip?.itinerary || []).filter((it) => it.id === dayId || it.id === toDayId);
  const daysWithTravel = await Promise.all(movedDays.map((it) => updateDayTravelTimes(movedTrip as any, it as any)));

  const travelUpdates = daysWithTravel.flatMap((day) =>
    (day.locations || []).map((it) => ({
      updateOne: {
        filter: { _id: tripId },
        update: it.travel
          ? { $set: { "itinerary.$[day].locations.$[loc].travel": it.travel } }
          : { $unset: { "itinerary.$[day].locations.$[loc].travel": "" as const } },
        arrayFilters: [{ "day.id": day.id }, { "loc.id": it.id }],
      },
    }))
  );
  if (travelUpdates.length) await Trip.bulkWrite(travelUpdates);

  const updatedTrip = await Trip.findById(tripId).select("itinerary").lean();

  return c.json({ itinerary: updatedTrip?.itinerary || [] });
});

itinerary.patch("/:dayId/reorder-locations", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  const dayId = c.req.param("dayId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });
  if (!dayId) throw new HTTPException(400, { message: "Day ID is required" });

  const data = await c.req.json<ReorderLocationsInput>();

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  const day = trip.itinerary?.find((it) => it.id === dayId);
  if (!day) throw new HTTPException(404, { message: "Day not found" });

  const currentIds = (day.locations || []).map((it) => it.id);
  const isSameSet =
    data.ids?.length === currentIds.length && currentIds.every((id) => data.ids.includes(id));
  if (!isSameSet) throw new HTTPException(400, { message: "ids must match the day's locations" });

  const updatedDay = {
    ...day,
    locations: data.ids.map((id) => day.locations.find((it) => it.id === id)!),
  };

  const updatedDayWithTravel = await updateDayTravelTimes(trip as any, updatedDay as any);

  await Trip.updateOne(
    { _id: tripId, "itinerary.id": dayId },
    {
      $set: {
        "itinerary.$.locations": updatedDayWithTravel.locations || [],
      },
    }
  );

  return c.json({});
});

itinerary.patch("/:dayId/notes", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  const dayId = c.req.param("dayId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });
  if (!dayId) throw new HTTPException(400, { message: "Day ID is required" });

  const data = await c.req.json<ItineraryNotesInput>();

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  await Trip.updateOne({ _id: tripId, "itinerary.id": dayId }, { $set: { "itinerary.$.notes": data.notes } });

  return c.json({});
});

itinerary.patch("/:dayId/remove-location", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  const dayId = c.req.param("dayId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });
  if (!dayId) throw new HTTPException(400, { message: "Day ID is required" });

  const data = await c.req.json<RemoveLocationInput>();

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  const day = trip.itinerary?.find((it) => it.id === dayId);
  if (!day) throw new HTTPException(404, { message: "Day not found" });

  const updatedDay = await updateDayTravelTimes(
    trip as any,
    {
      ...day,
      locations: day.locations?.filter((it) => it.id !== data.id) || [],
    } as any
  );

  await Trip.updateOne(
    { _id: tripId, "itinerary.id": dayId },
    {
      $set: {
        "itinerary.$.locations": updatedDay.locations || [],
      },
    }
  );

  return c.json({});
});

itinerary.patch("/:dayId/remove-travel-time", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  const dayId = c.req.param("dayId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });
  if (!dayId) throw new HTTPException(400, { message: "Day ID is required" });

  const data = await c.req.json<RemoveLocationInput>();

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  const day = trip.itinerary?.find((it) => it.id === dayId);
  if (!day) throw new HTTPException(404, { message: "Day not found" });

  await Trip.updateOne(
    { _id: tripId, "itinerary.id": dayId, "itinerary.locations.id": data.id },
    {
      $set: {
        "itinerary.$[day].locations.$[loc].travel.isDeleted": true,
      },
    },
    {
      arrayFilters: [{ "day.id": dayId }, { "loc.id": data.id }],
    }
  );

  return c.json({});
});

itinerary.patch("/:dayId/set-notes", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  const dayId = c.req.param("dayId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });
  if (!dayId) throw new HTTPException(400, { message: "Day ID is required" });

  const { notes, dayIds } = await c.req.json<ItineraryNotesInput>();

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  const itinerary = densifyItinerary(trip.itinerary, dayIds);
  const day = itinerary.find((it) => it.id === dayId);
  if (!day) throw new HTTPException(404, { message: "Day not found" });

  const updatedItinerary = itinerary.map((it) => (it.id === dayId ? { ...it, notes } : it));
  await Trip.updateOne({ _id: tripId }, { $set: { itinerary: updatedItinerary } });

  return c.json({ itinerary: updatedItinerary });
});

itinerary.post("/:dayId/add-location", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  const dayId = c.req.param("dayId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });
  if (!dayId) throw new HTTPException(400, { message: "Day ID is required" });

  const { dayIds, ...location } = await c.req.json<AddLocationInput>();

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  const itinerary = densifyItinerary(trip.itinerary, dayIds);
  const day = itinerary.find((it) => it.id === dayId);
  if (!day) throw new HTTPException(404, { message: "Day not found" });

  const updatedDay = await updateDayTravelTimes(
    { ...trip, itinerary } as any,
    {
      ...day,
      locations: [...(day.locations || []), location],
    } as any
  );

  const updatedItinerary = itinerary.map((it) => (it.id === dayId ? updatedDay : it));
  await Trip.updateOne({ _id: tripId }, { $set: { itinerary: updatedItinerary } });

  return c.json({ itinerary: updatedItinerary });
});

itinerary.patch("/:dayId/calc-travel-time", async (c) => {
  const session = await authenticate(c);

  const tripId = c.req.param("tripId");
  const dayId = c.req.param("dayId");
  if (!tripId) throw new HTTPException(400, { message: "Trip ID is required" });
  if (!dayId) throw new HTTPException(400, { message: "Day ID is required" });

  const data = await c.req.json<CalcTravelTimeInput>();

  await connect();
  const [trip, isEditor] = await Promise.all([
    Trip.findById(tripId).lean(),
    isTripEditor(tripId, session.userId),
  ]);
  if (!trip) throw new HTTPException(404, { message: "Trip not found" });
  if (!isEditor) throw new HTTPException(403, { message: "Forbidden" });

  const day = trip.itinerary?.find((it) => it.id === dayId);
  if (!day) throw new HTTPException(404, { message: "Day not found" });

  const updatedDay = {
    ...day,
    locations: day.locations.map((loc) =>
      loc.id === data.id
        ? { ...loc, travel: { ...loc.travel, method: data.method, time: 0, distance: 0, locationId: "" } }
        : loc
    ),
  };

  const updatedDayWithTravel = await updateDayTravelTimes(trip, updatedDay);

  await Trip.updateOne(
    { _id: tripId, "itinerary.id": dayId },
    {
      $set: {
        "itinerary.$.locations": updatedDayWithTravel.locations || [],
      },
    }
  );

  return c.json({});
});

export default itinerary;
