#!/usr/bin/env python3
"""make_icon.py: the modifiers atlas's icons of an armour set's skill points, one a tree
(docs/notes/set-skill-points.md): the tree's emblem of the skills window's tab (lobby_menu.swf sprite
2033, the tab button's `icon`: frame 3 the survival tree's, 4 the technical, 5 the artefact tree's),
redrawn at the stock drawings' size, with a plus at the lower right, the badge place of the ammo crate
refill icon (cell 30): skill points a set gives.

- survival: the tab's syringe, from its plunger at the lower left up to its needle; the tab's red
  cross behind it is left out (beside the badge it would read as a second plus);
- technical: the tab's open bear trap seen from above, simplified to its jaws' ring with their teeth
  and the pressure plate in the middle (the tab's springs left out);
- anomalies: the tab's leaf, its stem at the lower left, its midrib a groove.

Drawn in the stock cells' look, as srp's other cells (flash/lobby_menu/cells.tsv): the grey body
(159, 167, 166) with a light top edge, a facet in shade as the stock shield's left half (cell 0), a soft
shadow down and to the right, about 8..31 of the 38 px cell.

    python3 -I make_icon.py <cells folder> [--preview <preview.png> --original <lobby_menu.swf>]

Writes <cells folder>/skill_points_<tree>.png (cells.tsv draws each into its cell at build). --preview
writes a sheet for the owner: each icon beside the tab emblem it is drawn from, and five stock cells of
the original's atlas, at their size and eight times it, on the set card's dark ground, each named. No
dependencies but the repository's tools/actionscript/swf.py (the original movie, for the preview).
"""
import argparse
import base64
import math
import re
import struct
import sys
import zlib
from pathlib import Path

SIDE = 38
SAMPLES = 8
BODY = (159, 167, 166)
EDGE = (205, 209, 208)
# A facet in shade, darker to its outer end, as the stock shield's left half (cell 0); a groove.
SHADE = ((112, 119, 118), (150, 158, 157))
GROOVE = (92, 98, 97)
SHADOW = 0.55
# The badge: a plus, its centre, arm and bar's half thickness, and the gap it keeps around it.
BADGE = (27, 26.5, 4.6, 1.6)
GAP = 1.4
# The tab emblems' sprite in lobby_menu.swf, and each tree's frame in it.
TAB_SPRITE = 2033
# The preview's stock neighbours (cells of LobbyMenu_ModifierIcons) and its ground (the card's).
NEIGHBOURS = (0, 5, 11, 14, 20)
GROUND = (24, 26, 26)
SCALE = 8


def plus(cx, cy, arm, half, x, y, grow=0.0):
    """Whether (x, y) is in a plus centred on (cx, cy), `arm` from the centre to an end, `half` its bar's
    half thickness; `grow` widens it all round."""
    dx, dy = abs(x - cx), abs(y - cy)
    return (dx <= arm + grow and dy <= half + grow) or (dy <= arm + grow and dx <= half + grow)


def axis(x0, y0, x1, y1):
    """(u, v) of a point along the line from (x0, y0) towards (x1, y1): `u` its distance along it from
    (x0, y0), `v` across it (positive to the line's left as drawn, y down)."""
    length = math.hypot(x1 - x0, y1 - y0)
    dx, dy = (x1 - x0) / length, (y1 - y0) / length
    return lambda x, y: ((x - x0) * dx + (y - y0) * dy, (x - x0) * dy - (y - y0) * dx)


def shaded(t):
    """The facet's colour `t` of the way from its outer end (0) to its inner one (1)."""
    t = min(1.0, max(0.0, t))
    return tuple(o + (i - o) * t for o, i in zip(*SHADE))


# The syringe: along its axis from the plunger's end, `(from, to, half width)` of each part.
SYRINGE = axis(8.5, 28.5, 27.5, 9.5)
SYRINGE_PARTS = [(0.0, 1.6, 4.2), (1.6, 4.4, 1.2), (4.4, 5.8, 4.4), (5.8, 17.0, 3.0), (17.0, 19.4, 1.5),
                 (19.4, 26.5, 0.65)]


def survival(x, y):
    u, v = SYRINGE(x, y)
    for start, end, half in SYRINGE_PARTS:
        if start <= u <= end and abs(v) <= half:
            # the barrel's graduation: two grooves across it
            if 5.8 <= u <= 17.0 and any(abs(u - g) < 0.45 for g in (9.5, 13.0)) and abs(v) < 2.2:
                return GROOVE
            return shaded(1 - abs(v) / half) if v > 0 else BODY
    return None


# The bear trap: its centre, the jaws' ring (outer radii, thickness), the teeth and the plate.
TRAP = (16.0, 16.5)
TRAP_R = (9.6, 7.6)
# The jaws' hinges with their springs: a bar out of the ring at its left and right ends.
HINGE = (2.6, 1.7)
RING = 2.3
TEETH = 5


def ellipse(x, y, rx, ry):
    """Where (x, y) is against an ellipse of radii (rx, ry) about TRAP: 1 on it."""
    return math.hypot((x - TRAP[0]) / rx, (y - TRAP[1]) / ry)


