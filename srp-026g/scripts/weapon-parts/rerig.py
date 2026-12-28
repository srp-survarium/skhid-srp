#!/usr/bin/env python3
"""Version the weapon-modules pack with guns ported anew on another rig (docs/notes/weapon-parts.md,
"The PPSh and its drum": the PPSh on 0.69d0's own rig, its event paint with its box magazine).

usage: rerig.py --from <packs>/weapon-modules-<n> --bundle <port-modules bundle> --gone <0.69d0 item>...
                --version <m> --note <text>

The bundle is port-modules' output for those guns (make_pack.sh step 2 with their 0.69d0 items) over
the same sidecar as the source's but for their rig. Of each of its guns and paints the new version takes:

- its record whole, the bundle's (its bones' poses, its eye, slots, carriers, own parts and fits:
  a rig's), in the source's place; its `fits_of` the record of the same dict id;
- its bodies: at a path the source has (a bundle's bare body `<bare>` at the source's `<bare>_parts`,
  pack.py's), the same surfaces, each mesh and its properties the source's (refused when the
  bundle's are others: the decal pack replaces them by their bytes), and the bundle's model files
  where they say otherwise (`render/export_properties`: the rig's hand points and locators); at a
  fresh path, the bundle's body whole.

The guns of `--gone` (0.69d0 items of the source's record no longer in the sidecar: the PPSh's Drum,
a form of the PPSh now) leave the table, the later records' `fits_of` renumbered, and the record; their
bodies stay in the pack (players have them). Every other file is the source's (hard links), and a
file of the bundle's guns' bodies only is taken.

Writes <packs>/weapon-modules-<m> (refused if it is there), its record beside it, and prints its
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
# the gun record's fixed fields: dict u16, bones u16, aim bone u16, fits-of gun u16; its own aim
FITS_OF = 6
OWN_AIM = slice(34, 84)


def copy_gun(out, made, row, memo, bare, fits_of):
    """The bundle's gun record `row` in `out`: every span copied (modules once, `memo`), `bare` its
    bare body's text, `fits_of` its base's index in `out`."""
    gun = bytearray(row)
    gun[FITS_OF:FITS_OF + 2] = struct.pack('<H', fits_of)
    for section, at in ((srpm.SLOT, srpm.G_SLOTS), (srpm.POSE, srpm.G_POSES)):
        gun[at:at + 4] = out.append(section, b''.join(made.spanned(section, row, at)))
    module = lambda index: struct.pack('<H', out.copy_module(made, index, memo))
    gun[srpm.G_STOCK:srpm.G_STOCK + 4] = out.append(srpm.STOCK, b''.join(
        bytes(entry[:1]) + module(srpm.u16(entry, 1)) for entry in made.spanned(srpm.STOCK, row, srpm.G_STOCK)))
    carriers = b''
    for carrier in made.spanned(srpm.CARRIER, row, srpm.G_CARRIERS):
        links = b''.join(module(srpm.u16(link)) + bytes(link[2:3]) for link in made.spanned(srpm.LINK, carrier, 1))
        carriers += bytes(carrier[:1]) + out.append(srpm.LINK, links)
    gun[srpm.G_CARRIERS:srpm.G_CARRIERS + 4] = out.append(srpm.CARRIER, carriers)
    gun[srpm.G_FITS:srpm.G_FITS + 4] = out.append(srpm.FIT, b''.join(
        module(srpm.u16(fit)) for fit in made.spanned(srpm.FIT, row, srpm.G_FITS)))
    gun[srpm.G_BARE:srpm.G_BARE + 6] = out.put_text(bare)
    return bytes(gun)


def merge_table(source, bundle, bares, gone):
    """The source's table with each bundle gun's record whole and the `gone` dict ids' out."""
    out, made = srpm.Table(source), srpm.Table(bundle)
    theirs = {i: d for d, i in made.guns().items()}
    memo = {}
    for dict_id, at in sorted(made.guns().items()):
        guns = out.guns()
        if dict_id not in guns:
            sys.exit(f'gun {dict_id} of the bundle is no gun of the source')
        row = made.row(srpm.GUN, at)
        base = theirs[srpm.u16(row, FITS_OF)]
        if base not in guns:
            sys.exit(f'gun {dict_id}: its fits are those of {base}, no gun of the source')
        bare = bares[made.text(row[srpm.G_BARE:srpm.G_BARE + 6])]
        out.set_row(srpm.GUN, guns[dict_id], copy_gun(out, made, row, memo, bare, guns[base]))
    for dict_id in gone:
        guns = out.guns()
        if dict_id not in guns:
            sys.exit(f'gun {dict_id} (--gone) is no gun of the source')
        at = guns[dict_id]
        rows = out.rows(srpm.GUN)
        if any(srpm.u16(r, FITS_OF) == at for i, r in enumerate(rows) if i != at):
            sys.exit(f'gun {dict_id} (--gone): another gun takes its fits')
        kept = []
        for r in rows[:at] + rows[at + 1:]:
            r = bytearray(r)
            of = srpm.u16(r, FITS_OF)
            r[FITS_OF:FITS_OF + 2] = struct.pack('<H', of - (of > at))
            kept.append(bytes(r))
        out.sections[srpm.GUN] = bytearray(b''.join(kept))
    return out.bytes()


