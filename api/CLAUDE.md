# API (Rust)

axum 0.8 + sqlx 0.9 (SQLite) in one binary, `birdplan-api`. It replaced the Node API (Hono + Mongoose on MongoDB) on 21 December 2026 as a drop-in: same paths, status codes, messages and JSON shapes, verified by diffing old vs new responses on the same data. That is why several helpers and rules below reproduce JS, Hono and Mongoose behaviour; the frontend and its offline cache depend on those shapes. The Node code is in git history, last present in commit `277b7c4`. Paths below are relative to `api/`.

## Commands

cargo may not be on PATH: `export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$HOME/.cargo/bin:$PATH"`.

```bash
cargo run                       # serve on PORT (default 5100)
cargo run -- migrate            # apply migrations to DATABASE_PATH and exit
cargo run -- check              # load every trip, participant and user row in DATABASE_PATH; non-zero exit if any cannot be read
cargo test                      # unit tests (also writes ts-rs bindings, but not the index)
cargo fmt && cargo clippy --all-targets   # must be warning-free
npm run dev:api                 # from the repo root
npm run generate-types          # from the repo root: rewrites ../shared/generated (see TypeScript types)
```

- `DATABASE_PATH` defaults to `data/birdplan.db`. Migrations run at startup.
- `.env` holds `CORS_ORIGINS`, `FRONTEND_URL`, `RESEND_API_KEY`, `MAPBOX_SERVER_KEY`, `DEEPL_KEY`, `EBIRD_API_KEY`, `OPENBIRDING_API_URL`, `NTFY_TOPIC`, `TURNSTILE_SECRET_KEY`, `S3_*`, `NODE_ENV` and `PORT`, plus the `LITESTREAM_*` values `npm run db:pull` needs (see `DEPLOY.md`). The sqlx macros also read `.env` at compile time, so every line must parse with dotenvy (quote values containing spaces) and it must not set `DATABASE_URL`.

### sqlx offline data

Queries use the compile-time checked macros (`query!`, `query_as!`, `query_scalar!`). Builds without `DATABASE_URL` use the committed `.sqlx/` folder. When you add or change a query:

```bash
rm -f data/schema.db && cat migrations/*.sql | sqlite3 data/schema.db   # schema-only dev DB
export DATABASE_URL=sqlite:data/schema.db
cargo build                                   # macros check against the dev DB
cargo sqlx prepare -- --all-targets           # rewrite .sqlx (needs: cargo install sqlx-cli --no-default-features --features sqlite,rustls)
```

Rebuild `schema.db` after any migration change. Commit `.sqlx/` with the query change.

## Module map

