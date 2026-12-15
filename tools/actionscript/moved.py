"""Symbols moved in from another movie (symbols.tsv of a tree): a window of 0.21d's lobby, whole.

A row `<class> <from> [edits]` of srp-026g/flash/<movie>/symbols.tsv: the symbol <from> of the donor
movie (movie.json `symbols_from`, another tree whose original it is: srp-026g/flash/021d/lobby_menu)
is copied into the movie with everything it draws (its sprites, shapes, morph shapes, bitmaps, text
fields, fonts, scale-9 grids), under new character ids, and <class> is bound to it in place of the
symbol the movie bound it to. <from> is the donor's class name of the symbol, or `#<id>` (a sprite
the donor exports under no name: the frames inside its windows). `-` as <from>: wherever a moved
symbol places the donor's <class>, it places this movie's <class> instead (that part stays ours);
`=`: the donor's own art, bound to no class (a picture no code drives: the top bar's coin).

Every symbol a moved one draws that the donor binds to a class goes with it: under that class when
this movie binds no symbol to it (the tree must have the class: src/ takes it from the donor's tree),
under the row's class when a row moves it, as this movie's when a `-` row keeps it; a class both
movies bind with no row is refused (say which). The edits of a row change the moved symbol's own
timeline: `<name>-` places nothing where the donor places the instance <name> (parts srp removed:
gold, premium), `<old>><new>` names the instance <old> <new> (a child our class calls otherwise);
`<name>/<edit>` edits the timeline of the instance <name> (its own copy).

Text keeps the donor's look (size, colour, filters) with this movie's font of the same name and
style, the copy with most glyphs (0.21d's lack the letters of five of our languages), or the
donor's own fonts (movie.json `symbol_fonts`: `donor`; the fonts' comparison).
"""
from dataclasses import dataclass
from pathlib import Path
import struct

import swf

SPRITE, PLACE2, PLACE3, EDIT_TEXT = 39, 26, 70, 37
SHAPES = {2: 1, 22: 2, 32: 3, 83: 4}
MORPHS = {46: 1, 84: 2}
FONT3, FONT2 = 75, 48
# tags that belong to a character (their first u16 is its id), copied with it
ATTACHED = {78, 73, 88, 74}
BINARY_DATA = 87


@dataclass(frozen=True)
class Move:
    cls: str
    source: str            # the donor's class name, '#<id>', or '-' (keep ours)
    drops: tuple           # instance names placed nowhere
    renames: tuple         # (old, new) instance names


def rows(movie_dir):
    """[Move] of the tree's symbols.tsv (`class <TAB> from <TAB> edits`, `#` comments)."""
    path = Path(movie_dir) / 'symbols.tsv'
    if not path.is_file():
        return []
    out, seen = [], set()
    for n, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        if not line.strip() or line.lstrip().startswith('#'):
            continue
        cells = line.rstrip().split('\t')
        # a trailing `# why` cell is a comment
        cells = [c for i, c in enumerate(cells) if i < 2 or not c.lstrip().startswith('#')]
        if len(cells) < 2 or len(cells) > 3 or not cells[0] or not cells[1]:
            raise ValueError(f'{path}:{n}: class, from and the edits (optional), tab-separated')
        drops, renames = [], []
        for edit in (cells[2].split() if len(cells) == 3 else []):
            if edit.endswith('-') and '>' not in edit:
                drops.append(edit[:-1])
            elif edit.count('>') == 1 and all(edit.split('>')):
                renames.append(tuple(edit.split('>')))
            else:
                raise ValueError(f'{path}:{n}: an edit is <name>- or <old>><new>, not {edit}')
        if cells[0] in seen:
            raise ValueError(f'{path}:{n}: {cells[0]} has a row already')
        seen.add(cells[0])
        out.append(Move(cells[0], cells[1], tuple(drops), tuple(renames)))
    return out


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


def _edits(drops, renames):
    """A timeline's edits from a row's: its own, and those of its instances (`<name>/<edit>`)."""
    out = {'drops': set(), 'renames': {}, 'inner': {}, 'done': set()}
    for name in drops:
        head, _, rest = name.partition('/')
        if rest:
            sub = out['inner'].setdefault(head, {'drops': set(), 'renames': {}, 'inner': {}, 'done': set()})
            nested = _edits((rest,), ())
            _merge(sub, nested)
        else:
            out['drops'].add(name)
    for old, new in renames:
        head, _, rest = old.partition('/')
        if rest:
            sub = out['inner'].setdefault(head, {'drops': set(), 'renames': {}, 'inner': {}, 'done': set()})
            _merge(sub, _edits((), ((rest, new),)))
        else:
            out['renames'][old] = new
    return out


def _merge(into, more):
    into['drops'] |= more['drops']
    into['renames'].update(more['renames'])
    for head, sub in more['inner'].items():
        _merge(into['inner'].setdefault(head, {'drops': set(), 'renames': {}, 'inner': {}, 'done': set()}), sub)


