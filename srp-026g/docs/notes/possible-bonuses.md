# Possible modifiers in the modification and upgrade windows

A player asked to see in the lobby every bonus an item can roll, without the wiki. The owner,
2026-12-02: "it should be clear, done with icons, and not take space when not asked for"; then: in
the modification (reroll) window, not on the item cards, behaving as 0.69d0's "possible upgrades"
panel, "if we can make better one we should", "to suit our style more". Code, in
`flash/lobby_menu/src` ([lobby-source.md](lobby-source.md)): `survarium/item/PossibleModifiers`
(the panel), `ModificationRolls.kindsOf` / `steps`, `MessageRerollItem`, `MessageCraftItem`; the
table: `servers/web-server` `item_tables::rolls` (`srp-item-tables`), `docs/data/rolls.tsv`.

## What it shows

- A panel right of the window (left of it when the screen has no room), drawn above every window
  as the item card beside it is (the cards' layer: the inventory window hid it, the owner
  2026-12-02): the item card's frame and section heading ("Possible modifiers",
  `st_srp_possible_modifiers`), then a row a kind of modification the item can roll, the
  window's own modifier rows (`SrvModifierLabeledRendererSlectable`: font, colours, icon size,
  spacing as its lists).
- A row: the kind's icon (the game's, the modification's `ui_desc.icon`), its property's name,
  its five strengths weakest first, `+1 +2 +3 +4 +5%`, each in the cards' colour (the best gold,
  [max-bonus.md](max-bonus.md)). A kind the item holds: its strength white in brackets,
  `+1 +2 [+3] +4 +5%`. Rows in the cards' order of properties (`BonusOrder`).
- No drop odds: the reroll's offer is srp's own rule (three kinds while there are), so a
  strength's weight would mislead.
- Nothing for an item that rolls nothing (stacks, boosters, cosmetics): no panel.

## When

- **Modification window:** for as long as it is open (opening it is the ask, the owner
  2026-12-02), beside the item's modifiers, and while the three offers are shown beside them.
  The kind of the row hovered (the item's or an offer) is selected, else the kind being changed.
  After a choice or Cancel the brackets follow the item's modifiers.
- **Upgrade window:** while the item being upgraded (its main slot) is hovered, and after the
  upgrade while the upgraded item is hovered, the new modification's kind selected.
- Otherwise the upgrade window's takes no room. The item cards are unchanged (the owner: they
  carry enough).
- The panel takes no mouse: it shows, it is not clicked.

## What "can roll" is

- The server's own rule, `Modifications::candidates` for an item holding nothing: the kinds its
  `available_modifications_mask` takes with a modification of a drop weight, never reliability
  ([no-reliability-roll.md](no-reliability-roll.md)), less the kinds of its built-in
  (default) modifications ([items.md](items.md) §1). The same as the wiki's "can roll"
  (`modifiers::rolled_kinds`).
- The strengths are `ModificationRolls.ROLLS` by property, from `modifications.tsv` (one source,
  as the gold colour's).
- A kind the item already holds still shows: a reroll of that modifier may give its kind again
  (another strength).

## One source of truth

- The exe hands the movie no mask: `srp-item-tables` writes `docs/data/rolls.tsv` from a
  server game data file with the rule above (`dict_id`, then `<property>:<icon>` a kind), with
  `equipment.tsv` and `weapons.tsv`; the lobby is built with it (`movie.json` data, the class
  `ItemRolls`).
- `release/build-content --full` makes it again from the data it builds and stops when it
  differs from the tree's (a content change that gives an item other kinds): commit the new one,
  build again. The release's record writes it as the other tables.

## Release

- The lobby movie only (the content patch); no server or exe change.
- Text: `st_srp_possible_modifiers` in the twelve dictionaries.
- Not played yet: built and compiled only. The Ruffle harnesses were not run (the owner's rule:
  checks at merge).
