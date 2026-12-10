#!/usr/bin/env python3
"""make_arms_race_icon.py: FFA: Arms Race's mode icon (the lobby's SrvGameModeIcons frame 13,
GameModeIconArmsRace.png), from 0.69d's own: frame 5 of 0.69d's loading-screen mode icons
(`SrvGameModeIcons`, character 51 of `loading_screen.gfx` in 0.69d0's `resources.58.db`; its picture
the DefineSubImage of `loading_screen_i1.dds`, 73 x 65, its native size there), the one no 0.69d
config uses: a soldier raising a weapon over a blue-grey disc. The owner's pick, 2026-12-03 ("let's
use f5 without config, at least it looks interesting").

usage: python3 -I make_arms_race_icon.py <0.69d frame 5, 73x65 PNG> <out.png>

The picture is fitted into the lobby's 61 x 56 mode icon as the other cards' are: its aspect kept,
as large as fits (61 x 54), centred, nothing cut; resampled with its alpha premultiplied, so its
edge keeps its colour. Needs Pillow.
"""
import sys

from PIL import Image

SIZE = (61, 56)                  # the lobby's mode icons
SOURCE = (73, 65)                # 0.69d's frame 5


def fitted(picture):
    scale = min(SIZE[0] / picture.width, SIZE[1] / picture.height)
    size = (round(picture.width * scale), round(picture.height * scale))
    small = picture.convert('RGBa').resize(size, Image.LANCZOS).convert('RGBA')
    out = Image.new('RGBA', SIZE, (0, 0, 0, 0))
    out.paste(small, ((SIZE[0] - size[0]) // 2, (SIZE[1] - size[1]) // 2))
    return out


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    picture = Image.open(sys.argv[1]).convert('RGBA')
    if picture.size != SOURCE:
        sys.exit(f'{sys.argv[1]}: {picture.size}, not 0.69d frame 5\'s {SOURCE}')
    fitted(picture).save(sys.argv[2], optimize=True)


if __name__ == '__main__':
    main()
