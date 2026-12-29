#!/usr/bin/env bash
# The Rust movie host and its checks against the published assets.
set -euo pipefail
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
export SKHID_FLASH_TOOLS=${SRP_AS_TOOLS:-$main/private/actionscript/tools.json}
export SKHID_PATCHES=${SKHID_PATCHES:-$HOME/.cache/skhid-release/patches}
java=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["java"])' "$SKHID_FLASH_TOOLS")
tools/dev bash -ec '
    export PATH="$(dirname "$1"):$PATH"
    cd srp-026g/client-ui
    cargo test -Zgitoxide=fetch -Zgit=shallow-deps --locked -- --nocapture
    cargo clippy -Zgitoxide=fetch -Zgit=shallow-deps --all-targets --locked -- -D warnings
' rust-ui "$java"
