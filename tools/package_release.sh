#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "[KAIROS] Building release binaries (kairos-app & import-fighter)..."
cargo build -j 2 --release -p kairos-app
cargo build -j 2 --release -p kairos-mod --bin import-fighter

DIST_ROOT="$ROOT/dist"
BUNDLE_DIR="$DIST_ROOT/kairos-v0.1-linux"
TAR_PATH="$DIST_ROOT/kairos-v0.1-linux.tar.gz"

rm -rf "$BUNDLE_DIR"
mkdir -p "$BUNDLE_DIR/mods"

cp "$ROOT/target/release/kairos-app" "$BUNDLE_DIR/kairos-app"
cp "$ROOT/target/release/import-fighter" "$BUNDLE_DIR/import-fighter"
chmod +x "$BUNDLE_DIR/kairos-app" "$BUNDLE_DIR/import-fighter"

cp -r "$ROOT/mods/base" "$BUNDLE_DIR/mods/base"
cp -r "$ROOT/mods/template" "$BUNDLE_DIR/mods/template"
cp -r "$ROOT/locales" "$BUNDLE_DIR/locales"
cp "$ROOT/README.md" "$BUNDLE_DIR/README.md"
cp "$ROOT/mods/base/CREDITS.md" "$BUNDLE_DIR/CREDITS.md"

rm -f "$TAR_PATH"
tar -C "$DIST_ROOT" -czf "$TAR_PATH" "kairos-v0.1-linux"

echo "[OK] Packaged $TAR_PATH ($(du -h "$TAR_PATH" | cut -f1))"
