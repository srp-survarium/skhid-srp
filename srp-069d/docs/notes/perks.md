# Perks (skill tree) in 0.69d: audit

Part of **Skhid (Схід)**, a private server for Survarium 0.69d. The `srp` program is the Skhid server; the operator guide is [guide-server.md](../guide-server.md).

Status words: PROVEN = exe address, data file or lobby movie; LIKELY = inferred; OPEN = not known.

## What a perk is in 0.69d

The only per-player perk system is the skill tree (`gameplay/skills/skills_tree.options`, `data/skills_069d.json`):
69 skills in 5 branches (1 shooting, 2 physical, 3 survival, 4 engineering, 5 anomaly), ids `B R C`, 1..5 levels each,
a tier row unlocks at 5 points per row in its branch. Every level carries modifiers named after the exe's 138-name
table (0x200995E10). The "specifics" of the lobby code are pocket consumables, not perks.

"Terminator" (`st_use_two_double_handed_weapons_*`: both weapons may be two-handed) and "Deep Pockets"
(`st_convert_weapon_slot_to_pocket_*`) still have client texts and the exe still reads their modifiers, but no 0.69d
skill carries `use_two_double_handed_weapons_modifier` or `disable_second_weapon_modifier` (PROVEN by the tree and
game.options): neither can be learned in 0.69d.

## How skills take effect

- Lobby: learn `47 00`, reset `47 01`, list `8C`, reset prices `8D` (`skills.rs`, `game_data::skills`). The lobby window
  reads three flags from the `8C` list itself (`fill_skills` 0x2001C0D90, learned skill, level 1): the Terminator flag,
  the second-weapon flag and the "+1 medkit" display flag. Every other lobby number comes from the profile modifier
  block, which the lobby fills only from the `87` profile (reader 0x200125710: 18-byte mask, then one f32 per set bit
  added to the cleared block, 0x2001259E0..0x200125A32). The server puts the learned skills' sums there, the same block
  the match options carry (`build::skill_block`; CHOICE: every skill id, boosters stay out), and sends an `87` after
  every learn and reset (the `8C` handler only stores the list; `fill_player_profile_items` 0x2001BEC60 runs from the
  `87` handler and the `83 48 02` reply). Lobby readers of the block (PROVEN): ammo bags 14 (base 3 from
  `default.player`; `fill_player_profile_items` 0x2001BF328 -> ammo window maximum, `request_item_relocation`
  0x20024C5F8), pocket count 62, depth 63 and per-group cells 64..67 (pocket evaluator 0x20031FD00 through 0x20031F930 =
  block + the 7 worn items), artefact slots 12 (no 0.69d skill), the stats panel's speeds 2 / 122 / 123
  (0x2001BE320) and the isolation hint 6 (0x2001C937D), and the profile card 62 / 12 (0x2001431C0).
- Match: every profile of the player record carries the learned levels summed per modifier id (18-byte mask + one f32 per
  set bit, `options::put_mods`; reader 0x200125680 adds them into profile +0x100). The exe's own code applies them
  (0x20031E160 and its wrappers), in the client and in the world host alike. This field is separate from the weapon
  module pairs (`put_n4`, `match-modifiers.md`).
- Economy: "Artifact Collector" (533) makes the world count `artefact_collection` events; the lobby pays them by the
  `events.options` row (25 silver each) like every event of the world's matrix.

## Weapon slots

The lobby movie (`LocalPaperDoll`) lets slots 7 and 10 hold at most one two-handed weapon (`oneHanded = !double_handed`
of game.options; the 25 one-handed weapons are the category 17 pistols, `data/weapon_hands_069d.json`), never the same
weapon twice, and closes slot 10 when `enable_second_weapon(0)`. The server checks the result of every `45 00` that
changes slot 7 or 10 the same way (`game_data::perks`) and undoes a refused request; the two flags come from the learned
skills, so the rule follows the data (Terminator unavailable in 0.69d). A rifle may sit in slot 10 next to a pistol in
slot 7.

## Status

| where | skills | status |
|---|---|---|
| match (67 of 69) | every learned skill reaches the match options | WORKING (delivery PROVEN; an exe read site PROVEN for every modifier: helper calls, the weighted lists 0x20031E2F0, inlined applies, and the data-driven regeneration parts 0x200347933 of `human_hit_params`) |
| lobby -> match | 152 Ammunition (14: 4 ammo bags), 353 Supply Pocket (62: one more pocket) | were BROKEN (the 87 carried an empty block, so the lobby counted neither and the match loads only what the lobby let the player place); FIXED: the 87 carries the block and goes out after learn / reset |
| lobby display | 113 Battle stance, 242 Rapid (stats panel speeds), 513 Resistance (isolation hint) | match effect WORKING; the lobby numbers now include the skill too (same fix) |
| lobby flag | 351 Additional Medicine (+1 shown, from `8C`) | WORKING; the lobby's "+1" is written only from the `8C` list (`root.enable_additional_medkits`, its only caller 0x2001C103C in `fill_skills`), so id 121 in the 87 block adds no second "+1" (PROVEN); the block's other reader of 121, 0x2002D8433, is a resource-request cook (`vostok::resources::request`, `stack_size`), not a display (LIKELY; its caller not traced) |
| pocket limit | 353 Supply Pocket (62) | the server now also keeps the pockets within the capacity the client shows (items.md, pocket capacity): a reset of branch 3 lowers a pocket that no longer fits |
| economy | 533 Artifact Collector | WORKING through the world's event matrix (online matches with a world host) |
| weapon slot rule | Terminator / second-weapon flags | was MISSING on the server, fixed |

The block values are the levels' modifier values summed per id (`skill_modifiers`), in the match and the lobby alike.
Skill levels are increments: for every multi-level skill (48) the client's own per-level tooltip rows
(`skills_tree.options` `ui.skill_descriptions`, shown by `root.fill_skills_properties` 0x2001C066A) are the running sums of
the per-level values (PROVEN, data + exe); no client code builds a block from the tree itself, the block always comes
from the server. Two skills whose effect differs from the tooltip text:
- 333 Unbroken: the data's per-level values -0.9 / +0.2 / +0.2 on `survival_broken_legs_speed` sum to 10 / 30 / 50 %
  speed with broken legs (applied multiplicatively at 0x20030C7C4), while the tooltip says 10 / 20 / 30 %. The server
  keeps the data values (chosen value: 10 / 30 / 50 %).
- 414 Jagged Edges: a trap hit bleeds from level 1 on (the chance, 100 per level, is compared against a 0..1 roll at
  0x200345E80, so any level is a certain bleed); only the bleed damage grows with the levels, 0.12 to 0.20.

Client patches are not used for skills (no tooltip or effect is changed in the client).

Open: the reset price per point (1000 silver / 5 gold, no game file has it); a category check of slots 7 / 10 against
the movie's own slot table (event weapons of category 40); the in-game check of the lobby numbers after learning 152 /
353 (ammo window 4 bags, one more pocket).