def technical(x, y):
    outer = ellipse(x, y, *TRAP_R)
    inner = ellipse(x, y, TRAP_R[0] - RING, TRAP_R[1] - RING)
    colour = shaded((x - (TRAP[0] - TRAP_R[0] - HINGE[0])) / (TRAP_R[0] + HINGE[0])) if x < TRAP[0] else BODY
    if TRAP_R[0] - 1 <= abs(x - TRAP[0]) <= TRAP_R[0] + HINGE[0] and abs(y - TRAP[1]) <= HINGE[1]:
        return colour
    if outer > 1:
        return None
    if inner >= 1:
        return colour
    # the teeth: triangles from the ring inwards, TEETH on each jaw (the upper and the lower half)
    angle = math.atan2((y - TRAP[1]) / (TRAP_R[1] - RING), (x - TRAP[0]) / (TRAP_R[0] - RING))
    phase = (angle / math.pi * TEETH) % 1.0
    depth = 1 - inner
    if depth < 0.55 * (1 - abs(phase - 0.5) * 2) and abs(math.sin(angle)) > 0.3:
        return colour
    # the pressure plate, and the seam where the jaws meet across it
    if ellipse(x, y, 4.2, 2.9) <= 1:
        return GROOVE if abs(y - TRAP[1]) < 0.35 else colour
    return None


# The leaf: a lens from its base to its tip, its stem, its midrib.
LEAF = axis(10.0, 26.5, 27.0, 8.5)
LEAF_LENGTH = math.hypot(17.0, 18.0)
LEAF_HALF = 7.0


def anomalies(x, y):
    u, v = LEAF(x, y)
    # the lens: within a circle about each side's centre, as two arcs meet at the base and the tip
    radius = (LEAF_LENGTH ** 2 / 4 + LEAF_HALF ** 2) / (2 * LEAF_HALF)
    offset = radius - LEAF_HALF
    mid = LEAF_LENGTH / 2
    in_leaf = all(math.hypot(u - mid, v - side * offset) <= radius for side in (1, -1))
    stem = -3.2 <= u <= 0.5 and abs(v + 0.15 * u) <= 0.9
    if not in_leaf and not stem:
        return None
    if in_leaf and 1.0 < u < LEAF_LENGTH - 2.5 and abs(v - 0.9 * math.sin(u / LEAF_LENGTH * math.pi)) < 0.5:
        return GROOVE
    return shaded(0.35 + 0.65 * u / LEAF_LENGTH) if v < 0 else BODY


TREES = [('survival', 3, survival), ('technical', 4, technical), ('anomalies', 5, anomalies)]


def sample(emblem, x, y):
    """The icon's colour at (x, y), or None outside it: the badge over the emblem, a gap between."""
    if plus(*BADGE, x, y):
        return BODY
    if plus(*BADGE, x, y, GAP):
        return None
    return emblem(x, y)


def icon(emblem):
    """The icon's RGBA bytes (not premultiplied), SIDE x SIDE."""
    share = [[0.0] * SIDE for _ in range(SIDE)]
    paint = [[BODY] * SIDE for _ in range(SIDE)]
    for py in range(SIDE):
        for px in range(SIDE):
            hits = [c for sy in range(SAMPLES) for sx in range(SAMPLES)
                    if (c := sample(emblem, px + (sx + 0.5) / SAMPLES, py + (sy + 0.5) / SAMPLES)) is not None]
            share[py][px] = len(hits) / SAMPLES ** 2
            if hits:
                paint[py][px] = tuple(sum(c[i] for c in hits) / len(hits) for i in range(3))
    at = lambda grid, x, y: grid[y][x] if 0 <= x < SIDE and 0 <= y < SIDE else 0.0
    # The shadow: the body one pixel down and right, blurred over 3 x 3.
    shadow = [[sum(at(share, x - 1 + i, y - 1 + j) for i in (-1, 0, 1) for j in (-1, 0, 1)) / 9
               for x in range(SIDE)] for y in range(SIDE)]
    out = bytearray()
    for y in range(SIDE):
        for x in range(SIDE):
            a = share[y][x]
            light = max(0.0, a - at(share, x, y - 1))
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


def swf_module():
    sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools' / 'actionscript'))
    import swf
    return swf


def stock_cells(tags, swf):
    """{cell: RGBA bytes (not premultiplied)} of NEIGHBOURS, from the original's modifiers atlas."""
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


