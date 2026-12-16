"""Add the STK2 optic and bodies to weapon_modules.srpm. Record sizes and spans are from
crates/weapon-modules/src/table.rs. Existing indices, strings and spans stay valid.
"""
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'weapon-modules'))
import slot_ids
import ids

HEADER = struct.Struct('<4sH14I')
SIZES = (84, 51, 50, 3, 5, 3, 2, 29, 23, 49, 49, 1, 768, 1)
GUN, SLOT, POSE, STOCK, CARRIER, LINK, FIT, MODULE, ATTACH, ADD, POINT, REF, HAND, TEXT = range(14)
SLOTS = slot_ids.kept()
DOVETAIL = SLOTS.index('scope_dovetail')
RAIL = SLOTS.index('picatinny_scope_medium')
DEVICE = SLOTS.index('m24x15_muzzle')
GRIP = SLOTS.index('picatinny_grip')
BASE = 3  # ak_74m
SCOPE_ID = 2121
SCOPE = 'stk2_ak74_scope'
SCOPE_MODEL = 'weapons/modules_069/stk2/' + SCOPE
# Reviewed base models. The Vepr's upper mesh enters this optic's front
# glass. Premium and painted bodies use their base's fits_of link.
SHARED_BASES = {3, 14, 63, 80, 222, 303, 305, 306, 307, 308, 309, 2271, 2292}
NO_TEXT = bytes(6)
NO_SPAN = bytes(4)


def u16(data, offset=0):
    return struct.unpack_from('<H', data, offset)[0]


def matrix(at, pitch=0):
    c, s = math.cos(pitch), math.sin(pitch)
    return struct.pack('<12f', 1, 0, 0, 0, c, -s, 0, s, c, *at)


def placement(point):
    """From the mesh to the offset bone (a half turn about Y)."""
    x, y, z = point
    return matrix((-x, y, -z))


