#!/usr/bin/env python3
"""make_icon.py: the modifiers atlas's icon of an armour set's skill points (docs/notes/set-skill-points.md):
two ranks stacked upwards, the skills window's step up, with a plus at the lower right, the badge place of
the ammo crate refill icon (cell 30). Drawn in the stock cells' look, as srp's other cells
(flash/lobby_menu/cells.tsv): the grey body (159, 167, 166) with a light top edge, a rank's left arm a facet in
shade as the stock shield's (cell 0), a soft shadow down and to the right, the size of the stock drawings (about
8..31 of the 38 px cell).

    python3 -I make_icon.py <out.png> [--preview <preview.png> --original <lobby_menu.swf>]

<out.png> is flash/lobby_menu/cells/skill_points.png (cells.tsv draws it into its cell at build).
--preview writes a sheet for the owner: the icon and five stock cells of the original's atlas, at
their size and eight times it, on the set card's dark ground. No dependencies but the repository's
tools/actionscript/swf.py (the original's atlas, for the preview).
"""
import argparse
import struct
import sys
import zlib
from pathlib import Path

SIDE = 38
SAMPLES = 8
BODY = (159, 167, 166)
EDGE = (205, 209, 208)
# A rank's left arm is a facet in shade, darker to its outer end, as the stock shield's left half (cell 0).
SHADE = ((112, 119, 118), (150, 158, 157))
SHADOW = 0.55
# The preview's stock neighbours (cells of LobbyMenu_ModifierIcons) and its ground (the card's).
NEIGHBOURS = (0, 5, 11, 14, 20)
GROUND = (24, 26, 26)
SCALE = 8


def chevron(cx, top, half, rise, thick):
    """An upward chevron: its apex at (cx, top), its arms `half` wide and `rise` down, `thick` tall."""
    return [(cx - half, top + rise), (cx, top), (cx + half, top + rise),
            (cx + half, top + rise + thick), (cx, top + thick), (cx - half, top + rise + thick)]


def inside(polygon, x, y):
    """Whether (x, y) is inside `polygon` (even-odd)."""
    hit = False
    for (x0, y0), (x1, y1) in zip(polygon, polygon[1:] + polygon[:1]):
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            hit = not hit
    return hit


def plus(cx, cy, arm, half, x, y, grow=0.0):
    """Whether (x, y) is in a plus centred on (cx, cy), `arm` from the centre to an end, `half` its bar's
    half thickness; `grow` widens it all round (the gap the plus keeps around it)."""
    dx, dy = abs(x - cx), abs(y - cy)
    return (dx <= arm + grow and dy <= half + grow) or (dy <= arm + grow and dx <= half + grow)


RANKS = [chevron(17, 9, 8.5, 7.5, 4.2), chevron(17, 15.5, 8.5, 7.5, 4.2)]
BADGE = (26.5, 26, 4.6, 1.6)
GAP = 1.4


def sample(x, y):
    """The body's colour at (x, y), or None outside it."""
    if plus(*BADGE, x, y):
        return BODY
    if plus(*BADGE, x, y, GAP):
        return None
    for rank in RANKS:
        if inside(rank, x, y):
            left, cx = rank[0][0], rank[1][0]
            if x >= cx:
                return BODY
            t = (x - left) / (cx - left)
            return tuple(o + (i - o) * t for o, i in zip(*SHADE))
    return None


def coverage():
    """The icon's body: each pixel's covered share (0..1) and its colour, by SIDE x SIDE."""
    share = [[0.0] * SIDE for _ in range(SIDE)]
    colour = [[BODY] * SIDE for _ in range(SIDE)]
    for py in range(SIDE):
        for px in range(SIDE):
            hits = [c for sy in range(SAMPLES) for sx in range(SAMPLES)
                    if (c := sample(px + (sx + 0.5) / SAMPLES, py + (sy + 0.5) / SAMPLES)) is not None]
            share[py][px] = len(hits) / SAMPLES ** 2
            if hits:
                colour[py][px] = tuple(sum(c[i] for c in hits) / len(hits) for i in range(3))
    return share, colour


