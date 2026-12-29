#!/usr/bin/env bash
# Rebuild smooth-reflections and check the pack that release/build consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/smooth_reflections_pack.py "$tmp/smooth-reflections-5"
diff -r "$tmp/smooth-reflections-5" "$SKHID_PACKS_DIR/smooth-reflections-5"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "smooth-reflections@5" {print $3}' release/content.tsv)
echo "$expected  $tmp/smooth-reflections-5/pack.json" | sha256sum --check
tools/dev python3 srp-026g/shaders/smooth_reflections_pack.py --high-lighting "$tmp/high-lighting-1"
diff -r "$tmp/high-lighting-1" "$SKHID_PACKS_DIR/high-lighting-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "high-lighting@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/high-lighting-1/pack.json" | sha256sum --check

# Exercise the packaged reductions and trace on a software D3D11 device.
cc=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingwW64.stdenv.cc^out)
threads=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingwW64.windows.mcfgthreads^out)
xvfb=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#xvfb-run)
"$cc/bin/x86_64-w64-mingw32-gcc" -O2 -Wall tools/checks/smooth_reflections.c -o "$tmp/check.exe" -L"$threads/lib" -ld3d11
cp "$threads/bin/libmcfgthread-2.dll" "$tmp/"
for program in smooth_depth smooth_reduce smooth_mask smooth_trace; do
    cp "$tmp/smooth-reflections-5/files/shaders/sm_4_0/$program.ps/"* "$tmp/$program.blob"
done
for program in high_light_trace high_light_resolve high_light_compose; do
    cp "$tmp/high-lighting-1/files/shaders/sm_4_0/$program.ps/"* "$tmp/$program.blob"
done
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
