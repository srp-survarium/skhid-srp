# Sight alignment: the 9A-91's Cobra dot at the screen's centre (2026-11-05)

The owner's report: the 9A-91's collimator is off when aimed ("the problem is from retail"). Tool
`scripts/sight-alignment/` (README there), edit list `scripts/content-edit/sight-alignment-1.json`.
Context: [weapon_scopes.md](weapon_scopes.md).

- **Where the bullets go:** the screen's centre (weapon_scopes.md). A collimator is aligned when
  its dot is there.
- **The aimed view** (retail `weapon::calculate_aim_alignment` 0x244D40 -> `calculate_locator`
  0x243BC0, `model.py`; `check_engine.py` compares it with the exe under Unicorn): the camera is the
  weapon model's `aim` locator on its bone, `translate(0, 0, aim_offset) * rotate_y(pi) * locator *
  bone`. The gun's mesh and `scope_point` hang on the `offset` bone, which the weapon's item idle
  clip poses against the aim's root bone: the identity on most guns, turned and moved on the 9A-91
  (8.8 mm aside, 21.4 mm up, -0.0148 rad about x), the Val, Vepr, SR-2M, UMP45 and others.
- **The fault, in retail's data:** 0.29a3's Cobra model for the 9A-91 (base patch 19 shipped it as
  it was) keeps the iron sights' eye turn (+0.009 rad) where the idle pose turns the gun -0.0148: the
  dot shows 14.5 px above the centre at 720 lines.
- **The fix:** that model's `aim` looks along the optic's own axis (its posed frame at
  `scope_point`: rotation (-0.01476, 0, -0.00607)), moved 3.8 mm down and 0.5 mm aside onto the dot's
  line, as the reference variants' unturned eyes do; nothing else changes, the model edited in place
  (only the Cobra variant names it). Made by `align.py plan` and `export`, cut to that one entry.
  Checked in the game by the owner (2026-11-05): centred.
- **Known, left alone by the owner's choice** (2026-11-05: "others I don't care about, they seemed
  to be fine either way"): `align.py plan` finds 23 more collimator models further than 1.5 px
  (about half the dot) off, px at 1280x720 (right, up):

  | pair | offset |
  |---|---|
  | Ash-12 + CompM4 / EOTech | -0.1, +9.7 / +9.8 |
  | UMP45 + EOTech | +0.9, -9.3 |
  | Vepr (+ premium) + Cobra | +0.5, +6.7 |
  | Val + Cobra | -0.3, +5.8 |
  | Kiparis (+ premium) + Docter | 0.0, +5.5 |
  | Fort-17 + DeltaPoint | -0.5, +5.2 |
  | SR-2M + CompM4 / EOTech | +0.5, +5.0 |
  | Vityaz (+ premium) + CompM4 / Cobra / EOTech | 0.0, +3.0 to +3.2 |
  | Remington 870 + CompM4 / Docter | -2.2 / -1.8, -1.9 |
  | Benelli M4 + CompM4 / Docter / EOTech | 0.0, +2.2 to +2.3 |
  | Saiga-12 (+ premium) + Cobra | +0.2, +2.3 |
  | Valmet + CompM4 / EOTech | -0.5, +2.2 |
  | Kriss Vector, its own Walther | -0.6, -2.2 |

  Within 1.5 px: the AK family (1 px), the IZh-27, SR-3M, VZ.58, UMP45 + CompM4, Magnum. Not
  measured: the EOTech 552 on the HK416 and MSBS (an emissive ring, no dot mesh). Optical scopes
  are #958's.

## Every sight on revision 93 (2026-12-12)

The owner: every weapon and scope whose reticle is off the screen's centre fixed. `align.py survey`
(README there) puts every sight players can look through through the game's own alignment, on the
players' files of revision 93: 2,639 module sights (2,555 scopes, 84 second sights, every gun and own
camouflage of the modules table, as patch 161 writes their eye and frame) and the guns' own optics on
all 56 bodies they are drawn on.

- **#958's fault is gone.** Its 15 variants (the AK family's ACOG TA31, PSO-1 and ELCAN, the Ash-12's,
  the Saiga's PSO-1: 10 px at x4, 16 px at x6) were retired with every scope variant (revision 69,
  [attachments-scopes.md](attachments-scopes.md)); a fitted scope is a module whose eye is its own `aim`
  on its line. All 2,639 module sights: 0.00 px. The Elcan Specter DR's lens and outer ring stand 0.12 mm
  aside its line (2.3 px by the lens, 3.4 px on the SKS family), but its crosshair and dot stand on it
  (its reticle's geometry: the arms symmetric about x = 0, the dot at 0): left as 0.69d0 has it.
- **Off, and moved** (px at 720 lines, right / up, at the optic's own projection):

  | gun (bodies) | own optic | before | after |
  |---|---|---|---|
  | Kriss Vector (whole, bare, St Patrick's Day 2018) | Walther Competition II, x1.25 | -0.6 / -2.2 | 0.0 / 0.0 |
  | Remington 700, its premium copy, Summer 2017 (whole, bare) | Leupold, x4 | 0.0 / -2.7 | 0.0 / 0.0 |

  The remodels' `aim` (`sight-alignment-1.json`) moved across its line onto the reticle: the Kriss's
  0.58 mm down and 0.15 mm aside, the Remington's 0.13 mm down; its turn and everything else kept.
- **Within 1.5 px, left:** SVD's PSO-1 0.9 px right, HK416's EOTech 0.6, VSS's PSO-1 0.7, MSBS 0.2;
  P90, VSK-94, VSSK and SV-98 under 0.05.
- **To see in the game:** the Kriss Vector and the Remington 700 aimed with nothing fitted (the dot and
  the crosshair on the centre), and with only a muzzle device (the bare body).

## AKM iron sights (#4197, 2026-12-17)

The AKM's rear sight hid the front post in the owner's revision 101 screenshot. With the AK
item idle posed by `model.py`, the floor of the rear notch projects 10.4 px above screen centre
and the post tip only 0.87 px above it (1440 lines, 32.5° weapon FOV, sight distance 0).

The `akmn_s` surface gives the centres of the rear notch at its rim and the front post at its tip.
In the frame of the aim bone they are (-0.331, 96.077, -195.888) and (-0.331, 91.680, -575.296) mm.
The line through the two gives the new `aim` at its original z of 66 mm, x = -0.331 mm,
y = 99.111 mm and pitch = 0.011587 radians. The tip now lines up with the rim at the centre,
with the notch floor 13.35 px below. The sight distance slider moves the eye along that line.
Patch 161 still replaces the eye for fitted optics. The barrel, stats and ballistics are unchanged.

`sight-alignment-1.json` covers the whole, `_bare` and `_bare_parts` bodies of the AKM and all
three paints (3271, 3354, 3360). `align.checked_edits` verified the edits against both
weapon-modules@82 and the player's revision 101 files. `test_akm_sights.py` checks the twelve
models against both points. Offline, intersecting a ray half a pixel below centre at 1440 lines
with the posed mesh hit the rear sight before the edit and the front post after it in all 324
cases (12 bodies, idle at 0, 0.5 and 1 s, weapon FOV 20°, 32.5° and 65°, effective aim offsets
0, -0.0561 and -0.5561 m). A native play check is still pending.
