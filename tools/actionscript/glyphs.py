"""Embedded fonts (DefineFont3 and its DefineFontAlignZones): read, and given glyphs another copy of the
same font has (glyphs.tsv beside a movie tree's src/)."""
from dataclasses import dataclass, replace
import struct

import swf

DEFINE_FONT3, DEFINE_FONT_ALIGN_ZONES = 75, 73
HAS_LAYOUT, WIDE_OFFSETS, WIDE_CODES, ITALIC, BOLD = 0x80, 0x08, 0x04, 0x02, 0x01


class _Reader:
    """SWF bit fields read, most significant bit first."""
    def __init__(self, data, at):
        self.data, self.bit = data, 8 * at

    def read(self, n):
        value = 0
        for _ in range(n):
            value = value << 1 | (self.data[self.bit >> 3] >> (7 - (self.bit & 7))) & 1
            self.bit += 1
        return value

    def byte(self):
        """The next whole byte's place."""
        return (self.bit + 7) // 8


def _rect_size(data, at):
    """Bytes of the RECT at `at`."""
    bits = data[at] >> 3
    return (5 + 4 * bits + 7) // 8


@dataclass(frozen=True)
class Glyph:
    code: int
    shape: bytes        # its SHAPE (fill and line bits, records, end)
    advance: int
    bounds: bytes       # its RECT
    zones: bytes        # its ZONERECORD of DefineFontAlignZones, or b'' when the font has none


@dataclass(frozen=True)
class Font:
    """A DefineFont3 with layout (every embedded font of the game's movies), and its zones."""
    cid: int
    flags: int
    language: int
    name: bytes
    ascent: int
    descent: int
    leading: int
    glyphs: tuple       # Glyph, by code
    kerning: bytes      # the kerning records as they are (by code: unchanged by new glyphs)
    kerning_count: int
    zones_hint: int | None   # DefineFontAlignZones' CSMTableHint byte, None without that tag

    @property
    def title(self):
        return self.name.rstrip(b'\0').decode('utf-8', 'replace')

    @property
    def style(self):
        return {0: 'regular', BOLD: 'bold', ITALIC: 'italic', BOLD | ITALIC: 'bold italic'}[self.flags & 3]

    def codes(self):
        return {g.code for g in self.glyphs}


def read_font(body, zones=None):
    """The Font of a DefineFont3's body (and its DefineFontAlignZones' body)."""
    cid, flags, language, length = struct.unpack_from('<HBBB', body)
    if not flags & HAS_LAYOUT or not flags & WIDE_CODES:
        raise ValueError(f'font {cid}: not a DefineFont3 with layout')
    name = body[5:5 + length]
    at = 5 + length
    count, = struct.unpack_from('<H', body, at)
    at += 2
    table = at
    wide = 'I' if flags & WIDE_OFFSETS else 'H'
    size = 4 if flags & WIDE_OFFSETS else 2
    offsets = list(struct.unpack_from(f'<{count}{wide}', body, table))
    code_table, = struct.unpack_from(f'<{wide}', body, table + size * count)
    shapes = [body[table + start:table + end] for start, end in zip(offsets, offsets[1:] + [code_table])]
    at = table + code_table
    codes = struct.unpack_from(f'<{count}H', body, at)
    at += 2 * count
    ascent, descent, leading = struct.unpack_from('<HHh', body, at)
    at += 6
    advances = struct.unpack_from(f'<{count}h', body, at)
    at += 2 * count
    bounds = []
    for _ in range(count):
        n = _rect_size(body, at)
        bounds.append(body[at:at + n])
        at += n
    kerning_count, = struct.unpack_from('<H', body, at)
    kerning = body[at + 2:at + 2 + 6 * kerning_count]
    if at + 2 + 6 * kerning_count != len(body):
        raise ValueError(f'font {cid}: {len(body) - at - 2 - 6 * kerning_count} bytes after its kerning')
    hint, zone_records = None, [b''] * count
    if zones is not None:
        zid, hint = struct.unpack_from('<HB', zones)
        if zid != cid:
            raise ValueError(f'zones of font {zid}, not {cid}')
        zone_records, at = [], 3
        for _ in range(count):
            n = 1 + 4 * zones[at]
            zone_records.append(zones[at:at + n + 1])
            at += n + 1
        if at != len(zones):
            raise ValueError(f'font {cid}: its zones are not one a glyph')
    glyphs = tuple(Glyph(*g) for g in zip(codes, shapes, advances, bounds, zone_records))
    return Font(cid, flags, language, name, ascent, descent, leading, glyphs, kerning, kerning_count, hint)


