#!/usr/bin/env bash
# The 0.100b exe patch ao_contact (srp-0100b/client-patches/README.md section 4): its four pairs
# match the stock exe, and effect_ssao_accumulation::compile asks for ssao_contact.ps in both
# techniques with the stock texture bindings (Unicorn).
set -euo pipefail
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
exe=${SKHID_0100B_EXE:-$main/private/function-map/inputs/0100b/survarium.exe}
unicorn=$(nix build --no-link --print-out-paths --inputs-from ./srp-026g nixpkgs#python3Packages.unicorn)
nix develop ./srp-026g -c bash -c '
    set -euo pipefail
    py=$(python3 -c "import sys; print(\"python%d.%d\" % sys.version_info[:2])")
    export PYTHONPATH="$1/lib/$py/site-packages"
    python3 srp-0100b/client-patches/ao-contact/ao_contact_0100b.py check "$2"
' ao-contact-0100b "$unicorn" "$exe"
