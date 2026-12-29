#!/usr/bin/env bash
# Compiles the programs of instructions.hlsl into compiled/<name>.dxbc with the game's own compiler
# (../../../shaders/fxc.sh). Names as arguments: only those. The results are committed; run it after a change
# of the source.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
source=$here/instructions.hlsl
mkdir -p "$here/compiled"
sed -nE 's/^[PV]S\((\w+), (\w+),.*/\1 \2/p' "$source" | while read -r name model; do
  if [ $# -gt 0 ] && [[ " $* " != *" $name "* ]]; then continue; fi
  # Without /Gis a program of model 5 lets the driver reorder its arithmetic.
  strict=; if [ "$model" = ps_5_0 ]; then strict=/Gis; fi
  if ! said=$(bash "$here/../../../shaders/fxc.sh" /nologo /Zpr /O3 $strict /T "$model" /E "$name" \
      /Fo "Z:$here/compiled/$name.dxbc" "Z:$source" </dev/null 2>&1); then
    echo "$name: $said" >&2
    exit 1
  fi
done
