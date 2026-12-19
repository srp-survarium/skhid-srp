#!/usr/bin/env bash
# frame_picture.sh build|check: the programs of exe patch 420's pictures between frames (frame warp,
# docs/notes/frame-warp.md, "Pictures between frames"). The exe carries their bytecode (include_bytes! in
# the patches crate): sm_4_0/frame_picture.vs (vs_4_0), and sm_4_0/present.ps (ps_4_0) itself, the source
# the pack render-scale builds the engine's screen image from (present_pack.py), compiled a second time with
# the same compiler and flags (fxc.sh, /Zpr /O3), so a picture is turned by the frame's own program.
# `build` writes client-patches/rust/patches/src/frame_warp/{frame_picture.vs,present.ps}.dxbc; `check`
# compiles them again and compares byte for byte with the committed blobs (the exit status says it).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
blobs=$here/../client-patches/rust/patches/src/frame_warp
mode=${1:-}
case $mode in build|check) ;; *) echo "usage: $0 build|check" >&2; exit 2 ;; esac
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
windows() { printf 'Z:%s' "$(realpath "$1" | tr / '\\')"; }
status=0
for program in frame_picture.vs:vs_4_0 present.ps:ps_4_0; do
  name=${program%%:*}
  profile=${program##*:}
  "$here/fxc.sh" /nologo /Zpr /O3 /T "$profile" /E main /Fo "$(windows "$work")\\$name.dxbc" \
    "$(windows "$here/sm_4_0/$name")" >/dev/null
  if [ "$mode" = build ]; then
    cp "$work/$name.dxbc" "$blobs/$name.dxbc"
    echo "$name.dxbc: $(wc -c <"$blobs/$name.dxbc") bytes"
  elif cmp -s "$work/$name.dxbc" "$blobs/$name.dxbc"; then
    echo "$name.dxbc: the committed bytes are its source's"
  else
    echo "$name.dxbc: differs from sm_4_0/$name compiled (frame_picture.sh build)" >&2
    status=1
  fi
done
exit $status
