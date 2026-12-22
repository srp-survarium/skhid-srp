#!/usr/bin/env python3
"""Build the 0.26g eye pass over the active lighting pack with its six profiles."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile

from point_light_pack import HERE, LIGHTING, listed_pack, program, windows

PATH = 'shaders/sm_4_0/eye_adaptation.ps/' + '_' * 67
BASE = 'fd13f7fe10dba74ae3533434ead5e201474b3cf38877dd1af66b8638d8bd173c'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    lighting = listed_pack(args.lighting, LIGHTING)
    original = (args.lighting / 'files' / PATH).read_bytes()
    if hashlib.sha256(original).hexdigest() != BASE:
        parser.error('the installed eye shader changed, check its exposure profiles')
    header = 4 + 264 * struct.unpack_from('<I', original)[0]
    with tempfile.TemporaryDirectory() as work:
        result = Path(work) / 'eye.dxbc'
        subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/WX', '/T', 'ps_4_0', '/E', 'main',
                        '/Fo', windows(result), windows(HERE / 'sm_4_0/eye_adaptation.ps')], check=True)
        compiled = result.read_bytes()
    program(compiled)
    blob = original[:header] + compiled
    pack = {
        'format_version': 1, 'id': 'eye-adaptation', 'version': '1', 'target_build': '0.26g',
        'description': 'Time-based eye adaptation over the installed exposure profiles. '
                       'Built by srp-026g/shaders/eye_adaptation_pack.py. Blob SHA-256 '
                       + hashlib.sha256(blob).hexdigest(),
        'base_db_sha256': lighting['base_db_sha256'],
        'requires': [LIGHTING],
        'operations': [{'op': 'replace_file', 'path': PATH, 'base_sha256': BASE}],
    }
    target = args.out / 'files' / PATH
    target.parent.mkdir(parents=True)
    target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
