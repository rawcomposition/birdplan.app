import fs from "fs";
import path from "path";
import { DatabaseSync, type SQLInputValue, type StatementSync } from "node:sqlite";
import mongoose, { type Model } from "mongoose";
import {
  connect,
  Trip,
  User,
  Participant,
  IntegrationToken,
  Session,
  OtpCode,
  MagicLink,
  RateLimit,
  Log,
  SavedHotspot,
  HotspotList,
  HiddenHotspot,
} from "lib/db.js";

mongoose.set("autoIndex", false);
mongoose.set("autoCreate", false);

type Doc = Record<string, unknown>;
type Row = Record<string, SQLInputValue>;

const BATCH_SIZE = 500;
const LIST_LIMIT = 50;
const TIMESTAMP_PATTERN = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$/;
const TIMESTAMP_GLOB = "[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z";
const DATE_PATTERN = /^\d{4}-\d{2}-\d{2}$/;

const COLUMNS = {
  users: [
    "id",
    "name",
    "email",
    "photo_url",
    "lifelist",
    "lifelist_updated_at",
    "exceptions",
    "dismissed_notice_id",
    "last_active_at",
    "last_authenticated_at",
    "is_admin",
    "created_at",
    "updated_at",
  ],
  sessions: [
    "id",
    "secret_hash",
    "user_id",
    "last_active_at",
    "expires_at",
    "user_agent",
    "ip",
    "created_at",
    "updated_at",
  ],
  otp_codes: ["id", "email", "code_hash", "expires_at", "attempts", "consumed_at", "ip", "created_at", "updated_at"],
  magic_links: [
    "id",
    "token_hash",
    "user_id",
    "expires_at",
    "consumed_at",
    "created_by_user_id",
    "created_at",
    "updated_at",
  ],
  logs: ["id", "type", "email", "user_id", "ip", "data", "created_at", "updated_at"],
  trips: [
    "id",
    "owner_id",
    "owner_name",
    "is_public",
    "name",
    "region",
    "custom_area",
    "bounds_min_x",
    "bounds_max_x",
    "bounds_min_y",
    "bounds_max_y",
    "itinerary",
    "start_date",
    "end_date",
    "start_month",
    "end_month",
    "img_url",
    "target_stars",
    "target_notes",
    "share_code",
    "share_code_created_at",
    "created_at",
    "updated_at",
  ],
  trip_hotspots: [
    "trip_id",
    "id",
    "name",
    "original_name",
    "lat",
    "lng",
    "notes",
    "species",
    "checklists",
    "deleted_at",
    "favs",
  ],
  trip_markers: [
    "trip_id",
    "id",
    "name",
    "lat",
    "lng",
    "notes",
    "icon",
    "place_id",
    "place_type",
    "osm_type",
    "osm_id",
  ],
  participants: [
    "id",
    "trip_id",
    "status",
    "user_id",
    "email",
    "name",
    "list_mode",
    "lifelist",
    "lifelist_updated_at",
    "is_owner",
    "invite_token",
    "invite_expires_at",
    "created_at",
    "updated_at",
  ],
  integration_tokens: ["id", "trip_id", "type", "last_used_at", "created_at", "updated_at"],
  saved_hotspots: [
    "id",
    "user_id",
    "hotspot_id",
    "name",
    "lat",
    "lng",
    "species",
    "notes",
    "list_ids",
    "deleted_at",
    "created_at",
    "updated_at",
  ],
  hotspot_lists: ["id", "user_id", "name", "last_used_at", "created_at"],
  hidden_hotspots: ["id", "user_id", "hotspot_id", "created_at"],
} as const;

type Table = keyof typeof COLUMNS;
type RowOf<T extends Table> = Record<(typeof COLUMNS)[T][number], SQLInputValue>;

const TABLES = Object.keys(COLUMNS) as Table[];
const REQUIRED_TABLES = [...TABLES, "rate_limits"];
const CLEAR_ORDER = [
  "trip_hotspots",
  "trip_markers",
  "participants",
  "integration_tokens",
  "trips",
  "sessions",
  "magic_links",
  "saved_hotspots",
  "hotspot_lists",
  "hidden_hotspots",
  "users",
  "otp_codes",
  "logs",
  "rate_limits",
];

const HOTSPOT_FIELDS = [
  "id",
  "name",
  "originalName",
  "lat",
  "lng",
  "notes",
  "species",
  "checklists",
  "deletedAt",
  "favs",
];
const FAV_FIELDS = ["name", "code", "range", "percent"];
const MARKER_FIELDS = ["id", "name", "lat", "lng", "notes", "icon", "placeId", "placeType", "osmType", "osmId"];
const DAY_FIELDS = ["id", "notes", "locations"];
const LOCATION_FIELDS = ["id", "type", "locationId", "travel"];
const TRAVEL_FIELDS = ["time", "distance", "method", "locationId", "isDeleted"];

type JsonShape = Record<string, "string" | "string?" | "number?" | "boolean?">;

const DAY_SHAPE: JsonShape = { id: "string", notes: "string?" };
const LOCATION_SHAPE: JsonShape = { id: "string", type: "string", locationId: "string" };
const TRAVEL_SHAPE: JsonShape = {
  time: "number?",
  distance: "number?",
  method: "string?",
  locationId: "string?",
  isDeleted: "boolean?",
};
const FAV_SHAPE: JsonShape = { name: "string?", code: "string?", range: "string?", percent: "number?" };

const now = new Date().toISOString();

const report = {
  read: new Map<string, number>(),
  inserted: new Map<string, number>(),
  skipped: new Map<string, Map<string, number>>(),
  unknownFields: new Map<string, Map<string, { present: number; withValue: number }>>(),
  unparseableDates: new Map<string, string[]>(),
  coercedDates: new Map<string, number>(),
  nonStringIds: new Map<string, string[]>(),
  defaults: new Map<string, number>(),
  missingAsFalse: new Map<string, number>(),
  emptyAsNull: new Map<string, number>(),
  normalized: new Map<string, string[]>(),
  timestampFallbacks: new Map<string, number>(),
  danglingRefs: new Map<string, string[]>(),
  observations: new Map<string, string[]>(),
  duplicates: [] as string[],
  invalid: [] as { table: string; id: string; reason: string }[],
  conflicts: [] as string[],
};

