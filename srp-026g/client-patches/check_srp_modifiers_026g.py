#!/usr/bin/env python3
"""Run patch 229, srp's own player modifiers (rust/patches/src/srp_modifiers.rs, vostok/srp_modifiers.rs;
../docs/notes/srp-modifiers.md), through a kit's life in the default build beside the original exe.

    python check_srp_modifiers_026g.py <original survarium.exe>

Requires Python `unicorn`. A made-up player (check_movement_bonuses_026g.py's: two kits of 68 floats and
node lists, its speed tables) and items made from configs at the constructors' entries (armor::armor
0x33EAA0, booster::booster 0x33F690: patch 229's reads), destroyed at their destructors' entries
(0x33EFE0, 0x33F850), linked by the game's own add_modifiers (0x33F3A0, 0x33F990), and every place the
game empties a kit's lists run as the game's code: base_player::initialize's (0x2DACD7, a spawn and a
respawn), base_player::deserialize's (0x2DB753, a world load: a rollback), base_player::reset_kit's
(0x2DBEEE), profile_kit_record's constructor (0x2F7BB0) and player_profile::copy_kit (0x284EA0). After
each step, in both exes:

- the game's own lists give the original's sums (getter 0x2D5AE0 on list 4, an armour's native node);
- the build's kit value is what the items linked into the current kit since its lists were last emptied
  carry (read where patch 228 reads it: a crouch state's speed in base_player::movement_speed, 1 + the
  crouch-walk speed), the original's speed without it: a respawn and a world load count each item once,
  a kit change counts the new kit's, a destroyed item nothing, an item without srp modifiers nothing.
"""
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI

import check_movement_bonuses_026g as movement
import patch_026g as base
from check_movement_bonuses_026g import (CROUCH, DATA, INVENTORY, MOVEMENT, PLAYER, PROFILE, Run, bits,
                                         config_bytes, expected)

BOOSTER_MADE = (0x33F690, 0x33F696)
ARMOUR_UNMADE, BOOSTER_UNMADE = (0x33EFE0, 0x33EFE5), (0x33F850, 0x33F855)
BOOSTER_ADD = 0x33F990
SPAWN, LOAD, RESET = (0x2DACD7, 0x2DAD16, UC_X86_REG_ESI), (0x2DB753, 0x2DB796, UC_X86_REG_EBX), \
    (0x2DBEEE, 0x2DBF29, UC_X86_REG_ESI)
KIT_RECORD, COPY_KIT = 0x2F7BB0, 0x284EA0
CROUCHING = (movement.FORWARD, 1, 1, False, 6)                 # direction, posture, mode, aimed; the state
ITEMS = DATA + 0x50000                                         # 1000h an item, its nodes at +900h, config +C00h


def kit_block(kit):
    return PROFILE + 0xF4 + kit * 0x704


class Life(Run):
    def __init__(self, data):
        super().__init__(data, (), {})
        for index in range(68):
            self.emu.mem_write(kit_block(1) + 0x120 + index * 0x14, b"\1")
        self.kind = {}

    def item(self, n, kind, parameters, nodes=()):
        """Item n made from a config of `parameters`, held by the player's inventory, with its native nodes."""
        at = ITEMS + n * 0x1000
        self.emu.mem_write(at, bytes(0x1000))
        self.word(at + 0x250, INVENTORY)
        for i, (index, value) in enumerate(nodes):
            self.emu.mem_write(at + 0x900 + 0x10 * i, struct.pack("<IIIf", 0, 0, index, value))
        nodes_at, count_at = (0x838, 0x83C) if kind == "armour" else (0x268, 0x26C)
        self.word(at + nodes_at, at + 0x900)
        self.word(at + count_at, len(nodes))
        if kind == "armour":
            self.made(at, parameters, at + 0xC00)
        else:
            self.emu.mem_write(at + 0xC00, config_bytes({"parameters": parameters}, at + 0xC00))
            self.call(BOOSTER_MADE[0], (), {UC_X86_REG_EDI: at, UC_X86_REG_EAX: at + 0xC00}, BOOSTER_MADE[1])
        self.kind[n] = kind
        return at

    def unmade(self, n):
        span = ARMOUR_UNMADE if self.kind[n] == "armour" else BOOSTER_UNMADE
        self.call(span[0], (), {UC_X86_REG_ECX: ITEMS + n * 0x1000}, span[1])

    def linked(self, n):
        add = movement.ADD_MODIFIERS if self.kind[n] == "armour" else BOOSTER_ADD
        self.call(add, (), {UC_X86_REG_EDI: ITEMS + n * 0x1000})

    def emptied(self, place):
        start, end, register = place
        self.call(start, (), {register: PLAYER, UC_X86_REG_EDI: 0}, end)   # reset_kit's loop writes EDI's 0

    def kit(self, kit):
        self.emu.mem_write(PLAYER + 0x115, bytes([kit]))

    def record_made(self, kit):
        self.call(KIT_RECORD, (), {UC_X86_REG_ECX: PROFILE + 0x58 + kit * 0x704})

    def record_copied(self, kit, source):
        self.call(COPY_KIT, (PROFILE + 0x58 + source * 0x704,), {UC_X86_REG_EAX: PROFILE + 0x58 + kit * 0x704})

    def native(self, kit):
        """The game's own sum of list 4 in `kit`: the getter's 1 x max(0, 1 + S4)."""
        return self.call(movement.GETTER, (bits(1.0), bits(1.0)), {UC_X86_REG_EAX: kit_block(kit), UC_X86_REG_ESI: MOVEMENT})

    def crouching(self):
        direction, posture, mode, aimed, _ = CROUCHING
        return self.speed(direction, posture, mode, aimed)[0]


