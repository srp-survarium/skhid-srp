#!/usr/bin/env python3
"""Patch 317 (wall_pierce): a weapon's bullets weigh a wall's armour as A / (1 + w), w its
config's cooked `parameters/srp_wall_pierce` (the rolls 2112-2114; docs/notes/weapon-rolls.md,
"Wall penetration").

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
  general register and ESP are the original's.
"""
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX

import check_hide_ui_026g as hide
import check_pierce_walls_026g as walls
import check_second_sights_026g as sights
import patch_026g as base

TRY_PIERCE, STORED = 0x32D960, 0x32DAA6
BONUS, KEYLESS, ZERO, GONE = (sights.WEAPONS + 0x2000 * n for n in (7, 8, 9, 10))
BULLET, MATERIAL, POINT = sights.DATA + 0xA0000, sights.DATA + 0xA1000, sights.DATA + 0xA2000
D, W = 0.5, 0.1
f32 = walls.f32


def k_of(p, a, w=None):
    """The build's k: patch 175's of the armour the weapon weighs the wall at."""
    if w is not None:
        a = f32(f32(a) / f32(1 + f32(w)))
    return walls.k_built(p, a)


class Run(sights.Run):
    def made_with(self, weapon, w):
        """The weapon made with a config whose `parameters` holds srp_wall_pierce w (None: no key)."""
        parameters = {} if w is None else {"srp_wall_pierce": self.node(2, struct.unpack("<I", struct.pack("<f", w))[0])}
        config = self.table({"object": self.table({}), "parameters": self.table(parameters)})
        return self.site(sights.MADE, (sights.MADE_AFTER,), {}, {4: struct.pack("<III", weapon, config, 0x77)})

    def pierce(self, p, a, weapon):
        """(pierced, damage, piercing, registers, ESP) after try_pierce of a bullet (D, p) of
        `weapon` (0: none) at a wall of armour a."""
        self.emu.mem_write(BULLET, bytes(0x100))
        self.word(BULLET + 0x0C, weapon + 0x10 if weapon else 0)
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
    # what the roll changes: brick at P 0.2 now gets through; concrete at P 0.3 keeps more
    report(run.pierce(0.2, 0.2, BONUS)[0] and not run.pierce(0.2, 0.2, KEYLESS)[0],
           "brick (0.2) at P 0.2: through with w 0.1, stopped without")
    _, more, _, _, _ = run.pierce(0.3, 0.23, BONUS)
    _, less, _, _, _ = run.pierce(0.3, 0.23, KEYLESS)
    report(more > less, f"concrete (0.23) at P 0.3: keeps {more / D:.3f} of D with w 0.1, {less / D:.3f} without")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
