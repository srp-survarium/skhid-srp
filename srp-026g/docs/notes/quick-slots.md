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

## Six places in the match and lobby: the tank has none

The owner (2026-12-09): "oxygen tank, it should not occupy item slot at all like it was before",
"it should be activated only through activate oxygen tank button".

- **The match:** the walk of the keys (quick_slot_to_inventory_slot, 0x2FE7F0; patch 254, since
  patch 517 `Supplies::at_hand`) never counts the back slot (3), the one worn slot that can hold an
  item of a quick kind (the tank). The six quick keys are the pockets that hold an item, then the
  artefact containers (an empty one too), in every kit. No numbered key.
- **The hud** (the owner, 2026-12-09: "it can be in the same place"): the worn tank has a cell of its
  own, cell 6, after the quick keys' six, display only (no quick key uses it): its icon and air as
  the game draws a quick cell, patch 180's Oxygen Rush blue (patch 77's activity), and the label of
  "Use oxygen tank" (Z by default; the player's key, "Hold <key>" for a hold alone, nothing when
  unbound, as a quick cell; `st_srp_tank_key`, `{USE_OXYGEN_TANK}`). The hud's list draws only the
  cells that hold something, by number, so the tank is always last: after the occupied places,
  and a seventh cell when all six are taken. How (`tank_place_026g.asm`): the game's cells are six
  (update_quick_slot's caches at ui+1B5Ch + cell x 8 end at +1B8Ch, game_world's fields after
  them), so at the loop's end (0x23B7B3) a worn tank is drawn through the loop's body as cell 6 and
  update_quick_slot's entry (0x23A200) sends cell 6 to its copy with a cache of its own; without a
  tank the cell is cleared once; clear_player (0x23B5CC) and initialize_match (0x234AB2) reset it
  with the six. `check_tank_place_026g.py`'s `hud_cell` and `cell_key`.
- **The tank's use:** "Use oxygen tank" (Options, Controls; patch 149's action 57h, default Z)
  and the respawn start (patch 252) send one relayed command: bit 29 with bits 14..19 clear. On its
  rising edge every game gives the worn tank its normal press (`artefact_carry`, oxygen_tank::action
  0x33E3A0); the saved previous input keeps the edge through a world load. `tank-autostart.md`.
- **The lobby:** the pockets, then the containers in the last free positions shown; no tank among
  them and no number on it. The back slot shows the worn tank (#3273).
- **Saved keys:** the tank's place code 7 is retired. An order that names it (saved by srp before,
  or in an older recording's options) reads with that key naming no place (`quick_order`'s
  `named`, the lobby's `QuickOrder.ofCode`); srp writes the order without it at its next save.
- **Bots** never wear a tank (a backpack, `bm_back_1`); their key map is the same walk.
- History: #3190 (2026-12-04) gave the tank a key only when pockets and containers left one; the
  first nerf (2026-11-29) made it one of the six places. Both are gone.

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
pocket's item, each container; the oxygen tank was one until 2026-12-09) can be put on any of the six quick keys, and the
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
  index), `Container(Index)`; codes 1..6, 8..13 (0 none; 7, the tank's until 2026-12-09, reads as
  none); its number the codes in base
  14 (`code`), the match's bytes as nibbles (`nibbles`). Parsed once at each boundary (srp's
  request, srp's rows, the options' entry in srp, srp-validate's check and the exe), never
  checked again.
- **What the keys use is one total rule over what the kit holds now** (`Order::keys(present)`,
  `present` the places in the game's order: the pockets holding an item, then the
  containers): a key keeps the place it names while the kit has it; every other place, in that
  order, takes the first key no place has. So:
  - an item taken out: its key is left empty, no other key moves; put back,
    it has its key again (unless a new place took it meanwhile);
  - a container more (Tank Container, gear), an item put in an empty pocket, the match's trophy
    pocket, a container the match opens past the lobby's (empty pockets): the first free key;
  - the default order (no place named) is the game's: the places in order on keys 1 to 6.
  The stored order is never rewritten by a change of what the kit holds: only the pick does
  (`Order::picked`: the keys as they are now, the two keys' places exchanged, every present
  place named). So the events: **pick** the one transition; **item added or removed, container
  count** the rule; **kit copy, preset load** the value copied with the kit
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
  - patch 149's item keys add the ordinal of the slot holding the type (the walk's), patch 78's
    chord reads ordinals as a quick key's (patch 252's tank command is bit 29 alone): all after the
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

## Tap and hold (part 3: exe patch 258; built, not played, no check run yet)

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
    binder allows one action per key. It is saved in `user.cfg` (`srp_hold_binds`, a console string)
    and shown and set in the Bindings window.
- **A key without a hold binding works exactly as today:** no delay. This is the main fix over
  S.T.A.L.K.E.R. 2 and MCM, below.
