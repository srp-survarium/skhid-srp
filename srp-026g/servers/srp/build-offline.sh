#!/usr/bin/env bash
# Builds srp_offline.exe, the server a player runs on their own computer
# (docs/notes/offline-mode.md), for i686-pc-windows-msvc like the players'
# other Windows programs: Microsoft's C runtime linked in, rust-lld
# (offline-env.sh, which tools/checks/offline_keys.sh builds with too).
#
#   tools/dev srp-026g/servers/srp/build-offline.sh [cargo build options]
#
# Prints the exe's path.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=offline-env.sh
. servers/srp/offline-env.sh
cargo build --locked --release --target "$offline_target" -p srp --bin srp_offline "$@" >&2
echo "$(dirname "$offline_libs")/release/srp_offline.exe"
