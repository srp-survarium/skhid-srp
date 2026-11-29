#!/usr/bin/env bash
# ao_contact.sh <0.21d resources.db> <out dir>
#
# Patch 6's two shader blobs (README.md, "6. The ambient occlusion"), from ssao_contact.ps:
#   <out>/ssao_contact.ps      /D SAMPLES=8   technique 0 (r_ambient_occlusion_quality 1)
#   <out>/ssao_contact_hq.ps   /D SAMPLES=16  technique 1 (2 and more)
# each the include records of the stock ssao_accumulation_hq.ps blob (the same bindings) and the
# new DXBC: what ao_contact_db.py adds to resources.db as shaders/sm_4_0/<family>/<67 underscores>.
# Needs Wine, python3, dbgrab (../../tools/re-kit/common/dbgrab; DBGRAB overrides) and fxc
# (../../srp-026g/shaders/fxc.sh: fxc 9.29.952.3111, the compiler of 0.21d's own blobs).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
dbgrab=${DBGRAB:-$repo/tools/re-kit/common/dbgrab/target/release/dbgrab}
fxc=$repo/srp-026g/shaders/fxc.sh
[ -x "$dbgrab" ] || { echo "no dbgrab at $dbgrab: cargo build --release in tools/re-kit/common/dbgrab, or set DBGRAB" >&2; exit 2; }
db=${1:-}; out=${2:-}
[ -f "$db" ] && [ -n "$out" ] || { sed -n 2,10p "$0"; exit 2; }
winpath() { echo "Z:$(echo "$1" | tr / '\\')"; }
perm=___________________________________________________________________
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
"$dbgrab" "$db" get ssao_accumulation_hq.ps/ "$tmp/stock" > /dev/null
stock="$tmp/stock/shaders__sm_4_0__ssao_accumulation_hq.ps__$perm"
[ -f "$stock" ] || { echo "no stock ssao_accumulation_hq.ps in $db" >&2; exit 1; }
mkdir -p "$out"
for f in ssao_contact:8 ssao_contact_hq:16; do
  family=${f%%:*}
  "$fxc" /nologo /Zpr /O3 /T ps_4_0 /E main /D SAMPLES=${f#*:} /Fo "$(winpath "$tmp/$family.dxbc")" \
    "$(winpath "$here/ssao_contact.ps")" > "$tmp/log" 2>&1 || { cat "$tmp/log" >&2; exit 1; }
  python3 -c 'import sys,struct; d=open(sys.argv[1],"rb").read(); n=struct.unpack_from("<I",d)[0]
assert d[4+264*n:8+264*n] == b"DXBC", "the stock blob is not records + DXBC"
sys.stdout.buffer.write(d[:4+264*n]+open(sys.argv[2],"rb").read())' "$stock" "$tmp/$family.dxbc" \
    > "$out/$family.ps"
  echo "$out/$family.ps: $(stat -c %s "$out/$family.ps") bytes, sha256 $(sha256sum "$out/$family.ps" | cut -c1-64)"
done
