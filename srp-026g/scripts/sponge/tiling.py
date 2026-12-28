#!/usr/bin/env python3
"""Build sponge@10 from sponge@9: the cloud's dust and smoke materials tile their maps again.

python3 -I tiling.py --base <packs>/sponge-9 --out <packs>/sponge-10

The owner, of the cloud in the test of release 97: "from outside it looked fine, inside I am not
so sure". The cloud (particles/fx/artifacts/mochalka_explosion, 0.69d0's) is two emitters for its
whole time: big smoke billboards of fx/artifacts/glow_spher_distortion (8 to 11 m, 2 a second),
which fade out near the eye (DistanceAttenuation: whole from 6 m, gone at 2 m), and dust_offset's
squares of fx/artifacts/dust_tiled2 (3 to 6 m, 12 a second, about 45 alive, no near fade, gone past
20 m). So from inside the dust is what is seen, and from outside the smoke.

make_pack.py takes 0.28d0's materials without the fields 0.26g's forward effect did not read then
(its LATER_PARAMETERS), the tiling among them, so the dust drew its 128 x 128 map once across each
square instead of 4 x 4 times and the smoke its map once instead of 2 x 2: four and two times as
coarse, a blur where the squares fill the view. Every build with the Sponge that could be read
(0.28d0, 0.31a2, 0.32a4, 0.45a6, 0.46c2, 0.69d0) tiles them so and has the same two emitters,
fades, soft edges and map sizes (docs/notes/sponge.md has the table).

Exe patch 169 reads use_uv_tiling and the four *_map_tiling_*_factor fields
(CONFIG_USE_DISPLACEMENT and constant_tile_uv, as 0.44a5 draws them); the programs of both
materials' keys are pack forward-effects' (the keys: sponge.md). The factors are retail's (RETAIL
below): 0.69d0's material_instances/fx/artifacts/<name>.material, color_uv_tiling_u/v_factor and
transparency_uv_tiling_u/v_factor, as `vostok-port dump-db-config` reads them from its
resources.00.db; 0.28d0's own emissive_ and transparency_map_tiling factors are the same numbers.
Every other file is sponge@9's as it is.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

BASE = '13815a5cecf53d85fe325ac4fc23dbc7b4434f08ba82cdf72f7def9187866891'
# {material: (emissive u, v; transparency u, v)}: 0.69d0's color_ and transparency_uv_tiling factors
RETAIL = {
    'material_instances/fx/artifacts/dust_tiled2.material': ((4.0, 4.0), (1.0, 1.0)),
    'material_instances/fx/artifacts/glow_spher_distortion.material': ((2.0, 2.0), (1.0, 1.0)),
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def parameter(value):
    return {'value': value, 'is_model_parameter': True}


def tiled(data, emissive, transparency):
    material = bcw.loads(data)
    effect = material['material']['forward']['effect']
    if effect['effect_id'] != 'forward_default' or effect['use_sequence']['value'] is not False:
        sys.exit('not a forward_default material without a sequence (patch 169 tiles only those)')
    for key in ('use_uv_tiling', 'emissive_map_tiling_u_factor', 'emissive_map_tiling_v_factor',
                'transparency_map_tiling_u_factor', 'transparency_map_tiling_v_factor'):
        if key in effect:
            sys.exit(f'it has {key} already')
    effect['use_uv_tiling'] = parameter(True)
    effect['emissive_map_tiling_u_factor'], effect['emissive_map_tiling_v_factor'] = map(parameter, emissive)
    effect['transparency_map_tiling_u_factor'], effect['transparency_map_tiling_v_factor'] = map(parameter, transparency)
    return bcw.dump(material)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--base', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    manifest = (args.base / 'pack.json').read_bytes()
    if not pack_manifest.known_as(manifest, BASE):
        sys.exit(f'{args.base}: not sponge@9 (pack.json sha256 {BASE})')
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    pack = json.loads(manifest)
    files = {op['path']: (args.base / 'files' / op['path']).read_bytes()
             for op in pack['operations'] if op['op'] == 'add_file'}
    notes = []
    for path, (emissive, transparency) in RETAIL.items():
        files[path] = tiled(files[path], emissive, transparency)
        notes.append(f'{path}: use_uv_tiling, emissive maps x {emissive}, transparency maps x {transparency} '
                     f'(0.69d0\'s; exe patch 169)')
    pack['version'] = '10'
    pack['notes'] = [f'scripts/sponge/tiling.py from sponge@9 {BASE}'] + notes + pack['notes']
    args.out.mkdir()
    for path, blob in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    out = json.dumps(pack, ensure_ascii=False, indent=2).encode() + b'\n'
    (args.out / 'pack.json').write_bytes(out)
    out = pack_manifest.seal(args.out)
    print(f'pack\tsponge@10\t{sha256(out)}\t{pack["description"]}; @10: its cloud\'s dust and smoke tiled as '
          f'retail\'s (scripts/sponge/tiling.py)')


if __name__ == '__main__':
    main()
