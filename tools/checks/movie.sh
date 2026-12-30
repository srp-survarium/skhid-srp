#!/usr/bin/env bash
# movie.sh <movie> <out.swf>: this checkout's movie (srp-026g/flash/<movie>, flash_tree.py build)
# over the original its movie.json names. An optional third argument builds a harness copy of the tree.
# The original is kept by its sha256 in
# ~/.cache/skhid-checks/originals; the first time it is taken out of its patch in the release cache
# ($SKHID_PATCHES, default ~/.cache/skhid-release/patches; release/build fills it), or of
# the stock resources.db ($SKHID_STOCK_DB, else the main checkout's private/release/release.env
# names it), with srp-game-data ($SRP_GAME_DATA_BIN, else built in the dev shell). So are the
# originals of the trees its glyphs.tsv takes fonts' glyphs from (flash_tree.py donors).
# Java and Flex from the main checkout's private/actionscript/tools.json, or $SRP_AS_TOOLS.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
main=$(git -C "$root" worktree list --porcelain | sed -n '1s/^worktree //p')
tools=${SRP_AS_TOOLS:-$main/private/actionscript/tools.json}
cache=${SKHID_CHECKS_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skhid-checks}/originals
field() {
    # A HUD icon can also name a donor movie. Only the top-level movie is the original.
    "${PYTHON:-python3}" -I -c 'import json, sys; print(json.load(sys.stdin)[sys.argv[1]])' "$2" \
        <"$root/srp-026g/flash/$1/movie.json"
}

# kept <movie>: the original of srp-026g/flash/<movie> in the cache
kept() {
    local sha archive bin work got
    sha=$(field "$1" movie_sha256)
    [[ -f $cache/$sha.swf ]] && return
    archive=${SKHID_PATCHES:-$HOME/.cache/skhid-release/patches}/$(field "$1" archive)
    if [[ $(field "$1" archive) == resources.db ]]; then
        archive=${SKHID_STOCK_DB:-$(sed -n 's/^SKHID_STOCK_DB=//p' "$main/private/release/release.env" 2>/dev/null)}
    fi
    [[ -f $archive ]] || { echo "movie.sh: $archive: missing (release/build downloads the listed patches)" >&2; exit 1; }
    bin=${SRP_GAME_DATA_BIN:-}
    if [[ -z $bin ]]; then
        (cd "$root" && nice -n 10 nix develop ./srp-026g -c bash -c \
            'cd srp-026g && cargo build --quiet --release -p resources-db --bin srp-game-data') >&2
        bin=$root/srp-026g/target/release/srp-game-data
    fi
    work=$(mktemp -d)
    field "$1" movie >"$work/paths"
    "$bin" get --db "$archive" --out "$work/out" --paths "$work/paths"
    got=$work/out/$(field "$1" movie)
    [[ $(sha256sum "$got" | cut -d' ' -f1) == "$sha" ]] || { echo "movie.sh: $(field "$1" movie) of $archive is not $sha" >&2; exit 1; }
    mkdir -p "$cache"
    cp "$got" "$cache/$sha.swf.$$" && mv "$cache/$sha.swf.$$" "$cache/$sha.swf"
    rm -rf "$work"
}

kept "$1"
for donor in $("${PYTHON:-python3}" "$root/tools/actionscript/flash_tree.py" donors "$root/srp-026g/flash/$1" | cut -d' ' -f1); do
    kept "$donor"
done
"${PYTHON:-python3}" "$root/tools/actionscript/flash_tree.py" --tools "$tools" --originals "$cache" \
    build "${3:-$root/srp-026g/flash/$1}" "$cache/$(field "$1" movie_sha256).swf" "$2"
