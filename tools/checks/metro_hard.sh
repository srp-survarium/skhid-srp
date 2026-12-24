#!/usr/bin/env bash
# Patches 420 to 423, the Metro workshop weapons: the mechanism's three bytes saved and loaded, aim and
# sprint refused, the pressure's muzzle speed, the flame's cone, the shown projectiles, the sound's pitch.
set -euo pipefail
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
exe=${SKHID_ORIGINAL_EXE:-$main/private/function-map/inputs/026g/survarium.exe}
cd srp-026g
unicorn=$(nix build --no-link --print-out-paths --inputs-from . nixpkgs#python3Packages.unicorn)
nix develop -c bash -c '
    set -euo pipefail
    py=$(python3 -c "import sys; print(\"python%d.%d\" % sys.version_info[:2])")
    export PYTHONPATH="$1/lib/$py/site-packages" SRP_026G_EXE="$2"
    cd client-patches
    python3 -u check_metro_hard_026g.py "$2"
' metro-hard "$unicorn" "$exe"
