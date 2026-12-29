#!/usr/bin/env bash
# Build the optional UI DLL under tools/dev. No installation or release.
set -euo pipefail
cd "$(dirname "$0")"
SKHID_UI_TABLES=$(./prepare-data.sh)
export SKHID_UI_TABLES
host=$(rustc -vV | sed -n 's/^host: //p')
export PATH="$(rustc --print sysroot)/lib/rustlib/$host/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export CARGO_TARGET_I686_PC_WINDOWS_MSVC_LINKER=rust-lld
export CARGO_TARGET_I686_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/Brepro -C link-arg=/DEBUG:NONE -C link-arg=/IGNORE:4099"
options=(-Zgitoxide=fetch -Zgit=shallow-deps --locked --target i686-pc-windows-msvc --release --lib)
case ${1:-} in
    --probe) options+=(--example d3d11);;
    '') ;;
    *) echo "usage: $0 [--probe]" >&2; exit 2;;
esac
cargo build "${options[@]}"
dll="$CARGO_TARGET_DIR/i686-pc-windows-msvc/release/skhid_ui.dll"
exports=$(llvm-readobj --file-headers --coff-exports "$dll")
grep -q 'Machine: IMAGE_FILE_MACHINE_I386' <<<"$exports"
grep -q 'Name: skhid_ui_v1$' <<<"$exports"
echo "$dll"
if [[ ${1:-} == --probe ]]; then
    cargo clippy "${options[@]}" -- -D warnings
fi
