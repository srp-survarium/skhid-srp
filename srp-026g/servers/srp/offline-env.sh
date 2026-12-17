# Sourced, from srp-026g, inside the dev shell (tools/dev): the environment cargo builds for
# i686-pc-windows-msvc with, as the offline server's (build-offline.sh, docs/notes/offline-mode.md):
# Microsoft's C runtime linked in, rust-lld. tools/checks/offline_keys.sh builds with it too, so what it
# runs is what the players' srp_offline.exe computes.
#
# The only C is SQLite (rusqlite's bundled libsqlite3-sys), compiled to COFF by mingw's GCC
# (SKHID_MINGW32_CC, the dev shell's), as the voice DLL's libopus is: GCC's helpers for 64-bit division
# come from its libgcc (gcc.lib), and its objects carry no SafeSEH table. bcrypt.lib, which the pinned
# MSVC libraries lack, is made from its one name.
: "${SKHID_MINGW32_CC:?run inside the dev shell (tools/dev)}"
: "${SKHID_MSVC_LIB:?run inside the dev shell (tools/dev)}"
offline_target=i686-pc-windows-msvc
# A fixed folder: the link flags name it, and flags that change rebuild everything.
offline_libs=${CARGO_TARGET_DIR:-target}/$offline_target/offline-libs
mkdir -p "$offline_libs"
offline_libs=$(cd "$offline_libs" && pwd)
cp -f "$("$SKHID_MINGW32_CC" -print-libgcc-file-name)" "$offline_libs/gcc.lib"
printf 'LIBRARY bcrypt.dll\nEXPORTS\nBCryptGenRandom@16\n' > "$offline_libs/bcrypt.def"
llvm-dlltool -m i386 -k -d "$offline_libs/bcrypt.def" -l "$offline_libs/bcrypt.lib"
# Nix supplies rust-lld inside the sysroot.
offline_rust_host=$(rustc -vV | sed -n 's/^host: //p')
export PATH="$(rustc --print sysroot)/lib/rustlib/$offline_rust_host/bin:$PATH"
export CC_i686_pc_windows_msvc="$SKHID_MINGW32_CC"
# mingw's headers, MSVC's runtime: no mingw stdio, no dllimport of the CRT;
# its isnan is a libmingwex function, GCC's builtin is the same test.
export CFLAGS_i686_pc_windows_msvc="-D__USE_MINGW_ANSI_STDIO=0 -D_CRTIMP= -mstackrealign -D__isnan=__builtin_isnan"
export AR_i686_pc_windows_msvc=llvm-lib
export CARGO_TARGET_I686_PC_WINDOWS_MSVC_LINKER=rust-lld
export CARGO_TARGET_I686_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/SAFESEH:NO -C link-arg=/DEBUG:NONE -C link-arg=/Brepro -L native=$SKHID_MSVC_LIB -L native=$offline_libs -l static=gcc"
