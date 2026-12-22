#!/usr/bin/env python3
"""olta_pack.py DB OUT builds vostok-glass@3: the one-layer transparency resolve rebuilt at every row (#4472).

DB holds the game's own olta_blend programs (the stock resources.db, or the players' base). Needs Wine and
fxc (fxc.sh) and dbgrab (tools/re-kit/common/dbgrab, or DBGRAB).

A use_olta material (the Radar's glass bricks, ported/v011e/tiled/window/glass_tile, and every other
see-through G-buffer glass) is kept on odd rows; the even rows show what is behind it, and olta_blend
mixes the two (renderer-026g.md 9.3). The game's programs give both rows of a pair one value: the glass
and the room at half the rows, in two-row steps fixed to the screen, the horizontal lines across the
bricks. sm_4_0/olta_blend.ps keeps each row's own layer and takes the other from that layer's rows
around it. _0 (r_shading_quality 0) keeps the room as sharp as the game's _0, _3 as soft as its _3.
"""
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
STOCK_DB_SHA = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
FAMILY = 'shaders/sm_4_0/olta_blend.ps/'
PROGRAMS = {  # key: (the game's blob, ROOM_BLUR)
    '_0' + '_' * 65: ('b52042290f88cff58dad5dbc5957a3f5e926a51da53bf65d969b6cd4e474d79f', 0),
    '_3' + '_' * 65: ('1c4abeb965a03a3771c9f1a848a67624d8e0bda3d182a2e0bfe56b6abe71be71', 1),
}


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', chr(92))


def main():
    db, out = Path(sys.argv[1]), Path(sys.argv[2])
    if out.exists():
        sys.exit(f'{out} already exists')
    repo = Path(subprocess.check_output(  # the main checkout's dbgrab, built there once
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    files = {}
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, db, 'get', FAMILY, tmp], check=True, stdout=subprocess.DEVNULL)
        for key, (digest, blur) in PROGRAMS.items():
            stock = (tmp / (FAMILY + key).replace('/', '__')).read_bytes()
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            if hashlib.sha256(stock).hexdigest() != digest or stock[header:header + 4] != b'DXBC':
                sys.exit(f'{FAMILY}{key} is not the game\'s')
            compiled = tmp / f'{blur}.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                            '/D', f'ROOM_BLUR={blur}', '/Fo', windows(compiled), windows(HERE / 'sm_4_0/olta_blend.ps')],
                           check=True, stdout=subprocess.DEVNULL)
            files[FAMILY + key] = stock[:header] + compiled.read_bytes()
    for path, blob in files.items():
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    pack = {
        'format_version': 1, 'id': 'vostok-glass', 'version': '3', 'target_build': '0.26g',
        'description': 'One-layer transparency resolved at every row: each row keeps its own layer and takes '
                       'the other from that layer\'s rows around it (#4472). Built by srp-026g/shaders/olta_pack.py. '
                       'Blobs SHA-256 ' + ', '.join(hashlib.sha256(blob).hexdigest() for blob in files.values()),
        'requires': [], 'base_db_sha256': STOCK_DB_SHA,
        'operations': [{'op': 'replace_file', 'path': FAMILY + key, 'base_sha256': digest}
                       for key, (digest, _) in PROGRAMS.items()],
    }
    manifest = out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(hashlib.sha256(manifest.read_bytes()).hexdigest(), out)


if __name__ == '__main__':
    main()
