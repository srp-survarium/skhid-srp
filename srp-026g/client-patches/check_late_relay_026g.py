#!/usr/bin/env python3
"""Run change_input's test of an input's age with patch 354, in the original
and in the build (README "A late relay at its tick").

    python check_late_relay_026g.py <original survarium.exe>

Requires Python `unicorn`. On a game, change_input<player_input> (0x1FAB50)
and change_input<profile_input> (0x1FB730) compare an input's time plus the
event horizon (core +18FB4h) with the world's present (+18FC4h): past it the
input stays at its tick (0x1FAFA3, 0x1FBB84), else it is moved to a tick of
this game's own (0x1FAD4D, 0x1FB92C). Each case runs that block of the game's
own code from its start (0x1FAD1E, 0x1FB8FD) to one of the two, over a core
with a history made for it:

- every age from 300 ms ahead to 1200 ms back, on the grid and off it, from
  the network and local, over a history of 21 states, of 11, of the one
  state a loaded world leaves, and none;
- the build keeps what the original keeps, with every register the
  original's; and it keeps, where the original moves, exactly an input from
  the network whose tick the history still has a state before (the search
  discard_input makes, 0x27E6B0, run beside it), with every register but
  EAX the original's (EAX is loaded again at 0x1FAFA3, and at 0x1FBB84's
  every way on);
- a local input, an input older than the oldest state, and a server (its
  branch does not reach the site) are the original's.

At four stack alignments. Says nothing about a match; the owner's test does.
"""
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EFLAGS

import patch_026g as base

STATE, TIME, OLDER, NEWER = 0xC0BCC, 0xC0BB0, 0xC0BA8, 0xC0BAC
HISTORY, OLDEST, NEWEST = 0x2FB8, 0x2FBC, 0x2FC0
SERVER, HORIZON, NOW = 0x18FDD, 0x18FB4, 0x18FC4
STATE_BEFORE = 0x27E6B0                # eax = the history's list, ecx = a time
# (name, the block's start, kept, moved, the core's register, the time's, from network in the frame)
PLAYER = ("player input", 0x1FAD1E, 0x1FAFA3, 0x1FAD4D, UC_X86_REG_EBX, UC_X86_REG_EDI, 0x1C)
PROFILE = ("profile input", 0x1FB8FD, 0x1FBB84, 0x1FB92C, UC_X86_REG_EDI, UC_X86_REG_ESI, 0x14)
CORE, STATES, STACK, STOP = 0x20000000, 0x30000000, 0x21000000, 0x23000000
MOST = 21
REGISTERS = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
             UC_X86_REG_EBP, UC_X86_REG_ESP)
EAX = 0


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((CORE, 0x20000), (STATES, (MOST * STATE + 0xFFF) & ~0xFFF), (STACK, 0x10000), (STOP, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        stops = [STOP] + [site[n] for site in (PLAYER, PROFILE) for n in (2, 3)]
        for at in stops:
            emu.hook_add(UC_HOOK_CODE, self.on_stop, begin=at, end=at)
        self.stopped = None

    def on_stop(self, emu, address, size, _):
        self.stopped = address
        emu.emu_stop()

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def core(self, now, horizon, server, times):
        """A core whose present is `now` and whose history holds states of `times` (the oldest first)."""
        self.emu.mem_write(CORE, bytes(0x20000))
        self.word(CORE + NOW, now)
        self.word(CORE + HORIZON, horizon)
        self.emu.mem_write(CORE + SERVER, bytes([server]))
        items = [STATES + n * STATE for n in range(len(times))]
        for n, (item, time) in enumerate(zip(items, times)):
            self.word(item + TIME, time)
            self.word(item + OLDER, items[n - 1] if n else 0)
            self.word(item + NEWER, items[n + 1] if n + 1 < len(items) else 0)
        self.word(CORE + HISTORY, len(items))
        self.word(CORE + OLDEST, items[0] if items else 0)
        self.word(CORE + NEWEST, items[-1] if items else 0)

    def run(self, va, sp, regs):
        self.stopped = None
        for n, register in enumerate(REGISTERS):
            self.emu.reg_write(register, regs.get(register, 0x1000 * (n + 1)))
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        try:
            self.emu.emu_start(va, 0, count=2_000_000)
        except UcError as error:
            raise AssertionError(f"{va:#x} faults: {error}")
        assert self.stopped is not None, f"{va:#x} did not come to a stop"
        return self.stopped, tuple(self.emu.reg_read(register) for register in REGISTERS)

    def age(self, site, align, time, from_network):
        """The block of `site` for an input of `time`: (where it went on, the registers there)."""
        _, start, _, _, core, when, network = site
        frame = STACK + 0x8000
        sp = frame - 0x60 - align
        self.emu.mem_write(frame - 0x80, bytes(0x100))
        self.emu.mem_write(frame + network, bytes([from_network]))
        return self.run(start, sp, {core: CORE, when: time, UC_X86_REG_EBP: frame})

    def state_before(self, time):
        sp = STACK + 0x4000
        self.word(sp, STOP)
        _, registers = self.run(STATE_BEFORE, sp, {UC_X86_REG_EAX: CORE + HISTORY, UC_X86_REG_ECX: time})
        return registers[EAX] != 0


def check(original, built):
    checks = kept_more = 0

    def expect(condition, what):
        nonlocal checks
        assert condition, what
        checks += 1

    now, horizon = 1_000_020, 500
    grid = now // 50 * 50
    histories = {
        "21 states": [grid - 50 * n for n in range(20, -1, -1)],
        "11 states": [grid - 50 * n for n in range(10, -1, -1)],
        "a loaded world's one state": [grid - 300],
        "no state": [],
    }
    for align in range(4):
        stock, ours = Game(original), Game(built)
        for site in (PLAYER, PROFILE):
            name, _, kept, moved, _, _, _ = site
            for history, times in histories.items():
                for server in (0, 1):
                    for game in (stock, ours):
                        game.core(now, horizon, server, times)
                    for back in list(range(-300, 1201, 50)) + [487, 513, 730, 949, 951, 1013]:
                        time = grid - back
                        for from_network in (0, 1):
                            what = f"{name}, {history}, server {server}, {back} ms back, from network {from_network}"
                            was = stock.age(site, align, time, from_network)
                            new = ours.age(site, align, time, from_network)
                            expect(was[0] in (kept, moved) and new[0] in (kept, moved), f"{what}: kept or moved")
                            held = stock.state_before(time)
                            late = time + (0 if server else horizon) <= now
                            expect((was[0] == moved) == late, f"{what}: the original moves what is past the horizon")
                            keeps = late and not server and from_network == 1 and held
                            if keeps:
                                kept_more += 1
                                expect(new[0] == kept, f"{what}: the build keeps it at its tick")
                                expect(all(a == b for n, (a, b) in enumerate(zip(was[1], new[1])) if n != EAX),
                                       f"{what}: every register but EAX is the original's")
                            else:
                                expect(new == was, f"{what}: the build goes where the original goes, registers the same")
    expect(kept_more > 0, "some inputs are kept where the original moves them")
    print(f"late_relay: {checks} checks pass ({kept_more} inputs from the network older than the horizon with a state "
          f"before their tick kept at it, which the original moves; every other one, a local input, one older than "
          f"the oldest state and a server's as the original)")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(),
                          None, open(base.late_join_bin(), 'rb').read())
    check(original, bytes(built))


if __name__ == "__main__":
    main()