class Donor:
    def __init__(self, tags):
        self.defs, self.attached = {}, {}
        for kind, raw in tags:
            if kind in swf.DEFINES:
                cid, = struct.unpack_from('<H', swf.payload(raw))
                self.defs[cid] = (kind, raw)
            elif kind in ATTACHED:
                cid, = struct.unpack_from('<H', swf.payload(raw))
                self.attached.setdefault(cid, []).append((kind, raw))
        self.classes = dict(swf.symbol_classes(tags))
        self.by_class = {name: cid for cid, name in self.classes.items()}

    def find(self, source):
        if source.startswith('#'):
            cid = int(source[1:])
            if self.defs.get(cid, (None,))[0] not in {SPRITE} | swf.BITMAPS:
                raise ValueError(f'symbols.tsv: the donor has no sprite or bitmap {cid}')
            return cid
        if source not in self.by_class:
            raise ValueError(f'symbols.tsv: the donor binds no symbol to {source}')
        return self.by_class[source]


def _fonts(tags):
    """{(name, bold, italic): [(glyph count, id)]} of DefineFont2/3 tags."""
    out = {}
    for kind, raw in tags:
        if kind in (FONT2, FONT3):
            body = swf.payload(raw)
            cid, flags, _, length = struct.unpack_from('<HBBB', body)
            name = body[5:5 + length].rstrip(b'\0').decode('latin-1')
            glyphs, = struct.unpack_from('<H', body, 5 + length)
            out.setdefault((name, bool(flags & 1), bool(flags & 2)), []).append((glyphs, cid))
    return out


