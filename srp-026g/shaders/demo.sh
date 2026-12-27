#!/usr/bin/env bash
# demo.sh build|check: the programs of the anomaly demos (exe patch 900, docs/notes/anomaly-demos.md). The exe
# carries their bytecode (include_bytes! in the patches crate): `build` compiles every sm_4_0/demo/*.vs and *.ps with
# the game's compiler and flags (fxc.sh, /Zpr /O3) into client-patches/rust/patches/src/demo_zone/<name>.dxbc;
# `check` compiles them again and compares with the committed bytes (the exit status says it).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
blobs=$here/../client-patches/rust/patches/src/demo_zone
mode=${1:-}
case $mode in build|check) ;; *) echo "usage: $0 build|check" >&2; exit 2 ;; esac
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
windows() { printf 'Z:%s' "$(realpath "$1" | tr / '\\')"; }
status=0
for source in "$here"/sm_4_0/demo/*.vs "$here"/sm_4_0/demo/*.ps; do
  name=$(basename "$source")
  if ! "$here/fxc.sh" /nologo /Zpr /O3 /WX /T "${name##*.}_4_0" /E main /Fo "$(windows "$work")\\$name.dxbc" \
    "$(windows "$source")" >"$work/log" 2>&1; then
    cat "$work/log" >&2
    exit 1
  fi
  if [ "$mode" = build ]; then
    cp "$work/$name.dxbc" "$blobs/$name.dxbc"
    echo "$name.dxbc: $(wc -c <"$blobs/$name.dxbc") bytes"
  elif cmp -s "$work/$name.dxbc" "$blobs/$name.dxbc"; then
    echo "$name.dxbc: the committed bytes are its source's"
  else
    echo "$name.dxbc: differs from sm_4_0/demo/$name compiled (demo.sh build)" >&2
    status=1
  fi
done
exit $status
