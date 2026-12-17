# Backend

Paths are relative to `backend/`.

- Entry `index.ts` mounts route modules under `/v1/*` (e.g. `/v1/trips`, `/v1/profile`). Routes nest as Hono sub-apps; `routes/trips/index.ts` mounts `routes/trips/[tripId]/index.ts`, which in turn mounts `targets`, `markers`, `hotspots`, `itinerary`, `participants`.
- Path aliases (`lib/*`, `models/*`, `routes/*`, `shared/*`) resolve via tsconfig + `tsc-alias` at build (imports use `.js` extensions because of NodeNext ESM).
- **Auth**: every protected handler calls `authenticate(c)` (`lib/utils.ts`), which validates the opaque session token from the `Authorization: Bearer` header (`lib/session.ts` `validateSessionToken`) and returns the session (`session.userId`). Sessions are issued on OTP / magic-link login. There is no auth middleware — it's called explicitly per-route.
- **Trip access**: being logged in isn't enough; every trip mutation also checks `isTripEditor` or `loadEditableTrip` (`lib/participants.ts`). Never trust user IDs or ownership sent by the client; use `session.userId`.
- **Request and response data**: pick allowed fields from `c.req.json()` rather than saving the body whole, and strip private fields like `shareCode` before returning a trip.
- **DB**: `lib/db.ts` exports `connect()` (idempotent Mongoose connection) and the Mongoose models. Call `connect()` at the start of any handler that touches the DB. Models live in `models/`; schemas are typed against the shared `@birdplan/shared` types via `Record<keyof ...>`.
- Errors: throw `HTTPException(status, { message })`; the global `onError` in `index.ts` serializes them to JSON.
- External services: eBird API (proxied via `routes/ebird-proxy.ts`), Mapbox (region images uploaded to R2), Resend (email), DeepL (translation).
- **Utility scripts**: Live in `scripts/` (run via `tsx`, reusing the backend's deps, `.env`, models, and `@birdplan/shared` alias) and are exposed from the repo root, e.g. `npm run get-avicommons` (fetch bird image data), `npm run tz-sync-regions` (sync region timezones).
