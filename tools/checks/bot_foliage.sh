#!/usr/bin/env bash
# bot_foliage.sh: tools/check's bot-foliage: the unit tests of the script that makes the bots' leaves and grass files, its
# `--check` among them (a file that lists every bots' project, one that leaves a project out, one that lists a map as empty).
# And that release/bot-data.tsv lists both files: one without a row is neither checked nor shipped by a release, which says
# so in a note only.
# It does not see the real files: they are private, not in the repository, so it says nothing of them. The release checks its
# own (`bot_data_names_every_map` of release/lib.sh, in the preflight and in `release/bot-data check` and `add`).
set -euo pipefail
cd "$(dirname "$0")/../.."
export LEAVES_CHECK_FLAKE="git+file://$PWD?dir=srp-026g"
nix shell --impure --expr '
  let pkgs = import (builtins.getFlake (builtins.getEnv "LEAVES_CHECK_FLAKE")).inputs.nixpkgs
    { system = builtins.currentSystem; };
  in pkgs.python3.withPackages (p: [ p.numpy ])
' --command python3 -B -m unittest discover -s srp-026g/scripts/foliage-volumes -p 'test_*.py'
for file in mapdata/bot-leaves.bin mapdata/bot-grass.json; do
    grep -q "^$file"$'\t' release/bot-data.tsv || { echo "bot-foliage: FAIL: release/bot-data.tsv has no row of $file: put it back (release/bot-data add)"; exit 1; }
done
echo "bot-foliage: the script's tests pass, and release/bot-data.tsv lists both files. NOT CHECKED: the real bot-leaves.bin and bot-grass.json (private files)"