const mongoUserIds = new Set<string>();
const mongoTripIds = new Set<string>();
const insertedUserIds = new Set<string>();
const insertedTripIds = new Set<string>();
const rejectedTripChildren = new Set<string>();
const uniqueKeys = new Map<string, Map<string, string>>();
const statements = new Map<Table, StatementSync>();

class InvalidValue extends Error {}

const bump = (map: Map<string, number>, key: string, by = 1) => map.set(key, (map.get(key) ?? 0) + by);

const collect = (map: Map<string, string[]>, key: string, value: string) => {
  const list = map.get(key);
  if (list) list.push(value);
  else map.set(key, [value]);
};

const skip = (table: string, reason: string, by = 1) => {
  const reasons = report.skipped.get(table) ?? new Map<string, number>();
  report.skipped.set(table, reasons);
  bump(reasons, reason, by);
};

const isObject = (value: unknown): value is Doc =>
  typeof value === "object" && value !== null && !Array.isArray(value) && !(value instanceof Date);

const isObjectId = (value: unknown): value is { toHexString(): string; getTimestamp(): Date } =>
  typeof value === "object" && value !== null && (value as { _bsontype?: string })._bsontype === "ObjectId";

const describe = (value: unknown) => {
  if (value === null) return "null";
  if (Array.isArray(value)) return "an array";
  if (value instanceof Date) return "a date";
  if (isObjectId(value)) return "an ObjectId";
  if (isObject(value)) return "an object";
  return `a ${typeof value}`;
};

const toIso = (value: unknown) => {
  const date =
    value instanceof Date ? value : typeof value === "string" || typeof value === "number" ? new Date(value) : null;
  if (!date || Number.isNaN(date.getTime())) return null;
  const iso = date.toISOString();
  return TIMESTAMP_PATTERN.test(iso) ? iso : null;
};

const elementId = (value: unknown) => {
  if (!isObject(value)) return null;
  if (typeof value.id === "string") return value.id;
  if (isObjectId(value.id)) return value.id.toHexString();
  return null;
};

const hasValue = (value: unknown) => {
  if (value === undefined || value === null || value === "") return false;
  if (Array.isArray(value)) return value.length > 0;
  if (isObject(value)) return Object.keys(value).length > 0;
  return true;
};

const noteUnknownFields = (scope: string, doc: Doc, known: Iterable<string>) => {
  const knownSet = known instanceof Set ? known : new Set(known);
  for (const key of Object.keys(doc)) {
    if (knownSet.has(key)) continue;
    const fields = report.unknownFields.get(scope) ?? new Map<string, { present: number; withValue: number }>();
    report.unknownFields.set(scope, fields);
    const counts = fields.get(key) ?? { present: 0, withValue: 0 };
    fields.set(key, counts);
    counts.present++;
    if (hasValue(doc[key])) counts.withValue++;
  }
};

const knownFields = (model: Model<any>) => new Set(Object.keys(model.schema.paths).map((it) => it.split(".")[0]));

class Reader {
  constructor(
    readonly table: string,
    readonly doc: Doc,
    readonly id: string,
    readonly prefix = ""
  ) {}

  key(field: string) {
    return `${this.table}.${this.prefix}${field}`;
  }

  invalid(field: string, problem: string): never {
    throw new InvalidValue(`${this.prefix}${field} ${problem}`);
  }

  nested(field: string) {
    const value = this.doc[field];
    if (!isObject(value)) this.invalid(field, value == null ? "is missing" : `is ${describe(value)}`);
    return new Reader(this.table, value, this.id, `${this.prefix}${field}.`);
  }

  text(field: string, options: { emptyAsNull?: boolean } = {}) {
    const value = this.doc[field];
    if (value === undefined || value === null) return null;
    if (value === "" && options.emptyAsNull) {
      bump(report.emptyAsNull, this.key(field));
      return null;
    }
    if (typeof value === "string") return value;
    if (isObjectId(value)) {
      collect(report.nonStringIds, this.key(field), this.id);
      return value.toHexString();
    }
    return this.invalid(field, `is ${describe(value)}, expected a string`);
  }

  requiredText(field: string) {
    return this.text(field) ?? this.invalid(field, "is missing");
  }

  number(field: string) {
    const value = this.doc[field];
    if (value === undefined || value === null) return null;
    if (typeof value === "number" && Number.isFinite(value)) return value;
    return this.invalid(field, `is ${describe(value)}, expected a finite number`);
  }

  requiredNumber(field: string) {
    return this.number(field) ?? this.invalid(field, "is missing");
  }

  integer(field: string) {
    const value = this.number(field);
    if (value !== null && !Number.isInteger(value)) this.invalid(field, "is not an integer");
    return value;
  }

  requiredInteger(field: string) {
    return this.integer(field) ?? this.invalid(field, "is missing");
  }

  integerOr(field: string, fallback: number) {
    const value = this.integer(field);
    if (value !== null) return value;
    bump(report.defaults, this.key(field));
    return fallback;
  }

  boolean(field: string, fallback: boolean, filled = report.defaults) {
    const value = this.doc[field];
    if (value === undefined || value === null) {
      bump(filled, this.key(field));
      return fallback ? 1 : 0;
    }
    if (typeof value !== "boolean") this.invalid(field, `is ${describe(value)}, expected a boolean`);
    return value ? 1 : 0;
  }

  choice<T extends string>(field: string, allowed: readonly T[], fallback?: T): T {
    const value = this.doc[field];
    if (value === undefined || value === null) {
      if (fallback === undefined) this.invalid(field, "is missing");
      bump(report.defaults, this.key(field));
      return fallback;
    }
    if (typeof value === "string" && (allowed as readonly string[]).includes(value)) return value as T;
    const shown = typeof value === "string" ? JSON.stringify(value.slice(0, 30)) : describe(value);
    return this.invalid(field, `is ${shown}, expected one of ${allowed.join(", ")}`);
  }

