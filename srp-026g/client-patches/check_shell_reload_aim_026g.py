#!/usr/bin/env python3
"""Run patch 272 (an aim held since a round-by-round reload began does not end it:
rust/patches/src/shell_reload_aim.rs at the input builder's end; client_patch.md section 3.125) in the
default build on made-up game objects, beside the original.

    python check_shell_reload_aim_026g.py <original survarium.exe>

Requires Python `unicorn`. check_item_hotkeys_026g.py's made-up game world and local player, whose held
object (+128h) is a made-up client weapon (vtable 0xA04174) in a state (+330h) of
weapon_core_shotgun_reload_state's vtable 0xA1C0B8, or of a magazine reload's (0xA14D14):

- the original's reader: weapon_core_shotgun_reload_state's one_round -> finish predicate (0x339DE0, the
  game's own code) ends the reload with the user's input aiming (bit 80h, 0x339EE0) or firing (20h,
  0x339EA0) once the gun holds a round, and goes on with no round in or no bit;
- the original's input (process_first_person_mode 0x241250 to its `ret 8`): wpn_aim held (28h, an event
  of the frame) and wpn_aim_toggle on (29h, in the handler's held actions +2A8h) both set bit 80h: the
  toggle is the same level as the held key;
- the build: aim held (or toggled on) into a round-by-round reload: bit 80h taken out of every input until
  the aim goes off or the reload ends; let go and pressed again, or toggled off and on, in the reload: the
  original's mask; a reload begun unaimed, then an aim: the original's; the reload's end with the aim
  still held: the original's (he aims again); a magazine reload, no gun, a dead player: the original's;
  every other bit the original's; every run keeps the builder's registers and stack.
"""
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX

import patch_026g as base
import check_hide_ui_026g as hide
import check_item_hotkeys_026g as hk

FINISH = 0x339DE0                                  # weapon_core_shotgun_reload_state's finish predicate (thiscall, ret)
SHOTGUN_RELOAD, MAGAZINE_RELOAD = 0xA1C0B8, 0xA14D14   # the round-by-round reload's vtable; state 303's
WEAPON_VTABLE = 0xA04174                           # the client weapon
WEAPON, STATE = hk.WORLD + 0x8000, hk.WORLD + 0x9000
STACK_ITEM, STACK_ENTRY = hk.WORLD + 0xA000, hk.WORLD + 0xA400
HELD_OBJECT, ALIVE = 0x128, 0x33C                  # the player's held object; m_is_alive
ACTIONS = 0x330                                    # the player's input's actions
AIM, AIM_TOGGLE, FORWARD = 0x28, 0x29, 0x0B
AIM_BIT, FIRE_BIT = 0x80, 0x20


