# PP-91 Kedr draw and holster (#4196)

`wpn_kedr.options` pairs the Kiparis player's clips with PP-9 Klin item
clips. The player's `Weapon` bone already takes the gun to the hip. The
item's `offset` bone repeats that trip in the moving frame of the gun.
At the end of the standing holster the weapon mount is 29 cm behind the
character and 79 cm high. The gun ends up 77 cm behind and 128 cm high,
matching the report of an inverted gun behind the shoulder.

`kedr-switch-1.json` holds `offset` at the gripped pose, the last frame
of the draw and the first frame of the holster. The two clips serve both
views. The gun keeps its own bolt, magazine, hand controllers, timings
and events. For example, borrowing the entire Kiparis clip would move
the Kedr bolt by nearly 12 cm. Only the visual pose changes.

## Verification

Evaluated the v101 rig using `scripts/weapons-stk2/contacts.py` with
the common rifles idle pose and the state's player and item tracks.
Across the 34-frame draw and 26-frame holster, the new body transform
matches the Kiparis at half-frame intervals in standing, crouching and
both HUD poses (488 samples including endpoints).

For the standing third-person pose, the maximum difference between the
right wrist and its expected position from the idle grip fell from
100.5 mm to 3.8 mm during draw frames 12–34 and from 452.2 mm to 2.7 mm
during holster frames 0–16. The hand reaches and releases the gun outside
these intervals. The remaining in-game check is to watch another player
draw and stow the Kedr from both stances and check the first-person view.
