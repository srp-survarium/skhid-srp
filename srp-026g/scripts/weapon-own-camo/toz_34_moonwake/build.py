"""Build The Ferryman's Toll as a separate TOZ-34 appearance with a slow emissive pulse."""

import argparse
from pathlib import Path
import sys
import tempfile

from bake import make_maps

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[1] / 'research-mode'))
import bcw  # noqa: E402
import painted  # noqa: E402

MODEL = 'models/weapons/remodel_069/toz_34/toz_34.skinned_model'
MATERIAL = 'weapons/shotguns/toz_34/toz_34'
EMISSION_OPTIONS = 'textures/weapons/smg/mp5a1/mp5a1_hw2017_emap.options'


class Moonwake(painted.Material):
    def add(self, files, added, material):
        target = super().add(files, added, material)
        path = f'material_instances/{target}.material'
        config = bcw.loads(added[path])
        effect = config['material']['g_stage']['effect']
        # The native shader measures frequency in cycles per second (renderer-026g.md §3.3).
        settings = dict(
            use_emissive=True, use_emissive_map=True, texture_emissive=target + '_emission',
            constant_emissive=(1., 1., 1., 1.), constant_emissive_multiplier=.5,
            use_emissive_flickering=True, constant_emissive_flickering_frequency=.25,
            constant_emissive_flickering_intensity=.86,
        )
        for key, value in settings.items():
            effect[key]['value'] = value
        added[path] = bcw.dump(config)
        added[f'textures/{target}_emission.dds'] = Path(f'{self.maps}_emission.dds').read_bytes()
        added[f'textures/{target}_emission.options'] = (files / EMISSION_OPTIONS).read_bytes()
        return target


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--packs', type=Path, required=True)
    parser.add_argument('--stock', type=Path, required=True)
    parser.add_argument('--game-data', default='srp-game-data')
    parser.add_argument('--resvg', default='resvg')
    parser.set_defaults(modules=(38, 40), decal_uv=(22, 24), own_camo=18)
    args = parser.parse_args()
    files = args.packs / f'weapon-modules-{args.modules[0]}/files'
    row = next(r for r in painted.camo.rows() if r['body'] == 'toz_34_moonwake')
    mesh = next(p for p in painted.renderer.rifle_parts(files, MODEL) if p.name == 'toz_34_s')
    with tempfile.TemporaryDirectory() as work:
        material = Moonwake('obolus', Path(work) / 'obolus', ('', '_smap', '_fmap'))
        make_maps(mesh, files / 'textures' / MATERIAL, material.maps, args.resvg)
        painted.build(args, [(row, {MATERIAL: material})],
                      "The Ferryman's Toll (TOZ-34, scripts/weapon-own-camo/toz_34_moonwake)")


if __name__ == '__main__':
    main()
