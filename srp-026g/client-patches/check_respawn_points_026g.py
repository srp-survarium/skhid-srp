#!/usr/bin/env python3
"""Run a match's unload entry and a project's on_inserted of the original and
of the build (patch 311, the Rust patch respawn_points,
rust/patches/src/respawn_points.rs; client_patch.md section 3.135) on
made-up matches sharing one project, with Unicorn (2.1.4).

    python check_respawn_points_026g.py <original survarium.exe>

The game's own code runs: simple_game_project::add_server_object (0x22B610,
ECX the project, EAX the object, the config's 18h bytes on the stack, `ret
18h`) puts each object in the project's server objects, as the project's
cook and the respawn rule's project step (0x317040) do;
pvp_match_core::unload (0x2D57F0, [esp+4] the match) runs from its entry
to the instruction after the patch's site (0x2D57F5); on_inserted
(0x2F8720, ECX the project) runs to its return, the respawn points'
insert (0x2F4760) the game's, its config lookup (0xF6B10) and the zones'
and the project's own objects' inserts (their vtable slot 0) stubs that
write down who was inserted.

A rejoin: the project's own objects (one before and one after the match's
points), match 1's respawn rule adds its points (two teams, a third group
empty) beside a rule that is not a respawn rule, match 1 unloads, its rule
is destroyed (the points' zones cleared, as respawn_point_core's destructor
0x2F4500 does), match 2's rule adds its points to the same project, and
on_inserted runs:

- the original keeps match 1's points: on_inserted reads the first one's
  null zones (read of 4 at 0x2F4768), the crash of 2026-12-06;
- the build takes them out at match 1's unload: the project's own objects
  stay, in their order, with their configs; on_inserted inserts them and
  each of match 2's points (its two zones) once;
- for both respawn rule classes (the client's, 0xA06D1C, and the core's,
  0xA16084), with the third group used too;
- a match without a respawn rule, or whose project rules are empty, leaves
  the server objects as they were; a match without a project does nothing;
- at the site's return the stack and EBX ESI EDI EBP are the original's.
"""
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX,
                               UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

ADD, UNLOAD, UNLOAD_ON, ON_INSERTED, CONFIG_LOOKUP = 0x22B610, 0x2D57F0, 0x2D57F5, 0x2F8720, 0xF6B10
CRASH = 0x2F4768                                   # respawn point insert: mov ebx,[eax+4], EAX its ally zones
POINT_VTABLE, CLIENT_RULE, CORE_RULE, OTHER_RULE = 0xA12D78, 0xA06D1C, 0xA16084, 0xA06E8C
THREAD_ID, PROCESS_ID, CREATE_FILE, WRITE_FILE, CLOSE_HANDLE = 0x870118, 0x8701B8, 0x870048, 0x870108, 0x870040
COUNTER, FREQUENCY = 0x870158, 0x870150

