#!/usr/bin/env bash
# Exercise the comparison tool on archived client output. Fresh GPU runs use render_modes.py --render.
set -euo pipefail
common=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
fixtures="$common/private/renders/v011-radar-weathers/mode-captures-1"
export VOSTOK_FLAKE="git+file://$PWD?dir=srp-026g"
python=$(nix build --no-link --print-out-paths --impure --expr '
  let pkgs = import (builtins.getFlake (builtins.getEnv "VOSTOK_FLAKE")).inputs.nixpkgs
    { system = builtins.currentSystem; };
  in pkgs.python3.withPackages (p: [ p.numpy p.pillow ])
')
compare_modes() {
    "$python/bin/python3" -I srp-026g/scripts/v011-weather/render_modes.py \
        "$fixtures/db_static_dictionaries" "$fixtures/references" "$1"
}
compare_modes "$fixtures/modes" > "$CHECK_WORK/results.tsv"
diff -u "$fixtures/results.tsv" "$CHECK_WORK/results.tsv"

# The first ID in this dictionary is day 286. Reproduce the failed
# Research capture, then substitute rain from the same camera.
for sample in "$fixtures/blank-704.png" "$fixtures/modes/274/factory_upper.png"; do
    trial=$(mktemp -d "$CHECK_WORK/case.XXXXXX")
    mkdir "$trial/286"
    ln -s "$sample" "$trial/286/factory_upper.png"
    if compare_modes "$trial" > "$trial/log" 2>&1; then
        echo "accepted $sample in a day view" >&2
        exit 1
    fi
    grep -F '286/factory_upper differs from day' "$trial/log"
done
