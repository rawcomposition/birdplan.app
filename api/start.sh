#!/bin/sh
set -eu

export DATABASE_PATH=/data/birdplan.db

if [ -z "${LITESTREAM_BUCKET:-}" ]; then
  if [ "${NODE_ENV:-}" = "production" ]; then
    echo "LITESTREAM_BUCKET is not set in production: the database would not be backed up. Refusing to start." >&2
    exit 1
  fi
  echo "LITESTREAM_BUCKET is not set: starting without Litestream. The database is NOT being backed up."
  exec birdplan-api serve
fi

for var in LITESTREAM_ENDPOINT LITESTREAM_ACCESS_KEY_ID LITESTREAM_SECRET_ACCESS_KEY; do
  if [ -z "$(printenv "$var" || true)" ]; then
    echo "LITESTREAM_BUCKET is set but $var is not. Refusing to start." >&2
    exit 1
  fi
done

echo "Litestream: replicating $DATABASE_PATH to bucket $LITESTREAM_BUCKET, path ${LITESTREAM_PATH:-db}"
litestream restore -if-db-not-exists -if-replica-exists "$DATABASE_PATH"
if [ ! -f "$DATABASE_PATH" ] && [ "${LITESTREAM_ALLOW_EMPTY:-}" != "1" ]; then
  echo "No database on the volume and no backup in bucket $LITESTREAM_BUCKET, path ${LITESTREAM_PATH:-db}. Refusing to start with an empty database: check LITESTREAM_BUCKET and LITESTREAM_PATH. To start a new, empty database on purpose, set LITESTREAM_ALLOW_EMPTY=1 for one deploy." >&2
  exit 1
fi
exec litestream replicate -exec "birdplan-api serve"
