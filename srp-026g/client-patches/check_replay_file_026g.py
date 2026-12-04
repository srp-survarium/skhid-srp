#!/usr/bin/env python3
"""Execute the replay reader and native Windows open, with OS effects stubbed.

The path-normalization service is stubbed; the actual reader options, native
file-open assertion guard, result branch and generated Rust entries execute.
Then the reader's version chunk: the revisions srp says recorded the replay,
read by the generated entry at replay.version_read, against the build's own.
"""
import struct
import sys
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
from unicorn.x86_const import *
import patch_026g as patch
STACK, STATE, STOP = 0x40008000, 0x41000000, 0x71000000


class Machine:
    def __init__(self, data):
        self.uc = uc = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in patch.Headers(data).sections(data):
            size = max(vsize, rsize)
            if not size:
                continue
            address = patch.IMAGE_BASE + rva
            uc.mem_map(address, (size + 4095) & ~4095)
            uc.mem_write(address, bytes(data[raw:raw + rsize]))
        for at in (STACK & ~65535, STATE, STOP):
            uc.mem_map(at, 65536)
        uc.reg_write(UC_X86_REG_ESP, STACK)
        uc.reg_write(UC_X86_REG_EBX, 0)

    def word(self, at, value):
        self.uc.mem_write(at, struct.pack('<I', value))

    def read(self, at):
        return struct.unpack('<I', self.uc.mem_read(at, 4))[0]

    def returned(self, value, pop=0):
        uc = self.uc
        sp = uc.reg_read(UC_X86_REG_ESP)
        uc.reg_write(UC_X86_REG_EAX, value)
        uc.reg_write(UC_X86_REG_EDX, 0)
        uc.reg_write(UC_X86_REG_EIP, self.read(sp))
        uc.reg_write(UC_X86_REG_ESP, sp + 4 + pop)


def run(data, path, *, opened=False, normalized=True):
    m = Machine(data)
    uc = m.uc
    wrapper, fs, table, name = STATE, STATE + 0x100, STATE + 0x200, STATE + 0x1000
    for at, value in [(wrapper, fs), (fs, table), (fs + 4, 0xffffffff),
                      (table + 4, 0x40000), (0x870048, STOP + 0x100),
                      (0xaeff30, STOP + 0x200), (0x87020c, STOP + 0x300)]:
        m.word(at, value)
    uc.mem_write(name, path + b'\0')
    uc.reg_write(UC_X86_REG_ESI, name)
    uc.reg_write(UC_X86_REG_EDI, wrapper)
    uc.reg_write(UC_X86_REG_EBX, 0)
    uc.reg_write(UC_X86_REG_XMM3, 0x123456789abcdef)
    events = []

    def cstr(at):
        result = bytearray()
        while byte := bytes(uc.mem_read(at + len(result), 1))[0]:
            result.append(byte)
        return bytes(result)

    def visit(uc, address, _size, _context):
        sp = uc.reg_read(UC_X86_REG_ESP)
        if address == 0x40f10:
            # Engine path normalization, source native path -> destination.
            events.append(('normalize', m.read(sp + 8)))
            source = cstr(m.read(m.read(sp + 4)))
            dest = uc.reg_read(UC_X86_REG_ESI)
            uc.mem_write(m.read(dest), source + b'\0')
            m.word(dest + 4, m.read(dest) + len(source))
            m.returned(int(normalized))
        elif address == 0x40590:
            # Special cached device-name comparison: ordinary replay file.
            m.returned(0)
        elif address == STOP + 0x100:
            assert cstr(m.read(sp + 4)) == path
            assert [m.read(sp + n) for n in (8, 12, 16, 20, 28)] == [0x80000000, 3, 0, 3, 0]
            events.append(('open',))
            m.returned(0x1234 if opened else 0xffffffff, 28)
        elif address == STOP + 0x200:
            assert m.read(sp + 4) == 0
            text = cstr(m.read(sp + 8))
            assert path in text
            assert b"Couldn't open replay" in text
            assert b'replace the example path' in text
            assert text.endswith(b'This replay window will now close.')
            assert cstr(m.read(sp + 12)) == b"Skhid - Couldn't open replay"
            events.append(('message',))
            m.returned(1, 16)
        elif address == STOP + 0x300:
            assert m.read(sp + 4) == 1
            events.append(('exit',))
            uc.emu_stop()
        elif address == 0x113450:
            events.append(('assert',))
            uc.emu_stop()

    uc.hook_add(UC_HOOK_CODE, visit)
    uc.emu_start(0x1f01f9, 0x1f02b0, count=200000)
    if events[-1] not in [('exit',), ('assert',)]:
        assert uc.reg_read(UC_X86_REG_EIP) == 0x1f02b0
        assert uc.reg_read(UC_X86_REG_ESP) == STACK + 0x154
        assert uc.reg_read(UC_X86_REG_EAX) == 0x1234
        assert m.read(STACK + 0x10) == 0x1234
        assert uc.reg_read(UC_X86_REG_ESI) == name
        assert uc.reg_read(UC_X86_REG_XMM3) == 0x123456789abcdef
    return events


VERSION_READ, VERSION_READ_END = 0x1f0612, 0x1f0618