- **A key with a hold binding** is taken at `on_keyboard_action`'s start by one machine per key,
  `Idle -> Pressed { since } -> Holding`, a single transition function:
  - Released before the hold time: the tap action's down goes into the ring in the release's frame
    and its up in the next, so the input carries it for those two frames: the shortest press the
    game's own keyboard makes (a down's frame, an up's frame). The tap fires on release; it cannot
    fire earlier without being undone by a hold.
  - Still down at the hold time: the hold action's down goes in, then its held state each frame,
    then its up at the release. The tap never fires. The time is checked at the key's held event,
    which the keyboard hands out every frame for every key down, before the input is built
    (`keyboard::process` 0x3B9B99..0x3B9BE9), so a slow frame loses nothing. A release always comes
    before that frame's held event: a key released in the frame the time is reached is a tap.
  - There is no dead zone: every press is either a tap or a hold, unlike MCM's 220..300 ms gap.
- **The hold time:** each player's own, a slider of the Settings (the owner, 2026-11-29: "we can add
  setting with a slider which tells how long held button takes"): 0.2 to 1.0 s in steps of 0.05 s,
  0.4 s by default (`HOLD_TIME_MS`, `hold_keys.rs`; the default is the owner's to change:
  S.T.A.L.K.E.R. 2's own quick-slot hold is not public, a mod picks 400 ms, and Unreal's 1.0 s
  default, in the table below, is long for a medkit). The decision is local, so the value is too.
  - 0.2 s at the least: a deliberate tap keeps a key down some 0.1 s and a slow frame adds to what
    the game sees of it, so anything shorter would turn taps into holds.
  - 1.0 s at the most: Unreal's default hold, the longest a game of the kind asks.
  - 0.05 s a step: three frames at 60 a second, about the least a hand feels; 17 positions.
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
| Hold time | fixed, not in the menu | two sliders (window x factor) | one slider, 0.2 to 1.0 s, 0.4 s by default |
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
| Ours | the press actions as above (quick uses, item keys, grenade, spot, weapon slots, reload, use) may take a hold; no default hold binding: every hold starts unbound and our quick keys 3..8 stay (a default the owner can change, 2026-11-29). S.T.A.L.K.E.R. 2's pairing would be a default such as tap 3 quick use 1, hold 3 quick use 4, which changes every player's keys: the owner's word first | - | - |
| The indicator | the quick panel's side brightens while held: `HoldProgressLeft/Right`, opacity 0.30 to 1.00 ([QuickPanel dump](https://github.com/Kein/Stalker2/blob/main/Source/Stalker2/Private/QuickPanel.cpp)); key hints have a `HoldProgress` bar ([HintKey.h](https://github.com/Kein/Stalker2/blob/main/Source/Stalker2/Public/HintKey.h)) | dump | the look not seen (no public screenshot) |
| Ours | B1: the held key's quick slot on the hud fills with the hold's progress, its frame from 30 % to full brightness, in the hud's blue; a hold action with no quick slot shows the fill at the crosshair | - | - |
| The settings | a hold is a row of its own beside its tap row ("Quick access slot 2" beside slot 1), linked to it; it is set by selecting the row and pressing a key, and it stays a hold | [Steam, 2024-11-20](https://steamcommunity.com/app/1643320/discussions/0/4626980689722536937/); `BindedPlayerMappableOption` ([dump](https://github.com/Kein/Stalker2/blob/main/Source/Stalker2/Public/InputMappingSettingsElementModels.h)); `CustomizeControls.cfg` keeps a trigger per row ([input.md](https://github.com/noahsemus/stalker2-modding-harness/blob/main/harness/docs/input.md)) | confirmed (the launch build) |
| Ours | the Bindings window's lists get a "(hold)" row under each action that may be held; a press on it, then a key, binds that key as the action's hold; the keyboard picture writes both actions on the key (A1). Saved in `user.cfg` (`srp_hold_binds`, a console string, as `srp_voice_mutes`) | - | - |
| Time dilation | none: real time | `bAffectedByTimeDilation = false` | engine default |

Not pinned: S.T.A.L.K.E.R. 2's own quick-slot hold time (only a mod's 400 ms is public), and how
its indicator looks. Pinning either takes its game files (Zone Kit's `dump_imc.py`), which this work
does not use.

### What is built (exe patch 258, `hold_keys.rs`; client_patch.md 3.122)

Two defaults are the owner's to change (2026-11-29): the hold time's, 0.4 s (`HOLD_TIME_MS`; each
player sets his own with the slider), and no default hold pairs (every hold starts unbound).

- **The player sees:**
  - Settings, Controls, Bindings: under each action a hold may fire, a "(hold)" row with the hold's
    key. A press of it waits for a key (its box orange): the next key pressed is the hold's, or a
    key of the window's keyboard pressed with the pointer. Esc ends the wait; a second press of the
    waiting row takes the hold's key away. The keys that cannot take a hold are faded while it
    waits, and one pressed anyway is edged red. A key that is another hold's is asked about first
    ("... Move it?"). A key of the keyboard shows its hold's action under its own, past a dashed
    line (A1). A hold set here is in effect at the Settings' Apply, as a row's key is, and kept
    in `user.cfg` then (`srp_hold_binds`); Cancel, or leaving without Apply, throws it away.
  - Default settings (the Controls tab's button) fills the window: every row its default key, no
    hold a key, the hold time 0.4 s; Apply keeps them, Cancel puts back what was there (the owner,
    2026-11-29: "I press default settings, then cancel, but default settings are still set"). The
    game's own button bound the default keys at once (`set_default_controls` 0x2078A0 on the
    binder, then `apply_key_bindings`, 0x1FF864..0x1FF87E), which no Cancel took back.
  - An action with no key of its own that is a key's hold is not "unbound" (the owner, 2026-11-29:
    "unbound is actually bound to hold"; "maybe UI can somehow grey out item 6 considering (hold)
    was used", then of the row dimmed with its box empty "it looks like it is unbound"): its own
    key box in the window says "Hold G" in the hold rows' dimmer ink (a press still asks for its
    key, which then shows as any key); a text's
    key name for it (the lobby's quick place badges, `{QUICK_USE_n}`) reads "Hold G"
    (`st_srp_key_hold`), and so does the match hud's quick cell (first built as the hold's key
    alone; the owner: "it shows both as G, one should be hold G").
  - A long label fits (the owner: "make sure Hold X1MB can also fit in"). The text is short in
    every language ("Hold %s", "Держать %s", "Trzymaj %s"; the longest key names are "Backspace",
    "Shift Dir.", "NumKropka"). The hud's cell writes its key on one line (the stock field wrapped
    "Hold G" at its blank and showed "Hold"), as wide as the text, inside the cell's own column,
    a point smaller at a time (to 8) while it is wider than the column. The lobby's badge is a
    point smaller at a time (to 8) while it is wider than its slot. The window's key boxes are as
    wide as the widest "Hold <key>" shown.
  - The hud's quick cells are filled again when a binding changes, a key's or a hold's (the owner:
    "when changing settings in game, UI doesn't update"): the game makes a cell's value, its key's
    label in it, only when its item's state changes (`update_quick_slot` 0x23A280), so the stock
    game too kept an old key in a cell after a rebinding in a match.
  - Settings, Controls, Bindings: a "Key hold time, s" slider in the window under the kinds' chips (since
    2026-12-19, mouse-options.md; before, over the Bindings button), 0.20 to 1.00 in steps of 0.05, typed
    or dragged (0.40 by default, which Default settings puts back), saved by the tab's Apply as its other
    sliders and kept in `user.cfg` (`srp_hold_time`).
  - In a match, a key with a hold: a short press does its own action at the release; held for the
    hold time it does the hold's, for as long as it stays down. While it charges the hud fills the
    quick cell of what the hold will fire, in the hud's blue from 30 % to full strength: a quick
    use's own cell, an item key's item's, the grenade key's first grenade's. A hold with no cell
    (spot, a weapon slot, reload, use; an item the kit has not) fills a ring at the crosshair. The
    key's own action's cell shows nothing. A fired hold flashes once. (First built as B1, the fill
    on the key's own cell; the owner, 2026-11-29, G his medkit's key and the grenade's hold: "the
    medkit was filling in with the animation, not the grenade".)
  - A key with no hold: exactly as before, at once.
- **Which actions:** a hold may fire the six quick uses, patch 149's sixteen item keys, the grenade,
  spot, the two weapon slots, reload and use (`Hold`). A key can take a hold when its own action is
  one of those but use, or it has none (`Tap`): use is held down for what it does, as movement,
  fire and aim are, and a key held down for its own action is never delayed. Such a key's hold
  binding does nothing while that is so (a table made before the key got that action).
- **The machine** (`Machine::step`, one function over every state and event):

  ```
  Idle     --down, or a held tick with no down before it--------> Pressed
  Pressed  --held tick, the time not reached--------------------> Pressed
  Pressed  --held tick at or past the time--> the hold's down---> Holding
  Pressed  --up--> the tap's down (none for a key with no tap)--> Tapped (Idle with no tap)
  Holding  --held tick--> the hold's held state-----------------> Holding
  Holding  --up--> the hold's up--------------------------------> Idle
  Tapped   --the next frame's end--> the tap's up---------------> Idle
  Tapped   --down--> the tap's up-------------------------------> Pressed
  Pressed, Holding --a frame without the key--> nothing---------> Idle
  any      --its hold binding changed--> nothing----------------> Idle
  ```

  - "A frame without the key" is every way a key goes without its up: the focus lost (the
    keyboard's states are cleared and no up comes, `keyboard::execute` 0x3B9054..0x3B9066), the
    menu, the chat or the console taking the keys, the match's end. Nothing fires then; the hold
    just stops, as the game's own held key does there (its events are no longer in the ring).
  - The handler's frame (`on_after_processing`'s start, after the keys are handed out and before
    the input is built) ends every key's frame and pushes a tap's up.
- **Where:** three sites, no fixed addresses in the code (`sites_026g.tsv`):
  - `hold_keys.key` 0x23FE37, `on_keyboard_action` right after the binder's answer: a key with a
    hold is the machine's and leaves by the function's exit (0x23FF3E), so its own event is not
    pushed; what the machine decides is pushed as the game pushes a key's (`push_back` 0x242580,
    `process_dependent_actions` 0x240170);
  - `hold_keys.frame` 0x241170, the handler's frame;
  - `options.key` 0x2015E3, the main menu's own key handler: the window's wait for a hold's key;
  - `hud.cell_key` 0x239DB3, `create_slot_value`'s pick of a quick cell's key label: for a quick
    key with no key of its own that is a key's hold, the name the game translates into the label
    is `st_srp_quick_key_n` (`{QUICK_USE_n}`: "Hold G"), and the lookup is passed (exit 0x239DF6).
  Patch 212's `{NAME}` expansion (`key_prompts.rs`) names a hold alone "Hold <key>", and the
  bindings a scene's texts were made with now count the holds, so the lobby's and the hud's texts
  are made again when a hold changes.
