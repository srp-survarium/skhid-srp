#!/usr/bin/env python3
"""Build the monolith-reliquary pack from the fitting's saved `source` folder.

Monolith "Reliquary" (the exoskeleton 1936, one piece, and its helmet 1937) was modelled after
the old S.T.A.L.K.E.R. 2 concept sheets and fitted in a local game. What that fitting made and
the owner played is kept in one folder (private/local-clients-two-suits-026/source), with a
second outfit this pack leaves out:

  duty-monolith-1/   the models, materials and textures, a pack of add_file operations;
                     the Monolith's are those under ported/m02f6
  inputs/gameplay/   the items' configs and their rows of the dictionary
  icons/<id>.png     their icons, rendered from the fitted meshes
  equipment.json     the items' ids and icon cells

This writes the Monolith's share as a resource-porter content pack, which release/build-content
composes. The items' numbers are armor.tsv's and items.tsv's, their texts
client-patches/localization's, the set sets.tsv's.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'research-mode'))
import bcw  # noqa: E402

PACK, VERSION = 'monolith-reliquary', '1'
ITEMS = ('m02l_body', 'm02l_helmet')
ART = '/ported/m02f6/'
DICTIONARY = 'gameplay/db_static_dictionaries'


def write_pack(source, out):
    art = source / 'duty-monolith-1'
    equipment = json.loads((source / 'equipment.json').read_text())
    ids = dict(equipment['items'])
    rows = {r['name']: r for r in bcw.load(source / 'inputs' / DICTIONARY)['items_dict'] if r['name'] in ITEMS}
    operations = [o for o in json.loads((art / 'pack.json').read_text())['operations'] if ART in o['path']]
    paths = [o['path'] for o in operations] + [rows[name]['cfg_name'] for name in ITEMS]
    for path in paths:
        (out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile((source / 'inputs' if path.startswith('gameplay/') else art / 'files') / path,
                        out / 'files' / path)
    (out / 'icons').mkdir()
    icons = []
    for name in ITEMS:
        config = rows[name]['cfg_name']
        row, col = equipment['icons'][name]
        if bcw.load(source / 'inputs' / config)['ui_desc']['icon'] != [row, col]:
            raise ValueError(f'{name}: its config draws another icon cell than {row},{col}')
        shutil.copyfile(source / 'icons' / f'{ids[name]}.png', out / 'icons' / f'{ids[name]}.png')
        operations.append({'op': 'add_file', 'path': config})
        icons.append({'row': row, 'col': col, 'source': f'icons/{ids[name]}.png'})
    operations.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': [rows[name] for name in ITEMS]})
    operations.append({'op': 'atlas_icons_add', 'icons': icons})
    manifest = {'format_version': 1, 'id': PACK, 'version': VERSION, 'target_build': '0.26g',
                'operations': operations,
                'notes': ['Monolith "Reliquary", modelled after the old S.T.A.L.K.E.R. 2 concept sheets and fitted '
                          'to the 0.26g character (scripts/monolith-reliquary).']}
    raw = (json.dumps(manifest, ensure_ascii=False, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(raw)
    print(f'{PACK}@{VERSION}: {len(ITEMS)} items, {len(operations)} operations; pack.json {hashlib.sha256(raw).hexdigest()}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    write_pack(args.source, args.out)


if __name__ == '__main__':
    main()
