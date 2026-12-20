#!/usr/bin/env bash
# Rebuild the shader and check the exact blob that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/taa_pack.py "$SKHID_STOCK_DB" "$tmp/temporal-aa-21"
diff -r "$tmp/temporal-aa-21" "$SKHID_PACKS_DIR/temporal-aa-21"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "temporal-aa@21" {print $3}' release/content.tsv)
echo "$expected  $tmp/temporal-aa-21/pack.json" | sha256sum --check

# Draw the packaged shader on a software D3D11 device and feed its result
# back into the next frame. The full-screen triangle needs no vertex buffer.
cc=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingwW64.stdenv.cc^out)
threads=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingwW64.windows.mcfgthreads^out)
xvfb=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#xvfb-run)
"$cc/bin/x86_64-w64-mingw32-gcc" -O2 tools/checks/temporal_aa.c -o "$tmp/check.exe" -L"$threads/lib" -ld3d11
cp "$threads/bin/libmcfgthread-2.dll" "$tmp/"
cp "$tmp"/temporal-aa-21/files/shaders/sm_4_0/temporal_antialiasing.ps/* "$tmp/taa.blob"
cp "$SKHID_PACKS_DIR"/render-scale-6/files/shaders/sm_4_0/present.ps/* "$tmp/present.blob"
# the frame warp before its gun layer: with row 2's w clear, every picture its own
cp "$SKHID_PACKS_DIR"/render-scale-5/files/shaders/sm_4_0/present.ps/* "$tmp/present_v5.blob"
# the presentation before frame warp: a warp never set, or the identity, draws its picture
cp "$SKHID_PACKS_DIR"/render-scale-3/files/shaders/sm_4_0/present.ps/* "$tmp/present_old.blob"
# the frame warp before its margin: with none, a turn draws its picture
cp "$SKHID_PACKS_DIR"/render-scale-4/files/shaders/sm_4_0/present.ps/* "$tmp/present_v4.blob"
cat >"$tmp/quad.hlsl" <<'HLSL'
// present.ps expects the texture coordinates in register 0.
struct Vertex { float2 uv : TEXCOORD0; float4 position : SV_Position; };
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