def moved(tags, moves, donor_tags, fonts='ours'):
    """`tags` (a movie's) with the symbols of `moves` copied in from `donor_tags` and their classes bound
    to them; returns (tags, number of tags copied)."""
    if not moves:
        return tags, 0
    if donor_tags is None:
        raise ValueError('symbols.tsv: no donor movie (movie.json symbols_from)')
    donor = Donor(donor_tags)
    ours_bound = {name: cid for cid, name in swf.symbol_classes(tags)}
    kept = {m.cls for m in moves if m.source == '-'}
    unbound = {m.cls for m in moves if m.source == '='}
    for name in kept:
        if name not in ours_bound:
            raise ValueError(f'symbols.tsv: {name} is kept as ours, but the movie binds no symbol to it')
    roots = {donor.find(m.source): m for m in moves if m.source not in ('-', '=')}
    ours_fonts = _fonts(tags)
    ours_ids = swf.character_ids(tags)
    next_id = [max(swf.character_ids(tags), default=0) + 1]
    new_ids, copied, bindings = {}, [], []

    def fresh():
        cid = next_id[0]
        next_id[0] += 1
        if cid > 0xFFFF:
            raise ValueError('symbols.tsv: no character ids left')
        return cid

    def our_font(body):
        _, flags, _, length = struct.unpack_from('<HBBB', body)
        key = (body[5:5 + length].rstrip(b'\0').decode('latin-1'), bool(flags & 1), bool(flags & 2))
        return max(ours_fonts[key])[1] if fonts == 'ours' and key in ours_fonts else None

    def copy(cid, nested=None):
        """Our id of the donor's character `cid`: copied (with what it draws) on first use; with
        `nested` edits (a row's `<name>/<edit>`), a copy of its own with them."""
        if cid in new_ids and nested is None:
            return new_ids[cid]
        if cid not in donor.defs:
            # a fill of a bitmap the donor defines nowhere (Scaleform's export leaves them): one this
            # movie defines nowhere either
            return cid if cid not in ours_ids else 0xFFFF
        kind, raw = donor.defs[cid]
        name = donor.classes.get(cid)
        row = roots.get(cid)
        if row is None and name is not None:
            if name in kept:
                new_ids[cid] = ours_bound[name]
                return new_ids[cid]
            if name in ours_bound and name not in unbound:
                raise ValueError(f"symbols.tsv: a moved symbol draws the donor's {name}, which this movie binds "
                                 f"too: add a row `{name}<TAB>{name}` (0.21's) or `{name}<TAB>-` (ours)")
        body = bytearray(swf.payload(raw))
        if kind in (FONT2, FONT3):
            ours = our_font(bytes(body))
            if ours is not None:
                new_ids[cid] = ours
                return ours
        ours_id = fresh()
        if nested is None:
            new_ids[cid] = ours_id
        struct.pack_into('<H', body, 0, ours_id)
        if kind == SPRITE:
            edits = _edits(row.drops, row.renames) if row else nested
            inner = []
            for sub_kind, sub in swf.tags_of(bytes(body[4:])):
                if sub_kind in (PLACE2, PLACE3):
                    sub = placed_here(sub_kind, sub, edits)
                    if sub is None:
                        continue
                inner.append(sub)
            body = body[:4] + b''.join(inner)
            if edits:
                missing = (edits['drops'] | set(edits['renames']) | set(edits['inner'])) - edits['done']
                if missing:
                    where = row.cls if row else 'a moved symbol'
                    raise ValueError(f"symbols.tsv: {where}: the donor's symbol places no {', '.join(sorted(missing))}")
        elif kind in SHAPES:
            for at in _shape_bitmaps(bytes(body), SHAPES[kind]):
                struct.pack_into('<H', body, at, copy(struct.unpack_from('<H', body, at)[0]))
        elif kind in MORPHS:
            for at in _morph_bitmaps(bytes(body), MORPHS[kind]):
                struct.pack_into('<H', body, at, copy(struct.unpack_from('<H', body, at)[0]))
        elif kind == EDIT_TEXT:
            at = _edit_text_font(bytes(body))
            if at is not None:
                struct.pack_into('<H', body, at, copy(struct.unpack_from('<H', body, at)[0]))
        elif kind not in swf.BITMAPS and kind not in (FONT2, FONT3):
            raise ValueError(f'symbols.tsv: a moved symbol draws a tag of kind {kind} (character {cid}), '
                             'which the move does not know')
        if row is not None and kind != SPRITE and kind not in swf.BITMAPS:
            raise ValueError(f'symbols.tsv: {row.cls}: {row.source} is no sprite or bitmap')
        copied.append((kind, swf.tag(kind, bytes(body))))
        for att_kind, att in donor.attached.get(cid, ()):
            att_body = bytearray(swf.payload(att))
            struct.pack_into('<H', att_body, 0, ours_id)
            copied.append((att_kind, swf.tag(att_kind, bytes(att_body))))
        if row is not None:
            bindings.append((ours_id, row.cls))
        elif name is not None and name not in unbound and nested is None:
            bindings.append((ours_id, name))
        return ours_id

    def placed_here(kind, raw, edits):
        body = bytearray(swf.payload(raw))
        cid_at, cls_span, name_span = _place(kind, bytes(body))
        name = bytes(body[name_span[0]:name_span[1]]).decode('utf-8') if name_span else None
        if edits and name in edits['drops']:
            edits['done'].add(name)
            return None
        if cls_span and cid_at is None:
            cls = bytes(body[cls_span[0]:cls_span[1]]).decode('latin-1')
            if cls not in donor.by_class:
                raise ValueError(f'symbols.tsv: a moved symbol places the class {cls}, which the donor binds to nothing')
            # placed by its class: placed by its id here
            body = body[:cls_span[0]] + struct.pack('<H', donor.by_class[cls]) + body[cls_span[1] + 1:]
            body[0] |= 0x02
            body[1] &= 0xF7
            cid_at, cls_span, name_span = _place(kind, bytes(body))
        if cid_at is not None:
            inner = edits['inner'].get(name) if edits and name else None
            if inner is not None:
                edits['done'].add(name)
            struct.pack_into('<H', body, cid_at, copy(struct.unpack_from('<H', body, cid_at)[0], inner))
        if edits and name in edits['renames']:
            edits['done'].add(name)
            body = body[:name_span[0]] + edits['renames'][name].encode('utf-8') + body[name_span[1]:]
        return swf.tag(kind, bytes(body))

    for cid in roots:
        copy(cid)
    rebound = {name for _, name in bindings}
    clash = sorted(name for name in rebound if name in ours_bound and name not in {m.cls for m in moves})
    if clash:
        raise ValueError(f'symbols.tsv: moved symbols bind {", ".join(clash)}, which the movie binds: give them rows')
    # ExportAssets: a rebound name the movie exports exports the new symbol, from a tag after it (a
    # name is exported once, after its definition)
    exported = {name.encode('utf-8'): cid for cid, name in bindings}
    moved_exports = []
    out = []
    for i, (kind, raw) in enumerate(tags):
        if kind == swf.SYMBOL_CLASS:
            left = [(cid, name) for cid, name in swf.symbol_classes([(kind, raw)]) if name not in rebound]
            out.append((kind, swf.symbol_class(left)))
            continue
        if kind == 56:
            body = swf.payload(raw)
            count, = struct.unpack_from('<H', body)
            pos, entries = 2, []
            for _ in range(count):
                cid, = struct.unpack_from('<H', body, pos)
                end = body.index(b'\0', pos + 2)
                name = body[pos + 2:end]
                if name in exported:
                    moved_exports.append((exported[name], name))
                else:
                    entries.append((cid, name))
                pos = end + 1
            raw = swf.tag(56, struct.pack('<H', len(entries))
                          + b''.join(struct.pack('<H', c) + n + b'\0' for c, n in entries))
        out.append((kind, raw))
    at = next(i for i, (kind, _) in enumerate(out) if kind in (swf.DO_ABC, swf.DO_ABC_OLD))
    out[at:at] = copied + ([(56, swf.tag(56, struct.pack('<H', len(moved_exports))
                                        + b''.join(struct.pack('<H', c) + n + b'\0' for c, n in moved_exports)))]
                           if moved_exports else [])
    last = max(i for i, (kind, _) in enumerate(out) if kind == swf.SYMBOL_CLASS)
    out.insert(last + 1, (swf.SYMBOL_CLASS, swf.symbol_class(bindings)))
    return out, len(copied)
