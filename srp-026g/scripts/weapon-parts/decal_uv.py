#!/usr/bin/env python3
"""Version weapon-decal-uv with the decal coordinates of the bare bodies parts made anew.

usage: decal_uv.py --from <packs>/weapon-decal-uv-<n> --modules <packs>/weapon-modules-<m> --version <k> --note <text>

pack.py gives each gun that wears parts a bare body at a fresh path, `<bare>_parts`: the source's bare
body without the surfaces of the parts it no longer draws, every other surface's mesh and
properties byte for byte the source's. Their decal coordinates are the source's surfaces' then
(../weapon-decal-uv/make_pack.py unwraps a surface by its bytes): each surface file of a new bare
body whose old path the decal pack replaces, from the same upstream bytes, is replaced at the new
path with the same file. A file of a new bare body whose upstream bytes are other than the old
path's is refused (the decal pack is made again then, make_pack.py).

Writes <packs>/weapon-decal-uv-<k> (the source's files hard links), prints its pack.json sha256.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

FRESH = '_bare_parts.skinned_model/'
OLD = '_bare.skinned_model/'


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--from', dest='src', type=Path, required=True)
    ap.add_argument('--modules', type=Path, required=True)
    ap.add_argument('--version', required=True)
    ap.add_argument('--note', required=True)
    args = ap.parse_args()
    dest = args.src.parent / f'weapon-decal-uv-{args.version}'
    if dest.exists():
        sys.exit(f'{dest} is already there')
    spec = json.loads((args.src / 'pack.json').read_text())
    ops = {op['path']: op for op in spec['operations']}
    modules = json.loads((args.modules / 'pack.json').read_text())
    new = []
    for op in modules['operations']:
        path = op['path']
        if FRESH not in path or path in ops:
            continue
        old = path.replace(FRESH, OLD)
        if old not in ops:
            continue
        upstream = sha256((args.modules / 'files' / path).read_bytes()).hexdigest()
        if upstream != ops[old]['base_sha256']:
            sys.exit(f'{path}: other upstream bytes than {old} (make the decal pack again)')
        new.append((path, old, upstream))
    work = dest.with_name(dest.name + '.making')
    for op in spec['operations']:
        if op['op'] in ('add_file', 'replace_file'):
            to = work / 'files' / op['path']
            to.parent.mkdir(parents=True, exist_ok=True)
            os.link(args.src / 'files' / op.get('source', op['path']).removeprefix('files/'), to)
    for path, old, upstream in new:
        to = work / 'files' / path
        to.parent.mkdir(parents=True, exist_ok=True)
        os.link(args.src / 'files' / old, to)
        spec['operations'].append({'op': 'replace_file', 'path': path, 'base_sha256': upstream})
    spec['operations'].sort(key=lambda op: op['path'])
    spec['version'] = args.version
    spec['description'] += f'; @{args.version}: {args.note}'
    (work / 'pack.json').write_text(json.dumps(spec, indent=2) + '\n')
    work.rename(dest)
    print(f'{len(new)} files of the new bare bodies')
    print(f"weapon-decal-uv@{args.version}\t{sha256((dest / 'pack.json').read_bytes()).hexdigest()}")


if __name__ == '__main__':
    main()
