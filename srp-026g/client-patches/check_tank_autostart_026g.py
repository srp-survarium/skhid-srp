#!/usr/bin/env python3
"""Run patch 252 (the oxygen tank switched on at a spawn: rust/patches/src/tank_autostart.rs at the
input builder's end and game_world::on_deactivate; docs/notes/tank-autostart.md) in the default build
on made-up game objects, beside the original.

    python check_tank_autostart_026g.py <original survarium.exe>

Requires Python `unicorn`. check_hud_options_026g.py's harness (the console variables registered by
on_configs_loaded's start, 0x1EA210, patch 83's `srp_tank_autostart` among them, set as a user.cfg
line sets it: its cc_bool's byte) with check_item_hotkeys_026g.py's made-up game world, local player
and kits. The game's own code runs: process_first_person_mode (0x241250 to its `ret 8`) on a handler
whose game world's network client's local player (alive +33Ch, its life's spawn time +328h) holds a
kit, the oxygen pack on the back (oxygen_tank's vtable 0xA1C874, on +268h, air +26Ch), its quick slot
by the game's quick_slot_to_inventory_slot (0x2FE7F0):

- the setting off: the original's mask, also at a new life;
- on: the first input of a life with the tank off and air left is the original's mask for the tank
  slot's quick-use key down (39h + n, bit 14 + n), also over a key the player holds (forward); every
  input after it the same while the tank reads off; none once it reads on, nor after it is off again in
  that life, nor after a death and the same life again (a rollback, a loaded world); a new life (another
  spawn time) presses again;
- a life whose tank is on or empty, a kit with no tank, a replay's network client
  (replay_network_client's vtable 0x9FF344): the original's mask;
- game_world::on_deactivate (0x1F9520 to past its lohook, the other patches' hooks there, then this
  one, order 5): the same spawn time in the next match presses again;
- every run keeps the builder's registers and stack.
"""
import struct
import sys

from unicorn import UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_EDI

import patch_026g as base
import check_hide_ui_026g as hide
import check_blackout_026g as blackout
import check_hud_options_026g as hud
import check_item_hotkeys_026g as hk

TANK, AMOUNT = 0x268, 0x26C                        # oxygen_tank: m_active (u8), m_amount_ms (u32)
ALIVE, SPAWNED = 0x33C, 0x328                      # the player: m_is_alive, m_inserted_time_in_ms
REPLAY_CLIENT_VTABLE = 0x9FF344
DEACTIVATE = 0x1F9520                              # game_world::on_deactivate; its lohook's 5 bytes
FORWARD = 0x0B                                     # the builder's first action (bit 1)
BANDAGES, TANK_ID = 66, 9                          # a pocket's bandages; scav_oxygen_1


class Game(hud.Run):
    """The settings' harness with the item keys' made-up world (check_item_hotkeys_026g.Game)."""

    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(hk.WORLD, 0x10000, UC_PROT_ALL)
        self.emu.mem_map(blackout.WORK, 0x10000, UC_PROT_ALL)

    kit, push, build = hk.Game.kit, hk.Game.push, hk.Game.build

    def life(self, spawned, alive=True, tank=None, replay=False):
        """The local player in the life `spawned`; `tank` (on, air ms) the back's oxygen pack, None none."""
        fixed = {13: BANDAGES}
        if tank is not None:
            fixed[3] = (TANK_ID, hk.OXYGEN_VTABLE, {TANK: ("B", tank[0]), AMOUNT: ("I", tank[1])})
        self.kit(fixed, [])
        self.emu.mem_write(hk.PLAYER + ALIVE, bytes([alive]))
        self.word(hk.PLAYER + SPAWNED, spawned)
        if replay:
            self.word(hk.CLIENT, REPLAY_CLIENT_VTABLE)

    def tank(self, on, amount=30000):
        """The back's tank (the kit's second item) switched, as the game's set_active leaves it."""
        item = hk.ITEMS + 0x800
        self.emu.mem_write(item + TANK, bytes([on]))
        self.word(item + AMOUNT, amount)

    def deactivate(self):
        sp = hide.STACK + 0x8000
        self.word(sp, hide.SENTINEL)
        regs, esp = self.run(DEACTIVATE, (DEACTIVATE + 5, hide.SENTINEL), sp, {**hide.GAME, UC_X86_REG_ECX: hk.GW})
        # its 5 bytes, push ebx / push esi / push edi / mov edi,ecx, done after the chain
        return self.stopped == DEACTIVATE + 5 and esp == sp - 12 and regs[UC_X86_REG_EDI] == hk.GW


