#!/usr/bin/env python3
"""Run a match's project step, its unload entry and the project's on_inserted
of the original and of the build (patch 311, the Rust patch match_objects,
rust/patches/src/match_objects.rs; client_patch.md section 3.135) on
made-up matches sharing one project, with Unicorn (2.1.4).

    python check_match_objects_026g.py <original survarium.exe>

The game's own code runs: simple_game_project::add_server_object (0x22B610)
puts the project's own objects in its server objects, as its cook does;
pvp_match_core's project step (0x2D5860) runs from its entry through the
project's on_inserted (0x2F8720, the project's vtable +0Ch) to 0x2D58DD,
calling each project rule's step through the rule's own +108h vtable: the
respawn rule's (0x317040, the client's 0xA06D84 and the core's 0xA160EC) and
the gather and vi_spawn rules' (0x313EA0, 0xA06B0C 0xA15B5C 0xA06C60
0xA15D08); pvp_match_core::unload (0x2D57F0) runs from its entry to the
instruction after the patch's site (0x2D57F5). Stubs: the config lookup
(0xF6B10, a made-up project config: server_objects/respawn_points with each
point's team, server_objects/victory_items_containers with each container's
id), and the inserts of the zones, the containers and the project's own
objects (their vtable slot 0), which write down who was inserted. A respawn
point's insert (0x2F4760) is the game's.

A rejoin: the project's own objects, match 1 made ready (its rules add their
objects), match 1 unloaded, its rules destroyed (a point's zones cleared, as
respawn_point_core's destructor 0x2F4500 does; a container freed, its
vtable the heap's fill), match 2 made ready on the same project:

- the original keeps match 1's objects: match 2's on_inserted reads the
  first dead point's null zones (read of 4 at 0x2F4768, the crash of
  2026-12-06) or the first freed container's vtable (0x2F8756);
- the build cuts the project back at match 1's unload: the own objects stay,
  in order, with their configs, and on_inserted inserts them and each of
  match 2's objects (a point's two zones, a container) once;
- for both respawn rule classes alone (the third group used too), and a
  gather or vi_spawn rule of either class beside a respawn rule;
- an unload of a match never made ready, or of another match than the one
  made ready, leaves the server objects as they were; a match without a
  project does nothing;
- at both sites' returns the stack and EBX ESI EDI EBP are the original's.
"""
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX,
                               UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

ADD, STEP, STEP_DONE, UNLOAD, UNLOAD_ON, ON_INSERTED = 0x22B610, 0x2D5860, 0x2D58DD, 0x2D57F0, 0x2D57F5, 0x2F8720
CONFIG_LOOKUP = 0xF6B10
POINT_CRASH, CONTAINER_CRASH = 0x2F4768, 0x2F8756  # mov ebx,[eax+4] (null zones); mov eax,[edx] (a freed vtable)
POINT_VTABLE, FREED = 0xA12D78, 0xFEEEFEEE
# (the rule's vtable, its +108h part's), the part's slot 0 the rule's project step
RESPAWN_CLIENT, RESPAWN_CORE = (0xA06D1C, 0xA06D84), (0xA16084, 0xA160EC)
GATHER_CLIENT, GATHER_CORE = (0xA06AB4, 0xA06B0C), (0xA15B04, 0xA15B5C)
VI_SPAWN_CLIENT, VI_SPAWN_CORE = (0xA06C04, 0xA06C60), (0xA15CAC, 0xA15D08)
THREAD_ID, PROCESS_ID, CREATE_FILE, WRITE_FILE, CLOSE_HANDLE = 0x870118, 0x8701B8, 0x870048, 0x870108, 0x870040
COUNTER, FREQUENCY = 0x870158, 0x870150

MATCHES, PROJECT, RULES, OBJECTS, STUBS = 0x42000000, 0x42100000, 0x42200000, 0x42300000, 0x42400000
CONFIG, STACK, RETURN, ENTRIES, CAPACITY = 0x42500000, 0x42580000, 0x42600000, 0x42110000, 128
RULE_SIZE, POINT, POINTS_AT, CONTAINERS_AT = 0x10000, 0x38, 0x1B0, 0x8000
ZONE_STUB, CONTAINER_STUB, OWN_STUB = STUBS + 0x100, STUBS + 0x110, STUBS + 0x120
ZONE_VTABLE, CONTAINER_VTABLE, OWN_VTABLE, PROJECT_VTABLE = STUBS + 0x300, STUBS + 0x310, STUBS + 0x320, STUBS + 0x400
CONFIG_VALUE, PROJECT_CONFIG, CONFIG_HOLDER = CONFIG, CONFIG + 0x40, CONFIG + 0x100
SERVER_OBJECTS, RESPAWN_NODE, CONTAINERS_NODE = CONFIG + 0x300, CONFIG + 0x340, CONFIG + 0x380
RESPAWN_ITEMS, CONTAINER_ITEMS, FIELD_NODES = CONFIG + 0x1000, CONFIG + 0x3000, CONFIG + 0x5000
KEPT = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_ESI: 0x22222222, UC_X86_REG_EDI: 0x33333333,
        UC_X86_REG_EBP: 0x44444444}
