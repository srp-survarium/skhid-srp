#!/usr/bin/env bash
# bot_map_keys.sh: the bots' built maps keep their names (tools/check bot-map-keys).
# A built grid, sight tree or tactics file is named by mapdata's source digests (mapdata-srchash:
# SRC_GRID, SRC_SIGHT, the memo SITEs; they read the builder's sources, the pinned toolchain, the
# workspace's profiles and the Cargo.lock entries of the crates the builder's items name) and the
# map file; no key reads the game data (the grids fly a fixed fastest bot). A server finds no file of
# another name and offers no map without its files: at release 82 a new dependency of one crate
# (#3129) moved SRC_GRID and no map against bots would have been offered (#3136). This compares the
# digests with the last release's (026g-rev<REVISION>): moved, while release/bot-data.tsv still
# lists the files that release had, is a failure (the maps rebuilt and listed, or the change that
# moved them undone; `mapdata-srchash srp-026g --diff <other srp-026g>` says which items moved).
# Both trees are digested by this tree's mapdata-srchash, so a change of the digest's own rules
# (crates/mapdata-srchash/src/lib.rs since the tag) counts as moved: it renames every file.
set -euo pipefail
root=$(git rev-parse --show-toplevel)
work=${CHECK_WORK:?run by tools/check}
rev=$(sed -n 's/^REVISION = \([0-9]*\).*/\1/p' "$root/srp-026g/client-patches/patch_026g.py")
tag=026g-rev$rev
git -C "$root" rev-parse -q --verify "refs/tags/$tag" >/dev/null ||
    { echo "bot-map-keys: no tag $tag here (git fetch origin tag $tag)" >&2; exit 1; }
mkdir -p "$work/live"
git -C "$root" archive "$tag" srp-026g | tar -x -C "$work/live"
digests() { grep -E '^(SRC_GRID|SRC_SIGHT|SITE) ' "$1"; }
# This tree's digests, then the tag's tree's by the same program (its roots: an item they name that
# the tag's tree lacks means the builder changed since, so the names moved).
# shellcheck disable=SC2016 # expanded by the inner bash
(cd "$root/srp-026g" && nix develop -c bash -c \
    'cargo build --release --quiet -p mapdata-srchash && target/release/mapdata-srchash . >"$1" &&
     { target/release/mapdata-srchash "$2" >"$3" 2>"$3.err" || true; }' \
    _ "$work/here.txt" "$work/live/srp-026g" "$work/live.txt")
rules_moved=0
git -C "$root" diff --quiet "$tag" -- srp-026g/crates/mapdata-srchash/src/lib.rs || rules_moved=1
if ((!rules_moved)) && [[ -s $work/live.txt && $(digests "$work/here.txt") == "$(digests "$work/live.txt")" ]]; then
    echo "bot-map-keys: mapdata's grid, sight and site digests are $tag's: the built maps keep their names"
    digests "$work/here.txt"
    exit 0
fi
if ((rules_moved)); then
    echo "bot-map-keys: the digest's rules (srp-026g/crates/mapdata-srchash/src/lib.rs) changed since $tag: every name moves"
elif [[ -s $work/live.txt ]]; then
    diff <(digests "$work/live.txt") <(digests "$work/here.txt") || true
else
    echo "bot-map-keys: mapdata-srchash cannot read $tag's tree with this tree's roots ($(head -c 300 "$work/live.txt.err")): the builder changed since"
fi
if ! git -C "$root" diff --quiet "$tag" -- release/bot-data.tsv; then
    echo "bot-map-keys: the digests moved since $tag and release/bot-data.tsv changed since: the maps were built and listed anew"
    exit 0
fi
echo "bot-map-keys: the digests moved since $tag (above) and release/bot-data.tsv lists $tag's built files: every bot map's"
echo "  grid, sight or tactics file gets another name, which no server has, and no map against bots is offered."
echo "  Build and list them (release/build-bot-maps), or undo what moved them: mapdata-srchash srp-026g --diff <$tag's srp-026g>"
exit 1
