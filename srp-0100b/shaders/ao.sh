#!/usr/bin/env bash
# ao.sh bundle <stock 0.100b resources.db> <bundle dir>
#
# The exe patch ao_contact's ambient occlusion program, from sm_4_0/ssao_contact.ps, as a
# resource-porter bundle for 0.100b (overlay/ and port-manifest.json, what `vostok-port apply
# --base-db <resources.db> --bundle <dir>` packs into a new resources.db and verifies):
#   shaders/sm_4_0/ssao_contact.ps/<82 underscores>   16 samples, every r_post_process_quality
# a new family (no stock blob replaced; it has no shaders/masks entry, so the engine asks for the
# all-underscore permutation), with the include records of the stock ssao_accumulation.ps/_3 blob
# (read with dbgrab) and the new DXBC. Needs Wine, python3, dbgrab (DBGRAB) and fxc (fxc.sh of
# srp-026g/shaders: the June 2010 SDK's, which the stock 0.100b blobs' RDEF names).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
dbgrab=${DBGRAB:-$repo/tools/re-kit/common/dbgrab/target/release/dbgrab}
fxc=$repo/srp-026g/shaders/fxc.sh
[ -x "$dbgrab" ] || { echo "no dbgrab at $dbgrab (cargo build --release in tools/re-kit/common/dbgrab)" >&2; exit 2; }
winpath() { echo "Z:$(echo "$1" | tr / '\\')"; }
mode=${1:-}; db=${2:-}; out=${3:-}
[ "$mode" = bundle ] && [ -f "$db" ] && [ -n "$out" ] || { sed -n 2,11p "$0"; exit 2; }
[ ! -e "$out" ] || { echo "$out is there already; never overwritten" >&2; exit 1; }
stock_db=160dc7180b3e89279570d087442c3ad867aa5fe25bb2bf7789a8f7aaea628409
base_sha=$(sha256sum "$db" | cut -c1-64)
[ "$base_sha" = "$stock_db" ] || { echo "$db is not the stock 0.100b resources.db ($stock_db)" >&2; exit 1; }
perm=$(printf '_%.0s' $(seq 82))
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
if "$dbgrab" "$db" list ssao_contact.ps/ | grep -q .; then echo "the db has an ssao_contact.ps already" >&2; exit 1; fi
"$dbgrab" "$db" get ssao_accumulation.ps/_3 "$tmp/stock" > /dev/null
stock="$tmp/stock/shaders__sm_4_0__ssao_accumulation.ps___3$(printf '_%.0s' $(seq 80))"
[ -f "$stock" ] || { echo "no stock ssao_accumulation.ps/_3" >&2; exit 1; }
"$fxc" /nologo /Zpr /O3 /T ps_4_0 /E main /Fo "$(winpath "$tmp/ssao_contact.dxbc")" \
  "$(winpath "$here/sm_4_0/ssao_contact.ps")" > "$tmp/log" 2>&1 || { cat "$tmp/log" >&2; exit 1; }
path=shaders/sm_4_0/ssao_contact.ps/$perm
mkdir -p "$out/overlay/shaders/sm_4_0/ssao_contact.ps"
python3 -c 'import sys,struct; d=open(sys.argv[1],"rb").read(); n=struct.unpack_from("<I",d)[0]
sys.stdout.buffer.write(d[:4+264*n]+open(sys.argv[2],"rb").read())' "$stock" "$tmp/ssao_contact.dxbc" \
  > "$out/overlay/$path"
source_sha=$(sha256sum "$here/sm_4_0/ssao_contact.ps" | cut -c1-64)
python3 - "$out" "$path" "$source_sha" "$base_sha" <<'EOF'
import hashlib, json, os, sys
out, path, source, base = sys.argv[1:]
blob = open(os.path.join(out, 'overlay', path), 'rb').read()
json.dump({
    "format_version": 1,
    "id": "ao-contact-0100b",
    "target_build": "0.100b",
    "description": "0.69d's contact ambient occlusion for 0.100b, drawn by the exe patch ao_contact instead of "
                   "0.100b's ssao_accumulation.ps (its screen-fixed 4-pixel grid): shaders/sm_4_0/ssao_contact.ps "
                   "(16 samples), skhid-srp srp-0100b/shaders/sm_4_0/ssao_contact.ps (sha256 " + source + ", fxc "
                   "9.29.952.3111 /Zpr /O3 /T ps_4_0, built by srp-0100b/shaders/ao.sh), with the stock "
                   "ssao_accumulation.ps/_3 blob's include records",
    "target_db_sha256": base,
    "files": [{"path": path, "source": "srp-0100b/shaders/sm_4_0/ssao_contact.ps", "size": len(blob),
               "sha256": hashlib.sha256(blob).hexdigest()}],
}, open(os.path.join(out, 'port-manifest.json'), 'w'), indent=2)
EOF
echo "ao-contact-0100b in $out: $path sha256 $(sha256sum "$out/overlay/$path" | cut -c1-64)"
