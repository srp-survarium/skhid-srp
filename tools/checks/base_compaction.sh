#!/usr/bin/env bash
# The base's writer against its check: skhid-compact (the players' updater's
# compaction, client/updater/logic) makes one archive of a db and two
# patches, and srp-game-data same (resources-db's reader, which shares no
# code with it) must find it to be what the game sees of them; the same
# archives must give the same bytes again, and a changed byte must be found;
# what a leave-out list covers must be gone, and the check must know it.
set -euo pipefail
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
nix develop ./srp-026g -c bash -c '
    set -euo pipefail
    (cd client/updater/logic && cargo build --quiet --locked --release --bin skhid-compact)
    (cd srp-026g && cargo build --quiet --release -p resources-db --bin srp-game-data)
'
compact=$PWD/client/updater/target/release/skhid-compact
bin=$PWD/srp-026g/target/release/srp-game-data
cd "$work"
file() { mkdir -p "$(dirname "$1")" && printf '%s' "$2" >"$1"; }
file db/gameplay/a.options 'stock a'
file db/gameplay/b.options 'stock b, replaced later'
file db/models/gun/render/mesh 'the same bytes at three paths'
file db/models/gun_camo/render/mesh 'the same bytes at three paths'
file db/startup.cfg ''
file p1/gameplay/b.options 'patch 1 b, replaced again'
file p1/textures/new.dds 'added by patch 1'
file p2/gameplay/b.options 'patch 2 b'
file p2/models/gun_gold/render/mesh 'the same bytes at three paths'
"$bin" pack --dir db --out resources.db >/dev/null
"$bin" pack --dir p1 --out resources.db.patch_1 >/dev/null
"$bin" pack --dir p2 --out resources.db.patch_2 >/dev/null
layers=(--db resources.db --patch resources.db.patch_1 --patch resources.db.patch_2)
made=$("$compact" resources.db resources.db.patch_2 resources.db.patch_1 --out one.db)
grep -qx 'files 7' <<<"$made" && grep -qx 'stored 4' <<<"$made" || { echo "skhid-compact: not 7 files in 4 places: $made"; exit 1; }
"$bin" same "${layers[@]}" --as one.db
"$compact" resources.db resources.db.patch_1 resources.db.patch_2 --out again.db >/dev/null
cmp one.db again.db
# The last byte is a file's: another byte there is found.
size=$(stat -c %s one.db)
printf 'X' | dd of=again.db bs=1 seek=$((size - 1)) conv=notrunc status=none
if "$bin" same "${layers[@]}" --as again.db >/dev/null 2>&1; then
    echo "srp-game-data same took an archive with a changed byte"
    exit 1
fi
# What a drop row leaves out: gone from the archive, and the check knows it.
printf 'textures/\ngameplay/a.options\n' >leave
made=$("$compact" resources.db resources.db.patch_1 resources.db.patch_2 --leave-out leave --out left.db)
grep -qx 'files 5' <<<"$made" || { echo "skhid-compact --leave-out: not 5 files: $made"; exit 1; }
"$bin" same "${layers[@]}" --leave-out leave --as left.db
if "$bin" same "${layers[@]}" --as left.db >/dev/null 2>&1; then
    echo "srp-game-data same took an archive without two of its paths"
    exit 1
fi
if "$bin" same "${layers[@]}" --leave-out leave --as one.db >/dev/null 2>&1; then
    echo "srp-game-data same took an archive with a path left out"
    exit 1
fi
printf 'maps/gone/\n' >idle
if "$compact" resources.db resources.db.patch_1 --leave-out idle >/dev/null 2>&1; then
    echo "skhid-compact took a leave-out rule that covers no path"
    exit 1
fi
echo "base-compaction: one archive of a db and two patches, checked file by file; the same bytes twice; a leave-out list left out"
