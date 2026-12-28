#!/usr/bin/env bash
# Rebuild the skinned vertex programs (the stock sources against the shipped programs, then the
# constant bone tables over the stock and weapon-decal-uv's programs), check the exact pack
# build-content will layer, and run each of its programs beside the one it replaces.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
weapons=$(awk -F '\t' '$1 == "pack" && $2 ~ /^weapon-decal-uv@/ {print $2}' release/content.tsv)
tools/dev python3 srp-026g/shaders/skinned_vertex_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/${weapons/@/-}" \
  "$tmp/skinned-vertex-1" --replaced "$tmp/replaced"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/skinned-vertex-1"
diff -r "$tmp/skinned-vertex-1" "$SKHID_PACKS_DIR/skinned-vertex-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "skinned-vertex@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/skinned-vertex-1/pack.json" | sha256sum --check

# Both programs of each pair on a software D3D11 device, the same vertices and constants: every
# output captured with stream output and compared bit for bit.
cc=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingwW64.stdenv.cc^out)
threads=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingwW64.windows.mcfgthreads^out)
xvfb=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#xvfb-run)
"$cc/bin/x86_64-w64-mingw32-gcc" -O2 -Wall tools/checks/skinned_vertex.c -o "$tmp/check.exe" -L"$threads/lib" -ld3d11
cp "$threads/bin/libmcfgthread-2.dll" "$tmp/"
cd "$tmp"
(cd skinned-vertex-1/files && find shaders -type f | sort) | while read -r path; do
  echo "replaced/$path skinned-vertex-1/files/$path"
done >pairs
export WINEPREFIX="$tmp/wine" WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml='
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe __GLX_VENDOR_LIBRARY_NAME=mesa
unset WAYLAND_DISPLAY
"$xvfb/bin/xvfb-run" -a bash -c 'wine check.exe pairs; result=$?; wineserver -w; exit "$result"'
