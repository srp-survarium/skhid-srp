#!/usr/bin/env bash
# Rebuild temporal-upscale and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/temporal_upscale_pack.py "$tmp/temporal-upscale-3"
diff -r "$tmp/temporal-upscale-3" "$SKHID_PACKS_DIR/temporal-upscale-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "temporal-upscale@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/temporal-upscale-3/pack.json" | sha256sum --check

# Exercise the packaged upscaler through two jitter cycles.
cc=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingwW64.stdenv.cc^out)
threads=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingwW64.windows.mcfgthreads^out)
xvfb=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#xvfb-run)
"$cc/bin/x86_64-w64-mingw32-gcc" -O2 -Wall tools/checks/temporal_upscale.c -o "$tmp/check.exe" -L"$threads/lib" -ld3d11
cp "$threads/bin/libmcfgthread-2.dll" "$tmp/"
cp "$tmp/temporal-upscale-3/files/shaders/sm_4_0/temporal_upscale.ps/"* "$tmp/upscale.blob"
cat >"$tmp/quad.hlsl" <<'HLSL'
struct Vertex { float4 position : SV_Position; float2 uv : TEXCOORD0; };
Vertex main(uint id : SV_VertexID) {
    Vertex v;
    v.uv = float2((id << 1) & 2, id & 2);
    v.position = float4(v.uv * float2(2, -2) + float2(-1, 1), 0, 1);
    return v;
}
HLSL
tools/dev srp-026g/shaders/fxc.sh /nologo /T vs_4_0 /Fo "Z:$tmp/quad.dxbc" "Z:$tmp/quad.hlsl"
cd "$tmp"
export WINEPREFIX="$tmp/wine" WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml='
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe __GLX_VENDOR_LIBRARY_NAME=mesa
unset WAYLAND_DISPLAY
"$xvfb/bin/xvfb-run" -a bash -c 'wine check.exe; result=$?; wineserver -w; exit "$result"'
