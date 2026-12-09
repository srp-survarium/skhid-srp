#!/usr/bin/env python3
"""Patch 342 (rounds): the chamber clip of a weapon whose ammunition is a round with
`data/srp_chamber_time_k` k plays at its speed / k, so the chambering takes k of its time
(docs/notes/round-bonuses.md).

    python check_round_chamber_026g.py <original survarium.exe>

Requires Python `unicorn`. The default build on made-up game objects, beside the original
(check_second_sights_026g.py's harness, its config stubs):

- ammo_data::load's entry (0x332440, EAX the config, [esp+4] the item's data +268h) with a round
  config whose `data` has srp_chamber_time_k 0.75, none, 1 or 0 (refused), and inventory_item's
  destructor after its base (0x2FFC28, ESI the item): every register, ESP and the flags the
  original's;
- weapon_core_chamber_a_round_state::get_weapon_lexeme (0x30E510) from its entry to its call of
  the lexeme's maker (0x30E5AB), apply_modifier (0x2D5AE0) stubbed as speed x (1 + S21), S21 0.1:
  the time scale it passes ([esp+0Ch] there) is the original's / 0.75 in single precision for a
  weapon (+538h) holding the 0.75 round, the original's bit for bit for a round without the key,
  of 1, of 0, one whose item is gone and a weapon without ammunition; every general register and
  ESP the original's.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP, \
    UC_X86_REG_EIP, UC_X86_REG_XMM0

import check_second_sights_026g as sights
import patch_026g as base

LOADED, LOADED_AFTER = 0x332440, 0x332446        # ammo_data::load's entry, its span
GONE_ITEM, GONE_AFTER = 0x2FFC28, 0x2FFC2D       # inventory_item's destructor after its base
LEXEME, MAKE = 0x30E510, 0x30E5AB                # get_weapon_lexeme, its call of 0x31EBD0
APPLY_MODIFIER = 0x2D5AE0                        # (value, k) ret 8; EAX the kit's modifiers, ESI the index
DATA_IN_ITEM, S21 = 0x268, 0.1
STATE, WEAPON, PLAYER = sights.DATA + 0xA0000, sights.DATA + 0xA4000, sights.DATA + 0xA8000
KITS = sights.DATA + 0xAC000
ROUNDS = sights.DATA + 0xB0000                    # ammo items, 1000h each
FAST, PLAIN, ONE, ZERO, GONE = (ROUNDS + 0x1000 * n for n in range(5))
BASE_SPEED, K = 1.3, 0.75


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


class Run(sights.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.hook_add(UC_HOOK_CODE, self.apply_modifier, begin=APPLY_MODIFIER, end=APPLY_MODIFIER)
        self.modifier_index = None
        self.word(STATE + 0x120, WEAPON)
        self.word(STATE + 0x130, STATE + 0x144)
        self.emu.mem_write(STATE + 0x138, struct.pack("<f", BASE_SPEED))
        self.word(WEAPON + 8, PLAYER)
        self.emu.mem_write(PLAYER + 0x115, b"\x01")
        self.word(PLAYER + 0x6B8, KITS)

    def apply_modifier(self, emu, *_):
        """value x (1 + S21), as the game's for a kit whose S21 is 0.1 (k 1)."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.modifier_index = emu.reg_read(UC_X86_REG_ESI)
        value = struct.unpack("<f", bytes(emu.mem_read(sp + 4, 4)))[0]
        emu.reg_write(UC_X86_REG_XMM0, struct.unpack("<I", struct.pack("<f", value * (1 + S21)))[0])
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 12)

    def round_loaded(self, item, k):
        """An ammo item's data loaded from a config whose `data` holds srp_chamber_time_k k (None: no key)."""
        data = {} if k is None else {"srp_chamber_time_k": self.node(2, struct.unpack("<I", struct.pack("<f", k))[0])}
        config = self.table({"parameters": self.table({}), "data": self.table(data)})
        return self.site(LOADED, (LOADED_AFTER,), {UC_X86_REG_EAX: config}, {4: struct.pack("<I", item + DATA_IN_ITEM)})

    def item_gone(self, item):
        return self.site(GONE_ITEM, (GONE_AFTER,), {UC_X86_REG_ESI: item}, {8: struct.pack("<I", 1)})

    def chamber(self, item, aimed=0):
        """(the time scale passed to the lexeme's maker, registers, ESP) for the weapon holding `item`."""
        self.word(WEAPON + 0x538, item)
        self.emu.mem_write(WEAPON + 0x5E8, bytes([aimed]))
        frame = {4: struct.pack("<III", sights.DATA + 0x9F000, 0, 1)}
        _, out, esp, _ = self.site(LEXEME, (MAKE,), {UC_X86_REG_EDI: STATE}, frame)
        assert self.modifier_index == 21, self.modifier_index
        return struct.unpack("<f", bytes(self.emu.mem_read(esp + 0xC, 4)))[0], out, esp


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

    print("the rounds loaded (ammo_data::load 0x332440) and an item gone (0x2FFC28)")
    stock, run = Run(original), Run(built)
    for item, k in ((FAST, K), (PLAIN, None), (ONE, 1.0), (ZERO, 0.0), (GONE, K)):
        a, b = stock.round_loaded(item, k), run.round_loaded(item, k)
        report(a == b, f"{item:#x} with srp_chamber_time_k {k}: every register, ESP and the flags the original's")
    a, b = stock.item_gone(GONE), run.item_gone(GONE)
    report(a == b, "the item gone: every register, ESP and the flags the original's")

    print("the chamber clip's time scale (get_weapon_lexeme 0x30E510 to 0x30E5AB, S21 0.1)")
    for item, what, factor in ((FAST, f"a round of k {K}", K), (PLAIN, "a round without the key", None),
                               (ONE, "a round of k 1", None), (ZERO, "a round of k 0 (refused)", None),
                               (GONE, f"a round of k {K} whose item is gone", None), (0, "no ammunition", None)):
        for aimed in (0, 1):
            (a, a_out, a_esp), (b, b_out, b_esp) = stock.chamber(item, aimed), run.chamber(item, aimed)
            want = f32(a / f32(factor)) if factor else a
            report(b == want and a_out == b_out and a_esp == b_esp,
                   f"{what}{', aimed' if aimed else ''}: {b:.6f} (the original {a:.6f}), registers and ESP the original's")
    report(f32(f32(BASE_SPEED) * (1 + S21)) == stock.chamber(PLAIN)[0], "the original's scale is +138h x (1 + S21)")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