MATCH, PROJECT, RULES, OBJECTS, STUBS = 0x42000000, 0x42100000, 0x42200000, 0x42300000, 0x42400000
STACK, RETURN, ENTRIES, CAPACITY = 0x42580000, 0x42600000, 0x42110000, 64
RULE_SIZE, POINT, POINTS_AT = 0x10000, 0x38, 0x1B0
ZONE_STUB, OWN_STUB, CONFIG_VALUE, OWN_VTABLE, ZONE_VTABLE = STUBS + 0x100, STUBS + 0x110, STUBS + 0x200, STUBS + 0x300, STUBS + 0x310
KEPT = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_ESI: 0x22222222, UC_X86_REG_EDI: 0x33333333,
        UC_X86_REG_EBP: 0x44444444}


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((MATCH, 0x20000), (PROJECT, 0x20000), (RULES, 0x100000), (OBJECTS, 0x100000),
                         (STUBS, 0x10000), (STACK - 0x10000, 0x20000), (RETURN, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        returns = {THREAD_ID: ("b801000000 c3", 0), PROCESS_ID: ("b82a000000 c3", 0x10),
                   CREATE_FILE: ("b844000000 c21c00", 0x20), WRITE_FILE: ("b801000000 c21400", 0x30),
                   CLOSE_HANDLE: ("b801000000 c20400", 0x40)}
        for slot, (code, at) in returns.items():
            self.word(slot, STUBS + at)
            emu.mem_write(STUBS + at, bytes.fromhex(code))
        for n, slot in enumerate((COUNTER, FREQUENCY)):
            self.word(slot, STUBS + 0x60 + 0x20 * n)
            emu.mem_write(STUBS + 0x60 + 0x20 * n,
                          bytes.fromhex("8b442404 c70001000000 c7400400000000 b801000000 c20400"))
        emu.mem_write(ZONE_STUB, bytes.fromhex("c21c00"))   # a zones' insert(project, config 18h), ret 1Ch
        emu.mem_write(OWN_STUB, bytes.fromhex("c21c00"))    # a project object's insert, the same
        self.word(OWN_VTABLE, OWN_STUB)
        self.word(ZONE_VTABLE, ZONE_STUB)
        self.word(PROJECT + 0x1C, ENTRIES)
        self.word(PROJECT + 0x20, ENTRIES)
        self.word(PROJECT + 0x24, ENTRIES + CAPACITY * 0x20)
        self.objects = OBJECTS
        self.inserted = []
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=CONFIG_LOOKUP, end=CONFIG_LOOKUP)
        emu.hook_add(UC_HOOK_CODE, self.insert, begin=ZONE_STUB, end=OWN_STUB)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stub(self, emu, *_):
        """The config lookup (EAX the config, EDI the key): a value of 18h zero bytes."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EAX, CONFIG_VALUE)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4)

    def insert(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        config = self.read(sp + 8)                  # (project, config...) after the return address
        self.inserted.append((emu.reg_read(UC_X86_REG_ECX), config))

    def run(self, start, until, sp, regs):
        for reg, value in {**KEPT, **regs}.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(start, until, count=2_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == until, f"stopped at {self.emu.reg_read(UC_X86_REG_EIP):#x}"

    def add(self, obj, config):
        """add_server_object (0x22B610): the project's cook's and the respawn rule's add."""
        sp = STACK - 0x40
        self.word(sp, RETURN)
        for k in range(6):
            self.word(sp + 4 + 4 * k, config + k)
        self.run(ADD, RETURN, sp, {UC_X86_REG_ECX: PROJECT, UC_X86_REG_EAX: obj})

    def own(self):
        """One of the project's own objects."""
        obj, self.objects = self.objects, self.objects + 0x40
        self.word(obj, OWN_VTABLE)
        return obj

    def rule(self, at, vtable, counts):
        """A respawn rule (or another rule) with `counts` points a team, each with its two zones."""
        rule = RULES + at * RULE_SIZE
        self.word(rule, vtable)
        points, first = [], rule + POINTS_AT
        for team, count in enumerate(counts):
            self.word(rule + 0x188 + 4 * team, first)
            self.word(rule + 0x194 + 4 * team, count)
            for i in range(count):
                point = first + i * POINT
                self.word(point, POINT_VTABLE)
                for zone in (0x28, 0x2C):
                    zones, self.objects = self.objects, self.objects + 0x40
                    self.word(zones + 4, ZONE_VTABLE)
                    self.word(point + zone, zones)
                points.append(point)
            first += count * POINT
        return rule, points

    def destroy(self, points):
        """respawn_point_core's destructor (0x2F4500): the zones freed, the two pointers cleared."""
        for point in points:
            self.word(point + 0x28, 0)
            self.word(point + 0x2C, 0)

    def match(self, rules, project=PROJECT):
        self.word(MATCH + 0x108, MATCH + 0x114)
        for n, rule in enumerate(rules):
            self.word(MATCH + 0x114 + 4 * n, rule)
        self.word(MATCH + 0x10C, MATCH + 0x114 + 4 * len(rules))
        self.word(MATCH + 0x128, project)

    def unload(self):
        """pvp_match_core::unload's entry to the instruction after the site (push ebx; mov ebx,[esp+8])."""
        sp = STACK - 0x80
        self.word(sp, RETURN)
        self.word(sp + 4, MATCH)
        self.run(UNLOAD, UNLOAD_ON, sp, {})
        regs = {reg: self.emu.reg_read(reg) for reg in (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
                                                         UC_X86_REG_EBP, UC_X86_REG_ESP)}
        return regs, self.read(sp - 4)

    def entries(self):
        first, end = self.read(PROJECT + 0x1C), self.read(PROJECT + 0x20)
        return [(self.read(at + 0x18), tuple(self.read(at + 4 * k) for k in range(6)))
                for at in range(first, end, 0x20)]

    def on_inserted(self):
        """simple_game_project::on_inserted (vtable +0Ch); None, or where it faulted."""
        sp = STACK - 0x100
        self.word(sp, RETURN)
        self.inserted = []
        try:
            self.run(ON_INSERTED, RETURN, sp, {UC_X86_REG_ECX: PROJECT})
        except UcError:
            return self.emu.reg_read(UC_X86_REG_EIP)
        return None


def config(n):
    return 0x43000000 + 0x100 * n


def rejoin(data, vtable, counts):
    """Match 1 and match 2 on one project; what each step leaves."""
    game = Game(data)
    first_own, last_own = game.own(), game.own()
    other, _ = game.rule(0, OTHER_RULE, (0, 0, 0))
    old, old_points = game.rule(1, vtable, counts)
    game.add(first_own, config(0))
    for n, point in enumerate(old_points):
        game.add(point, config(10 + n))
    game.add(last_own, config(1))
    game.match([other, old])
    before = game.entries()
    regs, pushed = game.unload()
    after = game.entries()
    game.destroy(old_points)
    new, new_points = game.rule(2, vtable, counts)
    for n, point in enumerate(new_points):
        game.add(point, config(10 + n))
    game.match([new])
    fault = game.on_inserted()
    return dict(own=[(first_own, config(0)), (last_own, config(1))], old=old_points, new=new_points,
                before=before, after=after, regs=regs, pushed=pushed, fault=fault, inserted=game.inserted)


def untouched(data, rules, project=PROJECT):
    """A match whose unload has nothing to take out: its server objects before and after."""
    game = Game(data)
    own = game.own()
    _, points = game.rule(3, CLIENT_RULE, (2, 1, 0))
    game.add(own, config(0))
    for n, point in enumerate(points):
        game.add(point, config(10 + n))
    built = {"none": [], "other": [game.rule(4, OTHER_RULE, (0, 0, 0))[0]]}[rules]
    game.match(built, project)
    before = game.entries()
    regs, _ = game.unload()
    return before, game.entries(), regs


CASES = [(CLIENT_RULE, (10, 10, 0)), (CORE_RULE, (10, 10, 0)), (CLIENT_RULE, (3, 2, 4))]


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    late_join = open(base.late_join_bin(), "rb").read()
    patched, _ = base.build(original, "section", code, None, late_join)

    for vtable, counts in CASES:
        label = f"rule {vtable:#x}, points {counts}"
        stock, built = rejoin(original, vtable, counts), rejoin(patched, vtable, counts)
        assert stock["before"] == built["before"] and len(built["before"]) == 2 + sum(counts), \
            f"{label}: the server objects as add_server_object made them ({built['before']})"
        assert stock["after"] == stock["before"], f"{label}: the original's unload entry takes nothing out"
        assert stock["fault"] == CRASH, f"{label}: the original reads match 1's null zones at {CRASH:#x} " \
            f"(stopped at {stock['fault']})"
        kept = [(obj, tuple(cfg + k for k in range(6))) for obj, cfg in built["own"]]
        assert built["after"] == kept, f"{label}: the build keeps the project's own objects alone, " \
            f"in order, with their configs ({built['after']})"
        assert built["fault"] is None, f"{label}: the build's on_inserted returns ({built['fault']:#x})"
        own = [(obj, cfg) for obj, cfg in built["inserted"] if obj in dict(built["own"])]
        zones = [obj for obj, _ in built["inserted"] if obj not in dict(built["own"])]
        assert own == built["own"], f"{label}: each own object inserted once, with its config ({own})"
        assert len(zones) == 2 * sum(counts) == len(set(zones)), \
            f"{label}: each of match 2's points' two zones inserted once ({len(zones)})"
        assert stock["regs"] == built["regs"] and stock["pushed"] == built["pushed"], \
            f"{label}: the site returns with the original's stack and registers"

    for rules in ("none", "other"):
        for exe in (original, patched):
            before, after, _ = untouched(exe, rules)
            assert before == after, f"a match with {rules} rules: the server objects as they were ({after})"
    _, _, stock = untouched(original, "none", 0)
    _, _, built = untouched(patched, "none", 0)
    assert stock == built, "a match without a project: nothing done"

    print("patch 311: a rejoin onto one project: the original's on_inserted reads the old match's destroyed respawn "
          "point's null zones at 0x2F4768; the build takes the match's respawn points out of the project's server "
          "objects at its unload (both rule classes, the third group too), the project's own objects kept in order "
          "with their configs, and on_inserted inserts each object once; no respawn rule, no rules or no project: "
          "nothing changes; the stack and the kept registers as the original's at the site's return")


if __name__ == "__main__":
    main()
