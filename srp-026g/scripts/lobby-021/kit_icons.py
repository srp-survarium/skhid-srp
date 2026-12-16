"""The five kit insignia from 0.11e flash_movies/inventory.swf.

Use the normal originals cache, or read the same movie directly from the
0.11e resources.db named by SKHID_011E_DB. No archive or art lives here.
"""
import hashlib
import os
from pathlib import Path
import struct

import swf


SHA256 = '02ea3c0bdfb7f91dc17d971f4c0e4a08d610ca5f7ec7221a1f11de8f6bd21c6d'


def install(pages, cache):
    movie = cache / (SHA256 + '.swf')
    if movie.is_file():
        data = movie.read_bytes()
    elif db := os.getenv('SKHID_011E_DB'):
        with Path(db).open('rb') as archive:
            archive.seek(4997957)
            data = archive.read(2071674)
    else:
        print('Kits: 0.11e inventory unavailable, using built-in profile icons')
        return pages
    if hashlib.sha256(data).hexdigest() != SHA256:
        raise ValueError('Expected the original 0.11e inventory for kit icons')

    # Keep the original JPEG and alpha stream together. Nothing else from
    # this movie enters the game, including its profile selection logic.
    _, tags = swf.split(data)
    source = next(cid for cid, name in swf.symbol_classes(tags) if name == 'profileIcons')
    bitmap = next(swf.payload(raw) for kind, raw in tags
                  if kind == 35 and struct.unpack_from('<H', swf.payload(raw))[0] == source)
    target = max(swf.character_ids(pages)) + 1
    print('Kits: original 0.11e profileIcons')
    return pages + [(35, swf.tag(35, struct.pack('<H', target) + bitmap[2:])),
                    (76, swf.symbol_class([(target, 'KitIconSheet')]))]