  date(field: string) {
    const value = this.doc[field];
    if (value === undefined || value === null) return null;
    const iso = toIso(value);
    if (iso === null) {
      collect(report.unparseableDates, this.key(field), this.id);
      return null;
    }
    if (!(value instanceof Date)) bump(report.coercedDates, `${this.key(field)} (${typeof value})`);
    return iso;
  }

  requiredDate(field: string) {
    const value = this.doc[field];
    if (value === undefined || value === null) this.invalid(field, "is missing");
    const iso = toIso(value);
    if (iso === null) this.invalid(field, `is ${describe(value)} that is not a valid date`);
    if (!(value instanceof Date)) bump(report.coercedDates, `${this.key(field)} (${typeof value})`);
    return iso;
  }

  stamp(column: string, field: string, other: string | null, related: string[]) {
    const own = this.date(field);
    if (own !== null) return own;
    const otherValue = other ? toIso(this.doc[other]) : null;
    if (otherValue !== null) {
      bump(report.timestampFallbacks, `${this.table}.${column} from ${other}`);
      return otherValue;
    }
    const candidates = related.map((it) => toIso(this.doc[it]));
    if (isObjectId(this.doc._id)) candidates.push(toIso(this.doc._id.getTimestamp()));
    const earliest = candidates.filter((it): it is string => it !== null).sort()[0];
    if (earliest) {
      bump(report.timestampFallbacks, `${this.table}.${column} from earliest related timestamp`);
      return earliest;
    }
    bump(report.timestampFallbacks, `${this.table}.${column} from copy time`);
    return now;
  }

  stringArray(field: string) {
    const value = this.doc[field];
    if (value === undefined || value === null) {
      bump(report.defaults, this.key(field));
      return "[]";
    }
    if (!Array.isArray(value) || value.some((it) => typeof it !== "string")) {
      this.invalid(field, "is not a list of strings");
    }
    return JSON.stringify(value);
  }

  json(field: string) {
    const value = this.doc[field];
    if (value === undefined || value === null) return null;
    return JSON.stringify(value);
  }
}

const docId = (table: string, doc: Doc) => {
  const value = doc._id;
  if (typeof value === "string") return value;
  const id = isObjectId(value) ? value.toHexString() : String(value);
  collect(report.nonStringIds, `${table}._id`, id);
  return id;
};

const pick = (r: Reader, path: string, value: unknown, fields: string[], scope: string): Doc => {
  if (!isObject(value)) r.invalid(path, `is ${describe(value)}, expected an object`);
  noteUnknownFields(scope, value, fields);
  return Object.fromEntries(fields.filter((it) => value[it] !== undefined).map((it) => [it, value[it]]));
};

const checkShape = (r: Reader, path: string, value: unknown, shape: JsonShape) => {
  if (!isObject(value)) return r.invalid(path, `is ${describe(value)}, expected an object`);
  for (const [field, rule] of Object.entries(shape)) {
    const type = rule.replace("?", "");
    const fieldValue = value[field];
    if (fieldValue === undefined || fieldValue === null) {
      if (rule.endsWith("?")) continue;
      r.invalid(`${path}.${field}`, `is ${fieldValue === null ? "null" : "missing"}, expected a ${type}`);
    }
    if (typeof fieldValue !== type) r.invalid(`${path}.${field}`, `is ${describe(fieldValue)}, expected a ${type}`);
  }
  return value;
};

const checkList = (r: Reader, path: string, value: unknown, check: (item: unknown, path: string) => void) => {
  if (!Array.isArray(value)) r.invalid(path, `is ${describe(value)}, expected an array`);
  value.forEach((item, index) => check(item, `${path}[${index}]`));
};

const checkItinerary = (r: Reader, days: unknown) =>
  checkList(r, "itinerary", days, (day, dayPath) => {
    const { locations } = checkShape(r, dayPath, day, DAY_SHAPE);
    if (locations === undefined) return;
    checkList(r, `${dayPath}.locations`, locations, (location, locationPath) => {
      const { travel } = checkShape(r, locationPath, location, LOCATION_SHAPE);
      if (travel !== undefined && travel !== null) checkShape(r, `${locationPath}.travel`, travel, TRAVEL_SHAPE);
    });
  });

const mapItinerary = (r: Reader) => {
  const value = r.doc.itinerary;
  if (value === undefined || value === null) {
    bump(report.defaults, "trips.itinerary");
    return "[]";
  }
  if (!Array.isArray(value)) r.invalid("itinerary", `is ${describe(value)}, expected an array`);
  const days = value.map((day, dayIndex) => {
    const dayPath = `itinerary[${dayIndex}]`;
    const picked = pick(r, dayPath, day, DAY_FIELDS, "trips.itinerary[]");
    const locations = picked.locations ?? [];
    if (!Array.isArray(locations)) r.invalid(`${dayPath}.locations`, `is ${describe(locations)}, expected an array`);
    return {
      ...picked,
      locations: locations.map((location, locationIndex) => {
        const locationPath = `${dayPath}.locations[${locationIndex}]`;
        const pickedLocation = pick(r, locationPath, location, LOCATION_FIELDS, "trips.itinerary[].locations[]");
        if (pickedLocation.travel === undefined || pickedLocation.travel === null) return pickedLocation;
        return {
          ...pickedLocation,
          travel: pick(
            r,
            `${locationPath}.travel`,
            pickedLocation.travel,
            TRAVEL_FIELDS,
            "trips.itinerary[].locations[].travel"
          ),
        };
      }),
    };
  });
  const json = JSON.stringify(days);
  checkItinerary(r, JSON.parse(json));
  return json;
};

const mapCustomArea = (r: Reader) => {
  const value = r.doc.customArea;
  if (value === undefined || value === null) return null;
  const isRing =
    Array.isArray(value) &&
    value.every(
      (point) =>
        Array.isArray(point) && point.length === 2 && point.every((it) => typeof it === "number" && Number.isFinite(it))
    );
  if (!isRing) r.invalid("customArea", "is not a list of [lng, lat] pairs");
  if (value.length < 3) collect(report.observations, "trips.custom_area with fewer than 3 points (copied as is)", r.id);
  return JSON.stringify(value);
};

