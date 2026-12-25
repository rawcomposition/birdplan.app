#!/bin/sh
set -eu

API_DIR=$(cd "$(dirname "$0")/.." && pwd)
OUT_DIR="$API_DIR/data"
OUT="$OUT_DIR/birdplan.db"
TMP_NAME=.birdplan.db.pull.$$
TIMESTAMP=""

usage() {
  echo "Usage: npm run db:pull -- [--timestamp 2026-12-20T14:05:00Z]" >&2
  exit 2
}

ensure_not_in_use() {
  if ! command -v lsof >/dev/null 2>&1; then
    echo "Needs lsof to check that the local API is stopped." >&2
    exit 1
  fi
  # Docker Desktop's VM keeps the file from the previous pull open, so its processes are ignored.
  if [ -n "$(lsof -t -a -c ^com.apple.Virt -c ^com.docker -- "$OUT" 2>/dev/null || true)" ]; then
    echo "$OUT is in use. Stop the local API (npm run dev) and close any SQLite browser, then try again." >&2
    exit 1
  fi
}

while [ $# -gt 0 ]; do
  case "$1" in
    --timestamp)
      [ $# -ge 2 ] || usage
      TIMESTAMP=$2
      shift
      ;;
    *) usage ;;
  esac
  shift
done

if [ -f "$API_DIR/.env" ]; then
  while IFS='=' read -r key value || [ -n "$key" ]; do
    case "$key" in
      LITESTREAM_BUCKET | LITESTREAM_ENDPOINT | LITESTREAM_PATH | LITESTREAM_ACCESS_KEY_ID | LITESTREAM_SECRET_ACCESS_KEY)
        if [ -z "$(printenv "$key" || true)" ]; then
          value=${value%\"}
          value=${value#\"}
          export "$key=$value"
        fi
        ;;
    esac
  done < "$API_DIR/.env"
fi

for var in LITESTREAM_BUCKET LITESTREAM_ENDPOINT LITESTREAM_ACCESS_KEY_ID LITESTREAM_SECRET_ACCESS_KEY; do
  if [ -z "$(printenv "$var" || true)" ]; then
    echo "$var is not set (export it or add it to api/.env)." >&2
    exit 1
  fi
done

ensure_not_in_use

mkdir -p "$OUT_DIR"
trap 'rm -f "$OUT_DIR/$TMP_NAME"' EXIT

set -- restore -integrity-check quick
[ -n "$TIMESTAMP" ] && set -- "$@" -timestamp "$TIMESTAMP"

if command -v docker >/dev/null 2>&1; then
  version=$(sed -n 's/^ARG LITESTREAM_VERSION=//p' "$API_DIR/Dockerfile")
  docker run --rm \
    --user "$(id -u):$(id -g)" \
    -e LITESTREAM_BUCKET -e LITESTREAM_ENDPOINT -e LITESTREAM_PATH \
    -e LITESTREAM_ACCESS_KEY_ID -e LITESTREAM_SECRET_ACCESS_KEY \
    -v "$API_DIR/litestream.yml:/etc/litestream.yml:ro" \
    -v "$OUT_DIR:/out" \
    "litestream/litestream:$version" \
    "$@" -o "/out/$TMP_NAME" /data/birdplan.db
elif command -v litestream >/dev/null 2>&1; then
  litestream "$@" -config "$API_DIR/litestream.yml" -o "$OUT_DIR/$TMP_NAME" /data/birdplan.db
else
  echo "Needs Docker or litestream on PATH." >&2
  exit 1
fi

ensure_not_in_use

rm -f "$OUT-wal" "$OUT-shm"
mv "$OUT_DIR/$TMP_NAME" "$OUT"
echo "Pulled production database to $OUT"
