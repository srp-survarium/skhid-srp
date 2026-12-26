#!/usr/bin/env python3
"""Version the weapon-modules pack with the parts some guns wear (docs/notes/weapon-parts.md).

usage: pack.py --from <packs>/weapon-modules-<n> --bundle <port-modules bundle> --version <m> --note <text>

The bundle is port-modules' output for some guns (make_pack.sh step 2 with their 0.69d0 items, or
port-quick.sh) by the porter that makes parts a weapon wears (resource-porter feat/parts-069:
kind `part`, table version 5). Of each of its guns and paints the new version takes:

- its own parts as the bundle's table has them (the parts a worn part displaces, its magazine or
  pistol grip, are now parts of their own, out of the bare body) and the parts it may wear (role
  Look) added to the fits of the record that owns them (its own, or its base gun's: a paint's
  record keeps its `fits_of`); every other fit, carrier and slot of the source's record stays;
- its bare body at a fresh path, `<bare>_parts` (the source's bare body keeps its render surfaces of
  the parts it no longer draws, which vostok-port pack patch and the renderer refuse beside a
  settings that lists them no more; docs/notes/remodel-069.md): the source's bare body without the
  surfaces the bundle's lacks (a part a gun bakes is its own surfaces), every other file and the
  materials its settings name the source's (a hand-painted paint's are painted.py's, laid over the
  port), so nothing else of it changes; a bundle's bare body with a surface the source's lacks, or
  another mesh of a surface both have, is refused;
- the models, materials and textures the source pack lacks (the new parts'); a file the source
  has stays the source's, and one the bundle makes otherwise is listed; a file another pack of
  release/content.tsv makes (a 0.69d0 gun's texture weapons-069 brought) is that pack's alone, not
  this one's too (vostok-port pack patch refuses two packs adding one path), and refused when the
  bundle makes it otherwise.

Writes <packs>/weapon-modules-<m> (refused if it is there; the files that stay are hard links to
the source's), its record beside it (the source's, with the bundle's guns' plans), and prints its
pack.json sha256 for release/content.tsv.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import srpm  # noqa: E402
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'content-edit'))
import content_edit  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

TABLE = 'gameplay/weapon_modules.srpm'
MANIFEST = Path(__file__).resolve().parents[3] / 'release/content.tsv'


def others(packs, own):
    """{path: (pack, its file)} of every file the packs the manifest composes but `own` add or
    replace, from their folders in `packs`."""
    out = {}
    for line in MANIFEST.read_text(encoding='utf-8').splitlines():
        kind, _, rest = line.partition('\t')
        if kind != 'pack':
            continue
        name, source = rest.split('\t')[:2]
        ident, version = name.split('@')
        # (a pack recorded in a base patch is that patch's, not composed)
        if ident == own or source.startswith('resources.db.patch_'):
            continue
        folder = packs / f'{ident}-{version}'
        for op in json.loads((folder / 'pack.json').read_text())['operations']:
            if op['op'] in ('add_file', 'replace_file'):
                out[op['path']] = (name, folder / op.get('source', 'files/' + op['path']))
    return out


def merge_table(source, bundle, renamed):
    """The source's table with each bundle gun's own parts and parts worn; `renamed`: bare paths."""
    out, made = srpm.Table(source), srpm.Table(bundle)
    guns, theirs = out.guns(), made.guns()
    memo = {}
    changed = []
    for dict_id, at in sorted(theirs.items()):
        if dict_id not in guns:
            sys.exit(f'gun {dict_id} of the bundle is no gun of the source')
        mine, row = bytearray(out.row(srpm.GUN, guns[dict_id])), made.row(srpm.GUN, at)
        if out.spanned(srpm.POSE, mine, srpm.G_POSES) != made.spanned(srpm.POSE, row, srpm.G_POSES):
            sys.exit(f'gun {dict_id}: the bundle has other poses than the source')
        # a slot an own part brings (a forend's rail) leaves the body with that part, now a stock part
        slots, kept = out.spanned(srpm.SLOT, mine, srpm.G_SLOTS), made.spanned(srpm.SLOT, row, srpm.G_SLOTS)
        brought = {add[0] for entry in made.spanned(srpm.STOCK, row, srpm.G_STOCK)
                   for attach in made.spanned(srpm.ATTACH, made.row(srpm.MODULE, srpm.u16(entry, 1)), srpm.M_ATTACHES)
                   for add in made.spanned(srpm.ADD, attach, 1)}
        if [slot for slot in slots if slot[0] not in brought] != kept:
            sys.exit(f'gun {dict_id}: the bundle has other slots than the source, save those its stock parts bring')
        if kept != slots:
            mine[srpm.G_SLOTS:srpm.G_SLOTS + 4] = out.append(srpm.SLOT, b''.join(kept))
        stock = b''.join(bytes(entry[:1]) + struct.pack('<H', out.copy_module(made, srpm.u16(entry, 1), memo))
                         for entry in made.spanned(srpm.STOCK, row, srpm.G_STOCK))
        mine[srpm.G_STOCK:srpm.G_STOCK + 4] = out.append(srpm.STOCK, stock)
        bare = made.text(row[srpm.G_BARE:srpm.G_BARE + 6])
        mine[srpm.G_BARE:srpm.G_BARE + 6] = out.put_text(renamed[bare])
        worn = [srpm.u16(fit) for fit in made.spanned(srpm.FIT, row, srpm.G_FITS)
                if made.row(srpm.MODULE, srpm.u16(fit))[2] == srpm.ROLE_LOOK]
        owner = srpm.u16(mine, 6)
        if owner == guns[dict_id] and worn:
            fits = out.spanned(srpm.FIT, mine, srpm.G_FITS)
            new = [struct.pack('<H', out.copy_module(made, index, memo)) for index in worn]
            mine[srpm.G_FITS:srpm.G_FITS + 4] = out.append(srpm.FIT, b''.join(fits + new))
        out.set_row(srpm.GUN, guns[dict_id], bytes(mine))
        changed.append((dict_id, len(worn) if owner == guns[dict_id] else 0))
    return out.bytes(), changed


def surfaces_gone(files, have, bundle, head):
    """The render surfaces of the source's bare body at `head` that the bundle's lacks (the parts
    it no longer draws), refused when the bundle's has another surface or another mesh of one."""
    mine = sorted(p for p in have if p.startswith(head))
    if not mine:
        sys.exit(f'{head}: the source has no such bare body')
    surfaces = lambda paths: {p[len(head) + len('render/'):].split('/')[0] for p in paths
                              if p.startswith(head + 'render/') and p.count('/') > (head + 'render/').count('/')}
    theirs = {f.relative_to(bundle).as_posix() for f in (bundle / head).rglob('*') if f.is_file()}
    kept, gone = surfaces(theirs), surfaces(mine) - surfaces(theirs)
    if kept - surfaces(mine):
        sys.exit(f"{head}: the bundle's bare body has surfaces the source's lacks: {sorted(kept - surfaces(mine))}")
    for surface in kept:
        path = f'{head}render/{surface}/converted_model'
        if (files / path).read_bytes() != (bundle / path).read_bytes():
            sys.exit(f"{path}: the bundle's mesh is another than the source's")
    return gone