class Game(hk.Game):
    def hands(self, state=SHOTGUN_RELOAD, gun=True, alive=True):
        """The local player: alive or not, a gun in his hands or none, its state's vtable `state`."""
        self.kit({}, [])
        self.emu.mem_write(hk.PLAYER + ALIVE, bytes([alive]))
        self.word(hk.PLAYER + HELD_OBJECT, WEAPON if gun else 0)
        self.word(WEAPON, WEAPON_VTABLE)
        self.word(WEAPON + 0x330, STATE)
        self.word(STATE, state)

    def finish(self, loaded, actions, capacity=6, stack=24):
        """The original's one_round -> finish predicate on a gun with `loaded` of `capacity` rounds, a
        stack of `stack`, its user's input `actions`."""
        self.word(STATE + 0x120, WEAPON)
        self.word(WEAPON + 8, hk.PLAYER)
        self.emu.mem_write(WEAPON + 0x5E4, bytes([capacity, loaded]))
        self.emu.mem_write(WEAPON + 0x5F1, b"\0")
        self.word(WEAPON + 0x538, STACK_ITEM)
        self.word(STACK_ITEM + 0xD0, 1)                # a reference, so the release frees nothing
        self.word(STACK_ITEM + 0x25C, STACK_ENTRY)
        self.emu.mem_write(STACK_ENTRY + 0x22A, b"\1")  # a stack: its count is +260h
        self.emu.mem_write(STACK_ITEM + 0x260, struct.pack("<H", stack))
        self.word(hk.PLAYER + ACTIONS, actions)
        sp = hide.STACK + 0x8000
        self.word(sp, hide.SENTINEL)
        _, esp = self.run(FINISH, (hide.SENTINEL,), sp, {**hide.GAME, UC_X86_REG_ECX: STATE})
        assert self.stopped == hide.SENTINEL and esp == sp + 4, hex(self.stopped or 0)
        return self.emu.reg_read(UC_X86_REG_EAX) & 0xFF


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

    print("the original's finish predicate (0x339DE0): ends the reload once a round is in, with aim or fire")
    stock.hands()
    for what, loaded, actions, want, more in (
            ("aim, no round in yet (an empty gun's reload)", 0, AIM_BIT, 0, {}),
            ("aim, one round in", 1, AIM_BIT, 1, {}),
            ("aim and forward, three in", 3, AIM_BIT | 1, 1, {}),
            ("fire, one round in", 1, FIRE_BIT, 1, {}),
            ("no aim, no fire, one round in", 1, 1, 0, {}),
            ("the magazine full", 6, 0, 1, {}),
            ("the stack empty", 2, 0, 1, {"stack": 0})):
        got = stock.finish(loaded, actions, **more)
        report(got == want, f"{what}: {got} (want {want})")

    print("the original's input: the held key and the toggle are the same bit")
    stock.hands()
    nothing, kept = stock.build()
    held, kept_held = stock.build([(AIM, hk.HOLD)])
    pressed, _ = stock.build([(AIM, hk.DOWN)])
    toggled, kept_toggled = stock.build(held=[AIM_TOGGLE])
    walk_held, _ = stock.build([(AIM, hk.HOLD), (FORWARD, hk.HOLD)])
    walk, _ = stock.build([(FORWARD, hk.HOLD)])
    report(kept and kept_held and kept_toggled and held == pressed == toggled == nothing | AIM_BIT
           and walk_held == walk | AIM_BIT,
           f"wpn_aim held {held:#x}, pressed {pressed:#x}, wpn_aim_toggle on {toggled:#x}, none {nothing:#x}")

    def builds(steps):
        """[(what, hands args or None, events, held actions, the original's mask)]: each build's mask."""
        for what, hands, events, toggle, want in steps:
            if hands is not None:
                ours.hands(**hands)
            mask, regs_kept = ours.build(events, held=toggle)
            report(regs_kept and mask == want, f"{what}: {mask:#x} (want {want:#x})")

    reload, magazine = {}, {"state": MAGAZINE_RELOAD}
    HOLD, DOWN = [(AIM, hk.HOLD)], [(AIM, hk.DOWN)]
    print("the build (process_first_person_mode, its end's chain: patches 256, 252, 206, 149, 78, then 272)")
    builds([
        ("not reloading (a magazine reload), aim held", magazine, HOLD, (), held),
        ("a round-by-round reload begins, aim held into it: no aim", reload, HOLD, (), nothing),
        ("still held", None, HOLD, (), nothing),
        ("held, walking: the walk sent", None, HOLD + [(FORWARD, hk.HOLD)], (), walk),
        ("let go", None, [], (), nothing),
        ("pressed again in the reload: aim (the reload ends after its round)", None, DOWN, (), pressed),
        ("held", None, HOLD, (), held),
        ("the reload over, still held: aim", magazine, HOLD, (), held),
        ("the next reload, held into it: no aim", reload, HOLD, (), nothing),
        ("the reload over: aim", {"state": 0}, HOLD, (), held),
        ("a reload, the toggle on into it: no aim", reload, [], [AIM_TOGGLE], nothing),
        ("still on", None, [], [AIM_TOGGLE], nothing),
        ("toggled off", None, [], (), nothing),
        ("toggled on again in the reload: aim", None, [], [AIM_TOGGLE], toggled),
        ("not reloading", magazine, [], (), nothing),
        ("a reload begun unaimed", reload, [], (), nothing),
        ("then an aim pressed: aim", None, DOWN, (), pressed),
        ("held: aim", None, HOLD, (), held),
        ("no gun in the hands, aim held", {"gun": False}, HOLD, (), held),
        ("a dead player's reload, aim held", {"alive": False}, HOLD, (), held),
    ])

    print("FAIL" if failed else "pass")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
