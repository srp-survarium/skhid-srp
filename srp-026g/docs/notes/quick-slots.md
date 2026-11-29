# Quick slots: what takes one, their numbers, their order (0.26g)

The owner's asks (2026-11-29), in order:

1. "oxygen tank nerf, it should take a slot in lobby ui same as artis/equipment", then "it actually
   already is internally taking a slot, it is just that it is not visible in the UI".
2. "every slot needs to be numbered so that people could reorder slots", "either they should be
   able to move slots around, or there should be a small rebindable counter"; then, of moving
   pocket items alone: "the idea is to move them all around somehow" (part 2b).
3. A binding can be a key's tap or its hold, "which allows a single button to be reused for
   multiple things" (as S.T.A.L.K.E.R. 2), "don't stop there, we can make it better": see "Tap and
   hold" below.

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
  254: `setup_from_profile`'s count at most 12h - `first` with an oxygen tank in the back slot). The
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

- **Each quick place shows its key**, in its top left corner: the key bound to quick use `n`
  (Options, Controls; 3..8 by default) that uses it in a match. Rebound keys show their own name
  (exe patch 212's `{QUICK_USE_n}`, `st_srp_quick_key_1..6`, every language; "unbound" for none).
  An empty pocket has none (in the match it is no place); an empty container has one.
- The swap fixed (the parked bug, `AmmoShareLite.swapElements`): it exchanged the two pockets'
  elements' indices, so the list was no longer in pocket order and a later kit with fewer pockets
  cut the wrong element by position. Now the two items change places and every element keeps its
  pocket.

## Any place on any key (part 2b)

The owner (2026-11-29), of moving pocket items alone: "Only pockets can be moved … yeah, this is
not useful, the idea is to move them all around somehow". So every one of the six places (a
pocket's item, the oxygen tank, each container) can be put on any of the six quick keys, and the
match follows: the key shown is the key that uses it, the hud's cells in key order.

### What the player sees

```
 Lobby, the kit's quick places              a click on a place's key: the picker under it
 +------+------+------+------+------+       +--------------------------+
 |3     |4     |      |5     |6     |       | Quick key                |
 | [+]  | [*]  |      | O2   | (c)  |       | [3] [4] [5] [6] [7] [8]  |  its own key lit
 |  x2  |  x1  |      |      |      |       +--------------------------+
 +------+------+------+------+------+
  medkit grenade empty  tank  container      a pick: the place that had the key takes this
                                             place's (a swap); a key of no place: the place
 Match hud, cells in key order (3 4 5 6 7 8): moves there, its old key left empty
 [3 +][4 *][5 O2][6 c][    ][    ]
```

- **The key badge is a button** (the player's own kits; another player's gear shows the keys
  only): a click opens the six keys under it, its own lit; a click on one picks it, a click
  anywhere else closes. Drawn and sent at once; srp's answer (the presets list's `Q` row) is what
  stays.
- **Pocket items still move by dragging**, and a key belongs to its place: an item dragged onto
  another pocket takes that pocket's key (so a swap of two pockets' items swaps their keys, as
  before). The tank and the containers cannot be dragged (worn, locked); the picker is the one
  way for every place, so no drag means two things on one panel. That is why the picker, not a
  drag of places.
- Text: `st_srp_quick_key_pick` ("Quick key"), every dictionary.

### The order and its rules

- **One owner: srp, per kit** (`Kit::quick_order`, three kits an account; each preset keeps its
  kits' too). The lobby edits it and sends it whole; srp parses it and keeps it (refused in a
  match or on the way to one, the kit's request 2 098 000 000 + kit × 7 529 536 + order, `lobby.md`
  §2.16.4); the match gets it in srp's block of the options (entry 9, every game, a replay too).
  No stored kit has one: the column's 0 (migration 28) is the default, the game's own order.
