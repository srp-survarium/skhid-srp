#!/usr/bin/env bash
# Patch 497 (a part with nothing to bake is not asked to be baked) and a failed bake's line, run in Unicorn
# from the game's own code on a made-up model (check_plain_parts_026g.py, over check_bake_cache_026g.py's game).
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
    python3 -u check_plain_parts_026g.py "$2"
' plain-parts "$unicorn" "$exe"
