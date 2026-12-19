#!/usr/bin/env python3
"""Make the shooting range's minimap and loading picture from 0.69d's own.

usage: ui.py EXTRACTED_DIRECTORY

The directory holds donor-minimap.png (flash_movies/textures/ui_hud_maps/shooting_range.png) and
donor-loading.png (flash_movies/textures/ui_loading/shooting_range.png), as build.sh extracts them.
Writes:
- flash/hud/bitmaps/minimap_shooting_range.png: 0.69d's minimap frame is centred at (-38, 4) with
  half-extents 100 x 90 m; its height is padded to 100 m for 0.26g's square frame (Minimap.as
  `shooting_range`: size 100, posX -38, posY 4), the world's distances kept;
- flash/lobby_menu/pictures/Level_shooting_range.jpg: the loading picture (loading screen 37,
  tables/survarium/rooms/LoadingPictures.tsv), and its rooms tile (bitmaps/, src/) as map_tiles.py
  makes every map's.
"""
import hashlib
from pathlib import Path
import sys

from PIL import Image

FLASH = Path(__file__).resolve().parents[2] / 'flash'
SOURCES = {
    'minimap': '047754d7aa2718e37286cbd83b89f371c8fefdea7c59bba2e12d9a6016387761',
    'loading': '3379dbf44f4899a4228f43db46664ac6e6be09d8b7a439255a17eccd2fc4f02a',
}


def main():
    root = Path(sys.argv[1])
    for name, expected in SOURCES.items():
        path = root / f'donor-{name}.png'
        if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
            raise SystemExit(f'{path}: not the reviewed 0.69d source')
    minimap = Image.open(root / 'donor-minimap.png').convert('RGBA')
    if minimap.size != (1024, 1024):
        raise SystemExit('unexpected donor minimap dimensions')
    # Output pixel -> source pixel, keeping the authored centre and X/Z distances; transparent
    # padding adds 10 m at each end of the Z frame.
    minimap.transform(
        (512, 512), Image.Transform.AFFINE,
        (2, 0, 0, 0, 2 / 0.9, 512 * (1 - 1 / 0.9)),
        resample=Image.Resampling.BICUBIC, fillcolor=(0, 0, 0, 0),
    ).save(FLASH / 'hud/bitmaps/minimap_shooting_range.png')
    loading = Image.open(root / 'donor-loading.png')
    if loading.size != (1920, 798):
        raise SystemExit('unexpected donor loading-picture dimensions')
    # The donor is palette-indexed; the lobby's pictures are RGB JPEGs.
    loading.convert('RGB').save(FLASH / 'lobby_menu/pictures/Level_shooting_range.jpg',
                                quality=92, optimize=True, progressive=False)
    tiles = FLASH / 'lobby_menu/map_tiles.py'
    print(f'now make its tile: {tiles} (writes bitmaps/Level_shooting_rangeTile.jpg and its class)')


if __name__ == '__main__':
    main()
