#!/usr/bin/env bash
# bot_map_keys.sh: no change to the bot maps' builders ships under the old file names (tools/check bot-map-keys).
#
#   tools/checks/bot_map_keys.sh            the check (tools/check runs it)
#   tools/checks/bot_map_keys.sh --record   writes srp-026g/crates/mapdata/built-keys.tsv from this tree
#
# A built grid, sight tree or tactics file is named by a key of what its build reads: the map file's
# grid inputs, the spawns, the play area, CELL, the body, the seeds, the hazard marking and the
# builders' *_ALGO numbers. No key holds a digest of the builders' source (MAP_GRID_KEY_ALGO 3), so an
# edit that changes no built map renames no file and costs no rebuild. The *_ALGO numbers are what
# must move when a builder's output does: a grid built by other code under an old name would be read
# by the server as if it were this code's.
#
# The guard: built-keys.tsv records mapdata's source digests (mapdata-srchash: SRC_GRID, what a grid's
# build and file reach; SRC_SIGHT, a sight tree's) beside every *_ALGO number of mapdata/src/lib.rs.
# This recomputes them and fails when the record differs from the tree:
#   - SRC_GRID moved and no grid *_ALGO did (or SRC_SIGHT moved and SIGHT_ALGO did not): bump the
#     *_ALGO of the rule that changed; or, if the change cannot change a built map (a refactor, a
#     rename, code the digest reaches but the build does not run), re-record;
#   - otherwise (an *_ALGO moved with it, or the digest's rules changed): re-record, so the record
#     stays current and the PR's diff shows the change.
# `mapdata-srchash srp-026g --diff <other srp-026g>` names the items that moved a digest.
# The tactics' builders: SRC_TACTICS, a digest of match-server's bots/tactics.rs, every file under bots/tactics/ but the
# tests (tests.rs, *_tests.rs), and bots/hazards.rs, with their comment lines left out (a text digest: mapdata-srchash does
# not read match-server), beside TACTICS_ALGO. A file added under bots/tactics/ is in it by itself.
# SRC_TACTICS moved and TACTICS_ALGO did not: FAIL, as for the grid. release/build-bot-maps
# builds every tactics file again (it reuses grids only), but a release ships the files release/bot-data.tsv
# lists, checked by name only (release/release.sh step 2): with no name moved and no new build-bot-maps
# run, a tactics change with no bump would ship the old tactics. Code the tactics call in other files is
# not in it. The digest takes the files whole, the code the server runs on built tactics too: the
# files mix it with the build, and a text digest cannot tell them apart. A match-time edit costs a
# re-record with its reason in the PR; a narrower digest that missed build code would let old tactics ship.
#
# What the guard cannot see: an *_ALGO bump whose rule is switched off in the shipped tuning moves no
# file name (the key holds the switched-on rules' numbers only), and a re-record passes without a bump.
# The record's diff in the PR (built-keys.tsv) is what a reviewer judges: a digest line that moved with
# no *_ALGO line needs its reason in the PR.
#
# SRP_SRCHASH_BIN: a mapdata-srchash built already (else built here under nix develop); BOT_MAP_KEYS_ROOT: the
# repository's root (else git's).
set -euo pipefail
root=${BOT_MAP_KEYS_ROOT:-$(git rev-parse --show-toplevel)}
record=$root/srp-026g/crates/mapdata/built-keys.tsv
lib=$root/srp-026g/crates/mapdata/src/lib.rs
bots=$root/srp-026g/servers/match-server/src/v026g/bots
# tactics.rs first (TACTICS_ALGO stands in it), then its parts by name.
tactics_files=("$bots/tactics.rs")
while IFS= read -r part; do tactics_files+=("$bots/tactics/$part"); done < <(
    cd "$bots/tactics" && find . -name '*.rs' ! -name 'tests.rs' ! -name '*_tests.rs' | sed 's,^\./,,' | LC_ALL=C sort)
((${#tactics_files[@]} > 1)) || { echo "bot-map-keys: no parts of tactics.rs under $bots/tactics"; exit 1; }
tactics_files+=("$bots/hazards.rs")
mode=check
case ${1:-} in
--record) mode=record ;;
'') ;;
*) echo "usage: $0 [--record]" >&2; exit 2 ;;
esac
work=${CHECK_WORK:-}
if [[ -z $work ]]; then
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
fi

# This tree's source digests.
if [[ -n ${SRP_SRCHASH_BIN:-} ]]; then
    "$SRP_SRCHASH_BIN" "$root/srp-026g" >"$work/here.txt"
else
    # shellcheck disable=SC2016 # expanded by the inner bash
    (cd "$root/srp-026g" && nix develop -c bash -c \
        'cargo build --release --quiet -p mapdata-srchash && target/release/mapdata-srchash . >"$1"' _ "$work/here.txt")
fi
digest() { sed -n "s/^$1 \([0-9a-f]*\)$/\1/p" "$work/here.txt"; }
grid=$(digest SRC_GRID) sight=$(digest SRC_SIGHT)
[[ -n $grid && -n $sight ]] || { echo "bot-map-keys: mapdata-srchash printed no SRC_GRID/SRC_SIGHT: $(head -c 300 "$work/here.txt")"; exit 1; }
tactics=$(for f in "${tactics_files[@]}"; do grep -v '^[[:space:]]*//' "$f"; done | sha256sum | cut -c1-32)

