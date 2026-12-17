# Premium armour

> **No premium armour is left (the owner, 2026-12-07: "let's remove premium armour and instead make
> it follow the same camo formula weapons do").** The Bandit's and the Survivor's premium jacket and
> trousers (`bm_torso_4_premium`, `bm_legs_4_premium`, `scav_torso_4_premium`,
> `scav_legs_4_premium`: the plain pieces' model, texture and numbers) went on 2026-12-04, with no
> look; the other 23 (equipment-029's 22 premium and special pieces, the Keeper of the Sun's among
> them, and equipment-046's Bandit's jacket "MK II") on 2026-12-07, each look its plain piece's own
> camouflage ("Looks" below). An owned one is its plain piece from srp's start on, its bonuses kept
> as its own modifications ([golden_weapons.md](golden_weapons.md), "Retired copies"). The rest of
> this note is the history of the rule while they were in the game.

## Snow-20

The five Snow-20 pieces are skins of the corresponding Sniper pieces. The
Sniper mask has no Snow-20 variant. The set is Sniper in either appearance.

| Piece | Former item | Sniper | Skin |
|---|---:|---:|---:|
| Vest | 1878 | 1002 | 3423 |
| Pants | 1879 | 1001 | 3424 |
| Gloves | 1880 | 1000 | 3425 |
| Boots | 1881 | 999 | 3426 |
| Helmet | 1883 | 1003 | 3427 |

These were regular items. Their retirement uses the same owner conversion as
the premium copies below, with no premium bonuses added. The helmet, gloves
and boots take only their own skins. The vest and pants still accept regular
camouflages. A skin replaces only model paths, including the first-person
glove model and the alternate lengths of the vest and pants.

Build `armour-own-camo@3` from the balanced armour configs after applying
`armor.tsv`. The unbalanced equipment packs differ in more than appearance.
The builder verifies the models and remaining stats of each pair. Since
2026-12-17 the copies have no dictionary entry ([golden_weapons.md](golden_weapons.md)).

## Looks: a retired copy's look is its piece's own camouflage

As the weapons' twins ([weapon-camo.md](weapon-camo.md), "Twins"): a copy that differs from its
piece only by its look is the piece, and its look a camouflage that goes on that piece alone.

- **What a copy was.** Checked config by config and model by model (the live data of revision 89):
  the same numbers, slots, modifications mask and defaults as its piece, `camo_available` too; its
  own `drop_weight` (0), `base_rarity_level`, name, icon and `srp_premium` (plain id, bonuses); the
  Bandit's jacket "MK II" lacks the plain jacket's four `clothes_affinities` (the lobby's poses).
  Its look is models of its own, `<model>_prem` (the Keeper of the Sun's `_prem_01`) in each of its
  sleeve lengths (`data`, `data_full`, `data_long`, `data_short` or `data_medium`; the Leshy
  MKII's and the Guerrilla jacket's `additional_models[0]` too, whose records draw only the net and
  the ghillie, the same mesh and material in the copy's model and the piece's), the plain mesh (byte for byte; the
  Omicron MKII vest's an export of its own, of the same size) with a material whose one difference
  is its diffuse texture (`<texture>_prem`, with its own `_aoac`). Players have them since the packs
  equipment-029 and equipment-046 (patches 38, 39).
- **The looks.** Pack `armour-own-camo` (`scripts/armour-own-camo`: `camouflages.tsv`,
  `make_pack.py`), 23 camouflages, 3400-3422 (`camo_own_<copy>`; 3400-3459 the armour's own, never
  another's). Each item's modification sets each block's `base_model` of its piece's config to the
  copy's (type 0 modifiers, their paths texts: release/build-content holds new keys to 0.26g's types,
  and @1's index for `additional_models` was refused; those draw nothing the copy changes):
  the piece draws as the copy, with no bake and no exe change. Its name key is the copy's (the same
  text in every language), its icon the copy's lobby icon across the camouflage atlas's cell (the
  lists show its middle 140 x 76, as a weapon's paint), its site picture the copy's
  (`paints/<name>.webp`). Drop camouflages as the paints: `drp_camo`, weight 160, once while
  unowned, 1 silver, no shop. `armour-own-camo-1.json` pairs each with its piece in
  `items_compatibility`: srp's `dictionary::OwnCamouflages` (weapons and armour pieces) and the
  lobby's `UpgradeWindow.ownCamouflages` list it for that piece alone.
- **Why it works (PROVEN, the exe).** The player cook asks for each worn item's config with its own
  modifications and its upgrades' (0x2042a0..0x20430c, make_item_config_request 0x2F14C0), in the
  lobby and for every player of a match alike; profile_skin_visual_cook::on_configs_loaded reads
  the block (`data`, or the `data_*` another item's `model_type` names, 0x204b31) from that cooked
  config, as it reads `data/camouflage` (0x204bd0), and the block's `base_model` (0x2051f5,
  0x2053fa) and `additional_models` (0x2054c9). item_config_cook::find_modifier_target (0x2F1430)
  walks a modifier's path: a text element by name, any other as an index below the array's count.
- **The model's cache name (exe patch 349).** The cook asked for a kit's combined model by its
  items' dict ids alone, so a piece in its look and the plain piece were one cached model, whichever
  a game made first (seen 2026-12-11: every Keeper vest red, then none). The name now holds each
  item's `base_model` too (`client-patches/README.md`, "The combined skin's name says each item's
  model").
- **Owners.** `survarium::v026g::retired_items` names each look (`items.tsv` `retired` until
  2026-12-17); at srp's start an owned copy is made its piece
  (`items_rules::retired_items_to_plain`: its id, modifications, the +5 % experience and reputation
  among them, upgrades, reroll, kit places kept) and the account gets the look once, worn in the
  camouflage slot (3, an armour piece's; a weapon's is 2) of each piece made plain whose slot was
  empty, else left in the inventory. A piece that wore another camouflage keeps it.
- **New accounts.** Their kits wear the plain Keeper vest and trousers in the Keeper of the Sun's
  look, with experience +20 % (1240), reputation +50 % (1280) and armour +5 (1004) as their own
  modifications (`new-account.tsv`: `own_modifications`, `camouflages`): what they got before.
- **Not changed.** The copies' configs and models stay (their dictionary entries went on 2026-12-17,
  [golden_weapons.md](golden_weapons.md)). Sets counted a copy as its piece already. No match computes anything new (the camouflage
  is an upgrade record, as any). Nothing makes up for a copy's higher selling price.

The owner's rule of 2026-10-22: give the premium armour the golden weapons' treatment
([golden_weapons.md](golden_weapons.md)), so that the Modification (reroll) button works on it. Code:
`survarium::v026g::golden`, `session::v026g::items_rules`, `Account::add_item` (owned pieces got
their bonuses once in 2026-10); the data:
`scripts/content-edit/armor.tsv` (rarity 0, no experience or reputation cell), `items.tsv` (`like`,
`start`); the lobby: `ItemCopies` (made of `items.tsv` at its build),
`ItemFactory` (`isGolden`, `plainOf`, `startingModifiers`, `BONUS_UI`).

**The bonuses' values** (the owner's of 2026-11-08, "a general update to those types of bonuses"):
experience +20 % (1240) and reputation +50 % (1250 to 1280), each +5 % in 0.26g; every item that
holds one, the Keeper of the Sun's too (`modifications.tsv`). The +5 % below is the 0.26g value.

- **The items:** every armour piece with a base rarity in the game's data, the jackets and trousers
  of the Bandit (8) and Survivor (14) bundles. Nothing else gold-sold is armour with premium bonuses:
  `scav_torso_4` and `scav_legs_4` are sold for gold one by one but are the plain pieces (base
  rarity 0, one default, already craftable).
- **Before:** three defaults each (the plain piece's one, then +5 % experience, then +5 %
  reputation with the faction) and base rarity 3: rank 3, no craft, and a default is never offered
  for a reroll.
- **No one bonus matches the golden rule.** The golden weapons kept their one money bonus and lost
  combat bonuses; this armour has two pay bonuses (experience, reputation) and no combat one beyond
  its plain piece's. So **[srp's choice] all bonuses stay** and players lose nothing:
  - the two premium bonuses become modifications of the piece's own, its first two places (rank 2);
  - the plain piece's default (a pocket, an ammo bag, 2 % less stamina spent) stays a config
    default, as on the plain piece (it is part of the piece; as a default its kind is taken, so
    no roll adds another).
- **Per item** (dict id, name, config under `gameplay/items/armour/`; rarity before -> after):

  | id | item | config | rarity | stays a default | own modifications (new) |
  |---|---|---|---|---|---|
  | 352 | Bandit jacket `bm_torso_4_premium` | `torso/blackmarket_torso_4_premium` | 3 -> 0 | 1030 +1 pocket | 1240 +5 % experience, 1260 +5 % Black Market reputation |
  | 354 | Bandit trousers `bm_legs_4_premium` | `legs/blackmarket_legs_4_premium` | 3 -> 0 | 1050 +1 ammo bag | 1240, 1260 |
  | 345 | Survivor jacket `scav_torso_4_premium` | `torso/scavenger_torso_4_premium` | 3 -> 0 | 1030 +1 pocket | 1240, 1250 +5 % Scavenger reputation |
  | 346 | Survivor trousers `scav_legs_4_premium` | `legs/scavenger_legs_4_premium` | 3 -> 0 | 1160 -2 % stamina spent | 1240, 1250 |

  Plain pieces (the donors): 351 `bm_torso_4`, 353 `bm_legs_4`, 325 `scav_torso_4`, 326
  `scav_legs_4`.
- **The other choice** (the owner may switch to it): keep only +5 % experience (1240, the bonus all
  four share, as the silver one all golden weapons share), the reputation bonus goes; rank 1, two
  craft places. It changes the patch (1250 / 1260 removed, not granted), the pieces' `start` in `items.tsv`
  (the lobby's `ItemCopies` follows); the one-time grant would then give 1240 only.
- **Upgradable as the plain piece:** same item level, so the same craft and reroll prices and
  chances; the premium bonuses reroll as any modification (a failed craft takes none, owner
  2026-10-23, `craft-menu.md`); gone, it does not come back (drop weight 0).
- **Craft donors:** a premium piece and its plain piece are donors for each other, as a golden
  weapon and its plain weapon (`golden::may_donate`, `ItemFactory.isCraftDonor`); the donor is used
  up. Not another faction's piece.
- **Gold background and gold name**, as the golden weapons (the lobby knows them by its list; the
  descriptor's rarity is 0 now).
- **Shop and bundles** show the two bonuses on a piece not owned (`ItemFactory.startingModifiers`;
  a test holds the icons and props to the data). Owned ones show the server's.
- **Owned before** (a one-time grant that ran; its code went on 2026-11-08): at the first start
  of the srp with this rule each premium piece gets the bonuses
  it lacks (none of that modification type held) as its first modifications, once (`g26_meta`
  `premium_armour_given`, written only after the changed accounts are; an account not written stops
  srp, and the next start gives them again to the pieces still without them). Each account changed is
  logged with its item ids; a piece with no place left keeps its own and is logged (none can have: the
  lobby showed rank 3). Golden weapons are not touched (their grant has its own mark).
- **New ones** (bundles, the admin) come with them.
- **Pay** is unchanged: `Modifications::bonuses` counts own modifications and defaults alike. Not a
  simulation change (no `simulation_changes.tsv` row): the bonuses only change what a match pays.
- **Data:** the patch removes 1240 and 1250 / 1260 from the four configs' `default_modifications`
  and sets `base_rarity_level` 3 -> 0. srp refuses to start on data without it (`golden::check`), and
  so does `release/build-server-db` (`srp-check-game-data`).
- **Release:** a resources.db patch (the content edit, the lobby movie), the server data built with
  it, the server, together. srp from this change on refuses data without the patch: no server-only
  release until rev 28 ships, and a local srp needs server data from `release/build-content 28`.
  Not tested in the game yet.
- **Rollback: without `--keep-db`.** After the one-time grant the pieces hold the bonuses as their
  own; the rev 27 srp and data still have them as defaults too, so it would pay them twice (and a
  piece bought meanwhile would never get them: the mark is set). The golden weapons' silver has the
  same exposure.
- **Tech debt:** the same special cases as the golden weapons' ([tech-debt.md](tech-debt.md)).
