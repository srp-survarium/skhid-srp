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
dresses two slots or more. A piece is of one set; a copy or another form of it (`items.tsv` `like`,
`form`) counts as it and is never listed. A bonus is optional.

The 46 sets of the first table were the ones the names gave on main before it (`armour_sets.rs`
inferred them from config families, the English set words and, for back pieces, faction, level and
tier), one piece a slot: of two in one slot, the Novice's field jacket with pouches
(`stk2_novice_026_torso_v2`) and the Stalker's laced boots (`eq046_edge_boots_6`) were left out.

The sets with a bonus:

| Set | Pieces | Bonus (modification) |
|---|---|---|
| Zubr UM-4 | helmet, vest, pants, gloves, boots | weight limit +3 kg (1124), slow from bullets -10 % (1362) |
| Duty | exoskeleton helmet, suit, gloves, boots | sight sway -10 % (1211), movement while aiming +4 % (1372) |
| Freedom | exoskeleton helmet, suit, gloves, boots | movement +2 % (1113), dispersion off the hip -6 % (1072) |
| Pilgrim | helmet, vest, container, pants, gloves, boots | artifact container +1 (1040, `artefact_slots_modifier`) |
| Heavy armour | helmet, mask, vest, backpack, pants, gloves, boots | item depth +1 (1170, `pocket_slot_size_modifier`), blast damage -15 % (1404, srp's own) |
| Nomad | helmet, vest, pants, gloves, boots | quiet steps +10 % (1412, srp's own) |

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

## The mask

The owner, 2026-12-07 (a player's report): "the armored mask should be part of the set": the Heavy
armour's `eq046_bm_mask_10` (Armored mask, level 15, Black Market) is its seventh piece, and the
set is whole only with it. The mask had been left out since "Equip whole set" (#3305): the owner's
ask named helmet, body, legs, arms and boots, so the mask and the back stayed alone; the back
joined for the Pilgrim's container (#3324), the mask stayed out as "the player's own pick beside
any set", and the table (#3397) kept that rule. Nothing of the game stood in the way: the mask is an
armour slot as the others (slot 1, `ProfileSlot.MASK`), "Equip whole set" puts on what the table
lists in slots 0 to 6 in one `46 00`, and the server, the site's doll and the lobby's mark count
every worn item.

A kit that wears the six other pieces and no armored mask loses the bonus with the release that
ships this: its pockets come down to one unit less depth at load (`repair`, as for a piece taken
off), the units stay owned.

A closed helmet covers the mask's slot (its `additional_model_slots`: the Zubr UM-4's, the
Pilgrim's, the Molot UM-2's, the Marauder's, the exoskeletons', the Keeper's closed form), so
its set can have no mask: srp refuses the table ("dresses slot 1, as ... does"). The Heavy armoured
helmet covers nothing. The Keeper's closed helmet is a form of its helmet: a Keeper set with its
mask could never be whole in the closed form.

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
  (`bot_skills::bot_kit_modifiers`). No bot kit of today's tables is a whole set.
- **Pocket depth** (1170, the Heavy armour's): one function makes a kit's pockets, slots and ammo
  bags, `loadouts::KitLayout::of_kit` (its worn items, their modifications, its skills; it adds the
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
- **Artifact container** (1040, `artefact_slots_modifier`, modifier 14, the Pilgrim's): the block
  carries it (`kit_block`, every path above), and the game counts a kit's containers of the block's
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

The owner, 2026-12-07, after a first try that listed the lines right of the mask and another with a
section on each piece's card: only a small mark of the set left of the helmet, its bonus on hover.
No set name, no count of pieces, nothing on a piece's card, nothing for a kit short of a piece or
in a set of no bonus.

- **Lobby, the kit panel** (`KitSetBonus`, made by `LocalPlayerProfile.showWeight`): for a kit in a
  whole set with a bonus, a mark in the room the cells leave left of the helmet (from the
  backpack's left side to the helmet's, in the helmet's row): 0.69d0's helmet and body armour
  slot icons, the helmet over the vest (`bitmaps/SetBonusMark.png`, 0.69d0's
  `SrvSetItemRenderer` item frames `head` and `torso`), in the modifier icons' colour, alone (the
  owner's pick of twelve designs: no word under it). Its tooltip is the native card of the weight
  row's tooltips (`WeightTip`), titled "Set bonus (total)", a line a bonus: the modifier icon, the
  property's name, the value green a gain, red a loss. The lobby scales the whole panel with the
  screen (by width under 1.85:1, else by height), so the room is the same at every resolution.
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
  has the same mark in the same place (the picture served at `/stats/set-bonus.png`), its card on
  hover or a tap. The wiki's equipment page has a Sets table of every set (`equipment::sets_html`):
  its name, its pieces (links to their rows) and its bonus, if any; made of the game data at request
  time.
