#!/usr/bin/env python3
"""The parts' lobby icons, drawn from their models as the muzzle devices' and the grips' are.

usage: python3 icons.py --modules <weapon-modules pack> --movie <the players' lobby_menu.swf>
                        --players <folder> --version <n> --out-dir <packs folder>

--players: a folder of the players' files (at their paths) that a part's model names and the pack
reuses (a material or texture players have); what it lacks is printed, for `srp-game-data get`.

Needs NumPy and Pillow. Each part item of ../content-edit/weapon-parts-items-1.json (parts.py: its
config names its model, data/idle_model, and its cell of LobbyMenu_AmmoIcons, ui_desc/icon) gets
its model of the modules pack drawn by ../muzzle-devices/render_icons.py (icon_of: the devices'
view, the stock scopes' brightness of the movie given, the weapons' soft shadow), into the pack
weapon-parts-069@<n>: the icons alone (atlas_icons_add), with sheet.png beside it (every icon with
its item, to look at). Refused if the pack is there. Prints its pack.json sha256 for
release/content.tsv.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'muzzle-devices'))
import render_icons as devices  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

EDITS = HERE.parent / 'content-edit/weapon-parts-items-1.json'
ATLAS = 'LobbyMenu_AmmoIcons'
PACK_ID = 'weapon-parts-069'


def cells():
    """[(item config, model, (row, column))] of the part items, in the list's order."""
    edits = json.loads(EDITS.read_text(encoding='utf-8'))
    models = {e['file']: e['to'] for e in edits['set_string'] if e['path'] == 'data/idle_model'}
    icon = {}
    for e in edits['set']:
        if e['path'].startswith('ui_desc/icon['):
            icon.setdefault(e['file'], [None, None])[int(e['path'][-2])] = e['to']
    return [(cfg, models[cfg], tuple(icon[cfg])) for cfg in models]


def named(pack, players, model):
    """The materials and textures a model of the pack names (render_icons.parts reads them)."""
    settings = devices.R.config_strings((pack / 'files/models' / f'{model}.model/settings').read_bytes())
    for key, surface in settings.items():
        if not key.startswith('lod_hierrarchy.LOD0.surfaces.'):
            continue
        material = f"material_instances/{settings[f'material_settings.{surface}.material_name']}.material"
        yield material
        at = devices.file_of(pack, players, material)
        if at.exists():
            mat = devices.R.config_strings(at.read_bytes())
            for role in ('diffuse', 'normal', 'fresnel', 'roughness'):
                yield f"textures/{mat[f'material.g_stage.effect.texture_{role}.value']}.dds"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--modules', type=Path, required=True)
    ap.add_argument('--movie', type=Path, required=True)
    ap.add_argument('--players', type=Path, required=True)
    ap.add_argument('--version', required=True)
    ap.add_argument('--out-dir', type=Path, required=True)
    args = ap.parse_args()
    dest = args.out_dir / f'{PACK_ID}-{args.version}'
    if dest.exists():
        sys.exit(f'{dest} is already there')
    with tempfile.TemporaryDirectory() as work:
        live = Path(work) / 'live/flash_movies'
        live.mkdir(parents=True)
        (live / 'lobby_menu.swf').write_bytes(args.movie.read_bytes())
        target = devices.stock_brightness(Path(work))
    parts = cells()
    lacking = sorted({path for _, model, _ in parts for path in named(args.modules, args.players, model)
                      if not (args.modules / 'files' / path).exists() and not (args.players / path).exists()})
    if lacking:
        sys.exit('the pack and --players lack:\n' + '\n'.join(lacking))
    W, H = devices.R.CELL_W, devices.R.CELL_H
    out = dest.with_name(dest.name + '.making')
    out.mkdir(parents=True)
    sheet = Image.new('RGBA', (5 * W, -(-len(parts) // 5) * (H + 14)), (34, 36, 40, 255))
    draw = ImageDraw.Draw(sheet)
    icons = []
    for i, (cfg, model, (row, column)) in enumerate(parts):
        icon = devices.icon_of(args.modules, model, target, args.players)
        source = f'icons/{ATLAS}/r{row:02}c{column:02}.png'
        (out / source).parent.mkdir(parents=True, exist_ok=True)
        icon.save(out / source)
        icons.append({'row': row, 'col': column, 'source': source})
        x, y = i % 5 * W, i // 5 * (H + 14)
        sheet.alpha_composite(icon, (x, y))
        draw.text((x + 4, y + H), Path(cfg).stem, fill=(200, 200, 200, 255))
    pack = {'format_version': 1, 'id': PACK_ID, 'version': args.version, 'target_build': '0.26g',
            'description': f"the lobby icons of the {len(parts)} parts guns wear (docs/notes/weapon-parts.md), "
                           f"drawn from their models of {args.modules.name} (scripts/weapon-parts/icons.py)",
            'operations': [{'op': 'atlas_icons_add', 'swf': 'flash_movies/lobby_menu.swf', 'symbol': ATLAS,
                            'icons': icons}]}
    (out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(out)
    out.rename(dest)
    sheet.save(dest.with_name(dest.name + '.sheet.png'))
    print(f"{PACK_ID}@{args.version}\t{sha256((dest / 'pack.json').read_bytes()).hexdigest()}")


if __name__ == '__main__':
    main()
