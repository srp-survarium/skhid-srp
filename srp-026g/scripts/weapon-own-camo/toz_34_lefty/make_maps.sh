#!/usr/bin/env bash
# usage: make_maps.sh <weapon-modules pack>/files <work folder> <OldStandard-Bold.otf>
# The TOZ-34 "Lefty" paint's four maps (docs/notes/weapon-camo.md, "Hand-painted paints"), painted over
# the plain TOZ-34's own by each texel's place on the gun: <work>/maps/levsha{,_nmap,_smap,_fmap}.dds,
# which ../painted.py lays over the packs. texmap.py: each texel's 3D point, normal and UV island;
# paint.py: the paint (its header says what is where); dds.py: the game's files.
# Needs Python with numpy, scipy and Pillow; the font is nixpkgs#oldstandard's.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
export LEFTY_FILES=$1 LEFTY_WORK=$2 LEFTY_FONT=$3
mkdir -p "$LEFTY_WORK"
python3 "$here/texmap.py"
python3 "$here/paint.py"
python3 "$here/dds.py"
