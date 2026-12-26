#!/usr/bin/env bash
# Patches 425, 600, 609, 610, 613, 614, 616, 619, 621 and 622: a mission's rule in the world of every game, the commands that change it, who is let into the match, whether he is a new man or the one who left, and which player falls or is helped up, what he sees of it, whom nothing hurts, which sounds are heard, how doors stand and are drawn, what lies to be found what a short scene shows and what players have done to their own side, through the game's own code.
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
    python3 -u check_mission_rule_026g.py "$2"
    python3 -u check_mission_entry_026g.py "$2"
    python3 -u check_mission_return_026g.py "$2"
    python3 -u check_mission_squad_026g.py "$2"
    python3 -u check_mission_squad_view_026g.py "$2"
    python3 -u check_mission_harm_026g.py "$2"
    python3 -u check_mission_sounds_026g.py "$2"
    python3 -u check_mission_scenery_026g.py "$2"
    python3 -u check_mission_doors_026g.py "$2"
    python3 -u check_mission_door_leaves_026g.py "$2"
    python3 -u check_mission_scene_026g.py "$2"
    python3 -u check_mission_teleport_026g.py "$2"
    python3 -u check_mission_ease_026g.py "$2"
    python3 -u check_mission_own_fire_026g.py "$2"
' mission-rule "$unicorn" "$exe"
