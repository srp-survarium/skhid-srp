# The A-545's paired magazine

The owner, 2026-12-17: give the A-545 (220) the AK-74's paired magazine, "from how double mags on it
look like in general". The rules of the pair (which reload comes next, the counts, the world and
pickup records) are the AK-74's: [weapons-stk2.md](weapons-stk2.md), "The paired magazine". What is
the A-545's own:

## The item

- The paired magazine (2682) goes on the A-545 in the Attachments window's slot 7, as on the AK-74.
  Fitted, the gun is `a545_pair` (2313): the same inventory item, condition, rolls, upgrades and kit
  slots; selling the part takes it off again. srp_module_sets' `a545` is `{base, paired, magazine}`
  (a set of the one part; `dictionary.rs` reads it as the AK-74's and the RPD's).
- The form is a look and a reload: its config is the A-545's as the whole manifest leaves it
  (`a545-pair-config-1.json`, the last edit list), with its body, record, reload clips and times;
  srp refuses a form that shoots otherwise. Never dropped or sold; it wears what the A-545 wears
  (`a545-pair-item-1.json`: every items_compatibility row of the A-545 twinned).
- Its own paint (`camo_own_a545_newyear2018`, 3266) carries the pair too: the paint sets `object/model`
  and `data/srp_gun` to its own body and record; on the form the item cook puts the form's own
  (`data/srp_paints`: body `a545_newyear2018_pair`, record 2314, a record of the modules table with no
  dictionary item) in their place (patch 161's cook site, `vostok/config.rs` `apply_paint_form`).

## The reloads

| Reload | First, swap | Next, replace | Without the part |
| --- | ---: | ---: | ---: |
| Tactical | 2.17 s (65 frames) | 3.03 s (91) | 2.6 s (78) |
| Empty | 3.4 s (102) | 4.23 s (127) | 3.6 s (108) |

- The AK-74's shares of the A-545's own times: tactical 2.0/2.4 and 2.8/2.4, empty 3.2/3.4 and 4.0/3.4.
- Made from the A-545's own clips (`scripts/weapons-stk2/paired.py` `make_a545`), where the right hand
  changes the magazine and the left holds the handguard: the hand brings the fresh magazine
  (`magazin1`) from the pouch, knocks the old one (`magazin`) out with it and rocks it in.
- The swap: the hand's way back from the seated magazine played backwards (frames 0–13), the
  rocking in backwards to take the pair out (13–22), the pair slid across with the hand on it
  (22–31), the other magazine rocked in (31–43, the load at 40.48), back to the grip (43–65).
- The replacement: the clip's own, the pouch trip twice as long and the rest a quarter slower; the
  old pair knocked out, the fresh pair in (the load at 63.99), back by 91.
- The empty takes are the tactical ones to the seat, then the empty clip's bolt: from frame 68 (swap)
  and 93 (replacement), after the tactical takes have ended; the gun's own turn there rides the
  hands' Weapon bone, the shared item clip stays the tactical one.

## The model

- `scripts/weapon-modules/pair.py` (weapon-modules@79, weapon-decal-uv@48): both bodies of the A-545
  and of its paint, each magazine surface as a pair: two of the A-545's own 30-round magazines, the
  spare 44 mm to the gun's right, no stagger (on the left, or 14 mm forward as the AK-74's, it meets
  the left hand on the handguard in idle and aim; 44 mm leaves 9 mm to the receiver).
- The coupler: the STK2 carbine's four clamp plates (front and back at two heights; the part the
  AK-74's pair wears, texture `weapons/ak74_tactical_01`), carried onto this magazine by the rigid
  motion that best lays the carbine's magazine on it (1.6°, 1.7 mm median), stretched across the
  gap, each plate moved along the gun until it is 0.4 mm off the shell. A surface of its own,
  `pair_coupler_s`.
- Both magazine bones carry a pair (the replacement shows both at once). Each pair is authored where
  the idle clip seats it and its bone is bound there: the stock rig binds the A-545's magazines 20
  cm beside the gun; skinned by a clip a vertex lands where it did, and a bind pose (a lying gun,
  the camouflage's projection) shows them in place.
- The three rounds on top of each magazine of the held pair are on `left_hand_cont` and
  `right_hand_cont` (no vertex of the gun is on them), bound with `magazin`.

## The rig (patch 206)

- A paired form's config names its rig: `data/srp_pair` `{bones, magazine, shift, rounds: [{bone,
  offset}, {bone, offset}], incoming}`, read once when the weapon is made (`second_sights::PairRig`).
  The AK-74's forms: 10 bones, magazine 3, shift (0.044, 0, 0.014), rounds on 8 and 0 at their binds'
  offsets. The A-545's: 12 bones, magazine 4, shift (0.044, 0, 0), rounds on 7 and 9 (offset 0),
  incoming 5.
- `pose_pair` turns the pair to its second magazine outside a reload, copies the magazine into each
  rounds' bone and sinks an empty magazine's rounds 25 mm into its shell, and draws the fresh pair
  (`incoming`) only while the replacing take plays (the take is the reload's saved clip set, its
  bank), else a ten-thousandth of its size inside the gun.
- A gun no player's weapon slot holds (the lobby's, a preview) is posed as a lying one on its first
  magazine: the A-545's rounds are on bones its clips move to the hands.

## Not done

- Played: not yet. The four takes were checked offline (the hands on their controllers within 4 mm
  in the tactical takes, the swap's slide with the hand on the pair), not in the game.
- The lobby's preview and Attachments window still name the AK-74's and the A-545's ids
  (`weapon_kit.rs` `fits`, `UpgradeWindow.as` `PAIRED_FORMS`).
