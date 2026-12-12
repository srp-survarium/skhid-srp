#!/usr/bin/env python3
"""painted.py: a hand-painted paint laid over the packs (docs/notes/weapon-camo.md, "Hand-painted paints").

usage: python3 painted.py <body> --material <its weapon's material> --as <the paint's>
                          --maps <folder> --packs <packs folder> --stock <resources.db> --game-data <srp-game-data>
                          --modules <n> <m> --decal-uv <n> <m> --own-camo <n>
       (numpy and Pillow)

A paint of 0.69d0 is a model of its own, ported (resource-porter's port-modules). A hand-painted one
is its weapon's own body in other maps: a row of camouflages.tsv whose `body` has a folder here
(<body>/: what makes its maps), which the port leaves out (../weapon-modules/make_pack.sh,
sidecar.py). This lays it over the port's packs, each a new version with every other file the
source's (hard links):

  weapon-modules@<m>   the weapon's two bodies again at weapons/remodel_069/<body>/<body>{,_bare}, their
                       settings naming the paint's material; that material (the weapon's, the four
                       maps renamed) and the maps of --maps (<as>{,_nmap,_smap,_fmap}.dds, with the
                       weapon's own options); a record of the modules table for the camouflage:
                       its weapon's record (its slots, pose, parts and fits: the same spans) with
                       the paint's bare body, taking the weapon's fits; and the build's record.
  weapon-decal-uv@<m>  the weapon's decal coordinates for the two new bodies (the same meshes).
  weapon-own-camo      make_pack.py's (its VERSION), the icons of version <n> kept and the paint's
                       drawn (../wiki/render_paints.py, with its picture for the site).

--material and --as: the material the painted surface draws (as the body's settings name it) and
the paint's name for it and its maps, of the same length (a binary config's strings stay in place).
Prints each pack.json's sha256 for release/content.tsv.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'wiki'))
import render_paints as art  # noqa: E402
from render_paints import make_pack as camo, renderer  # noqa: E402

TABLE = 'gameplay/weapon_modules.srpm'
MAPS = ('', '_nmap', '_smap', '_fmap')
ICONS = HERE.parents[1] / 'servers/web-server/wiki/icons'
TEMPLATE = 'gameplay/items/upgrades/camouflages/premium/camo_new_year.options'


def bodies():
    """The bodies that are hand-painted and laid by this: camouflages.tsv's bodies with a folder here."""
    return sorted(row['body'] for row in camo.rows() if (HERE / row['body']).is_dir())


def alias(table, base, dict_id, bare):
    """The table with one more gun: `base`'s record under `dict_id` with another bare body
    (crates/weapon-modules/src/table.rs: 84-byte gun records first, each section's spans its own,
    texts in the last section). The copy keeps the spans, so it has the weapon's slots, pose, parts
    and fits, and its fits-of names the weapon."""
    header = struct.Struct('<4sH14I')
    magic, version, *counts = header.unpack_from(table)
    assert (magic, version) == (b'SRPM', 4), (magic, version)
    end = header.size + counts[0] * 84
    ids = [struct.unpack_from('<H', table, at)[0] for at in range(header.size, end, 84)]
    assert dict_id not in ids, f'{dict_id} has a record already'
    index = ids.index(base)
    record = bytearray(table[header.size + index * 84:][:84])
    assert struct.unpack_from('<H', record, 6)[0] == index, 'the weapon takes its own fits'
    name = bare.encode()
    struct.pack_into('<H', record, 0, dict_id)
    struct.pack_into('<IH', record, 28, counts[-1], len(name))
    counts[0] += 1
    counts[-1] += len(name) + 1
    return header.pack(magic, version, *counts) + table[header.size:end] + record + table[end:] + name + b'\0'


def advance(src, dst, added, replaced, note):
    """`src` as `dst`: its files hard-linked, `added` new and `replaced` written anew; the pack.json."""
    pack = json.loads((src / 'pack.json').read_text())
    ops = {op['path']: op for op in pack['operations']}
    assert not added.keys() & ops.keys() and replaced.keys() <= ops.keys(), 'a file to add is there, or one to replace is not'
    shutil.copytree(src / 'files', dst / 'files', copy_function=lambda a, b: os.link(a, b))
    for path, data in {**added, **replaced}.items():
        target = dst / 'files' / path
        target.unlink(missing_ok=True)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        ops.setdefault(path, {'op': 'add_file', 'path': path})
    pack['version'] = dst.name.rsplit('-', 1)[1]
    pack['description'] = f"{pack['description']}; @{pack['version']}: {note}"
    pack['operations'] = [ops[path] for path in sorted(ops)]
    return pack


