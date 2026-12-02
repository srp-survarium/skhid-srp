# The Keeper's visor, closed or open in the lobby

The owner's rules (2026-12-02) for the "Keeper" helmet (`edge_helmet_5`, 202) and its closed form
(`edge_helmet_5_closed`, 1820, the resource-porter pack `keeper-closed`).

- **What:** one helmet with two forms. The player switches it in the lobby: right-click on it
  (inventory or a kit's paperdoll) offers **Close visor** on the open form, **Open visor** on the
  closed one. Only this helmet has the entry.
- **The same item:** the switch changes the item's form (its dictionary id, 202 ↔ 1820) and
  nothing else: the same item id, condition, modifications (its bonuses), upgrades and reroll
  state, the same places in the kits. No cost, no cooldown.
- **Kits:** the item is shared by the kits that wear it, so it switches in all of them. Closing a
  worn Keeper takes the mask off, into the inventory, in every kit that wears both: the closed
  form covers the mask's slot (`data.additional_model_slots`), and the server's covering rule
  (`Account::covered_items`) does the rest. Opening it puts nothing back.
- **Stats:** both forms have the native helmet's armour, weight, level, price and modification
  pool (`armor.tsv`); the closed form also protects the face with the helmet's armour
  (`hit_params.face`, the `brain` values), as the native helmets with a built-in mask do.
- **The mask instead:** the open Keeper with its own mask (`edge_mask_5`) stays a choice against
  closing the visor: the mask weighs 2 kg more but covers the face better (armour 0.68 against the
  closed visor's 0.58, isolation 0.45 against 0.25; the owner, 2026-12-02: "buff mask a bit too,
  so that it weighs more sure, but it has other advantages compared to closing a visor").
- **Modifying:** the closed form's right-click offers what the open one's does (Modification,
  Upgrade, Craft, Sell) and its windows work the same: the same modification pool to reroll from,
  the same upgrades fitting it, wherever the game data names the open form (a list of items an
  upgrade fits, a craft's items) the closed one is named too.
- **Getting it:** the shop sells only the open form; the closed one exists only by closing a
  Keeper the account owns. Selling either form pays the Keeper's price.
- **Where:** the lobby only, between matches. Not in a match: a match plays the form the kit
  wears when it starts.
- **Server:** the switch is a request of its own; the server checks the item is the account's
  and one of a pair, swaps the form, applies the covering rule to every kit and sends the
  account, so the lobby shows what the server holds. Which items pair is game data, not code.
