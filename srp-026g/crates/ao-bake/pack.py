#!/usr/bin/env python3
"""The manifest of a content pack of baked occlusion (docs/notes/baked-ao.md).

    pack.py <pack folder> <version> maps <game folder> <surface data>    baked-ao-maps: every file `ao-bake --out` wrote
    pack.py <pack folder> <version> movers                               mover-shapes: the file `mover-shapes --out` wrote

<pack folder>/files is that --out folder (files/baked_ao/...: the grids, the indices, the store's bundles, or
movers.shapes alone). <game folder> has the resources.db and the patches the maps' pack ships with: a bake of other
models than theirs is refused (`ao-bake --check`), as the game would draw those with no occlusion. <surface data> is the folder
`surface-maker` wrote from the same game folder."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'

PACKS = {
    'maps': ('baked-ao-maps', 'Baked occlusion of the maps: the grids, the surfaces\' indices and the bundles of their texels. '
                              'Made by srp-026g/crates/ao-bake; patch 446 reads them.'),
    'movers': ('mover-shapes', 'The boxes every model that is not in a map\'s bake casts its occlusion by. Made by '
                               'srp-026g/crates/ao-bake\'s mover-shapes from the models of the game data; patch 446 reads them.'),
}

pack, version, kind = Path(sys.argv[1]), *sys.argv[2:4]
name, description = PACKS[kind]
if kind == 'maps':
    tool = Path(__file__).resolve().parents[2] / 'target/release/ao-bake'
    subprocess.run([tool, '--game', sys.argv[4], '--surfaces', sys.argv[5], '--check', pack / 'files'], check=True)
files = sorted(p.relative_to(pack / 'files').as_posix() for p in (pack / 'files/baked_ao').rglob('*') if p.is_file())
spec = {'format_version': 1, 'id': name, 'version': version, 'target_build': '0.26g',
        'description': description,
        'base_db_sha256': STOCK_DB, 'operations': [{'op': 'add_file', 'path': path} for path in files]}
manifest = pack / 'pack.json'
manifest.write_text(json.dumps(spec, indent=2) + '\n')
print(len(files), 'files,', sum((pack / 'files' / f).stat().st_size for f in files), 'bytes, pack.json',
      hashlib.sha256(manifest.read_bytes()).hexdigest())
