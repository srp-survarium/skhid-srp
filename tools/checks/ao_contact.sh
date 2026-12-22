#!/usr/bin/env bash
# Patch 240: the SSAO pass applies the contact programs' techniques (2, 3) on a map whose ao_radius is 0
# or more and sends the radius's magnitude; the stage's first pass is drawn only when a shader that can
# follow declares its texture; nothing else changes (Unicorn).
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
    python3 check_ao_contact_026g.py "$2"
' ao-contact "$unicorn" "$exe"
