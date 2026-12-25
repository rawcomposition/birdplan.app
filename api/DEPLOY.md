# Deploying the API

The API runs as a Dokploy **Docker Compose** app built from `api/docker-compose.yml`. The SQLite database is `/data/birdplan.db` on the named volume `birdplan-data`. Litestream (version pinned in `Dockerfile`) runs alongside the API in the container and streams every change to R2 within a minute (`sync-interval` in `litestream.yml`).

> **The Litestream bucket must be a separate, private R2 bucket.** Never point it at the image bucket (`S3_BUCKET`): that bucket is publicly readable, and a replica there would expose every user's data. Give the bucket no public access and no custom domain.

## Environment variables

Enter these in the app's **Environment** tab. Dokploy writes them to `.env` next to the compose file, and the compose file passes that file to the container.

| Variable | Value |
| --- | --- |
| `NODE_ENV` | `production` |
| `CORS_ORIGINS`, `FRONTEND_URL`, `RESEND_API_KEY`, `MAPBOX_SERVER_KEY`, `DEEPL_KEY`, `EBIRD_API_KEY`, `OPENBIRDING_API_URL`, `NTFY_TOPIC`, `TURNSTILE_SECRET_KEY` | The API's keys and URLs (listed under Commands in `CLAUDE.md`) |
| `S3_KEY_ID`, `S3_SECRET`, `S3_ENDPOINT`, `S3_BUCKET`, `S3_PUBLIC_URL` | The public image bucket |
| `LITESTREAM_BUCKET` | The private database bucket |
| `LITESTREAM_ENDPOINT` | `https://<account-id>.r2.cloudflarestorage.com` |
| `LITESTREAM_ACCESS_KEY_ID`, `LITESTREAM_SECRET_ACCESS_KEY` | An R2 API token with **Object Read & Write** on the private bucket only, restricted to the server's IP address |
| `LITESTREAM_PATH` | Optional, defaults to `db`. Folder inside the bucket |
| `LITESTREAM_HEARTBEAT_URL` | Optional. A dead-man's-switch URL (for example a healthchecks.io check with a 1 hour period and 1 hour grace). Litestream requests it every hour, but only while replication is succeeding, so the check alerts when backups stop. Unset means no monitoring |
| `LITESTREAM_ALLOW_EMPTY` | Leave unset. Set to `1` for a single deploy only to start a new, empty database on purpose (see below) |

Leave `PORT` unset (the container listens on 5100) and do not set `DATABASE_PATH`; `start.sh` pins it to `/data/birdplan.db`, the path Litestream replicates. With `NODE_ENV=production`, the container refuses to start when `LITESTREAM_BUCKET` is empty; without it (local use) the API runs without backups and logs a warning. If the bucket is set but the endpoint or keys are missing, the container refuses to start.

## First deploy

1. In Dokploy, create a **Compose** app (type Docker Compose) from this repo and branch, with Compose Path `./api/docker-compose.yml`.
2. Paste the environment variables. With an empty volume and an empty bucket the container refuses to start, so either place a database file on the volume first or set `LITESTREAM_ALLOW_EMPTY=1` for this one deploy (a trial run with no data).
3. **Domains** tab: add the API domain for service `api`, container port `5100`, HTTPS on. Dokploy adds the Traefik labels and network itself.
4. Deploy. The logs should show `Litestream: replicating /data/birdplan.db to bucket ...`, then `Server is running`.
5. After the first write, check that objects appear under `<bucket>/db/` in R2.

Redeploys are safe: Compose stops the old container (up to 60 seconds, so Litestream can upload its last changes) before starting the new one on the same volume. The budget inside those 60 seconds: the API gives in-flight requests 25 seconds (`SHUTDOWN_DRAIN_TIMEOUT`; outbound calls time out after 20), and Litestream allows 50 seconds in total for the API to exit and its final sync (`shutdown-timeout` in `litestream.yml`, 30 seconds by default).

## Restore on an empty volume

On every start, `start.sh` runs `litestream restore -if-db-not-exists -if-replica-exists` before starting the API:

