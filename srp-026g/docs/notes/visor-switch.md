# An item's two forms in the lobby

The [AK-74 parts and RPD bipod](weapons-stk2.md) use the attachment shop.
Right-click the Keeper helmet or the Whisper of Freedom hood to switch forms in the lobby.

## Whisper of Freedom

The shop sells the hood with the scarf rolled up (`fr06_raised`, 1942). **Cover face** pulls
the scarf down over the respirator (`fr06_covered`, 1943). **Uncover face** rolls it up again.
The player owns one hood. Both positions occupy the helmet and mask slots on all ten heads,
protect the same areas and have identical stats and bonuses. The [six-piece set](set-bonuses.md)
lists only the base hood. Either position completes it.

## Keeper

The owner's rules (2026-12-02) for the "Keeper" helmet (`edge_helmet_5`, 202) and its closed form
(`edge_helmet_5_closed`, 1820, the resource-porter pack `keeper-closed`).

- **What:** one helmet with two forms. The player switches it in the lobby: right-click on it
  (inventory or a kit's paperdoll) offers **Close visor** on the open form, **Open visor** on the
  closed one.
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

## The RPD's bipod

The RPD (`rpd`, 77) has a second model, `rpd_bipod` (body key 2300), with 0.23h's
bipod. The player buys the bipod (2684) in the attachment shop and fits
it in the upgrade window. This replaces the original free lobby switch.
The same item keeps its condition, rolls, other attachments and kit slots.
Selling either build pays the RPD's price.

- **The bipod.** 0.23h is the first build with an RPD (0.21d has none); its mesh has the bipod,
  unfolded, on the rig's two leg bones (`bn_nozhka01`, `bn_nozhka02`) under the gas block. 0.26g
  deleted it and kept the bones, moved to the origin; 0.69d0's model, the one players draw
  ([remodel-069.md](remodel-069.md)), is 0.26g's mesh and has no bipod slot. `scripts/weapon-modules/bipod.py`
  takes the parts of 0.23h's mesh that 0.26g's lacks (434 vertices, 466 triangles) onto the RPD's two
  bodies as a surface of their own (`bipod_s`), drawn with 0.23h's material `weapons/rpd`: 0.26g's
  texture still has the bipod's paint at 0.23h's coordinates (0.69d0's blanked them), and its
  camouflage mask paints it. The leg bones are bound at 0.23h's hinge again (no vertex of the gun is
  on them), where the live clips still move them: still in the idle and the shot, swinging 10 to 19
  degrees in the show, the reload and the hide, as in 0.23h. One model and one level of detail, as
  every gun: first person, third person and the lobby alike.
- **Its fits.** Its record of the modules table is the RPD's with the bipod's bodies (pack
  `weapon-modules`); the decal coordinates of the bipod are its own (pack `weapon-decal-uv`). No fit
  reaches the bipod: the longest brake, the DTK-4, ends 18 cm ahead of the muzzle, the bipod hangs 4
  to 10 cm behind it. Both models share item 77's compatibility rows and balance.
- **Only a look.** The [AK-74 and RPD part sets](weapons-stk2.md) in
  `weapons-stk2-config-1.json` map the RPD's slot 9 to the bipod. Its hidden modification
  sets `data/srp_part_9` to 2684. Profiles with the old item 2300 migrate to
  item 77, which also supplies the shop, drops, Roulette and Arms Race.
- **The RPD's own paint** (`camo_own_rpd_premium`, 3315) sets the weapon's model and record itself
  ([weapon-camo.md](weapon-camo.md)). The painted model has no bipod surface.
  Patch 161 reads the paint's owner from the dictionary's compatibility
  pairs and keeps the selected sights and muzzle on that model. Removing
  the paint reveals the fitted bipod again.
