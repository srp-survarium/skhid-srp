#!/usr/bin/env bash
# frame_layer.sh build|check: exe patch 420's own shaders (frame warp's layers, docs/notes/frame-warp.md,
# "Layers"). The exe carries their bytecode (include_bytes! in the patches crate): `build` compiles
# sm_4_0/frame_layer.vs and frame_layer.ps with the game's compiler and flags (fxc.sh, /Zpr /O3) into
# client-patches/rust/patches/src/frame_warp/frame_layer.{vs,ps}.dxbc; `check` compiles them again and
# compares byte for byte with the committed blobs (the exit status says it).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
blobs=$here/../client-patches/rust/patches/src/frame_warp
mode=${1:-}
case $mode in build|check) ;; *) echo "usage: $0 build|check" >&2; exit 2 ;; esac
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
windows() { printf 'Z:%s' "$(realpath "$1" | tr / '\\')"; }
status=0
for stage in vs ps; do
  "$here/fxc.sh" /nologo /Zpr /O3 /T "${stage}_4_0" /E main /Fo "$(windows "$work")\\frame_layer.$stage.dxbc" \
    "$(windows "$here/sm_4_0/frame_layer.$stage")" >/dev/null
  if [ "$mode" = build ]; then
    cp "$work/frame_layer.$stage.dxbc" "$blobs/frame_layer.$stage.dxbc"
    echo "frame_layer.$stage.dxbc: $(wc -c <"$blobs/frame_layer.$stage.dxbc") bytes"
  elif cmp -s "$work/frame_layer.$stage.dxbc" "$blobs/frame_layer.$stage.dxbc"; then
    echo "frame_layer.$stage.dxbc: the committed bytes are its source's"
  else
    echo "frame_layer.$stage.dxbc: differs from sm_4_0/frame_layer.$stage compiled (frame_layer.sh build)" >&2
    status=1
  fi
done
exit $status
