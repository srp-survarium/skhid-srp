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

A collection can call build() with several rows and several materials per row in one pack
version. See palesse/build.py. Each Material supplies only the channels it changes, and its glow
if it has one (vss_firebird/build.py). With --retune (options()) a build writes the maps of a paint
laid already, made again, for retune.py (docs/notes/weapon-camo.md, "Retuning laid paints").
"""
import argparse
from dataclasses import dataclass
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
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402
import render_paints as art  # noqa: E402
from render_paints import make_pack as camo, renderer  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

TABLE = 'gameplay/weapon_modules.srpm'
MAPS = ('', '_nmap', '_smap', '_fmap')
ICONS = HERE.parents[1] / 'servers/web-server/wiki/icons'
TEMPLATE = 'gameplay/items/upgrades/camouflages/premium/camo_new_year.options'
GLOW_OPTIONS = 'textures/weapons/sniper/rem_700/rem_700_summer17_glow.options'  # the Rem 700 "Soot"'s glow


@dataclass(frozen=True)
class Glow:
    """An emission map, <maps>_glow.dds, drawn by 0.26g's G-buffer emission pass: its colour times
    `strength`, and with `flicker` (hz, depth) times (1 + 0.5 sin(2 pi hz t)) depth
    (docs/notes/weapon-camo.md, "Glow")."""
    strength: float
    flicker: tuple[float, float] | None

    def set(self, data, texture):
        config = bcw.loads(data)
        effect = config['material']['g_stage']['effect']
        hz, depth = self.flicker or (1.0, 1.0)
        for key, value in dict(use_emissive=True, use_emissive_map=True, texture_emissive=texture,
                               constant_emissive=(1.0, 1.0, 1.0, 1.0), constant_emissive_multiplier=self.strength,
                               use_emissive_flickering=self.flicker is not None,
                               constant_emissive_flickering_frequency=hz,
                               constant_emissive_flickering_intensity=depth).items():
            assert 'value' in effect[key], key
            effect[key]['value'] = value
        return bcw.dump(config)


def bodies():
    """The bodies that are hand-painted and laid by this: camouflages.tsv's bodies with a folder here."""
    return sorted(row['body'] for row in camo.rows() if (HERE / row['body']).is_dir())


def alias(table, base, dict_id, bare):
    """The table with one more gun: `base`'s record under `dict_id` with another bare body
    (crates/weapon-modules/src/table.rs: 84-byte gun records first, each section's spans its own,
    texts in the last section). The copy keeps the spans, so it has the weapon's slots, pose, parts
    and fits, and its fits-of still names the original owner."""
    header = struct.Struct('<4sH14I')
    magic, version, *counts = header.unpack_from(table)
    # v5 adds a role for modules, leaving the gun records and spans unchanged.
    assert magic == b'SRPM' and version in (4, 5), (magic, version)
    end = header.size + counts[0] * 84
    ids = [struct.unpack_from('<H', table, at)[0] for at in range(header.size, end, 84)]
    assert dict_id not in ids, f'{dict_id} has a record already'
    index = ids.index(base)
    record = bytearray(table[header.size + index * 84:][:84])
    # A body can already share another body's fits (NeoStead 2000). Keep the direct link.
    owner = struct.unpack_from('<H', record, 6)[0]
    assert owner < len(ids) and struct.unpack_from('<H', table, header.size + owner * 84 + 6)[0] == owner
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


