#!/usr/bin/env python3
"""Give the Vostok glass brick its own full-row material in 0.26g (#4472).

    vostok_glass_pack.py <forward-glass@2 folder> <new pack folder>

Both antenna_base window LODs reference the same ported tile. The
window cutouts used elsewhere need an alpha test and stay untouched.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

from point_light_pack import listed_pack

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts/content-edit'))
from content_edit import set_string, subtree  # noqa: E402

STOCK = 'material_instances/tiled/window/glass_tile.material'
PORT = 'material_instances/ported/v011e/tiled/window/glass_tile.material'
# The exact OLTA material in maps-v011e (resources.db.patch_22).
PORT_SHA = 'ec692020ad2b89abb99e00523fce31454d1974b9ffdb797b7b7e711026ef60d4'
FORWARD_SHA = '712aeec47cb2c9e1325e0c1167808d65a0d5f3edbcbcbd153607b4dbf56961d9'
WINDOW = 'tiled/window/window'
TEXTURE = 'ported/v011e/' + WINDOW


def material(data):
    """The port uses its own RGBA map for the background and light passes."""
    if hashlib.sha256(data).hexdigest() != FORWARD_SHA:
        raise ValueError('unexpected forward glass material')
    expected = subtree(data, 0)
    result = bytearray(data)
    for stage, slot in [('forward', 'texture_transparency'), ('lighting', 'texture_diffuse')]:
        set_string(result, f'material/{stage}/effect/{slot}/value', WINDOW, TEXTURE)
        expected['material'][stage]['effect'][slot]['value'] = TEXTURE
    if subtree(result, 0) != expected:
        raise ValueError('unexpected change outside the two texture references')
    return bytes(result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('forward', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    source = listed_pack(args.forward, 'forward-glass')
    data = material((args.forward / 'files' / STOCK).read_bytes())
    pack = {
        'format_version': 1, 'id': 'vostok-glass', 'version': '1', 'target_build': '0.26g',
        'description': 'Vostok glass brick using both rows and its own opacity. '
                       'Built by srp-026g/shaders/vostok_glass_pack.py. Material SHA-256 '
                       + hashlib.sha256(data).hexdigest(),
        'base_db_sha256': source['base_db_sha256'],
        'requires': ['forward-glass'],
        'operations': [{'op': 'replace_file', 'path': PORT, 'base_sha256': PORT_SHA}],
    }
    out = args.out / 'files' / PORT
    out.parent.mkdir(parents=True)
    out.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(manifest, hashlib.sha256(manifest.read_bytes()).hexdigest())


if __name__ == '__main__':
    main()
