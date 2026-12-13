#!/usr/bin/env python3
"""make_artefact_icon.py: Catch the Artifact's mode icon (the lobby's SrvGameModeIcons frame 12,
GameModeIconCatchTheBattery; the wiki's modes/12.webp is made from it), drawn from the game's own
artefact, the one Artifact Hunt and Catch the Artifact play: "Glow of the Forest",
models/item/artefacts/artefact_shining_forest (the artefact-hunt content pack's).

usage: python3 -I make_artefact_icon.py --model <converted_model> --texture <artefact_shining_forest.dds>
                                        --mode-icon <file> [--variant 1|2|3] [--variants <folder>]

--model      models/item/artefacts/artefact_shining_forest.model/render/artefact_shining_forest_s/converted_model
             (`srp-game-data get` of the players' files; sha256 checked)
--texture    textures/item/artefacts/artefact_shining_forest.dds (its material's; sha256 checked)
--mode-icon  srp-026g/flash/lobby_menu/bitmaps/GameModeIconCatchTheBattery.png
--variant    which drawing the mode icon is (VARIANT below: the one wired); the others are kept so a swap
             is this one number
--variants   writes every variant there too (variant-<n>.png), for a preview beside the other icons

Every variant is in the other mode icons' look (make_battery_icon.py --mode-icon, the free-for-all cards):
the object drawn from its mesh in its own texture, lit by its faces' turn, a 1.5 px navy outline round
it, on no badge (Artifact Hunt's icon is the artefact on the protective device's round badge; a
free-for-all card's is its object alone):

1. the artefact alone, its lattice in its texture, its forest glow (the pack's green) behind it;
2. the artefact over Free for all's skull (GameModeIconFreeForAll.png, its lower right), the card's mark;
3. the artefact over two crossed rifles (GameModeIconRacket.png, dimmed), a fight around it.

The artefact is a ball of woven branches: its texture's alpha cuts the gaps (a point of a face whose
texture alpha is under a half is not drawn, and what lies behind it is), as the game's alpha test does.

Needs Pillow and numpy.
"""
import argparse
import hashlib
import math
from pathlib import Path
import struct
import sys

import numpy as np
from PIL import Image, ImageFilter

HERE = Path(__file__).resolve().parent
BITMAPS = HERE.parents[1] / 'flash' / 'lobby_menu' / 'bitmaps'
MODEL_SHA256 = 'a21f17d31457dafe84478dc07d0811ead58baa360054649b435c9b00d4f31ec1'
TEXTURE_SHA256 = '276551ac17a8cdef5df270c1d7041ab160c0da643109c533441eec2facd594a4'
SKULL = BITMAPS / 'GameModeIconFreeForAll.png'
RIFLES = BITMAPS / 'GameModeIconRacket.png'

VARIANT = 1                      # the one wired (GameModeIconCatchTheBattery.png)
YAW, PITCH = 20, -18             # degrees: the ball a little from above
SIZE = (61, 56)                  # the lobby's mode icons
SS = 12                          # drawn at 12x, then reduced
ALPHA_CUT = 0.5                  # the texture's alpha test
LIGHT = np.array((-0.45, 0.75, 0.5))   # from the upper left, towards the viewer
EXPOSURE = 1.7                   # the texture's brightness at light 1 (its wood is dark)
AMBIENT = 0.35
OUTLINE = 1.5, (4, 7, 13)        # px, colour: the other mode icons' navy outline
GLOW = (120, 220, 90)            # the forest glow (the carrier's glow particles' green)


def checked(path, digest, what):
    data = path.read_bytes()
    if digest and hashlib.sha256(data).hexdigest() != digest:
        sys.exit(f'{path}: not {what} (sha256 {hashlib.sha256(data).hexdigest()})')
    return data


def mesh(data):
    """Positions, texture coordinates and triangles of the artefact's converted_model: 28-byte
    vertices (position, three packed vectors, the coordinates as two halves), 16-bit indices."""
    kind, size, count = struct.unpack_from('<III', data)
    stride = (size - 4) // count
    assert kind == 3 and stride == 28, (kind, stride)
    raw = np.frombuffer(data[12:12 + count * stride], np.uint8).reshape(count, stride)
    positions = raw[:, :12].copy().view('<f4').astype(float)
    coordinates = raw[:, 24:28].copy().view('<f2').astype(float)
    kind, _, icount = struct.unpack_from('<III', data, 8 + size)
    assert kind == 4
    triangles = np.array(struct.unpack_from(f'<{icount}H', data, 20 + size)).reshape(-1, 3)
    return positions, coordinates, triangles