- **A typed injection** (`srp-026g/crates/quick-order`, `quick_order::Order`): six keys, each a
  `Place` or none, no place twice; `Place` = `Pocket(Index)` (the kit's pocket, profile slot 13 +
  index), `Tank`, `Container(Index)`; codes 1..6, 7, 8..13 (0 none); its number the codes in base
  14 (`code`), the match's bytes as nibbles (`nibbles`). Parsed once at each boundary (srp's
  request, srp's rows, the options' entry in srp, srp-validate's check and the exe), never
  checked again.
- **What the keys use is one total rule over what the kit holds now** (`Order::keys(present)`,
  `present` the places in the game's order: the pockets holding an item, the tank, the
  containers): a key keeps the place it names while the kit has it; every other place, in that
  order, takes the first key no place has. So:
  - an item taken out, the tank taken off: its key is left empty, no other key moves; put back,
    it has its key again (unless a new place took it meanwhile);
  - a container more (Tank Container, gear), an item put in an empty pocket, the match's trophy
    pocket, a container the match opens past the lobby's (empty pockets): the first free key;
  - the default order (no place named) is the game's: the places in order on keys 1 to 6.
  The stored order is never rewritten by a change of what the kit holds: only the pick does
  (`Order::picked`: the keys as they are now, the two keys' places exchanged, every present
  place named). So the events: **pick** the one transition; **item added or removed, tank on or
  off, container count** the rule; **kit copy, preset load** the value copied with the kit
  (`presets::snapshot`, `put_on`).
- **The match's pockets**: srp packs a kit's pockets that hold an item to the first ones
  (`MatchKit::new`); `MatchKit::ordered` renames each named pocket to the one it is packed to, an
  empty one to none.
- The lobby's copy of the rule is `QuickOrder.as` (line for line the crate's).

### How the game applies it: route (a), the local key map (PROVEN from the exe)