def icon():
    """The icon's RGBA bytes (not premultiplied), SIDE x SIDE."""
    body, paint = coverage()
    at = lambda grid, x, y: grid[y][x] if 0 <= x < SIDE and 0 <= y < SIDE else 0.0
    # The shadow: the body one pixel down and right, blurred over 3 x 3.
    shadow = [[sum(at(body, x - 1 + i, y - 1 + j) for i in (-1, 0, 1) for j in (-1, 0, 1)) / 9
               for x in range(SIDE)] for y in range(SIDE)]
    out = bytearray()
    for y in range(SIDE):
        for x in range(SIDE):
            a = body[y][x]
            light = max(0.0, a - at(body, x, y - 1))
            colour = [b + (e - b) * light for b, e in zip(paint[y][x], EDGE)]
            s = SHADOW * shadow[y][x] * (1 - a)
            alpha = a + s
            rgb = [c * a / alpha if alpha else 0 for c in colour]
            out += bytes(round(v) for v in rgb) + bytes([round(255 * min(1.0, alpha))])
    return bytes(out)


def png(width, height, rgba):
    """An 8-bit RGBA PNG."""
    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
    rows = b''.join(b'\0' + rgba[y * width * 4:(y + 1) * width * 4] for y in range(height))
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 6, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(rows, 9)) + chunk(b'IEND', b''))


def stock_cells(original):
    """{cell: RGBA bytes (not premultiplied)} of NEIGHBOURS, from the original movie's modifiers atlas."""
    sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools' / 'actionscript'))
    import swf
    tags = swf.split(swf.uncompressed(original.read_bytes()))[1]
    bound = {name: cid for cid, name in swf.symbol_classes(tags)}['LobbyMenu_ModifierIcons']
    body = next(swf.payload(raw) for kind, raw in tags if kind == swf.DEFINE_BITS_LOSSLESS2
                and struct.unpack_from('<H', swf.payload(raw))[0] == bound)
    _, _, width, height = struct.unpack_from('<HBHH', body)
    argb = zlib.decompress(body[7:])
    rows = height // SIDE
    out = {}
    for cell in NEIGHBOURS:
        column, row = divmod(cell, rows)
        rgba = bytearray()
        for y in range(SIDE):
            for x in range(SIDE):
                i = ((row * SIDE + y) * width + column * SIDE + x) * 4
                a, r, g, b = argb[i:i + 4]
                rgba += bytes([min(255, c * 255 // a) if a else 0 for c in (r, g, b)] + [a])
        out[cell] = bytes(rgba)
    return out


def preview(icons):
    """A sheet of `icons` (RGBA cells) on GROUND: a row at their size, a gap, a row eight times it."""
    width, gap = len(icons) * SIDE * SCALE, 8
    height = SIDE + gap + SIDE * SCALE
    sheet = bytearray(bytes(GROUND) * (width * height))

    def put(x, y, rgba):
        i = (y * width + x) * 3
        a = rgba[3] / 255
        sheet[i:i + 3] = bytes(round(c * a + g * (1 - a)) for c, g in zip(rgba[:3], sheet[i:i + 3]))

    for n, cell in enumerate(icons):
        for y in range(SIDE):
            for x in range(SIDE):
                rgba = cell[(y * SIDE + x) * 4:(y * SIDE + x) * 4 + 4]
                put(n * SIDE * SCALE + (SIDE * SCALE - SIDE) // 2 + x, y, rgba)
                for j in range(SCALE):
                    for i in range(SCALE):
                        put(n * SIDE * SCALE + x * SCALE + i, SIDE + gap + y * SCALE + j, rgba)
    rgba = b''.join(bytes(sheet[i:i + 3]) + b'\xff' for i in range(0, len(sheet), 3))
    return png(width, height, rgba)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('--preview', type=Path)
    parser.add_argument('--original', type=Path)
    args = parser.parse_args()
    drawn = icon()
    args.out.write_bytes(png(SIDE, SIDE, drawn))
    if args.preview:
        if not args.original:
            parser.error('--preview needs --original')
        stock = stock_cells(args.original)
        args.preview.write_bytes(preview([drawn] + [stock[cell] for cell in NEIGHBOURS]))


if __name__ == '__main__':
    main()
