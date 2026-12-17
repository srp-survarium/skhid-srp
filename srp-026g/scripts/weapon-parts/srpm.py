"""The modules table (gameplay/weapon_modules.srpm) as sections of records, to read and extend in
place: the layout of srp-026g/crates/weapon-modules/src/table.rs (its header comment), whose
Table::parse checks what this writes (scripts/weapon-parts/check-table)."""
import struct

HEADER = struct.Struct('<4sH14I')
SIZES = (84, 51, 50, 3, 5, 3, 2, 29, 23, 49, 49, 1, 768, 1)
GUN, SLOT, POSE, STOCK, CARRIER, LINK, FIT, MODULE, ATTACH, ADD, POINT, REF, HAND, TEXT = range(14)
# a gun record: its spans' offsets, its bare body's text
G_SLOTS, G_POSES, G_STOCK, G_CARRIERS, G_FITS, G_BARE = 8, 12, 16, 20, 24, 28
# a module record: dict u16, role u8, texts model, alt, aimed (6 bytes each), spans attaches, hand
M_TEXTS, M_ATTACHES, M_HAND = (3, 9, 15), 21, 25
# an attach record: slot u8, spans adds, points, alters, closes, text effect
ROLE_STOCK, ROLE_LOOK = 4, 6
NO_TEXT = bytes(6)


def u16(data, at=0):
    return struct.unpack_from('<H', data, at)[0]


def span(data, at):
    return struct.unpack_from('<HH', data, at)


class Table:
    def __init__(self, data):
        magic, self.version, *counts = HEADER.unpack_from(data)
        assert magic == b'SRPM' and self.version in (4, 5), (magic, self.version)
        self.sections = []
        at = HEADER.size
        for size, n in zip(SIZES, counts, strict=True):
            self.sections.append(bytearray(data[at:at + size * n]))
            at += size * n
        assert at == len(data)

    def bytes(self, version=5):
        counts = [len(s) // size for s, size in zip(self.sections, SIZES)]
        return HEADER.pack(b'SRPM', version, *counts) + b''.join(self.sections)

    def count(self, section):
        return len(self.sections[section]) // SIZES[section]

    def row(self, section, index):
        size = SIZES[section]
        return bytes(self.sections[section][index * size:(index + 1) * size])

    def rows(self, section, start=0, count=None):
        count = self.count(section) - start if count is None else count
        return [self.row(section, i) for i in range(start, start + count)]

    def set_row(self, section, index, data):
        size = SIZES[section]
        assert len(data) == size
        self.sections[section][index * size:(index + 1) * size] = data

    def append(self, section, data):
        """Records appended; their span."""
        size = SIZES[section]
        assert len(data) % size == 0
        start = self.count(section)
        self.sections[section].extend(data)
        return struct.pack('<HH', start, len(data) // size)

    def text(self, at):
        start, length = struct.unpack_from('<IH', at)
        if length == 0:
            return None
        return bytes(self.sections[TEXT][start:start + length]).decode('ascii')

    def put_text(self, text):
        if text is None:
            return NO_TEXT
        data = text.encode('ascii')
        start = len(self.sections[TEXT])
        self.sections[TEXT].extend(data + b'\0')
        return struct.pack('<IH', start, len(data))

    def guns(self):
        return {u16(row): i for i, row in enumerate(self.rows(GUN))}

    def spanned(self, section, record, at):
        start, count = span(record, at)
        return self.rows(section, start, count)

    def copy_module(self, other, index, memo):
        """Module `index` of the table `other` copied into this one, with its attaches and hand (once:
        `memo` maps other's rows to ours); its index here."""
        if index in memo:
            return memo[index]
        row = other.row(MODULE, index)
        out = bytearray(row[:3])
        for at in M_TEXTS:
            out += self.put_text(other.text(row[at:at + 6]))
        attaches = b''
        for attach in other.spanned(ATTACH, row, M_ATTACHES):
            new = bytearray(attach[:1])
            for section, at in ((ADD, 1), (POINT, 5), (REF, 9), (REF, 13)):
                new += self.append(section, b''.join(other.spanned(section, attach, at)))
            new += self.put_text(other.text(attach[17:23]))
            attaches += bytes(new)
        out += self.append(ATTACH, attaches)
        out += self.append(HAND, b''.join(other.spanned(HAND, row, M_HAND)))
        memo[index] = self.count(MODULE)
        self.append(MODULE, bytes(out))
        return memo[index]
