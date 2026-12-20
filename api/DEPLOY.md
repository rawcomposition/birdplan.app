# Deploying the API

The API runs as a Dokploy **Docker Compose** app built from `api/docker-compose.yml`. The SQLite database is `/data/birdplan.db` on the named volume `birdplan-data`. Litestream (version pinned in `Dockerfile`) runs alongside the API in the container and streams every change to R2 within 10 seconds.

> **The Litestream bucket must be a separate, private R2 bucket.** Never point it at the image bucket (`S3_BUCKET`): that bucket is publicly readable, and a replica there would expose every user's data. Give the bucket no public access and no custom domain.

## Environment variables

Enter these in the app's **Environment** tab. Dokploy writes them to `.env` next to the compose file, and the compose file passes that file to the container.

| Variable | Value |
| --- | --- |
| `NODE_ENV` | `production` |
| `CORS_ORIGINS`, `FRONTEND_URL`, `RESEND_API_KEY`, `MAPBOX_SERVER_KEY`, `DEEPL_KEY`, `EBIRD_API_KEY`, `OPENBIRDING_API_URL`, `NTFY_TOPIC`, `TURNSTILE_SECRET_KEY` | Same as the Node backend |
| `S3_KEY_ID`, `S3_SECRET`, `S3_ENDPOINT`, `S3_BUCKET`, `S3_PUBLIC_URL` | The public image bucket, same as the Node backend |
| `LITESTREAM_BUCKET` | The private database bucket |
| `LITESTREAM_ENDPOINT` | `https://<account-id>.r2.cloudflarestorage.com` |
| `LITESTREAM_ACCESS_KEY_ID`, `LITESTREAM_SECRET_ACCESS_KEY` | An R2 API token with **Object Read & Write** on the private bucket only, restricted to the server's IP address |
| `LITESTREAM_PATH` | Optional, defaults to `db`. Folder inside the bucket |

Leave `PORT` unset (the container listens on 5100) and do not set `DATABASE_PATH`; `start.sh` pins it to `/data/birdplan.db`, the path Litestream replicates. If `LITESTREAM_BUCKET` is empty the API runs without backups and logs a warning at startup. If it is set but the endpoint or keys are missing, the container refuses to start.

## First deploy

1. In Dokploy, create a **Compose** app (type Docker Compose) from this repo and branch, with Compose Path `./api/docker-compose.yml`.
2. Paste the environment variables.
3. **Domains** tab: add the API domain for service `api`, container port `5100`, HTTPS on. Dokploy adds the Traefik labels and network itself.
4. Deploy. The logs should show `Litestream: replicating /data/birdplan.db to bucket ...`, then `Server is running`.
5. After the first write, check that objects appear under `<bucket>/db/` in R2.

Redeploys are safe: Compose stops the old container (up to 60 seconds, so Litestream can upload its last changes) before starting the new one on the same volume.

## Restore on an empty volume

On every start, `start.sh` runs `litestream restore -if-db-not-exists -if-replica-exists` before starting the API:

- The database file exists: nothing is restored.
- The volume is empty and a replica exists: the latest copy is downloaded before the API opens it. This is how a new server, or a deleted volume, gets its data back.
- The volume is empty and the replica path is empty: the API creates a new database. This should only happen on the very first deploy. Seeing `no matching backups found` on any later deploy means `LITESTREAM_BUCKET` or `LITESTREAM_PATH` is wrong: stop the app before anyone writes to the empty database.
- R2 is unreachable or the keys are wrong: the container fails to start instead of starting empty.

## One writer per replica path

Two Litestream processes must never replicate to the same bucket and path at once; the replica can become impossible to restore.

- Moving to a new server: stop the app on the old server and confirm it has stopped, then deploy on the new one with the same variables. It restores from R2 on first boot. The R2 token only accepts the server's IP address, so add the new server's IP to the token in Cloudflare first; otherwise R2 denies access and the container fails to start.
- Never run a second app, a staging copy, or a local `docker compose up` with the production `LITESTREAM_*` values. A staging copy uses its own bucket or path.
- The laptop gets a separate **read-only** R2 token (Object Read only) for `db:pull`, so nothing local can write to the replica by mistake. The server's token cannot be used from the laptop because of its IP restriction.

## Point-in-time restore

Litestream keeps 14 days of history (`snapshot.retention` in `litestream.yml`). A restore to time `T` returns the database as it was at a point at or slightly before `T`: within the last 5 minutes to the nearest 10 seconds, older than that to about 30 seconds. It never includes changes made after `T`.

1. Pick a UTC time just before the mistake and pull that version to the laptop: `npm run db:pull -- --force --timestamp 2026-12-20T14:05:00Z`. Check it in a SQLite browser.
2. If only a few rows need to come back, copy them over with SQL against the live database: `docker exec -it <container> sqlite3 /data/birdplan.db`.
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
npm run db:pull                                         # latest copy to api/data/prod.db
npm run db:pull -- --force                              # replace an existing api/data/prod.db
npm run db:pull -- --force --timestamp 2026-12-20T14:05:00Z
```

It runs `litestream restore` with `api/litestream.yml`, through the `litestream/litestream` Docker image of the version pinned in `Dockerfile` (or a `litestream` 0.5.x binary on `PATH` when Docker is not installed), and checks the copy's integrity. `api/data/` is git-ignored. Open the file in TablePlus, Beekeeper Studio or DB Browser for SQLite; it is a copy, so nothing done to it reaches production. Each pull also proves that restores work.

## Upgrading Litestream

Change `LITESTREAM_VERSION` and both `LITESTREAM_SHA256_*` values in `Dockerfile` (the hashes are on the GitHub release page, for `linux-x86_64` and `linux-arm64`). Read the release notes first: the config format changed between 0.3 and 0.5.
