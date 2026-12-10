# Lobby actions shown at once (prediction)

The rules the movie, the server and the tests follow. Owner, 2026-11-09: waiting 100-200 ms
for each lobby action (buy, take off equipment, ...) "feels horrible"; the client does the
checks and shows the result at once, and goes back if the server says no. Independent of the
Rust networking stages (`PLAN-RUST-CLIENT.md` T4-T8). Action prediction uses the existing transport.
Code: `Guesses` (the state: the server's, the guesses, their answers), `LocalPlayerProfile` (the
senders, the drawing, `answerTake`), `Relocation.placed`, the server's `action_answer`
(`lobby.md` §2.16.8) and `rules::relocate`; checks: `scripts/lobby-prediction/check.sh`, the
lobby server's `prediction_tests`, the session rules' tests.

- **Before:** the movie sends a request through the exe and changes nothing until the server
  pushes the new state (`89` inventory, `87` account and kits, `8B` money); a refusal is `84 <op>`
  and the same pushes. Only a paperdoll drop showed its item at once (`ItemDragSlot._isTemponary`).
  The exe also locks the panel a request comes from until the server's answer
  (`set_ui_element_lock_state` 0x229400: the paper doll for a move, the shop for a buy, the
  inventory for a sale), so the next action waited for the answer as well.
- **Authority:** the server, as now. The movie only shows its guess before the answer; what the
  server pushes is always what is finally shown.
- **Who guesses:** the lobby movie, from the server's state, after the checks it already runs
  before it sends (slot fits, money, ...). An action its checks refuse is not sent, as now. Its
  prices are the ones its dialogs show.
