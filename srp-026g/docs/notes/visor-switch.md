# An item's two forms in the lobby

The [AK-74 Tactical and Carbine](weapons-stk2.md) use the same menu and
inventory operation as the RPD below.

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

## The RPD's bipod

The owner, 2026-12-14: the RPD with the bipod it had in the early builds, switched as the Keeper's
visor, cosmetic. The RPD (`rpd`, 77) has a second form, `rpd_bipod` (2300): the same gun with 0.23h's
bipod. Right-click on it offers to attach or remove the bipod; everything above holds (the same item,
its condition, rolls, fitted scope, muzzle device, grip, camouflage, decals and name, its places in
the kits; the lobby only; not sold; selling either pays the RPD's price).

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
  to 10 cm behind it. Every items_compatibility row of the RPD (its ammunition, scopes, devices,
  grips, its own paint) has the form's twin (`rpd-bipod-item-1.json`, `bipod.py --edit`: made again
  when the RPD's rows change).
- **Only a look.** The form's config is the RPD's as the whole manifest leaves it
  (`rpd-bipod-config-1.json`, the last edit list), with the form's model and record; srp refuses game
  data where a form shoots otherwise than its base (`weapons::derive`). It is never dropped; Roulette
  and Arms Race deal the RPD, and the wiki lists the RPD alone.
- **The RPD's own paint** (`camo_own_rpd_premium`, 3315) sets the weapon's model and record itself
  ([weapon-camo.md](weapon-camo.md)), so on the form it draws the paint's body, without the bipod.
  The paint with the bipod would need the paint to follow the gun's form (a second record and the
  switch swapping it): not built.