def write_font(font):
    """(DefineFont3 body, DefineFontAlignZones body or None) of `font`, its glyphs by code."""
    glyphs = sorted(font.glyphs, key=lambda g: g.code)
    count = len(glyphs)
    shapes = b''.join(g.shape for g in glyphs)
    wide = bool(font.flags & WIDE_OFFSETS) or 2 * (count + 1) + len(shapes) > 0xFFFF
    size = 4 if wide else 2
    flags = font.flags & ~WIDE_OFFSETS | (WIDE_OFFSETS if wide else 0)
    offsets, at = [], size * (count + 1)
    for g in glyphs:
        offsets.append(at)
        at += len(g.shape)
    kind = 'I' if wide else 'H'
    body = struct.pack('<HBBB', font.cid, flags, font.language, len(font.name)) + font.name \
        + struct.pack('<H', count) + struct.pack(f'<{count + 1}{kind}', *offsets, at) + shapes \
        + struct.pack(f'<{count}H', *(g.code for g in glyphs)) \
        + struct.pack('<HHh', font.ascent, font.descent, font.leading) \
        + struct.pack(f'<{count}h', *(g.advance for g in glyphs)) + b''.join(g.bounds for g in glyphs) \
        + struct.pack('<H', font.kerning_count) + font.kerning
    zones = None
    if font.zones_hint is not None:
        if any(not g.zones for g in glyphs):
            raise ValueError(f'font {font.cid}: a glyph without its zones')
        zones = struct.pack('<HB', font.cid, font.zones_hint) + b''.join(g.zones for g in glyphs)
    return body, zones


def fonts(tags):
    """{character id: Font} of the movie's DefineFont3 tags with layout and glyphs."""
    zones = {struct.unpack_from('<H', swf.payload(raw))[0]: swf.payload(raw)
             for kind, raw in tags if kind == DEFINE_FONT_ALIGN_ZONES}
    out = {}
    for kind, raw in tags:
        if kind != DEFINE_FONT3:
            continue
        body = swf.payload(raw)
        cid, flags = struct.unpack_from('<HB', body)
        if flags & HAS_LAYOUT and struct.unpack_from('<H', body, 5 + body[4])[0]:
            out[cid] = read_font(body, zones.get(cid))
    return out


def _span(first, last):
    return set(range(first, last + 1))


# What a text of the game's movies may hold, and so every font a text field shows has (the font check,
# srp-026g/scripts/font-glyphs): the dictionaries' letters and signs (all twelve languages) and what a
# player's name holds in the alphabets of the players (Latin-1, Latin Extended-A, the Cyrillic of
# Windows-1251 with Ґ ґ), the dashes, quotes and ellipsis.
TEXT = frozenset(_span(0x20, 0x7E) | _span(0xA0, 0x17F) | _span(0x401, 0x40C) | _span(0x40E, 0x44F)
                 | _span(0x451, 0x45C) | {0x45E, 0x45F, 0x490, 0x491} | _span(0x2013, 0x2014)
                 | _span(0x2018, 0x201E) | {0x2026})

STYLES = ('regular', 'bold', 'italic', 'bold italic')


@dataclass(frozen=True)
class Row:
    """A row of glyphs.tsv: every font of the movie named `font` in `style` takes, of TEXT, each glyph it
    lacks from the same font of the movie tree `donor`'s original (the copy of that name and style with
    the most glyphs): the same font as the game's movies embed it."""
    font: str
    style: str
    donor: str


def rows(movie_dir):
    """[Row] of the tree's glyphs.tsv (`font style from`, tab-separated; `#` lines and a trailing `# why`
    are comments)."""
    path = movie_dir / 'glyphs.tsv'
    if not path.is_file():
        return []
    out = []
    for n, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        cells = [c.strip() for c in line.split('#', 1)[0].rstrip().split('\t')]
        if not any(cells):
            continue
        if len(cells) != 3 or not all(cells) or cells[1] not in STYLES:
            raise ValueError(f'{path}:{n}: a font, its style ({", ".join(STYLES)}) and the movie tree it takes glyphs from')
        out.append(Row(*cells))
    if len({(r.font, r.style) for r in out}) != len(out):
        raise ValueError(f'{path}: a font and style twice')
    return out


