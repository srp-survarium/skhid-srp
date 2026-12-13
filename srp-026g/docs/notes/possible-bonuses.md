# Possible modifiers in the modification and upgrade windows

A player asked to see in the lobby every bonus an item can roll, without the wiki. The owner,
2026-12-02: "it should be clear, done with icons, and not take space when not asked for"; then: in
the modification (reroll) window, not on the item cards, behaving as 0.69d0's "possible upgrades"
panel, "if we can make better one we should", "to suit our style more". Code, in
`flash/lobby_menu/src` ([lobby-source.md](lobby-source.md)): `survarium/item/PossibleModifiers`
(the panel), `ModificationRolls.kindsOf` / `steps`, `MessageRerollItem`, `MessageCraftItem`; its
tables: `survarium::v026g::modifications::lobby_rolls` (`srp-lobby-tables`), made at the lobby's build
(`movie.json` `derived`, `tools/actionscript/flash_tree.py`).

## What it shows

- A panel right of the window (left of it when the screen has no room), drawn above every window
  as the item card beside it is (the cards' layer: the inventory window hid it, the owner
  2026-12-02): the item card's frame and section heading ("Possible modifiers",
  `st_srp_possible_modifiers`), then a row a kind of modification the item can roll, the
  window's own modifier rows (`SrvModifierLabeledRendererSlectable`: font, colours, icon size,
  spacing as its lists).
- A row: the kind's icon (the game's, the modification's `ui_desc.icon`), its property's name,
  its three strengths weakest first, `+3 +4 +5%` (five until 2026-12-04), each in the cards'
  colour (the best gold, [max-bonus.md](max-bonus.md)). A kind the item holds: its strength white
  in brackets, `+3 [+4] +5%`.
- Rows by type (the owner 2026-12-07, "can we sort them by type?"), a group at a time, a small gap
  between groups, no headings: ammo bags on their own on top ("since it is unique"), armor (armor,
  back armor, isolation, explosion and anomaly damage, oxygen), speed (movement, slow from
  bullets, crouch, backpedal, quiet steps), regen (energy costs, stamina regeneration,
  regeneration, its delay and limit, respawn time), weight (weight limit, weight, pockets, item
  slots), then artifacts, devices and boosters (experience, reputation, silver). A gun's own come
  before the armor: damage (damage, penetration, rate of fire), accuracy (dispersion, recoil,
  aiming speed, sway), handling (reload, chambering, grenade throw, crate refill), distance.
  Within a group the cards' order (`BonusOrder`). The group is `BonusOrder.tsv`'s `group` column, a
  constant of `survarium.constants.BonusGroup` (whose order it is): a row without one, or a name it
  lacks, fails the lobby's build; every property a modification shows has a row (srp's
  `modifications::tests`). The item cards keep the rows' order (no groups).
- No drop odds: the reroll's offer is srp's own rule (three kinds while there are), so a
  strength's weight would mislead.
- Nothing for an item that rolls nothing (stacks, boosters, cosmetics): no panel.

## When

- **Modification window:** for as long as it is open (opening it is the ask, the owner
  2026-12-02), beside the item's modifier list. It keeps that position when Change shows the offers.
  The kind of the row hovered (the item's or an offer) is selected, else the kind being changed.
  After a choice or Cancel the brackets follow the item's modifiers.
- **Upgrade window:** while the item being upgraded (its main slot) is hovered, and after the
  upgrade while the upgraded item is hovered, the new modification's kind selected.
- Otherwise the upgrade window's takes no room. The item cards are unchanged (the owner: they
  carry enough).
- The panel takes no mouse: it shows, it is not clicked.

## What "can roll" is

- The server's own rule, `Modifications::candidates` for an item holding nothing: the kinds its
  `available_modifications_mask` takes with a modification of a drop weight (reliability is gone,
  [reliability-removed.md](reliability-removed.md)), less the kinds of its built-in
  (default) modifications ([items.md](items.md) §1), but a kind that stacks with a built-in one
  (the ammo bag on body armour, [built-in-bonuses.md](built-in-bonuses.md)). The same as the
  wiki's "can roll" (`modifiers::rolled_kinds`).
- The strengths are those of the kind's rows (`ui_desc.props_list`, as the cards print them),
  the most common first; the last is the best (gold).
- A kind the item already holds still shows: a reroll of that modifier may give its kind again
  (another strength).

## Made of the data, at every build

- The exe hands the movie no mask, so the lobby's build makes its tables of the game data it ships
  with: `srp-lobby-tables` reads the archives the game mounts with the files a build makes over
  them, and writes `ItemRolls.tsv` (an item that rolls: its kinds) and `RollKinds.tsv` (a kind: its
  property, its icon, its values), with the rule above (`lobby_rolls`, one function with the
  server's rolls: `Modifications::rolling`). Nothing of it is in the tree or kept by hand.
- `release/build-content`: after the packs and the edit lists, of the base with everything built
  over it; the lobby's code is built again with the tables and put into its movie (what the packs
  drew kept). A new item, a removed one, a mask, a kind or a value a pack or an edit list changes
  is in the panel of that build. `tools/test-patch`: of the setup's game with the inputs over it
  (seconds). A build without them (the checks' `tools/checks/movie.sh`) has empty tables: no panel.
- An item without a row (none in the data, or it rolls nothing) shows no panel. A property's name
  is the game's (`ui_properties`, handed by the exe); its place its group's, then the cards' order
  (`BonusOrder`), one the order lacks after them all.
- The cards' gold for the best roll and the reroll window's range read `RollKinds` by property
  ([max-bonus.md](max-bonus.md)).

## Release

- The lobby movie (the content patch), and `srp-lobby-tables`, which build-content builds and runs;
  no server or exe change, no table to update by hand at a release.
- Text: `st_srp_possible_modifiers` in the twelve dictionaries.
- Played by the owner 2026-12-02 with the table kept in the tree (a test patch); the tables made
  at the build: a test patch, not played yet.
- By type (2026-12-07): the Ruffle harness (`lobby-reroll`, the owner's body armour of his
  screenshot: the order and the gaps); not played.
