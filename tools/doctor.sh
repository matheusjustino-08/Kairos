#!/usr/bin/env bash
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PASSES=0
WARNS=0
FAILS=0

report() {
  local lvl="$1" area="$2" detail="$3"
  case "$lvl" in
    PASS) PASSES=$((PASSES+1)); echo "[PASS] $area : $detail" ;;
    WARN) WARNS=$((WARNS+1));  echo "[WARN] $area : $detail" ;;
    FAIL) FAILS=$((FAILS+1));  echo "[FAIL] $area : $detail" ;;
  esac
}

echo "=== KAIROS Ecosystem Health Doctor ==="
for cmd in cargo rustc node npm git; do
  if command -v "$cmd" >/dev/null 2>&1; then
    report PASS "Toolchain/$cmd" "$(command -v "$cmd")"
  else
    report FAIL "Toolchain/$cmd" "Not found on PATH"
  fi
done

if [ -f "$ROOT/mods/base/manifest.toml" ]; then report PASS "Content/BaseMod" "$ROOT/mods/base/manifest.toml"; else report FAIL "Content/BaseMod" "Missing"; fi
if [ -f "$ROOT/site/public/mods-index.json" ]; then report PASS "Site/ModsIndex" "$ROOT/site/public/mods-index.json"; else report FAIL "Site/ModsIndex" "Missing"; fi
if [ -f "$ROOT/.env.production.local" ]; then report PASS "Config/EnvLocal" ".env.production.local present"; else report WARN "Config/EnvLocal" "Run tools/setup_prod.sh for Supabase/R2"; fi

SIG_URL="https://kairos-signal.onrender.com"
if command -v node >/dev/null 2>&1 && [ -f "$ROOT/site/site.config.json" ]; then
  SIG_URL="$(node -e 'console.log((JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).signalingHttpUrl||"").replace(/\/+$/,""))' "$ROOT/site/site.config.json")"
fi

if command -v curl >/dev/null 2>&1; then
  for ep in /healthz /ping; do
    code="$(curl -s -o /dev/null -w "%{http_code}" --max-time 6 "${SIG_URL}${ep}" || echo 000)"
    if [ "$code" = "200" ]; then report PASS "Signal$ep" "HTTP $code"; else report WARN "Signal$ep" "HTTP $code (sleeping or offline)"; fi
  done
  rel_code="$(curl -s -o /dev/null -w "%{http_code}" --max-time 6 https://api.github.com/repos/matheusjustino-08/Kairos/releases/latest || echo 000)"
  if [ "$rel_code" = "200" ]; then report PASS "GitHubReleases" "Latest release reachable"; else report WARN "GitHubReleases" "HTTP $rel_code (no tag published yet)"; fi
fi

echo "Summary: $PASSES PASS | $WARNS WARN | $FAILS FAIL"
[ "$FAILS" -eq 0 ]