- **Predicted:**
  - item moves of the shown kit's items that are no stack (put on, take off, onto a taken slot,
    the two weapons changing places), every move of the request; a guess is the server's rule
    (`rules::relocate`): the item leaves every slot it was in, a slot it goes into is emptied first
    (its item back to the inventory); not covered slots (a suit): the server's kit puts them right;
  - a buy (the buy dialog's OK, `MessageAsk`): into the inventory (any item; a stack's units added
    to the stack owned, else a new stack), or an item that is no stack into a kit slot; its cost
    (the dialog's price a step, times the steps) off the silver;
  - a sale (`MessageAskSell`, the inventory's Sell all): the item out of the inventory and off the
    kit, or a stack's units taken off it; its pay (the dialog's) on the silver.
- **Not predicted:** stacks moved into the kit (ammo, pockets: below), a stack bought into a slot
  (that is the ammo panel's request), bundles. Skills: the skills window already shows the points
  set at once (its buttons off until the answer); a reset's effects (stats, pockets, carry, slots)
  are the exe's, worked out from the server's skills, so a guess would show the tree reset with the
  old stats. Autobuy: its box is the click; the server's answer sets the same. The active kit: the
  movie never has the other kits' items (`setup_player_profiles` gives names and levels;
  `profile_changed` 0x2A6010 only sends `49 02`, the kit is drawn at its ack). Never:
  drop cards, premium offers, renames, name checks (their result is the server's draw or
  unknown to the client). There is no repair (`47 03` is refused).
- **Stacks, why not:** the ammo panel's request (`apply_profile_items` 0x2A5850) goes out at every
  ammo or pocket drag and swap (`AmmoShareLite.updateElement`, `swapElements`) as well as its
  Accept, all through `setAmmo`. The exe puts first a take-off of every ammo and pocket slot its own
  copy of the kit holds (the server's last), so a second quick change is built on an older kit.
  The movie cannot send the list itself through `relocate_item` (0x288D60) instead: that drops
  every row whose item id the exe's own inventory lacks (the panel's rows of a stack not owned, id
  0, the rounds to buy), sends `count_in_inventory` 1 (the rounds wanted in all are lost) and adds
  take-offs from its own kit (re-kit `abi_inputs.tsv`). So a stack's change waits for its answer,
  its panel locked by the exe, as before.
- **The exe's lock:** the exe locks the panel inside the call that sends the request; right after
  a guessed request the movie unlocks it again (the root's `set_ui_element_lock_state(element,
  false)`): the paper doll after a move, the shop after a buy (and the paper doll after one into a
  slot), the inventory after a sale. A request not guessed keeps the exe's lock.
- **Moves built on an older kit:** the exe adds take-offs to a move from its own copy of the kit
  (the items a suit covers, the pockets over their count; `relocate_item`), the server's last. With
  the panel usable at once, such a take-off may name an item a move still waiting for its answer
  took off already: the server takes a take-off of an item worn nowhere as done, nothing changed
  (`rules::relocate`); one of an item worn in another slot is still refused.
- **A bought item is usable at once** (the owner's, 2026-11-09: no waiting for its id): it can be
  moved, put on, sold again before the server has named it. Its id is the movie's (from
  0x70000000 up: above any the server gives, an int as the movie keeps ids) until the buy's
  answer; a move or sale of it is shown at once and held, then sent with the server's id: the
  item of the bought dict id that the server's inventory has at that answer and had not at the one
  before, in id order (a stack: the stack of its dict id, new or not). The held requests go in the
  order they were made, each with its own mark. A buy the server refused (no new item) drops the
  requests held for its item, and their guesses with it. The ammo panel's rows name a stack the
  movie bought by guess as item 0 (the server takes a stack by its dict id then).
- **Guessed ids never sent:** a guessed id never leaves the movie. Every exe call that names
  the account's items goes through one place: the panel's relocate function and the sale
  (`LocalPlayerProfile`), and every other one through `LocalPlayerProfile.itemCall`, whose table
  `ITEM_ARGS` names the calls and which arguments are item ids (the results screen's
  `use_drop_card`, the upgrade window's, rerolls, donor upgrades, the form switch, Sell
  duplicates; `scripts/lobby-prediction/check.sh` fails on one made with
  `ExternalInterface.call`). Each goes through `Guesses.guess`: a guessed id named already
  (kept for the movie's life: a window opened on the item before the answer still has it) is
  sent as the server's; one whose buy waits holds the request until that answer (sent then; a
  call alone, with no mark of its own); one whose buy made no item, or was waiting at a reset
  (`K1;0`), is never sent. The order kept is that of the requests held for the same buy: a
  request naming no item still unnamed goes out at once, before ones held earlier (two
  requests on the same slot or window within one round trip, one on a just-bought item and one
  on an owned one, may reach the server in the other order). A caller that waits for its call
  (`itemCallTold`: the results screen's card) is told when it goes out and when it never will,
  and leaves its waiting state then. Rev84 had it for moves and sales only: the
  results screen's card bought from its slot (`cardBought`) came at once with a guessed id, and
  the screen used it at once, so the server refused `46 03` (a card the account does not have:
  logged as an id the lobby guessed). The buy itself was made: the player kept the card, and the
  slot greyed for that match.
- **The mark:** right after a guessed request the movie asks `3B` at 2 097 500 000. The server
  takes a client's requests in the order sent, so its answer, one `91` row `K1;1`, comes after the
  request's pushes or its `84` (all on the lobby's ordered channel). The mark is the movie's own
  request, so an exe that sends nothing (no move while a match is found) still gets the answer.
- **What is shown:** the kit, the inventory and the silver, each the server's with every guess not
  yet answered made again on it, in order. The guesses are made again on the server's state as it
  was at the last answer (or its latest while no guess waits), never on a push that came between:
  such a push may hold some of the waiting requests already, and a buy or a sale made again on it
  would show twice. A push that comes while guesses wait is kept and shown at the next answer. A
  burst of clicks never shows an older state in between.
- **One item, one item's work** (the owner, 2026-12-05: "1-2 frame freezes" when changing a
  modifier or upgrading). The exe hands the movie the whole inventory (`setup_inventory_data`,
  `fill_inventory_contents` 0x288520) after a modification's offer (`83 46 07`), its choice
  (`83 46 08`) and an upgrade (`83 46 09`) as well as at the server's `89`. Each change touched
  one item or none (the offer changes only the item's `reroll_time`, which srp keeps at 0), but
  the movie rebuilt every item: its texts (`InventoryList.updateItem`: the tooltip, each
  modifier's lines), the list (filtered, sorted, a new data provider), the search words and the
  duplicates. In Ruffle with 300 items that each have two modifiers, this took about 40 ms a time:
  once at a Change (at its answer since rev84, at the offer before) and again at the choice. Now:
  - an inventory equal to the one drawn last (`Guesses.same`: every field the exe gives, the
    movie's own additions to its entries left out) is not drawn again (`LocalPlayerProfile.drawParts`),
    whether it came from the exe, the server or a guess its answer confirms;
  - one that differs rebuilds only the items whose entry changed (`InventoryList.setupInventoryData`
    keeps each item's last entry); the list, the search words and the duplicates are still made
    for the whole inventory then (in Ruffle, about 15 ms of the 40 at 300 items);
  - an item drawn alone (`update_inventory_item`) is rebuilt at the next whole inventory.

  `scripts/lobby-prediction/check.sh` counts the items rebuilt for a Change (the offer, the
  answer, the choice): rev84's movie rebuilt all 40 each time; now none for the offer and one for
  the choice.

  Patch 294 (`client-patches/README.md`) stops the exe from building and sending the whole
  inventory after those three answers:
  - the offer sends nothing;
  - the choice sends its item alone (`update_inventory_item`), or the whole inventory when that
    item is attached to another;
  - the upgrade sends nothing when the movie showed its result at once (`craft_item`'s fourth
    argument), because srp's `89` follows it. When the movie could not show it, the upgrade sends
    the whole inventory, as before.

  The exe's one item goes through the guesses as a whole inventory does
  (`LocalPlayerProfile.fillInventoryItem`): the server's state is updated (one array while no push
  waits, so the next answer finds nothing changed), the guesses are laid over it, and the item is
  drawn as shown when only it differs from what was drawn. A choice (its guess and mark, the exe's
  item, the answer) therefore rebuilds the item once and never remakes the list. The movie's
  one-item path (`InventoryList.updateInventoryItem`) remakes the list only when the
  item's place in it can differ: what it is sorted and filtered by changed, or a search, the craft's
  donors or a given list picks what is shown. Otherwise it redraws the item's tile. It remakes the
  search words when the item's bonus kinds changed, and the duplicates button follows the item. An
  item the list lacks is drawn with the whole inventory. A guessed donor upgrade and the server's
  `89` that confirms it compare equal (the exe's floats within their precision), so the answer
  draws nothing again. `SKHID_LOBBY_TIMING=on` logs each lobby movie call's time in
  `srp_patches.log`: the whole inventory's build and its movie handler, one item's, and any other
  call of 1 ms or more.
- **A kit change draws what differs** (the owner, 2026-12-06: no jolt at a click on equipment and
  none when the server's answer comes). Every kit change cost three long frames whatever changed:
  the click's, the answer's and, a moment later, the presets list's. The exe's timing
  (`SKHID_LOBBY_TIMING=on`, `client-patches/README.md`, patch 294) now times the movie's own
  advance, and showed where they went: the paper doll drew every cell again two or three times a
  frame (a pocket's cell with its slider costs most: 14 to 18 of them a frame), the inventory's
  list drew every tile, and the answer, though it held what the guess had shown, did both again,
  with the kit tabs, the missions and the ammo panel. Now:
  - **Cells by key.** The profile gives the paper doll a slot's item as the same object while the
    item shows the same (`LocalPlayerProfile.createItem`: its `ItemData.stamp`, a stack's count,
    its lock; the inventory gives an item a new stamp when it makes it and when its entry
    changed). `PaperDollBase.draw` draws a cell again only for another object, another lock or,
    for a pocket, other pockets' rules, and when the slot is no longer as it drew it (a drop shown
    before its request, a drag). The quick places' labels, keys and the tank's picture are set
    once a draw and only when they differ; a slot told the state it has draws nothing
    (`ItemDragSlot.setState`). The cells are drawn in the call that draws the kit, the one that
    tells the exe's character (`drawKit`), not at the movie's next frame: the owner (2026-12-06)
    saw the armour on the character before the slot showed it.
  - **Tiles by key.** A kit change no longer tells the list to draw itself whole: the tiles of the
    items put on or taken off are drawn (`InventoryList.redrawItems`), and the chosen item's card.
    The presets list's answer draws the tiles whose loadout badge changed.
  - **An equal kit draws nothing.** A kit is drawn only when what it shows differs from the kit
    drawn (`kitContent`: its fields, the pockets' rules, each item's slot, a stack's count, a
    lock), whether a guess or the server gives it. The server's kit as the guess showed it gives
    the paper doll nothing; the presets are still asked for it. The same holds for what else
    comes with every account of the server's: the kit tabs (`ProfileSelector.setupProfiles`), the
    perk marks, the missions (`set_quest_reward_multiplier`), a pocket's count told by the ammo
    panel.
  - **The ammo panel when it is seen.** Closed, it is told at every kit change and every weight
    and seen by nobody: its rows are made from its last word when it is opened, and before
    anything asks it for one (`AmmoShareLite.fresh`: a pocket's swap on the paper doll, its
    request).
  - The mark's answer still comes as a ranking row, which `PlayerRanking.fillPlayers` gives the
    profile before anything of the ranking's: with nothing to draw it costs the comparison of the
    server's inventory with the one drawn (`Guesses.same`), a few milliseconds for a large
    account.

  Measured in the game (a headless client, an account of 268 armour pieces, the Equipment filter
  open, the same double clicks before and after: each puts on another jacket, pair of gloves or
  pants, 20 to 24 of them a run after a first round left out; four runs before, three after;
  each run's median of the movie's work a frame, its advance and the calls into it, an idle
  frame's being 7 to 10 ms):

  | frame | before | after |
  |---|---|---|
  | the click's | 50 to 61 ms | 17 to 20 ms |
  | the one after it | 22 to 30 ms | 8 ms |
  | the answer's | 89 to 107 ms | 17 to 19 ms |
  | the one after it | 20 to 23 ms | 8 to 12 ms |
  | the presets list's | 62 to 81 ms | 10 to 12 ms |
  | the one after it | 13 to 15 ms | 7 ms |
  | above the idle frames', from the click to 1.5 s after | 237 to 289 ms | 50 to 65 ms |

  The click's frame was 39 to 47 ms longer than an idle one and is 8 to 12 ms longer; the
  answer's was 62 to 72 ms longer and is 1 to 2 ms longer; the presets list's was 18 to 43 ms
  longer and is 0 to 3 ms longer. What the click's frame still holds: the request (the exe's
  relocate_item and its panel lock), the guess's two tiles and one or two cells, the chosen
  item's card and its buttons, the ammo panel's count of what is owned. The answer's: the
  comparison of the server's inventory with the one drawn (about 4 ms of `Guesses.same` for this
  account) and the weight row. The paper doll's and the inventory's panels at a run's end are the
  same picture before and after, pixel for pixel. `scripts/lobby-prediction/check.sh` holds the
  rules (a cell that keeps its item is not drawn again, the list not drawn whole, the server's
  kit as guessed gives the paper doll nothing, a refusal is drawn).
- **The loadout marks follow the kit shown** (the owner, 2026-12-06: "roman literals don't swap
  with the equipment swap and wait for server"). The roman numerals on an inventory tile (and on
  a craft window's slot) name the loadouts that use the item. They were the presets list's word
  alone (`U` rows), which comes after the answer: an item put on got its numeral, and the one
  taken off lost it, a moment after the kit showed the change. The rule is the server's
  (`session`'s `presets::uses`): the active loadout uses what a kit of the account holds, another
  loadout what it would put on. The movie has only the shown kit's items, and an item one kit
  lets go may be in another, so the list now also says which kits hold each item (the entry's
  bits 5 to 7, `lobby.md` 2.16.4). `LocalPlayerProfile.showUses` makes what is shown: the
  server's list, the shown kit's bit of each item taken from the kit as it is shown (a guess on
  it too), the active loadout's bit set while any kit holds the item; the other kits and the
  other loadouts are the server's. So the marks change at the click with the cell, the answer
  and the list that say the same draw nothing, and a refusal puts them back with the kit. The
  sale's question and Sell duplicates read the same. The movie has no other roman numeral
  (`Util.getRomanNumeral` has no caller; the kit tabs' level is a number the exe gives with the
  account, `setup_player_profiles`, and still comes with the answer). A list without the kits (a
  server before them, or no kit holding anything) is shown as the server said it.
- **Reset:** every lobby sign-in (a first one or a reconnect) ends with `K1;0`: the movie drops
  every guess (held ones too) and shows the server's state. Nothing is reset by time.
- **Presets:** the presets list is asked again for the server's kit only, not for a guess.
- **A sold upgrade:** the exe's sale ack (`on_item_sold`) is answered from the server's last
  inventory, the item it names being off the list already.
- **Old movies:** none (one supported client version); the server and the movie ship in the same
  release. A `K1` row reaches no other window (`PlayerRanking.fillPlayers` takes it first).

### Rerolls and pending changes

Each inventory instance owns a persistent 32-bit cursor. Creating the item initializes
it, and migration 29 initializes existing items. Sign-in sends the cursor, current
silver price and paid-offer status of eligible items in S2 ranking rows. A W2
row identifies the item of a following native dialog response. Opening a dialog,
reconnecting and choosing a paid option preserve the cursor.

A paid reroll or donor upgrade advances the cursor once using unsigned 32-bit
arithmetic. Both peers compute next(s) = 1664525 × s + 1013904223 modulo 2³².
They draw from the same modifiers, sorted by ID, excluding defaults and occupied
kinds. The draw's working state starts at s XOR 0xa511e9b3. Each choice advances
it and takes a ticket modulo the sum of the eligible weights. Later choices prefer
kinds the offer has not used. Spending and the cursor advance are committed together.
A refusal preserves the server's cursor. Ordered marks reconcile rapid clicks.
A previously paid offer survives closing the dialog or reconnecting.

The native modifier-object builder (0x229A40) adds the source record's ID to
the movie row just after creating the object. Inventory, donor results, reroll
windows and offered rows all use it. The movie sends that ID back for a
predicted row. A display-only row uses its native slot index and waits for
the authoritative offer. A reroll requests up to three distinct bonuses. A donor upgrade requests one.

The clock by the balance is visible while predicted changes await their ordered marks.
Hovering explains that unconfirmed changes can be undone.
