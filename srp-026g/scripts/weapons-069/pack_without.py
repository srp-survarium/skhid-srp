#!/usr/bin/env python3
"""Version the weapons-069 pack without an item of it, nothing else.

usage: pack_without.py --from <packs>/weapons-069-<n> --item <dict id> --version <m> --note <text>

The item no longer in the game (the PPSh-41 "Drum", 2295, since 2026-12-17 the PPSh wearing the drum
part: srp's survarium::v026g::retired_items makes an owned one that form) leaves the pack: its config
(its dictionary row's cfg_name), its dictionary row, its items_compatibility rows, its lobby icon and
its row of the server's items. Every other operation and file stays byte for byte (its models, clips,
sounds and textures too, which other items draw). Players keep the config the earlier version added
(release/build-content lists it as left), which nothing names. Writes <packs>/weapons-069-<m> (refused
if it is there; the files hard links) and prints its pack.json sha256 for release/content.tsv.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--from', dest='src', type=Path, required=True)
    ap.add_argument('--item', type=int, required=True)
    ap.add_argument('--version', required=True)
    ap.add_argument('--note', required=True)
    args = ap.parse_args()
    spec = json.loads((args.src / 'pack.json').read_text())
    dest = args.src.parent / f"{spec['id']}-{args.version}"
    if dest.exists():
        raise SystemExit(f'{dest} is already there')
    (row,) = [entry for op in spec['operations'] if op['op'] == 'dictionary_add'
              for entry in op['entries'] if entry['dict_id'] == args.item]
    config, gone = row['cfg_name'], []
    ops = []
    for op in spec['operations']:
        if op['op'] in ('add_file', 'replace_file') and op['path'] == config:
            gone.append(config)
            continue
        if op['op'] == 'dictionary_add':
            op = dict(op, entries=[entry for entry in op['entries'] if entry['dict_id'] != args.item])
            gone.append(f"items_dict {args.item} {row['name']}")
        elif op['op'] == 'config_set':
            names = [key for key, value in op['values'].items()
                     if key.startswith('items_compatibility.') and args.item in value['table'].values()]
            op = dict(op, values={key: value for key, value in op['values'].items() if key not in names})
            gone += names
        elif op['op'] == 'atlas_icons_add':
            cell = icon_of(args.src, config, op['icons'])
            op = dict(op, icons=[icon for icon in op['icons'] if icon not in cell])
            gone += [icon['source'] for icon in cell]
        ops.append(op)
    servers = spec.get('server', {}).get('items', [])
    spec = dict(spec, version=args.version, description=spec['description'] + f'; @{args.version}: {args.note}',
                operations=ops, server=dict(spec.get('server', {}),
                                            items=[item for item in servers if item['dict_id'] != args.item]))
    work = dest.with_name(dest.name + '.making')
    for op in ops:
        for source in [op.get('source', 'files/' + op['path'])] if op['op'] in ('add_file', 'replace_file') else \
                [icon['source'] for icon in op.get('icons', [])]:
            to = work / source
            to.parent.mkdir(parents=True, exist_ok=True)
            os.link(args.src / source, to)
    (work / 'pack.json').write_text(json.dumps(spec, indent=2) + '\n')
    pack_manifest.seal(work)
    work.rename(dest)
    print('\n'.join(f'out: {what}' for what in gone))
    print(f"{spec['id']}@{args.version}: {hashlib.sha256((dest / 'pack.json').read_bytes()).hexdigest()}")


def icon_of(src, config, icons):
    """The atlas icons of the cell the item's config names (ui_desc/icon)."""
    import sys
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'content-edit'))
    import content_edit as ce
    buf = bytearray((src / 'files' / config).read_bytes())
    cell = (ce.value_of(buf, ce.find(buf, 'ui_desc/icon[0]')), ce.value_of(buf, ce.find(buf, 'ui_desc/icon[1]')))
    return [icon for icon in icons if (icon['row'], icon['col']) == cell]


if __name__ == '__main__':
    main()