- The database file exists: nothing is restored.
- The volume is empty and a replica exists: the latest copy is downloaded before the API opens it. This is how a new server, or a deleted volume, gets its data back.
- The volume is empty and the replica path is empty: the container refuses to start, because this almost always means `LITESTREAM_BUCKET` or `LITESTREAM_PATH` is wrong. To start a new, empty database on purpose, set `LITESTREAM_ALLOW_EMPTY=1`, deploy once, then remove it.
- R2 is unreachable or the keys are wrong: the container fails to start instead of starting empty.

## One writer per replica path

Two Litestream processes must never replicate to the same bucket and path at once; the replica can become impossible to restore.

- Moving to a new server: stop the app on the old server and confirm it has stopped, then deploy on the new one with the same variables. It restores from R2 on first boot. The R2 token only accepts the server's IP address, so add the new server's IP to the token in Cloudflare first; otherwise R2 denies access and the container fails to start.
- Never run a second app, a staging copy, or a local `docker compose up` with the production `LITESTREAM_*` values. A staging copy uses its own bucket or path.
- The laptop gets a separate **read-only** R2 token (Object Read only) for `db:pull`, so nothing local can write to the replica by mistake. The server's token cannot be used from the laptop because of its IP restriction.

## Point-in-time restore

Litestream keeps 14 days of history (`snapshot.retention` in `litestream.yml`). A restore to time `T` returns the database as it was at a point at or slightly before `T`, to about the nearest minute. It never includes changes made after `T`.

1. Pick a UTC time just before the mistake and pull that version to the laptop: `npm run db:pull -- --timestamp 2026-12-20T14:05:00Z`. This replaces the local dev database (see below). Check it in a SQLite browser.
2. If only a few rows need to come back, copy them over with SQL against the live database: `docker exec -it <container> sqlite3 -cmd "PRAGMA foreign_keys=ON" -cmd ".timeout 5000" /data/birdplan.db`. The `sqlite3` CLI leaves foreign keys off by default; an orphaned row is logged as `Foreign key check failed` at the next start.
3. To roll the whole database back, which loses everything written since `T`, run this on the server:

   ```sh
   C=<api container name>
   docker stop "$C"
   docker inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$C" | grep '^LITESTREAM_' > /root/litestream.env
   IMAGE=$(docker inspect -f '{{.Config.Image}}' "$C")
   VOLUME=$(docker inspect -f '{{range .Mounts}}{{if eq .Destination "/data"}}{{.Name}}{{end}}{{end}}' "$C")
   docker run --rm --env-file /root/litestream.env -v "$VOLUME:/data" "$IMAGE" sh -c '
     rm -rf /data/birdplan.db /data/birdplan.db-wal /data/birdplan.db-shm /data/.birdplan.db-litestream &&
     litestream restore -timestamp 2026-12-20T14:05:00Z /data/birdplan.db'
   rm /root/litestream.env
   ```

   Then set `LITESTREAM_PATH` to a new folder (for example `db-2`) in Dokploy and deploy. The rolled-back database starts a fresh history there. The old folder keeps the history from before and after the mistake; Litestream no longer prunes it, so delete it from the bucket once it is no longer needed. Update `LITESTREAM_PATH` on the laptop too.

## Pulling production to the laptop

Add the `LITESTREAM_*` variables to `api/.env` (with the read-only token), or export them, then from the repo root:

```sh
npm run db:pull                                         # latest copy to api/data/birdplan.db, the local dev database
npm run db:pull -- --timestamp 2026-12-20T14:05:00Z
```

It runs `litestream restore` with `api/litestream.yml`, through the `litestream/litestream` Docker image of the version pinned in `Dockerfile` (or a `litestream` 0.5.x binary on `PATH` when Docker is not installed), and checks the copy's integrity. `api/data/` is git-ignored.

The pull replaces the database `npm run dev` uses, so it refuses to run while the local API or a SQLite browser has the file open. Anything that exists only in the local database is lost. Any newer local migrations are applied the next time the API starts.

Open the file in TablePlus, Beekeeper Studio or DB Browser for SQLite; it is a copy, so nothing done to it reaches production. Each pull also proves that restores work.

## Upgrading Litestream

Change `LITESTREAM_VERSION` and both `LITESTREAM_SHA256_*` values in `Dockerfile` (the hashes are on the GitHub release page, for `linux-x86_64` and `linux-arm64`). Read the release notes first: the config format changed between 0.3 and 0.5.
