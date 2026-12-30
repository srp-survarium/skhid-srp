# Armour set bonuses

The owner, 2026-12-07: a kit that wears a whole armour set gets a small bonus, so that the bare
gloves and boots of a set are worn with it. A catch-up for the set's weak pieces, never the
obvious pick: a good mixed kit stays as strong.

## The table

The armour sets are data (the owner, 2026-12-07: "we should have proper item sets in data"):
`scripts/content-edit/sets.tsv` makes one config, `gameplay/srp/sets.options` (its header says each
key), and `survarium::v026g::armour_sets` is its one reader. "Equip whole set" in the lobby (the
movie's `ArmourSets`, made by `srp-lobby-tables`), srp's server, a set's bonus, the site and the
wiki read it; nothing of a set is in code, no set is guessed from item names.

A set is its key, its name (a text of `client-patches/localization`, all 12) and its pieces, an item
each, of one item level, one a slot of helmet, mask, vest, backpack, pants, gloves and boots. A
piece dresses its slot and those it covers (`additional_model_slots`: an exoskeleton's suit the
backpack's and the pants', a closed helmet the mask's); no two pieces dress one slot, and a set
dresses two slots or more. Each piece belongs to one set unless it is the torso of two-piece
suits that each cover all seven slots. Each such suit uses a different helmet. Another form
of a piece (`items.tsv` `form`) counts as that piece and is never listed. A set can grant
modification lines, skill points in one tree
([set-skill-points.md](set-skill-points.md)), or both.

The 46 sets of the first table were the ones the names gave on main before it (`armour_sets.rs`
inferred them from config families, the English set words and, for back pieces, faction, level and
tier), one piece a slot: of two in one slot, the Novice's field jacket with pouches
(`stk2_novice_026_torso_v2`) and the Stalker's laced boots (`eq046_edge_boots_6`) were left out.

Each of the 21 sets at levels 1–6 and eight at levels 7–10 gives one bonus.
[Equipment buffs](equipment-buffs.md) lists the bonuses and the changes to the pieces,
including the difference between the two Hunter sets.

## Level 3

The lobby and wiki show grades 11–15 as level 3. Every set in the current catalogue grants at
least one modification or skill reward. The seven below each add one stat to a complete kit.
No piece gains a new roll.

| Set | Full-set bonus | Why it fits |
|---|---|---|
| Combat | Grenade throw time −6% (1422) | The extra pockets hold throwables. The bonus shortens the throw and leaves the fuse alone. |
| Keeper | Artifact recharge time −5% (1311) | The Wanderer container can use its artifact again a little sooner. A 60 s cooldown becomes 57 s. |
| Molot UM-2 | Reload speed +10% (1142) | The vest has two ammo bags for sustained fire. |
| Omicron | Stamina regeneration +6% (1102) | The M-1 life support system helps recover between sprints. |
| OZK-18KB | Anomaly damage taken −5% (1510) | The sealed suit scales incoming anomaly damage by 0.95 before isolation. |
| Sniper | Chambering speed +8% (1472) | Bolt-action and pump weapons cycle faster between shots. |
| Veles | Weapon switch speed +15% (1520) | The light helmet and Sorcerer gloves already speed up aiming. The set speeds up drawing and holstering. |

Keeper uses the same cooldown stat as the old 1310 at one quarter of its strength.
The three new modifications (1311, 1510 and 1520) have zero drop weight. They use the
game's player modifiers 38, 8 and 22. The other four use the lowest existing roll of each kind.
The release records the new modification rows in `simulation_changes.tsv`.

The other level 3 sets keep their rewards. The three skill rewards are in
[set-skill-points.md](set-skill-points.md).

| Set | Pieces | Bonus (modification) |
|---|---|---|
| Zubr UM-4 | helmet, vest, pants, gloves, boots | weight limit +3 kg (1124), slow from bullets -10 % (1362) |
| Duty | exoskeleton helmet, suit, gloves, boots | sight sway -10 % (1211), movement while aiming +4 % (1372) |
| Duty “Bastion” | hood, jacket, trousers, gloves, boots | aim time −6% (1082), weapon recoil −6% (1152) |
| Freedom | exoskeleton helmet, suit, gloves, boots | movement +2 % (1113), dispersion off the hip -6 % (1072) |
| Whisper of Freedom | hood, jacket, cape, trousers, gloves, boots | backpedal speed +12 % (1394), Quiet Steps +15 % (1414) |
| Monolith “Reliquary” | helmet, suit | overdose protection when the green medkit and painkiller overlap (1500) |
| Monolith “Veil” | wrapped helmet, Reliquary suit | 15% less pain from brain and face hits (1530) |
| Pilgrim | helmet, vest, container, pants, gloves, boots | [artifact power](artefacts.md#pilgrim-set) +15% (1490) |
| Heavy armour | helmet, mask, vest, backpack, pants, gloves, boots | item depth +1 (1170, `pocket_slot_size_modifier`), blast damage -15 % (1404, srp's own) |
| Nomad | helmet, vest, pants, gloves, boots | quiet steps +10 % (1412, srp's own) |

Whisper of Freedom uses the back slot for its cape. All six pieces together let the wearer
back away 12 % faster and reduce the distance at which others hear their footsteps by 15 %.
The [hood](visor-switch.md) counts once in either position. Covering the face changes no bonus.

Heavy armour's blast damage and the Nomad's quiet steps are srp's own modifiers (the owner,
2026-12-07): the Black Market heavy armoured pieces (`eq046_*_10`) take explosions better, the
scavengers' `scav_*_10` are a bit quieter. The values are rows the rolls have (vests' and backpacks'
blast protection 1402-1404, boots' quiet steps 1412-1414); a set's line adds to a roll of the same
kind.

- **Whole set only**, no tiers: a tier at "all but one" would let a kit skip exactly the weak piece.
- **The pieces** are the set's in the table, the ones "Equip whole set" puts on, of one item
  level, so a set never changes a kit's level. A premium copy or another form of a piece counts as
  the piece. A slot the set has no piece for is free (the Zubr has no backpack, most sets no
  mask). An exoskeleton's suit is one piece: it is worn in the vest's slot and covers the
  backpack's and the pants', so its set is four pieces. See "The mask" below.
- **A bonus is modifications**, the rows items roll or come with (`modifications.tsv`): their text,
  icon and value are the game's own. Each must be a plain add to one of the game's 68 player
  modifiers or to one of srp's own (`srp-modifiers.md`: crouch, backpedal, blast, quiet steps, ...).
  Refused: a modifier that opens a pocket, an ammo bag or a weapon slot (a kit that takes a piece
  off would drop what they hold), one that holds a skill tree's packed ranks (40, 43, 45, 47), modifier
  37 (it carries srp's own, below), armour (per item, not in the block), and of srp's own more than
  two lines or a value that is no whole number of half percents from -64 % to +63.5 % (the
  Force Protein's knockback 15, the Artifact-master's mark 1, the Pilgrim container's restoration
  0.0008). Pocket depth is allowed (the owner, 2026-12-07, for the Heavy armour): see "Pocket
  depth" below; an artifact container too (the owner, 2026-12-07, for the Pilgrim: "just give +1
  container"): see "Artifact container" below.
- **Size**: a set gets back at most what its bare gloves and boots lack: two lines, each no
  stronger than one roll, of another kind than the rival piece's built-in bonus.
- srp refuses a table that breaks a rule, naming the row (`ArmourSets::resolve`, run by
  `tables::check`: `srp` at start and `srp-check-game-data` at a build).

## Two Monolith helmets, one body

The Independent traders sell two level 3 helmets for 75,000 silver each. Both cover the mask
slot and fit the same Reliquary exoskeleton (1936). Players who already own the body keep it.

| Helmet | Armour | Isolation | Weight | With the suit |
|---|---:|---:|---:|---|
| Reliquary (1937) | 74 | 70 | 5 kg | Green medkit and painkiller protection |
| Veil (1938) | 72 | 80 | 4.5 kg | Head pain multiplier 1.275 instead of 1.50 |

Wearing either helmet alone gives its ordinary armour stats. The two set bonuses cannot stack.
The Veil bonus changes only [pain from a head hit](damage_model.md#monolith-veil). A 20-point
hit after armour costs 27 pain instead of 30. The wearer still takes 20 head damage.

The lobby's `ArmourSets.set` carries space-separated set keys in table order for the shared
body. With only the body equipped, the badge previews the first set. The equipped helmet
selects the completed set. Choosing “Equip whole set” on the body keeps a matching helmet
already worn, even when a spare has a better roll. Starting from a helmet selects that pair.
The equipment page shows both bonuses on the body.

## The mask

The owner, 2026-12-07 (a player's report): "the armored mask should be part of the set", then "let's
make it proper": every set whose art has a mask lists it, and the set is whole only with it (or with
a worn piece of the set that covers the mask's slot, below). The mask had been left out since
"Equip whole set" (#3305): the owner's ask named helmet, body, legs, arms and boots, so the mask and
the back stayed alone; the back joined for the Pilgrim's container (#3324), the mask stayed out as
"the player's own pick beside any set", and the table (#3397) kept that rule. Nothing of the game
stood in the way: the mask is an armour slot as the others (slot 1, `ProfileSlot.MASK`).

**Which mask.** 0.26g's data names no sets (no set or bundle groups armour), so a set's mask is the
one made with its pieces: the mask's model (`data/base_model` of its config, the live data of rev 88)
is of the same art as the set's (Survarium's models are named by outfit), at the set's item level;
the equipment-046 pack's own table (`scripts/equipment-046/items.tsv`, `role`) names the set of its
four. Names were not used (the "Corsair" mask is the Bandit's art).

| Set (level) | Mask | Its model, beside the set's |
|---|---|---|
| Chemical protection (3) | Amber respirator `scav_resp_1` | `scavengers_02_mask`; the set's `scavengers_02_*` |
| Hunter (6) | Malachite respirator `edge_resp_1` | `edge_hunter_01_mask`; `edge_hunter_01_*` |
| Explorer (8) | Gas mask "Smaragd" `edge_resp_3` | `edge_researcher_03_mask`; `edge_researcher_03_*` |
| Scout (8) | Respirator "Zanaves" `ren_mask_3` | `renesanse_scout_1a_mask`; `renesanse_scout_1a_*` |
| Shturm (9) | Assault mask `ren_mask_2` | `renesance_combat_head`; `renesance_combat_*` |
| Stalker (9) | NVD `eq046_edge_mask_6` | `edge_stalker_02_mask`; `edge_stalker_02_*`; equipment-046 "Stalker" |
| Sniper (11) | Spectrum-M Thermal vision `eq046_renesanse_mask_7` | `renesanse_sniper_07_mask`; `renesanse_sniper_07_*`; equipment-046 "Sniper" |
| Omicron (12) | Mask "Omicron" `bm_mask_8` | `black_market_anom_07_mask`; `black_market_anom_07_*` |
| Veles (13) | Veles Mask `eq046_edge_mask_7` | `edge_keeper_07_mask`; `edge_keeper_07_*`; equipment-046 "Veles" |
| Keeper (14) | "Keeper" mask `edge_mask_5` | `edge_assault_05_mask`; `edge_assault_05_*` |
| Firefighter (14) | Gas mask "Barrier" `scav_mask_9` | `scavenger_anomaly_06_mask`; `scavenger_anomaly_06_*` |
| OZK-18KB (14) | "PMK-7S" Gas mask `ren_mask_5` | `renesanse_anom_specnaz_mask`; `renesanse_anom_specnaz_*` |
| Heavy armour (15) | Armored mask `eq046_bm_mask_10` | `black_market_sturm_10_mask`; `black_market_sturm_10_*`; equipment-046 "Heavy armored" |

No mask for the others:

- **Corsair** (5, `black_market_03_*`): the "Corsair" mask `bm_mask_1` is `black_market_04_mask`, the
  Bandit's art (`black_market_04_*`), at level 5 where the Bandit set is 3: in no set (a set is of
  one level).
- **Army** (6, `renesanse_novice_combat_*`): the Army balaclava `army_026_mask` is a port of STK2's
  `bandit_01_head_02` (`ported/army_026/mask`, `masks-pack.md`), of no set's art. The Bandit
  balaclava `bandit_026_mask` (STK2, level 8) is not the Bomber's (`stk2_bandit_026_*`, level 6).
- **Zubr UM-4, Pilgrim, Molot UM-2, Marodeur, the exoskeletons**: their helmet covers the mask's
  slot (`additional_model_slots`, the face built into it); srp refuses a mask in such a set
  ("dresses slot 1, as ... does": no kit wears both).
- The rest have no mask in their art: the 0.69d masks (`ported/face_069d/*`), the Delta mask and the
  Protective mask are of no set.

**A covered slot counts as its piece worn.** A set's piece counts as worn when its slot holds it, or
when a worn piece of the set covers that slot (`ArmourSets::whole`, the lobby's
`ArmourSet.missing`; the lobby's `ArmourSets` table has each member's `covers`). The Keeper's closed
helmet (`edge_helmet_5_closed`, a form of its helmet: the visor switch, `visor-switch.md`) covers
the mask's slot, so the Keeper is whole with the open helmet and the mask, or with the closed helmet
and none (the game takes the mask off when the visor closes). Any other form of a helmet that covers
the mask is held so. Only the set's own pieces cover: another item over the slot is no piece.

**"Equip whole set"** puts on, of each other piece, the owned copy (the piece, a copy or another
form of it) of the highest grade, as the list colours its name: gold (three rolled bonuses), a
premium copy's violet, two bonuses, one, none (the owner, 2026-12-07: "the gold boots instead of the
green ones"); of one grade, the one the slot wears, else the one the list shows first. It puts no
mask on under a picked helmet that covers its slot, and from the mask's own menu it picks no helmet
that would cover the mask.

A kit that wore a set whole without its mask loses the set's bonus with the release that ships
this (the Heavy armour's: its pockets come down to one unit less depth at load, `repair`, as for a
piece taken off; the units stay owned).

## How a kit gets it

Each kit carries a block of 68 player modifiers, sent with the account and in a match's static
info (`static_info.md` §3.1); the game adds each to that modifier's list, where the worn items'
nodes are too (`stamina_and_modifiers.md`). `Account::kit_modifiers` sums the kit's skills into it
and, for a kit that wears a whole set (`ArmourSets::whole`, the one place that decides it), the
set's values: `Bonus::add_to`. The lobby's weight, speed and regeneration boxes, a match, a late
join and a resync read the block.

srp's own modifiers have no place among the 68 (patch 229 sums them from the worn items' configs),
so a set's lines of them ride in the block's modifier 37 (`use_artefact`: no exe code reads it, no
config or skill sets it): `srp-modifier-kinds` `SetLines` packs at most two lines into one exact
integer below 2^24, a line 12 bits (its kind's place in `SrpModifier::ALL` + 1, then its value in
half percents as a signed byte), the first lowest; 0 is no set. Patch 229's one getter
(`vostok::srp_modifiers::of`, every reader of srp's modifiers: patch 228's crouch and backpedal
speeds, the blast's cut, patch 259's steps, the grenade and crate times, patch 109's wear and
restoration, the ragdoll's knockback) adds the current kit's lines to what its linked items carry
(`srp_modifiers::with_set`). So the exe never decides a set itself and holds no table: it reads
what srp decided, from the static info, as it reads the set's lines of the 68. The match server's
bots read the same float for their quiet steps and speeds (`game/driven.rs`).

- The bonus is the kit's, not an item's: it takes none of an item's three rolls or its built-in
  bonuses, cannot be rerolled, and **adds to a roll or a built-in bonus of the same kind** as a
  skill does (a vest's rolled slow from bullets -15 % and the Zubr's -10 %: slowed 25 % less).
- A piece taken off takes the bonus with it at once (the account goes out again after every change
  of a kit).
- **Bots**: a bot's kit in a whole set carries the bonus by the same rule
  (`bot_skills::bot_kit_modifiers`).
- **Pocket depth** (1170) applies to Hunter at level 6 and Heavy armour at 15, among others.
  One function makes a kit's pockets, slots and ammo bags, `loadouts::KitLayout::of_kit` (its worn items, their modifications, its skills; it adds the
  set's bonus of those same items, `loadouts::kit_block`), and every caller goes through it: a
  change of a kit, of its skills or of an item it wears (`Account`), the lobby's view of a kit and
  the site (`Account::kit_layout`), the new account's presets and the bots' kits
  (`loadouts::pockets`), and the kits Roulette, Pistols and Arms Race deal. A match kit
  (`KitLayout::of_match_kit`: Racket's and Cowboy's free bags) reads its block, made by
  `kit_block` everywhere (the account's, `MatchProfile::from_loadouts`, a dealt kit's). A piece
  taken off a set is handled as a backpack or a +1 item taken off (`KitLayout::followed`, at the
  end of every request, `rules::relocate`): each pocket comes down to the units the smaller size
  holds, the rest stays owned in the stack, and the last piece put back on fills a pocket the
  request left as it was to the larger size, as far as the units owned go. The lobby shows the
  same depth: its pocket size is the exe's `apply_kit_parameter` (0x2F7660) of modifier 17, the
  kit block's float plus each worn item's (`root.set_quick_slot_size`, `PlayerInfo.pocketSize`;
  another player's kit by patch 308), and the block it reads is the one the server sends, with the
  set's unit in it; between a move and the server's answer the exe trims by the old block, and the
  server keeps the kit to its own layout (`one-pocket-a-type.md`).
- **Artifact container** (1040, `artefact_slots_modifier`, modifier 14) applies to Animal skin
  and OZK-UV (the Pilgrim's was removed on 2026-12-17, the owner: "remove bonus +1art container
  from pilgrim, that one with power bonus is more than enough"; its container piece keeps its own). The block carries it (`kit_block`, every path above), and the game counts a kit's containers of the block's
  float plus each worn item's, `apply_kit_parameter` of modifier 14: the lobby's `artifact_slots`
  (patch 199, `PaperDollBase.handleQuickSlots`, `ProfileSlot.artifactCount`), another player's kit
  (`fill_victory_screen_player`), the match's `inventory::setup_from_profile` (0x2FD1C3: from the
  first quick slot with no object, at most to slot 18), the site's doll (`kits.rs`, the body's
  block) and the bots' (`live_grenades.rs`). So it is one container more in the first place the
  held pockets leave, as one a worn item gives, and none when the six places are taken
  (`quick-slots.md`). A piece taken off: the block has none, as when the Pilgrim's own container
  piece (`edge_back_6`, built-in 1040) or a tank with Tank Container comes off. Nothing goes
  back: a kit holds nothing in a container outside a match (an artefact is found in one; srp never
  puts a lobby item in a container, `artefact-skills.md`), the server's layout has no containers
  (`KitLayout` counts pockets), and in a match a kit's block is fixed by the static info.
- **Dealt kits** (Roulette, Pistols, Arms Race): the block is the kit's skills and the bonus of the
  set it is dealt whole, never the set the lobby's kit wore (`loadouts::match_kit_skills` takes it
  out before the deal; until 2026-12-07 a dealt kit kept the lobby set's bonus).
- **Replays**: a recording holds the static info its match was played with (`replay_watch.md`,
  chunk 1), kit blocks included, so an older recording plays with the blocks of its day. A change
  of the table is no simulation change (`simulation_changes.tsv` has no row for it). Patch 229's
  read of modifier 37 was one (its `next` row, with Heavy armour's and the Nomad's lines).

## Checked before the first table (2026-12-07)

- **Pilgrim's artifact recharge time -20 %** (replaced 2026-12-07 by a container, the owner: "recharge
  -20 % is very strong, energy costs useless") (modifier 38: the active's end starts the cooldown at
  `cooldown_sec` x max(0, 1 + S38), 0x313530). Nothing else changes modifier 38 today: the
  Artifact-master gave -20 % until 2026-11-29 and gives artifact wear and collection time since
  (`artefacts.md`); no artifact skill has it (Quick Hands is collection time, Knowledge of
  Artifacts the active's duration); the Pilgrim container restores power. So the sum is -20 %:
  Onyx 60 -> 48 s, Spring 40 -> 32 s, Lifebone 45 -> 36 s. The fallback, collection time -20 %
  (1133), would have been the one that stacks: with Quick Hands (-24 %) and the Artifact-master to
  under a third of the time.
- **Duty's movement while aiming** (modifier 20): counted again since revision 77 (patch 228's
  `movement.aimed`; `built-in-bonuses.md`, "Movement while aiming"). #2958 had held it off for one
  revision.

## What it shows

- Both the lobby and the equipment wiki use the modification's icon and the
  property name from the game's localization. A flag can supply a localized
  result under `srp_property_rules/<prop_id>/value_text` in
  `gameplay/static_game_parameters.options`. The lobby table generator passes
  that key to `SetBonusLines`. An optional `formula` names the calculator on
  the wiki. For Reliquary, property 206 links to the overdose calculator.
  The flag keeps its numeric value for matching and gameplay.
- **Kit panel** (2026-12-16). The badge stays beside the helmet from the first equipped
  piece of a set that grants a bonus. The small segments under it track progress.
  Hovering shows the inventory pictures in set order. Equipped pieces have a green
  underline. Missing pieces appear faded. Completing a set changes preview values
  to their active colors. Removing the last piece clears the badge and its tooltip.
- **Mixed outfits**. `ArmourProgress.nearest` prefers the bonus set needing the
  fewest pieces, then the one with more equipped pieces, then the first in slot
  order. The pictures and fraction use `ArmourSet.missing`, including copies
  and covered slots. Full-size inventory cells come from `ItemFactory.inventoryIcon`.
  Scaleform can draw these textures directly even when reading their pixels fails.
- **Effects**. Only `ArmourSet.whole` contributes to the stat breakdowns. The
  preview has no effect on the kit stats, equip actions or match calculations.
- **0.69d0** had sets as shop bundles (`st_gear_set_*_name`) with bonuses on the store's page
  (`st_set_bonus_info`, "These items provide you with the additional bonuses") and, on a piece's
  card, the set's name, a row of its pieces' slot icons (lit for a piece worn, faint for one not)
  and the set's modifiers (`WeaponInfoRenderer.fillItemGearSets`). It had no mark on the doll.
- **Lobby, the totals**: the weight, speed and regeneration have the bonus (the exe gives the kit's
  own floats, where the server put it). Their tooltips name it "Set bonus" (`st_srp_armour_set_bonus`),
  a source of its own, taken out of the float's row, which is the skill's (`KitItems.fromBlock`:
  without it the set's +3 kg read as Athlete's). Held Alt, a weapon's card counts it with the kit
  and the skills, as it reads the same floats.
- The lobby's sets are tables of the game data the movie ships with (`ArmourSets`, `Sets`,
  `SetBonusLines`: `armour_sets::lobby_armour_sets`, `srp-lobby-tables`, movie.json `derived`).
  `scripts/set-bonuses/check.sh` (tools/check `set-bonuses`) is its Ruffle check.
- **Site** (`web-server` `kits::set_bonus`, `stats/history.js`): a player's Equipment tab's doll
  keeps the complete-set mark left of the helmet (served at `/stats/set-bonus.png`), its card on
  hover or a tap. The wiki's Equipment page groups the illustrated sets by level under Set bonuses
  (`equipment::sets_html`). Each piece links to its item details. The item shows its set and the
  same bonus, or “None” for an item outside a set.