const mapTargetNotes = (r: Reader) => {
  const value = r.doc.targetNotes;
  if (value === undefined || value === null) {
    bump(report.defaults, "trips.targetNotes");
    return "{}";
  }
  if (!isObject(value) || Object.values(value).some((it) => typeof it !== "string")) {
    r.invalid("targetNotes", "is not a map of strings");
  }
  return JSON.stringify(value);
};

const mapFavs = (r: Reader) => {
  const value = r.doc.favs;
  if (value === undefined || value === null) {
    bump(report.defaults, r.key("favs"));
    return "[]";
  }
  if (!Array.isArray(value)) r.invalid("favs", `is ${describe(value)}, expected an array`);
  const json = JSON.stringify(
    value.map((fav, index) => pick(r, `favs[${index}]`, fav, FAV_FIELDS, "trip_hotspots.favs[]"))
  );
  checkList(r, "favs", JSON.parse(json), (fav, favPath) => checkShape(r, favPath, fav, FAV_SHAPE));
  return json;
};

const userRelated = ["lastActiveAt", "lastAuthenticatedAt", "lifelistUpdatedAt"];

const mapUser = (r: Reader): RowOf<"users"> => {
  const rawEmail = r.requiredText("email");
  const email = rawEmail.trim().toLowerCase();
  if (!email) r.invalid("email", "is empty");
  if (email !== rawEmail) collect(report.normalized, "users.email", r.id);
  return {
    id: r.id,
    name: r.text("name"),
    email,
    photo_url: r.text("photoUrl"),
    lifelist: r.stringArray("lifelist"),
    lifelist_updated_at: r.date("lifelistUpdatedAt"),
    exceptions: r.stringArray("exceptions"),
    dismissed_notice_id: r.text("dismissedNoticeId"),
    last_active_at: r.date("lastActiveAt"),
    last_authenticated_at: r.date("lastAuthenticatedAt"),
    is_admin: r.boolean("isAdmin", false),
    created_at: r.stamp("created_at", "createdAt", "updatedAt", userRelated),
    updated_at: r.stamp("updated_at", "updatedAt", "createdAt", userRelated),
  };
};

const mapSession = (r: Reader): RowOf<"sessions"> => ({
  id: r.id,
  secret_hash: r.requiredText("secretHash"),
  user_id: r.requiredText("userId"),
  last_active_at: r.requiredDate("lastActiveAt"),
  expires_at: r.requiredDate("expiresAt"),
  user_agent: r.text("userAgent"),
  ip: r.text("ip"),
  created_at: r.stamp("created_at", "createdAt", "updatedAt", ["lastActiveAt"]),
  updated_at: r.stamp("updated_at", "updatedAt", "createdAt", ["lastActiveAt"]),
});

const mapOtpCode = (r: Reader): RowOf<"otp_codes"> => ({
  id: r.id,
  email: r.requiredText("email"),
  code_hash: r.requiredText("codeHash"),
  expires_at: r.requiredDate("expiresAt"),
  attempts: r.integerOr("attempts", 0),
  consumed_at: r.date("consumedAt"),
  ip: r.text("ip"),
  created_at: r.stamp("created_at", "createdAt", "updatedAt", ["consumedAt"]),
  updated_at: r.stamp("updated_at", "updatedAt", "createdAt", ["consumedAt"]),
});

const mapMagicLink = (r: Reader): RowOf<"magic_links"> => ({
  id: r.id,
  token_hash: r.requiredText("tokenHash"),
  user_id: r.requiredText("userId"),
  expires_at: r.requiredDate("expiresAt"),
  consumed_at: r.date("consumedAt"),
  created_by_user_id: r.text("createdByUserId"),
  created_at: r.stamp("created_at", "createdAt", "updatedAt", ["consumedAt"]),
  updated_at: r.stamp("updated_at", "updatedAt", "createdAt", ["consumedAt"]),
});

const mapLog = (r: Reader): RowOf<"logs"> => ({
  id: r.id,
  type: r.requiredText("type"),
  email: r.text("email"),
  user_id: r.text("userId"),
  ip: r.text("ip"),
  data: r.json("data"),
  created_at: r.stamp("created_at", "createdAt", "updatedAt", []),
  updated_at: r.stamp("updated_at", "updatedAt", "createdAt", []),
});

const mapTrip = (r: Reader): RowOf<"trips"> => {
  const bounds = r.nested("bounds");
  const startDate = r.text("startDate");
  const endDate = r.text("endDate");
  for (const value of [startDate, endDate]) {
    if (value !== null && !DATE_PATTERN.test(value)) {
      collect(report.observations, "trips.start_date/end_date not YYYY-MM-DD (copied as is)", r.id);
    }
  }
  return {
    id: r.id,
    owner_id: r.requiredText("ownerId"),
    owner_name: r.text("ownerName"),
    is_public: r.boolean("isPublic", false, report.missingAsFalse),
    name: r.requiredText("name"),
    region: r.requiredText("region"),
    custom_area: mapCustomArea(r),
    bounds_min_x: bounds.requiredNumber("minX"),
    bounds_max_x: bounds.requiredNumber("maxX"),
    bounds_min_y: bounds.requiredNumber("minY"),
    bounds_max_y: bounds.requiredNumber("maxY"),
    itinerary: mapItinerary(r),
    start_date: startDate,
    end_date: endDate,
    start_month: r.requiredInteger("startMonth"),
    end_month: r.requiredInteger("endMonth"),
    img_url: r.text("imgUrl"),
    target_stars: r.stringArray("targetStars"),
    target_notes: mapTargetNotes(r),
    share_code: r.text("shareCode", { emptyAsNull: true }),
    share_code_created_at: r.date("shareCodeCreatedAt"),
    created_at: r.stamp("created_at", "createdAt", "updatedAt", ["shareCodeCreatedAt"]),
    updated_at: r.stamp("updated_at", "updatedAt", "createdAt", ["shareCodeCreatedAt"]),
  };
};

