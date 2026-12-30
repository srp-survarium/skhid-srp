#!/usr/bin/env bash
# The native screen host and its checks against the published assets.
set -euo pipefail
export SKHID_PATCHES=${SKHID_PATCHES:-$HOME/.cache/skhid-release/patches}
tools/dev bash -ec '
    cd srp-026g/client-ui
    SKHID_UI_TABLES=$(./prepare-data.sh)
    export SKHID_UI_TABLES
    export RUST_MIN_STACK=16777216
    cargo test -Zgitoxide=fetch -Zgit=shallow-deps --locked -- --nocapture
    cargo clippy -Zgitoxide=fetch -Zgit=shallow-deps --all-targets --locked -- -D warnings
'
