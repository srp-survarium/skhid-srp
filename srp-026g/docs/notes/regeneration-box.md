# The Regeneration box

The owner (2026-11-10): "remove autobuy and put regeneration (similar to speed and weight) as
the next column"; then "it should just be regen and then stamina regen". On 2026-12-04: "we have
regeneration % in game, but this is not useful, instead it should say in how much you start to heal
and how long the heal-to-full takes" ("the one that is near speed (we added) and weight").

## What it shows

- **Where:** the character panel's bottom row, left of Speed and Weight, where the Autobuy box
  was (premium.md §3): `Regen | Speed | Weight`. The same kind of box as Speed's
  (`KitStatIndicator`: the weight's frame and a copy of the weight's own symbol).
  The three boxes stand evenly across the panel: as far from its left side as from its right, the
  same distance apart; in each the word is as far from the left side as the value from the right.
- **The box's value**, with the selected kit and the account's skills: `3.0s / 7.3s`, how long
  after a hit the body starts to heal, then how long it takes from empty to the limit it heals to
  (50 % of its maximum, 100 % with Full Recovery). Nothing: `5.5s / 8.0s`. Green when the kit makes
  it sooner, faster or further, coral when slower or later (Speed's colours). The word is short
  ("Regen", German "Heilung"): the full word and two times do not fit the box (Ruffle: 132 px for
  both, "Regeneration" alone 84).
- **The tip, three sections** (the Speed and Weight tips' card and rows):
  1. "Heals after: 3.0s", then what moves the delay: the Rations' -1s, Metabolism's -0.5s a rank;
  2. "Heals to 100% in: 7.3s" ("to 50%" without Full Recovery), then the rate's parts (each
     item's bonus, rolled or built in, a booster's; the skills) and the limit's (Full Recovery
     +100%);
  3. "Stamina regeneration: N%", then its rows.
  A row is an item by its name (armour head to boots, then the pockets), then the skills; none at
  0; green better, red worse.
- **Not shown:** the other pools (the head as the body, arms and legs to 20 %, pain to
  full at its own rate); artefacts (Larkspur, Spring: found in a match, not part of a kit). Sprint
  stamina use stays in the Speed tip: another number (what a sprint takes, modifiers 19 and 67),
  not this one (what comes back, modifier 3).

## The rule

The body pool as a match runs it (`body_part::regenerate` 0x32A4B0 and exe patch 94,
`medical_skills.rs`; the damage calculator's healing section counts the same, `rules.js`
`regeneration`):

- the delay: the game data's `regeneration_timeout` in whole milliseconds (body_part's
  constructor, 0x329F34), less Metabolism's 500 ms a rank (`Skills::regeneration_delay_ms`, at the
  spawn), less the kit's seconds (modifier 10: −1 s from Rations and −0.5 s from the M-1 backpack, additive), never below 0;
