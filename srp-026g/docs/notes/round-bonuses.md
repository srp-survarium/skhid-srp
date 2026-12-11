# A round's own bonuses (exe patch 342)

The owner, 2026-12-09: the 12.7x54 PT (`ammo_12.7x54_pt`) becomes a support round instead of a
one-shot one: wall penetration +30 % (walls only, not armour), stamina damage x2, chambering 25 %
faster; then (2026-12-10) "let's go without stamina damage" and wall penetration +40 %. Nothing
else of it changes. It fits the VSSK Vychlop (`wpn_vssk`) and its camo copy the
SV-1367 Dusk (`wpn_vssk_camo`, retired into the Vychlop since revision 90): the dictionary's
`items_compatibility` pairs it with these two alone.

Three columns of `scripts/content-edit/ammo.tsv` (`content_edit.py` STATS `ammo`; match columns,
so build-content wants the `next` row):

| column | key | PT | others |
|---|---|---|---|
| `stamina` | `data/k_stamina_damage` | 1 (the stock 1, kept as a column) | 1 |
| `wall_pierce` | `data/srp_wall_pierce` (srp's) | 0.4 | none |
| `chamber_k` | `data/srp_chamber_time_k` (srp's) | 0.6667 (0.75 until 2026-12-11) | none |

- **Stamina damage** is the game's own key: a bullet that hits drains the weapon's `stamina_damage`
  x the round's `k_stamina_damage` (ammo data +10h) x max(0, 1 + S66) (`base_player::hit_impl`
  0x2D9D78, `stamina_and_modifiers.md`). Data only; the PT keeps 1. The bots' stand-in bench reads it
  (`standin_damage::hit`); nothing else of srp's models a hit's stamina.
- **Wall penetration.** Patch 317 (`weapon-rolls.md`, "Wall penetration") weighs a wall's armour as
  A / (1 + w) for a weapon's bullets; patch 342 adds the round's share r: A / ((1 + w) + r), in that
  order in single precision. A bullet's round is its +40h, the ammo data (an ammo item's +268h:
  instant_fire 0x2E24E0, bullet::bullet 0x32BACE). A body's armour and the bullet's piercing are
  untouched. The PT on the Vychlop (P 0.7) gets through stone (0.7 / 1.4), keeping 53 % (the card's
  Pierces line, `pierce_lines`, and the damage calculator weigh it the same).
- **Chambering.** The chamber state plays its clip at length / chamber_a_round_time x
  max(0, 1 + S21) (get_weapon_lexeme 0x30E510, apply_modifier at 0x30E58D). Patch 342 divides that
  speed by the k of the weapon's ammunition (weapon +538h, the item its bullets take their data
  from): the bolt takes k x chamber_a_round_time / max(0, 1 + S21); the Vychlop's 2.0 s is 1.5 s
  with the PT, without gloves or skill. The bots' guns (`bots/guns.rs` `Factors::chamber_round`) take
  the k of the round in the kit's ammo slot 8. The weapon card's Chambering time row (160, a bolt or
  pump weapon's `chamber_a_round_time`: the Vychlop's 2 s) is the weapon's own; held Alt it is with
  the kit's round (`alt-weapon-stats.md`, "The kit's round": 1.5 s with the PT).

## On the cards (2026-12-11)

The owner, 2026-12-11: the bonuses are "not visible on" the round, "and I wonder whether they are
visible with alt".

- **The round's card** (`ammo-cards-1.json`, ammo.tsv's cards, `AmmoDetails`): a line for each, in
  the property and the units of the roll of the same kind, so a round and a roll read alike: 192
  "Wall penetration +40%" (the weapons' roll 2112-2114: the share w of A / (1 + w), here r) and 191
  "Chambering speed +33.3%" (the gloves' roll 1472-1474: the time / (1 + it); the PT's k 0.75 is
  1 / 1.333, the line 1 / k - 1). A share at one decimal (`Util.signedPercent`). A round without
  the key has no line; a round given one later needs its line in the list, or ammo.tsv's cards stop.
- **The weapon's card** without Alt: Pierces counts the round's share (`pierce_lines`: A / (1 + w +
  r)); the PT on the Vychlop reads Stone · 53 % (the VPS Stone · 31 %), the best round's.
- **Held Alt:** the weapon with the round the kit loads it with (`alt-weapon-stats.md`, "The kit's
  round"): with the PT, chambering 2 -> 1.5 s, damage and armour piercing the PT's x1 where the
  card's best round, the VPS, has x1.2, bullet speed and Pierces the PT's.
- **The site:** the calculator weighs a wall with the round's share (`engine.js`), the wiki's
  weapons page shows Wall penetration and Chambering time with the chosen round (`stats.py`).

## The patch

The values are read when an ammunition's data is loaded (`rounds.loaded`, ammo_data::load's entry
0x332440, EAX the config: an ammo item's cooked root, or a weapon config's `melee` for its melee
data) and kept by the data's address until the item is destroyed (`rounds.item_gone`, 0x2FFC28 in
the scalar deleting destructor 0x2FFC20 that an ammo item shares with inventory_item) or data is
loaded anew there. A round of neither key is not kept. The table holds 2048 items; more is a crash
(every game must weigh a bullet alike). Refused keys (no number, a share at or below 0, a factor at
or below 0) are logged and give nothing. Nothing is saved: a world names a bullet's round by its
ordinal, and a late joiner's game makes the same items from the same configs.

Checked: `check_wall_pierce_026g.py` (`tools/check wall-pierce`) and `check_round_chamber_026g.py`
(`tools/check round-chamber`) under Unicorn, the patches crate's tests. Not played.
