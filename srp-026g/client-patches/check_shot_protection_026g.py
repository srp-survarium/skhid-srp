#!/usr/bin/env python3
"""Patch 179 (shot_protection): a shot ends the shooter's protection, and a
base's zone gives none back (docs/notes/shot-protection.md).

    python check_shot_protection_026g.py <original survarium.exe>

Requires Python `unicorn`. A shot (base_player::on_fire, 0x2D7800, whole,
in a match without statistics: a_match_026g.py): the shooter's damage
model's m_invulnerability_time_in_ms (+32Ch) is -1, whatever it was, and the
original leaves it as it is; nothing else of the body changes.

That a base's zone gives none back is check_zones_026g.py's.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL

import a_match_026g as a_match
import patch_026g as base

THREAD_SLOT = 0x870118
NONE = 0xFFFFFFFF
THREAD, STACK = 0x30000000, 0x21000000


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(THREAD, 0x1000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.word(THREAD_SLOT, THREAD)
        self.match = a_match.Match(emu, STACK + 0x8000)
        self.shooter = self.match.plays(3)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def shot(self, until):
        """The shooter's body before a shot, protected until then, and after it."""
        body = self.read(self.shooter + a_match.BODY)
        self.word(body + 0x32C, until)
        before = bytes(self.emu.mem_read(body, 0x3C0))
        self.match.shoots(self.shooter)
        return before, bytes(self.emu.mem_read(body, 0x3C0))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    r, o = Run(bytes(built)), Run(original)

    print("a shot (base_player::on_fire)")
    for until in (9000, 100, 0, NONE):
        before, after = o.shot(until)
        assert after == before
        before, after = r.shot(until)
        assert after == before[:0x32C] + struct.pack("<I", NONE) + before[0x330:], hex(until)
    print("  ok the shooter's protection ended (-1), running, run out or none; the original keeps it")


if __name__ == "__main__":
    main()
