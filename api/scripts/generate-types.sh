#!/bin/sh
set -eu

API_DIR=$(cd "$(dirname "$0")/.." && pwd)
OUT_DIR="$API_DIR/../shared/generated"

rm -rf "$OUT_DIR"
cd "$API_DIR"
cargo test --quiet export_bindings >/dev/null

cd "$OUT_DIR"
export LC_ALL=C
for file in *.ts; do
  echo "export type * from \"./${file%.ts}\";"
done > index.ts.tmp
mv index.ts.tmp index.ts
