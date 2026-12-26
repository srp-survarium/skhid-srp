#!/usr/bin/env bash
# night_vision.sh pack <stock resources.db> <pack dir> <version>
#
# Patch 630's picture, sm_4_0/night_vision.ps, as the content pack night-vision@<version> (pack.json and its file):
#   shaders/sm_4_0/night_vision.ps/<67 underscores>
# with the include records of a stock complex_post_process_blend.ps blob (read with dbgrab, as lights.sh does) and
# the new DXBC. Needs python3, dbgrab (DBGRAB) and a shader compiler that is already on this machine: the
# June 2010 SDK's, when DXSDK_SHADER_COMPILER names its folder (fxc.sh, under Wine), or else an installed Windows
# SDK's fxc.exe (FXC, or the newest under Windows Kits; from Git Bash or WSL). Nothing is ever downloaded.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
dbgrab=${DBGRAB:-$repo/tools/re-kit/common/dbgrab/target/release/dbgrab}
[ -x "$dbgrab" ] || { echo "no dbgrab at $dbgrab (see lights.sh)" >&2; exit 2; }
if [ -n "${DXSDK_SHADER_COMPILER:-}" ]; then
  compile() { "$here/fxc.sh" "$@"; }
  winpath() { echo "Z:$(echo "$1" | tr / '\\')"; }
else
  fxc=${FXC:-}
  for found in "/c/Program Files (x86)/Windows Kits/10/bin/"*/x86/fxc.exe "/mnt/c/Program Files (x86)/Windows Kits/10/bin/"*/x86/fxc.exe; do
    [ -n "${FXC:-}" ] || [ ! -f "$found" ] || fxc=$found
  done
  [ -n "$fxc" ] || { echo "no shader compiler: set FXC or DXSDK_SHADER_COMPILER (nothing is downloaded)" >&2; exit 2; }
  compile() { MSYS_NO_PATHCONV=1 "$fxc" "$@"; }
  winpath() { if command -v wslpath > /dev/null; then wslpath -w "$1"; else cygpath -w "$1"; fi; }
fi
mode=${1:-}; db=${2:-}; out=${3:-}; version=${4:-}
[ "$mode" = pack ] && [ -f "$db" ] && [ -n "$out" ] && [ -n "$version" ] || { sed -n 2,8p "$0"; exit 2; }
[ ! -e "$out" ] || { echo "$out is there already; never overwritten" >&2; exit 1; }
perm=___________________________________________________________________
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
"$dbgrab" "$db" get complex_post_process_blend.ps/ "$tmp/stock" > /dev/null
for stock in "$tmp/stock/shaders__sm_4_0__complex_post_process_blend.ps__"*; do break; done
[ -f "$stock" ] || { echo "no stock complex_post_process_blend.ps" >&2; exit 1; }
compile /nologo /Zpr /O3 /T ps_4_0 /E main /Fo "$(winpath "$tmp/night_vision.dxbc")" \
  "$(winpath "$here/sm_4_0/night_vision.ps")" > "$tmp/log" 2>&1 || { cat "$tmp/log" >&2; exit 1; }
mkdir -p "$out/files/shaders/sm_4_0/night_vision.ps"
python3 -c 'import sys,struct; d=open(sys.argv[1],"rb").read(); n=struct.unpack_from("<I",d)[0]
sys.stdout.buffer.write(d[:4+264*n]+open(sys.argv[2],"rb").read())' "$stock" "$tmp/night_vision.dxbc" \
  > "$out/files/shaders/sm_4_0/night_vision.ps/$perm"
# what the blob itself says built it
compiler=$(grep -ao 'HLSL Shader Compiler [0-9.]*' "$tmp/night_vision.dxbc" | head -1)
[ -n "$compiler" ] || { echo "the compiled shader names no compiler" >&2; exit 1; }
source_sha=$(sha256sum "$here/sm_4_0/night_vision.ps" | cut -c1-64)
base_sha=$(sha256sum "$db" | cut -c1-64)
python3 - "$out/pack.json" "$version" "$source_sha" "$base_sha" "$perm" "$compiler" <<'EOF2'
import json, sys
path, version, source, base, perm, compiler = sys.argv[1:]
json.dump({
    "format_version": 1,
    "id": "night-vision",
    "version": version,
    "target_build": "0.26g",
    "description": "The night-vision picture of a PvE mission, drawn by exe patch 630 as the post blend's third technique: "
                   "shaders/sm_4_0/night_vision.ps of skhid-srp srp-026g/shaders/sm_4_0/night_vision.ps (sha256 " + source
                   + ", " + compiler + " /Zpr /O3 /T ps_4_0, built by srp-026g/shaders/night_vision.sh), with a stock "
                   "complex_post_process_blend.ps blob's include records",
    "base_db_sha256": base,
    "operations": [{"op": "add_file", "path": f"shaders/sm_4_0/night_vision.ps/{perm}"}],
}, open(path, "w"), indent=2)
EOF2
python3 -I "$repo/release/pack_manifest.py" seal "$out" >/dev/null
echo "night-vision@$version in $out: pack.json sha256 $(sha256sum "$out/pack.json" | cut -c1-64)"
