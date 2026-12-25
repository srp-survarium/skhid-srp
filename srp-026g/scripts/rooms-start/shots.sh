#!/usr/bin/env bash
# shots.sh <lobby_menu.swf> <out dir> [<width>x<height> ...]: screenshots of a private room's window
# as the lobby movie draws it (RoomsShots.as) in Ruffle (CPU only: lavapipe on its own virtual X
# display, never the GPU), at the game's resolutions (default 1920x1080 and 1280x720): 1, 3, 10 and
# 20 members, as the room's owner and as a member, the owner's room playing its match, 10 with
# squads marked, Artifact Hunt's vote card and create window tick, a card on Military Warehouses
# (a map only an open room shows), both votes of eight and a level room's PvP and BOT rows. Set ROOMS_SHOT to one case, e.g. open-vote-8. One PNG a case,
# <out>/<w>x<h>-<case>.png. Java and Flex from private/actionscript/tools.json, or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
out=$(readlink -f "$2")
shift 2
sizes=("$@")
[[ ${#sizes[@]} -gt 0 ]] || sizes=(1920x1080 1280x720)
mkdir -p "$out"
. "$here/../ruffle_harness.sh"
harness_work
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work" english
harness_compile "$here/RoomsShots.as" 1280,720 -source-path+="$work" -default-background-color=0x101418
cp "$lobby" "$work/lobby_menu.swf"

# case: <name> <members> <owner> <teams> <phase> [<squads' marks>]
cases=(
    "owner-1 1 1 0 0"
    "member-1-of-3 3 0 010 0"
    "owner-3 3 1 010 0"
    "owner-10 10 1 0111111111 0"
    "member-10 10 0 0101010101 0"
    "owner-20 20 1 01010101010101010101 0"
    "member-20 20 0 01010101010101010101 0"
    "owner-10-playing 10 1 0101010101 2"
    "owner-10-squads 10 1 0011001100 0 1122003300"
    # Artifact Hunt (artefact_hunt.md): its vote card (the second, map 63) and the create window.
    "vote-artefact-hunt 5 0 01010 3 - S1;M;4;0|0;61;5;1;2;0|1;63;12;3;13;0|2;117;1;1;4;0|3;65;1;2;2;0"
    "create-artefact-hunt 1 0 0 0 - S1;M;7;0|0;61;5;1;2;0|1;62;13;1;3;1|2;63;12;1;6;0|3;117;1;1;4;0|4;184;8;1;5;0|5;12;7;1;8;0|6;300;1;1;13;0 create"
    # A map only an open room's card shows (Military Warehouses, maps_dict 43, a free-for-all played
    # with a twist only: `offered` 0): its card, an FFA: Racket (mode 9), drawn with its picture.
    "vote-twists-only 5 0 01010 3 - S1;M;4;0|0;61;5;5;3;0;0;1|1;117;1;1;4;0;0;1|2;63;12;3;8;0;0;1|3;43;16;1;8;0;0;0 - C;0;61;1;0;3|C;1;43;2;0;9|C;2;117;0;0;4|C;3;63;0;0;8"
    "open-vote-8 16 0 - 3 - S1;M;8;0|0;61;5;3;2;0|1;62;13;1;3;1|2;63;12;1;6;0|3;117;1;2;4;0|4;184;8;5;5;0|5;12;7;1;12;0|6;300;2;3;13;0|7;43;16;1;8;0 open C;0;61;2;0;2|C;1;62;3;0;3|C;2;63;1;0;6|C;3;117;0;0;4|C;4;184;1;0;5|C;5;12;0;0;12|C;6;300;2;0;13|C;7;43;7;1;9"
    # A permanent level room's vote (rooms.md, "Map voting"): its PvP row first, its BOT row (the first
    # four cards, as the server sends them) second.
    "level-vote-8 2 0 - 3 - S1;M;8;0|0;61;5;1;2;0;1;1|1;67;1;1;4;0;1;1|2;73;2;1;3;0;1;1|3;79;3;1;2;0;1;1|4;63;12;3;13;0;0;1|5;184;8;1;5;0;0;1|6;12;7;1;6;0;0;1|7;43;16;1;8;0;0;0 level C;0;61;1;1;2|C;1;67;0;0;4|C;2;73;0;0;3|C;3;79;0;0;2|C;4;63;1;0;13|C;5;184;0;0;5|C;6;12;0;0;6|C;7;43;0;0;9"
    # A mission's room (rooms.md, "Mission rooms"): the owner's and a member's, New room with
    # Mission, and the list's row.
    "mission-owner 2 1 - 0 - S1;M;2;0|0;117;2;1;4;0;1;1|1;61;1;1;14;0;0;0 mission S1;Q;0|M;61;1;3;17;easy,normal,hard|T;The courier|A;The scout found the stolen medicine. |A;Take it to the radio in the church."
    "mission-member 3 0 - 0 - S1;M;2;0|0;117;2;1;4;0;1;1|1;61;1;1;14;0;0;0 mission S1;Q;0|M;61;1;3;17;easy,normal,hard|T;The courier|A;The scout found the stolen medicine. |A;Take it to the radio in the church."
    "mission-new 1 1 - 0 - S1;M;2;0|0;117;2;1;4;0;1;1|1;61;1;1;14;0;0;0 mission-new S1;Q;0|M;61;1;3;17;easy,normal,hard|T;The courier|A;The scout found the stolen medicine."
    "mission-list 1 1 - 0 - S1;M;2;0|0;117;2;1;4;0;1;1|1;61;1;1;14;0;0;0 mission-list S1;Q;0|M;61;1;3;17;easy,normal,hard|T;The courier|A;The scout found the stolen medicine."
    "mission-invite 2 1 - 0 - S1;M;2;0|0;117;2;1;4;0;1;1|1;61;1;1;14;0;0;0 mission-invite S1;Q;0|M;61;1;3;17;easy,normal,hard|T;The courier|A;The scout found the stolen medicine."
    "mission-invited 1 1 - 0 - S1;M;2;0|0;117;2;1;4;0;1;1|1;61;1;1;14;0;0;0 mission-invited S1;Q;0|M;61;1;3;17;easy,normal,hard|T;The courier|A;The scout found the stolen medicine."
    "ffa-only-vote-8 10 0 - 3 - S1;M;8;0|0;46;1;1;8;0|1;47;2;1;8;0|2;48;3;3;8;0|3;49;4;1;8;0|4;50;5;3;8;0|5;51;6;1;8;0|6;52;7;3;8;0|7;53;9;1;8;0 open C;0;46;2;0;8|C;1;47;3;1;20|C;2;48;1;0;19|C;3;49;0;0;9|C;4;50;1;0;14|C;5;51;0;0;18|C;6;52;2;0;10|C;7;53;1;0;11"
)
for size in "${sizes[@]}"; do
    w=${size%x*}
    h=${size#*x}
    harness_display "$size" ffmpeg-full
    for case in "${cases[@]}"; do
        read -r name members owner teams phase squads pool view cards <<<"$case"
        [[ -z ${ROOMS_SHOT:-} || $name == "$ROOMS_SHOT" ]] || continue
        [[ ${squads:-} != - ]] || squads=
        [[ ${view:-} != - ]] || view=
        log=$work/$size-$name.log
        harness_run "$size-$name.log" -p high --no-gui --width "$w" --height "$h" \
            -Pmovie=lobby_menu.swf -Pmembers="$members" -Powner="$owner" -Pteams="$teams" \
            -Pphase="$phase" -Psquads="${squads:-}" -Ppool="${pool:-}" -Pview="${view:-}" \
            -Pcards="${cards:-}" RoomsShots.swf
        wait_for "$size-$name.log" 'SHOT ' || { tail "$log"; exit 1; }
        grep 'SHOT ready' "$log" || { tail "$log"; exit 1; }
        ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size "$size" -i "$display" -frames:v 1 "$out/$size-$name.png"
        echo "$out/$size-$name.png"
        kill "$ruffle_pid" 2>/dev/null || true
        wait "$ruffle_pid" 2>/dev/null || true
        ruffle_pid=
    done
    harness_stop
done
