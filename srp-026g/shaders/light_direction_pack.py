#!/usr/bin/env python3
"""Share the native point and spot light direction in their installed programs.

    light_direction_pack.py <three-maps-021-lighting folder> <light-skip folder> <out>

The 18 earlier profiles and point-light receiver test stay in place.
"""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import tempfile

from light_skip_pack import HERE, LIGHTING, POSITIONAL, STOCK_DB, compiled, listed_pack, permutation, replace_native


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('skip', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    requires = [listed_pack(args.lighting, LIGHTING)['id'], listed_pack(args.skip, 'light-skip')['id']]
    operations, outputs = [], {}
    digest = hashlib.sha256()
    with tempfile.TemporaryDirectory() as work:
        for family in POSITIONAL:
            source = HERE / f'sm_4_0/{family}_light_accumulator.ps'
            for quality, ssdo, shadowed in itertools.product(range(4), range(2), range(2)):
                skip = bool(ssdo or shadowed)
                if family == 'point' and not skip:
                    continue  # no second use
                path = f'shaders/sm_4_0/{source.name}/{permutation(quality, ssdo, shadowed)}'
                base = ((args.skip if skip else args.lighting) / 'files' / path).read_bytes()
                defines = [f'SHADOW_QUALITY={quality}', f'SHADOWED={shadowed}', f'USE_SSDO={ssdo}',
                           f'SRP_SKIP_UNLIT={int(skip)}']
                off, on = (compiled(Path(work), source, defines + [f'SRP_SHARE_DIRECTION={use}']) for use in (0, 1))
                try:
                    blob = replace_native(base, off, on)
                except ValueError as exc:
                    parser.error(f'{path}: {exc}')
                if len(blob) >= len(base):
                    parser.error(f'{path}: expected fewer instructions')
                outputs[path] = blob
                digest.update(blob)
                operations.append({'op': 'replace_file', 'path': path,
                                   'base_sha256': hashlib.sha256(base).hexdigest()})
    if len(outputs) != 28:
        parser.error(f'unexpected coverage, {len(outputs)} programs')
    pack = {
        'format_version': 1, 'id': 'light-direction', 'version': '1', 'target_build': '0.26g',
        'description': 'Share the point and spot light direction in the native path. Built by '
                       'srp-026g/shaders/light_direction_pack.py. SHA-256 of all 28 resources in path order '
                       + digest.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': requires, 'operations': operations,
    }
    for path, data in outputs.items():
        dest = args.out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
