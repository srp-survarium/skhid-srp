#!/usr/bin/env python3
"""Version weapon-decal-uv with the decal coordinates of the bodies the modules pack made anew.

usage: decal_uv.py --from <packs>/weapon-decal-uv-<n> --modules <packs>/weapon-modules-<m> --version <k> --note <text>

pack.py gives each gun that wears parts a bare body at a fresh path, `<bare>_parts`: the source's bare
body without the surfaces of the parts it no longer draws, every other surface's mesh and
properties byte for byte the source's; rerig.py a paint its bodies at a fresh path, each surface the
same bytes as a surface of its gun's or its own older body. Their decal coordinates are those
surfaces' then (../weapon-decal-uv/make_pack.py unwraps a surface by its bytes): each surface file of
a body none of whose files the decal pack replaces, of a surface name whose files of that name it
replaces elsewhere, is replaced with the same file as the one of the same name and upstream bytes
(all of them the same file). One of upstream bytes no replaced file of its name had is refused (the
decal pack is made again then, make_pack.py).

Writes <packs>/weapon-decal-uv-<k> (the source's files hard links), prints its pack.json sha256.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

BODIES = 'models/weapons/remodel_069/'
SURFACE = re.compile(r'(.*\.skinned_model/)render/([^/]+/[^/]+)')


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
    # each replaced surface file by its surface and file name, then its upstream bytes: the files
    replaced, seen = {}, set()
    for path, op in ops.items():
        surface = SURFACE.fullmatch(path)
        if surface and path.startswith(BODIES) and op['op'] == 'replace_file':
            replaced.setdefault(surface[2], {}).setdefault(op['base_sha256'], set()).add(path)
            seen.add(surface[1])
    modules = json.loads((args.modules / 'pack.json').read_text())
    new = []
    for op in modules['operations']:
        path = op['path']
        surface = SURFACE.fullmatch(path)
        if not surface or not path.startswith(BODIES) or surface[1] in seen or surface[2] not in replaced:
            continue
        upstream = sha256((args.modules / 'files' / path).read_bytes()).hexdigest()
        same = replaced[surface[2]].get(upstream)
        if not same:
            sys.exit(f'{path}: upstream bytes no replaced {surface[2]} had (make the decal pack again)')
        made = {(args.src / 'files' / ops[p].get('source', p).removeprefix('files/')).read_bytes() for p in same}
        if len(made) != 1:
            sys.exit(f'{path}: the replaced files of its upstream bytes differ: {sorted(same)}')
        new.append((path, ops[min(same)].get('source', min(same)).removeprefix('files/'), upstream))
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
    pack_manifest.seal(work)
    work.rename(dest)
    print(f'{len(new)} files of the new bodies' + ''.join(f'\n  {path}' for path, _, _ in new))
    print(f"weapon-decal-uv@{args.version}\t{sha256((dest / 'pack.json').read_bytes()).hexdigest()}")


if __name__ == '__main__':
    main()