def same_config(a, b):
    """Two binary configs of the same values (their bytes may be laid out otherwise)."""
    return list(content_edit.walk(bytearray(a))) == list(content_edit.walk(bytearray(b)))


def body_files(files, have, bundle, head, at):
    """{path: bytes or None (the source's)} of the bundle's body at `head` laid at `at`."""
    theirs = sorted(f.relative_to(bundle / head).as_posix() for f in (bundle / head).rglob('*') if f.is_file())
    if not theirs:
        sys.exit(f'{head}: the bundle has no such body')
    mine = sorted(p[len(at):] for p in have if p.startswith(at))
    out = {}
    if not mine:
        for rest in theirs:
            out[at + rest] = (bundle / head / rest).read_bytes()
        return out
    surface = lambda rest: rest.startswith('render/') and rest.count('/') > 1
    if {r for r in theirs if surface(r)} != {r for r in mine if surface(r)} or \
            {r for r in theirs if not surface(r)} != {r for r in mine if not surface(r)}:
        sys.exit(f"{at}: the bundle's body has other files than the source's")
    for rest in theirs:
        new, old = (bundle / head / rest).read_bytes(), (files / at / rest).read_bytes()
        if new == old:
            continue
        if surface(rest):
            sys.exit(f"{at}{rest}: the bundle's surface is another than the source's")
        if not same_config(new, old):
            out[at + rest] = new
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--from', dest='src', type=Path, required=True)
    ap.add_argument('--bundle', type=Path, required=True)
    ap.add_argument('--gone', nargs='*', default=[])
    ap.add_argument('--version', required=True)
    ap.add_argument('--note', required=True)
    args = ap.parse_args()
    src, bundle = args.src, args.bundle / 'overlay'
    dest = src.parent / f'weapon-modules-{args.version}'
    if dest.exists():
        sys.exit(f'{dest} is already there')
    record = json.loads((args.bundle / 'modules-069d.json').read_text())
    kept = json.loads((src.parent / f'{src.name}.modules-069d.json').read_text())
    spec = json.loads((src / 'pack.json').read_text())
    files = src / 'files'
    have = {op['path'] for op in spec['operations'] if op['op'] == 'add_file'}
    skinned = lambda model: f'models/{model}.skinned_model/'
    bares, changed = {}, {}
    for name, gun in record['guns'].items():
        for model, bare in ((gun['model'], False), (gun['bare'], True)):
            at = model
            if bare and any(p.startswith(skinned(model + '_parts')) for p in have):
                at = model + '_parts'
            if bare:
                bares[model] = at
            changed.update(body_files(files, have, bundle, skinned(model), skinned(at)))
    gone = []
    for item in args.gone:
        if item in record['guns'] or item not in kept['guns']:
            sys.exit(f'--gone {item}: a gun of the bundle, or none of the source')
        gone += [dict_id for dict_id, gun in kept['items'].values() if gun == item]
    table = merge_table((files / TABLE).read_bytes(), (bundle / TABLE).read_bytes(), bares, gone)
    work = dest.with_name(dest.name + '.making')
    if work.exists():
        shutil.rmtree(work)
    for path in sorted(have | set(changed)):
        to = work / 'files' / path
        to.parent.mkdir(parents=True, exist_ok=True)
        if path == TABLE:
            to.write_bytes(table)
        elif path in changed:
            to.write_bytes(changed[path])
        else:
            os.link(files / path, to)
    spec['version'] = args.version
    spec['description'] += f'; @{args.version}: {args.note}'
    spec['operations'] += [{'op': 'add_file', 'path': path} for path in sorted(set(changed) - have)]
    (work / 'pack.json').write_text(json.dumps(spec, indent=2) + '\n')
    pack_manifest.seal(work)
    for name, gun in record['guns'].items():
        kept['guns'][name] = dict(gun, bare=bares[gun['bare']])
    for item in args.gone:
        del kept['guns'][item]
    kept['items'] = {name: entry for name, entry in kept['items'].items() if entry[1] not in args.gone}
    kept['rerig_from'] = str(args.bundle)
    text = json.dumps(kept, indent=1)
    work.rename(dest)
    (dest.parent / f'{dest.name}.modules-069d.json').write_text(text)
    for path in sorted(changed):
        print(('replaced ' if path in have else 'added ') + path)
    print(f'guns {sorted(srpm.Table(table).guns().keys() & set(srpm.Table((bundle / TABLE).read_bytes()).guns()))}: '
          f'their records the bundle\'s; gone: {gone}')
    print(f"weapon-modules@{args.version}: {hashlib.sha256((dest / 'pack.json').read_bytes()).hexdigest()}")


if __name__ == '__main__':
    main()
