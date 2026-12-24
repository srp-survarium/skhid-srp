#!/usr/bin/env bash
# Portable local paired A/B runner for Player-vs-Bots (`real_bot_cost`).
#
# Usage:
#   SRP_MAPDATA_DIR=/path/to/mapdata \
#   SRP_GAME_DATA=/path/to/server-game-data.db \
#   BIN_A=/path/to/match_server_a \
#   BIN_B=/path/to/match_server_b \
#     bash srp-026g/scripts/bot-bench/run-ab.sh
#
# Instead of BIN_A / BIN_B, you may pass SRC_A / SRC_B (paths to srp-026g checkouts) and the
# runner will build each release --lib test binary with cargo. For tuning-only A/B runs, pass
# BIN_A (or SRC_A) together with SRP_BENCH_TUNING_B (BIN_B defaults to BIN_A).
#
# Optional environment variables:
#   SRP_BOT_ROUTES        override bot-routes.json (unset: <SRP_MAPDATA_DIR>/bot-routes.json, which must be there; off: none).
#                         The live server has them. Without them a team's bots roam to the enemy base's exits alone, and one with
#                         three mates about it has no play. The file has the team modes' routes: lone play is the same without
#   SRP_BOT_LEAVES        override bot-leaves.bin (unset: <SRP_MAPDATA_DIR>/bot-leaves.bin, which must be there; off: none)
#   SRP_BOT_GRASS         override bot-grass.json (unset: <SRP_MAPDATA_DIR>/bot-grass.json)
#   SRP_BENCH_GRID_CACHE  shared folder of cached bench grids (strongly recommended)
#   SRP_BENCH_TUNING_A    JSON merge patch for Arm A
#   SRP_BENCH_TUNING_B    JSON merge patch for Arm B
#   SRP_BENCH_SECONDS     a match's length in the A/B cells, s (default: offered.env's 180). A Research
#                         match also ends at its goal, 100 points: 900 is the mode's time limit
#   SRP_BENCH_ONE_SIDE    on: a head-to-head, team 1 plays by its own tuning (SRP_BENCH_SIDE1_TUNING*;
#                         nothing of it, the defaults) and team 0 by SRP_BENCH_TUNING_A / _B
#   SRP_BENCH_SIDE1_TUNING      JSON merge patch for team 1 of both arms (needs SRP_BENCH_ONE_SIDE=on)
#   SRP_BENCH_SIDE1_TUNING_A    ... of Arm A only, in place of SRP_BENCH_SIDE1_TUNING
#   SRP_BENCH_SIDE1_TUNING_B    ... of Arm B only. The arms swap the sides of the change: Arm A gives it to
#                         team 0 (SRP_BENCH_TUNING_A), Arm B to team 1 (SRP_BENCH_SIDE1_TUNING_B), or
#                         the reverse, so a map's sides cancel in each pair
#   H2H_TESTED            a head-to-head's changed team in each arm, A=<0|1>,B=<0|1>: h2h-read.py scores
#                         its wins and margin, paired by map and seed (h2h-read.log)
#   AB_TEAM               a plain A/B whose change is for one team (0 or 1) alone, as the stand-in human's:
#                         h2h-read.py --team scores that team's wins and margin by arm (ab-team-read.log)
#   SRP_BENCH_HUMAN       the place the plays take for a human, in both arms (a stand-in human run)
#   SRP_BENCH_HUMAN_PLAY  what he plays, in both arms: bot, hunter, capture or carrier (needs SRP_BENCH_HUMAN)
#   OUT_DIR               output folder (default: ./bot-bench-ab-<UTC stamp>)
#   JOBS                  parallel workers for A/B (default: 4)
#   SEEDS                 space-separated seed list (default: "7 8 9 10 11 12")
#   MODES                 space-separated modes: tdm batt timed research factions hunt, or the lone ones, a run of their own
#                         (see "Lone play" below; default: "tdm batt"; any other word stops the run; timed = Timed
#                         batteries, mode 3: SRP_MAPDATA_DIR needs the level_<nn>_day_3.mapdata files;
#                         research = Research, mode 5: SRP_MAPDATA_DIR needs the level_<nn>_day_5.mapdata
#                         files, and SRP_GAME_DATA the maps' Research units. A Research bench: MODES=research;
#                         factions = Faction Wars: the Batteries map with SRP_BENCH_FACTION_WARS=on, the bots armed
#                         by the server's own faction arming; a build without that setting fails the cell;
#                         hunt = Artifact Hunt, mode 13, to its end: see "Artifact Hunt" below)
#   MAPS                  space-separated map numbers 1..8 (default: "1 2 3 4 5 6 7 8")
#   TIMED_MAPS            the maps of the timed cells (default: MAPS)
#   CELLS                 a file of these settings to source first (cells-digest-smoke.env,
#                         cells-digest-checkpoint.env: the refactor gate's digest runs; cells-digest-lone.env: the
#                         lone modes'; cells-ffa.env: lone play)
#   FINGERPRINT           set to 1 to write each match's per-tick fingerprint (fingerprint-<arm>-<cell>/)
#   REQUIRE_IDENTICAL     set to 1 to exit 1 unless every cell's decisions (and fingerprints) are
#                         identical in both arms (digest-compare.py): a refactor's proof
#   SIDES                 bots per side (default: 8)
#   EVENTS                set to 1 to save events-<arm>-<cell> JSONL folders
#   CPU_CHECK             set to 1 to run an uncontended JOBS=4 16-map seed 7 check on Arm B
#   NICE_LEVEL            nice priority for bench workers (default: 10)
#   SRP_BENCH_HIT_MODEL   passed to both arms when set. `on` is the game's: the player's hit shapes, the bullet's flight, the bot's own
#                         error of place. Unset, the old disc, by which the bots hit about twice as often as live: what every limit of
#                         baseline.md was recorded with but those of "A holder who stays"
#   SRP_BENCH_TIER, SRP_BENCH_ZONE_DAMAGE, SRP_BENCH_STUCK_EPISODES, SRP_BENCH_GRID_MEMO, SRP_BENCH_HUMAN_DIAL, SRP_BENCH_SCORE_SKILL
#                         passed to both arms when set (offered.env sets none of them: a team run's zones hurt
#                         nobody and its stuck episodes are not told, unless the caller says so). The skill of a tier is the
#                         live server's: the build's own defaults are the admin page's numbers (`tuning/aim.rs`, SkillTuning)
#
# Lone play (every player for himself): cells ab-read.py reads against the limits of baseline.md, "Lone play".
#   MODES                 ffa (Free for All), its twists racket cowboy roulette pistols, catch (Catch the Battery),
#                         race (Arms Race). SRP_MAPDATA_DIR needs the _8 projects' .mapdata files
#   MAPS                  the level numbers, those of the ported maps too
#   PLACES                the rooms' sizes, players in all (default: "8 10")
#   LENGTHS               short: SRP_BENCH_SECONDS, 240 s unset, over MAPS and SEEDS; end: to the rule's end or the
#                         mode's time limit, over END_MAPS and END_SEEDS (default: short; end: "3 6" and "1 2 3 4")
#   ARMS                  rooms (default): each room is one arm's. by-place: both arms play in every room, one binary:
#                         crew 0 by SRP_BENCH_TUNING_A (OFF), crew 1 by SRP_BENCH_TUNING_B (ON), and they change places
#                         between a seed's two logs, A and B
#   MIXED_TUNING          JSON merge patch under both crews' tunings of a by-place run: what two crews in one room must
#                         halve so that the room stays a live one (the trap limit)
#   CHANGE                what the ON arm changes, where a limit depends on it (ab-read.py --change): aa pace piling evade
#   SEED_OFFSET_B         added to arm B's seeds (default: 0). An A/A run needs one: equal seeds decide the same. A team run that has
#                         one is an A/A run too, of BIN_A alone
#   HOLDER                Catch the Artifact or Artifact Hunt with the stand-in who takes the artefact to a corner and stays there
#                         (cells-catch-holder.env): his place, in both arms. He is a person to the plays; HOLDER_AS_BOT=B leaves that word out in arm B,
#                         so that CHANGE=mark shows whether anything reads it. SRP_BENCH_CAMPER_{AIM,CROUCH,GUN,HEAD,HOLD_FIRE,
#                         KEEPS,SCOPED,SPOT,WATCH} are passed on (KEEPS=moving: he walks about with it instead)
#   HOLDER_SPOTS          `<map>=<x>,<y>,<z> ...`: his spot on a map (if he took it within 53 m), a replay of a recorded hold; several: one a seed,
#                         in turn (cells-catch-spots.env). A map of the run without one stops it
#   DEALT_TIER            the bots' tier in a race cell without SRP_BENCH_TIER (default: 9-10): the server deals no race
#                         to a room of the bench's lowest tier, and the cell would fail
#
# Artifact Hunt (MODES=hunt, cells-hunt.env): whole matches, each SRP_BENCH_SECONDS unset. SRP_MAPDATA_DIR needs the level_<nn>_day_ah
# .mapdata files. hunt_read.py reads its cells against the limits of baseline.md, "Artifact Hunt" (hunt-read.log); with H2H_TESTED, the
# rounds of the side that has the change.
#   SRP_BENCH_HUNT_START  `<rounds of team 0>,<rounds of team 1>,<seconds played>`: every match begins so, for how matches end
set -euo pipefail

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