- the rate: `regeneration_speed x max(0, 1 + S)`, S the sum of modifier 2 over the kit;
- the limit: `regeneration_threshold`, raised by `max(0, 1 + S9) - 1` up to 1 (modifier 9: Full
  Recovery's +1);
- patch 94 takes the kit's seconds and raise only together, the seconds 0 to -60 and the raise not
  below 0 (`Regeneration::parse`), and only for a pool that regenerates (rate above 0);
- the heal's time: limit / rate, from empty. With nothing, 0.5 / 0.0625 = 8.0 s; the whole build
  (+30 % on the vest, the trousers, the Pilgrim container and the Rations: x2.2; Metabolism 3;
  the Rations; Full Recovery) 5.5 - 1.5 - 1 = 3.0 s and 1 / 0.1375 = 7.3 s; without Full
  Recovery 3.6 s to 50 %.

The stamina's rate stays a percentage: `base x max(0, 1 + S)` of modifier 3
(`player_stamina::regenerate` 0x3298C0: `mov esi,3`, `call 0x2D5AE0`; PROVEN).

What the kit sums, and where the lobby reads each part:

| part | in the match | in the lobby | confidence |
|---|---|---|---|
| the body's delay, rate and limit | `human_hit_params.options`, the `body` entry | `survarium.data.Regeneration`, a table the lobby's build derives from the game data it ships with (`srp-lobby-tables`: `survarium::v026g::damage::lobby_regeneration`; `movie.json` `derived`) | PROVEN (the data's reader 0x320400) |
| the skills | the kit's own floats (srp writes the skills' sums there): 2 (none today), 9 (Full Recovery), 10 (none), Metabolism's rank in 43 (bits 6..8) | `root.set_kit_modifiers`' 68 floats (`KitModifiers`), sent before each weight callback (`weight_ui_026g.c`) | PROVEN that the getter starts from the kit's float (0x2D5AE6) |
| armour (head to boots, the backpack) | each worn piece's modifications of the parameter become nodes of the kit's list (`armor::armor` 0x33EAA0, `add_modifiers` 0x33F3A0) | the item's modifications as the cards show them: property 103 (health), 104 (stamina), 171 (delay, s), 172 (limit), built-in, rolled and defects (`LocalPlayerProfile.kitItems`) | PROVEN for a vest, trousers and a backpack (items.md §1); LIKELY the same for the other armour slots (the same class) |
| a booster in a pocket | a kit modifier of each parameter that is not 0, while carried (`survarium::booster` 0x33F690 / 0x33F990) | the same properties of the pocket's item | PROVEN (regeneration-booster.md, one-pocket-a-type.md) |

- **Numbers come from the game data:** a modification's `prop_value`, a kit float, the derived
  table. ActionScript holds the property ids, the modifier indices (`PlayerModifier`), the icons
  of the modifier atlas (9, 10 and 31, the modifications' own `ui_desc/icon`), the skills' ids for
  their rows' names, and Metabolism's 500 ms a rank, which is the exe's code and no data's
  (`medical_skills.rs`; the match server's bots keep it as `METABOLISM_PER_RANK_MS`). A retune of
  the body, a bonus or Full Recovery needs no change of the movie.
- A weapon's modifications are not read: no weapon has these parameters.

## Code

- `survarium/player`: `BodyRegeneration` (the delay, limit and heal time of a kit),
  `RegenerationParts` (one rate's sources and total), `RegenerationExplanation` (the box's word,
  value and tip: `IKitStat`), `KitStatIndicator` (the box; Speed's and this one's),
  `WeightIndicator` (owns the row's boxes), `KitItems` (`regeneration`, `staminaRegeneration`,
  `regenerationDelay`, `regenerationLimit`), `KitModifiers.metabolismRank`,
  `LocalPlayerProfile.showWeight` / `kitItems`.
- Without the kit's modifiers from the exe (`set_kit_modifiers` not yet called), or without the
  derived table (a build for a check), the box is hidden, as Speed's is without its numbers.
- Texts: `st_srp_regeneration_label` (the box), `st_srp_regeneration_delay` ("Heals after"),
  `st_srp_regeneration_to` ("Heals to %1$s in"), `st_srp_regeneration_stamina` (the stock
  `st_stamina_regen_correction_perc_name`), `st_srp_unit_seconds`.
- UI only: nothing a match computes changes; no `simulation_changes.tsv` row.

## Checks

- `scripts/weight-ui/check_ui.sh` (CPU Ruffle): the times, the rows and their colours and icons,
  the box's value and style; in the inventory's profile, in all twelve languages, the three boxes
  side by side inside the panel and apart from the boots slot, each word apart from its value
  (with the widest value, `5.5s / 16.0s`), no Autobuy box, no box without the kit's modifiers or
  the game data's body. `SHOTS="none full half"` also draws the box and its card for three kits
  (`none.png`, `full.png`, `half.png` in the work folder).
- On 2026-12-04 the harness stops at frame 65 ("exactly one tooltip") on main too: the hover's
  timer never shows a card in the pinned Ruffle. The regeneration checks (frame 20) and the
  profile row's (frame 110, run with the hover frames left out) pass.
- `survarium` crate: `the_lobbys_regeneration_table_is_the_bodys`.
- Not played.