const mapHotspot = (tripId: string) => (r: Reader) =>
  ({
    trip_id: tripId,
    id: r.requiredText("id"),
    name: r.requiredText("name"),
    original_name: r.text("originalName"),
    lat: r.requiredNumber("lat"),
    lng: r.requiredNumber("lng"),
    notes: r.text("notes"),
    species: r.integer("species"),
    checklists: r.integer("checklists"),
    deleted_at: r.date("deletedAt"),
    favs: mapFavs(r),
  }) satisfies RowOf<"trip_hotspots">;

const mapMarker = (tripId: string) => (r: Reader) =>
  ({
    trip_id: tripId,
    id: r.requiredText("id"),
    name: r.requiredText("name"),
    lat: r.requiredNumber("lat"),
    lng: r.requiredNumber("lng"),
    notes: r.text("notes"),
    icon: r.text("icon"),
    place_id: r.text("placeId"),
    place_type: r.text("placeType"),
    osm_type: r.text("osmType"),
    osm_id: r.integer("osmId"),
  }) satisfies RowOf<"trip_markers">;

const mapParticipant = (r: Reader): RowOf<"participants"> => {
  const rawEmail = r.text("email", { emptyAsNull: true });
  const email = rawEmail === null ? null : rawEmail.trim().toLowerCase() || null;
  if (rawEmail !== null && email !== rawEmail) collect(report.normalized, "participants.email", r.id);
  const related = ["lifelistUpdatedAt", "inviteExpiresAt"];
  return {
    id: r.id,
    trip_id: r.requiredText("tripId"),
    status: r.choice("status", ["pending", "active"], "active"),
    user_id: r.text("userId", { emptyAsNull: true }),
    email,
    name: r.text("name"),
    list_mode: r.choice("listMode", ["world", "custom"], "world"),
    lifelist: r.stringArray("lifelist"),
    lifelist_updated_at: r.date("lifelistUpdatedAt"),
    is_owner: r.boolean("isOwner", false),
    invite_token: r.text("inviteToken", { emptyAsNull: true }),
    invite_expires_at: r.date("inviteExpiresAt"),
    created_at: r.stamp("created_at", "createdAt", "updatedAt", related),
    updated_at: r.stamp("updated_at", "updatedAt", "createdAt", related),
  };
};

const mapIntegrationToken = (r: Reader): RowOf<"integration_tokens"> => ({
  id: r.id,
  trip_id: r.requiredText("tripId"),
  type: r.choice("type", ["openbirding"]),
  last_used_at: r.date("lastUsedAt"),
  created_at: r.stamp("created_at", "createdAt", "updatedAt", ["lastUsedAt"]),
  updated_at: r.stamp("updated_at", "updatedAt", "createdAt", ["lastUsedAt"]),
});

const mapSavedHotspot = (r: Reader): RowOf<"saved_hotspots"> => ({
  id: r.id,
  user_id: r.requiredText("userId"),
  hotspot_id: r.requiredText("hotspotId"),
  name: r.requiredText("name"),
  lat: r.requiredNumber("lat"),
  lng: r.requiredNumber("lng"),
  species: r.integer("species"),
  notes: r.text("notes"),
  list_ids: r.stringArray("listIds"),
  deleted_at: r.date("deletedAt"),
  created_at: r.stamp("created_at", "createdAt", "updatedAt", ["deletedAt"]),
  updated_at: r.stamp("updated_at", "updatedAt", "createdAt", ["deletedAt"]),
});

const mapHotspotList = (r: Reader): RowOf<"hotspot_lists"> => ({
  id: r.id,
  user_id: r.requiredText("userId"),
  name: r.requiredText("name"),
  last_used_at: r.date("lastUsedAt"),
  created_at: r.stamp("created_at", "createdAt", null, ["lastUsedAt"]),
});

const mapHiddenHotspot = (r: Reader): RowOf<"hidden_hotspots"> => ({
  id: r.id,
  user_id: r.requiredText("userId"),
  hotspot_id: r.requiredText("hotspotId"),
  created_at: r.stamp("created_at", "createdAt", null, []),
});

const mapRow = <R>(table: string, r: Reader, map: (r: Reader) => R) => {
  try {
    return map(r);
  } catch (error) {
    if (!(error instanceof InvalidValue)) throw error;
    report.invalid.push({ table, id: r.id, reason: error.message });
    skip(table, "invalid");
    return null;
  }
};

const claim = (table: string, id: string, keys: [string, SQLInputValue[]][]) => {
  for (const [index, parts] of keys) {
    if (parts.some((it) => it === null)) continue;
    const seen = uniqueKeys.get(index) ?? new Map<string, string>();
    uniqueKeys.set(index, seen);
    const key = JSON.stringify(parts);
    const first = seen.get(key);
    if (first !== undefined) {
      report.conflicts.push(`${index}: ${table} ${first} and ${id} collide`);
      return false;
    }
    seen.set(key, id);
  }
  return true;
};

const insert = (table: Table, row: Row, id: string) => {
  try {
    statements.get(table)!.run(row);
    bump(report.inserted, table);
    return true;
  } catch (error) {
    if ((error as { code?: string }).code !== "ERR_SQLITE_ERROR") throw error;
    report.invalid.push({ table, id, reason: `SQLite rejected it: ${(error as Error).message}` });
    skip(table, "invalid");
    return false;
  }
};

const missingParent = (kind: "user" | "trip", id: SQLInputValue) => {
  const inserted = kind === "user" ? insertedUserIds : insertedTripIds;
  const seen = kind === "user" ? mongoUserIds : mongoTripIds;
  if (typeof id === "string" && inserted.has(id)) return null;
  return typeof id === "string" && seen.has(id) ? `${kind} was skipped` : `${kind} does not exist`;
};