usage() {
    sed -n '2,/^set -euo pipefail/{/^#/p}' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
    exit "${1:-0}"
}

case "${1:-}" in
-h | --help) usage 0 ;;
'') ;;
*) echo "run-ab.sh: unknown argument '$1' (use --help)" >&2; exit 2 ;;
esac

die() { echo "run-ab.sh: $*" >&2; exit 1; }

command -v python3 >/dev/null || die "python3 is required"
command -v xargs >/dev/null || die "xargs is required"

[[ -n ${SRP_MAPDATA_DIR:-} ]] || die "SRP_MAPDATA_DIR is required"
[[ -d $SRP_MAPDATA_DIR ]] || die "SRP_MAPDATA_DIR is not a directory: $SRP_MAPDATA_DIR"
[[ -n ${SRP_GAME_DATA:-} ]] || die "SRP_GAME_DATA is required"
[[ -f $SRP_GAME_DATA ]] || die "SRP_GAME_DATA is not a file: $SRP_GAME_DATA"

SRP_MAPDATA_DIR=$(cd "$SRP_MAPDATA_DIR" && pwd)
SRP_GAME_DATA=$(cd "$(dirname "$SRP_GAME_DATA")" && pwd)/$(basename "$SRP_GAME_DATA")
if [[ -n ${SRP_BENCH_GRID_CACHE:-} ]]; then
    mkdir -p "$SRP_BENCH_GRID_CACHE"
    SRP_BENCH_GRID_CACHE=$(cd "$SRP_BENCH_GRID_CACHE" && pwd)
fi

OUT_DIR=${OUT_DIR:-"$PWD/bot-bench-ab-$(date -u +%Y%m%dT%H%M%SZ)"}
[[ ! -e "$OUT_DIR/RUN-INFO" ]] || die "OUT_DIR already holds a run: $OUT_DIR"
mkdir -p "$OUT_DIR"
OUT_DIR=$(cd "$OUT_DIR" && pwd)

