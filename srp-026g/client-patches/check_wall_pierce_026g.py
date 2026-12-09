#!/usr/bin/env python3
"""Patch 317 (wall_pierce): a weapon's bullets weigh a wall's armour as A / (1 + w + r), w its
config's cooked `parameters/srp_wall_pierce` (the rolls 2112-2114; docs/notes/weapon-rolls.md,
"Wall penetration"), r their round's `data/srp_wall_pierce` (patch 342, docs/notes/round-bonuses.md).

    python check_wall_pierce_026g.py <original survarium.exe>

Requires Python `unicorn`. The default build on made-up game objects, beside the original
(check_second_sights_026g.py's harness):

- weapon_core::weapon_core's entry (0x2DF0D0) with a config whose `parameters` has the key or not
  (the config's child stubbed): every register, ESP and the flags the original's;
- try_pierce (0x32D960) from its entry against static geometry (no receiver), a bullet whose +0Ch
  is a weapon's item (weapon + 10h), to the stores of its damage and piercing (0x32DAA6) or its
  `ret 10h`: for walls from glass (A 0) to ground (20) and piercings from 0 to 2, the bullet's
  weapon with w = 0.1, the build stops it exactly when P <= A / 1.1 and keeps k x D and k x P, k
  patch 175's 1 - q^3 (2 - q) of q = (A / 1.1) / P, in single precision as the patch computes
  it; a weapon without the key, with 0, one destroyed since and a bullet of no weapon item are
  patch 175's k of A itself (check_pierce_walls_026g.py's rule), and at the stores every
  general register and ESP are the original's;
- ammo_data::load's entry (0x332440, EAX the config, [esp+4] the data) with a round config whose
  `data` has srp_wall_pierce 0.3 or not, and inventory_item's destructor after its base
  (0x2FFC28, ESI the item): every register, ESP and the flags the original's; then a bullet whose
  +40h is the 0.3 round's data weighs the wall as A / ((1 + w) + 0.3) (with the weapon of w 0.1,
  a weapon without the key, no weapon item), one of a round without the key or whose item is gone
  as its weapon alone.
"""
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ESI

import check_hide_ui_026g as hide
import check_pierce_walls_026g as walls
import check_second_sights_026g as sights
import patch_026g as base

TRY_PIERCE, STORED = 0x32D960, 0x32DAA6
LOADED, LOADED_AFTER = 0x332440, 0x332446        # ammo_data::load's entry, its span
GONE_ITEM, GONE_AFTER = 0x2FFC28, 0x2FFC2D       # inventory_item's destructor after its base
DATA_IN_ITEM = 0x268
BONUS, KEYLESS, ZERO, GONE = (sights.WEAPONS + 0x2000 * n for n in (7, 8, 9, 10))
BULLET, MATERIAL, POINT = sights.DATA + 0xA0000, sights.DATA + 0xA1000, sights.DATA + 0xA2000
ROUNDS = sights.DATA + 0xB0000                    # ammo items, 1000h each
PT, PLAIN_ROUND, PT_GONE = (ROUNDS + 0x1000 * n for n in range(3))
D, W, R = 0.5, 0.1, 0.3
f32 = walls.f32


def k_of(p, a, w=None, r=None):
    """The build's k: patch 175's of the armour the bullet weighs the wall at, A / ((1 + w) + r)."""
    if w is not None or r is not None:
        factor = f32(1 + f32(w or 0))
        if r is not None:
            factor = f32(factor + f32(r))
        a = f32(f32(a) / factor)
    return walls.k_built(p, a)