type CollectionPlan<T extends Table> = {
  table: T;
  model: Model<any>;
  map: (r: Reader) => RowOf<T>;
  expires?: boolean;
  parent?: (row: RowOf<T>) => string | null;
  unique?: (row: RowOf<T>) => [string, SQLInputValue[]][];
  seen?: (id: string) => void;
  inserted?: (row: RowOf<T>) => void;
};

const copyCollection = async <T extends Table>(plan: CollectionPlan<T>) => {
  const known = knownFields(plan.model);
  report.read.set(plan.table, 0);
  report.inserted.set(plan.table, 0);
  for await (const raw of plan.model.find().lean().batchSize(BATCH_SIZE).cursor()) {
    const doc = raw as Doc;
    const r = new Reader(plan.table, doc, docId(plan.table, doc));
    bump(report.read, plan.table);
    noteUnknownFields(plan.table, doc, known);
    plan.seen?.(r.id);

    if (plan.expires) {
      const expiresAt = toIso(doc.expiresAt);
      if (expiresAt !== null && expiresAt <= now) {
        skip(plan.table, "expired");
        continue;
      }
    }

    const row = mapRow(plan.table, r, plan.map);
    if (!row) continue;

    const parentProblem = plan.parent?.(row);
    if (parentProblem) {
      skip(plan.table, parentProblem);
      continue;
    }

    if (!claim(plan.table, r.id, [[`${plan.table} primary key`, [r.id]], ...(plan.unique?.(row) ?? [])])) {
      skip(plan.table, "unique conflict");
      continue;
    }

    if (insert(plan.table, row, r.id)) plan.inserted?.(row);
  }
};

const copyTripChildren = (
  table: "trip_hotspots" | "trip_markers",
  tripId: string,
  value: unknown,
  fields: string[],
  map: (r: Reader) => Row,
  tripInserted: boolean
) => {
  if (value !== undefined && value !== null && !Array.isArray(value)) {
    report.invalid.push({ table: "trips", id: tripId, reason: `${table} source array is ${describe(value)}` });
    return;
  }
  const list = (value ?? []) as unknown[];
  bump(report.read, table, list.length);
  if (!tripInserted) {
    if (list.length) skip(table, "trip was skipped", list.length);
    return;
  }

  const seen = new Set<string>();
  const kind = table === "trip_hotspots" ? "hotspot" : "marker";
  list.forEach((element, index) => {
    const id = elementId(element);
    const label = `${tripId}/${id ?? `#${index}`}`;
    if (id !== null && seen.has(id)) {
      report.duplicates.push(`trip ${tripId}: duplicate ${kind} ${id}`);
      skip(table, "duplicate id in trip");
      return;
    }
    if (id !== null) seen.add(id);

    if (!isObject(element)) {
      report.invalid.push({ table, id: label, reason: `entry is ${describe(element)}` });
      skip(table, "invalid");
      rejectedTripChildren.add(`${table}:${label}`);
      return;
    }

    noteUnknownFields(table, element, fields);
    const row = mapRow(table, new Reader(table, element, label), map);
    if (!row || !insert(table, row, label)) rejectedTripChildren.add(`${table}:${label}`);
  });
};

const copyTrips = async () => {
  const known = knownFields(Trip);
  report.read.set("trips", 0);
  report.inserted.set("trips", 0);
  report.inserted.set("trip_hotspots", 0);
  report.inserted.set("trip_markers", 0);
  for await (const raw of Trip.find().lean().batchSize(BATCH_SIZE).cursor()) {
    const doc = raw as Doc;
    const r = new Reader("trips", doc, docId("trips", doc));
    bump(report.read, "trips");
    noteUnknownFields("trips", doc, known);
    mongoTripIds.add(r.id);

    const row = mapRow("trips", r, mapTrip);
    let tripInserted = false;
    if (row) {
      if (
        !claim("trips", r.id, [
          ["trips primary key", [r.id]],
          ["trips_share_code", [row.share_code]],
        ])
      ) {
        skip("trips", "unique conflict");
      } else if (insert("trips", row, r.id)) {
        tripInserted = true;
        insertedTripIds.add(r.id);
        if (!insertedUserIds.has(row.owner_id as string)) {
          collect(report.danglingRefs, "trips.owner_id -> missing user", r.id);
        }
      }
    }

    copyTripChildren("trip_hotspots", r.id, doc.hotspots, HOTSPOT_FIELDS, mapHotspot(r.id), tripInserted);
    copyTripChildren("trip_markers", r.id, doc.markers, MARKER_FIELDS, mapMarker(r.id), tripInserted);
  }
};

const parseArgs = () => {
  const args = process.argv.slice(2);
  const flags = args.filter((it) => it.startsWith("--"));
  const positional = args.filter((it) => !it.startsWith("--"));
  const unknownFlags = flags.filter((it) => it !== "--force" && it !== "--skip-invalid");
  if (positional.length !== 1 || unknownFlags.length) {
    throw new Error("Usage: copy-to-sqlite <path to sqlite file> [--force] [--skip-invalid]");
  }
  return {
    file: path.resolve(process.env.INIT_CWD ?? process.cwd(), positional[0]),
    force: flags.includes("--force"),
    skipInvalid: flags.includes("--skip-invalid"),
  };
};

const openTarget = (file: string, force: boolean) => {
  if (!fs.existsSync(file)) {
    throw new Error(`${file} does not exist. Create it with the API's migrations first.`);
  }
  const db = new DatabaseSync(file, { enableForeignKeyConstraints: true });
  db.exec("PRAGMA foreign_keys = ON");

  const existing = new Set(
    db
      .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
      .all()
      .map((it) => it.name as string)
  );
  const missing = REQUIRED_TABLES.filter((it) => !existing.has(it));
  if (missing.length) throw new Error(`Target is missing tables: ${missing.join(", ")}`);

  const nonEmpty = REQUIRED_TABLES.map((table) => ({ table, count: countRows(db, table) })).filter((it) => it.count);
  if (nonEmpty.length && !force) {
    const list = nonEmpty.map((it) => `${it.table} (${it.count})`).join(", ");
    throw new Error(`Target already has rows in: ${list}. Pass --force to clear them first.`);
  }
  return db;
};

