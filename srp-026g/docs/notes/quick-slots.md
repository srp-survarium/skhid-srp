# Quick slots: what takes one, their numbers, their order (0.26g)

The owner's asks (2026-11-29), in order:

1. "oxygen tank nerf, it should take a slot in lobby ui same as artis/equipment", then "it actually
   already is internally taking a slot, it is just that it is not visible in the UI".
2. "every slot needs to be numbered so that people could reorder slots", "either they should be
   able to move slots around, or there should be a small rebindable counter".
3. A binding can be a key's tap or its hold, "which allows a single button to be reused for
   multiple things" (as S.T.A.L.K.E.R. 2): see "Tap and hold" below.

One source of truth: what the match does decides; the lobby and the server follow it.

## What takes a quick key in a match (PROVEN, the clean exe)

- Six quick keys (quick use 1..6, keys 3..8 by default, input bits 14..19). Quick key `n` uses
  `inventory::quick_slot_to_inventory_slot(inventory, n)` (0x2FE7F0):
  - first the slots of the table 0x925FD8 in its order: the pockets 13..18, then the back (3), then
    the helmet, mask, torso, legs, gloves and boots (0, 1, 2, 4, 5, 6); a slot counts when it holds
    an item whose kind (+24Ch) is set and which is no artefact (vtable +58h false);
  - then every artefact container (the range at inventory +168h, count +16Ch), empty or not;
  - the `n`-th of those (0 the first) is the key's slot; none past them (17h).
- The kind (+24Ch) is the second stack argument of `inventory_item::inventory_item` (0x2FFB80,
  stored at 0x2FFBCD): 1 for a medkit (0x33CAD2), a grenade set (0x309AE8), a trap set (0x305961),
  an artefact (0x312FDA) and the oxygen tank (0x33E01F); 0 for armour (`armor::armor` 0x33EAB5,
  a backpack among it), a booster (0x33F69C) and a weapon (0x31F7E3).
- So the order is: **the pockets that hold an item, the oxygen tank, then the containers.** An
  empty pocket takes no key; an empty container does. A backpack, a booster (the radio) or any
  other armour takes none.
- The tank is the only worn item that takes a key; a kit has one back, so at most one tank.
- The match's hud shows the same six: `game_world_ui::update_local_player_state` (0x23B740)
  draws quick key 0..5's slot (0x2FE7F0 at 0x23B796) with `update_quick_slot` (0x23A200) until
  none. The input: `base_player::process_quick_slots` (0x2D8D80..0x2D8DFF) gives a quick bit's
  press and release to that slot's `inventory::action`.
- The containers: `inventory::setup_from_profile` opens `min(artefact_slots, 19 - first)` of them
  from the first quick slot with no object, `first` (0x2FD1C3..0x2FD2A5), so pockets that hold an
  item and containers share the six slots 13..18; the tank is in slot 3, outside them.
- What followed in the clean exe: with the tank worn, the containers' keys moved one on, and a
  seventh quick thing had no key and no hud cell: the last container (pockets + 1 + containers > 6),
  or the tank itself when six pockets held items. That container still held an artefact (its
  passive counted) but it was never used, shown or counted by the item keys.

## Six places in all (the owner, 2026-11-29)

"the idea is to have total 6 slots including oxygen tanks". A kit's quick places are its pockets,
the worn tank and its containers, six at most, and every one has its key:

- **Containers:** `min(artefact slots, 6 - pockets holding an item - tank)` in the match (exe patch
  253: `setup_from_profile`'s count at most 12h - `first` with an oxygen tank in the back slot). The
  keyless container is gone, and with it its artefact's passive (the nerf).
- **Pockets:** at most `6 - tank`. srp holds a kit wearing a tank to five pockets (`KitLayout::pockets`):
  a sixth pocket's item goes back to the storage as any pocket a kit no longer opens (#1558's rule),
  when the tank goes on and at the first load for stored kits (`repair` → `sync_kits`). The perks'
  slots keep their places: the last plain pocket is the one closed (`KitPockets`), as a smaller
  vest would close it. The game still opens six by its gear; srp never fills the sixth, so the tank
  keeps its key.
