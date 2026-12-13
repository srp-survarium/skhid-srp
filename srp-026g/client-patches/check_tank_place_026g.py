#!/usr/bin/env python3
"""Run patch 254 (tank_place_026g.asm) in the game's quick-key walk, beside the original.

    python check_tank_place_026g.py <original survarium.exe>

Requires Python `unicorn`. inventory::quick_slot_to_inventory_slot (0x2FE7F0) runs whole on a
made-up inventory for every split of six places between pockets that hold an item and artefact
containers, with the back slot empty, a backpack or an oxygen tank: the build's six keys are the
pockets, then the containers, never the back (docs/notes/quick-slots.md); without a tank they are
the original's. Then the tank's hud cell (hud_cell): update_local_player_state's loop, clear_player's
reset and initialize_match's memset run with patches 254, 256 and 77 at their sites.
"""
import os
import sys
import struct

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EIP, UC_X86_REG_ESP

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


CREATE_SLOT_VALUE, CREATE_OBJECT = 0x239CC0, 0x511700
LOOP, LOOP_BACK = 0x23B792, 0x23B7B9            # update_local_player_state's quick cells, its end replayed
RESET, RESET_BACK = 0x23B5B9, 0x23B5DC          # clear_player's loop clearing the cells, the caches' memset
MATCH, MATCH_BACK = 0x234AB2, 0x234AC1          # initialize_match's memset of the caches


def hud_cell(built):
    """The tank's hud cell (cell 6) through the game's own loop, clear_player's reset and initialize_match,
    the patched update_quick_slot and the Rust hooks at quick_slots.activity: create_slot_value (stubbed)
    gets cell 6 with the tank's description when it changes, once; nothing when it is as drawn; a clear
    when the tank is taken off; again after each reset. Returns the failures."""
    import check_consumable_activity_026g as ca
    from unicorn import UC_HOOK_CODE
    from unicorn.x86_const import UC_X86_REG_EBX, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI
    run = ca.Run(built)
    made = []

    def stub(emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == CREATE_SLOT_VALUE:           # (ui, cell, &description, &value, whole), ret 14h
            made.append((run.read(sp + 8), run.read(run.read(sp + 12), 8)[:7]))
            pops = 0x14
        else:                                      # CreateObject: thiscall (&value, 0, 0, 0), ret 10h
            pops = 0x10
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, run.read(sp))
    for at in (CREATE_SLOT_VALUE, CREATE_OBJECT):
        run.emu.hook_add(UC_HOOK_CODE, stub, begin=at, end=at)
    inv, tank, medkit = ca.INVENTORY, ca.ITEM2, ca.ITEM
    run.word(ca.PLAYER + 0x10C, inv)
    run.emu.mem_write(ca.PLAYER + 0x33C, b"\x01")  # alive
    run.emu.mem_write(inv + 0x10C, bytes(23 * 4))
    run.word(inv + 0x168, 0)
    run.emu.mem_write(inv + 0x16C, b"\0")
    entry = ca.DATA + 0xC000
    run.emu.mem_write(entry, struct.pack("<H", 9))  # scav_oxygen_1
    run.emu.mem_write(tank, bytes(0x300))
    for at, value in ((0, TANK), (0x24C, 1), (0x25C, entry), (0x26C, 30000)):
        run.word(tank + at, value)
    run.emu.mem_write(entry + 0x10, struct.pack("<H", 66))   # bandages
    run.word(medkit + 0x24C, 1)
    run.word(medkit + 0x25C, entry + 0x10)
    run.word(inv + 0x10C + 4 * 13, medkit)          # a medkit in the first pocket: cell 0
    failures = []

    def loop(what, want, activity=(6, 0, 0, 0)):
        """One update: the cells made ((cell, the tank's description)), and the tank cell's activity."""
        made.clear()
        regs = {**hide.GAME, UC_X86_REG_ESI: hide.HUD, UC_X86_REG_EBP: ca.PLAYER, UC_X86_REG_EBX: inv}
        _, sp = run.run(LOOP, (LOOP_BACK,), hide.STACK + 0x9000, regs)
        got = [(cell, description[:2] == b"\x09\0") for cell, description in made]
        shown = [values for _, name, values in run.invokes()
                 if name == "root.set_quick_slot_activity" and values[0] == 6]
        ok = run.stopped == LOOP_BACK and sp == hide.STACK + 0x9000 and got == want \
            and shown == ([activity] if activity else [])
        print(f"  {'ok' if ok else 'FAIL'}  {what}: cells made {got}, {want} wanted; its activity {shown}")
        failures.append(not ok)

    run.word(inv + 0x10C + 4 * 3, tank)
    loop("a tank: the medkit's cell, then the tank's cell 6", [(0, False), (6, True)])
    loop("the same: nothing made again (both caches)", [])
    run.word(tank + 0x26C, 29000)
    loop("its air spent: the tank's cell again", [(6, True)])
    # Patch 180's Oxygen Rush (its end +294h on the holder's stamina clock +6C0h+70h): phase 4, blue
    run.word(tank + 0x294, 60000)
    run.word(ca.PLAYER + 0x6C0 + 0x70, 50000)
    loop("its Oxygen Rush: the cell's activity blue (phase 4)", [], (6, 4, 0, 0))
    run.word(tank + 0x294, 0)
    for pocket in range(14, 19):
        run.word(inv + 0x10C + 4 * pocket, medkit)
    loop("six pockets held: their six cells, the tank's after them", [(cell, False) for cell in range(1, 6)])
    run.word(tank + 0x26C, 28000)
    loop("six pockets held, its air spent: the tank's cell 6", [(6, True)])
    for pocket in range(14, 19):
        run.word(inv + 0x10C + 4 * pocket, 0)
    run.word(inv + 0x10C + 4 * 3, 0)
    loop("the tank taken off: cell 6 cleared", [(6, False)], None)
    loop("off still: nothing", [], None)
    run.word(inv + 0x10C + 4 * 3, tank)
    loop("on again", [(6, True)])
    made.clear()
    run.run(RESET, (RESET_BACK,), hide.STACK + 0x9000, {**hide.GAME, UC_X86_REG_ESI: hide.HUD})
    ok = run.stopped == RESET_BACK and [cell for cell, _ in made] == list(range(7))
    print(f"  {'ok' if ok else 'FAIL'}  clear_player clears cells 0..5 and the tank's: {[c for c, _ in made]}")
    failures.append(not ok)
    loop("after the reset: both drawn again", [(0, False), (6, True)])
    run.run(MATCH, (MATCH_BACK,), hide.STACK + 0x9000, {**hide.GAME, UC_X86_REG_EBP: hide.HUD, UC_X86_REG_ESI: 0})
    failures.append(run.stopped != MATCH_BACK)
    loop("after initialize_match's memset: both drawn again", [(0, False), (6, True)])
    return sum(failures)


