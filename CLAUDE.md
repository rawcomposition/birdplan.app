# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Code style

Code should be self-explanatory — **do not write code comments**. Comments are reserved for extraordinary cases only: hacks for upstream bugs, non-obvious regex, or undocumented workarounds that could save a developer hours of debugging. Match the conventions, naming, and idioms of surrounding code.

## Commands

All commands run from the repo root (npm workspaces). Node >= 22.

```bash
npm run dev              # run frontend (Vite :5280) + Rust API (:5100) concurrently
npm run dev:frontend     # Vite dev server on :5280
npm run dev:api          # Rust API on :5100
npm run dev:backend      # old Hono server with tsx watch on :5100
npm run lint             # ESLint (frontend only)
npm run typecheck        # builds backend + frontend, typechecks shared
npm run build            # production build of frontend + backend
```

There is no test suite. `typecheck` is the primary correctness gate — run it after changes that span workspaces, since `@birdplan/shared` types flow into both frontend and backend.

## Architecture

Monorepo with three npm workspaces:

- **`shared/`** — `@birdplan/shared`: shared TypeScript types only. Imported by both frontend and backend via the `@birdplan/shared` alias, which resolves differently on each side until the Rust API (`api/`) replaces `backend/`: the frontend gets `frontend.ts` (types generated from the Rust API into `generated/` by `npm run generate-types`, plus `handwritten.ts`), the backend gets `index.ts` (`types.ts` plus `handwritten.ts`). See "TypeScript types" in `api/CLAUDE.md`. Changing a type here can affect both sides — re-run `typecheck`. Removing, renaming, or narrowing a field can also break saved Mongo data and the frontend's offline cache; bump `QUERY_CACHE_BUSTER` (`frontend/main.tsx`) when cached data would no longer fit.
- **`backend/`** — Hono API server (ESM, `type: module`). Connects to MongoDB via Mongoose. Auth is via self-issued opaque session tokens (OTP / magic-link login); images are stored in Cloudflare R2 (S3-compatible, `lib/storage.ts`).
- **`frontend/`** — Vite SPA with **React Router 7** (`createBrowserRouter`; no `src/` dir). React 19, Tailwind 4, React Query, Zustand, Mapbox.

Conventions for each side live in `frontend/CLAUDE.md` and `backend/CLAUDE.md`. Read the relevant one before planning or writing code there.

### Life lists

Never use `Profile.lifelist` directly to decide what's been seen on a trip. Each participant uses either their world list or a custom per-trip list, minus their `Profile.exceptions`. On group trips a species counts as seen only if every participant has seen it (`groupLifelist`); `unionLifelist` is what anyone has seen. The backend resolves this in `backend/lib/participants.ts`; the frontend reads it through `hooks/useTripLifelist.ts`.

### Custom area

`Trip.customArea` is an optional polygon that narrows a trip's eBird `region`. The region is still required.

- It's stored as an open ring of `[lng, lat]` points (the first point isn't repeated at the end).
- On `PATCH /trips/:id`, omitting `customArea` leaves it unchanged; `null` removes it.
- Hotspots, targets, and sightings shown for a trip should respect it (see `filterToArea` in the frontend). `useTripHotspots` is deliberately region-wide, so hotspot search and saved-hotspot stats work outside the area.
- Area targets come from OpenBirding, which sums ~7 km cells, so the edge is approximate. County regions are only filtered to their state, and very large areas are rejected.

## OpenBirding

OpenBirding is a closely related sibling project that supplies BirdPlan's targets, species hotspots, and recommended hotspots. Its repo is checked out at `../../OpenBirding/web` (relative to this repo root), with the Rust API (axum + rusqlite) in `../../OpenBirding/web/api-rust`. Agents may read that repo freely, without asking, whenever a task touches its endpoints or response shapes; it has its own `CLAUDE.md`. Only edit it when asked.

BirdPlan calls it through `OPENBIRDING_API_URL` (`VITE_OPENBIRDING_API_URL` on the frontend).

## Deployment

Frontend on Vercel (region `pdx1`), backend on Dokploy, MongoDB Atlas. Backend builds to `dist/` and runs with `node`; frontend is a Vite static build to `dist/` (`frontend/vercel.json` sets `framework: vite` with an SPA rewrite to `index.html`). Env vars are read from `.env` files in `backend/` and `frontend/` (frontend vars exposed to the client are prefixed `VITE_`, e.g. `VITE_API_URL`).