# This tree's record: the digests, then each *_ALGO of mapdata/src/lib.rs with its value as written.
current() {
    printf 'SRC_GRID\t%s\n' "$grid"
    printf 'SRC_SIGHT\t%s\n' "$sight"
    printf 'SRC_TACTICS\t%s\n' "$tactics"
    sed -nE 's/^(pub(\([^)]*\))? )?const ([A-Z0-9_]*ALGO[A-Z0-9_]*): u32 = ([^;]+);.*/ALGO\t\3\t\4/p' "$lib" "${tactics_files[0]}"
}
current >"$work/now.tsv"

if [[ $mode == record ]]; then
    {
        echo "# The bot maps' builders as the built files' keys last recorded them: mapdata-srchash's SRC_GRID and"
        echo "# SRC_SIGHT, and SRC_TACTICS (match-server's bots/tactics.rs, tactics/ and hazards.rs, no comments), beside every"
        echo "# *_ALGO number of src/lib.rs and TACTICS_ALGO. tools/check bot-map-keys fails when a digest moved and no"
        echo "# *_ALGO of its builder did. Written by: tools/checks/bot_map_keys.sh --record"
        cat "$work/now.tsv"
    } >"$record"
    echo "bot-map-keys: recorded $(grep -c '^ALGO' "$work/now.tsv") *_ALGO numbers, SRC_GRID $grid, SRC_SIGHT $sight, SRC_TACTICS $tactics in $record"
    exit 0
fi

[[ -f $record ]] || { echo "bot-map-keys: no $record: write it with tools/checks/bot_map_keys.sh --record"; exit 1; }
grep -v '^#' "$record" >"$work/recorded.tsv"
if cmp -s "$work/recorded.tsv" "$work/now.tsv"; then
    echo "bot-map-keys: the builders are as recorded (SRC_GRID $grid, SRC_SIGHT $sight, SRC_TACTICS $tactics)"
    exit 0
fi
line() { grep -E "$1" "$2" || true; }
moved() { [[ $(line "$1" "$work/recorded.tsv") != "$(line "$1" "$work/now.tsv")" ]]; }
diff "$work/recorded.tsv" "$work/now.tsv" || true
grid_algos() { grep '^ALGO	' "$1" | grep -v '^ALGO	SIGHT_ALGO	' | grep -v '^ALGO	TACTICS_ALGO	' || true; }
stale=1
if moved '^SRC_GRID'; then
    if [[ $(grid_algos "$work/recorded.tsv") == "$(grid_algos "$work/now.tsv")" ]]; then
        echo "bot-map-keys: FAIL: SRC_GRID moved and no grid *_ALGO did: a grid built by this code would keep the old name."
        echo "  A real builder change (a pass keeps, makes or prices other links: a new rule in grid/gap.rs, a jump's press"
        echo "  window, a flight's tick): bump the *_ALGO of that rule (mapdata/src/lib.rs, e.g. GAP_LINKS_ALGO)."
        echo "  A change that cannot change a built grid (a log line or a counter in a pass, a rename, code the server runs"
        echo "  on a built grid that the digest also reaches, such as the route search): re-record,"
        echo "  tools/checks/bot_map_keys.sh --record, and say why in the PR."
        echo "  Which items moved: mapdata-srchash srp-026g --diff <base's srp-026g>"
        stale=0
    fi
fi
if moved '^SRC_SIGHT' && ! moved '^ALGO	SIGHT_ALGO	'; then
    echo "bot-map-keys: FAIL: SRC_SIGHT moved and SIGHT_ALGO did not: a sight tree built by this code would keep the old name."
    echo "  A real change of the tree (its splits, its boxes, what a node or a triangle stores): bump SIGHT_ALGO."
    echo "  A change that cannot change a built tree (a log line, a rename, a query the server runs on a built tree that"
    echo "  the digest also reaches): re-record, tools/checks/bot_map_keys.sh --record, and say why in the PR."
    stale=0
fi
if moved '^SRC_TACTICS' && ! moved '^ALGO	TACTICS_ALGO	'; then
    echo "bot-map-keys: FAIL: SRC_TACTICS moved and TACTICS_ALGO did not: tactics built by this code would keep the old name."
    echo "  A change of what the tactics store (hazard marks, spawn areas, regions, walkable, exits, or how a pass makes"
    echo "  them): bump TACTICS_ALGO (match-server bots/tactics.rs)."
    echo "  A change that cannot change a built file (a log line, a rename, code the server runs on built tactics):"
    echo "  re-record, tools/checks/bot_map_keys.sh --record, and say why in the PR."
    stale=0
fi
if ((stale)); then
    echo "bot-map-keys: FAIL: the record is stale (an *_ALGO moved with its source, or the digest's rules changed):"
    echo "  re-record: tools/checks/bot_map_keys.sh --record, and commit srp-026g/crates/mapdata/built-keys.tsv"
fi
exit 1
