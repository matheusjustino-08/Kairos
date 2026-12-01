#!/usr/bin/env bash
set -euo pipefail

if [ $# -lt 1 ]; then
  echo "Usage: $0 <mod_dir> [category]"
  exit 1
fi

MOD_DIR="$1"
CATEGORY="${2:-modpack}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

mkdir -p "$ROOT/dist/mods"
TMP_PACK="$ROOT/dist/mods/staging_mod.kpack"
REPORT_JSON="$(cargo run -j 2 -p kairos-mod --bin validate-mod -- "$MOD_DIR" --pack "$TMP_PACK" --json)"

MOD_ID="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["mod_id"])' "$REPORT_JSON")"
VERSION="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["version"])' "$REPORT_JSON")"
LOGIC_HASH="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["logic_blake3"])' "$REPORT_JSON")"
PKG_HASH="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["package_blake3"])' "$REPORT_JSON")"

FILENAME="${MOD_ID}-${VERSION}.kpack"
OUT_PACK="$ROOT/dist/mods/${FILENAME}"
mv -f "$TMP_PACK" "$OUT_PACK"
R2_KEY="mods/${FILENAME}"

if [ -n "${R2_BUCKET:-}" ]; then
  echo "[R2] Uploading $OUT_PACK -> ${R2_BUCKET}/${R2_KEY}"
  npx --yes wrangler r2 object put "${R2_BUCKET}/${R2_KEY}" --file "$OUT_PACK" --content-type "application/zip"
else
  echo "[INFO] R2_BUCKET not set; packed locally at $OUT_PACK"
fi

python3 - "$ROOT/site/public/mods-index.json" "$REPORT_JSON" "$CATEGORY" "$OUT_PACK" "${R2_PUBLIC_URL:-https://r2.kairos.example}" <<'PY'
import json, os, sys, datetime
index_path, raw_report, category, out_pack, public_base = sys.argv[1:6]
rep = json.loads(raw_report)
size_bytes = os.path.getsize(out_pack)
size_label = f"{size_bytes / (1024*1024):.1f} MB" if size_bytes >= 1024*1024 else f"{max(1, round(size_bytes/1024))} KB"
r2_key = f"mods/{rep['mod_id']}-{rep['version']}.kpack"
dl_url = f"{public_base.rstrip('/')}/{r2_key}"

with open(index_path, "r", encoding="utf-8") as f:
    cat = json.load(f)

found = next((m for m in cat["mods"] if m["id"] == rep["mod_id"]), None)
if found:
    found["version"] = rep["version"]
    found["modType"] = rep["mod_type"].lower()
    found["blake3LogicHash"] = rep["logic_blake3"]
    found["packageBlake3Hash"] = rep["package_blake3"]
    found["maxGlbTriangles"] = rep["max_glb_triangles"]
    found["sizeLabel"] = size_label
    found["r2Key"] = r2_key
    if os.environ.get("R2_PUBLIC_URL"):
        found["downloadUrl"] = dl_url
else:
    cat["mods"].append({
        "id": rep["mod_id"],
        "slug": rep["mod_id"].replace("_", "-"),
        "name": rep["name"],
        "version": rep["version"],
        "modApi": rep["mod_api"],
        "category": category,
        "modType": rep["mod_type"].lower(),
        "author": "KAIROS Community",
        "blake3LogicHash": rep["logic_blake3"],
        "packageBlake3Hash": rep["package_blake3"],
        "maxGlbTriangles": rep["max_glb_triangles"],
        "sizeLabel": size_label,
        "downloadUrl": dl_url,
        "r2Key": r2_key,
        "launcherUri": f"kairos://mod/{rep['mod_id']}",
        "summary": {
            "en": f"Verified community package ({rep['mod_type']}).",
            "pt-BR": f"Pacote comunitário verificado ({rep['mod_type']}).",
            "es": f"Paquete comunitario verificado ({rep['mod_type']}).",
        },
        "tags": [category, rep["mod_type"].lower(), "r2"],
    })

cat["generatedAt"] = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
with open(index_path, "w", encoding="utf-8") as f:
    json.dump(cat, f, indent=2, ensure_ascii=False)
    f.write("\n")
PY
echo "[OK] Updated site/public/mods-index.json (logic=$LOGIC_HASH pkg=$PKG_HASH)"
