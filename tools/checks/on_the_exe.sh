#!/usr/bin/env bash
# on_the_exe.sh <name>: srp-026g/client-patches/check_<name>_026g.py, which runs code of the game in Unicorn:
# the original exe's and that of the exe this tree builds.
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
    python3 -u "check_$2_026g.py" "$3"
' on-the-exe "$unicorn" "$1" "$exe"
