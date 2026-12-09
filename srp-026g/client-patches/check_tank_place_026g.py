#!/usr/bin/env python3
"""Run patch 254 (tank_place_026g.asm) in the game's quick-key walk, beside the original.

    python check_tank_place_026g.py <original survarium.exe>

Requires Python `unicorn`. inventory::quick_slot_to_inventory_slot (0x2FE7F0) runs whole on a
made-up inventory for every split of six places between pockets that hold an item and artefact
containers, with the back slot empty, a backpack or an oxygen tank: the build's six keys are the
pockets, then the containers, never the back (docs/notes/quick-slots.md); without a tank they are
the original's.
"""
import os
import sys

from unicorn.x86_const import UC_X86_REG_EAX

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base
import check_item_hotkeys_026g as hotkeys
import check_hide_ui_026g as hide

SITES = {0x2FE82E: "tank_place_count_item"}
TANK, ARMOR = 0xA1C874, 0xA1C944             # oxygen_tank's vtable (ctor 0x33E029), armor's (0x33EAC9)
NONE = 23                                    # the walk's answer past its places


def walk(game, fixed, containers):
    """The six keys' slots of the kit."""
    game.kit(fixed, containers)
    slots = []
    for key in range(6):
        sp = hide.STACK + 0x8000
        game.word(sp, hide.SENTINEL)
        game.word(sp + 4, hotkeys.INVENTORY)
        game.word(sp + 8, key)
        regs, _ = game.run(0x2FE7F0, (hide.SENTINEL,), sp, hide.GAME)
        slots.append(regs[UC_X86_REG_EAX])
    return slots


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    late = open(base.late_join_bin(), "rb").read()
    built, _ = base.build(original, "section", code, None, late)
    hooks = {h[0]: h[2] for h in base.RUST_HOOKS if h[2].startswith("tank_place_")}
    if hooks != SITES:
        sys.exit(f"the build hooks {[(hex(v), s) for v, s in hooks.items()]}, not the site")
    stock, patched = hotkeys.Game(original), hotkeys.Game(bytes(built))
    first = (hotkeys.CONTAINERS - hotkeys.INVENTORY - 0x10C) // 4
    failed = cases = 0
    # a backpack is armour: no quick kind (+24Ch 0, armor::armor 0x33EAB5)
    backpack = (9, ARMOR, {0x24C: ("I", 0)})
    for back, name in ((None, "nothing"), (backpack, "a backpack"), ((9, TANK), "an oxygen tank")):
        for pockets in range(7):
            for containers in range(7 - pockets):
                cases += 1
                fixed = {13 + i: 66 for i in range(pockets)}
                if back:
                    fixed[3] = back
                want = list(range(13, 13 + pockets)) + list(range(first, first + containers))
                want += [NONE] * (6 - len(want))
                built_keys = walk(patched, fixed, [None] * containers)
                stock_keys = walk(stock, fixed, [None] * containers)
                if built_keys != want or (back != (9, TANK) and stock_keys != want):
                    failed += 1
                    print(f"  FAIL  {name}, {pockets} pockets, {containers} containers: the build {built_keys}, "
                          f"the original {stock_keys}, {want} wanted")
    print(f"  {'ok' if not failed else 'FAIL'}  {cases} kits: the six keys the pockets then the containers, "
          f"never the back; without a tank the original's")
    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