def tab_emblems(tags, swf):
    """{frame: RGBA bytes, SIDE x SIDE} of the tab emblems' sprite: each frame's bitmap (the second
    character it places, a shape filled with a bitmap), centred in a cell."""
    sprites, shapes, bitmaps = {}, {}, {}
    for kind, raw in tags:
        body = swf.payload(raw)
        if kind == 39:
            sprites[struct.unpack_from('<H', body)[0]] = swf.tags_of(body[4:])
        elif kind in (2, 22, 32, 83):
            shapes[struct.unpack_from('<H', body)[0]] = body
        elif kind in (20, 36):
            bitmaps[struct.unpack_from('<H', body)[0]] = (kind, body)
    out, frame, placed = {}, 1, {}
    for kind, raw in sprites[TAB_SPRITE]:
        if kind in (26, 70):
            depth, cid = swf.placed(raw)
            if cid is not None:
                placed[depth] = cid
        elif kind == 1:
            emblem = max(placed.values())
            # the shape's bitmap fill: the bitmap ids it names (two bytes after a fill type 0x41..0x43)
            body = shapes[emblem]
            cid = next(i for i in bitmaps if bytes([0x41]) + struct.pack('<H', i) in body
                       or bytes([0x43]) + struct.pack('<H', i) in body)
            kind_, data = bitmaps[cid]
            _, form, width, height = struct.unpack_from('<HBHH', data)
            argb = zlib.decompress(data[7:])
            cell = bytearray(SIDE * SIDE * 4)
            x0, y0 = (SIDE - width) // 2, (SIDE - height) // 2
            for y in range(height):
                for x in range(width):
                    a, r, g, b = argb[(y * width + x) * 4:(y * width + x) * 4 + 4]
                    if kind_ == 36 and a:
                        r, g, b = (min(255, c * 255 // a) for c in (r, g, b))
                    tx, ty = x0 + x, y0 + y
                    if 0 <= tx < SIDE and 0 <= ty < SIDE:
                        cell[(ty * SIDE + tx) * 4:(ty * SIDE + tx) * 4 + 4] = bytes([r, g, b, a])
            out[frame] = bytes(cell)
            frame += 1
    return out


# A 3 x 5 pixel font for the preview's names.
FONT = {c: rows for c, rows in zip('abcdefghijklmnopqrstuvwxyz0123456789 ', [
    '010101111101101', '110101110101110', '011100100100011', '110101101101110', '111100110100111',
    '111100110100100', '011100101101011', '101101111101101', '111010010010111', '001001001101010',
    '101101110101101', '100100100100111', '101111111101101', '110101101101101', '010101101101010',
    '110101110100100', '010101101111011', '110101110101101', '011100010001110', '111010010010010',
    '101101101101111', '101101101101010', '101101111111101', '101101010101101', '101101010010010',
    '111001010100111', '111101101101111', '010110010010111', '110001010100111', '110001010001110',
    '101101111001001', '111100110001110', '011100110101010', '111001010010010', '010101010101010',
    '010101011001110', '000000000000000'])}


def preview(columns, swf):
    """A sheet of `columns` ([(name, [RGBA cells])]): each column's cells side by side at their size, a
    row of them eight times it, and its name under it."""
    cells = [cell for _, group in columns for cell in group]
    gap, text = 16, 7 * 4
    width = len(cells) * SIDE * SCALE + gap * (len(columns) - 1)
    height = SIDE + 8 + SIDE * SCALE + 8 + text
    sheet = bytearray(bytes(GROUND) * (width * height))

    def put(x, y, rgba):
        i = (y * width + x) * 3
        a = rgba[3] / 255
        sheet[i:i + 3] = bytes(round(c * a + g * (1 - a)) for c, g in zip(rgba[:3], sheet[i:i + 3]))

    left = 0
    for name, group in columns:
        for n, cell in enumerate(group):
            x0 = left + n * SIDE * SCALE
            for y in range(SIDE):
                for x in range(SIDE):
                    rgba = cell[(y * SIDE + x) * 4:(y * SIDE + x) * 4 + 4]
                    put(x0 + (SIDE * SCALE - SIDE) // 2 + x, y, rgba)
                    for j in range(SCALE):
                        for i in range(SCALE):
                            put(x0 + x * SCALE + i, SIDE + 8 + y * SCALE + j, rgba)
        # the name, white, 4 px a font pixel
        tx, ty = left + 8, SIDE + 8 + SIDE * SCALE + 8
        for char in name:
            for k, bit in enumerate(FONT.get(char, FONT[' '])):
                if bit == '1':
                    for j in range(4):
                        for i in range(4):
                            put(tx + (k % 3) * 4 + i, ty + (k // 3) * 4 + j, (230, 230, 230, 255))
            tx += 16
        left += len(group) * SIDE * SCALE + gap
    rgba = b''.join(bytes(sheet[i:i + 3]) + b'\xff' for i in range(0, len(sheet), 3))
    return png(width, height, rgba)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('cells', type=Path)
    parser.add_argument('--preview', type=Path)
    parser.add_argument('--original', type=Path)
    args = parser.parse_args()
    drawn = {}
    for name, _, emblem in TREES:
        drawn[name] = icon(emblem)
        (args.cells / f'skill_points_{name}.png').write_bytes(png(SIDE, SIDE, drawn[name]))
    if args.preview:
        if not args.original:
            parser.error('--preview needs --original')
        swf = swf_module()
        tags = swf.split(swf.uncompressed(args.original.read_bytes()))[1]
        tabs, stock = tab_emblems(tags, swf), stock_cells(tags, swf)
        columns = [(name, [tabs[frame], drawn[name]]) for name, frame, _ in TREES]
        columns.append(('stock', [stock[cell] for cell in NEIGHBOURS]))
        args.preview.write_bytes(preview(columns, swf))


if __name__ == '__main__':
    main()