- **The lobby:** the tank takes the sixth place itself (no locked pocket is drawn: the six places
  are full, and the tank in the last one is the reason).
- **Live kits** (the rev74 copy of the database, 2026-11-26, read only): 298 of 2 898 kits wear a
  tank (120 accounts) and 37 preset kits; none holds an item in the sixth pocket, so the load trims
  nothing. Their held pockets: 17 none, 39 one, 237 two, 3 three, 2 four. A kit loses a container in
  a match when held pockets + 1 + containers > 6 (two held pockets and four containers, three and
  three, four and two).
- A change of what a match computes: `simulation_changes.tsv`'s `next` row.

## The lobby (part 1)

- The kit's quick places, in order: the pockets, **the oxygen tank**, the artefact containers;
  six places at most.
- The tank's place: drawn as a quick slot holding the tank (its icon), locked as a container is
  (no drop, no drag, no click: it is worn on the back, taken off there).
- The pockets: those the exe gives, five at most with a tank (above). The containers:
  `min(the kit's artefact slots, 6 - pockets - tank)`.
- Every lobby count follows: Artifact Container's container comes after the tank, a declined
  added pocket's red lock before Artifact Container's slot as before, the containers Tank
  Container (445) and gear add after the tank.
- `PaperDollBase.handleQuickSlots`, `ProfileSlot`; every doll that draws a kit draws it so.
- With empty pockets the match can open more containers than the lobby draws (it counts the
  pockets that hold an item, the lobby the pockets open), as before the tank; each has its key.

## Numbers and order (part 2)

- **Each quick place shows its key**, in its top left corner, as the match gives it: the key bound
  to quick use `n` (Options, Controls; 3..8 by default), `n` counted as the match counts: the
  pockets that hold an item, then the tank, then every container. An empty pocket has none (in the
  match it takes no key); an empty container has one. Rebound keys show their own name (exe patch
  212's `{QUICK_USE_n}`, `st_srp_quick_key_1..6`, every language; "unbound" for none).
- **Reorder: by moving.** A pocket's item dragged onto another pocket moves there (or the two swap):
  the lobby already does it and srp keeps it, and the match's keys follow the pockets' order
  (srp packs the held pockets in their order, `MatchKit::new`). The numbers change with it at once.
- What can be moved: the pockets among themselves. The tank and the containers always come after
  the pockets (the exe's walk, above), so their keys are the next ones.
- The swap fixed (the parked bug, `AmmoShareLite.swapElements`): it exchanged the two pockets'
  elements' indices, so the list was no longer in pocket order and a later kit with fewer pockets
  cut the wrong element by position. Now the two items change places and every element keeps its
  pocket.
- Nothing of the match changes, no exe, no server.

### The counter, not built (for the owner)

A number on each place that the player clicks to pick its key, any place any key (the tank or a
container first too), would need:

- an exe patch at the input builder that maps the six keys to the quick ordinals by the kit's
  order before the input is made (as patch 149 does for the item keys): client only, the relayed
  input bits unchanged, so nothing of the match changes;
- the match's hud's quick slots relabelled by that order (patch 77's site, or the hud movie);
- the order stored per kit: srp's account (a kit row), the lobby's packets to show and change it,
  and the exe told the kit's order before a match (it does not read the lobby's kit rows now);
- a rule for what a key does when its place empties (an item used up moves no key in the game).

Moving does what the owner asked for the pockets with what exists. The counter is the way to put
the tank or a container on any key; it is a pick for the owner.

## Tap and hold (part 3)

To be designed; nothing built before the owner's pick.

## Late joiners, bots, replays

- Late joiners: the same kit, the same keys (the order is the game's, from the kit).
- Bots: their kit wears a backpack (`bm_back_1`), no tank; their medkit is quick use 1, as before.
- Replays: part 1 changes what a match computes (the `next` row): replays recorded before its
  release are refused.

## Release impact

- Part 1: the lobby movie (the release's resources patch), the exe (patch 253) and the server
  (`KitLayout`), all three at once: an old exe would open the keyless container again.
- Part 2: the lobby movie and six dictionary texts (the release's resources patch and its exe's
  dictionaries). The keys' names are exe patch 212's (keys in texts).