if [[ -n ${CELLS:-} ]]; then
    [[ -f $CELLS ]] || CELLS="$HERE/$CELLS"
    [[ -f $CELLS ]] || die "CELLS is not a file: $CELLS"
    # shellcheck disable=SC1090
    source "$CELLS"
fi

JOBS=${JOBS:-4}
SEEDS=${SEEDS:-"7 8 9 10 11 12"}
MODES=${MODES:-"tdm batt"}
MAPS=${MAPS:-"1 2 3 4 5 6 7 8"}
TIMED_MAPS=${TIMED_MAPS:-$MAPS}
FINGERPRINT=${FINGERPRINT:-0}
REQUIRE_IDENTICAL=${REQUIRE_IDENTICAL:-0}
SIDES=${SIDES:-8}
EVENTS=${EVENTS:-0}
CPU_CHECK=${CPU_CHECK:-0}
NICE_LEVEL=${NICE_LEVEL:-10}
ONE_SIDE=${SRP_BENCH_ONE_SIDE:-}
SIDE1_TUNING_A=${SRP_BENCH_SIDE1_TUNING_A:-${SRP_BENCH_SIDE1_TUNING:-}}
SIDE1_TUNING_B=${SRP_BENCH_SIDE1_TUNING_B:-${SRP_BENCH_SIDE1_TUNING:-}}
H2H_TESTED=${H2H_TESTED:-}
AB_TEAM=${AB_TEAM:-}
LONE_MODES="ffa racket cowboy roulette pistols catch race"
# The stand-in camper's settings the holder reads.
HOLDER_SETTINGS="CAMPER_AIM CAMPER_CROUCH CAMPER_GUN CAMPER_HEAD CAMPER_HOLD_FIRE CAMPER_KEEPS CAMPER_SCOPED CAMPER_SPOT CAMPER_WATCH"
PLACES=${PLACES:-"8 10"}
LENGTHS=${LENGTHS:-short}
END_MAPS=${END_MAPS:-"3 6"}
END_SEEDS=${END_SEEDS:-"1 2 3 4"}
ARMS=${ARMS:-rooms}
CHANGE=${CHANGE:-}
SEED_OFFSET_B=${SEED_OFFSET_B:-0}
HOLDER=${HOLDER:-}
HOLDER_AS_BOT=${HOLDER_AS_BOT:-}
HOLDER_SPOTS=${HOLDER_SPOTS:-}
case $ONE_SIDE in
'' | off | 0) ONE_SIDE= ;;
on | 1) ;;
*) die "SRP_BENCH_ONE_SIDE: '$ONE_SIDE' is no setting: on or off" ;;
esac
[[ -n $ONE_SIDE || ( -z $SIDE1_TUNING_A && -z $SIDE1_TUNING_B ) ]] ||
    die "SRP_BENCH_SIDE1_TUNING* is team 1's tuning in a head-to-head: set SRP_BENCH_ONE_SIDE=on"
[[ -z $H2H_TESTED || -n $ONE_SIDE ]] || die "H2H_TESTED scores a head-to-head: set SRP_BENCH_ONE_SIDE=on"
[[ -z $AB_TEAM || $AB_TEAM == 0 || $AB_TEAM == 1 ]] || die "AB_TEAM: '$AB_TEAM' is no team: 0 or 1"
[[ -z $AB_TEAM || -z $H2H_TESTED ]] || die "AB_TEAM reads a plain A/B, H2H_TESTED a head-to-head: one of them"
if [[ -n ${SRP_BENCH_SECONDS:-} ]]; then
    [[ $SRP_BENCH_SECONDS =~ ^[1-9][0-9]*$ ]] || die "SRP_BENCH_SECONDS: '$SRP_BENCH_SECONDS' is no whole number of seconds"
fi
if [[ -n ${SRP_BENCH_HUMAN:-} ]]; then
    [[ $SRP_BENCH_HUMAN =~ ^[0-9]+$ ]] || die "SRP_BENCH_HUMAN: '$SRP_BENCH_HUMAN' is no place number"
fi
lone=0 team=0
for mode in $MODES; do
    if [[ " $LONE_MODES " == *" $mode "* ]]; then lone=1; else team=1; fi
done
((lone + team == 1)) || die "MODES: '$MODES' has team and lone modes: their limits are not the same, run them apart"
[[ $ARMS == rooms || $ARMS == by-place ]] || die "ARMS: '$ARMS' is no setting: rooms or by-place"
[[ $SEED_OFFSET_B =~ ^[0-9]+$ ]] || die "SEED_OFFSET_B: '$SEED_OFFSET_B' is no whole number"
if [[ $lone == 1 ]]; then
    [[ -z $ONE_SIDE && -z $AB_TEAM ]] || die "SRP_BENCH_ONE_SIDE and AB_TEAM are of two teams: lone play has ARMS=by-place"
    for word in $LENGTHS; do
        [[ $word == short || $word == end ]] || die "LENGTHS: '$word' is no length: short or end"
    done
else
    [[ $ARMS == rooms && -z $CHANGE ]] || die "ARMS and CHANGE are for lone modes"
    [[ $SEED_OFFSET_B == 0 || ( -z ${BIN_B:-} && -z ${SRC_B:-} ) ]] || die "SEED_OFFSET_B: a team run on other seeds is of one program, BIN_A (or SRC_A) alone"
