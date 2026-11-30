#!/usr/bin/env bash
# Compare both games on the archived retail sources and the read-back movement pack.
set -euo pipefail
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
reference="$main/private/controller-animation-069d/playback-v6.tar.gz"
porter="$main/private/release-tools/vostok-port"
original="$main/private/function-map/inputs/026g/survarium.exe"
work=${CHECK_WORK:?run with tools/check character-playback}
tar -xzf "$reference" -C "$work"
unicorn=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#python3Packages.unicorn)
numpy=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#python3Packages.numpy)
tools/dev bash -c '
    set -eu
    version=$(python3 -c "import sys; print(\"python%d.%d\" % sys.version_info[:2])")
    export PYTHONPATH="$1/lib/$version/site-packages:$2/lib/$version/site-packages"
    cd srp-026g/client-patches
    python3 patch_026g.py "$3" "$4/game.exe"
    python3 -u ../scripts/character-animation-069/verify_playback.py "$4/retail.exe" "$4/game.exe" "$5" "$4/donor" "$4/mounted" "$4/original"
' character-playback "$unicorn" "$numpy" "$original" "$work" "$porter"
