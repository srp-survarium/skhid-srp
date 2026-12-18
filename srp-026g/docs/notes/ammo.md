# Ammunition: chosen, never bought

The owner, 2026-12-17: "let's simplify ammo, no need for ammo to be bought at all, you always have
enough, it doesn't cost anything, the only way ammo matters is which one you choose"; "and lobby ui
needs to change to no longer sell ammo too"; "you just refill to your pockets", "that's it".

Code: `survarium::v026g::rounds` (which ammunition is a round), `session::v026g::rounds` (the
rounds' stacks and ids, the load's conversion), `account::item`, `rules::move_items` and
`check_play`, `autobuy`, `wire::inventory`, `moderation::plan_take`; `survarium::v026g::prices`
(no ammo record), `drops` (no ammo drop), `roulette` (the twists deal rounds),
`loadouts::STARTER_STASH`, `new_account` (no `rounds`); the lobby movie's `InventoryList`,
`FiltersWindow`, `SuperCategory`, `AmmoShareControll`, `AmmoShareElement`, `ItemControlPanel`,
`VictoryScreen`; the web server's admin give.

## How it worked (to 2026-12-17)

- **An item.** A round was a stack item of the account's inventory (`condition_or_stack` its
  units); a kit's ammo slot (8, 9, 11, 12, 19 to 22) named that stack and the units the kit took
  into a life (`count`).
- **The shop.** Ammo was sold by the clip at its `base_cost` (items.tsv: 10 to 300 silver a clip)
  by the factions shop.tsv named (51 rows), to everyone at no rank (the owner, 2026-10-13, as 0.27a);
  the two starter rounds (7.62x25, 7.62x54R) cost nothing, up to 1,000 units (the client's
  `MAX_FREE_ITEMS_COUNT`). A clip sold for a quarter of its price. The shop had an Ammo tab with five
  filters.
- **A new account** got 1,000 rounds of every ammo (new-account.tsv `rounds`); a stock account the
  TT-33's clip and the Mosin's. No drop table, quest, daily bonus, drop card or premium bundle gave
  ammo (the bundles' ammo has been sold on its own since 2026-12-04); the admin could give any stack.
- **A kit.** The ammo window listed the owned stacks and the shop's rounds; a count beyond the stack
  owned was bought by the clip in the same move (`46 00`, `rules::top_up`), and refused without the
  silver. Putting a weapon on, the game filled its ammo from the owned stacks of at least a clip
  (patch 397's level preference). Play needed each weapon's category minimum of compatible rounds in
  the kit and owned.
- **A match.** The match profile carries the stack's units as the store (`amount_in_storage`): each
  life and each ammo crate fill the kit's slots from it, and only the rounds fired leave it
  (`snapshot_rules.md` §7.3). After the match what was proven used (the player's block, else the
  bullets counter of a kit of one ammo) came off the stack, and autobuy bought it back by the clip as
  far as the silver went; the results screen listed it under "Ammunition". With too little silver
  the stack ran down: a short store in a match, then "insufficient ammo" at Play.
- **The economy.** The 1,000 kept results of 2026-12-15 (the release rehearsal's copy of the live
  database): autobuy spent on ammo 75 silver a player-match on average (in 117 of them, 640 on
  average), against 6,141 paid. The 1,254 accounts held 42,757 rounds each on average (40 stacks of
  about 1,000), 124,013 silver at the shop's price, 30,585 at the sale price; their silver averaged
  798,063 (median 98,204). (Ammunition dict ids of items.tsv at the time but 2275.)
- **Elsewhere.** The bots' kits are their own (`loadouts::bot_profile`, a store of six lives); the
  site, wiki and calculators show a round's stats, never a price or a stock (the calculator's default
  round is the cheapest by `base_cost`, unchanged).

## How it works now

- **Every round is every account's.** A round is any ammunition stack of the game data still in
  the game (none `not_sold`). This includes rounds added since ammunition became free,
  such as the [KS-23M slug](weapons-069.md#ks-23m-ammunition). It
  is owned by no account: not in the inventory, never bought, sold, given, dropped, taken or used
  up. `rounds::all()` is one full stack of each, `rounds::STOCK` units, under the id
  `0x6F000000 + dict id` (an account's own items count from 1; the movie's guessed ids start at
  0x70000000). `Account::item` finds it, so a kit's slot names a round as it names an owned item,
  and the account body, the inventory push and the match profile carry it like any stack; every
  action on what an account owns (a sale, a take, a craft, a rename, an upgrade, a modification, a
  form, a drop card) refuses it.
- **The choice stays.** A kit's ammo slot takes any round that fits the slot (the game data's slot
  rules), in the units asked, held to the kit's ammo bags as before (`KitLayout`); its weight counts
  in the kit's weight as before (a clip's weight a clip). Play needs each weapon's category minimum
  of compatible rounds in the kit (the client's own check, 0x2F7DA0, whose owned half a full stack
  always meets). A round's grade still sets its kit's equipment level (`matchmaking::kit_level`); no
  level gates a round, as none did.
