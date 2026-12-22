#!/usr/bin/env bash
# Compile the three entry points, then run the installed HDR hooks in Unicorn.
set -euo pipefail
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
exe=${SKHID_ORIGINAL_EXE:-$main/private/function-map/inputs/026g/survarium.exe}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
source_file=$PWD/srp-026g/client-patches/rust/patches/src/vostok/hdr_output.hlsl
for entry in draw_screen scene output_color; do
    profile=ps_4_0
    if [[ $entry == draw_screen ]]; then profile=vs_4_0; fi
    tools/dev srp-026g/shaders/fxc.sh /nologo /Zpr /O3 /WX /T "$profile" /E "$entry" /Fo "Z:$tmp/$entry.dxbc" "Z:$source_file"
done
cd srp-026g
unicorn=$(nix build --no-link --print-out-paths --inputs-from . nixpkgs#python3Packages.unicorn)
nix develop -c bash -c '
    set -euo pipefail
    py=$(python3 -c "import sys; print(\"python%d.%d\" % sys.version_info[:2])")
    export PYTHONPATH="$1/lib/$py/site-packages"
    cd client-patches
    python3 check_hdr_output_026g.py "$2"
' hdr-output "$unicorn" "$exe"
