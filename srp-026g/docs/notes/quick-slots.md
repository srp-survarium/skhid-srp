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
- What follows: with the tank worn, the containers' keys move one on, and a seventh quick thing has
  no key and no hud cell: the last container (pockets + 1 + containers > 6), or the tank itself
  when six pockets hold items. That container still holds an artefact (its passive counts) but it
  is never used, shown or counted by the item keys (patch 149 looks in the six alone).

## The lobby (part 1)

- The kit's quick places, in order: the pockets, **the oxygen tank**, the artefact containers;
  six places at most.
- The tank's place: drawn as a quick slot holding the tank (its icon), locked as a container is
  (no drop, no drag, no click: it is worn on the back, taken off there).
- The containers: `min(the kit's artefact slots, 6 - pockets - tank)`, the tank 1 when worn and
  a place is left after the pockets. A container that the match has but no key reaches is not
  shown (it has no key and no hud cell there either).
- Six pockets: no place left for the tank (in the match it has no key when all six hold items).
- Every lobby count follows: Artifact Container's container comes after the tank, a declined
  added pocket's red lock before Artifact Container's slot as before, the containers Tank
  Container (445) and gear add after the tank.
- Unchanged: the pockets (the tank never takes one), what fits a pocket, the kit srp keeps
  (`KitLayout`, `keep_to_layout`), the match. No simulation change: the match already did this.
- The lobby movie alone (`PaperDollBase.handleQuickSlots`, `ProfileSlot`); every doll that draws
  a kit draws it so.

### Picks for the owner (part 1)

- A container past the six keys stays in the match (passive only, no key, no hud cell). srp could
  give such a kit one container fewer (its block's `artefact_slots`), so the match has exactly what
  the lobby shows: a change of what a match computes (`simulation_changes.tsv` row). Not done.
- Six pockets and a tank: the tank has no key when all six hold an item. srp could close a pocket
  for the tank (a change of the match too). Not done.

## Numbers and order (part 2)

To be designed (below, once the code is read).

## Tap and hold (part 3)

To be designed; nothing built before the owner's pick.

## Late joiners, bots, replays

- Late joiners: the same kit, the same keys (the order is the game's, from the kit).
- Bots: their kit wears a backpack (`bm_back_1`), no tank; their medkit is quick use 1, as before.
- Replays: nothing a match computes changes in part 1.

## Release impact

- Part 1: the lobby movie only (a content change of `flash/lobby_menu`, shipped in the release's
  resources patch). No exe, no server, no simulation change.
