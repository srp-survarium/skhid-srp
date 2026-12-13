#!/usr/bin/env bash
# Builds srp_offline.exe, the server a player runs on their own computer
# (docs/notes/offline-mode.md), for i686-pc-windows-msvc like the players'
# other Windows programs: Microsoft's C runtime linked in, rust-lld.
#
#   tools/dev srp-026g/servers/srp/build-offline.sh [cargo build options]
#
# Prints the exe's path. Its only C is SQLite (rusqlite's bundled
# libsqlite3-sys), compiled to COFF by mingw's GCC (SKHID_MINGW32_CC, the dev
# shell's), as the voice DLL's libopus is: GCC's helpers for 64-bit division
# come from its libgcc (gcc.lib), and its objects carry no SafeSEH table.
# bcrypt.lib, which the pinned MSVC libraries lack, is made from its one name.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${SKHID_MINGW32_CC:?run inside the dev shell (tools/dev)}"
: "${SKHID_MSVC_LIB:?run inside the dev shell (tools/dev)}"
target=i686-pc-windows-msvc
# A fixed folder: the link flags name it, and flags that change rebuild everything.
libs=target/$target/offline-libs
mkdir -p "$libs"
cp -f "$("$SKHID_MINGW32_CC" -print-libgcc-file-name)" "$libs/gcc.lib"
printf 'LIBRARY bcrypt.dll\nEXPORTS\nBCryptGenRandom@16\n' > "$libs/bcrypt.def"
llvm-dlltool -m i386 -k -d "$libs/bcrypt.def" -l "$libs/bcrypt.lib"
# Nix supplies rust-lld inside the sysroot.
rust_host=$(rustc -vV | sed -n 's/^host: //p')
export PATH="$(rustc --print sysroot)/lib/rustlib/$rust_host/bin:$PATH"
export CC_i686_pc_windows_msvc="$SKHID_MINGW32_CC"
# mingw's headers, MSVC's runtime: no mingw stdio, no dllimport of the CRT;
# its isnan is a libmingwex function, GCC's builtin is the same test.
export CFLAGS_i686_pc_windows_msvc="-D__USE_MINGW_ANSI_STDIO=0 -D_CRTIMP= -mstackrealign -D__isnan=__builtin_isnan"
export AR_i686_pc_windows_msvc=llvm-lib
export CARGO_TARGET_I686_PC_WINDOWS_MSVC_LINKER=rust-lld
export CARGO_TARGET_I686_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/SAFESEH:NO -C link-arg=/DEBUG:NONE -C link-arg=/Brepro -L native=$SKHID_MSVC_LIB -L native=$PWD/$libs -l static=gcc"
cargo build --locked --release --target "$target" -p srp --bin srp_offline "$@" >&2
echo "$PWD/target/$target/release/srp_offline.exe"