fi
[[ -z ${SRP_BENCH_HUNT_START:-} || $MODES == hunt ]] || die "SRP_BENCH_HUNT_START begins a match of Artifact Hunt: MODES=hunt"
if [[ $ARMS == by-place ]]; then
    [[ -z ${BIN_B:-} && -z ${SRC_B:-} ]] || die "ARMS=by-place plays both arms in one process: BIN_A (or SRC_A) alone, the arms by their tunings"
    [[ -z ${SRP_BENCH_HUMAN:-} ]] || die "ARMS=by-place: a stand-in human would be on one arm's side"
    [[ " $CHANGE " == *" aa "* || ${SRP_BENCH_TUNING_A:-} != "${SRP_BENCH_TUNING_B:-}" ]] || die "ARMS=by-place: the arms' tunings are the same (an A/A run: CHANGE=aa)"
fi
[[ " $CHANGE " != *" aa "* || $SEED_OFFSET_B != 0 ]] || die "CHANGE=aa needs SEED_OFFSET_B: on the same seeds equal arms decide the same"
[[ -z ${SRP_BENCH_HUMAN_PLAY:-} || -n ${SRP_BENCH_HUMAN:-} ]] || die "SRP_BENCH_HUMAN_PLAY is the stand-in human's: set SRP_BENCH_HUMAN"
if [[ -n $HOLDER ]]; then
    [[ $HOLDER =~ ^[0-9]+$ ]] || die "HOLDER: '$HOLDER' is no place number"
    [[ ( $MODES == catch || $MODES == hunt ) && $ARMS == rooms ]] || die "HOLDER holds the mode's artefact: MODES=catch or MODES=hunt, ARMS=rooms"
    if [[ $MODES == hunt ]]; then
        IFS=, read -r won0 won1 _ <<<"${SRP_BENCH_HUNT_START:-0,0,0}"
        (( HOLDER < SIDES ? won0 > won1 : won1 > won0 )) ||
            die "HOLDER keeps the artefact for a side that leads: that of place $HOLDER does not at SRP_BENCH_HUNT_START=${SRP_BENCH_HUNT_START:-0,0,0}"
    fi
    [[ -z ${SRP_BENCH_HUMAN:-} || $SRP_BENCH_HUMAN == "$HOLDER" ]] || die "HOLDER is the stand-in human: SRP_BENCH_HUMAN names another place"
    [[ -z $HOLDER_AS_BOT || $HOLDER_AS_BOT == B ]] || die "HOLDER_AS_BOT: '$HOLDER_AS_BOT' is no setting: B"
    [[ -n $HOLDER_AS_BOT ]] || [[ " $CHANGE " != *" mark "* ]] || die "CHANGE=mark needs HOLDER_AS_BOT=B"
    if [[ -n $HOLDER_SPOTS ]]; then
        maps_played=
        [[ " $LENGTHS " != *" short "* ]] || maps_played+=" $MAPS"
        [[ " $LENGTHS " != *" end "* ]] || maps_played+=" $END_MAPS"
        for spot in $HOLDER_SPOTS; do
            [[ $spot =~ ^[0-9]+=-?[0-9.]+,-?[0-9.]+,-?[0-9.]+$ ]] || die "HOLDER_SPOTS: '$spot' is no <map>=<x>,<y>,<z>"
        done
        for map in $maps_played; do
            [[ " $HOLDER_SPOTS" == *" $map="* ]] || die "HOLDER_SPOTS has no spot on map $map"
        done
    fi
else
    [[ -z $HOLDER_AS_BOT && -z $HOLDER_SPOTS ]] || die "HOLDER_AS_BOT and HOLDER_SPOTS are the holder's: set HOLDER"
fi
case ${SRP_BOT_ROUTES:-} in
off) SRP_BOT_ROUTES= ;;
'')
    SRP_BOT_ROUTES=$SRP_MAPDATA_DIR/bot-routes.json
    if [[ ! -f $SRP_BOT_ROUTES ]]; then
        [[ $lone == 1 ]] || die "no $SRP_BOT_ROUTES: the live server has the routes (SRP_BOT_ROUTES=off plays without)"
        SRP_BOT_ROUTES=
    fi
    ;;
*) [[ -f $SRP_BOT_ROUTES ]] || die "SRP_BOT_ROUTES is not a file: $SRP_BOT_ROUTES" ;;
esac

# A JSON merge patch (RFC 7386, objects only) over another, either may be empty: the second one's values win.
merge_tuning() {
    python3 - "$1" "$2" <<'EOF'
import json, sys
def merge(under, over):
    if not (isinstance(under, dict) and isinstance(over, dict)):
        return over
    return under | {k: merge(under.get(k), v) for k, v in over.items()}
print(json.dumps(merge(*(json.loads(patch or "{}") for patch in sys.argv[1:]))))
EOF
}
if [[ $ARMS == by-place ]]; then
    CREW0_TUNING=$(merge_tuning "${MIXED_TUNING:-}" "${SRP_BENCH_TUNING_A:-}") || die "MIXED_TUNING or SRP_BENCH_TUNING_A is no JSON"
    CREW1_TUNING=$(merge_tuning "${MIXED_TUNING:-}" "${SRP_BENCH_TUNING_B:-}") || die "MIXED_TUNING or SRP_BENCH_TUNING_B is no JSON"
fi

build_test_bin() {
    local src=$1 out_log=$2 exe
    [[ -f "$src/Cargo.toml" ]] || die "no Cargo.toml in $src"
    echo "== Building match-server --lib --release test binary in $src ==" >&2
    exe=$(
        cd "$src" &&
            nice -n "$NICE_LEVEL" cargo test -p match-server --lib --release --locked --no-run --message-format=json 2>"$out_log" |
            python3 -c '
import json, sys
exe = None
for line in sys.stdin:
    try:
        m = json.loads(line)
    except Exception:
        continue
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m.get("profile", {}).get("test"):
        exe = m.get("executable")
print(exe or "")
'
    )
    [[ -n $exe && -x $exe ]] || die "failed to build match-server test binary in $src (see $out_log)"
    printf '%s\n' "$exe"
}