class Model:
    """What the kits' items carry: every item's srp crouch speed and native movement node, and the kit
    whose lists the game linked it into since they were last emptied."""

    def __init__(self):
        self.items, self.kit, self.current = {}, {}, 0

    def made(self, n, crouch, movement_node):
        self.items[n] = (crouch, movement_node)
        self.kit.pop(n, None)

    def linked(self, n):
        self.kit[n] = self.current

    def emptied(self, kit):
        self.kit = {n: k for n, k in self.kit.items() if k != kit}

    def unmade(self, n):
        self.items.pop(n)
        self.kit.pop(n, None)

    def sums(self, kit):
        linked = [self.items[n] for n, k in self.kit.items() if k == kit and n in self.items]
        return sum(c for c, _ in linked), sum(m for _, m in linked)


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, build, model = Life(original), Life(bytes(built)), Model()
    failed = 0

    def both(f):
        f(stock)
        f(build)

    def check(step):
        nonlocal failed
        crouch, node = model.sums(model.current)
        natives = (stock.native(model.current), build.native(model.current))
        want_native = max(0.0, 1.0 + node)
        _, _, _, aimed, state = CROUCHING
        want = (expected(state, aimed, {MOVEMENT: node}, False), expected(state, aimed, {MOVEMENT: node, CROUCH: crouch}, True))
        speeds = (stock.crouching(), build.crouching())
        ok = all(abs(n - want_native) < 1e-5 for n in natives) and all(abs(s - w) < 1e-5 for s, w in zip(speeds, want))
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {step}: kit {model.current}, crouch +{crouch:.2f}, list 4 {want_native:.2f}"
              + ("" if ok else f"\n      natives {natives}, speeds {speeds}, want {want}"))

    def made(n, kind, crouch, node=0.0, mark=0.0):
        parameters = {CROUCH: crouch} if crouch else {}
        if mark:
            parameters["srp_artefact_wear_modifier"] = mark
        nodes = ((MOVEMENT, node),) if node else ()
        both(lambda life: life.item(n, kind, parameters, nodes))
        model.made(n, crouch, node)

    def linked(*items):
        for n in items:
            both(lambda life: life.linked(n))
            model.linked(n)

    def emptied(place):
        both(lambda life: life.emptied(place))
        model.emptied(model.current)

    def switch(kit):
        both(lambda life: life.kit(kit))
        model.current = kit

    made(1, "armour", 0.12, node=0.05)                        # trousers: crouch +12 %, a movement node
    made(2, "booster", 0.04, mark=1.0)                        # a booster with two srp modifiers
    made(3, "armour", 0.06)                                   # other trousers, for kit 1
    made(4, "armour", 0.0, node=0.03)                         # a piece without srp modifiers
    check("made, nothing linked")
    emptied(SPAWN); linked(1, 2, 4)
    check("the spawn links the kit's items")
    emptied(SPAWN); linked(1, 2, 4)
    check("a respawn counts each item once")
    emptied(SPAWN); linked(1, 4)
    check("a respawn without the booster")
    emptied(LOAD); linked(1, 2, 4)
    check("a world load (a rollback) counts each item once")
    emptied(LOAD); linked(2, 4)
    check("a world load to a moment without the trousers")
    emptied(RESET)
    check("reset_kit empties the kit")
    emptied(SPAWN); linked(1, 2, 4)
    switch(1); emptied(SPAWN); linked(3)
    check("a kit change counts the new kit's items, the old kit's links kept")
    switch(0)
    check("back on kit 0 before its spawn: its lists as they were")
    emptied(SPAWN); linked(1, 2)
    check("kit 0 spawned again")
    both(lambda life: life.unmade(2)); model.unmade(2)
    check("a destroyed booster counts nowhere")
    made(2, "booster", 0.0)
    linked(2)
    check("a new item at its address, without srp modifiers")
    both(lambda life: life.record_made(0)); model.emptied(0)
    check("a kit record made over kit 0")
    linked(1)
    check("linked into the new record")
    both(lambda life: life.record_copied(0, 1)); model.emptied(0)
    check("kit 1 copied over kit 0")
    both(lambda life: life.unmade(1)); model.unmade(1)
    made(1, "armour", 0.08)
    emptied(LOAD); linked(1, 4)
    check("a world load after the trousers were made again")
    if failed:
        raise SystemExit(f"patch 229: {failed} failed")
    print("patch 229: a kit's srp modifiers are what the items linked into its lists carry, through spawns, respawns, "
          "world loads, resets, kit changes, records made and copied and items destroyed; the game's own lists as the original's")


if __name__ == "__main__":
    main()