- **The store.** `rounds::STOCK` = 100,000 is what the lobby sees owned and the match's store of the
  round: every life and every crate fill the kit's slots in full, as they did for a player with
  enough, and no match spends it (the most one weapon fired in a recorded match is 7,410; 99 % of
  65,942 fired under 1,000; the twists' stores pass 100,000 in matches). Inside a match nothing
  changes: what the pockets, bags and magazines hold, how a life spends it, the crates and zones,
  the HUD, the weights, the bots and the world format are as they were. No exe change, no
  `simulation_changes.tsv` row: the store was always a per-player input of the match profile
  (each account's own stack), the match code is the same, and a replay carries its own profiles.
- **After a match** nothing of a round is taken or bought: autobuy is for the pockets' consumables
  only, one by one, and the results screen's "Ammunition" row is hidden as "Repair cost" is.
- **The shop** lists no ammunition (prices.rs: no seller; shop.tsv's ammo rows are gone): `47 00` of
  a round is "not sold", `47 01` of one "no such item" (it is in no inventory).
- **The lobby** (`lobby_menu`): no Ammo tab or filters (the five other tabs share the row; a round is
  in no list and in no search, never under All); the ammo window lists every round the weapon takes
  from the inventory push, each row the round, its "Backpack" count (the units the kit's places take)
  and its clips' cells. It has no storage stepper or label and no "Total cost:" row (gone with their
  code: the window computes no price and reads no owned count; Apply is enabled on any change and
  sends each round's units as what it wants in all). Its pocket rows are the owned stacks', capped by
  what is owned, with no storage stepper or cost either: buying is the shop's. Sell is not
  offered on a round. Putting a weapon on, the game fills its ammo from the rounds (patch 397 picks
  the kit's level, as before among owned stacks). The item card of a round shows what it does. No new
  text.
- **The admin's give** refuses ammunition ("Every account has every round"); its take lists and
  takes owned items only.

## From the 0.21 lobby work (#4083, open)

Its decisions are kept: no Ammo category or tab, ammunition out of every list, purchase and sale,
the kit's rounds free whatever the silver, a match taking none, the ammo window without its storage
field. Its code is the 0.21 movie's (its tab mapping, the magazine drawer and its
`st_srp_magazines` text) and is not taken. Decided otherwise: it kept the stacks as owned items,
topped up for nothing to what the kit takes when the kit is saved; the match's store is the owned
stack, so a life would leave the next one short. Here a round is no item at all, its stack full,
and the stacks of before are converted at load.

## The stacks players held

The load makes them rounds (`rounds::stacks_to_rounds`, at the first start, logged per account,
and the account written): every slot of the kits and saved presets that named an ammunition stack
names its round with the units it took, and the stacks leave the inventory. No silver is paid back
for them [my pick, the owner's to override]: about 30,600 silver an account at the sale price,
124,000 at the shop's.

## Picks the owner may override

- No pay-back for the stacks (above).
- `rounds::STOCK` 100,000 (the in-match store never runs dry) rather than the 1,000 a new account was
  given (which a heavy gunner could fire through in a long match: 379 weapons of 65,942 did).
- No ammunition is a reward or drop: none was, so nothing becomes anything else; the drop rule
  leaves ammo out should a table name it. A new account's `rounds 1000` is gone with nothing in its
  place.
- The localization keys of the shop's ammo filters (`filter_ammo`, `filter_ammo_*`) stay in the
  dictionaries, unused.

## The other reading

"You always have enough" could be read as rounds without end inside a match (no reserve to run
out of). Not built: the owner's "you just refill to your pockets", "that's it" is the reading here.
