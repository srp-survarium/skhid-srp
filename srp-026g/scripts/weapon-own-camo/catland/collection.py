"""Lay four Catland appearances over the existing models, decal charts and lobby icons."""
import argparse
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import painted  # noqa: E402

PORTS = ('weapons-031-13', 'weapons-046-13', 'weapons-069-20', 'rifle-scopes-19')

# Original material path and replacement basename. Binary config strings retain
# their lengths. A separately fitted magazine keeps the fitted part's finish.
DESIGNS = {
    'catland_myself': ('fn_fnc', 1194, {
        'weapons/assault/fn_fnc/fn_fnc_' + part: 'amours_' + part
        for part in ('stock', 'receiver', 'handguard', 'grip', 'mag')
    }),
    'catland_duet': ('val', 1527, {
        'weapons/sniper/vss/vss': 'duo',
        'weapons/assault/val/val_stock': 'duet_wood',
        'weapons/assault/sr3m/sr3m_mag': 'duet_mag',
    }),
    'catland_morning': ('famas', 1326, {
        'weapons/assault/famas/famas_01_069': 'night_01_069',
        'weapons/assault/famas/famas_02_069': 'night_02_069',
        'weapons/modules/mags/m4_30_round_mag_069': 'meiji_round_mag_069',
    }),
    'catland_love_set': ('mp7', 1124, {
        'weapons/smg/hk_mp7/hk_mp7_black': 'tennis_black',
        'weapons/smg/hk_mp7/hk_mp7_mag': 'tennis_mag',
    }),
}


def materials(files, maps, weapon, names):
    for path, name in names.items():
        config = painted.renderer.config_strings((files / f'material_instances/{path}.material').read_bytes())
        texture = config['material.g_stage.effect.texture_diffuse.value']
        diffuse = name.removesuffix('_069')
        # The FAMAS diffuse is shared with weapons-069. Only the roughness
        # has the port suffix. The MP7's roughness omits the colour.
        roughness = diffuse.removesuffix('_black') + '_smap' + ('_069' if name.endswith('_069') else '')
        magazine = name in ('amours_mag', 'meiji_round_mag_069', 'tennis_mag')
        yield path, painted.Material(name, maps / weapon / 'textures' / texture, ('', '_smap'),
                                     texture_name=diffuse, whole_only=magazine, roughness_name=roughness)


def options():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('maps', 'packs', 'stock', 'base-19'):
        parser.add_argument('--' + name, type=Path, required=True)
    parser.add_argument('--game-data', default='srp-game-data')
    return parser


def main():
    parser = options()
    painted.options(parser)
    parser.set_defaults(modules=(85, 86), decal_uv=(53, 54), own_camo=30)
    args = parser.parse_args()
    files = args.packs / f'weapon-modules-{args.modules[0]}' / 'files'
    rows = {r['body']: r for r in painted.camo.rows()}
    batch = []
    for key, (weapon, _, names) in DESIGNS.items():
        row = rows[key]
        assert row['weapon'] == weapon
        batch.append((row, dict(materials(files, args.maps, weapon, names))))
    painted.build(args, batch, 'Catland (3467–3470, scripts/weapon-own-camo/catland)',
                  bases=[args.base_19], ports=[args.packs / name for name in PORTS])


if __name__ == '__main__':
    main()
