#!/usr/bin/env python3
"""Build a geometric-mean meter for 0.26g, retaining the six masked meters."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile

from point_light_pack import HERE, LIGHTING, listed_pack, program, windows

# Input programs from three-maps-021-lighting@29, including the unchanged
# intermediate reducer that preserves the sample count on the six ports.
FIRST = 'gather_log_luminance.ps'
REDUCE = 'gather_luminance.ps'
LAST = 'gather_exp_luminance.ps'
INPUTS = {
    FIRST: '0e369acb90e760862a71f8b239db1b6e714e2f9dbc090a628124e45f3421005e',
    REDUCE: 'e829b1f42fd2a6d1fda5e6cdbf4c52e49e590368c52f20cc1ba8e8e821ced725',
    LAST: '6d38b8e7ce136a71e60160cded7605a2c6b4c5428ef1bf0d4fd1cdfa0a7ba9ae',
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    lighting = listed_pack(args.lighting, LIGHTING)
    blobs, operations = {}, []
    with tempfile.TemporaryDirectory() as work:
        for name, digest in INPUTS.items():
            path = f'shaders/sm_4_0/{name}/' + '_' * 67
            original = (args.lighting / 'files' / path).read_bytes()
            if hashlib.sha256(original).hexdigest() != digest:
                parser.error(f'{name} changed, check the installed metering profiles')
            if name == REDUCE:
                continue
            result = Path(work) / (name + '.dxbc')
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/WX', '/T', 'ps_4_0', '/E', 'main',
                            '/Fo', windows(result), windows(HERE / 'sm_4_0' / name)], check=True)
            compiled = result.read_bytes()
            program(compiled)
            header = 4 + 264 * struct.unpack_from('<I', original)[0]
            blobs[path] = original[:header] + compiled
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': digest})
    pack = {
        'format_version': 1, 'id': 'log-luminance', 'version': '1', 'target_build': '0.26g',
        'description': 'Geometric mean over the stock grid, preserving the six profile meters. '
                       'Built by srp-026g/shaders/log_luminance_pack.py. SHA-256 of both blobs in order '
                       + hashlib.sha256(b''.join(blobs.values())).hexdigest(),
        'base_db_sha256': lighting['base_db_sha256'],
        'requires': [LIGHTING],
        'operations': operations,
    }
    for path, blob in blobs.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True)
        target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
