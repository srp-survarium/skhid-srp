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
# The tactics' builders (match-server bots/tactics.rs, hazards.rs) have no source digest: the release
# builds every map's tactics again (release/build-bot-maps reuses grids only).
#
# SRP_SRCHASH_BIN: a mapdata-srchash built already (else built here under nix develop); BOT_MAP_KEYS_ROOT: the
# repository's root (else git's).
set -euo pipefail
root=${BOT_MAP_KEYS_ROOT:-$(git rev-parse --show-toplevel)}
record=$root/srp-026g/crates/mapdata/built-keys.tsv
lib=$root/srp-026g/crates/mapdata/src/lib.rs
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

# This tree's record: the digests, then each *_ALGO of mapdata/src/lib.rs with its value as written.
current() {
    printf 'SRC_GRID\t%s\n' "$grid"
    printf 'SRC_SIGHT\t%s\n' "$sight"
    sed -nE 's/^pub const ([A-Z0-9_]*ALGO[A-Z0-9_]*): u32 = ([^;]+);.*/ALGO\t\1\t\2/p' "$lib"
}
current >"$work/now.tsv"

if [[ $mode == record ]]; then
    {
        echo "# The bot maps' builders as the built files' keys last recorded them: mapdata-srchash's SRC_GRID and"
        echo "# SRC_SIGHT beside every *_ALGO number of src/lib.rs. tools/check bot-map-keys fails when a digest moved"
        echo "# and no *_ALGO of its builder did. Written by: tools/checks/bot_map_keys.sh --record"
        cat "$work/now.tsv"
    } >"$record"
    echo "bot-map-keys: recorded $(grep -c '^ALGO' "$work/now.tsv") *_ALGO numbers, SRC_GRID $grid, SRC_SIGHT $sight in $record"
    exit 0
fi

[[ -f $record ]] || { echo "bot-map-keys: no $record: write it with tools/checks/bot_map_keys.sh --record"; exit 1; }
grep -v '^#' "$record" >"$work/recorded.tsv"
if cmp -s "$work/recorded.tsv" "$work/now.tsv"; then
    echo "bot-map-keys: the builders are as recorded (SRC_GRID $grid, SRC_SIGHT $sight)"
    exit 0
fi
line() { grep -E "$1" "$2" || true; }
moved() { [[ $(line "$1" "$work/recorded.tsv") != "$(line "$1" "$work/now.tsv")" ]]; }
diff "$work/recorded.tsv" "$work/now.tsv" || true
grid_algos() { grep '^ALGO	' "$1" | grep -v '^ALGO	SIGHT_ALGO	' || true; }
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
if ((stale)); then
    echo "bot-map-keys: FAIL: the record is stale (an *_ALGO moved with its source, or the digest's rules changed):"
    echo "  re-record: tools/checks/bot_map_keys.sh --record, and commit srp-026g/crates/mapdata/built-keys.tsv"
fi
exit 1
