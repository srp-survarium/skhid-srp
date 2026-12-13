#!/usr/bin/env bash
# usage: make_maps.sh <weapon-modules pack>/files <work folder>
# The VSS "Firebird" paint's maps (docs/notes/weapon-camo.md, "The VSS "Firebird""), painted over the
# plain VSS's own by each texel's place on the gun: <work>/maps/<texture>{,_smap,_fmap,_glow}.dds for
# vss, vss_stock_wood and sr3m_mag, which build.py lays over the packs. texmap.py: each texel's 3D
# point and normal; flow.py: the painting (art.py: its figures); paint.py: the maps; dds.py: the
# game's files.
# Needs Python with numpy, Pillow and cairosvg.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
export FIREBIRD_FILES=$1 FIREBIRD_WORK=$2
mkdir -p "$FIREBIRD_WORK"
python3 "$here/texmap.py"
python3 "$here/flow.py"
python3 "$here/paint.py"
python3 "$here/dds.py"
