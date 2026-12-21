#!/usr/bin/env bash
# Build an inactive template for run.py or capture.py. Only wineboot and
# the launcher's 32-bit command probe run, never the game or updater.
set -euo pipefail

[[ $# == 2 ]] || { echo "Usage: bash $0 <game/binaries/x86> <new prefix directory>" >&2; exit 2; }
source "$(dirname -- "${BASH_SOURCE[0]}")/../../client-patches/play_skhid.sh"
x86=$1
destination=$2
[[ -d $x86/dxvk ]] || die "Expected the bundled DLLs at $x86/dxvk."
require_command wine
require_command wineserver
require_command sha256sum

# Refuse to overwrite any existing folder, even an empty one.
mkdir -m 700 -- "$destination"
WINEPREFIX=$(cd -- "$destination" && pwd -P)
export WINEPREFIX WINEARCH=wow64 WINEDEBUG=-all
export WINEDLLOVERRIDES='mscoree,mshtml,qwave=;winemenubuilder.exe=d;appwiz.cpl=d'
unset WINELOADER
WINE=$(command -v wine)
WINESERVER=$(command -v wineserver)
log="$WINEPREFIX/setup.log"
cd -- "$x86"
prepare_prefix
timeout 60 "$WINESERVER" -w >>"$log" 2>&1 || die "Wine did not stop. See $log"
install_dxvk
echo "Wine prefix template ready at $WINEPREFIX"
