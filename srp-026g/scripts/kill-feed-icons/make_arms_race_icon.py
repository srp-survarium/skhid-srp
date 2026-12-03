#!/usr/bin/env python3
"""make_arms_race_icon.py: FFA: Arms Race's mode icon (the lobby's SrvGameModeIcons,
GameModeIconArmsRace), made from the game's own pictures: the lobby's item icons of the guns
(the wiki's servers/web-server/wiki/icons/items/<item>.webp) and Catch the Battery's battery
(GameModeIconCatchTheBattery.png as commit 255019cc1 left it, the kill feed's drawing of the battery
mesh, make_battery_icon.py at that commit; read with `git show`, sha256 checked).

usage: python3 -I make_arms_race_icon.py <out.png> [--variant 1|2|3]

Every variant is in the free-for-all cards' look (GameModeIconRacket.png, GameModeIconPistols.png):
each gun recoloured to Racket's steel blue-grey (its shades ranked onto Racket's), a 1.5 px navy
outline round each piece, 61 x 56 on no background. The ladder climbs from the strongest gun to the
weakest, then the battery strike wins:

1. three guns stacked as steps, each smaller up the stack (PKP, MP5, TT-33), a double chevron up beside;
2. the battery over the PKP, a double chevron up beside: from the first gun to the battery strike;
3. a rifle, a pistol and the battery on a diagonal up to the right, as steps (AK-74M, TT-33, battery).

Needs Pillow and numpy.
"""
import argparse
import hashlib
from io import BytesIO
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BITMAPS = HERE.parents[1] / 'flash' / 'lobby_menu' / 'bitmaps'
ITEMS = HERE.parents[1] / 'servers' / 'web-server' / 'wiki' / 'icons' / 'items'
RACKET = BITMAPS / 'GameModeIconRacket.png'
BATTERY_BLOB = '255019cc1:srp-026g/flash/lobby_menu/bitmaps/GameModeIconCatchTheBattery.png'
BATTERY_SHA256 = '3671bf756c994cfdac78fb466b481dba62c19994df55cef68b328179aabe63f1'

VARIANT = 1                      # the one wired (GameModeIconArmsRace.png)
SIZE = (61, 56)                  # the lobby's mode icons
SS = 4                           # pieces outlined at 4x, then reduced
OUTLINE = 1.5, (4, 7, 13)        # px, colour: the other mode icons' navy outline
SOLID = 128                      # an item icon's pixel at this alpha or more is the gun (under it: its soft shadow)


