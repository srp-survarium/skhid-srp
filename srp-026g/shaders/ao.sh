#!/usr/bin/env bash
# ao.sh pack <stock resources.db> <pack dir> <version>
#
# Patch 240's ambient occlusion programs, from sm_4_0/ssao_contact.ps, as the content pack
# ao-contact@<version> (pack.json and its files, the release's packs folder's <id>-<version>):
#   shaders/sm_4_0/ssao_contact.ps/<67 underscores>     /D SAMPLES=8   technique 2 (quality 1)
#   shaders/sm_4_0/ssao_contact_hq.ps/<67 underscores>  /D SAMPLES=16  technique 3 (quality 2, 3)
# each with the include records of the stock ssao_hemisphere_optimized.ps blob (read with dbgrab, as
# lights.sh does) and the new DXBC. Needs Wine, python3, dbgrab (DBGRAB) and fxc (fxc.sh).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
dbgrab=${DBGRAB:-$repo/tools/re-kit/common/dbgrab/target/release/dbgrab}
[ -x "$dbgrab" ] || { echo "no dbgrab at $dbgrab (see lights.sh)" >&2; exit 2; }
winpath() { echo "Z:$(echo "$1" | tr / '\\')"; }
mode=${1:-}; db=${2:-}; out=${3:-}; version=${4:-}
[ "$mode" = pack ] && [ -f "$db" ] && [ -n "$out" ] && [ -n "$version" ] || { sed -n 2,11p "$0"; exit 2; }
[ ! -e "$out" ] || { echo "$out is there already; never overwritten" >&2; exit 1; }
perm=___________________________________________________________________
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
"$dbgrab" "$db" get ssao_hemisphere_optimized.ps/ "$tmp/stock" > /dev/null
stock="$tmp/stock/shaders__sm_4_0__ssao_hemisphere_optimized.ps__$perm"
[ -f "$stock" ] || { echo "no stock ssao_hemisphere_optimized.ps" >&2; exit 1; }
for f in ssao_contact:8 ssao_contact_hq:16; do
  family=${f%%:*}
  "$here/fxc.sh" /nologo /Zpr /O3 /T ps_4_0 /E main /D SAMPLES=${f#*:} /Fo "$(winpath "$tmp/$family.dxbc")" \
    "$(winpath "$here/sm_4_0/ssao_contact.ps")" > "$tmp/log" 2>&1 || { cat "$tmp/log" >&2; exit 1; }
  mkdir -p "$out/files/shaders/sm_4_0/$family.ps"
  python3 -c 'import sys,struct; d=open(sys.argv[1],"rb").read(); n=struct.unpack_from("<I",d)[0]
sys.stdout.buffer.write(d[:4+264*n]+open(sys.argv[2],"rb").read())' "$stock" "$tmp/$family.dxbc" \
    > "$out/files/shaders/sm_4_0/$family.ps/$perm"
done
source_sha=$(sha256sum "$here/sm_4_0/ssao_contact.ps" | cut -c1-64)
base_sha=$(sha256sum "$db" | cut -c1-64)
python3 - "$out/pack.json" "$version" "$source_sha" "$base_sha" "$perm" <<'EOF'
import json, sys
path, version, source, base, perm = sys.argv[1:]
json.dump({
    "format_version": 1,
    "id": "ao-contact",
    "version": version,
    "target_build": "0.26g",
    "description": "0.69d's contact ambient occlusion for 0.26g, its receiver, surface normal and blocker thickness from full-resolution depth, drawn by exe patch 240 (ao_contact) instead of 0.26g's "
                   "screen-space programs on every map whose ao_radius is 0 or more: shaders/sm_4_0/ssao_contact.ps "
                   "(8 samples, technique 2, quality 1) and ssao_contact_hq.ps (16 samples, technique 3, quality 2 and 3), "
                   "both of skhid-srp srp-026g/shaders/sm_4_0/ssao_contact.ps (sha256 " + source + ", fxc 9.29.952.3111 "
                   "/Zpr /O3 /T ps_4_0, built by srp-026g/shaders/ao.sh), with the stock ssao_hemisphere_optimized.ps "
                   "blob's include records",
    "base_db_sha256": base,
    "operations": [{"op": "add_file", "path": f"shaders/sm_4_0/{family}.ps/{perm}"}
                   for family in ("ssao_contact", "ssao_contact_hq")],
}, open(path, "w"), indent=2)
EOF
python3 -I "$repo/release/pack_manifest.py" seal "$out" >/dev/null
echo "ao-contact@$version in $out: pack.json sha256 $(sha256sum "$out/pack.json" | cut -c1-64)"
