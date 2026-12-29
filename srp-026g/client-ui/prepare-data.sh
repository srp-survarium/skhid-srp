#!/usr/bin/env bash
# Called from the UI workspace under tools/dev. Use the same game-data
# projection as the published lobby. Never copy a table out of executable
# code or fall back to made-up item and map identifiers.
set -euo pipefail
cd "$(dirname "$0")"
base=../../release/base.tsv
patches=../../release/patches.tsv
cache=${SKHID_PATCHES:-$HOME/.cache/skhid-release/patches}
layers=()
sources=()
while IFS=$'\t' read -r name rest; do
    case "$name" in
        resources.db.base_*) layers+=(--db "$cache/$name") ;;
        resources.db.patch_*) layers+=(--patch "$cache/$name") ;;
        *) continue ;;
    esac
    sources+=("$cache/$name")
done < <(cat "$base" "$patches")

# Host tools use their own workspace target, including in an x86 build.
(cd .. && env -u CARGO_TARGET_DIR cargo build --locked --release -p survarium --bin srp-lobby-tables) >&2
projector=../target/release/srp-lobby-tables
key=$(
    { sha256sum "$projector" "$base" "$patches"; stat -Lc '%n %s %y %i' "${sources[@]}"; } |
        sha256sum | cut -d' ' -f1
)
root="$PWD/target/lobby-tables"
dest="$root/$key"
if [[ ! -d "$dest" ]]; then
    mkdir -p "$root"
    tmp=$(mktemp -d "$root/tables.XXXXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    "$projector" "${layers[@]}" --out "$tmp" >&2
    mv -T "$tmp" "$dest" || [[ -d "$dest" ]]
fi
printf '%s\n' "$dest"