class Table:
    def __init__(self, data, fits):
        magic, version, *counts = HEADER.unpack_from(data)
        assert magic == b'SRPM' and version == 4
        self.sections = []
        offset = HEADER.size
        for size, n in zip(SIZES, counts, strict=True):
            end = offset + size*n
            self.sections.append(bytearray(data[offset:end]))
            offset = end
        assert offset == len(data)
        self.guns = {u16(row): row for row in self.rows(GUN)}
        self.base = self.guns[BASE]
        # A stale sidecar would describe different choices from the runtime table.
        modules = list(self.rows(MODULE))
        shared = [u16(modules[u16(row)]) for row in self.rows(FIT, self.base, 24)]
        items = {(name, kind): int(item) for name, item, kind, _ in ids.read_rows()}
        planned = {items[f['module'], f['kind']] for f in fits}
        assert planned == set(shared) and len(planned) == len(shared) == len(fits)
        assert {SLOTS.index(f['slot']) for f in fits} == {RAIL, DOVETAIL, DEVICE, GRIP}

    def rows(self, section, source=None, at=0):
        size = SIZES[section]
        buf = self.sections[section]
        start, n = (0, len(buf)//size) if source is None else struct.unpack_from('<HH', source, at)
        for i in range(start, start+n):
            yield bytes(buf[i*size:(i+1)*size])

    def append(self, section, data):
        size, buf = SIZES[section], self.sections[section]
        assert len(data) % size == 0
        start = len(buf)//size
        buf.extend(data)
        return struct.pack('<HH', start, len(data)//size)

    def text(self, path):
        buf = self.sections[TEXT]
        data = path.encode('ascii')
        start = len(buf)
        buf.extend(data + b'\0')
        return struct.pack('<IH', start, len(data))

    def part(self, item, model, slot, add=None):
        # A stock piece (role 4) or the rail carrier (3). Neither changes
        # the eye, hand, effect or fire point. Those belong to fitted modules.
        adds = NO_SPAN if add is None else self.append(ADD, bytes([RAIL]) + add)
        attach = bytes([slot]) + adds + 3*NO_SPAN + NO_TEXT
        row = (struct.pack('<HB', item, 4 if add is None else 3) + self.text(model)
               + 2*NO_TEXT + self.append(ATTACH, attach) + NO_SPAN)
        return self.append(MODULE, row)[:2]

    def add_scope(self, eye, record, reference):
        """Use the existing 6x profile's per-slot exclusions and this optic's own eye."""
        profile_id = record['optics'][reference]['dict']
        profile, = [r for r in self.rows(MODULE) if u16(r) == profile_id]
        attachments = list(self.rows(ATTACH, profile, 21))
        assert {SLOTS[a[0]] for a in attachments} == {'picatinny_scope_medium', 'picatinny_scope_long'}
        # The reticle and the camera share the same half-turned local frame.
        locator = struct.pack('<12f', -1, 0, 0, 0, 1, 0, 0, 0, -1, *eye)
        add = self.append(ADD, bytes([SLOTS.index('aim_2')]) + locator)
        point = self.append(POINT, bytes([0]) + locator)
        at = self.append(ATTACH, b''.join(a[:1] + add + point + a[9:] for a in attachments))
        module = (struct.pack('<HB', SCOPE_ID, 0) + self.text(SCOPE_MODEL)
                  + NO_TEXT + self.text(SCOPE_MODEL + '_aim') + at + NO_SPAN)
        index = self.append(MODULE, module)[:2]
        self.share_scope(index, record, SHARED_BASES, reference)
        # The Saiga has a medium carrier but no original 6x fit. Reuse
        # its existing sight's carrier chain only, keeping the V2 eye.
        self.share_scope(index, record, {2227}, 'aimpoint_compm4_collimator')
        self.guns = {u16(row): row for row in self.rows(GUN)}
        self.base = self.guns[BASE]

    def share_scope(self, index, record, bases, reference):
        """Copy the selected bodies' existing placement into the table and lobby plans."""
        reference_id = record['optics'][reference]['dict']
        reference_index, = [i for i, r in enumerate(self.rows(MODULE)) if u16(r) == reference_id]
        # Extend each distinct span once. Leave inherited (empty) spans
        # alone, including the premium variants with their own model.
        guns = list(self.rows(GUN))
        shared = {u16(row) for row in guns if u16(guns[u16(row, 6)]) in bases}
        assert bases <= shared
        spans = {}
        for i, row in enumerate(guns):
            if u16(row) not in shared or not u16(row, 26):
                continue
            span = row[24:28]
            if span not in spans:
                fits = list(self.rows(FIT, row, 24))
                assert struct.pack('<H', reference_index) in fits and index not in fits
                spans[span] = self.append(FIT, b''.join(fits) + index)
            start = i*SIZES[GUN] + 24
            self.sections[GUN][start:start+4] = spans[span]

        # The lobby derives item pairs from these plans. Keep the same
        # carrier chain as the reference on each individual model.
        donors = {name for section in ('items', 'paints') for item, name in record[section].values()
                  if item in shared}
        for name in donors:
            fits = record['guns'][name]['plan']['fits']
            source, = [f for f in fits if f['module'] == reference]
            assert source['slot'] in ('picatinny_scope_medium', 'picatinny_scope_long')
            fits.append(dict(source, module=SCOPE))

    def add_gun(self, item, model, parts, seats, aim):
        assert item not in self.guns
        assert (u16(self.base, 2), u16(self.base, 4), aim['bone_idx']) == (10, 0, 0)
        assert aim['rotation'][1:] == (0., 0.)
        eye = matrix(aim['position'], aim['rotation'][0])
        # Preserve -0.025 m relief on each model's own line, including the
        # pitched carbine. The unmodified AK pose supplies root and offset.
        pitched = aim['rotation'][0]
        x, y, z = aim['position']
        plane = matrix((x, y + .025*math.sin(pitched), z + .025*math.cos(pitched)), pitched)
        slots = [struct.pack('<BH', SLOTS.index(name), 0) + plane for name in ('aim', 'body_aim')]
        slots.extend(struct.pack('<BH', slot, 1) + placement(seats[key])
                     for slot, key in [(DOVETAIL, 'mount'), (DEVICE, 'tip'), (GRIP, 'grip')])

        # Empty optics keep only the sights. Only a rail optic adds the carrier.
        stock = b''.join(bytes([slot]) + self.part(item, parts[key], slot)
                         for slot, key in [(DOVETAIL, 'sights'), (DEVICE, 'tip')])
        # Placement.child applies the half turn to this local translation.
        # Keep the delta in mesh space here so it is turned exactly once.
        relative = tuple(b-a for a, b in zip(seats['mount'], seats['rail'], strict=True))
        carrier = self.part(item, parts['rail'], DOVETAIL,
                            struct.pack('<12f', -1, 0, 0, 0, 1, 0, 0, 0, -1, *relative))
        link = self.append(LINK, carrier + bytes([DOVETAIL]))
        # All sixteen configurations share the AK-74M's span.
        row = (struct.pack('<H', item) + self.base[2:6] + struct.pack('<H', len(self.guns))
               + self.append(SLOT, b''.join(slots)) + self.base[12:16] + self.append(STOCK, stock)
               + self.append(CARRIER, bytes([RAIL]) + link) + self.base[24:28]
               + self.text(model + '_bare') + struct.pack('<H', 0) + eye)
        self.append(GUN, row)
        self.guns[item] = row

    def encode(self):
        counts = [len(buf)//size for buf, size in zip(self.sections, SIZES, strict=True)]
        return HEADER.pack(b'SRPM', 4, *counts) + b''.join(self.sections)
