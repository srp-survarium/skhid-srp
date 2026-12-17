#!/usr/bin/env bash
# Patch 399: the previous cascade's cull asked once a run of one model and transform, and the
# frame's clear of the in-frustum byte without the virtual call for a static model: the same
# lists, counts and bytes as the original (Unicorn).
set -euo pipefail
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
exe=${SKHID_ORIGINAL_EXE:-$main/private/function-map/inputs/026g/survarium.exe}
cd srp-026g
unicorn=$(nix build --no-link --print-out-paths --inputs-from . nixpkgs#python3Packages.unicorn)
nix develop -c bash -c '
    set -euo pipefail
    py=$(python3 -c "import sys; print(\"python%d.%d\" % sys.version_info[:2])")
    export PYTHONPATH="$1/lib/$py/site-packages"
    cd client-patches
    python3 check_render_repeats_026g.py "$2"
' render-repeats "$unicorn" "$exe"
