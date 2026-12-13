"""Install the five Rising Sun plates as individual appearances."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import painted  # noqa: E402
from project import STORIES  # noqa: E402

# The material names and the texture names must each retain their native lengths.
# Only the complete Save Room model carries its fourth painted surface.
SURFACES = {
    'bread': {
        'weapons/assault/ak_74m/ak_74m_stock_plastic': 'bun_12_stock_plastic',
        'weapons/assault/ak_74n/ak_74n': 'bun_12',
        'weapons/shotguns/saiga_12s/saiga_12s': 'last_bun1',
        'weapons/shotguns/vepr_12/vepr_12': 'bun_v12',
    },
    'save': {
        'weapons/smg/kriss_vector/kriss_vector_body': 'console_save_body',
        'weapons/smg/kriss_vector/kriss_vector_mag': 'console_save_mag',
        'weapons/smg/kriss_vector/kriss_vector_stock': 'console_save_stock',
        'weapons/modules/suppressors/defiance_hps4gsk_suppressor': 'saveroom_console_suppressor',
    },
    'snip': {
        f'weapons/assault/scar_h/scar_h_{part}': f'snip_h_{part}'
        for part in ('grip', 'handguard', 'mag', 'receiver', 'sight', 'stock')
    },
    'rush': {'weapons/assault/ash_12/ash_12': 'nap_12'},
    'pop': {'weapons/smg/fn_p90/fn_p90': 'bubble'},
}


def materials(files, maps, key):
    for path, name in SURFACES[key].items():
        config = painted.renderer.config_strings((files / f'material_instances/{path}.material').read_bytes())
        texture = config['material.g_stage.effect.texture_diffuse.value']
        target = {'ak74n': 'bun12', 'kriss_vector_suppressor': 'console_save_suppressor'}.get(Path(texture).name)
        yield path, painted.Material(name, maps / key / 'textures' / texture, ('', '_smap'), target,
                                     whole_only='/suppressors/' in path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('maps', 'packs', 'stock', 'base-19'):
        parser.add_argument('--' + name, type=Path, required=True)
    parser.add_argument('--game-data', default='srp-game-data')
    painted.options(parser)
    parser.set_defaults(modules=(45, 49), decal_uv=(28, 32), own_camo=25)
    args = parser.parse_args()
    files = args.packs / f'weapon-modules-{args.modules[0]}' / 'files'
    rows = {r['body']: r for r in painted.camo.rows()}
    batch = []
    for key, model, _ in STORIES:
        row = rows[f'risingsun_{key}']
        assert row['weapon'] == model
        batch.append((row, dict(materials(files, args.maps, key))))
    painted.build(args, batch, 'Rising Sun (3391–3395, scripts/weapon-own-camo/risingsun)',
                  bases=[args.base_19], ports=[args.packs / name for name in
                                              ('weapons-031-13', 'weapons-046-13', 'weapons-069-19')])


if __name__ == '__main__':
    main()