@dataclass(frozen=True)
class Material:
    name: str                  # New basename, in the same folder as the original.
    maps: Path                 # Input file prefix (without suffix and extension).
    channels: tuple = MAPS
    texture_name: str | None = None  # If the material and texture basenames differ.
    glow: Glow | None = None
    whole_only: bool = False  # A removable surface absent from the bare body.
    roughness_name: str | None = None  # A port can name this independently of its diffuse.

    def target(self, dest, suffix):
        if suffix == '_smap' and self.roughness_name is not None:
            return f"{dest.rsplit('/', 1)[0]}/{self.roughness_name}"
        return dest + suffix

    def maps_at(self, files, material):
        """The paint's texture path (the plain one's folder, as long) and {pack path: map file}."""
        config = renderer.config_strings((files / f'material_instances/{material}.material').read_bytes())
        texture = config['material.g_stage.effect.texture_diffuse.value']
        dest = f"{texture.rsplit('/', 1)[0]}/{self.texture_name or self.name}"
        assert len(dest) == len(texture) and '' in self.channels
        maps = {f'textures/{self.target(dest, suffix)}.dds': Path(f'{self.maps}{suffix}.dds') for suffix in self.channels}
        if self.glow:
            maps[f'textures/{dest}_glow.dds'] = Path(f'{self.maps}_glow.dds')
        return dest, maps

    def add(self, files, added, material, ports=()):
        """Keep the offsets of the binary configs. The material and its textures need not
        have the same path. Unchanged channels continue to reference the originals."""
        painted = f"{material.rsplit('/', 1)[0]}/{self.name}"
        assert len(painted) == len(material) and painted != material
        data = (files / f'material_instances/{material}.material').read_bytes()
        config = renderer.config_strings(data)
        dest, _ = self.maps_at(files, material)
        sources = camo.Bodies([files, *(port / 'files' for port in ports)])
        for suffix in self.channels:
            # Some donor paths end in _smap_069, not _069_smap.
            channel = {'': 'diffuse', '_nmap': 'normal', '_smap': 'roughness', '_fmap': 'fresnel'}[suffix]
            old = config[f'material.g_stage.effect.texture_{channel}.value']
            new = self.target(dest, suffix)
            assert len(old) == len(new) and old != new, (old, new)
            assert data.count(old.encode() + b'\0') == 1, (material, old)
            data = data.replace(old.encode() + b'\0', new.encode() + b'\0')
            added[f'textures/{new}.dds'] = Path(f'{self.maps}{suffix}.dds').read_bytes()
            added[f'textures/{new}.options'] = sources.file(f'textures/{old}.options').read_bytes()
        if self.glow:
            data = self.glow.set(data, dest + '_glow')
            added[f'textures/{dest}_glow.dds'] = Path(f'{self.maps}_glow.dds').read_bytes()
            added[f'textures/{dest}_glow.options'] = (files / GLOW_OPTIONS).read_bytes()
        added[f'material_instances/{painted}.material'] = data
        return painted


def body(files, record, row, materials, decal_ops, ports=()):
    """Both versions of one appearance and their original mesh charts."""
    body = row['body']
    item, plain = record['items'][row['weapon']]
    gun = dict(record['guns'][plain])
    owner = gun['fits_like']
    assert record['guns'][owner]['fits_like'] == owner, owner
    # Follow the record, including factory models and bare bodies with replaceable parts.
    # A previous bare body may still be on disk, with its old UVs.
    added, charts = {}, {}
    replacements = {key: value.add(files, added, key, ports) for key, value in materials.items()}
    for key, suffix in (('model', ''), ('bare', '_bare')):
        original = f"models/{gun[key]}.skinned_model/"
        gun[key] = f'weapons/remodel_069/{body}/{body}{suffix}'
        target = f"models/{gun[key]}.skinned_model/"
        source = files / original
        for path in sorted(source.rglob('*')):
            if not path.is_file():
                continue
            data = path.read_bytes()
            if path.name == 'settings':
                for material, painted in replacements.items():
                    old = material.encode() + b'\0'
                    if materials[material].whole_only and key == 'bare':
                        # Removed parts can leave unused strings in a v5 settings blob.
                        names = renderer.config_strings(data)
                        assert material not in names.values(), f'{path}: unexpected {material}'
                        continue
                    assert old in data, f'{path}: no surface draws {material}'
                    data = data.replace(old, painted.encode() + b'\0')
            added[target + path.relative_to(source).as_posix()] = data
        coords = {target + op['path'][len(original):]: op for op in decal_ops if op['path'].startswith(original)}
        assert coords, f'no decal coordinates of {original}'
        charts.update(coords)
    record['guns'][body] = gun
    record['paints'][row['name']] = [row['id'], body]
    return added, charts, item, gun['bare']


