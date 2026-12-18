#!/usr/bin/env bash
# The website's archive reader, compiled from this checkout like release/build-site.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
common=$(dirname "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)")
work=${CHECK_WORK:?run with tools/check}
dir=$work/tools/re-kit/common/dbgrab
mkdir -p "$dir"
cp -r "$root/tools/re-kit/common/dbgrab/"{Cargo.toml,src} "$dir/"
ln -s "$common/tools/vostok-resources-db" "$work/tools/vostok-resources-db"
(cd "$dir" && "$root/tools/dev" bash -ec '
    cargo test --release
    cargo clippy --release --all-targets -- -D warnings
    cargo build --release
')
# Run the two ways of reading a real archive on overlapping filters, a
# substring in the middle of a path, and one with no matches.
. "$root/release/lib.sh"
bin=$(game_data_bin)
dbgrab=$dir/target/release/dbgrab
mkdir -p "$work/files"/{gameplay,flash_movies}
printf 'first' > "$work/files/gameplay/example.options"
printf 'second' > "$work/files/flash_movies/lobby_menu.swf"
printf 'other' > "$work/files/unwanted"
archive=$work/resources.db.patch_1
"$bin" pack --dir "$work/files" --out "$archive"
filters=(gameplay/ .options lobby no-match)
for filter in "${filters[@]}"; do
    "$dbgrab" "$archive" get "$filter" "$work/each"
done > "$work/serial.txt"
"$dbgrab" "$archive" get-many "$work/together" "${filters[@]}" > "$work/together.txt"
cmp "$work/serial.txt" "$work/together.txt"
diff -r "$work/each" "$work/together"
cmp "$work/files/gameplay/example.options" "$work/together/gameplay__example.options"
cmp "$work/files/flash_movies/lobby_menu.swf" "$work/together/flash_movies__lobby_menu.swf"
test ! -e "$work/together/unwanted"