const countRows = (db: DatabaseSync, table: string) =>
  Number(db.prepare(`SELECT COUNT(*) AS count FROM ${table}`).get()!.count);

const prepareStatements = (db: DatabaseSync) => {
  for (const table of TABLES) {
    const columns = COLUMNS[table];
    statements.set(
      table,
      db.prepare(`INSERT INTO ${table} (${columns.join(", ")}) VALUES (${columns.map((it) => `:${it}`).join(", ")})`)
    );
  }
};

const copyAll = async () => {
  await copyCollection({
    table: "users",
    model: User,
    map: mapUser,
    seen: (id) => mongoUserIds.add(id),
    unique: (row) => [["users_email", [row.email]]],
    inserted: (row) => insertedUserIds.add(row.id as string),
  });
  await copyCollection({
    table: "sessions",
    model: Session,
    map: mapSession,
    expires: true,
    parent: (row) => missingParent("user", row.user_id),
  });
  await copyCollection({ table: "otp_codes", model: OtpCode, map: mapOtpCode, expires: true });
  await copyCollection({
    table: "magic_links",
    model: MagicLink,
    map: mapMagicLink,
    expires: true,
    parent: (row) => missingParent("user", row.user_id),
    unique: (row) => [["magic_links_token_hash", [row.token_hash]]],
  });
  await copyCollection({ table: "logs", model: Log, map: mapLog });
  await copyTrips();
  await copyCollection({
    table: "participants",
    model: Participant,
    map: mapParticipant,
    parent: (row) => missingParent("trip", row.trip_id),
    unique: (row) => [
      ["participants_trip_id_user_id", [row.trip_id, row.user_id]],
      ["participants_trip_id_email", [row.trip_id, row.email]],
      ["participants_invite_token", [row.invite_token]],
    ],
    inserted: (row) => {
      if (row.user_id !== null && !insertedUserIds.has(row.user_id as string)) {
        collect(report.danglingRefs, "participants.user_id -> missing user", row.id as string);
      }
    },
  });
  await copyCollection({
    table: "integration_tokens",
    model: IntegrationToken,
    map: mapIntegrationToken,
    parent: (row) => missingParent("trip", row.trip_id),
  });
  await copyCollection({
    table: "saved_hotspots",
    model: SavedHotspot,
    map: mapSavedHotspot,
    parent: (row) => missingParent("user", row.user_id),
    unique: (row) => [["saved_hotspots_user_id_hotspot_id", [row.user_id, row.hotspot_id]]],
  });
  await copyCollection({
    table: "hotspot_lists",
    model: HotspotList,
    map: mapHotspotList,
    parent: (row) => missingParent("user", row.user_id),
  });
  await copyCollection({
    table: "hidden_hotspots",
    model: HiddenHotspot,
    map: mapHiddenHotspot,
    parent: (row) => missingParent("user", row.user_id),
    unique: (row) => [["hidden_hotspots_user_id_hotspot_id", [row.user_id, row.hotspot_id]]],
  });

  const rateLimits = await RateLimit.countDocuments();
  report.read.set("rate_limits", rateLimits);
  report.inserted.set("rate_limits", 0);
  if (rateLimits) skip("rate_limits", "ephemeral, not copied", rateLimits);
};

const formatIds = (ids: string[]) => {
  const shown = ids.slice(0, LIST_LIMIT).join(", ");
  return ids.length > LIST_LIMIT ? `${shown}, ... and ${ids.length - LIST_LIMIT} more` : shown;
};

const printSection = (title: string, lines: string[]) => {
  if (!lines.length) return;
  console.log(`\n${title}`);
  for (const line of lines) console.log(`  ${line}`);
};

const printReport = () => {
  console.log("\nPer table (Mongo -> inserted, skipped):");
  for (const table of [...TABLES, "rate_limits"]) {
    const skipped = report.skipped.get(table);
    const reasons = skipped ? [...skipped].map(([reason, count]) => `${reason} ${count}`).join(", ") : "none";
    console.log(
      `  ${table.padEnd(20)} ${String(report.read.get(table) ?? 0).padStart(7)} -> ${String(report.inserted.get(table) ?? 0).padStart(7)}   skipped: ${reasons}`
    );
  }

  printSection(
    "Unknown fields dropped (not in the current Mongoose schema):",
    [...report.unknownFields].map(
      ([scope, fields]) =>
        `${scope}: ${[...fields]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([field, it]) => `${field} (${it.present} docs, ${it.withValue} non-empty)`)
          .join(", ")}`
    )
  );
  printSection(
    "Duplicate ids within a trip (first kept):",
    report.duplicates
      .slice(0, LIST_LIMIT)
      .concat(report.duplicates.length > LIST_LIMIT ? [`... and ${report.duplicates.length - LIST_LIMIT} more`] : [])
  );
  printSection(
    "References to users that are not in the copy (kept, no foreign key):",
    [...report.danglingRefs].map(([key, ids]) => `${key}: ${ids.length} (${formatIds(ids)})`)
  );
  printSection(
    "Timestamps filled in because the document lacked them:",
    [...report.timestampFallbacks].map(([key, count]) => `${key}: ${count}`)
  );
  printSection(
    "Unparseable dates (stored as NULL):",
    [...report.unparseableDates].map(([key, ids]) => `${key}: ${ids.length} (${formatIds(ids)})`)
  );
  printSection(
    "Dates stored as strings or numbers in Mongo (normalized):",
    [...report.coercedDates].map(([key, count]) => `${key}: ${count}`)
  );
  printSection(
    "Missing fields filled with the Mongoose default:",
    [...report.defaults].map(([key, count]) => `${key}: ${count}`)
  );
  printSection(
    "Missing fields stored as false, as Node read them (lean reads skip the Mongoose default):",
    [...report.missingAsFalse].map(([key, count]) => `${key}: ${count}`)
  );
  printSection(
    "Empty strings stored as NULL:",
    [...report.emptyAsNull].map(([key, count]) => `${key}: ${count}`)
  );
  printSection(
    "Values normalized (trimmed/lowercased):",
    [...report.normalized].map(([key, ids]) => `${key}: ${ids.length} (${formatIds(ids)})`)
  );
  printSection(
    "Non-string ids converted to strings:",
    [...report.nonStringIds].map(([key, ids]) => `${key}: ${ids.length} (${formatIds(ids)})`)
  );
  printSection(
    "Other observations:",
    [...report.observations].map(([key, ids]) => `${key}: ${ids.length} (${formatIds(ids)})`)
  );
  printSection(
    "Invalid documents:",
    report.invalid.map((it) => `${it.table} ${it.id}: ${it.reason}`)
  );
  printSection("Unique conflicts:", report.conflicts);
};