SAVED = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)


def config(n):
    return 0x43000000 + 0x100 * n


class Game:
    """One project with its config: `teams` a respawn point's team each, `containers` victory-items
    containers (ids 0..n-1), both in the order of the config's items."""

    def __init__(self, data, teams, containers):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((MATCHES, 0x20000), (PROJECT, 0x20000), (RULES, 0x100000), (OBJECTS, 0x100000),
                         (STUBS, 0x10000), (CONFIG, 0x10000), (STACK - 0x10000, 0x20000), (RETURN, 0x1000)):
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
        for stub, vtable in ((ZONE_STUB, ZONE_VTABLE), (CONTAINER_STUB, CONTAINER_VTABLE), (OWN_STUB, OWN_VTABLE)):
            emu.mem_write(stub, bytes.fromhex("c21c00"))  # insert(project, config 18h), ret 1Ch
            self.word(vtable, stub)
        self.word(PROJECT_VTABLE + 0xC, ON_INSERTED)
        self.word(PROJECT, PROJECT_VTABLE)
        self.word(PROJECT + 0x1C, ENTRIES)
        self.word(PROJECT + 0x20, ENTRIES)
        self.word(PROJECT + 0x24, ENTRIES + CAPACITY * 0x20)
        self.word(PROJECT + 0x17C, CONFIG_HOLDER)
        self.word(CONFIG_HOLDER + 0x108, PROJECT_CONFIG)
        self.teams, self.containers = teams, containers
        self.fields = {}
        for node, items, values, key in ((RESPAWN_NODE, RESPAWN_ITEMS, teams, "team"),
                                         (CONTAINERS_NODE, CONTAINER_ITEMS, range(containers), "id")):
            self.word(node, items)
            emu.mem_write(node + 0x16, struct.pack("<H", len(values)))
            for n, value in enumerate(values):
                item = items + 0x18 * n
                for k in range(6):
                    self.word(item + 4 * k, config(0x10 * (1 + (node == CONTAINERS_NODE)) + n) + k)
                field = FIELD_NODES + 0x10 * len(self.fields)
                self.word(field, value)
                self.fields[(key, item)] = field
        self.objects = OBJECTS
        self.rules = 0
        self.inserted = []
        emu.hook_add(UC_HOOK_CODE, self.lookup, begin=CONFIG_LOOKUP, end=CONFIG_LOOKUP)
        emu.hook_add(UC_HOOK_CODE, self.insert, begin=ZONE_STUB, end=OWN_STUB)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def string(self, at):
        return bytes(self.emu.mem_read(at, 64)).split(b"\0")[0].decode()

    def lookup(self, emu, *_):
        """The config lookup (EAX the node, EDI the key): the made-up config's node, else 18h zero bytes."""
        key, node = self.string(emu.reg_read(UC_X86_REG_EDI)), emu.reg_read(UC_X86_REG_EAX)
        found = {"server_objects": SERVER_OBJECTS, "respawn_points": RESPAWN_NODE,
                 "victory_items_containers": CONTAINERS_NODE}.get(key, self.fields.get((key, node), CONFIG_VALUE))
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EAX, found)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4)

    def insert(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.inserted.append((emu.reg_read(UC_X86_REG_ECX), self.read(sp + 8)))  # after the return, the project

    def run(self, start, until, sp, regs):
        for reg, value in {**KEPT, **regs}.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(start, until, count=2_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == until, f"stopped at {self.emu.reg_read(UC_X86_REG_EIP):#x}"
        return {reg: self.emu.reg_read(reg) for reg in SAVED}

    def own(self, n):
        """One of the project's own objects, added as its cook adds it (add_server_object)."""
        obj, self.objects = self.objects, self.objects + 0x40
        self.word(obj, OWN_VTABLE)
        sp = STACK - 0x40
        self.word(sp, RETURN)
        for k in range(6):
            self.word(sp + 4 + 4 * k, config(n) + k)
        self.run(ADD, RETURN, sp, {UC_X86_REG_ECX: PROJECT, UC_X86_REG_EAX: obj})
        return obj, tuple(config(n) + k for k in range(6))

    def alloc(self, vtable_at, vtable):
        obj, self.objects = self.objects, self.objects + 0x40
        self.word(obj + vtable_at, vtable)
        return obj

    def rule(self, kind):
        """A rule of `kind`; what it adds (in its step's order) and what destroys it."""
        rule, self.rules = RULES + self.rules * RULE_SIZE, self.rules + 1
        self.word(rule, kind[0])
        self.word(rule + 0x108, kind[1])
        if kind in (RESPAWN_CLIENT, RESPAWN_CORE):
            groups, first = [], rule + POINTS_AT
            for team in range(3):
                count = self.teams.count(team)
                self.word(rule + 0x188 + 4 * team, first)
                self.word(rule + 0x194 + 4 * team, count)
                groups.append([first + i * POINT for i in range(count)])
                first += count * POINT
            for point in sum(groups, []):
                self.word(point, POINT_VTABLE)
                for zone in (0x28, 0x2C):
                    self.word(point + zone, self.alloc(4, ZONE_VTABLE))
            seen = [0, 0, 0]
            points = []
            for team in self.teams:
                points.append(groups[team][seen[team]])
                seen[team] += 1
            inserted = [self.read(point + zone) + 4 for point in points for zone in (0x28, 0x2C)]

            def destroy():
                for point in points:
                    self.word(point + 0x28, 0)
                    self.word(point + 0x2C, 0)
            return rule, points, inserted, destroy
        containers = [self.alloc(4, CONTAINER_VTABLE) for _ in range(self.containers)]
        self.word(rule + 0x130, rule + CONTAINERS_AT)
        for n, container in enumerate(containers):
            self.word(rule + CONTAINERS_AT + 4 * n, container)
        added = [container + 4 for container in containers]

        def destroy():
            for container in containers:
                self.word(container + 4, FREED)
        return rule, added, added, destroy

    def match(self, n, rules, project=PROJECT):
        match = MATCHES + n * 0x1000
        self.word(match + 0x108, match + 0x114)
        for k, rule in enumerate(rules):
            self.word(match + 0x114 + 4 * k, rule)
        self.word(match + 0x10C, match + 0x114 + 4 * len(rules))
        self.word(match + 0x128, project)
        return match

    def ready(self, match):
        """The match's project step from its entry through on_inserted: its registers, or where it faulted."""
        sp = STACK - 0x200
        self.word(sp, RETURN)
        self.word(sp + 4, match)
        self.inserted = []
        try:
            return self.run(STEP, STEP_DONE, sp, {})
        except UcError:
            return self.emu.reg_read(UC_X86_REG_EIP)

    def unload(self, match):
        """pvp_match_core::unload's entry to the instruction after the site (push ebx; mov ebx,[esp+8])."""
        sp = STACK - 0x80
        self.word(sp, RETURN)
        self.word(sp + 4, match)
        return self.run(UNLOAD, UNLOAD_ON, sp, {}), self.read(sp - 4)

    def entries(self):
        first, end = self.read(PROJECT + 0x1C), self.read(PROJECT + 0x20)
        return [(self.read(at + 0x18), tuple(self.read(at + 4 * k) for k in range(6)))
                for at in range(first, end, 0x20)]


def rejoin(data, kinds, teams, containers):
    """Match 1 and match 2 on one project; what each step leaves."""
    game = Game(data, teams, containers)
    own = [game.own(0), game.own(1)]
    old = [game.rule(kind) for kind in kinds]
    first = game.match(0, [rule for rule, *_ in old])
    ready = game.ready(first)
    before = game.entries()
    unload = game.unload(first)
    after = game.entries()
    for *_, destroy in old:
        destroy()
    new = [game.rule(kind) for kind in kinds]
    fault = game.ready(game.match(1, [rule for rule, *_ in new]))
    return dict(own=own, old=sum((added for _, added, _, _ in old), []),
                new=sum((inserted for _, _, inserted, _ in new), []), before=before, after=after,
                ready=ready, unload=unload, fault=fault, inserted=game.inserted)


def untouched(data):
    """Unloads that have nothing to take out: never made ready, another match, no project."""
    game = Game(data, [0, 1], 2)
    own = [game.own(0)]
    rules = [game.rule(RESPAWN_CLIENT)[0], game.rule(GATHER_CLIENT)[0]]
    ready, other = game.match(0, rules), game.match(1, rules)
    seen = [game.entries()]
    game.unload(other)
    seen.append(game.entries())
    game.ready(ready)
    added = game.entries()
    game.unload(other)
    seen.append(game.entries())
    game.unload(ready)
    last = game.entries()
    regs, _ = game.unload(game.match(2, rules, 0))
    return own, seen, added, last, regs


TEAMS = [0, 1] * 10
CASES = [((RESPAWN_CLIENT,), TEAMS, 0, POINT_CRASH),
         ((RESPAWN_CORE,), TEAMS, 0, POINT_CRASH),
         ((RESPAWN_CLIENT,), [2, 0, 1, 2, 0, 2, 1, 2, 0], 0, POINT_CRASH),
         ((GATHER_CLIENT, RESPAWN_CLIENT), TEAMS, 4, CONTAINER_CRASH),
         ((GATHER_CORE, RESPAWN_CORE), TEAMS, 4, CONTAINER_CRASH),
         ((VI_SPAWN_CLIENT, RESPAWN_CLIENT), TEAMS, 3, CONTAINER_CRASH),
         ((VI_SPAWN_CORE, RESPAWN_CORE), TEAMS, 3, CONTAINER_CRASH),
         ((GATHER_CLIENT,), [], 4, CONTAINER_CRASH)]


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    late_join = open(base.late_join_bin(), "rb").read()
    patched, _ = base.build(original, "section", code, None, late_join)

    for kinds, teams, containers, crash in CASES:
        label = f"rules {', '.join(f'{kind[0]:#x}' for kind in kinds)}, teams {teams}, containers {containers}"
        stock, built = rejoin(original, kinds, teams, containers), rejoin(patched, kinds, teams, containers)
        own = [obj for obj, _ in built["own"]]
        added = [obj for obj, _ in built["before"][2:]]
        assert stock["before"] == built["before"] and added == built["old"] \
            and len(added) == len(teams) + containers, \
            f"{label}: the rules' own steps add their points and containers ({built['before']})"
        assert stock["ready"] == built["ready"] and isinstance(built["ready"], dict), \
            f"{label}: the project step returns with the original's stack and registers"
        assert stock["unload"] == built["unload"], f"{label}: the unload's site returns as the original's"
        assert stock["after"] == stock["before"], f"{label}: the original's unload entry takes nothing out"
        assert stock["fault"] == crash, f"{label}: the original reaches match 1's dead object at {crash:#x} " \
            f"(stopped at {stock['fault']})"
        assert built["after"] == built["own"], f"{label}: the build keeps the project's own objects alone, " \
            f"in order, with their configs ({built['after']})"
        assert isinstance(built["fault"], dict), f"{label}: the build's on_inserted returns ({built['fault']:#x})"
        inserted = [obj for obj, _ in built["inserted"]]
        assert built["inserted"][:2] == [(obj, cfg[0]) for obj, cfg in built["own"]], \
            f"{label}: each own object inserted first, once, with its config ({built['inserted'][:2]})"
        assert sorted(inserted[2:]) == sorted(built["new"]) and len(set(inserted)) == len(inserted) \
            and not set(inserted) & set(built["old"]) and not set(inserted[2:]) & set(own), \
            f"{label}: each of match 2's objects inserted once, none of match 1's ({inserted})"

    for exe, name in ((original, "original"), (patched, "build")):
        own, seen, added, last, _ = untouched(exe)
        assert seen[0] == seen[1] == [own[0]] and seen[2] == added and len(added) == 1 + 2 + 2, \
            f"{name}: a match never made ready, or another match, unloads: nothing taken out ({seen})"
        assert last == ([own[0]] if exe is patched else added), \
            f"{name}: the match made ready unloads: {'its objects out' if exe is patched else 'nothing out'} ({last})"
    assert untouched(original)[4] == untouched(patched)[4], "a match without a project: nothing done"

    print("patch 311: rejoins onto one project: the original's on_inserted reaches the old match's destroyed "
          "respawn point (null zones, 0x2F4768) or freed victory-items container (0x2F8756); the build cuts "
          "the project's server objects back at the match's unload to what they were before its rules' "
          "steps (respawn, gather and vi_spawn rules of both classes), the own objects kept in order with "
          "their configs, and on_inserted inserts each object once; a match never made ready, another "
          "match or no project: nothing changes; both sites return with the original's stack and registers")


if __name__ == "__main__":
    main()