def lay(args, paints, note, stage, ports):
    """Append each record to the same table. Advance each pack just once."""
    src = args.packs / f'weapon-modules-{args.modules[0]}'
    mods = stage / f'weapon-modules-{args.modules[1]}'
    decals = args.packs / f'weapon-decal-uv-{args.decal_uv[0]}'
    uv = stage / f'weapon-decal-uv-{args.decal_uv[1]}'
    record = json.loads(src.with_suffix('.modules-069d.json').read_text())
    table = (src / 'files' / TABLE).read_bytes()
    decal_ops = json.loads((decals / 'pack.json').read_text())['operations']
    added, charts = {}, {}
    for row, materials in paints:
        new, coords, item, bare = body(src / 'files', record, row, materials, decal_ops, ports)
        assert not (added.keys() & new.keys() or charts.keys() & coords.keys()), row['name']
        added.update(new)
        charts.update(coords)
        table = alias(table, item, row['id'], bare)
    record['table_bytes'] = len(table)
    record['files'] += len(added)
    pack = advance(src, mods, added, {TABLE: table}, note)
    (mods / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    mods.with_suffix('.modules-069d.json').write_text(json.dumps(record, indent=2) + '\n')
    uv_pack = advance(decals, uv, {path: (decals / 'files' / op['path']).read_bytes() for path, op in charts.items()}, {},
                      f"the decal coordinates for {note} (weapon-modules@{args.modules[1]})")
    for op in uv_pack['operations']:
        if op['path'] in charts:
            op.update(charts[op['path']], path=op['path'])
            assert hashlib.sha256((mods / 'files' / op['path']).read_bytes()).hexdigest() == op['base_sha256'], op['path']
    (uv / 'pack.json').write_text(json.dumps(uv_pack, indent=2) + '\n')
    return mods, uv, record


def inputs(args, work, mods, ports, bases):
    """Resolve the same body, shared textures and idle pose for projection and icons."""
    raw = work / 'raw'
    raw.mkdir()

    def get(*paths):
        missing = []
        for path in paths:
            if (raw / art.raw_name(path)).exists():
                continue
            for port in ports:
                source = port / 'files' / path
                if source.is_file():
                    shutil.copyfile(source, raw / art.raw_name(path))
                    break
            else:
                missing.append(path)
        if missing:
            once = work / f'get-{len(list(work.glob("get-*")))}'
            patches = [arg for path in bases for arg in ('--patch', path)]
            subprocess.run([args.game_data, 'get', '--db', args.stock, *patches, '--out', once, *missing], check=True)
            for path in missing:
                (once / path).rename(raw / art.raw_name(path))

    get(TEMPLATE, art.DICTIONARY)
    inventory = art.items(raw)
    for port in ports:
        for op in json.loads((port / 'pack.json').read_text())['operations']:
            if op.get('table') == 'items_dict':
                for item in op['entries']:
                    inventory[item['name']] = item['cfg_name'], item['item_category']
    bodies = art.Files([mods / 'files', *(port / 'files' for port in ports)], raw)

    def idle(weapon, model):
        config, category = inventory[weapon]
        get(config)
        clip = art.idle_clip((raw / art.raw_name(config)).read_bytes())
        skeleton = renderer.config_strings(bodies.file(f'models/{model}.skinned_model/skeleton').read_bytes())['skeleton']
        get(clip + '.b-spline', clip + '.bones_names', skeleton.removeprefix('resources/') + '.skeleton')
        # A plain model can still read stock maps, e.g. the MP7's sight.
        missing = set()
        for _, material in art.surfaces(bodies, model):
            for path in art.textures(material):
                try:
                    bodies.file(path)
                except FileNotFoundError:
                    missing.add(path)
        get(*sorted(missing))
        return clip, category == art.PISTOL

    return bodies, idle


def drawn_maps(bodies, gun, materials, clip):
    """Read both models through the same pack and stock lookup used to draw them."""
    for key in ('model', 'bare'):
        model = gun[key]
        settings = renderer.config_strings(bodies.file(f'models/{model}.skinned_model/settings').read_bytes())
        parts = art.body(bodies, lambda path: (bodies.raw / art.raw_name(path)).read_bytes(), model, clip)
        for material, spec in materials.items():
            target = f"{material.rsplit('/', 1)[0]}/{spec.name}"
            drawn = [part for part in parts if settings[f'material_settings.{part.name}.material_name'] == target]
            if spec.whole_only and key == 'bare':
                assert not drawn, (model, target)
                continue
            want = np.asarray(Image.open(f'{spec.maps}.dds').convert('RGBA'))
            assert drawn and all(np.array_equal(p.diffuse, want) for p in drawn), (model, target)


def items(args, paints, work, mods, record, ports, bases):
    """Draw the new pictures and carry forward every existing icon and item unchanged."""
    bodies, idle = inputs(args, work, mods, ports, bases)
    raw = bodies.raw
    images = {}
    for row, materials in paints:
        weapon = row['weapon']
        gun = record['guns'][row['body']]
        plain_model = record['guns'][record['items'][weapon][1]]['model']
        clip, pistol = idle(weapon, plain_model)
        if materials is not None:  # retune.py only redraws the icons.
            drawn_maps(bodies, gun, materials, clip)
        print(f"Rendering {row['name']}", flush=True)
        name, _, picture, cells = art.draw((row['name'], gun['model'], plain_model, clip, pistol,
                                            str(ICONS / 'items' / f"{weapon}.webp"), bodies.packs.roots, raw))
        picture.save(ICONS / 'paints' / f'{name}.webp', 'WEBP', lossless=True, quality=100, method=6, exact=True)
        images[name] = cells
    art.files_rs(ICONS)
    old, out = args.packs / f'weapon-own-camo-{args.own_camo}', mods.parent / f'weapon-own-camo-{camo.VERSION}'
    lobby = work / 'lobby'
    lobby.mkdir()
    for other in camo.rows():
        i, j = camo.icon_cell(other['id'])
        for sheet, size in camo.SHEETS:
            target = lobby / f"{other['name']}.{size}.png"
            if other['name'] in images:
                images[other['name']][size].save(target)
            else:
                shutil.copyfile(old / f'icons/{sheet}/r{i:02}c{j:02}.png', target)
    subprocess.run([sys.executable, HERE / 'make_pack.py', '--template', raw / art.raw_name(TEMPLATE), '--icons', lobby,
                    '--record', mods.with_suffix('.modules-069d.json'), '--out', out], check=True)
    drawn = {f'r{i:02}c{j:02}.png' for i, j in (camo.icon_cell(row['id']) for row, _ in paints)}
    for f in old.rglob('*'):
        if f.is_file() and f.name != 'pack.json' and not (f.parent.parent.name == 'icons' and f.name in drawn):
            assert f.read_bytes() == (out / f.relative_to(old)).read_bytes(), f'{f}: another paint changed'
    return out


def options(parser):
    """--retune, which every paint's build takes besides its own options."""
    parser.add_argument('--retune', nargs=2, metavar=('MODULES', 'BUNDLE'),
                        help='the paint laid already in weapon-modules@MODULES: write its maps made again '
                             'at their places in BUNDLE/overlay, for retune.py (no pack is made)')


def retune(files, paints, bundle):
    """The maps of paints laid in `files` (a weapon-modules pack's), at the paths the pack has them."""
    for row, materials in paints:
        for material, spec in materials.items():
            for path, source in spec.maps_at(files, material)[1].items():
                assert (files / path).is_file(), f"{row['name']}: {path} is not laid"
                target = bundle / 'overlay' / path
                assert not target.exists(), f'{target}: two paints make it'
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, target)
                print(path, flush=True)


