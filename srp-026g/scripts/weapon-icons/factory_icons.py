#!/usr/bin/env python3
"""Render factory-silenced guns from the remodel pack into the weapon atlas, as a pack of their icons.

usage: python3 factory_icons.py <models> <lobby_menu.swf> <out>/<pack>-<version> --pack <pack>

<models> is a weapon-modules files directory or porter overlay with the bodies' materials and textures;
<lobby_menu.swf> a lobby movie with the reference cells (the stock one for the SR-3M, the players' for the MP7).
Each gun of the pack is drawn from its whole body (which must draw its factory silencer) into a cell
of its own, at the exposure of its earlier icon (the reference cell): sr3m-icons (both SR-3Ms, 2026-12-01)
and mp7-icons (the plain H&K MP7, its factory silencer since 2026-12-08).
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import renderer
from render_icons import matched_icon

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

# pack: (version, description, [(item, whole body, silencer surface prefix, (row, col) drawn, (row, col) reference)])
PACKS = {
    'sr3m-icons': ('1', 'Inventory profiles of the standard and premium factory-silenced SR-3M.', [
        # Both original configs use [19, 2]. Match its brightness for both finishes.
        ('sr3m', 'sr3m/sr3m_suppressed', 'sr3m_suppressor_', (19, 6), (19, 2)),
        ('sr3m_premium', 'sr3m_premium/sr3m_premium_suppressed', 'sr3m_suppressor_', (20, 6), (19, 2)),
    ]),
    'mp7-icons': ('1', 'Inventory profile of the factory-silenced H&K MP7.', [
        ('mp7', 'mp7/mp7_factory', 'hk_mp7_suppressor_', (10, 5), (10, 4)),
    ]),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('models', type=Path, help='weapon-modules files directory or porter overlay')
    parser.add_argument('lobby', type=Path, help='a lobby movie with the reference cells')
    parser.add_argument('output', type=Path, help='new <pack>-<version> pack directory')
    parser.add_argument('--pack', choices=sorted(PACKS), required=True)
    parser.add_argument('--previews', type=Path, help='also render 684 x 332 transparent profiles')
    args = parser.parse_args()
    version, description, guns = PACKS[args.pack]
    _, _, atlas = renderer.atlas(renderer.swf_tags(args.lobby.read_bytes())[1])
    args.output.mkdir()
    icons = []
    notes = []
    for item, body, silencer, (row, col), (ref_row, ref_col) in guns:
        cell = atlas[(ref_row - 1)*91:(ref_row - 1)*91+83, (ref_col - 1)*171:ref_col*171]
        alpha = cell[:, :, :1].astype(float) / 255
        rgba = np.dstack([cell[:, :, 1:] / np.maximum(alpha, 1e-9), cell[:, :, 0]])
        reference = Image.fromarray(np.clip(rgba.round(), 0, 255).astype(np.uint8))
        model = f'models/weapons/remodel_069/{body}.skinned_model'
        parts = renderer.rifle_parts(args.models, model)
        if not any(p.name.startswith(silencer) for p in parts):
            raise ValueError(f'{model} is missing the factory silencer')
        icon, exposure, _, _ = matched_icon(parts, (171, 73), reference)
        path = args.output / f'{item}.png'
        icon.save(path)
        icons.append({'row': row, 'col': col, 'source': path.name})
        notes.append(f'{path.name}: {hashlib.sha256(path.read_bytes()).hexdigest()}')
        if args.previews:
            args.previews.mkdir(parents=True, exist_ok=True)
            renderer.render(parts, renderer.RIGHT, (684, 332), exposure=exposure).save(args.previews / path.name)
    manifest = {'format_version': 1, 'id': args.pack, 'version': version, 'target_build': '0.26g',
                'description': description,
                'operations': [{'op': 'atlas_icons_add', 'symbol': 'LobbyMenu_WeaponIcons', 'icons': icons}],
                'notes': notes}
    (args.output / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    pack_manifest.seal(args.output)


if __name__ == '__main__':
    main()