- **(a) the player's own game maps his keys** (chosen). The input builder (process_first_person_mode)
  sets bit 14 + n for quick use n + 1 when its action is present (0x242034..0x2420C7). At its end
  (`input_builder.end`, order -3, before patches 252 (-2), 206 (-1), 149 (0), 78 (1)) patch 256 turns
  each pressed key's bit into the bit of its place's walk ordinal (`Order::keys` over
  quick_slot_to_inventory_slot 0x2FE7F0's walk now; a key with no place: no bit). The input then
  carries the game's own ordinals, so:
  - process_quick_slots (0x2D8D80), every other game, the match server and a replay play it as
    always: nothing of the match changes (no `simulation_changes.tsv` row, no world format);
  - patch 149's item keys add the ordinal of the slot holding the type (the walk's), patch 252's
    tank start the tank's ordinal, patch 78's chord reads ordinals as a quick key's: all after the
    map, all still the walk's, all right with any order;
  - **the hud** (update_local_player_state 0x23B740): its loop draws cell n from ordinal n and ends
    at the walk's first 17h (0x23B79B). Patch 256's `code` hook there goes on to the cell's site
    (`quick_slots.activity`, 0x23B7A0, its lohook at order -1, before patch 77's activity): cell n
    is drawn from the place on key n (EAX set to that ordinal's slot), so patch 77's activity and
    the cell's key text (the hud's own, by the cell) follow; a key with no place while a later key
    has one: the cell cleared (game_world_ui::clear_quick_slot 0x23A380, as the hud's reset
    0x23B5C1 does, and its cache +1B5Ch zeroed, so the next item is drawn) and the loop goes on
    (exit 0x23B7AD); after the last key with a place the loop ends (exit 0x23B7B3, the jz's);
  - **whose order**: the hud's player (the network client's local player; EBP at the site) and the
    input builder's local player, by its place and kit (+115h) in the options' entry. A replay
    shows its recorder's hud (the options are recorded: chunk 1, `replay.options_read`), so its
    cells are his keys'. A spectator has no local player, no hud cells. A late joiner's own game
    gets the options with its own place. The other games never need anyone's order.
- **(b) the order in the simulation** (rejected): quick_slot_to_inventory_slot would use each
  kit's order for every player in every game: a simulation change (the `next` row; replays
  refused), every game needs every place's order kept per inventory through rollbacks, late joins
  and kit switches (the inventory has no place or kit of its own at 0x2FE7F0's two callers), and
  patches 149, 252 and 78 would have to change with it. (a) touches none of that and is complete:
  input, hud, item keys, tank start, chord, replays.
- With no entry (an older server, every kit default) the game's own order: the hook keeps EAX and
  ends the loop at 17h as the jz did.

### Where it is

- srp: `quick-order` (the type and the rule), `session` (`Kit::quick_order`, `Preset::quick_orders`,
  persist migration 28: `g26_kits.quick_keys`, `g26_preset_quick_keys`), `survarium`
  (`lobby::presets` request and `Q` row, `static_info` `SRPX_QUICK_KEYS` = 9,
  `MatchKit::ordered`), `lobby-server` (`presets.rs`, `play.rs`), `srp-validate` (the options'
  entry 9, kept in step with srp's reader).
- exe: patch 256 (`quick_keys.rs`, `.toml`, `quick_keys_026g.asm`, `vostok/quick_keys.rs`),
  `client_patch.md` 3.121.
- lobby: `QuickOrder.as`, `QuickKeyPicker.as`, `PaperDollBase` (keys from the order, the picker),
  `ItemDragSlot` (the badge a button), `LocalPlayerProfile` (the `Q` row, the request).

### Not checked, not played (2026-11-29: the owner, "we will do so on release")

None of it was run: no cargo test, Unicorn or Ruffle. Built: the srp crates (with their tests),
the exe (patch_026g.py on the original), the lobby movie. The release's checks to cover it:
`cargo:quick-order`, `cargo:survarium`, `cargo:session`, `cargo:srp-validate`, `cargo:lobby-server`
(the options' entry written and read, the presets wire, the rows), the patches crate's tests
(`quick_keys`, `consumable_activity`), a Unicorn check of patch 256 (none written yet: the
builder's end with the six keys and every kind of order, the hud's loop through 0x23B79B..0x23B7B3
with gaps, the end, and patch 77 after it), `quick-slots` (Ruffle; extended with picks of a
pocket, the tank and a container, the tank taken off, srp's `Q` row, another kit), `perk-slots`,
`item-hotkeys`, `tank-autostart`, `localization`, `world-check` (the options' new entry in
recordings). Then a played match: keys moved in the lobby, the hud's cells and every key in it,
a replay of it.

## Tap and hold (part 3: design, not built)

The owner (2026-11-29): "another way to bind a key, which is holding the pressed button like in new
stk2", "this allows a single button to be reused for multiple things", "don't stop there, we can make
it better", "UI might also become a bit friendlier". So a binding is a key's **tap** or its **hold**,
and one key can carry one of each. This is a general kind of binding, not only for quick slots.

### How the exe reads keys today (PROVEN, the clean exe)

- A key goes to the input handlers by priority (the console 5, the game world 7, the player 10).
  The player's `player_input_handler::on_keyboard_action` (0x23FE00) asks the binder for the key's
  action (`key_binder::get_binded_action` 0x207D50; 49h for none). It then pushes `{action, state}`
  into its event ring (+98h, `push_back` 0x242580):
  - a keyboard down (kind 1) as state 0 (0x23FEA4), or a toggle's own path;
  - a held key (kind 3, each frame) as 2 (0x23FED8);
  - an up (kind 2) as 1 (0x23FF0C).
- The input builder (`process_first_person_mode` 0x241250..0x2421B0) reads the ring through
  `action_present` (0x242460) and sets the input's `actions_mask` bits. For example, quick use `n`
  sets bit 14+n whatever the state, and spot sets bit 28 only on state 0. That mask is the match's
  input: it is sent, relayed to every game and recorded in replays. Patch 149's item keys and patch
  78's chord already add bits at its end.
- The binder holds one action per key per kind: `bind_key` (0x207DC0) clears a key from every other
  binding whose kinds meet the new one's. Bindings are `{description, key, second key}` (0Ch bytes;
  60h of them since patch 149).

### Where the decision is made, and why it needs no shared value

- The tap or hold decision is made where the key events are, in the local game, before the input
  builder reads the ring. The simulation never sees keys or times, only the mask bits each input
  carries. Every game plays the bits it is sent, and a replay plays the recorded bits.
- So the hold time can be each player's own setting. Nothing of the match changes: no
  `simulation_changes.tsv` row, no server change, and the world format is unchanged. This is the
  same reasoning as patches 34 and 149.

### The design

- **Bindings:**
  - Each match action (kind 5) keeps its key and second key, the stock tap bindings.
  - A hold binding is new: one key per action, kept beside the binder in the arena, because the stock
    binder allows one action per key. It is saved in `user.cfg` (`bind_hold <action> <key>`) and
    shown and set in the Bindings window.
- **A key without a hold binding works exactly as today:** no delay. This is the main fix over
  S.T.A.L.K.E.R. 2 and MCM, below.
- **A key with a hold binding** is taken at `on_keyboard_action`'s start by one machine per key,
  `Idle -> Pressed { since } -> Holding`, a single transition function:
  - Released before the hold time: the tap action's down, then its up, go into the ring, so the next
    input carries it for one tick. The tap fires on release; it cannot fire earlier without being
    undone by a hold.
  - Still down at the hold time (checked at every frame's held event and at the input builder's
    start, so a slow frame never loses it): the hold action's down goes in, then its held state each
    frame, then its up at the release. The tap never fires.
  - There is no dead zone: every press is either a tap or a hold, unlike MCM's 220..300 ms gap.
- **The hold time:** 1.0 s, S.T.A.L.K.E.R. 2's (below; the owner's pick, 2026-11-29). A per-player
  setting stays possible later, since the decision is local.
- **Which actions may be held:** press actions only, the ones whose bit is a single use. Those are
  the six quick uses, patch 149's sixteen item keys, the grenade, spot, the two weapon slots,
  reload and use. The owner may trim or widen this list.
  - Continuous actions are refused on hold: movement, fire, aim, sprint, crouch, lean and the
    push-to-talks.
  - A key whose tap is a continuous action may not take a hold binding at all, because the hold
    would delay it.
- **Conflicts:** a key holds one tap action and one hold action. Setting a hold on a key that already
  has one asks first, as the stock tap conflict does. The window shows both actions of a key side
  by side, so nothing is hidden.

### What S.T.A.L.K.E.R. 2 and Anomaly's MCM do, and what we do instead

Sources:

- S.T.A.L.K.E.R. 2:
  - [GameRant](https://gamerant.com/stalker-2-how-use-quick-access-consumable-slots/) on quick slots: four slots on two keys, a tap for slot 1 or 3 and a hold for slot 2 or 4. [Fextralife](https://stalker2.wiki.fextralife.com/Controls) and [Shacknews](https://shacknews.com/article/142305/stalker-2-controls-keybindings) disagree on which keys.
  - [Steam](https://steamcommunity.com/app/1643320/discussions/3/4626981087516569477/) on fire mode: tap B, hold B for the under-barrel launcher, and the config's `EPlayerActionInputTrigger::Hold`.
  - The [trigger enum dump](https://github.com/Kein/Stalker2/blob/HEAD/Source/Stalker2/Public/EPlayerActionInputTrigger.h).
  - The [Tappable Quick Slots mod](https://www.nexusmods.com/stalker2heartofchornobyl/mods/1377), which removes the hold delay and the hold progress bar (search snippet only).
  - Steam threads on the hold binds that could not be rebound at launch ([1](https://steamcommunity.com/app/1643320/discussions/0/4626980689722553670), [2](https://steamcommunity.com/app/1643320/discussions/0/4626981776940645687)) and on hidden fixed binds ([3](https://steamcommunity.com/app/1643320/discussions/0/4626980689722539824), [4](https://steamcommunity.com/app/1643320/discussions/0/676200171205302904)).
- Anomaly's MCM: [`ui_mcm.script`](https://github.com/RAX-Anomaly/Anomaly-Mod-Configuration-Menu/blob/HEAD/gamedata/scripts/ui_mcm.script) v1.7.2 (`simple_press`, `double_tap`, `key_hold`, the `dtaptime2` and `presstime` settings).
- GAMMA ([modpack list](https://github.com/Grokitach/Stalker_GAMMA/blob/main/G.A.M.M.A/modpack_data/modpack_maker_list.txt)) ships radial quick-slot wheels, not tap and hold.
- Not confirmed: S.T.A.L.K.E.R. 2's hold time and whether its tap fires on release (if it uses Unreal's Tap trigger, it does). How its settings screen shows the two was not found either.

| | S.T.A.L.K.E.R. 2 | MCM | Ours |
|---|---|---|---|
| A key with no hold action | not stated | every single press waits about 220 ms (a timer, not the release) | at once, as today |
| A tap on a key with both | probably at release (Unreal's Tap trigger) | after the timer, and only if released by then | at release |
| The hold | a progress bar while it charges | none; a frame hitch can reset its timer | fires at the time, whatever the frames; a fill on the slot (UI below) |
| Between tap and hold | - | 220..300 ms fires nothing | no gap: released before the time is a tap |
| Hold time | fixed, not in the menu | two sliders (window x factor) | one per-player setting, in ms |
| Rebinding | hold binds missing from the menu at launch, edited in a file | per bind, one modifier | both in the Bindings window, saved in `user.cfg` |
| Conflicts | hidden fixed binds (Y, V, the side button) | flagged by key alone (false alarms) | both actions on the key cap; a hold refused on a continuous tap |
| Quick slots | paired by design (four on two keys) | none built in | any action pair the player makes; the six quick keys stay as they are |

### The UI: options for the owner (ASCII; texts short, in every dictionary)

(a) The Bindings window (main_menu `SrpKeysWindow`; the movie alone, the exe gives it the holds as
it gives `root.srp_keys`):

```
A1  two lines on the key cap        A2  a Tap | Hold pair in the lists     A3  a hold mark on the cap
+-----------+                        Items          Tap    Hold             +-----------+
| 3         |                        Quick use 1    3      -                | 3      [H]|
| Quick 1   |                        Use Onyx       -      3                | Quick 1   |
| - - - - - |                        Use Medikit    F5     -                |           |
| hold Onyx |                        Throw RGD-5    -      G                +-----------+
+-----------+                                                               list: Use Onyx  [H] 3
```

- A1: both actions of a key at a glance, but small text on a key cap.
- A2: clear and sortable, but the keyboard picture shows only one of them.
- A3: the cap stays readable, and the hold shows in the lists. You see the hold action only by
  pointing at the key.
- To set a hold, a row's press asks "Press a key (hold it to bind as hold)". Holding the key past
  the player's hold time makes it a hold binding, as the game will read it. This is the
  S.T.A.L.K.E.R. 2-like way the owner named; the alternative is a Tap/Hold switch in the row.

(b) In the match, on the hud's quick slots while a key with a hold is down (all of these need exe
help: the hud sees no keys, so the exe tells it the press, `root.srp_hold_charge(slot, fraction)`,
as patch 77 tells it a slot's activity):

```
B1  the key badge fills              B2  the hold's icon beside the tap's   B3  a label under the slot
+--------+                           +--------+ +--+                        +--------+
|[3##  ] |  fills to the hold time   |  [+]   | |On|  shown at the press,   |  [+]   |
|  [+]   |  then flashes once        |   x2   | +--+  lit when it fires     |   x2   |
+--------+                           +--------+                             +--------+
                                                                             hold: Onyx
```

- B1: the least on the screen, and the charge is visible. A hold whose tap is not a quick slot
  shows a small ring at the crosshair instead.
- B2: shows what the hold will do before it fires, but takes room beside the slots.
- B3: the plainest, but it is text in a fight and must fit every language.

### The owner's pick: S.T.A.L.K.E.R. 2's tuning (2026-11-29)

"I don't know how to feel it properly, something that stk2 already tuned is the best I think". The
two settled parts stay: the decision is local, and keys without a hold action are not delayed. The
rest copies S.T.A.L.K.E.R. 2 (UE 5 with Enhanced Input). Where S.T.A.L.K.E.R. 2's own value is not
public, the engine default it most likely uses is taken and marked so.

| What | Copied | Source | Confidence |
|---|---|---|---|
| Hold time | **1.0 s** | `UInputTriggerHold::HoldTimeThreshold = 1.0f` ([InputTriggers.h, UE 5.3 mirror](https://github.com/chenyong2github/UnrealEngine/blob/5.3/Engine/Plugins/EnhancedInput/Source/EnhancedInput/Public/InputTriggers.h)); S.T.A.L.K.E.R. 2's `IA_OpenPDA` has a tap and a 1 s hold ([a modder's Zone Kit read](https://github.com/noahsemus/stalker2-modding-harness/blob/main/harness/docs/game-facts.md)) | engine default; the quick slots' own value not public (a mod picks 400 ms, [Nexus 2812](https://www.nexusmods.com/stalker2heartofchornobyl/mods/2812), snippet only) |
| The hold fires | once the time is reached, while the key is still down; then held to the release (`bIsOneShot = false`) | [InputTriggers.cpp](https://github.com/chenyong2github/UnrealEngine/blob/5.3/Engine/Plugins/EnhancedInput/Source/EnhancedInput/Private/InputTriggers.cpp) | engine default |
| The tap | at the release, never at the press, on a key that also has a hold | `UInputTriggerTap` fires on release ([InputTriggers.cpp](https://github.com/chenyong2github/UnrealEngine/blob/5.3/Engine/Plugins/EnhancedInput/Source/EnhancedInput/Private/InputTriggers.cpp)); the quick slots' own state machine (`EKeyState`: InitialHoldInProgress, PressedEvent, HoldEventStarted, Holding, Released; [header dump](https://github.com/Kein/Stalker2/blob/main/Source/Stalker2/Public/EKeyState.h)) | inferred for the quick slots |
| Between tap and hold | **no gap**: a release before the hold time is a tap | the quick slots' `EKeyState` (a press is a pressed event or a hold, nothing else); Enhanced Input's stock Tap (0.2 s, `TapReleaseTimeThreshold`) would leave 0.2..1.0 s firing nothing, which the quick slots' own machine does not use | inferred |
| Which actions | the quick slots: four on two keys (tap Q slot 1, hold Q slot 2; tap E slot 3, hold E slot 4); the under-barrel launcher on hold B (tap B the fire mode); the PDA on hold | [GameRant](https://gamerant.com/stalker-2-how-use-quick-access-consumable-slots/), [Steam: hold B](https://steamcommunity.com/app/1643320/discussions/0/4626981776940645687), [Fextralife](https://stalker2.wiki.fextralife.com/Controls) | confirmed |
| Ours | the press actions as above (quick uses, item keys, grenade, spot, weapon slots, reload, use) may take a hold; no default hold binding: our quick keys 3..8 stay. S.T.A.L.K.E.R. 2's pairing would be a default such as tap 3 quick use 1, hold 3 quick use 4, which changes every player's keys: the owner's word first | - | - |
| The indicator | the quick panel's side brightens while held: `HoldProgressLeft/Right`, opacity 0.30 to 1.00 ([QuickPanel dump](https://github.com/Kein/Stalker2/blob/main/Source/Stalker2/Private/QuickPanel.cpp)); key hints have a `HoldProgress` bar ([HintKey.h](https://github.com/Kein/Stalker2/blob/main/Source/Stalker2/Public/HintKey.h)) | dump | the look not seen (no public screenshot) |
| Ours | B1: the held key's quick slot on the hud fills with the hold's progress, its frame from 30 % to full brightness, in the hud's blue; a hold action with no quick slot shows the fill at the crosshair | - | - |
| The settings | a hold is a row of its own beside its tap row ("Quick access slot 2" beside slot 1), linked to it; it is set by selecting the row and pressing a key, and it stays a hold | [Steam, 2024-11-20](https://steamcommunity.com/app/1643320/discussions/0/4626980689722536937/); `BindedPlayerMappableOption` ([dump](https://github.com/Kein/Stalker2/blob/main/Source/Stalker2/Public/InputMappingSettingsElementModels.h)); `CustomizeControls.cfg` keeps a trigger per row ([input.md](https://github.com/noahsemus/stalker2-modding-harness/blob/main/harness/docs/input.md)) | confirmed (the launch build) |
| Ours | the Bindings window's lists get a "(hold)" row under each action that may be held; a press on it, then a key, binds that key as the action's hold; the keyboard picture writes both actions on the key (A1). Saved in `user.cfg` (`srp_hold_binds`, a console string, as `srp_voice_mutes`) | - | - |
| Time dilation | none: real time | `bAffectedByTimeDilation = false` | engine default |

Not pinned: S.T.A.L.K.E.R. 2's own quick-slot hold time (only a mod's 400 ms is public), and how
its indicator looks. Pinning either takes its game files (Zone Kit's `dump_imc.py`), which this work
does not use.

### The build (part 3, its own PR)

- **Exe** (one Rust patch):
  - a hold table per action, saved in `user.cfg`;
  - the key machine at `player_input_handler::on_keyboard_action` after the binder's answer (a new
    site with an exit to its epilogue 0x23FF3E, so a hold key's own event is not pushed);
  - the hold time checked at the input builder's start too;
  - the tap's down and up, or the hold's down, held and up, pushed into the handler's ring as the
    game does (`push_back` 0x242580, then `process_dependent_actions` 0x240170);
  - `srp_bind_hold` and `srp_unbind_hold` at `options.callback`, with `H` lines in `root.srp_keys`;
  - the hud's quick slot told the charge, a new phase of patch 77's `set_quick_slot_activity`.
- **Movies:**
  - main_menu's `SrpKeysWindow`: the hold rows and the key caps;
  - the hud's `QuickSlots`: the fill.
- **Checks:**
  - Unicorn: the machine through `on_keyboard_action` and the input builder in both exes, covering
    a tap, a hold, a key without a hold untouched, and a release at the threshold;
  - Ruffle: the window's rows and the hud's fill.

## Late joiners, bots, replays

- Late joiners: the same kit, the same keys (the kit's order, in the options its own game gets).
- Bots: their kit wears a backpack (`bm_back_1`), no tank; their medkit is quick use 1, as before.
- Replays: part 1 changes what a match computes (the `next` row): replays recorded before its
  release are refused.

## Release impact

- Part 1: the lobby movie (the release's resources patch), the exe (patch 254) and the server
  (`KitLayout`), all three at once: an old exe would open the keyless container again.
- Part 2: the lobby movie and six dictionary texts (the release's resources patch and its exe's
  dictionaries). The keys' names are exe patch 212's (keys in texts).
- Part 2b: srp (the `Q` row and request, the options' entry 9, migration 28), the exe (patch 256)
  and the lobby movie (with `st_srp_quick_key_pick`), at once. An older exe steps over entry 9 and
  plays the game's own order; an older lobby movie reads no `Q` row and sends no order.