CELL_KEY, CELL_KEY_NAMED = 0x239DB3, 0x239DF6    # hud.cell_key and its exit past the binding's lookup


def cell_key(built):
    """create_slot_value's key label (hud.cell_key, hold_keys's handler) over the exe's own binder, its
    keys bound as the defaults bind them (Z the tank's, 3 quick_use_1's): cell 6 is "Use oxygen tank"'s (st_srp_tank_key, its {USE_OXYGEN_TANK}), none once it
    is unbound, never chat's (39h + 6); cell 0 the game's own, quick_use_1's key. Returns the failures."""
    from unicorn.x86_const import UC_X86_REG_EDI
    run = hotkeys.Binder(built)
    game = hide.WORLD + 0x8000
    run.word(game + 0x5344, hide.BINDER)
    run.bind("use_oxygen_tank kZ")
    run.bind("quick_use_1 k3")
    sp = hide.STACK + 0x8000

    def label(cell):
        run.emu.mem_write(sp, bytes(0x40))
        run.run(CELL_KEY, (CELL_KEY_NAMED,), sp, {**hide.GAME, UC_X86_REG_EAX: game, UC_X86_REG_EDI: cell})
        at = run.read(sp + 0x2C)
        return run.stopped, run.text(at) if at else None

    got = [label(6), label(0)]
    run.unbind("use_oxygen_tank")
    got.append(label(6))
    want = [(CELL_KEY_NAMED, b"st_srp_tank_key"), (CELL_KEY_NAMED, b"k3"), (CELL_KEY_NAMED, None)]
    ok = got == want
    print(f"  {'ok' if ok else 'FAIL'}  the cells' key labels: the tank's (Z), quick key 1's (3), "
          f"the tank's unbound: {got}, {want} wanted")
    return not ok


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
    failed += hud_cell(bytes(built))
    failed += cell_key(bytes(built))
    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
