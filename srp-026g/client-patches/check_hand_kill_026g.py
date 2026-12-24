#!/usr/bin/env python3
"""Patch 108 (hand_kill): a gun-stock hit kills, wherever it lands
(docs/notes/hand-kill.md).

    python check_hand_kill_026g.py <original survarium.exe>

Whole hits (a_hit_026g.py) on a made-up player in the patched exe: a blunt
hit on any zone (hit_params' every zone, and names it has not) by another
player takes 1000; one of any other hit type, of no attacker or of the
victim's own place (a fall's) takes its own damage. Patch 94's rule is left
out: the victim's match has no players, so no teammate.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL

import patch_026g as base
from a_hit_026g import BLUNT, KINDS, Victim

THREAD_SLOT = 0x870118
LETHAL = 1000.0
ZONES = ("back", "front", "brain", "face", "right_hip", "left_hip", "right_foot", "left_foot",
         "right_arm", "left_arm", "right_forearm", "left_forearm", "pain", "right_hand", "",
         "right_arms")

DATA, STACK = 0x30000000, 0x21000000
PLAYER, PROFILE, THREAD = DATA, DATA + 0x1000, DATA + 0x6000
AMOUNT = 0.75
VICTIM_PLACE = 4


def a_victim(data):
    emu = Uc(UC_ARCH_X86, UC_MODE_32)
    for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
        start = base.IMAGE_BASE + rva
        emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
        emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
    emu.mem_map(DATA, 0x10000, UC_PROT_ALL)
    emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
    emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
    emu.mem_write(THREAD_SLOT, struct.pack("<I", THREAD))
    emu.mem_write(PLAYER + 0x114, bytes([VICTIM_PLACE]))
    emu.mem_write(PLAYER + 0x6B8, struct.pack("<I", PROFILE))
    return Victim(emu, PLAYER, STACK + 0x8000, ZONES)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())

    print("whole hits (patched exe)")
    victim = a_victim(bytes(built))
    for zone in ZONES:
        for attacker in (0, 1, 19):
            assert victim.hit(zone, BLUNT, AMOUNT, attacker=attacker) == LETHAL, (zone, attacker)
    print("  ok a blunt hit by another player on any zone (torso, head, hips, feet, arms, others): 1000")

    for kind in KINDS:
        if kind != BLUNT:
            assert victim.hit("right_forearm", kind, AMOUNT, attacker=1) == AMOUNT, kind
    print("  ok ranged, slash, explosive, toxic, radiation, fire, shock: the hit's own")

    for attacker in (None, VICTIM_PLACE):
        assert victim.hit("right_forearm", BLUNT, AMOUNT, attacker=attacker) == AMOUNT, attacker
    print("  ok no attacker, the victim's own place (a fall): the hit's own")


if __name__ == "__main__":
    main()
