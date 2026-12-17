#!/usr/bin/env bash
# offline_keys.sh: the offline server (srp_offline.exe, i686-pc-windows-msvc) names the bots' pre-built files as the Linux
# server does (tools/check offline-keys).
#
# A built grid or sight tree is named by a key of the placed triangles' bits (mapdata::World::map_grid_key,
# mapdata::sight_key), and the players' offline servers download the files the Linux build made, by name. A float the
# i686 build derives otherwise than x86_64 Linux (a libm call: 2026-12-17, f32::sin_cos of the placements' angles) moves
# every key, and the offline lobby offers no map against bots. This builds mapdata's platform_keys example for Linux and,
# with the offline server's environment (srp-026g/servers/srp/offline-env.sh), for i686-pc-windows-msvc, runs both
# (synthetic maps with thousands of placements, and a spread of sin_cos_portable's inputs) and wants the same lines.
#
# Runs the .exe through WSL's interop, or through SRP_WINDOWS_RUN (e.g. `wine`). SRP_OFFLINE_KEYS_MAPS: a folder of
# .mapdata files whose keys are compared too (a player's game\offline\mapdata).
set -euo pipefail
root=$(git rev-parse --show-toplevel)
work=${CHECK_WORK:-}
if [[ -z $work ]]; then
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
fi
cd "$root/srp-026g"
cargo build --locked --release -p mapdata --example platform_keys
# shellcheck source=../../srp-026g/servers/srp/offline-env.sh
. servers/srp/offline-env.sh
cargo build --locked --release --target "$offline_target" -p mapdata --example platform_keys
out=$(dirname "$offline_libs")
linux=${CARGO_TARGET_DIR:-$PWD/target}/release/examples/platform_keys
windows=$out/release/examples/platform_keys.exe

maps=() windows_maps=()
if [[ -n ${SRP_OFFLINE_KEYS_MAPS:-} ]]; then
    maps=("$SRP_OFFLINE_KEYS_MAPS")
    windows_maps=("$(wslpath -w "$SRP_OFFLINE_KEYS_MAPS" 2>/dev/null || echo "$SRP_OFFLINE_KEYS_MAPS")")
fi
"$linux" "${maps[@]}" >"$work/linux.txt"
if [[ -n ${SRP_WINDOWS_RUN:-} ]]; then
    # shellcheck disable=SC2086 # a command and its words
    $SRP_WINDOWS_RUN "$windows" "${windows_maps[@]}" >"$work/windows.txt"
elif [[ -e /proc/sys/fs/binfmt_misc/WSLInterop || -e /proc/sys/fs/binfmt_misc/WSLInterop-late ]]; then
    "$windows" "${windows_maps[@]}" | tr -d '\r' >"$work/windows.txt"
else
    echo "offline-keys: cannot run $windows here (no WSL interop): set SRP_WINDOWS_RUN, e.g. to wine"
    exit 1
fi
lines=$(wc -l <"$work/linux.txt")
((lines >= 9)) || { echo "offline-keys: the Linux run printed $lines lines"; cat "$work/linux.txt"; exit 1; }
if ! diff "$work/linux.txt" "$work/windows.txt" >"$work/diff.txt"; then
    echo "offline-keys: i686-pc-windows-msvc derives other keys than Linux (< Linux, > the offline server):"
    head -n 40 "$work/diff.txt"
    exit 1
fi
echo "offline-keys: $lines lines the same on Linux and i686-pc-windows-msvc"
cat "$work/linux.txt"
