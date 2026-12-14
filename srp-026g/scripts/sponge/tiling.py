#!/usr/bin/env python3
"""Build sponge@8 from sponge@7: the cloud's two tiled smoke materials tile their maps again.

python3 -I tiling.py --base <packs>/sponge-7 --out <packs>/sponge-8

make_pack.py takes 0.28d0's materials without the fields 0.26g's forward effect did not read then
(its LATER_PARAMETERS), the tiling among them, so the smoke of fx/artifacts/dust_tiled2 and
fx/artifacts/glow_spher_distortion was drawn once across each particle instead of 4 x 4 and
2 x 2 times: four and two times as coarse, a blur where the particles are large, inside the cloud.
Exe patch 169 reads use_uv_tiling and the four *_map_tiling_*_factor fields (CONFIG_USE_DISPLACEMENT
and constant_tile_uv, as 0.44a5 draws them; the programs come with pack forward-effects). The
factors are retail's, whose particle fx/artifacts/mochalka_explosion the cloud is (RETAIL below): 0.69d0's
material_instances/fx/artifacts/<name>.material, color_uv_tiling_u/v_factor and
transparency_uv_tiling_u/v_factor, as `vostok-port dump-db-config` reads them from its resources.00.db.
Every other file is sponge@7's as it is.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402

BASE = '29ba1f577c3e97e5e81bee576f687c361b05056ec0dedf9488e7613d171b9c5e'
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
    if sha256(manifest) != BASE:
        sys.exit(f'{args.base}: not sponge@7 (pack.json sha256 {BASE})')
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
    pack['version'] = '8'
    pack['notes'] = [f'scripts/sponge/tiling.py from sponge@7 {BASE}'] + notes + pack['notes']
    args.out.mkdir()
    for path, blob in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    out = json.dumps(pack, ensure_ascii=False, indent=2).encode() + b'\n'
    (args.out / 'pack.json').write_bytes(out)
    print(f'pack\tsponge@8\t{sha256(out)}\t{pack["description"]}, its cloud\'s smoke tiled as retail\'s '
          f'(scripts/sponge/tiling.py)')


if __name__ == '__main__':
    main()