def racket_ramp():
    """Racket's shades, darkest to lightest: its opaque pixels past the darkest tenth (its outline)."""
    pixels = np.asarray(Image.open(RACKET).convert('RGBA')).astype(float)
    opaque = pixels[pixels[..., 3] > 250][:, :3]
    opaque = opaque[np.argsort(opaque.mean(1))]
    return opaque[len(opaque) // 10:]


def recoloured(image, ramp):
    """The gun of an item icon (its soft shadow dropped), its shades replaced by Racket's of the same rank."""
    pixels = np.asarray(image).astype(float)
    alpha = np.clip((pixels[..., 3] - SOLID / 2) * 255 / SOLID, 0, 255)
    shade = pixels[..., :3] @ (0.299, 0.587, 0.114)
    ranked = np.sort(shade[pixels[..., 3] >= SOLID])
    ranks = np.searchsorted(ranked, shade, side='right') / len(ranked)
    index = np.clip((ranks * (len(ramp) - 1)).astype(int), 0, len(ramp) - 1)
    return Image.fromarray(np.round(np.dstack([ramp[index], alpha])).astype(np.uint8), 'RGBA')


def outlined(layer, width_px):
    """`layer` reduced to `width_px` wide with the navy outline round it, cut to what it draws."""
    width, colour = OUTLINE
    reach = round(width * SS)
    piece = layer.resize((width_px * SS, max(1, round(layer.height * width_px * SS / layer.width))), Image.LANCZOS)
    canvas = Image.new('RGBA', (piece.width + 4 * reach, piece.height + 4 * reach))
    drawn = Image.new('RGBA', canvas.size)
    drawn.alpha_composite(piece, (2 * reach, 2 * reach))
    shape = Image.fromarray(((np.asarray(drawn)[..., 3] > 32) * 255).astype(np.uint8))
    ring = shape.filter(ImageFilter.MaxFilter(2 * reach + 1)).filter(ImageFilter.GaussianBlur(reach / 3))
    navy = Image.new('RGBA', canvas.size, colour + (255,))
    navy.putalpha(ring)
    canvas.alpha_composite(navy)
    canvas.alpha_composite(drawn)
    small = canvas.resize((canvas.width // SS, canvas.height // SS), Image.LANCZOS)
    return small.crop(small.getbbox())


def gun(item, width_px, ramp):
    image = Image.open(ITEMS / f'{item}.webp').convert('RGBA')
    return outlined(recoloured(image.crop(image.getbbox()), ramp), width_px)


def battery(width_px):
    """The battery mode icon's battery (already outlined), `width_px` wide."""
    data = subprocess.run(['git', '-C', str(ROOT), 'show', BATTERY_BLOB], capture_output=True, check=True).stdout
    if hashlib.sha256(data).hexdigest() != BATTERY_SHA256:
        sys.exit(f'{BATTERY_BLOB}: not the battery mode icon (sha256 {hashlib.sha256(data).hexdigest()})')
    image = Image.open(BytesIO(data)).convert('RGBA')
    image = image.crop(image.getbbox())
    return image.resize((width_px, round(image.height * width_px / image.width)), Image.LANCZOS)


def chevron(width_px, ramp):
    """A double chevron up (a rank's), in Racket's light steel (each one's lower half a shade
    darker), outlined as a gun."""
    w = width_px * 16
    stroke = w * 0.26
    one = round(w * 0.55)                        # one chevron's height
    gap = round(stroke * 1.35)                   # the second's offset down
    h = one + gap
    light, dark = (tuple(int(c) for c in ramp[int(len(ramp) * q)]) for q in (0.98, 0.72))
    layer = Image.new('RGBA', (w, h))
    for top in (0, gap):
        points = [(0, top + one - stroke * 0.7), (w / 2, top), (w, top + one - stroke * 0.7),
                  (w - stroke * 0.7, top + one), (w / 2, top + stroke), (stroke * 0.7, top + one)]
        upper = Image.new('L', (w, h))
        ImageDraw.Draw(upper).rectangle((0, top, w, top + one * 0.55), fill=255)
        dim, lit = Image.new('RGBA', (w, h)), Image.new('RGBA', (w, h))
        ImageDraw.Draw(dim).polygon(points, fill=dark + (255,))
        ImageDraw.Draw(lit).polygon(points, fill=light + (255,))
        layer.alpha_composite(Image.composite(lit, dim, upper))
    return outlined(layer, width_px)


def variant(number):
    ramp = racket_ramp()
    icon = Image.new('RGBA', SIZE)

    def place(layer, x, y):
        icon.alpha_composite(layer, (int(x), int(y)))

    bottom = SIZE[1]
    if number == 1:
        pkp, mp5, tt = gun('pkp_pecheneg', 58, ramp), gun('mp5a1', 40, ramp), gun('tt_33', 21, ramp)
        up = chevron(16, ramp)
        place(pkp, 0, bottom - pkp.height)
        y = bottom - pkp.height - mp5.height + 7
        place(mp5, 1, y)
        place(tt, 3, y - tt.height + 8)
        place(up, SIZE[0] - up.width - 6, 0)
        return icon
    if number == 2:
        cell, pkp = battery(40), gun('pkp_pecheneg', 59, ramp)
        up = chevron(16, ramp)
        place(cell, SIZE[0] - cell.width, 0)
        place(pkp, 0, bottom - pkp.height)
        place(up, 1, 2)
        return icon
    if number == 3:
        ak, tt, cell = gun('ak_74m', 44, ramp), gun('tt_33', 22, ramp), battery(30)
        place(ak, 0, bottom - ak.height)
        place(tt, 21, bottom - ak.height - tt.height + 6)
        place(cell, SIZE[0] - cell.width, 0)
        return icon
    raise ValueError(number)


VARIANTS = (1, 2, 3)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('--variant', type=int, choices=VARIANTS, default=VARIANT)
    args = parser.parse_args()
    variant(args.variant).save(args.out, optimize=True)


if __name__ == '__main__':
    main()