def _text_fonts(tags):
    """The font ids static texts (DefineText, DefineText2) name: their glyphs are indices into the font."""
    out = set()
    for kind, raw in tags:
        body = swf.payload(raw)
        if kind == swf.DEFINE_SPRITE:
            out |= _text_fonts(swf.tags_of(body[4:]))
        elif kind in (11, 33):
            at = 2 + _rect_size(body, 2)
            bits = _Reader(body, at)
            for flag in (bits.read(1), bits.read(1)):           # the MATRIX: scale, rotate
                if flag:
                    n = bits.read(5)
                    bits.read(2 * n)
            n = bits.read(5)
            bits.read(2 * n)
            at = bits.byte()
            glyph_bits, advance_bits = body[at], body[at + 1]
            at += 2
            while body[at]:
                flags = body[at]
                at += 1
                if flags & 8:
                    out.add(struct.unpack_from('<H', body, at)[0])
                    at += 2
                at += (3 if kind == 11 else 4) if flags & 4 else 0
                at += (2 if flags & 1 else 0) + (2 if flags & 2 else 0) + (2 if flags & 8 else 0)
                count = body[at]
                bits = _Reader(body, at + 1)
                bits.read(count * (glyph_bits + advance_bits))
                at = bits.byte()
    return out


def given(tags, glyph_rows, donors):
    """`tags` with each row's fonts given the glyphs of TEXT they lack, from the donor's copy of the font
    (`donors`: {movie tree: its original's tags}). A row whose font the movie lacks, a donor without the
    font or without a glyph, a donor whose copy is another font (other metrics, or another advance for a
    glyph both have), or a font a static text names (its glyphs are indices) fail the build."""
    if not glyph_rows:
        return tags
    own = fonts(tags)
    static = _text_fonts(tags)
    made = {}
    for row in glyph_rows:
        mine = [f for f in own.values() if f.title == row.font and f.style == row.style]
        if not mine:
            raise ValueError(f'glyphs.tsv: the movie has no font {row.font} ({row.style})')
        copies = [f for f in fonts(donors[row.donor]).values() if f.title == row.font and f.style == row.style]
        if not copies:
            raise ValueError(f'glyphs.tsv: {row.donor} has no font {row.font} ({row.style})')
        donor = max(copies, key=lambda f: (len(f.glyphs), -f.cid))
        theirs = {g.code: g for g in donor.glyphs}
        for font in mine:
            lacking = TEXT - font.codes()
            if not lacking:
                continue
            if font.cid in static:
                raise ValueError(f'glyphs.tsv: font {font.cid} ({row.font}, {row.style}) is named by a static text')
            if (font.ascent, font.descent, font.leading) != (donor.ascent, donor.descent, donor.leading) or \
                    any(theirs[g.code].advance != g.advance for g in font.glyphs if g.code in theirs):
                raise ValueError(f'glyphs.tsv: {row.donor}\'s {row.font} ({row.style}) is not the movie\'s font {font.cid}')
            missing = sorted(lacking - set(theirs))
            if missing:
                raise ValueError(f'glyphs.tsv: {row.donor}\'s {row.font} ({row.style}) lacks '
                                 + ', '.join(f'U+{c:04X}' for c in missing[:8]))
            if (font.zones_hint is None) != (donor.zones_hint is None):
                raise ValueError(f'glyphs.tsv: {row.donor}\'s {row.font} ({row.style}) and the movie\'s differ in alignment zones')
            made[font.cid] = write_font(replace(font, glyphs=font.glyphs + tuple(theirs[c] for c in sorted(lacking))))
    out = []
    for kind, raw in tags:
        cid = struct.unpack_from('<H', swf.payload(raw))[0] if kind in (DEFINE_FONT3, DEFINE_FONT_ALIGN_ZONES) else None
        if cid in made:
            raw = swf.tag(kind, made[cid][0] if kind == DEFINE_FONT3 else made[cid][1])
        out.append((kind, raw))
    return out