def registered(run):
    """configs.start: `srp_tank_autostart`'s cc_bool's value (its byte), None when not registered."""
    before = run.read(hud.language.LIST_HEAD)
    _, _, head = run.start()
    for node in hud.registered(run, head, before):
        if run.text(run.read(node + 0x10)) == b"srp_tank_autostart":
            return hud.console_bool(run, node)[3]
    return None


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    stock, ours = Game(original), Game(built)
    # the quick slots: bandages (pocket 0Dh), the tank (the back, 3): the tank's is quick slot 2
    quick = hk.QUICK_USE + 1
    stock.life(1000, tank=(0, 30000))
    nothing, stock_kept = stock.build()
    press, _ = stock.build([(quick, hk.DOWN)])
    held, _ = stock.build([(quick, hk.HOLD)])
    walk, _ = stock.build([(FORWARD, hk.DOWN)])
    walk_press, _ = stock.build([(FORWARD, hk.DOWN), (quick, hk.DOWN)])
    report(stock_kept and press == held == nothing | 1 << 15 and walk_press == walk | 1 << 15,
           f"the original: the tank's quick key (39h + 1) is bit 15 ({press:#x}), forward {walk:#x}")

    print("srp_tank_autostart (registered by configs.start, patch 83)")
    value = registered(ours)
    report(value is not None and ours.read(value, 1) == b"\0", "srp_tank_autostart registered, off")
    setting = lambda on: ours.emu.mem_write(value, bytes([on]))

    def builds(steps):
        """[(what, life args or None, tank switch or None, events, the original's mask)]: each build's mask
        against the want, the registers and stack kept."""
        for what, life, switch, events, want in steps:
            if life is not None:
                ours.life(*life[:1], **life[1])
            if switch is not None:
                ours.tank(*switch)
            mask, kept = ours.build(events)
            report(kept and mask == want, f"{what}: {mask:#x} (want {want:#x})")

    print("the input (process_first_person_mode 0x241250, its end's chain: patch 252, 206, 149, then 78's chord)")
    builds([("off: a new life with the tank off", (1000, {"tank": (0, 30000)}), None, [], nothing)])
    setting(1)
    builds([
        ("on: the same life (unticked at its first input): not that life", None, None, [], nothing),
        ("a new life (spawn 9000), the tank off with air: the quick key down", (9000, {"tank": (0, 30000)}), None, [], press),
        ("its next input, the tank still off: held", None, None, [], press),
        ("held over a key the player holds (forward)", None, None, [(FORWARD, hk.DOWN)], walk_press),
        ("the tank on: released", None, (1, 29950), [], nothing),
        ("the tank off again in that life (the player's key): nothing", None, (0, 29000), [], nothing),
        ("dead", (9000, {"alive": False, "tank": (0, 29000)}), None, [], nothing),
        ("the same life again (a rollback, a loaded world): nothing", (9000, {"tank": (0, 29000)}), None, [], nothing),
        ("a new life (spawn 17250): the quick key down", (17250, {"tank": (0, 30000)}), None, [], press),
        ("dead while pressing", (17250, {"alive": False, "tank": (0, 30000)}), None, [], nothing),
        ("that life again: nothing", (17250, {"tank": (0, 30000)}), None, [], nothing),
        ("a new life with the tank on: nothing", (25000, {"tank": (1, 30000)}), None, [], nothing),
        ("a new life with the tank empty: nothing", (33000, {"tank": (0, 0)}), None, [], nothing),
        ("a new life with no tank: nothing", (41000, {}), None, [], nothing),
        ("a replay's network client: nothing", (49000, {"tank": (0, 30000), "replay": True}), None, [], nothing),
    ])
    print("game_world::on_deactivate (0x1F9520): the match left")
    builds([("a life, pressed then on", (1000, {"tank": (0, 30000)}), None, [], press),
            ("on", None, (1, 29950), [], nothing)])
    ran = ours.deactivate()
    report(ran, f"on_deactivate's chain ran to past its hook, its own first instructions done (stopped at {ours.stopped or 0:#x})")
    builds([("the next match, the same spawn time: the quick key down", (1000, {"tank": (0, 30000)}), None, [], press)])

    print("FAIL" if failed else "pass")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
