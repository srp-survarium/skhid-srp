#!/usr/bin/env bash
# frame_layer.sh build|check: exe patches 420's and 425's own shaders (frame warp's layers, glass and gun layer,
# docs/notes/frame-warp.md, "Layers", "Aimed optics", "The gun layer"). The exe carries their bytecode (include_bytes! in
# the patches crate): `build` compiles sm_4_0/frame_layer.vs, frame_layer.ps, frame_glass.ps and frame_world.vs with the
# game's compiler and flags (fxc.sh, /Zpr /O3) into client-patches/rust/patches/src/frame_warp/<name>.dxbc;
# `check` compiles them again and compares byte for byte with the committed blobs (the exit status says it).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
blobs=$here/../client-patches/rust/patches/src/frame_warp
mode=${1:-}
case $mode in build|check) ;; *) echo "usage: $0 build|check" >&2; exit 2 ;; esac
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
windows() { printf 'Z:%s' "$(realpath "$1" | tr / '\\')"; }
status=0
for name in frame_layer.vs frame_layer.ps frame_glass.ps frame_world.vs; do
  stage=${name##*.}
  "$here/fxc.sh" /nologo /Zpr /O3 /T "${stage}_4_0" /E main /Fo "$(windows "$work")\\$name.dxbc" \
    "$(windows "$here/sm_4_0/$name")" >/dev/null
  if [ "$mode" = build ]; then
    cp "$work/$name.dxbc" "$blobs/$name.dxbc"
    echo "$name.dxbc: $(wc -c <"$blobs/$name.dxbc") bytes"
  elif cmp -s "$work/$name.dxbc" "$blobs/$name.dxbc"; then
    echo "$name.dxbc: the committed bytes are its source's"
  else
    echo "$name.dxbc: differs from sm_4_0/$name compiled (frame_layer.sh build)" >&2
    status=1
  fi
done
exit $status
