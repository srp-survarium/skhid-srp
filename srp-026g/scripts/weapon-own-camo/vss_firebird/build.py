"""Lay the VSS "Firebird" (3390) over the packs: the VSS's three materials in its maps (make_maps.sh),
each with the glow of its ember threads, breathing as the Rem 700 "Soot"'s (0.1 Hz, 0.7).

usage: python3 build.py --maps <make_maps.sh's work>/maps --packs <packs folder> --stock <resources.db>
                        --game-data <srp-game-data>
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import painted  # noqa: E402

GLOW = painted.Glow(strength=0.5, flicker=(0.1, 0.7))
# The plain VSS's materials, the paint's name for each (as long: a binary config's strings stay in
# place) and the maps make_maps.sh writes for it (named as the plain textures). The normals stay the VSS's.
MATERIALS = {
    'weapons/sniper/vss/vss': ('zhr', 'vss'),
    'weapons/sniper/vss/vss_wood_stock': ('zhr_wood_stock', 'vss_stock_wood'),
    'weapons/assault/sr3m/sr3m_mag': ('zhrm_mag', 'sr3m_mag'),
}

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ('maps', 'packs', 'stock'):
        parser.add_argument('--' + name, type=Path, required=True)
    parser.add_argument('--game-data', default='srp-game-data')
    painted.options(parser)
    parser.set_defaults(modules=(39, 43), decal_uv=(23, 27), own_camo=19)
    args = parser.parse_args()
    row = next(row for row in painted.camo.rows() if row['body'] == 'vss_firebird')
    specs = {material: painted.Material(name, args.maps / maps, ('', '_smap', '_fmap'), glow=GLOW)
             for material, (name, maps) in MATERIALS.items()}
    painted.build(args, [(row, specs)], 'the VSS "Firebird" (3390, scripts/weapon-own-camo/vss_firebird)')