- `main.rs` CLI (`serve` default, `migrate`, `check` in `check.rs`), startup, graceful shutdown with a drain deadline; logs go to stderr, with ANSI colours only when it is a terminal. `config.rs` env config plus constants (`rate_limits::*`, TTLs). `state.rs` `AppState { config, db, http, storage }`, shared as `SharedState = Arc<AppState>`.
- `error.rs` `AppError`/`AppResult`. `AppError::new(status, msg)` and the helpers `bad_request`, `unauthorized`, `forbidden`, `not_found`, `too_many_requests` render `{"message": msg}`. Anything converted with `?` (sqlx, reqwest, serde_json, io) becomes a logged 500 with the generic message; reqwest errors are logged without their URL because eBird and Mapbox URLs carry keys. Never log a request URL yourself.
- `http.rs` `JsonBody<T>` (request body), `parse_json(&bytes)` (same rules, for bodies parsed after an access check): invalid JSON and a `null` body are 500s as in Hono; for a struct `T` an array, string, number or boolean body reads as `{}` (JS destructuring gives `undefined` fields), so the handler's own validation answers; `JsonBody<Value>` stays raw. `query_param` (first value, like `c.req.query(key)`), `ClientIp`, `UserAgent`, `empty()` (`{}`), CORS (Hono `cors()` semantics), 404 fallback. `run_to_completion` (a layer in `routes/mod.rs`) runs each handler in its own task, so a client disconnect does not cancel it halfway through its writes and a panic becomes a 500. `outbound_client()` builds every `reqwest` client with the connect and total timeouts from `config.rs`; never use `reqwest::Client::new()` outside tests.
- `auth.rs` extractors: `Auth(session)` requires a session, `MaybeAuth` makes it optional (`.user_id()`, `.require()` for a 401 after the body is parsed).
- `js.rs` JS and Mongoose semantics for untyped input: `truthy`, `to_string` (`String(v)`), `primitive_to_string`, `trim`/`is_whitespace` (`String.prototype.trim`), `string_to_number`/`to_number` (`Number(v)`), `field` (property read that throws on `null`), `parse_body`/`parse_object` (destructuring a body: `null` is a 500, non-objects read as `{}`), `as_object`, and Mongoose casts `cast_string`, `cast_string_array`, `cast_number`, `cast_integer` (truncates, for INTEGER columns), `cast_date`. Use these instead of writing local copies.
- `db.rs` migrations (FK-off connection + `PRAGMA foreign_key_check`), pool, `immediate(&pool)` (`BEGIN IMMEDIATE` transaction), `is_unique_violation(&err)`, `json_list(&ids)` for `IN (SELECT value FROM json_each(?))`, TTL cleanup task.
- `time.rs` ISO timestamps (`now()`, `from_now(Duration)`, `format`, `parse`, `to_ms`, `from_ms`). `ids.rs` `nano_id()`, `nano_id_with_length(n)`, session strings. `json.rs` JS-compatible number serialization (`num`, `opt_num`, `opt_points`, `js_number_string`, `js_numbers` for proxied upstream JSON), `present` (undefined vs null).
- `metrics.rs` system sampler: a background task (`spawn_sampler`, started in `main.rs`) reads CPU, memory, disk, network and database size once a minute with `sysinfo` and writes one row to `system_samples`, deleting rows older than `RETENTION_DAYS`. `GET /v1/admin/system` (`routes/admin.rs`) reads them back in time buckets for the admin Server tab. In Docker the CPU, memory and load figures are the host's, not the container's.
- Domain modules: `session`, `participants` (roster, `load_editable_trip` (400/404/403), `ensure_trip_editor` (404/403), `is_trip_editor`, lifelist resolution), `rate_limit`, `log`, `otp`, `magic_link`, `email`, `turnstile`, `users`, `notify`, `openbirding`, `taxonomy`, `mapbox`, `storage` (`state.storage.image_url`, `photo_url`, `put`, best-effort `delete` (does nothing in dev, where a pulled database points at production images), `upload_mapbox_image`; tests use `storage::mock` instead of a real bucket), `avatar` (`normalize` to a square JPEG of at most 256 px, `store` under `avatars/`, `seed_gravatar`: copies a user's Gravatar once, called by `GET /v1/auth/me`, and records it in `users.gravatar_checked_at`), `seed_gravatars` (spawned once at startup: copies each legacy `users.photo_url` into storage, then runs `seed_gravatar` for every user not checked yet), `itinerary`, `hotspot_import`, `utils` (bounds, custom area, month range, frequency, share codes, invite tokens, `js_round`, `js_to_fixed`), `kml` (trip to KML).
- `models/` row and response structs: `trip` (`TripRow`, `Trip`, `Hotspot`, `CustomMarker`, `Bounds`, `load_trip`, `load_hotspots`, `load_markers`, `find_hotspot`, `insert_hotspot`, `save_itinerary`, `touch_trip`, `trip_exists`), `itinerary` (`Day`, `ItineraryLocation`, `TravelData`), `user` (`User` is the row and does not serialize; send `user.into_response(&state.storage)`), `participant`, `saved_hotspot`, `hotspot_list`.
- `routes/` one file per resource, each exposing `pub fn router() -> Router<SharedState>`. `routes/mod.rs` nests them under `/v1/*`; it also holds `GET /v1/ebird-proxy/`, which the nested router cannot match. `trips/mod.rs` holds the `/v1/trips` collection routes and nests the `{trip_id}` routers.
- Request types shared by two routes are defined once and imported (e.g. `routes::profile::{AddToLifelistInput, LifelistImportInput}`, `routes::saved_hotspots::HotspotSyncUpdate`): ts-rs writes one file per type name, so a second `#[ts(export)]` with the same name silently overwrites the first.

## Writing a route

Copy `routes/hidden_hotspots.rs` (authenticated CRUD) or `routes/trips/trip.rs` (`GET /v1/trips/{trip_id}`: optional auth, embedded hotspots and markers, lifelist resolution).

- Handler order: `State(state)`, auth extractor, `Path(...)`, other parts, and `JsonBody<T>` last. Nested trip routes get every captured param: `Path((trip_id, hotspot_id)): Path<(String, String)>`.
- Auth is explicit per handler. Where the body is read decides which error wins: `Auth` + `JsonBody` answers 401 before any body error (use this for a new route); `MaybeAuth` + `JsonBody` + `session.require()?` answers a body error before the 401; `Auth` + `body: Bytes` + `http::parse_json` after the access check answers 403/404 before a body error. Existing routes keep the order the Node API had, so do not reorder their checks or change their messages.
- Input structs are lenient: `Option<T>` fields, `serde_json::Value` where the handler checks the JSON type itself, `#[serde(default, deserialize_with = "crate::json::present")] Option<Value>` where `undefined` and `null` mean different things (e.g. `customArea` on `PATCH /trips/:id`). Never deserialize straight into a row. Invalid JSON is a 500 (kept from the Node API). Take `Value` and go through `js::parse_body`/`js::field` for a body that may be `null` or not an object; values stored with a loose type go through `js::cast_*`.
- Input the schema cannot store (a NOT NULL column left empty, a month outside 1-12) is a 400 with a short specific message, checked before any network call or write (e.g. `Hotspot id, name, lat and lng are required`, `startMonth must be a whole number from 1 to 12`).
- Pick allowed fields from the body (`TripInput` and friends); never save it whole (`POST /v1/trips` ignores `_id`, `isPublic`, `shareCode`, `targetStars`, timestamps).
- Trip access: `participants::load_editable_trip` (400/404/403), `participants::ensure_trip_editor` (404/403 without loading the row), or `TripRow::find` + `participants::is_trip_editor`. Never trust user ids from the client.
- API-facing response and input structs derive `ts_rs::TS` with `#[ts(export)]`, named like the type the frontend imports. Fields with `#[serde(with = "crate::json::...")]` also need `#[ts(as = "_")]`. See TypeScript types below.

## TypeScript types

`npm run generate-types` (`scripts/generate-types.sh`) deletes `../shared/generated`, runs the ts-rs export tests and writes `generated/index.ts`, which re-exports every file. Run it after changing any `TS` struct and commit the output; prettier ignores the folder.

`shared/`:

- `generated/` ts-rs output, what the Rust API sends and accepts.
- `handwritten.ts` types with no Rust counterpart: `LngLat`, `Target`, `eBirdHotspot` and the OpenBirding responses the frontend fetches directly.
- `index.ts` the frontend's `@birdplan/shared` (`frontend/tsconfig.json` paths; Vite reads it): `generated/` plus `handwritten.ts`. A name in both is an ambiguous-export error, so delete the handwritten one when Rust starts exporting it.

The exported TS shape may be stricter than the Rust struct when storage or parsing is lenient but the data is not (checked against the copied database and every write path): `#[ts(as = "String", optional = false)]` on an `Option` field that is always present (`HotspotFav`, `CustomMarker.icon`). Bodies a handler parses as raw `Value` get an export-only struct beside the handler (`#[derive(TS)]`, `#[allow(dead_code)]`, e.g. `TripInput`, `MarkerUpdateInput`). For a union, use a container `#[ts(type = "...")]`; ts-rs rejects it next to `#[serde(rename_all)]`, so then export a unit struct with `#[ts(export, rename = "Name", type = "...")]` and point the fields that use the type at it with `#[ts(as = "...")]` (`TravelDataExport`, `AddParticipantInputExport`). None of this may change serde attributes or runtime behaviour.

## Response fidelity

- Paths, methods, status codes, messages and JSON shapes are a contract with the deployed frontend and its 30-day offline cache; they were carried over unchanged from the Node API. Changing a shape needs a `QUERY_CACHE_BUSTER` bump in the frontend. Errors are `{"message": "..."}`. Unknown routes and unmatched methods are 404 `{"message":"Not Found"}`. Unexpected errors are 500 `{"message":"Something went wrong. Please try again."}` and are logged.
- Keys are camelCase and ids are `_id`, as the Mongoose documents serialize. No `__v`.
- Omitted vs null is decided per field, carried over from the old Mongoose models: a field that defaulted to `null` is `null` when unset (plain `Option<T>`); a field with no default is omitted when unset (`#[serde(skip_serializing_if = "Option::is_none")]` + `#[ts(optional)]`); arrays and maps default to `[]`/`{}`. Keep private fields (`shareCode`, `shareCodeCreatedAt`, `secretHash`, ...) stripped.
- Dates are the stored ISO strings. Floats that may hold whole numbers serialize through `crate::json::num` / `opt_num` / `opt_points` so `-180` is not `-180.0`; use `json::js_number_string` when a JS number is formatted into a string.
- Image fields go through `state.storage.image_url(...)`. User photos go through `User::photo_url` or `state.storage.photo_url(photo_file, photo_url)`: the uploaded or copied file in `users.photo_file` wins over `users.photo_url`, a legacy Google URL. Never send `photo_file` or `gravatar_checked_at`.

## Database conventions

Schema: `migrations/`. `0001_init.sql` is live in production and must never be edited: every schema change is a new migration file, applied at startup. Rebuild `data/schema.db` and `.sqlx/` afterwards (see "sqlx offline data").

- Ids are TEXT: `nano_id()` (16 chars) for documents, `nano_id_with_length(32)` for integration tokens, `nano_id_with_length(40)` for invite and magic-link tokens, session ids come from `session::create_session`.
- Timestamps are TEXT in `toISOString()` format. Always write them with `time::now()` / `time::from_now(..)`; they compare correctly as strings (`expires_at <= ?`).
- A field the body omits keeps its value: `col = CASE WHEN ?present THEN ? ELSE col END` with `present = field(..).is_some()`; an explicit `null` writes NULL where the column allows it (NOT NULL columns keep their value). The read side cannot tell an explicit `null` from unset, so such fields serialize as omitted.
- Every `UPDATE` on a table with `updated_at` sets it to `time::now()`. Any write to a trip, its `trip_hotspots` or `trip_markers` bumps `trips.updated_at` (`touch_trip` in the same transaction, or set it in the same statement); for updates filtered on a hotspot or marker id, only when `rows_affected() > 0`. `trip_hotspots`, `trip_markers`, `hotspot_lists`, `hidden_hotspots`, `rate_limits` and `system_samples` have no `updated_at`.
- `trip_hotspots` and `trip_markers` keep their order in `seq` (`ORDER BY seq`); appending is a plain insert. Lists with no other order use `ORDER BY created_at, rowid`.
- JSON columns are read with type overrides (`col AS "col: Json<Vec<String>>"`) and written as `sqlx::types::Json(&value)`. For read-modify-write of a JSON column (itinerary, target notes, list ids), load and save inside `db::immediate(&state.db)` so concurrent edits cannot interleave. Keep network calls (Mapbox, OpenBirding, eBird, DeepL, email) outside the transaction: compute from a read made before it, then re-read inside the transaction and write only if what you computed from is unchanged, otherwise recompute (`edit_day_locations` in `routes/trips/itinerary.rs` retries, then answers 409). Simple array edits can be one statement:
  - Add if missing: `SET c = CASE WHEN EXISTS (SELECT 1 FROM json_each(c) WHERE value = ?1) THEN c ELSE json_insert(c, '$[#]', ?1) END`
  - Remove: `SET c = (SELECT json_group_array(value ORDER BY key) FROM json_each(c) WHERE value != ?1)`
- Lists of ids bind as one JSON string: `WHERE id IN (SELECT value FROM json_each(?))` with `db::json_list(&ids)`.
- Unique violations: match on the sqlx error with `db::is_unique_violation(&err)` before `?`.
- Foreign keys cascade from `trips` (hotspots, markers, participants, integration tokens) and from `users` (sessions, magic links, saved hotspots, hotspot lists, hidden hotspots). `trips.owner_id` and `participants.user_id` have no foreign key; delete those rows explicitly.
- Expired `sessions`, `otp_codes`, `magic_links` and `rate_limits` rows are deleted by a background task every 10 minutes; code must still check expiry itself.