const verify = async (db: DatabaseSync) => {
  const problems: string[] = [];

  for (const table of TABLES) {
    const count = countRows(db, table);
    if (count !== report.inserted.get(table)) {
      problems.push(`${table}: SQLite has ${count} rows, expected ${report.inserted.get(table)}`);
    }
    for (const column of COLUMNS[table].filter((it) => it.endsWith("_at"))) {
      const bad = Number(
        db
          .prepare(`SELECT COUNT(*) AS count FROM ${table} WHERE ${column} IS NOT NULL AND ${column} NOT GLOB ?`)
          .get(TIMESTAMP_GLOB)!.count
      );
      if (bad) problems.push(`${table}.${column}: ${bad} values not in YYYY-MM-DDTHH:MM:SS.mmmZ format`);
    }
  }

  const models: [string, Model<any>][] = [
    ["users", User],
    ["sessions", Session],
    ["otp_codes", OtpCode],
    ["magic_links", MagicLink],
    ["logs", Log],
    ["trips", Trip],
    ["participants", Participant],
    ["integration_tokens", IntegrationToken],
    ["saved_hotspots", SavedHotspot],
    ["hotspot_lists", HotspotList],
    ["hidden_hotspots", HiddenHotspot],
  ];
  for (const [table, model] of models) {
    const count = await model.countDocuments();
    if (count !== report.read.get(table)) {
      problems.push(`${table}: Mongo now has ${count} documents, the copy read ${report.read.get(table)}`);
    }
  }

  const childIds = {
    trip_hotspots: db.prepare("SELECT id FROM trip_hotspots WHERE trip_id = ? ORDER BY seq"),
    trip_markers: db.prepare("SELECT id FROM trip_markers WHERE trip_id = ? ORDER BY seq"),
  };
  let tripsChecked = 0;
  for await (const raw of Trip.find({}, { hotspots: 1, markers: 1 }).lean().batchSize(BATCH_SIZE).cursor()) {
    const doc = raw as Doc;
    const tripId = isObjectId(doc._id) ? doc._id.toHexString() : String(doc._id);
    if (!insertedTripIds.has(tripId)) continue;
    tripsChecked++;
    for (const [table, source] of [
      ["trip_hotspots", doc.hotspots],
      ["trip_markers", doc.markers],
    ] as const) {
      const seen = new Set<string>();
      const expected: string[] = [];
      for (const element of (Array.isArray(source) ? source : []) as unknown[]) {
        const id = elementId(element);
        if (id === null || seen.has(id)) continue;
        seen.add(id);
        if (!rejectedTripChildren.has(`${table}:${tripId}/${id}`)) expected.push(id);
      }
      const actual = childIds[table].all(tripId).map((it) => it.id as string);
      if (expected.length !== actual.length || expected.some((id, index) => actual[index] !== id)) {
        problems.push(
          `trip ${tripId}: ${table} differ (Mongo ${expected.length}, SQLite ${actual.length}, or the order differs)`
        );
      }
    }
  }

  printSection("Verification problems:", problems);
  console.log(
    `\nVerification: ${problems.length ? `${problems.length} problem(s)` : "OK"} (row counts, Mongo counts, timestamp format, hotspot/marker order for ${tripsChecked} trips)`
  );
  return problems.length === 0;
};

const copyToSqlite = async () => {
  const startedAt = Date.now();
  const { file, force, skipInvalid } = parseArgs();
  const db = openTarget(file, force);

  try {
    await connect();
    db.exec("BEGIN IMMEDIATE");
    if (force) {
      for (const table of CLEAR_ORDER) db.exec(`DELETE FROM ${table}`);
    }
    prepareStatements(db);
    await copyAll();

    const foreignKeyProblems = db.prepare("PRAGMA foreign_key_check").all();
    printReport();
    printSection(
      "Foreign key violations:",
      foreignKeyProblems.map((it) => `${it.table} rowid ${it.rowid} -> ${it.parent}`)
    );

    const blocking = [
      report.conflicts.length ? `${report.conflicts.length} unique conflict(s)` : null,
      foreignKeyProblems.length ? `${foreignKeyProblems.length} foreign key violation(s)` : null,
      report.invalid.length && !skipInvalid
        ? `${report.invalid.length} invalid document(s) (pass --skip-invalid to skip them)`
        : null,
    ].filter((it): it is string => it !== null);

    if (blocking.length) {
      db.exec("ROLLBACK");
      console.error(`\nNothing was written: ${blocking.join("; ")}.`);
      process.exitCode = 1;
      return;
    }

    db.exec("COMMIT");
    const copySeconds = ((Date.now() - startedAt) / 1000).toFixed(1);

    const integrity = db
      .prepare("PRAGMA integrity_check")
      .all()
      .map((it) => String(it.integrity_check));
    console.log(`\nIntegrity check: ${integrity.join("; ")}`);

    const verified = await verify(db);
    if (integrity.join() !== "ok" || !verified) process.exitCode = 1;
    console.log(
      `\nCopied to ${file} in ${copySeconds}s (${((Date.now() - startedAt) / 1000).toFixed(1)}s with verification).`
    );
  } finally {
    if (db.isTransaction) db.exec("ROLLBACK");
    db.close();
    await mongoose.disconnect();
  }
};

copyToSqlite().catch((error) => {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
});
