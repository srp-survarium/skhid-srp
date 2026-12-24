#!/usr/bin/env python3
"""Run what patch 605 (rust/patches/src/nobodys_trap.rs; ../docs/notes/bear_traps.md, "Nobody's traps") answers for a trap
without an owner, in the default build beside the original exe.

    python check_nobodys_trap_026g.py <original survarium.exe>

Requires Python `unicorn`. Each of the six places where the game asks a trap's set for its holder is run from the site on,
on a made-up trap, set, inventory, holder, players and frame, with GetCurrentThreadId a stub, every other import a failure and
nothing mapped where a set without a holder would lead:

- nobody's trap (its inventory has no holder): the build goes on where the site's row in sites_026g.tsv says, with what the
  code there reads as it must be; the original reads address 0 (the crash the patch is for);
- a player's trap, an enemy's and a mate's: the build arrives where the original does, with its registers, its xmm0, its stack
  and the made-up memory the original's.

Not run here: the mission's set and the side that one of its traps lets pass, which need the game's cooks and a rule. Without
them a trap catches everybody.
"""
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_XMM0)

import patch_026g as base

ENGINE_TSV = "engine_026g.tsv"
THREAD_SLOT = 0x870118
OBJECTS, STACK, STUBS = 0x40000000, 0x41000000, 0x42000000
TRAP, SET, INVENTORY, HOLDER, PART, WORLD = (OBJECTS + 0x1000 * i for i in range(6))
OWNER, VICTIM, OWNER_PROFILE, VICTIM_PROFILE = (OBJECTS + 0x10000 * i for i in range(1, 5))
STATISTICS, HIT = WORLD + 0x100, WORLD + 0x200     # HIT: what a trap has met, which knows its player
FORBIDDEN, THREAD, TO_OWNER, TO_VICTIM = (STUBS + 0x10 * i for i in range(4))
HOLDER_TABLE, HIT_TABLE = STUBS + 0x100, STUBS + 0x200
SP = STACK + 0x8000
FRAME = SP + 0x400
REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP,
        UC_X86_REG_ESP)
SIDE = 0x45EC                   # a player's profile: the side
AMOUNT = 0.55


def bits(value):
    return struct.unpack("<I", struct.pack("<f", value))[0]


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(OBJECTS, 0x60000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        emu.mem_map(STUBS, 0x1000, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))                          # GetCurrentThreadId: mov eax,1 / ret
        for stub, player in ((TO_OWNER, OWNER), (TO_VICTIM, VICTIM)):
            emu.mem_write(stub, b"\xb8" + struct.pack("<I", player) + b"\xc3")          # mov eax,player / ret
        self.word(HOLDER_TABLE + 0xC, TO_OWNER)
        self.word(HIT_TABLE + 0x8, TO_VICTIM)
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        self.word(THREAD_SLOT, THREAD)
        self.forbidden = []
        emu.hook_add(UC_HOOK_CODE, self.stop_at_import, begin=FORBIDDEN, end=FORBIDDEN)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def stop_at_import(self, emu, *_):
        self.forbidden.append(hex(struct.unpack("<I", bytes(emu.mem_read(emu.reg_read(UC_X86_REG_ESP), 4)))[0]))
        emu.emu_stop()

    def run(self, site, stops, registers, owned, owner_side=1, modifiers=()):
        """From `site` to the first of `stops`: where it arrived (None: it read what is not there), the registers, xmm0 and
        the made-up memory."""
        emu = self.emu
        emu.mem_write(OBJECTS, bytes(0x60000))
        emu.mem_write(STACK, bytes(0x10000))
        self.word(TRAP + 0x194, SET)                      # the trap's set; its sensor is the trap's +10h
        self.word(TRAP + 0x19C, WORLD)
        self.word(SET + 0x250, INVENTORY)
        self.word(INVENTORY + 0x174, HOLDER if owned else 0)
        self.word(HOLDER, HOLDER_TABLE)
        self.word(HIT, HIT_TABLE)
        self.word(WORLD + 0x18FA8, STATISTICS)
        self.word(STATISTICS, STATISTICS + 0x40)
        self.word(OWNER + 0x6B8, OWNER_PROFILE)
        self.word(VICTIM + 0x6B8, VICTIM_PROFILE)
        self.word(OWNER_PROFILE + SIDE, owner_side)
        self.word(VICTIM_PROFILE + SIDE, 0)
        for index in range(68):                           # the owner's modifiers: 1, and with no other to add
            self.word(OWNER_PROFILE + 0xF4 + 4 * index, bits(1.0))
            emu.mem_write(OWNER_PROFILE + 0xF4 + 20 * index + 0x120, b"\1")
        for index, value in modifiers:
            self.word(OWNER_PROFILE + 0xF4 + 4 * index, bits(value))
        self.word(PART + 0x14, bits(AMOUNT))
        self.word(FRAME - 4, TRAP + 0x10)                 # on_enter's frame: its sensor
        self.word(FRAME - 0xC, 0x5A5A5A5A)
        for reg in REGS:
            emu.reg_write(reg, 0x5A5A5A5A)
        emu.reg_write(UC_X86_REG_XMM0, bits(7.0))
        for reg, value in registers.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        self.forbidden = []
        handles = [emu.hook_add(UC_HOOK_CODE, lambda e, *_: e.emu_stop(), begin=stop, end=stop) for stop in stops]
        try:
            emu.emu_start(site, 0, count=2_000_000)
            where = emu.reg_read(UC_X86_REG_EIP)
        except UcError:
            where = None
        finally:
            for handle in handles:
                emu.hook_del(handle)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        after = {reg: emu.reg_read(reg) for reg in REGS}
        memory = bytes(emu.mem_read(OBJECTS, 0x60000)) + bytes(emu.mem_read(SP, STACK + 0x10000 - SP))
        return where, after, emu.reg_read(UC_X86_REG_XMM0) & 0xFFFFFFFF, memory


