#!/bin/sh
set -eu

export DATABASE_PATH=/data/birdplan.db

if [ -z "${LITESTREAM_BUCKET:-}" ]; then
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
exec litestream replicate -exec "birdplan-api serve"
