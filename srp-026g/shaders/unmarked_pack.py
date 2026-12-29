#!/usr/bin/env python3
"""Build unmarked: three-maps-021-lighting's atmosphere on geometry, sky and clouds without the tests of
the ported maps' markers where the weather has none, as a resource-porter pack. Run under tools/dev.

    unmarked_pack.py <three-maps-021-lighting pack folder> <new pack folder>

Each of these programs asks for 18 markers on every pixel before the game's own instructions; here one test
comes first (unmarked.py). Every instruction that makes a colour stays as it is, token for token.
Its composition asks as often, but was no faster with one test (275 us at 2560x1440 either way), so it stays.
"""
import argparse
import hashlib
import json
from pathlib import Path

from point_light_pack import LIGHTING, listed_pack, with_words, words_of
from unmarked import marked_apart

VERSION = '1'
FAMILIES = {'atmospheric_scattering_on_geometry_temporary.ps', 'atmosphere.ps', 'atmosphere_clouds.ps'}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    lighting = listed_pack(args.lighting, LIGHTING)
    operations = []
    for operation in lighting['operations']:
        path = operation['path']
        if operation['op'] != 'replace_file' or not any(path.startswith(f'shaders/sm_4_0/{f}/') for f in FAMILIES):
            continue
        base = (args.lighting / 'files' / path).read_bytes()
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(with_words(base, marked_apart(words_of(base))))
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(base).hexdigest()})
    if {op['path'].split('/')[2] for op in operations} != FAMILIES:
        parser.error('the lighting pack lacks a family')
    pack = {
        'format_version': 1, 'id': 'unmarked', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The atmosphere on geometry, the sky and its clouds go past the ported '
                       "maps' marker tests at once where the weather has no marker. Built by "
                       f'srp-026g/shaders/unmarked_pack.py over {LIGHTING}@{lighting["version"]}.',
        'requires': [LIGHTING],
        'base_db_sha256': lighting['base_db_sha256'],
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{len(operations)} programs; {manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
