#!/usr/bin/env bash
# 0.21d patch 6: effect_ssao_accumulation::compile names ssao_contact and ssao_contact_hq for its two
# techniques' pixel shaders; every other call and argument the original's (Unicorn).
set -euo pipefail
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
exe=${SKHID_ORIGINAL_EXE_021D:-$main/private/function-map/inputs/021d/survarium.exe}
cd srp-026g
unicorn=$(nix build --no-link --print-out-paths --inputs-from . nixpkgs#python3Packages.unicorn)
nix develop -c bash -c '
    set -euo pipefail
    py=$(python3 -c "import sys; print(\"python%d.%d\" % sys.version_info[:2])")
    export PYTHONPATH="$1/lib/$py/site-packages"
    cd ../srp-021d/client-patches
    python3 check_ao_contact.py "$2"
' ao-contact-021d "$unicorn" "$exe"