ABIN=${BIN_A:-}
BBIN=${BIN_B:-}

if [[ -z $ABIN ]]; then
    [[ -n ${SRC_A:-} ]] || die "set BIN_A or SRC_A"
    built_a=$(build_test_bin "$SRC_A" "$OUT_DIR/build-A.log")
    cp "$built_a" "$OUT_DIR/BIN-A"
    ABIN="$OUT_DIR/BIN-A"
fi

if [[ -z $BBIN ]]; then
    if [[ -n ${SRC_B:-} ]]; then
        built_b=$(build_test_bin "$SRC_B" "$OUT_DIR/build-B.log")
        cp "$built_b" "$OUT_DIR/BIN-B"
        BBIN="$OUT_DIR/BIN-B"
    elif [[ $ARMS == by-place || " $CHANGE " == *" aa "* || ( $team == 1 && $SEED_OFFSET_B != 0 ) ]]; then
        BBIN="$ABIN"
    elif [[ -n ${SRP_BENCH_TUNING_B:-} || -n ${SRP_BENCH_TUNING_A:-} || $SIDE1_TUNING_A != "$SIDE1_TUNING_B" ]]; then
        BBIN="$ABIN"
    else
        die "set BIN_B or SRC_B (or SRP_BENCH_TUNING_B, or the arms' SRP_BENCH_SIDE1_TUNING_A / _B, for a tuning-only A/B)"
    fi
fi

[[ -x $ABIN ]] || die "BIN_A is not executable: $ABIN"
[[ -x $BBIN ]] || die "BIN_B is not executable: $BBIN"

# Run test binaries from a match-server directory if available (otherwise OUT_DIR).
WORK_A=${SRC_A:+"$SRC_A/servers/match-server"}
WORK_B=${SRC_B:+"$SRC_B/servers/match-server"}
[[ -n ${WORK_A:-} && -d $WORK_A ]] || WORK_A="$HERE/../../servers/match-server"
[[ -n ${WORK_B:-} && -d $WORK_B ]] || WORK_B="$HERE/../../servers/match-server"
[[ -d $WORK_A ]] || WORK_A="$OUT_DIR"
[[ -d $WORK_B ]] || WORK_B="$OUT_DIR"

{
    echo "A $ABIN"
    echo "B $BBIN"
    echo "mapdata $SRP_MAPDATA_DIR"
    echo "game_data $SRP_GAME_DATA"
    echo "routes ${SRP_BOT_ROUTES:-none}"
    [[ -z ${SRP_BOT_LEAVES:-} ]] || echo "leaves $SRP_BOT_LEAVES"
    [[ -z ${SRP_BOT_GRASS:-} ]] || echo "grass $SRP_BOT_GRASS"
    [[ -z ${SRP_BENCH_GRID_CACHE:-} ]] || echo "grid_cache $SRP_BENCH_GRID_CACHE"
    [[ -z ${SRP_BENCH_TUNING_A:-} ]] || echo "tuning_A $SRP_BENCH_TUNING_A"
    [[ -z ${SRP_BENCH_TUNING_B:-} ]] || echo "tuning_B $SRP_BENCH_TUNING_B"
    [[ -z ${SRP_BENCH_SECONDS:-} ]] || echo "seconds $SRP_BENCH_SECONDS"
    [[ -z $ONE_SIDE ]] || echo "one_side on"
    [[ -z $SIDE1_TUNING_A ]] || echo "side1_tuning_A $SIDE1_TUNING_A"
    [[ -z $SIDE1_TUNING_B ]] || echo "side1_tuning_B $SIDE1_TUNING_B"
    [[ -z $H2H_TESTED ]] || echo "h2h_tested $H2H_TESTED"
    [[ -z $AB_TEAM ]] || echo "ab_team $AB_TEAM"
    [[ -z ${SRP_BENCH_HUMAN:-} ]] || echo "human ${SRP_BENCH_HUMAN} ${SRP_BENCH_HUMAN_PLAY:-bot}"
    echo "seeds $SEEDS"
    echo "modes $MODES"
    echo "maps $MAPS"
    echo "timed_maps $TIMED_MAPS"
    echo "sides $SIDES"
    if [[ $lone == 1 ]]; then
        echo "places $PLACES"
        echo "lengths $LENGTHS"
        [[ " $LENGTHS " != *" end "* ]] || echo "end_maps $END_MAPS, end_seeds $END_SEEDS"
        echo "arms $ARMS"
        [[ -z $CHANGE ]] || echo "change $CHANGE"
        [[ $ARMS != by-place ]] || printf 'crew0_tuning %s\ncrew1_tuning %s\n' "$CREW0_TUNING" "$CREW1_TUNING"
    fi
    [[ $SEED_OFFSET_B == 0 ]] || echo "seed_offset_B $SEED_OFFSET_B"
    [[ -z $HOLDER ]] || echo "holder $HOLDER${HOLDER_AS_BOT:+, no person in arm $HOLDER_AS_BOT}"
    [[ -z $HOLDER_SPOTS ]] || echo "holder_spots $HOLDER_SPOTS"
    for name in TIER HIT_MODEL ZONE_DAMAGE STUCK_EPISODES SCORE_SKILL HUMAN_DIAL HUNT_START $HOLDER_SETTINGS; do
        name=SRP_BENCH_$name
        [[ -z ${!name:-} ]] || echo "$name ${!name}"
    done
    echo "jobs $JOBS"
    echo "started $(date -u +%FT%TZ)"
} >"$OUT_DIR/RUN-INFO"

