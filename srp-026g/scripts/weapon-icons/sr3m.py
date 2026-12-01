#!/usr/bin/env python3
"""Render both factory-silenced SR-3Ms from the remodel pack into the weapon atlas."""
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('models', type=Path, help='weapon-modules files directory or porter overlay')
    parser.add_argument('stock_lobby', type=Path)
    parser.add_argument('output', type=Path, help='new sr3m-icons-1 pack directory')
    parser.add_argument('--previews', type=Path, help='also render 684 x 332 transparent profiles')
    args = parser.parse_args()
    _, _, atlas = renderer.atlas(renderer.swf_tags(args.stock_lobby.read_bytes())[1])
    # Both original configs use [19, 2]. Match its brightness for both finishes.
    cell = atlas[18*91:18*91+83, 171:342]
    alpha = cell[:, :, :1].astype(float) / 255
    rgba = np.dstack([cell[:, :, 1:] / np.maximum(alpha, 1e-9), cell[:, :, 0]])
    reference = Image.fromarray(np.clip(rgba.round(), 0, 255).astype(np.uint8))
    args.output.mkdir()
    icons = []
    notes = []
    for item, row in [('sr3m', 19), ('sr3m_premium', 20)]:
        model = f'models/weapons/remodel_069/{item}/{item}_suppressed.skinned_model'
        parts = renderer.rifle_parts(args.models, model)
        if not any(p.name.startswith('sr3m_suppressor_') for p in parts):
            raise ValueError(f'{model} is missing the factory silencer')
        icon, exposure, _, _ = matched_icon(parts, (171, 73), reference)
        path = args.output / f'{item}.png'
        icon.save(path)
        icons.append({'row': row, 'col': 6, 'source': path.name})
        notes.append(f'{path.name}: {hashlib.sha256(path.read_bytes()).hexdigest()}')
        if args.previews:
            args.previews.mkdir(parents=True, exist_ok=True)
            renderer.render(parts, renderer.RIGHT, (684, 332), exposure=exposure).save(args.previews / path.name)
    manifest = {'format_version': 1, 'id': 'sr3m-icons', 'version': '1', 'target_build': '0.26g',
                'description': 'Inventory profiles of the standard and premium factory-silenced SR-3M.',
                'operations': [{'op': 'atlas_icons_add', 'symbol': 'LobbyMenu_WeaponIcons', 'icons': icons}],
                'notes': notes}
    (args.output / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')


if __name__ == '__main__':
    main()
