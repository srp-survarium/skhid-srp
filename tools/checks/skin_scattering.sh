#!/usr/bin/env bash
# Rebuild the skin's scattering (the stock source against the shipped programs, then the constant
# Poisson table), check the exact pack build-content will layer, and draw with each of its programs
# beside the one it replaces, on two software devices.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/skin_scattering_pack.py "$SKHID_STOCK_DB" "$tmp/skin-scattering-1" --replaced "$tmp/replaced"
diff -r "$tmp/skin-scattering-1" "$SKHID_PACKS_DIR/skin-scattering-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "skin-scattering@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/skin-scattering-1/pack.json" | sha256sum --check

# Both programs of each pair draw the same frames into a float target, every pixel compared bit for
# bit: with Wine's Direct3D 11 over OpenGL (llvmpipe), then with the DXVK players' games load (the
# 32-bit DLLs make_client_026g.py pins) over Vulkan (lavapipe). The program is 32-bit, as the game.
tools/dev python3 tools/checks/skin_scattering_pairs.py "$tmp/skin-scattering-1/files" "$tmp/replaced" "$tmp"
cc=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingw32.stdenv.cc^out)
threads=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#pkgsCross.mingw32.windows.mcfgthreads^out)
xvfb=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#xvfb-run)
"$cc/bin/i686-w64-mingw32-gcc" -O2 -Wall tools/checks/skin_scattering.c -o "$tmp/check.exe" -L"$threads/lib" -ld3d11
cp "$threads/bin/libmcfgthread-2.dll" "$tmp/"
cp "$tmp/check.exe" "$tmp/libmcfgthread-2.dll" "$tmp/dxvk/"
export WINEPREFIX="$tmp/wine" WINEDEBUG=-all XVFB="$xvfb/bin/xvfb-run"
unset WAYLAND_DISPLAY
draw() { "$XVFB" -a bash -c 'wine check.exe "$0"; result=$?; wineserver -w; exit "$result"' "$tmp/pairs"; }
cd "$tmp"
WINEDLLOVERRIDES='mscoree,mshtml=' LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe __GLX_VENDOR_LIBRARY_NAME=mesa draw
cd "$tmp/dxvk"
WINEDLLOVERRIDES='mscoree,mshtml=;d3d11,dxgi=n' VK_LOADER_DRIVERS_SELECT='lvp_icd*' DXVK_FILTER_DEVICE_NAME=llvmpipe \
  DXVK_LOG_PATH=. DXVK_LOG_LEVEL=info draw 2>errors || { grep -v '^\(info\|warn\): ' errors >&2; exit 1; }
# The second draw was DXVK's, on the software device.
grep -q 'llvmpipe' check_d3d11.log
