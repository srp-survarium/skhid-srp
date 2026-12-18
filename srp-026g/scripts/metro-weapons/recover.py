#!/usr/bin/env python3
"""Recover the private metro-weapons@2 content pack from the player's layered installation.

Run with Python 3, Pillow, numpy, srp-game-data and vostok-port (resource-porter v0.10b).
Inputs are base 96 and patches 97 through 105, as listed at 026g-rev106. Later patches
can stay installed. The edits for weapon views, shot sounds, hand poses, stats and
translations are separate sources. Never import the finished lobby or item dictionary.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from PIL import Image

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(SCRIPTS / 'content-edit'), str(SCRIPTS / 'weapon-icons')]
import content_edit
import renderer

LOBBY = 'flash_movies/lobby_menu.swf'
DICTIONARY = 'gameplay/db_static_dictionaries'
MODULES = 'gameplay/weapon_modules.srpm'
PACK_SHA = 'f7ebbe63d158f2844fa95db04b4e63b01c15e6301061ab94516908a2748459bb'


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def installed(folder):
    expected = {}
    for table in ('base', 'patches'):
        rows = subprocess.check_output(
            ['git', 'show', f'026g-rev106:release/{table}.tsv'], cwd=SCRIPTS, text=True)
        for row in rows.splitlines():
            if row.startswith('resources.db.'):
                name, digest, *_ = row.split('\t')
                expected[name] = digest
    paths = [folder / 'resources.db'] + [folder / f'resources.db.patch_{i}' for i in range(97, 106)]
    for path in paths:
        name = 'resources.db.base_96' if path == paths[0] else path.name
        if sha(path) != expected[name]:
            raise ValueError(f'{path} does not match {name} in the release record')
    return paths


def bundle(args, work):
    base, *patches = installed(args.game)
    layers = ['--db', base]
    against = ['--base-db', base]
    for patch in patches[:-1]:
        layers.extend(['--patch', patch])
        against.extend(['--base-patch', patch])

    def index():
        out = subprocess.check_output([args.game_data, 'files', *layers], text=True)
        return {line.partition('\t')[0] for line in out.splitlines()}

    before = index()
    layers.extend(['--patch', patches[-1]])
    new = {name for name in index() - before if 'metro' in name}
    if len(new) != 1790:
        raise ValueError(f'expected 1790 new workshop assets, found {len(new)}')
    paths = sorted(new | {LOBBY, DICTIONARY, MODULES})
    listing = work / 'paths'
    listing.write_text(''.join(f'{name}\n' for name in paths))
    overlay = work / 'overlay'
    subprocess.run([args.game_data, 'get', *layers, '--paths', listing, '--out', overlay], check=True)
    files = [dict(path=p, sha256=sha(overlay / p)) for p in paths]
    (work / 'port-manifest.json').write_text(json.dumps(dict(files=files)))
    raw = work / 'converted'
    subprocess.run([args.porter, 'pack', 'from-bundle', *against, '--bundle', work,
                    '--id', 'metro-weapons', '--version', '2', '--output', raw], check=True)
    return raw


def icon_rows(pack, movie):
    # The converter sees two changed sheets and offers a whole movie replacement.
    # Keep only the 13 cells addressed by our items, in the engine's premultiplied format.
    _, tags = renderer.swf_tags(movie.read_bytes())
    (pack / 'icons').mkdir()
    for symbol, folder, count, column in [('Weapon', 'weapons', 9, 7), ('Ammo', 'scopes', 4, 11)]:
        symbol = f'LobbyMenu_{symbol}Icons'
        sheet = renderer.atlas(tags, symbol.encode())[2]
        icons = []
        for config in (pack / 'files/gameplay/items' / folder).glob('*.options'):
            row, col = [v for k, _, v in content_edit.walk(config.read_bytes()) if k.startswith('/ui_desc/icon[')]
            if col != column:
                raise ValueError(f'unexpected atlas column for {config.name}')
            y, x = (row - 1) * renderer.PITCH, (col - 1) * renderer.CELL_W
            pixels = sheet[y:y + renderer.CELL_H, x:x + renderer.CELL_W]
            if not pixels.any():
                raise ValueError(f'empty icon for {config.name}')
            name = config.stem.removeprefix('wpn_').removeprefix('shop_scope_')
            source = f'icons/{name}.png'
            Image.frombytes('RGBA', (renderer.CELL_W, renderer.CELL_H),
                            pixels.tobytes(), 'raw', 'ARGB').save(pack / source)
            icons.append(dict(row=row, col=col, source=source, premultiplied=True))
        icons.sort(key=lambda i: i['row'])
        if [i['row'] for i in icons] != list(range(1, count + 1)):
            raise ValueError(f'unexpected icon rows in {symbol}')
        yield dict(op='atlas_icons_add', symbol=symbol, icons=icons)


def recover(raw, pack):
    data = json.loads((raw / 'pack.json').read_bytes())
    operations = []
    for op in data['operations']:
        if op.get('path') == LOBBY:
            continue
        if op['op'] == 'config_set' and op['path'] == DICTIONARY:
            # metro-weapons-views-1.json already owns the first-person view offsets.
            op['values'] = {k: v for k, v in op['values'].items() if k.startswith('items_compatibility.')}
        operations.append(op)
    movie = raw / 'files' / LOBBY
    pack.mkdir()
    for op in operations:
        if op['op'] in ('add_file', 'replace_file'):
            path = op['path']
            dest = pack / 'files' / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            (raw / 'files' / path).rename(dest)
    operations.extend(icon_rows(pack, movie))
    data['operations'] = operations
    data['requires'] = ['weapon-modules']
    data['description'] = ('Nine workshop weapons and four sights. Recover their resources from the '
                           'installed game, keeping shared dictionaries and movies composable.')
    manifest = pack / 'pack.json'
    manifest.write_text(json.dumps(data, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')
    if sha(manifest) != PACK_SHA:
        raise ValueError('recovered manifest differs from the release pin')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('game', type=Path, help='folder containing resources.db')
    parser.add_argument('packs', type=Path, help='private pack root, usually private/content-packs')
    parser.add_argument('--game-data', default='srp-game-data')
    parser.add_argument('--porter', default='vostok-port')
    args = parser.parse_args()
    dest = args.packs / 'metro-weapons-2'
    if dest.exists():
        parser.error(f'{dest} already exists')
    with tempfile.TemporaryDirectory(dir=args.packs) as tmp:
        work = Path(tmp)
        pack = work / dest.name
        recover(bundle(args, work), pack)
        pack.rename(dest)
    print(f'{dest}  {PACK_SHA}')


if __name__ == '__main__':
    main()