def read_version(data, words):
    """The reader at replay.version_read with a version chunk whose first
    string is `words` (srp's `sur::Recorded`): ('read',) when it goes on to
    skip it, else the message box's text and the exit."""
    m = Machine(data)
    uc = m.uc
    view, chunk = STATE, STATE + 0x100
    body = words + b'\0' + b'0.26g0\0' + struct.pack('<I', 8)
    uc.mem_write(chunk, body)
    m.word(view + 8, chunk)
    stubs = {0x870118: 'thread', 0x870048: 'create', 0x870108: 'write', 0x870040: 'close',
             0xaeff30: 'message', 0x87020c: 'exit'}
    for n, slot in enumerate(stubs):
        m.word(slot, STOP + 0x10 * n)
    at_stub = {STOP + 0x10 * n: name for n, name in enumerate(stubs.values())}
    uc.reg_write(UC_X86_REG_ESI, view)
    uc.reg_write(UC_X86_REG_EAX, len(body))
    uc.reg_write(UC_X86_REG_XMM3, 0x123456789abcdef)
    events, logged = [], bytearray()

    def cstr(at):
        result = bytearray()
        while byte := bytes(uc.mem_read(at + len(result), 1))[0]:
            result.append(byte)
        return bytes(result)

    def visit(uc, address, _size, _context):
        sp = uc.reg_read(UC_X86_REG_ESP)
        name = at_stub.get(address)
        if name == 'thread':
            m.returned(1)
        elif name == 'create':
            m.returned(0x77, 28)
        elif name == 'write':
            logged.extend(uc.mem_read(m.read(sp + 8), m.read(sp + 12)))
            if m.read(sp + 16):
                m.word(m.read(sp + 16), m.read(sp + 12))
            m.returned(1, 20)
        elif name == 'close':
            m.returned(1, 4)
        elif name == 'message':
            assert cstr(m.read(sp + 12)) == b"Skhid - Can't play this replay"
            events.append(('message', cstr(m.read(sp + 8))))
            m.returned(1, 16)
        elif name == 'exit':
            assert m.read(sp + 4) == 1
            events.append(('exit',))
            uc.emu_stop()
        elif address == VERSION_READ_END:
            events.append(('read',))
            uc.emu_stop()

    uc.hook_add(UC_HOOK_CODE, visit)
    uc.emu_start(VERSION_READ, STOP + 0xFF00, count=2000000)
    if events == [('read',)]:
        assert uc.reg_read(UC_X86_REG_ECX) == chunk and uc.reg_read(UC_X86_REG_EDX) == chunk + len(body)
        assert uc.reg_read(UC_X86_REG_ESI) == view and uc.reg_read(UC_X86_REG_ESP) == STACK
        assert uc.reg_read(UC_X86_REG_XMM3) == 0x123456789abcdef
    return events, bytes(logged)


def last_change():
    """The simulation changes' last numbered row and whether `next` follows."""
    tsv = Path(__file__).resolve().parent.parent / 'crates/session/src/v026g/simulation_changes.tsv'
    rows = [line.split('\t')[0] for line in tsv.read_text().splitlines() if line and not line.startswith('#')]
    numbers = [int(row) for row in rows if row != 'next']
    return numbers[-1], rows[-1] == 'next'


def check_versions(stock, built):
    own = patch.REVISION
    last, _ = last_change()
    oldest = last                    # a default build says REVISION, the last release's: a `next` is not counted
    plays = [b'skhid revisions %d-%d' % (own, own), b'skhid revisions %d-%d' % (oldest, own), b'skhid no players']
    refused = {b'': b'does not say which version of the game recorded it',
               b'skhid revisions %d-%d' % (oldest - 1, own): b'older version of the game (revision %d)' % (oldest - 1),
               b'skhid revisions %d-%d' % (own, own + 1): b'newer version of the game (revision %d)' % (own + 1),
               b'skhid revisions 082-083': b'does not say',
               b'something else': b'does not say'}
    for words in plays + list(refused):
        assert read_version(stock, words) == ([('read',)], b''), words
    for words in plays:
        assert read_version(built, words) == ([('read',)], b''), words
    for words, says in refused.items():
        events, logged = read_version(built, words)
        assert [e[0] for e in events] == ['message', 'exit'], (words, events)
        assert says in events[0][1] and events[0][1].endswith(b'This replay window will now close.'), events
        assert b'replay_file: refused' in logged or logged == b'', logged


def main():
    stock = Path(sys.argv[1]).read_bytes()
    built, _ = patch.build(stock, 'section', Path(patch.default_bin('section')).read_bytes(),
                           late_join=Path(patch.late_join_bin()).read_bytes())
    for path in [rb'Z:\full\path\to\x.sur', rb'C:\My Games\match.sur',
                 rb'\\server\share\match.sur', b'C:\\' + b'x' * 252 + b'.sur',
                 'C:\\повтор.sur'.encode('cp1251')]:
        assert run(stock, path)[-1] == ('assert',)
        assert run(built, path) == [('normalize', 0), ('open',), ('message',), ('exit',)]
        assert run(built, path, normalized=False) == [('normalize', 0), ('message',), ('exit',)]
        assert run(stock, path, opened=True) == [('normalize', 1), ('open',)]
        assert run(built, path, opened=True) == [('normalize', 0), ('open',)]
    at = patch.file_offset(0x40000)
    assert built[at:at+0x190] == stock[at:at+0x190], 'global file open must stay unchanged'
    check_versions(stock, built)
    print('PASS: actual replay/native open, assertion replaced by one dialog and exit, '
          'success/normalization failure, spaces/UNC/Cyrillic/259-byte paths, stack/SSE; '
          'a replay of other revisions or of none said refused before its first read, '
          'its own revision, the oldest it plays and a map alone read on')


if __name__ == '__main__':
    main()
