#!/usr/bin/env bash
set -euo pipefail

TAG="${1:-v1.0.0}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "=== KAIROS v1.0 Release Publisher ($TAG) ==="
if [ -n "$(git status --porcelain)" ]; then
  echo "ERROR: Working tree is not clean. Commit or stash changes first." >&2
  exit 1
fi

echo "[1/5] Running workspace tests..."
cargo test -j 2 --workspace

echo "[2/5] Running headless determinism verification..."
H1="$(cargo run -j 2 -p kairos-app -- --headless-check 1200 --hash-only | tr -d '\r\n')"
H2="$(cargo run -j 2 -p kairos-app -- --headless-check 1200 --hash-only | tr -d '\r\n')"
if [ "$H1" != "$H2" ]; then
  echo "ERROR: Determinism mismatch: $H1 vs $H2" >&2
  exit 1
fi
echo "[OK] Determinism hash: $H1"

echo "[3/5] Building site & launcher..."
npm --prefix site run typecheck
npm --prefix site run build
npm --prefix launcher run build
cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml

echo "[4/5] Running health doctor..."
bash "$ROOT/tools/doctor.sh"

echo "[5/5] Ready to tag '$TAG' and push to origin."
read -r -p "Create & push tag '$TAG' now? [y/N]: " ans
if [ "${ans,,}" != "y" ]; then
  echo "Aborted by user. No tag created."
  exit 0
fi

git tag -a "$TAG" -m "KAIROS $TAG Release"
git push origin "$TAG"
echo "[OK] Tag $TAG pushed!"