# Save clean copies of caller inputs under non-SRP_* names so worker subshells
# can scrub ambient SRP_* variables safely before sourcing offered.env.
export BENCH_PRESET="$HERE/offered.env"
export BENCH_ABIN="$ABIN"
export BENCH_BBIN="$BBIN"
export BENCH_WORK_A="$WORK_A"
export BENCH_WORK_B="$WORK_B"
export BENCH_OUT="$OUT_DIR"
export BENCH_MAPDATA="$SRP_MAPDATA_DIR"
export BENCH_GAMEDATA="$SRP_GAME_DATA"
export BENCH_ROUTES="${SRP_BOT_ROUTES:-}"
export BENCH_LEAVES="${SRP_BOT_LEAVES:-}"
export BENCH_GRASS="${SRP_BOT_GRASS:-}"
export BENCH_GRID_CACHE="${SRP_BENCH_GRID_CACHE:-}"
export BENCH_TUNING_A="${SRP_BENCH_TUNING_A:-}"
export BENCH_TUNING_B="${SRP_BENCH_TUNING_B:-}"
export BENCH_SECONDS="${SRP_BENCH_SECONDS:-}"
export BENCH_ONE_SIDE="$ONE_SIDE"
export BENCH_SIDE1_TUNING_A="$SIDE1_TUNING_A"
export BENCH_SIDE1_TUNING_B="$SIDE1_TUNING_B"
export BENCH_HUMAN="${SRP_BENCH_HUMAN:-}"
export BENCH_HUMAN_PLAY="${SRP_BENCH_HUMAN_PLAY:-}"
export BENCH_SIDES="$SIDES"
export BENCH_EVENTS="$EVENTS"
export BENCH_FINGERPRINT="$FINGERPRINT"
export BENCH_NICE="$NICE_LEVEL"
export BENCH_TIER="${SRP_BENCH_TIER:-}"
export BENCH_HIT_MODEL="${SRP_BENCH_HIT_MODEL:-}"
export BENCH_ZONE_DAMAGE="${SRP_BENCH_ZONE_DAMAGE:-}"
export BENCH_STUCK_EPISODES="${SRP_BENCH_STUCK_EPISODES:-}"
export BENCH_GRID_MEMO="${SRP_BENCH_GRID_MEMO:-}"
export BENCH_HUMAN_DIAL="${SRP_BENCH_HUMAN_DIAL:-}"
export BENCH_SCORE_SKILL="${SRP_BENCH_SCORE_SKILL:-}"
export BENCH_HUNT_START="${SRP_BENCH_HUNT_START:-}"
export BENCH_ARMS="$ARMS"
export BENCH_CREW0_TUNING="${CREW0_TUNING:-}"
export BENCH_CREW1_TUNING="${CREW1_TUNING:-}"
export BENCH_LONE_CELL="^(${LONE_MODES// /|})([0-9]+)(end)?\$"
export BENCH_DEALT_TIER="${DEALT_TIER:-9-10}"
export BENCH_SEED_OFFSET_B="$SEED_OFFSET_B"
export BENCH_HOLDER="$HOLDER"
export BENCH_HOLDER_AS_BOT="$HOLDER_AS_BOT"
export BENCH_HOLDER_SPOTS="$HOLDER_SPOTS"
export BENCH_HOLDER_SETTINGS=
for name in $HOLDER_SETTINGS; do
    name=SRP_BENCH_$name
    [[ -z ${!name:-} ]] || BENCH_HOLDER_SETTINGS+=" $name=${!name}"
done

