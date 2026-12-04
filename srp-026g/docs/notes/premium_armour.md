# Premium armour

> **Retired pieces (the owner, 2026-12-04):** the Bandit's and the Survivor's premium jacket and
> trousers (`bm_torso_4_premium`, `bm_legs_4_premium`, `scav_torso_4_premium`,
> `scav_legs_4_premium`: the plain pieces' model, texture and numbers) are no longer in the game
> (`items.tsv` `retired`); an owned one is its plain piece from srp's start on, its bonuses kept as
> its own modifications ([golden_weapons.md](golden_weapons.md), "Retired copies"). The premium
> pieces with a model or texture of their own (`*_prem` models: equipment-029, equipment-046, the
> Edge `*_special`) stay, with their bonuses.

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