- **The table and the hold time** have one owner (`HoldKeys`): read once from `user.cfg` after the
  file ran (`configs.texts`: `srp_hold_binds`, and `srp_hold_time` in seconds, taken to the
  slider's nearest position), changed only by the Settings' calls at `options.callback`. The
  window's (`srp_hold_wait`, `srp_bind_hold`, `srp_move_hold`, `srp_unbind_hold`, and the tab's
  `button_default_controls`) change the window's own copy of the table; the Settings'
  `accept_changes` puts it in effect (the machines of the keys it moved reset, the file written)
  and `cancel_changes`, or the menu closed, throws it away. The slider's (`srp_hold_time` with
  hundredths of a second, answered with `root.srp_slider_option`) is sent by the tab's Apply and
  writes the file. A key is one hold's at most. A value typed in the console later is read at the
  next start.
- **The hud** is told `root.srp_hold_charge(place, permille)` (a call of its own, not a phase of
  patch 77's activity: a slot's item goes on showing its own state under the fill).
- **Not built:**
  - a hold on a mouse button (the side buttons, the wheel's click): the window refuses one. It
    is no small step from the keyboard's: the buttons come as messages of the input world's queue
    (`dispatch_mouse_buttons` 0x3B9920) to `on_mouse_key_action` (0x23FF50), whose kinds are
    other numbers (0 down, 1 up, 2 held) and which asks the binder for kinds 1, not the
    handler's. It needs: whether a button down gets a held message every frame and what a lost
    focus does to it (`mouse::execute` 0x3B9680, not read); a second site there with its own exit;
    `Key` and `srp_hold_binds`' records wider than a byte (a button's code is 151h + n); the
    window's rule for the mouse's keys (picked on its picture, as a click cannot be awaited).
  - the action selector's part (a key pressed with the pointer offers the stock actions alone);
  - the keys other handlers read before the player's (Tab, the kit keys, the Dead Man's Switch's
    throw key at the game world's handler) see the key itself, at once, whatever its hold.
- **Checks:** none run on the final code (the owner, 2026-11-29: at the release). The exe and both
  movies build. Written: the crate's unit tests (`hold_keys::tests`: the machine, the table, its
  text; they passed once, before the last edits), `check_hold_keys_026g.py` (Unicorn, never run, the
  `hold-keys` row: the window's calls, the menu's key, and the keys frame by frame through the
  game's own `keyboard::process`, `on_keyboard_action` and input builder in both exes: a key with no
  hold event for event as the original, a tap, a hold, a release at the time, the focus lost,
  spot, use, a key with no tap, an item key, the hud's calls, the slider's call and a hold at
  0.2 s). Not written: Ruffle steps for the hold rows, the slider and the hud's fill (the
  `keys-window`, Settings and hud harnesses pass no holds and do not answer the slider, so they see
  the movies as before).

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
- Part 3: the exe (patch 258), the main menu and hud movies and four dictionary texts
  (`st_srp_hold_row`, `st_srp_hold_move`, `st_srp_hold_time_option`, `st_srp_key_hold`), together: an old exe ignores the window's hold calls and
  gives no hold rows, a new exe with old movies has no way to set a hold. Nothing of a match, the
  server or a world changes: no `simulation_changes.tsv` row.
