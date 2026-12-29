#!/usr/bin/env bash
# Load the actual x86 DLL with no game, network or interactive desktop.
set -euo pipefail
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/srp-026g/client-ui/target}
tools/dev srp-026g/client-ui/build.sh --probe
xvfb=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#xvfb-run)
release="$CARGO_TARGET_DIR/i686-pc-windows-msvc/release"
work=$(mktemp -d "${TMPDIR:-/tmp}/rust-ui-probe.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/game/binaries/x86" "$work/game/user"
cp "$release/skhid_ui.dll" "$release/skhid_lobby.exe" "$release/examples/d3d11.exe" "$work/game/binaries/x86/"
export SKHID_PATCHES="Z:${SKHID_PATCHES:-$HOME/.cache/skhid-release/patches}"
export WINEPREFIX="$work/wine" WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml='
export SKHID_RUST_UI=interactive SKHID_RUST_UI_TRACE=1
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe __GLX_VENDOR_LIBRARY_NAME=mesa
unset WAYLAND_DISPLAY
cd "$work/game/binaries/x86"
"$xvfb/bin/xvfb-run" -a bash -c '
    timeout 360 wine d3d11.exe --isolated-clipboard
    result=$?
    if [[ $result != 0 ]]; then
        tail -n 40 ../../user/skhid-ui.log || true
        wineserver -k || true
    fi
    timeout 30 wineserver -w || exit 1
    exit "$result"
'