# The site, its registers, where nobody's trap goes on, and what else may stop the run: the site's name in sites_026g.tsv
SITES = {
    "trap.stepped_on": (0x304C62, {UC_X86_REG_EBP: FRAME}, 0x304C93, ()),
    "trap.victim_side": (0x304CCA, {UC_X86_REG_EBX: TRAP + 0x10, UC_X86_REG_EAX: VICTIM, UC_X86_REG_EDI: HIT}, 0x304D5A,
                         (0x304DA2,)),
    "trap.hit_amount": (0x304ADA, {UC_X86_REG_EAX: SET, UC_X86_REG_EDI: PART, UC_X86_REG_EBP: TRAP}, 0x304B20, ()),
    "trap.hit_counted": (0x304B78, {UC_X86_REG_EBP: TRAP, UC_X86_REG_EBX: HIT}, 0x304BB9, (0x304B90,)),
    "trap.defuse_end": (0x304FCF, {UC_X86_REG_EDI: SET, UC_X86_REG_EBP: TRAP + 0x34}, 0x30501D, (0x30502E,)),
    "trap.mark": (0x2472C8, {UC_X86_REG_EAX: SET, UC_X86_REG_EBP: VICTIM}, 0x247324, (0x2472F5,)),
}


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    stock, patched = Run(original), Run(bytes(built))

    def play(run, name, owned, **more):
        site, registers, on, others = SITES[name]
        return run.run(site, (on, *others), registers, owned, **more)

    print("nobody's trap")
    for name, (_, registers, on, _) in SITES.items():
        where, after, amount, memory = play(patched, name, False)
        kept = all(after[reg] == value for reg, value in registers.items() if reg != UC_X86_REG_EAX)
        case(f"{name}: on at {on:#x}, its registers and the stack kept",
             where == on and kept and after[UC_X86_REG_ESP] == SP, where and hex(where))
        if name == "trap.stepped_on":
            cause = memory[0x60000 + FRAME - 0xC - SP:][:4]
            case("trap.stepped_on: the hit has no cause", cause == bytes(4), cause.hex())
        if name == "trap.hit_amount":
            case("trap.hit_amount: the plain damage", amount == bits(AMOUNT), hex(amount))
        if name != "trap.hit_counted":                    # which asks for the cause, not for the holder
            case(f"{name}: the original reads what is not there", play(stock, name, False)[0] is None)

    print("a player's trap: as the original")
    for name in SITES:
        for what, more in (("an enemy's", {}), ("a mate's", {"owner_side": 0}),
                           ("one with skills", {"owner_side": 0, "modifiers": ((11, 1.5), (46, 2.0))})):
            want, got = play(stock, name, True, **more), play(patched, name, True, **more)
            case(f"{name}, {what}: arrives at {want[0] and hex(want[0])} as the original does", want[0] is not None and want == got,
                 got[0] and hex(got[0]))
    print("all cases passed" if not failed else f"{failed} FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
