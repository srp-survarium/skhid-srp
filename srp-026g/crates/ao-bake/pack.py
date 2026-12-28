#!/usr/bin/env python3
"""The manifest of the content pack mover-shapes (docs/notes/baked-ao.md, 7). The maps' bakes: release/pack-bakes.

    pack.py <pack folder> <version>

<pack folder>/files is the folder `mover-shapes --out` wrote (files/baked_ao/movers.shapes)."""
import hashlib
import json
from pathlib import Path
import sys

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'

NAME = 'mover-shapes'
DESCRIPTION = ('The boxes every model that is not in a map\'s bake casts its occlusion by. Made by '
               'srp-026g/crates/ao-bake\'s mover-shapes from the models of the game data; patch 446 reads them.')

pack, version = Path(sys.argv[1]), sys.argv[2]
files = sorted(p.relative_to(pack / 'files').as_posix() for p in (pack / 'files/baked_ao').rglob('*') if p.is_file())
spec = {'format_version': 1, 'id': NAME, 'version': version, 'target_build': '0.26g',
        'description': DESCRIPTION,
        'base_db_sha256': STOCK_DB, 'operations': [{'op': 'add_file', 'path': path} for path in files]}
manifest = pack / 'pack.json'
manifest.write_text(json.dumps(spec, indent=2) + '\n')
print(len(files), 'files,', sum((pack / 'files' / f).stat().st_size for f in files), 'bytes, pack.json',
      hashlib.sha256(manifest.read_bytes()).hexdigest())