def build(args, paints, note, ports=(), bases=()):
    """Stage in the same filesystem for hard links. Publish the new versions after verification.
    With --retune, the maps alone (retune())."""
    if args.retune:
        version, bundle = args.retune
        return retune(args.packs / f'weapon-modules-{version}' / 'files', paints, Path(bundle))
    destinations = [f'weapon-modules-{args.modules[1]}', f'weapon-decal-uv-{args.decal_uv[1]}',
                    f'weapon-own-camo-{camo.VERSION}', f'weapon-modules-{args.modules[1]}.modules-069d.json']
    for name in destinations:
        if (args.packs / name).exists():
            raise FileExistsError(args.packs / name)
    with tempfile.TemporaryDirectory(dir=args.packs) as stage:
        work = Path(stage)
        mods, uv, record = lay(args, paints, note, work, ports)
        out = items(args, paints, work, mods, record, ports, bases)
        for pack in (mods, uv, out):
            pack_manifest.seal(pack)
            print(f"{pack.name}\t{hashlib.sha256((pack / 'pack.json').read_bytes()).hexdigest()}")
        for name in destinations:
            (work / name).rename(args.packs / name)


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
    options(ap)
    args = ap.parse_args()
    row = next(row for row in camo.rows() if row['body'] == args.body)
    material = Material(args.name, args.maps / args.name)
    build(args, [(row, {args.material: material})], row['name'])


if __name__ == '__main__':
    main()
