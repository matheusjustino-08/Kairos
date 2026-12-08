#!/usr/bin/env bash
set -euo pipefail

TAG="${1:-${RELEASE_TAG:-${GITHUB_REF_NAME:-v1.0.5}}}"
if [[ "$TAG" != v* ]]; then
  TAG="v1.0.5"
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "[KAIROS] Building ${TAG} release binaries (kairos-app, kairos-signal, import-fighter, validate-mod, kairos-launcher)..."
cargo build -j 2 --release -p kairos-app -p kairos-signal
cargo build -j 2 --release -p kairos-mod --bin import-fighter --bin validate-mod

if [ ! -d "$ROOT/launcher/dist" ]; then
  npm --prefix "$ROOT/launcher" run build
fi
cargo build -j 2 --release --manifest-path "$ROOT/launcher/src-tauri/Cargo.toml"

DIST_ROOT="$ROOT/dist"
BUNDLE_DIR="$DIST_ROOT/kairos-${TAG}-linux"
TAR_PATH="$DIST_ROOT/kairos-${TAG}-linux.tar.gz"

rm -rf "$BUNDLE_DIR"
mkdir -p "$BUNDLE_DIR/mods"

for bin in kairos-app kairos-signal import-fighter validate-mod; do
  cp "$ROOT/target/release/$bin" "$BUNDLE_DIR/$bin"
  chmod +x "$BUNDLE_DIR/$bin"
done
cp "$ROOT/launcher/src-tauri/target/release/kairos-launcher" "$BUNDLE_DIR/kairos-launcher"
chmod +x "$BUNDLE_DIR/kairos-launcher"

cp -r "$ROOT/mods/base" "$BUNDLE_DIR/mods/base"
cp -r "$ROOT/mods/template" "$BUNDLE_DIR/mods/template"
if [ -d "$ROOT/mods/examples" ]; then
  cp -r "$ROOT/mods/examples" "$BUNDLE_DIR/mods/examples"
fi
cp -r "$ROOT/locales" "$BUNDLE_DIR/locales"
if [ -d "$ROOT/assets" ]; then
  cp -r "$ROOT/assets" "$BUNDLE_DIR/assets"
fi
if [ -d "$ROOT/design" ]; then
  cp -r "$ROOT/design" "$BUNDLE_DIR/design"
fi
cp -r "$ROOT/deploy" "$BUNDLE_DIR/deploy"
cp "$ROOT/README.md" "$BUNDLE_DIR/README.md"
cp "$ROOT/README_PLAY.txt" "$BUNDLE_DIR/README_PLAY.txt"
cp "$ROOT/mods/base/CREDITS.md" "$BUNDLE_DIR/CREDITS.md"

for lic in "$ROOT"/LICENSE* "$ROOT/THIRD_PARTY_LICENSES.md" "$ROOT/MODDING_TERMS.md"; do
  if [ -f "$lic" ]; then
    cp "$lic" "$BUNDLE_DIR/"
  fi
done

rm -f "$TAR_PATH"
tar -C "$DIST_ROOT" -czf "$TAR_PATH" "kairos-${TAG}-linux"

echo "[OK] Packaged $TAR_PATH ($(du -h "$TAR_PATH" | cut -f1))"