def render(positions, coordinates, triangles, texture, rows):
    """The artefact `rows` high, orthographic, turned YAW and PITCH: RGB and coverage, the alpha
    test applied per point, each point lit by its face's turn (both sides of a face lit alike)."""
    y, p = math.radians(YAW), math.radians(PITCH)
    view = (np.array([[1, 0, 0], [0, math.cos(p), -math.sin(p)], [0, math.sin(p), math.cos(p)]])
            @ np.array([[math.cos(y), 0, math.sin(y)], [0, 1, 0], [-math.sin(y), 0, math.cos(y)]]))
    q = positions @ view.T
    lo, hi = q[:, :2].min(0), q[:, :2].max(0)
    scale = (rows - 1) / (hi[1] - lo[1])
    x, yy, z = (q[:, 0] - lo[0]) * scale, (hi[1] - q[:, 1]) * scale, q[:, 2]
    height, width = rows, int(math.ceil((hi[0] - lo[0]) * scale)) + 1
    pixels = np.asarray(texture.convert('RGBA')).astype(float) / 255
    th, tw = pixels.shape[:2]
    depth = np.full((height, width), np.inf)
    rgb = np.zeros((height, width, 3))
    for corners in triangles:
        xs, ys, zs = x[corners], yy[corners], z[corners]
        det = (ys[1] - ys[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (ys[0] - ys[2])
        if abs(det) < 1e-12:
            continue
        x0, x1 = max(int(xs.min()), 0), min(int(math.ceil(xs.max())), width - 1)
        y0, y1 = max(int(ys.min()), 0), min(int(math.ceil(ys.max())), height - 1)
        gx, gy = np.meshgrid(np.arange(x0, x1 + 1) + .5, np.arange(y0, y1 + 1) + .5)
        l0 = ((ys[1] - ys[2]) * (gx - xs[2]) + (xs[2] - xs[1]) * (gy - ys[2])) / det
        l1 = ((ys[2] - ys[0]) * (gx - xs[2]) + (xs[0] - xs[2]) * (gy - ys[2])) / det
        l2 = 1 - l0 - l1
        d = l0 * zs[0] + l1 * zs[1] + l2 * zs[2]
        uv = l0[..., None] * coordinates[corners[0]] + l1[..., None] * coordinates[corners[1]] \
            + l2[..., None] * coordinates[corners[2]]
        texel = pixels[np.clip((uv[..., 1] % 1 * th).astype(int), 0, th - 1),
                       np.clip((uv[..., 0] % 1 * tw).astype(int), 0, tw - 1)]
        near = (l0 >= 0) & (l1 >= 0) & (l2 >= 0) & (d < depth[y0:y1 + 1, x0:x1 + 1]) & (texel[..., 3] >= ALPHA_CUT)
        if not near.any():
            continue
        a, b, c = positions[corners]
        normal = np.cross(b - a, c - a)
        normal = normal / max(np.linalg.norm(normal), 1e-12)
        if normal @ view[2] > 0:
            normal = -normal
        light = AMBIENT + (1 - AMBIENT) * abs(float(normal @ (LIGHT / np.linalg.norm(LIGHT))))
        depth[y0:y1 + 1, x0:x1 + 1][near] = d[near]
        rgb[y0:y1 + 1, x0:x1 + 1][near] = texel[..., :3][near] * EXPOSURE * light
    return np.clip(rgb, 0, 1), np.isfinite(depth)


def dilated(mask, size):
    return np.asarray(Image.fromarray(mask.astype(np.uint8) * 255).filter(ImageFilter.MaxFilter(size))) > 0


def outlined(rgb, shape, width_px, glow=False):
    """The drawing reduced to `width_px` wide, with the navy outline (and, with `glow`, the forest
    glow behind it) as an RGBA image cut to what it draws."""
    rows, cols = np.nonzero(shape)
    shape = shape[rows.min():rows.max() + 1, cols.min():cols.max() + 1]
    rgb = rgb[rows.min():rows.max() + 1, cols.min():cols.max() + 1]
    scale = width_px / shape.shape[1]
    width, colour = OUTLINE
    reach = int(math.ceil(width / scale))
    # the lattice's gaps are filled for the outline: it rings the ball, not each branch
    solid = np.asarray(Image.fromarray(shape.astype(np.uint8) * 255).filter(ImageFilter.MaxFilter(2 * reach + 1))
                       .filter(ImageFilter.MinFilter(2 * reach + 1))) > 0
    margin = 6 * reach if glow else 2 * reach
    shape_p = np.pad(shape, margin)
    solid = np.pad(solid, margin)
    rgb = np.pad(rgb, ((margin, margin), (margin, margin), (0, 0)))
    big = Image.new('RGBA', shape_p.shape[::-1], (0, 0, 0, 0))
    if glow:
        halo = Image.fromarray(dilated(solid, 2 * reach + 1).astype(np.uint8) * 140).filter(
            ImageFilter.GaussianBlur(2.0 * reach))
        layer = Image.new('RGBA', big.size, GLOW + (255,))
        layer.putalpha(halo)
        big.alpha_composite(layer)
    ring = Image.fromarray(dilated(shape_p, 2 * reach + 1).astype(np.uint8) * 255).filter(
        ImageFilter.GaussianBlur(reach / 2))
    navy = Image.new('RGBA', big.size, colour + (255,))
    navy.putalpha(ring)
    big.alpha_composite(navy)
    # the ball's gaps: its inside, dark
    gaps = (solid & ~shape_p) * 0.55
    big.alpha_composite(Image.fromarray(np.round(np.dstack([np.zeros_like(rgb), gaps]) * 255).astype(np.uint8), 'RGBA'))
    big.alpha_composite(Image.fromarray(np.round(np.dstack([rgb, shape_p]) * 255).astype(np.uint8), 'RGBA'))
    small = big.resize((round(big.width * scale), round(big.height * scale)), Image.LANCZOS)
    return small.crop(small.getbbox())


def artefact(model, texture, width_px, glow=False):
    positions, coordinates, triangles = mesh(model)
    rgb, shape = render(positions, coordinates, triangles, texture, int(width_px * SS))
    return outlined(rgb, shape, width_px, glow)


def fitted(layer):
    """`layer` made small enough for the icon (a glow's margin may make it larger)."""
    scale = min(1.0, SIZE[0] / layer.width, SIZE[1] / layer.height)
    if scale < 1.0:
        layer = layer.resize((int(layer.width * scale), int(layer.height * scale)), Image.LANCZOS)
    return layer


def centred(layer, at=None):
    layer = fitted(layer)
    icon = Image.new('RGBA', SIZE)
    if at is None:
        at = ((SIZE[0] - layer.width) // 2, (SIZE[1] - layer.height) // 2)
    icon.alpha_composite(layer, at)
    return icon


def dimmed(image, factor):
    pixels = np.asarray(image.convert('RGBA')).astype(float)
    pixels[..., :3] *= factor
    return Image.fromarray(np.round(pixels).astype(np.uint8), 'RGBA')


def variant(number, model, texture):
    if number == 1:
        return centred(artefact(model, texture, 46, glow=True))
    if number == 2:
        skull = Image.open(SKULL).convert('RGBA')
        base = Image.new('RGBA', SIZE)
        small = skull.resize((40, 37), Image.LANCZOS)
        base.alpha_composite(small, (SIZE[0] - small.width - 1, SIZE[1] - small.height))
        ball = artefact(model, texture, 40)
        base.alpha_composite(ball, (1, 0))
        return base
    if number == 3:
        base = dimmed(Image.open(RIFLES), 0.8)
        ball = fitted(artefact(model, texture, 36, glow=True))
        base.alpha_composite(ball, ((SIZE[0] - ball.width) // 2, (SIZE[1] - ball.height) // 2))
        return base
    raise ValueError(number)


VARIANTS = (1, 2, 3)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--model', type=Path, required=True)
    parser.add_argument('--texture', type=Path, required=True)
    parser.add_argument('--mode-icon', type=Path)
    parser.add_argument('--variant', type=int, choices=VARIANTS, default=VARIANT)
    parser.add_argument('--variants', type=Path)
    args = parser.parse_args()
    if not (args.mode_icon or args.variants):
        parser.error('--mode-icon, --variants or both')
    model = checked(args.model, MODEL_SHA256, "the artefact's mesh (artefact_shining_forest_s converted_model)")
    texture = Image.open(args.texture)
    checked(args.texture, TEXTURE_SHA256, "the artefact's texture (artefact_shining_forest.dds)")
    if args.mode_icon:
        variant(args.variant, model, texture).save(args.mode_icon, optimize=True)
    if args.variants:
        args.variants.mkdir(parents=True, exist_ok=True)
        for number in VARIANTS:
            variant(number, model, texture).save(args.variants / f'variant-{number}.png', optimize=True)


if __name__ == '__main__':
    main()
