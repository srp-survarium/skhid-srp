"""Offsets of character references in the lobby library. From tools/actionscript/moved.py
at 24878796. No symbol substitutions or timeline edits in this reader.
"""
import struct


SPRITE, PLACE2, PLACE3, EDIT_TEXT = 39, 26, 70, 37
SHAPES = {2: 1, 22: 2, 32: 3, 83: 4}
MORPHS = {46: 1, 84: 2}
FONT3, FONT2 = 75, 48
# tags that belong to a character (their first u16 is its id), copied with it
ATTACHED = {78, 73, 88, 74}


class _Bits:
    def __init__(self, data, pos):
        self.data, self.bit = data, pos * 8

    def u(self, n):
        v = 0
        for _ in range(n):
            v = (v << 1) | ((self.data[self.bit >> 3] >> (7 - (self.bit & 7))) & 1)
            self.bit += 1
        return v

    def align(self):
        self.bit = (self.bit + 7) & ~7

    @property
    def pos(self):
        return self.bit >> 3


def _rect_end(data, pos):
    n = data[pos] >> 3
    return pos + (5 + 4 * n + 7) // 8


def _matrix_end(data, pos):
    r = _Bits(data, pos)
    if r.u(1):
        n = r.u(5); r.u(2 * n)
    if r.u(1):
        n = r.u(5); r.u(2 * n)
    n = r.u(5); r.u(2 * n)
    r.align()
    return r.pos


def _cxform_end(data, pos, alpha):
    r = _Bits(data, pos)
    has_add, has_mult, n = r.u(1), r.u(1), r.u(4)
    r.u(n * (4 if alpha else 3) * (has_add + has_mult))
    r.align()
    return r.pos


def _gradient_end(data, pos, colour, focal):
    count = data[pos] & 0x0F
    pos += 1 + count * (1 + colour)
    return pos + (2 if focal else 0)


def _fill_styles(data, pos, version, bitmaps, morph=False):
    """The end of a FILLSTYLEARRAY (or MORPHFILLSTYLEARRAY); the offsets of its bitmap ids into `bitmaps`."""
    count = data[pos]; pos += 1
    if count == 0xFF and (version >= 2 or morph):
        count, = struct.unpack_from('<H', data, pos); pos += 2
    colour = 4 if (version >= 3 or morph) else 3
    for _ in range(count):
        kind = data[pos]; pos += 1
        if kind == 0x00:
            pos += colour * (2 if morph else 1)
        elif kind in (0x10, 0x12, 0x13):
            pos = _matrix_end(data, pos)
            if morph:
                pos = _matrix_end(data, pos)
                count2 = data[pos] & 0x0F
                pos += 1 + count2 * 10
                if kind == 0x13:
                    pos += 4
            else:
                pos = _gradient_end(data, pos, colour, kind == 0x13)
        elif 0x40 <= kind <= 0x43:
            bitmaps.append(pos); pos += 2
            pos = _matrix_end(data, pos)
            if morph:
                pos = _matrix_end(data, pos)
        else:
            raise ValueError(f'Unknown fill style {kind:#x}')
    return pos


def _line_fill(data, pos, version, bitmaps, morph):
    """One FILLSTYLE of a LINESTYLE2 at `pos`: its end (bitmap offsets into `bitmaps`)."""
    one = bytes([1]) + data[pos:]
    inner = []
    end = _fill_styles(one, 0, 3 if morph else version, inner, morph)
    bitmaps.extend(pos + at - 1 for at in inner)
    return pos + end - 1


def _lines(data, pos, version, bitmaps, morph=False):
    count = data[pos]; pos += 1
    if count == 0xFF:
        count, = struct.unpack_from('<H', data, pos); pos += 2
    two = (version >= 4 and not morph) or (morph and version == 2)
    for _ in range(count):
        if two:
            pos += 4 if morph else 2
            flags = data[pos]; pos += 2
            if (flags >> 4) & 3 == 2:
                pos += 2
            if flags & 0x08:
                pos = _line_fill(data, pos, version, bitmaps, morph)
            else:
                pos += 8 if morph else 4
        elif morph:
            pos += 4 + 8
        else:
            pos += 2 + (4 if version >= 3 else 3)
    return pos


def _shape_bitmaps(body, version):
    """Offsets (in `body`, a DefineShape's payload) of every bitmap id its fill styles name."""
    out = []
    pos = _rect_end(body, 2)
    if version == 4:
        pos = _rect_end(body, pos) + 1
    pos = _fill_styles(body, pos, version, out)
    pos = _lines(body, pos, version, out)
    r = _Bits(body, pos)
    fill_bits, line_bits = r.u(4), r.u(4)
    while True:
        if r.u(1):                                         # edge
            straight, n = r.u(1), r.u(4) + 2
            if straight:
                r.u(n * 2) if r.u(1) else r.u(1 + n)
            else:
                r.u(4 * n)
            continue
        flags = r.u(5)
        if not flags:
            break
        if flags & 1:
            n = r.u(5); r.u(2 * n)
        if flags & 2:
            r.u(fill_bits)
        if flags & 4:
            r.u(fill_bits)
        if flags & 8:
            r.u(line_bits)
        if flags & 16:
            if version < 2:
                raise ValueError('New styles in a DefineShape')
            r.align()
            at = _fill_styles(body, r.pos, version, out)
            at = _lines(body, at, version, out)
            r = _Bits(body, at)
            fill_bits, line_bits = r.u(4), r.u(4)
    r.align()
    if r.pos != len(body):
        raise ValueError(f'A shape of {len(body)} bytes read as {r.pos}')
    return out


def _morph_bitmaps(body, version):
    out = []
    pos = _rect_end(body, 2)
    pos = _rect_end(body, pos)
    if version == 2:
        pos = _rect_end(body, pos)
        pos = _rect_end(body, pos) + 1
    pos += 4                                               # offset to the end edges
    _fill_styles(body, pos, version, out, morph=True)
    return out


def _edit_text_font(body):
    """The offset of a DefineEditText's font id, or None."""
    at = _rect_end(body, 2)
    flags = body[at]
    return at + 2 if flags & 0x01 else None


def _place(kind, body):
    """(character id offset or None, class name span or None, name span or None) of a PlaceObject2/3 body."""
    flags = body[0]
    more = body[1] if kind == PLACE3 else 0
    pos = 3 if kind == PLACE2 else 4
    cls = None
    if kind == PLACE3 and (more & 0x08 or (more & 0x10 and not flags & 0x02)):
        end = body.index(b'\0', pos)
        cls = (pos, end); pos = end + 1
    cid = None
    if flags & 0x02:
        cid = pos; pos += 2
    if flags & 0x04:
        pos = _matrix_end(body, pos)
    if flags & 0x08:
        pos = _cxform_end(body, pos, alpha=True)
    if flags & 0x10:
        pos += 2
    name = None
    if flags & 0x20:
        end = body.index(b'\0', pos)
        name = (pos, end)
    return cid, cls, name