class Run(sights.Run):
    def made_with(self, weapon, w):
        """The weapon made with a config whose `parameters` holds srp_wall_pierce w (None: no key)."""
        parameters = {} if w is None else {"srp_wall_pierce": self.node(2, struct.unpack("<I", struct.pack("<f", w))[0])}
        config = self.table({"object": self.table({}), "parameters": self.table(parameters)})
        return self.site(sights.MADE, (sights.MADE_AFTER,), {}, {4: struct.pack("<III", weapon, config, 0x77)})

    def round_loaded(self, item, r):
        """An ammo item's data loaded from a config whose `data` holds srp_wall_pierce r (None: no key)."""
        data = {} if r is None else {"srp_wall_pierce": self.node(2, struct.unpack("<I", struct.pack("<f", r))[0])}
        config = self.table({"parameters": self.table({}), "data": self.table(data)})
        return self.site(LOADED, (LOADED_AFTER,), {UC_X86_REG_EAX: config}, {4: struct.pack("<I", item + DATA_IN_ITEM)})

    def item_gone(self, item):
        return self.site(GONE_ITEM, (GONE_AFTER,), {UC_X86_REG_ESI: item}, {8: struct.pack("<I", 1)})

    def pierce(self, p, a, weapon, round_item=0):
        """(pierced, damage, piercing, registers, ESP) after try_pierce of a bullet (D, p) of
        `weapon` (0: none), of the round whose item is `round_item` (0: no data), at a wall of
        armour a."""
        self.emu.mem_write(BULLET, bytes(0x100))
        self.word(BULLET + 0x0C, weapon + 0x10 if weapon else 0)
        self.word(BULLET + 0x40, round_item + DATA_IN_ITEM if round_item else 0)
        self.word(BULLET + 0x4C, MATERIAL)
        self.emu.mem_write(BULLET + 0x70, struct.pack("<2f", D, p))
        self.emu.mem_write(MATERIAL + 0x4C, struct.pack("<f", a))
        frame = {0: struct.pack("<I", hide.SENTINEL), 4: struct.pack("<4I", BULLET, POINT, POINT, 0)}
        stopped, out, esp, _ = self.site(TRY_PIERCE, (STORED, hide.SENTINEL), {UC_X86_REG_EAX: 0}, frame)
        damage, pierce = struct.unpack("<2f", self.read(BULLET + 0x70, 8))
        return stopped == STORED, damage, pierce, out, esp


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

    print("the weapons made (weapon_core 0x2DF0D0)")
    stock, run = Run(original), Run(built)
    for weapon, w in ((BONUS, W), (KEYLESS, None), (ZERO, 0.0), (GONE, W)):
        a, b = stock.made_with(weapon, w), run.made_with(weapon, w)
        report(a == b, f"{weapon:#x} with srp_wall_pierce {w}: every register, ESP and the flags the original's")
    run.site(sights.DESTROYED, (sights.DESTROYED_AFTER,), {}, {4: struct.pack("<I", GONE)})

    print("the rounds loaded (ammo_data::load 0x332440) and an item gone (0x2FFC28)")
    for item, r in ((PT, R), (PLAIN_ROUND, None), (PT_GONE, R)):
        a, b = stock.round_loaded(item, r), run.round_loaded(item, r)
        report(a == b, f"{item:#x} with srp_wall_pierce {r}: every register, ESP and the flags the original's")
    a, b = stock.item_gone(PT_GONE), run.item_gone(PT_GONE)
    report(a == b, "the item gone: every register, ESP and the flags the original's")

    print(f"try_pierce (0x32D960), {len(walls.WALLS)} walls x {len(walls.PIERCES)} piercings")
    for weapon, w, what in ((BONUS, W, f"w {W}"), (KEYLESS, None, "no key"), (ZERO, None, "w 0"),
                            (GONE, None, "a weapon destroyed"), (0, None, "no weapon item")):
        wrong = []
        for a in walls.WALLS:
            for p in walls.PIERCES:
                k = k_of(p, a, w)
                got = run.pierce(p, a, weapon)
                want = (k > 0, f32(k * f32(D)), f32(k * f32(p))) if k > 0 else (False, f32(D), f32(p))
                if got[:3] != want:
                    wrong.append((p, a, got[:3], want))
                if w is None:
                    o = stock.pierce(p, a, weapon)
                    if got[0] and (got[3], got[4]) != (o[3], o[4]) and o[0]:
                        wrong.append((p, a, "registers", got[3], o[3]))
        report(not wrong, f"{what}: through exactly when P > A{' / 1.1' if w else ''}, D and P x patch 175's k"
                          f"{' of A / 1.1' if w else ' of A'}" + (f" ({len(wrong)} wrong: {wrong[:2]})" if wrong else ""))
    for weapon, w, item, r, what in ((BONUS, W, PT, R, f"w {W} and the round's {R}"),
                                     (KEYLESS, None, PT, R, f"no key and the round's {R}"),
                                     (0, None, PT, R, f"no weapon item and the round's {R}"),
                                     (BONUS, W, PLAIN_ROUND, None, f"w {W} and a round without the key"),
                                     (KEYLESS, None, PT_GONE, None, "no key and a round whose item is gone")):
        wrong = []
        for a in walls.WALLS:
            for p in walls.PIERCES:
                k = k_of(p, a, w, r)
                got = run.pierce(p, a, weapon, item)
                want = (k > 0, f32(k * f32(D)), f32(k * f32(p))) if k > 0 else (False, f32(D), f32(p))
                if got[:3] != want:
                    wrong.append((p, a, got[:3], want))
        report(not wrong, f"{what}: A / ((1 + w) + r), D and P x patch 175's k of it"
                          + (f" ({len(wrong)} wrong: {wrong[:2]})" if wrong else ""))
    # what the roll changes: brick at P 0.2 now gets through; concrete at P 0.3 keeps more
    report(run.pierce(0.2, 0.2, BONUS)[0] and not run.pierce(0.2, 0.2, KEYLESS)[0],
           "brick (0.2) at P 0.2: through with w 0.1, stopped without")
    _, more, _, _, _ = run.pierce(0.3, 0.23, BONUS)
    _, less, _, _, _ = run.pierce(0.3, 0.23, KEYLESS)
    report(more > less, f"concrete (0.23) at P 0.3: keeps {more / D:.3f} of D with w 0.1, {less / D:.3f} without")
    # the PT on the VSSK (P 0.7 = stone's armour): through stone only with its round's share
    report(run.pierce(0.7, 0.7, KEYLESS, PT)[0] and not run.pierce(0.7, 0.7, KEYLESS, PLAIN_ROUND)[0],
           "stone (0.7) at P 0.7: through with the round's 0.3, stopped without")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
