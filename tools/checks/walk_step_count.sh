#!/usr/bin/env bash
# walk_step_count.sh [most]: what a player's walk step costs in the built exe, counted (tools/check walk-step-count).
#
# srp-026g/client-patches/count_walk_step_026g.py on the kept scene: a map as the game makes it and the players of
# a recorded match on it, 320 of them for 32 steps each, under Valgrind's callgrind. Fails when a step takes more
# instructions than `most` (the row of tools/checks.tsv has the number: lower it when a change makes the step cheaper,
# and say so in docs/PLAN-RUST-ENGINE.md, "The walk step's cost").
#
# The scene is the game's content and a match's recording, so it is no part of the repository: four files in
# private/walk-step-count of the main checkout ($SKHID_WALK_SCENE names another folder), made once:
#   shapes.txt, map.mdf            mapdata-shapes and mapdata-flat of a map's .mapdata file (cargo run -p mapdata --bin ...)
#   rec_worlds.csv, rec_motion.csv srp-rec-table of a recording on that map (cargo run -p match-server --bin srp-rec-table)
# Another scene has another count: the number of the row is this scene's.
set -euo pipefail
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
exe=${SKHID_ORIGINAL_EXE:-$main/private/function-map/inputs/026g/survarium.exe}
scene=${SKHID_WALK_SCENE:-$main/private/walk-step-count}
for file in shapes.txt map.mdf rec_worlds.csv rec_motion.csv; do
    [[ -f $scene/$file ]] || { echo "walk-step-count: no $scene/$file (this script's header says how it is made)" >&2; exit 1; }
done
cd srp-026g
# a 32-bit one: the game's code is run as it is
valgrind=$(nix build --no-link --print-out-paths --inputs-from . nixpkgs#pkgsi686Linux.valgrind | grep -v -e '-man$' -e '-dev$' -e '-doc$' | head -n 1)
nix develop -c bash -c '
    set -euo pipefail
    cd client-patches
    python3 -u count_walk_step_026g.py "$1" --shapes "$2/shapes.txt" --flat "$2/map.mdf" --worlds "$2/rec_worlds.csv" \
        --motion "$2/rec_motion.csv" --valgrind "$3/bin/valgrind" --only built --top 25 ${4:+--most "$4"}
' walk-step-count "$exe" "$scene" "$valgrind" "${1:-}"
