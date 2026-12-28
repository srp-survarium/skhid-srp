#!/usr/bin/env bash
# run.sh <folder with the archive's shaders/sm_4_0> [scratch folder]
#
# Holds the interpreter against a card: runs every program of the archive with random inputs on a Direct3D 11
# device under Wine, and checks that each number the card gives lies in the set the documents allow. Draws on
# the machine's own card; nothing is shown. D3D11_DLLS: a folder with a d3d11.dll and dxgi.dll to use in place
# of Wine's (DXVK, for example). DXSDK_SHADER_COMPILER: as for ../../../shaders/fxc.sh.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
archive=$(realpath "$1")
scratch=${2:-}
if [ -z "$scratch" ]; then
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
fi
mkdir -p "$scratch"
scratch=$(realpath "$scratch")

# 32 bits, as the shader compiler's DLL and the game.
nixpkgs() { nix build --no-link --print-out-paths --inputs-from "$root/srp-026g" "nixpkgs#pkgsCross.mingw32.$1"; }
cc=$(nixpkgs stdenv.cc^out)
threads=$(nixpkgs windows.mcfgthreads^out)
compiler=${DXSDK_SHADER_COMPILER:-$(nix build -f "$root/srp-026g/shaders/fxc.nix" --no-link --print-out-paths)/bin}
"$cc/bin/i686-w64-mingw32-gcc" -O2 -Wall "$here/draw.c" -o "$scratch/draw.exe" -L"$threads/lib" -ld3d11
cp "$threads"/bin/*.dll "$scratch/"
cp "$compiler/D3DCompiler_43.dll" "$scratch/d3dcompiler_43.dll"
overrides='mscoree,mshtml=;d3dcompiler_43=n'
if [ -n "${D3D11_DLLS:-}" ]; then
  cp "$D3D11_DLLS"/{d3d11,dxgi}.dll "$scratch/"
  overrides="$overrides;d3d11,dxgi=n"
fi

archive() { (cd "$here/.." && "$root/tools/dev" cargo run --release --quiet --bin archive -- "$@"); }
archive cases "$archive" "$scratch/cases"
(cd "$scratch" && WINEPREFIX="$scratch/wine" WINEDEBUG=-all WINEDLLOVERRIDES="$overrides" wine draw.exe cases answers)
archive compare "$archive" "$scratch/answers"