def lay(args, row, work):
    """weapon-modules and weapon-decal-uv with the paint's bodies; the record and the whole body's model."""
    body, packs = row['body'], args.packs
    src, mods = (packs / f'weapon-modules-{v}' for v in args.modules)
    decals, uv = (packs / f'weapon-decal-uv-{v}' for v in args.decal_uv)
    record = json.loads((packs / f'{src.name}.modules-069d.json').read_text())
    item, plain = record['items'][row['weapon']]
    gun = dict(record['guns'][plain])
    assert gun['fits_like'] == plain, gun['fits_like']
    folder = f"models/{gun['model'].rsplit('/', 1)[0]}/"
    assert gun['model'] == f'{folder[7:]}{plain}' and gun['bare'] == f'{folder[7:]}{plain}_bare', gun
    new_folder = f"{folder.rstrip('/').rsplit('/', 1)[0]}/{body}/"

    def moved(path):
        assert path.startswith(folder + plain), path
        return new_folder + body + path[len(folder + plain):]

    material, base = args.material, args.material.rsplit('/', 1)
    painted = f'{base[0]}/{args.name}'
    assert len(args.name) == len(base[1]) and args.name != base[1], 'the paint names its material as long as the weapon does'
    added = {}
    for path in sorted((src / 'files' / folder).rglob('*')):
        if path.is_file():
            data = path.read_bytes()
            if path.name == 'settings':
                assert data.count(material.encode() + b'\0') == 1, f'{path}: one surface draws {material}'
                data = data.replace(material.encode() + b'\0', painted.encode() + b'\0')
            added[moved(path.relative_to(src / 'files').as_posix())] = data
    plain_material = (src / 'files' / f'material_instances/{material}.material').read_bytes()
    assert plain_material.count(material.encode()) == len(MAPS), f'{material}: its four maps and nothing else of its name'
    added[f'material_instances/{painted}.material'] = plain_material.replace(material.encode(), painted.encode())
    for suffix in MAPS:
        added[f'textures/{painted}{suffix}.dds'] = (args.maps / f'{args.name}{suffix}.dds').read_bytes()
        added[f'textures/{painted}{suffix}.options'] = (src / 'files' / f'textures/{material}{suffix}.options').read_bytes()
    for key in ('model', 'bare'):
        gun[key] = moved('models/' + gun[key])[7:]
    record['guns'][body] = gun
    record['paints'][row['name']] = [row['id'], body]
    table = alias((src / 'files' / TABLE).read_bytes(), item, row['id'], gun['bare'])
    record['table_bytes'] = len(table)
    record['files'] += len(added)
    note = (f"{row['name']} ({row['id']}), hand-painted (scripts/weapon-own-camo/painted.py): the {row['weapon']}'s two "
            f"bodies at {gun['model']}{{,_bare}} drawing {painted} (its four maps, scripts/weapon-own-camo/{body}), and "
            f"the camouflage's record of the table (the weapon's, with that bare body); every other file @{args.modules[0]}'s")
    pack = advance(src, mods, added, {TABLE: table}, note)
    (mods / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    (packs / f'{mods.name}.modules-069d.json').write_text(json.dumps(record, indent=2) + '\n')
    # The same meshes take the weapon's own decal coordinates.
    charts = {moved(op['path']): op for op in json.loads((decals / 'pack.json').read_text())['operations']
              if op['path'].startswith(folder + plain)}
    assert charts, f'{decals.name} has no decal coordinates of {plain}'
    uv_pack = advance(decals, uv, {path: (decals / 'files' / op['path']).read_bytes() for path, op in charts.items()}, {},
                      f"the decal coordinates of {row['name']}'s two bodies (weapon-modules@{args.modules[1]}): its weapon's")
    for op in uv_pack['operations']:
        if op['path'] in charts:
            op.update(charts[op['path']], path=op['path'])
            assert hashlib.sha256((mods / 'files' / op['path']).read_bytes()).hexdigest() == op['base_sha256'], op['path']
    (uv / 'pack.json').write_text(json.dumps(uv_pack, indent=2) + '\n')
    want = np.asarray(Image.open(args.maps / f'{args.name}.dds').convert('RGBA'))
    for key in ('model', 'bare'):
        drawn = [np.array_equal(part.diffuse, want) for part in renderer.rifle_parts(mods / 'files', f'models/{gun[key]}.skinned_model')]
        assert any(drawn), f'{gun[key]} draws no painted surface'
    return mods, uv, record, gun['model'], record['guns'][plain]['model']


def items(args, row, work, mods, model, plain_model):
    """The paint's pictures (the site's, the lobby's) and weapon-own-camo with its item."""
    raw = work / 'raw'
    raw.mkdir()

    def get(*paths):
        """The stock game's files into raw, named as render_paints reads them (a call a folder: get never overwrites)."""
        once = work / f'get-{len(list(work.glob("get-*")))}'
        subprocess.run([args.game_data, 'get', '--db', args.stock, '--out', once, *paths], check=True)
        for path in paths:
            (once / path).rename(raw / art.raw_name(path))

    get(TEMPLATE, art.DICTIONARY)
    config, category = art.items(raw)[row['weapon']]
    get(config)
    clip = art.idle_clip((raw / art.raw_name(config)).read_bytes())
    skeleton = renderer.config_strings((mods / 'files' / f'models/{model}.skinned_model/skeleton').read_bytes())['skeleton']
    get(clip + '.b-spline', clip + '.bones_names', skeleton.removeprefix('resources/') + '.skeleton')
    name, _, picture, cells = art.draw((row['name'], model, plain_model, clip, category == art.PISTOL,
                                        str(ICONS / 'items' / f"{row['weapon']}.webp"), [str(mods / 'files')], str(raw)))
    picture.save(ICONS / 'paints' / f'{name}.webp', 'WEBP', lossless=True, quality=100, method=6, exact=True)
    art.files_rs(ICONS)
    old, out = args.packs / f'weapon-own-camo-{args.own_camo}', args.packs / f'weapon-own-camo-{camo.VERSION}'
    lobby = work / 'lobby'
    lobby.mkdir()
    for other in camo.rows():
        i, j = camo.icon_cell(other['id'])
        for sheet, size in camo.SHEETS:
            target = lobby / f"{other['name']}.{size}.png"
            if other['name'] == row['name']:
                cells[size].save(target)
            else:
                shutil.copyfile(old / f'icons/{sheet}/r{i:02}c{j:02}.png', target)
    subprocess.run([sys.executable, HERE / 'make_pack.py', '--template', raw / art.raw_name(TEMPLATE), '--icons', lobby,
                    '--record', args.packs / f'{mods.name}.modules-069d.json', '--out', out], check=True)
    for f in old.rglob('*'):
        if f.is_file() and f.name != 'pack.json':
            assert f.read_bytes() == (out / f.relative_to(old)).read_bytes(), f'{f}: another paint changed'
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('body', choices=bodies())
    ap.add_argument('--material', required=True)
    ap.add_argument('--as', dest='name', required=True)
    ap.add_argument('--maps', required=True, type=Path)
    ap.add_argument('--packs', required=True, type=Path)
    ap.add_argument('--stock', required=True)
    ap.add_argument('--game-data', required=True)
    ap.add_argument('--modules', nargs=2, required=True)
    ap.add_argument('--decal-uv', nargs=2, required=True)
    ap.add_argument('--own-camo', required=True)
    args = ap.parse_args()
    row = next(row for row in camo.rows() if row['body'] == args.body)
    made = [args.packs / f'weapon-modules-{args.modules[1]}', args.packs / f'weapon-decal-uv-{args.decal_uv[1]}',
            args.packs / f'weapon-own-camo-{camo.VERSION}']
    for target in made:
        assert not target.exists(), f'{target}: refusing to replace a pack'
    with tempfile.TemporaryDirectory() as work:
        mods, uv, _, model, plain_model = lay(args, row, Path(work))
        out = items(args, row, Path(work), mods, model, plain_model)
    for pack in (mods, uv, out):
        print(f"{pack.name}\t{hashlib.sha256((pack / 'pack.json').read_bytes()).hexdigest()}")


if __name__ == '__main__':
    main()
