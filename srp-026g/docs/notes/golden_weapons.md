# Golden weapons

> **Gone from the data (the owner, 2026-12-17: "remove all unused entries for premium and reskins
> which we made into a single weapon").** The 56 retired copies (every golden and premium copy, the
> MP7A1, the Dusk, the five Snow-20 pieces) and the 31 scope variants made for them alone
> (`fitn_<optic>_<copy>`) leave `items_dict` (`content-edit/retired-items-1.json`, before
> `items.tsv`), with their 602 `items_compatibility` rows and 24 `srp_weapon_views`
> (`retired-items-2.json`, after the lists that add them); `items.tsv` loses their rows and its
> `like`, `start` and `retired` columns. What saved data can name them by is in
> `survarium::v026g::retired_items` (each copy's id, its plain item, its look): srp's load makes an
> account's copy, a preset's slot and a kept results screen's item the plain item (the look given
> once, as before), the start makes the history's rows plain once more
> (`history_retired_made_plain_2`: the first pass of revision 91 ran before the Snow-20 pieces were
> retired), and `srp-check-scope-fits` judges a copy's released pair on its plain gun. The start
> refuses data with an item of a retired id: an id is never given again. Gone with them: the golden
> and premium copies' code (`golden`, the starting bonuses, the craft between a copy and its plain
> item, the lobby's violet name and its shop bonuses, `ItemCopies`' copies), the MP7 Legend's look
> grant (it ran at revision 90; the mark `mp7_legend_look_given` stays in the database), the admin
> give's copy-to-plain. Stay, unreferenced: their configs (the stats tables write every config the
> build has), the models and textures the looks draw, their texts (the looks' names), their
> lobby icon cells, the modules table's records of them (pack `weapon-modules`). The rest of this
> note is the history.
>
> **Retired copies (the owner, 2026-12-04):** the MP-27M Lancaster, Kiparis, Uzi, Vityaz, AK-74N and
> VSS golden copies (`*_premium`, the ones the lists name "(premium)") and the MP7A1 "Legend"
> (`wpn_mp7_silencer_special`) are no longer in the game: `items.tsv` `retired` (`srp_retired`).
> At every start srp makes an owned one its plain item (`items_rules::retired_items_to_plain`,
> before the other load steps): the item keeps its id, modifications (the silver bonus too),
> upgrades, reroll and kit places; a preset's slot takes the plain dict id. No shop, bundle, drop,
> reward, Roulette or Arms Race hand gives one; the admin's give gives the plain item; the wiki and
> the item tables list none. Their dictionary entries and configs stay, for old replays and worlds
> (a match computes nothing new: no `next` row). Dry run:
> `cargo run -p session --example retired-items -- <srp.db> <server-game-data.db>`.
> The PPSh-41 "Drum" (2295) is retired the same way since 2026-12-17: its plain item is the PPSh
> wearing the drum part (3853), a form of the PPSh's set, and the load's `forms_parts` gives its owner
> the drum (`weapon-parts.md`, "The PPSh and its drum").
> What differed from the plain gun (they go anyway, the owner's word): since the 0.69d remodel each
> of the six `*_premium` has its own camouflage texture (`*_camo` materials of weapons-069/weapon-modules);
> Kiparis zoom 1.2 (plain 1.1) and a first-view hide clip; Uzi top recoil 0.8-1.0, power 0.5 (plain
> 1.0-1.2, 0.6); AK-74N aim time 0.35 (plain 0.3); Lancaster's third-view shot clip is its idle one.
> The Legend has the plain silenced MP7's model and numbers. The other golden copies stay.
>
> **And the rest (the owner, 2026-12-06):** the 15 copies kept on 2026-12-04, paint twins of their
> plain guns, are retired too, each with its look as the plain gun's own camouflage, given once to
> an owner ([weapon-camo.md](weapon-camo.md), "Twins"). No golden weapon is left in the game.

The owner's rules of 2026-10-21. Code: `survarium::v026g::golden`,
`session::v026g::items_rules` (`craft`), `Account::add_item`; the
data: `scripts/content-edit/weapon-stats.tsv` (`rarity`, the bonus columns), `items.tsv` (`like`, `start`); the lobby: `ItemCopies` (made of `items.tsv` at its build: movie.json `made`), `ItemFactory`,
`InventoryList` (gold background, craft donors), `MessageCraftItem`, `LobbyMenu.fill_crafted_item`.

- **The rule:** "remove extra bonuses from all golden weapons and make them upgradable just
  like any other weapon but with the first golden bonus already set"; "remove modifiers except
  for silver from all premium weapons".
- **Golden weapons (22):** the 20 `wpn_*_premium` / `*_premium_2` copies (Kiparis, Uzi ×2,
  Vityaz, VSS, SR-3M, Lancaster ×2, AK-74N, AK-74U, AK-12, AKMN ×2, SKS ×2, Vepr, Vepr-12,
  Saiga-12, VSK-94, Remington 700) and the Neostead, whose first built-in bonus was +10 %
  silver (modification 1230); and the MP7 special (owner: it joins them; its one bonus, 2004,
  goes). Not the VSSK camo (not premium; its stock base rarity 3 is 0 too since
  rev54, [vssk-built-ins.md](vssk-built-ins.md)); the premium armour has the same treatment since
  2026-10-22 ([premium_armour.md](premium_armour.md)).
- **Plain weapon of each:** the same weapon for silver (`*_premium*` → its stem); the
  Neostead's is `neostead_2`, the MP7 special's the silenced MP7.
- **What they keep:** the silver bonus only. Their other built-in bonuses (reload, reliability,
  accuracy and the like) go.
- **The silver bonus is a modification of the weapon's own, its first place**, not a built-in
  one: it counts for the rank (a new golden weapon is rank 1), and the weapon takes two more.
- **Upgradable as the plain weapon:** the same craft and reroll rules, places, chances and
  prices (same item level).
- **Rolls like any modification, the silver bonus too** (owner: "modifications on premium
  weapons can be rolled too (even silver)"): a reroll may replace it. A failed craft no longer
  takes it (owner 2026-10-23: an upgrade never takes a modification away, `craft-menu.md`). Once
  gone it does not come back by itself (it never rolls: drop weight 0).
- **Craft donors** (owner: "you should be able to use simple AK-12's and non-premium weapons
  for crafting"):
  - golden weapon + its plain weapon as donor: yes, it stays golden;
  - golden + golden of the same plain weapon (`akmn_premium` + `akmn_premium_2`): yes;
  - plain weapon + a golden donor: yes (owner 2026-10-22: "if I press upgrade on lancaster, I
    should get inside premium lancasters too"); the golden one is used up, the weapon stays plain.
    The craft window lists every copy of the same plain weapon.
- **Gold background:** golden weapons keep it in the shop and the inventory (the lobby knows
  them by its list, not by the item's rarity, which is 0 now).
- **Gold name** (owner 2026-10-22): a golden weapon's name is gold (`Colors.GOLD`) in the shop,
  the inventory and the item card, whatever its rank. A shop entry keeps rank 0 although it shows
  the silver bonus: the shop's buy options are off for an item with a rank.
- **Weapons owned before:** at the first start of the srp with this rule each golden weapon got
  the silver bonus as its first modification, once (`g26_meta` `golden_silver_given`, written
  only after the changed accounts were; an account not written stopped srp, and the next start
  gave it to the golden weapons still without it). One that already had three of its own kept
  them (logged; none could have: the lobby showed rank 3). That one-time grant ran live in
  2026-10 and its code is gone since 2026-11-08 (`give_golden_silver`, with the other grants that
  ran); the mark stays in the database.
- **New ones** (shop, bundles, the admin) come with it.
- **Data:** the 22 rows of `weapon-stats.tsv` have no bonus cell and `rarity` 0 (stock: 3; the
  lobby's rank is `min(3, base + modifications)`: 3 forbade every craft and a default is never
  offered for a reroll). srp refuses to start on data without it (`golden::check`), and so does
  `release/build-server-db` (`srp-check-game-data`).
- **Lobby:** the craft result showed the donor's entry (the exe names it); it shows the item
  upgraded.
- **Shop and bundles show the silver bonus** (owner: "gold sold weapons in shop no longer show that
  they have silver bonus"): a golden weapon not owned (a shop entry, a bundle's contents) shows
  1230 in its first place, as srp gives it on purchase (`ItemFactory.startingModifiers`; a test
  holds its icon and prop to the data). Owned ones show the server's modifications.
- **Release:** a resources.db patch (the content edit; the lobby movie), the server data built
  with it, the server, the `next` row of `simulation_changes.tsv` (the bonuses change matches).
  Not tested in the game yet. A rollback past it goes without `--keep-db` (the granted silver
  would add to an old default).
- **Tech debt** ([tech-debt.md](tech-debt.md)): the silver bonus is a granted modification, not a config
  default, so that it can be rerolled and takes a place. That needs special cases: srp grants it on
  creation (`golden::starting_modifications`; owned ones got it once in 2026-10), the lobby fakes it on
  shop entries and bundle contents (`ItemFactory.startingModifiers`, `GangShop.setupShopItems`,
  `InventoryList.setupBundleData`), and `golden::check` guards the data. A config default would need none
  of these, but could not be rerolled and would add a 4th bonus.