# What both workers do: a cell's settings (its mode word, map and seed) from a scrubbed environment, and whether its log
# is of a match that was played whole and is the cell's.
# shellcheck disable=SC2016 # variables expand inside each xargs worker subshell
cell_functions='
cell_settings() {
    local mode=$1 map=$2 seed=$3 v idx
    while IFS= read -r v; do unset "$v"; done < <(compgen -v SRP_ || true)
    # shellcheck disable=SC1090
    source "$BENCH_PRESET"
    case $mode in
    batt) idx=2 ;;
    timed) idx=3 ;;
    research) idx=5 ;;
    factions) idx=2; export SRP_BENCH_FACTION_WARS=on ;;
    tdm) idx=4 ;;
    hunt)
        idx=13
        export SRP_BENCH_SECONDS=match
        [[ -z $BENCH_HUNT_START ]] || export SRP_BENCH_HUNT_START="$BENCH_HUNT_START"
        ;;
    *)
        [[ $mode =~ $BENCH_LONE_CELL ]] || { echo "run-ab.sh: no such mode: $mode (tdm batt timed research factions hunt, or a lone one)" >&2; exit 255; }
        export SRP_BENCH_PLACES=${BASH_REMATCH[2]} SRP_BENCH_SECONDS=240 SRP_BENCH_ZONE_DAMAGE=1 SRP_BENCH_STUCK_EPISODES=1
        [[ -z $BENCH_SECONDS ]] || SRP_BENCH_SECONDS=$BENCH_SECONDS
        [[ -z ${BASH_REMATCH[3]} ]] || SRP_BENCH_SECONDS=match
        case ${BASH_REMATCH[1]} in
        ffa) idx=8 ;;
        catch) idx=19 ;;
        race) idx=20 ;;
        *) idx=8; export SRP_BENCH_TWIST=${BASH_REMATCH[1]} ;;
        esac
        [[ ${BASH_REMATCH[1]} != race ]] || export SRP_BENCH_TIER=$BENCH_DEALT_TIER
        ;;
    esac
    export SRP_BENCH_MAPS="$map/$idx"
    export SRP_BENCH_SIDES="$BENCH_SIDES"
    export SRP_BENCH_SEED="$seed"
    export SRP_MAPDATA_DIR="$BENCH_MAPDATA"
    export SRP_GAME_DATA="$BENCH_GAMEDATA"
    [[ -z $BENCH_ROUTES ]] || export SRP_BOT_ROUTES="$BENCH_ROUTES"
    [[ -z $BENCH_LEAVES ]] || export SRP_BOT_LEAVES="$BENCH_LEAVES"
    [[ -z $BENCH_GRASS ]] || export SRP_BOT_GRASS="$BENCH_GRASS"
    [[ -z $BENCH_GRID_CACHE ]] || export SRP_BENCH_GRID_CACHE="$BENCH_GRID_CACHE"
    [[ -z $BENCH_GRID_MEMO ]] || export SRP_BENCH_GRID_MEMO="$BENCH_GRID_MEMO"
    [[ -z $BENCH_TIER ]] || export SRP_BENCH_TIER="$BENCH_TIER"
    [[ -z $BENCH_HIT_MODEL ]] || export SRP_BENCH_HIT_MODEL="$BENCH_HIT_MODEL"
    [[ -z $BENCH_ZONE_DAMAGE ]] || export SRP_BENCH_ZONE_DAMAGE="$BENCH_ZONE_DAMAGE"
    [[ -z $BENCH_STUCK_EPISODES ]] || export SRP_BENCH_STUCK_EPISODES="$BENCH_STUCK_EPISODES"
    [[ -z $BENCH_HOLDER ]] || holder_settings "$map" "$seed"
}
# The stand-in who holds the artefact, and his spot on the map if it has some: one a seed, in turn.
holder_settings() {
    local map=$1 seed=$2 setting spot
    local -a spots=()
    export SRP_BENCH_CAMPER="$BENCH_HOLDER"
    for setting in $BENCH_HOLDER_SETTINGS; do export "${setting?}"; done
    for spot in $BENCH_HOLDER_SPOTS; do
        [[ $spot != "$map="* ]] || spots+=("${spot#*=}")
    done
    ((${#spots[@]} == 0)) || export SRP_BENCH_CAMPER_SPOT_AT="${spots[(seed - 1) % ${#spots[@]}]}"
}
played() {
    local mode=$1 log=$2
    # One test ran and passed: a wrong name runs 0 tests and still says "ok".
    grep -q "test result: ok. 1 passed" "$log" || return 1
    # A build that does not know SRP_BENCH_FACTION_WARS plays plain Batteries: no Faction Wars cell.
    [[ $mode != factions ]] || grep -q "faction wars: tier" "$log" || return 1
    # Nor does a build without the hunt, or one without lone play, have such a cell to show. The version is checked by lone_read.py.
    [[ $mode != hunt ]] || grep -q "hunt story: {" "$log" || return 1
    [[ ! $mode =~ $BENCH_LONE_CELL ]] || grep -q "lone sums: {" "$log"
}
'

# shellcheck disable=SC2016 # variables expand inside each xargs worker subshell
run_one_worker='
arm=$1 mode=$2 map=$3 seed=$4
(
    set -euo pipefail
    played_seed=$seed
    [[ $arm == A ]] || played_seed=$((seed + BENCH_SEED_OFFSET_B))
    cell_settings "$mode" "$map" "$played_seed"
    [[ -z $BENCH_SECONDS || $mode =~ $BENCH_LONE_CELL ]] || export SRP_BENCH_SECONDS="$BENCH_SECONDS"
    [[ -z $BENCH_ONE_SIDE ]] || export SRP_BENCH_ONE_SIDE=on
    [[ -z $BENCH_HUMAN ]] || export SRP_BENCH_HUMAN="$BENCH_HUMAN"
    [[ -z $BENCH_HOLDER || $arm == "$BENCH_HOLDER_AS_BOT" ]] || export SRP_BENCH_HUMAN="$BENCH_HOLDER"
    [[ -z $BENCH_HUMAN_PLAY ]] || export SRP_BENCH_HUMAN_PLAY="$BENCH_HUMAN_PLAY"
    [[ -z $BENCH_HUMAN_DIAL ]] || export SRP_BENCH_HUMAN_DIAL="$BENCH_HUMAN_DIAL"
    [[ -z $BENCH_SCORE_SKILL ]] || export SRP_BENCH_SCORE_SKILL="$BENCH_SCORE_SKILL"
    if [[ $BENCH_ARMS == by-place ]]; then
        bin=$BENCH_ABIN
        work=$BENCH_WORK_A
        export SRP_BENCH_ARMS=by-place SRP_BENCH_TUNING="$BENCH_CREW0_TUNING" SRP_BENCH_SIDE1_TUNING="$BENCH_CREW1_TUNING"
        [[ $arm == A ]] || SRP_BENCH_ARMS=by-place-swapped
    elif [[ $arm == A ]]; then
        bin=$BENCH_ABIN
        work=$BENCH_WORK_A
        [[ -z $BENCH_TUNING_A ]] || export SRP_BENCH_TUNING="$BENCH_TUNING_A"
        [[ -z $BENCH_SIDE1_TUNING_A ]] || export SRP_BENCH_SIDE1_TUNING="$BENCH_SIDE1_TUNING_A"
    else
        bin=$BENCH_BBIN
        work=$BENCH_WORK_B
        [[ -z $BENCH_TUNING_B ]] || export SRP_BENCH_TUNING="$BENCH_TUNING_B"
        [[ -z $BENCH_SIDE1_TUNING_B ]] || export SRP_BENCH_SIDE1_TUNING="$BENCH_SIDE1_TUNING_B"
    fi
    cell="$mode-m$map-s$seed"
    if [[ $BENCH_EVENTS == 1 ]]; then
        ev="$BENCH_OUT/events-$arm-$cell"
        mkdir -p "$ev"
        export SRP_BENCH_EVENTS="$ev"
    fi
    if [[ $BENCH_FINGERPRINT == 1 ]]; then
        fp="$BENCH_OUT/fingerprint-$arm-$cell"
        mkdir -p "$fp"
        export SRP_BENCH_FINGERPRINT="$fp"
    fi
    log="$BENCH_OUT/$arm-$cell.log"
    (cd "$work" && nice -n "$BENCH_NICE" "$bin" --ignored --nocapture --exact v026g::bots::tests::real_bot_cost) >"$log" 2>&1
    played "$mode" "$log"
) || {
    rc=$?
    printf "FAILED %s %s m%s s%s %s\n" "$arm" "$mode" "$map" "$seed" "$(date -u +%T)" >>"$BENCH_OUT/FAILED"
    # 255 (an unknown mode) stops xargs, and with it the run.
    [[ $rc != 255 ]] || exit 255
}
'

echo "== Launching paired A/B bench (JOBS=$JOBS, OUT_DIR=$OUT_DIR) =="
# `<word> <map> <seed>` of every cell of the maps $1 and seeds $2; $3 ends a lone cell's word (`end`, or nothing).
cells() {
    local seed map mode places
    for seed in $2; do
        for map in $1; do
            for mode in $MODES; do
                if [[ $lone == 1 ]]; then
                    for places in $PLACES; do
                        echo "$mode$places$3 $map $seed"
                    done
                elif [[ $mode != timed || " $TIMED_MAPS " == *" $map "* ]]; then
                    echo "$mode $map $seed"
                fi
            done
        done
    done
}
{
    if [[ $lone == 0 || " $LENGTHS " == *" short "* ]]; then cells "$MAPS" "$SEEDS" ""; fi
    if [[ $lone == 1 && " $LENGTHS " == *" end "* ]]; then cells "$END_MAPS" "$END_SEEDS" end; fi
} | while read -r word map seed; do
    printf '%s %s %s %s\n' A "$word" "$map" "$seed" B "$word" "$map" "$seed"
done | xargs -P "$JOBS" -L 1 bash -c "$cell_functions$run_one_worker" _

echo "finished_ab $(date -u +%FT%TZ)" >>"$OUT_DIR/RUN-INFO"

built_count=$(grep -rh 'grid cache: grid Built' "$OUT_DIR"/[AB]-*.log 2>/dev/null | wc -l || true)
echo "== Grid cache built count: $built_count =="
if [[ -e "$OUT_DIR/FAILED" ]]; then
    echo "== FAILED MATCHES ==" >&2
    cat "$OUT_DIR/FAILED" >&2
else
    echo "== 0 failed matches =="
fi

if [[ $CPU_CHECK == 1 ]]; then
    echo "== Running clean uncontended JOBS=4 CPU check on Arm B, every map (seed 7) =="
    export BENCH_CPU_OUT="$OUT_DIR/clean-cpu-j4"
    mkdir -p "$BENCH_CPU_OUT"
    # shellcheck disable=SC2016 # variables expand inside each xargs worker subshell
    run_cpu_worker='
mode=$1 map=$2
(
    set -euo pipefail
    cell_settings "$mode" "$map" 7
    [[ -z $BENCH_TUNING_B ]] || export SRP_BENCH_TUNING="$BENCH_TUNING_B"
    log="$BENCH_CPU_OUT/$mode-m$map-s7.log"
    (cd "$BENCH_WORK_B" && nice -n "$BENCH_NICE" "$BENCH_BBIN" --ignored --nocapture --exact v026g::bots::tests::real_bot_cost) >"$log" 2>&1
    played "$mode" "$log"
) || {
    rc=$?
    printf "FAILED cpu %s m%s %s\n" "$mode" "$map" "$(date -u +%T)" >>"$BENCH_CPU_OUT/FAILED"
    [[ $rc != 255 ]] || exit 255
}
'
    cells "$MAPS" 7 "" | xargs -P 4 -L 1 bash -c "$cell_functions$run_cpu_worker" _
    if [[ -e "$BENCH_CPU_OUT/FAILED" ]]; then cat "$BENCH_CPU_OUT/FAILED" >&2; fi
fi

echo "== Scoring results with ab-read.py =="
python3 "$HERE/ab-read.py" "$OUT_DIR" ${CHANGE:+--change "${CHANGE// /,}"} | tee "$OUT_DIR/ab-read.log"
if [[ " $MODES " == *" hunt "* ]]; then
    echo "== Reading Artifact Hunt with hunt_read.py =="
    python3 "$HERE/hunt_read.py" "$OUT_DIR" ${H2H_TESTED:+--tested "$H2H_TESTED"} | tee "$OUT_DIR/hunt-read.log"
elif [[ -n $H2H_TESTED ]]; then
    echo "== Scoring the head-to-head with h2h-read.py =="
    python3 "$HERE/h2h-read.py" "$OUT_DIR" --tested "$H2H_TESTED" | tee "$OUT_DIR/h2h-read.log"
fi
if [[ -n $AB_TEAM ]]; then
    echo "== Scoring team $AB_TEAM by arm with h2h-read.py =="
    python3 "$HERE/h2h-read.py" "$OUT_DIR" --team "$AB_TEAM" | tee "$OUT_DIR/ab-team-read.log"
fi
identical=0
if [[ $REQUIRE_IDENTICAL == 1 ]]; then
    echo "== Comparing decision digests with digest-compare.py =="
    python3 "$HERE/digest-compare.py" "$OUT_DIR" | tee "$OUT_DIR/digest-compare.log" || identical=1
fi
echo "done $(date -u +%FT%TZ)" >>"$OUT_DIR/RUN-INFO"

[[ ! -e "$OUT_DIR/FAILED" && ! -e "$OUT_DIR/clean-cpu-j4/FAILED" ]] || exit 1
exit "$identical"