def bare_parts(files, have, head, fresh, gone):
    """{path: bytes} of the bare body at `fresh`: the source's at `head` without the render surfaces
    `gone`, its settings without them (its LOD lists' and material settings' rows)."""
    mine = sorted(p for p in have if p.startswith(head))
    settings = bytearray((files / (head + 'settings')).read_bytes())
    lods = content_edit.find(settings, 'lod_hierrarchy')
    for lod in content_edit.children(settings, lods):
        name = content_edit.name_at(settings, content_edit.rec(settings, lod)[1]).decode()
        listed = content_edit.items_of(settings, f'lod_hierrarchy/{name}/surfaces')
        for surface in gone & set(listed):
            content_edit.remove_item(settings, f'lod_hierrarchy/{name}/surfaces', surface)
    for surface in sorted(gone):
        if not content_edit.remove_key(settings, f'material_settings/{surface}'):
            sys.exit(f'{head}settings: no material settings of {surface}')
    out = {}
    for path in mine:
        rest = path[len(head):]
        if rest.startswith('render/') and rest.split('/')[1] in gone:
            continue
        out[fresh + rest] = bytes(settings) if rest == 'settings' else (files / path).read_bytes()
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--from', dest='src', type=Path, required=True)
    ap.add_argument('--bundle', type=Path, required=True)
    ap.add_argument('--version', required=True)
    ap.add_argument('--note', required=True)
    args = ap.parse_args()
    src, bundle = args.src, args.bundle / 'overlay'
    dest = src.parent / f'weapon-modules-{args.version}'
    if dest.exists():
        sys.exit(f'{dest} is already there')
    record = json.loads((args.bundle / 'modules-069d.json').read_text())
    spec = json.loads((src / 'pack.json').read_text())
    files = src / 'files'
    have = {op['path'] for op in spec['operations'] if op['op'] == 'add_file'}
    # a bare body that draws fewer parts gets a fresh path; one that draws the same keeps its own
    gone = {g['bare']: surfaces_gone(files, have, bundle, f"models/{g['bare']}.skinned_model/")
            for g in record['guns'].values()}
    renamed = {bare: bare + '_parts' if lost else bare for bare, lost in gone.items()}
    table, changed = merge_table((files / TABLE).read_bytes(), (bundle / TABLE).read_bytes(), renamed)
    adds, other = {}, []
    elsewhere, theirs, clash = others(src.parent, spec['id']), [], []
    bares = {f'models/{bare}.skinned_model/': bare for bare in renamed}
    for f in sorted(p for p in bundle.rglob('*') if p.is_file()):
        path = f.relative_to(bundle).as_posix()
        if path == TABLE or any(path.startswith(head) for head in bares):
            continue
        if path in have:
            if (files / path).read_bytes() != f.read_bytes():
                other.append(path)
            continue
        if path in elsewhere:
            pack, made_there = elsewhere[path]
            (theirs if made_there.read_bytes() == f.read_bytes() else clash).append(f'{path} ({pack})')
            continue
        adds[path] = f
    if clash:
        sys.exit('the bundle makes otherwise files another pack makes:\n  ' + '\n  '.join(clash))
    made = {}
    for head, bare in bares.items():
        if gone[bare]:
            made.update(bare_parts(files, have, head, f'models/{renamed[bare]}.skinned_model/', gone[bare]))
    work = dest.with_name(dest.name + '.making')
    if work.exists():
        shutil.rmtree(work)
    for path in sorted(have):
        to = work / 'files' / path
        to.parent.mkdir(parents=True, exist_ok=True)
        if path == TABLE:
            to.write_bytes(table)
        else:
            os.link(files / path, to)
    for path, f in adds.items():
        to = work / 'files' / path
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(f, to)
    for path, data in made.items():
        to = work / 'files' / path
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_bytes(data)
    spec['version'] = args.version
    spec['description'] += f'; @{args.version}: {args.note}'
    spec['operations'] += [{'op': 'add_file', 'path': path} for path in sorted(set(adds) | set(made))]
    (work / 'pack.json').write_text(json.dumps(spec, indent=2) + '\n')
    pack_manifest.seal(work)
    # the record: the source's, the bundle's guns' plans and bodies over it
    kept = json.loads((src.parent / f'{src.name}.modules-069d.json').read_text())
    for name, gun in record['guns'].items():
        kept['guns'][name] = dict(gun, bare=renamed[gun['bare']])
    kept['parts_from'] = str(args.bundle)
    text = json.dumps(kept, indent=1)
    work.rename(dest)
    (dest.parent / f'{dest.name}.modules-069d.json').write_text(text)
    for dict_id, worn in changed:
        print(f'gun {dict_id}: its own parts and bare body the bundle\'s, {worn} parts worn added')
    print(f'{len(theirs)} files another pack makes, left to it' + ''.join(f'\n  {p}' for p in theirs))
    print(f'{len(adds)} files added; {len(other)} the bundle makes otherwise, kept the source\'s'
          + ''.join(f'\n  {p}' for p in other[:20]))
    print(f"weapon-modules@{args.version}: {hashlib.sha256((dest / 'pack.json').read_bytes()).hexdigest()}")


if __name__ == '__main__':
    main()
