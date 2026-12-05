# The lobby view: a fast view, a slow server (design)

Status: a design to discuss. Nothing here is built. It follows `lobby-prediction.md` (the movie's
guesses, #3186) and `lobby-dress.md` (patch 300, #3274) and says what replaces them.

The owner, 2026-12-05: "an interface with a fast view and slow server, which should be eventually
consistent with our view". Earlier, all binding:

- "shouldn't this be a queue of some kind of items equipped, slots swapped, etc ... which can then
  apply however";
- "visual + pocket swaps happen immediately", "so that player doesn't notice that something changes";
- "the main goal is to not cause or even better to reduce lag after re-equip";
- "an item that is not rendered anywhere (medkit, other items) shouldn't affect anything";
- equipment "properly loaded ... hold it in memory ... before the player even selects it", but
  "players have a lot of equipment, so we shouldn't load everything, be smart; first we need to know
  how much we even can";
- holding a new look back until its textures load: rejected ("this would add more lag").

## In short

- The lobby gets one **view**: the kits, the inventory and the silver as the player sees them. A
  click changes the view at once. The panels and the 3D character both draw the view and nothing
  else; neither works anything out for itself.
- Between the view and the server there is one **queue of operations**. One click is one
  operation (it may be several moves for the server). The server answers them in order. The view
  is always "what the server last confirmed, plus every operation still waiting".
- A confirmation changes nothing on screen: the view already showed it. The only thing a player
  can see change without clicking is a **refusal** (or a change made elsewhere: a reward, another
  session).
- The character has one rule: show the **newest** look the view asks for. A look that is no
  longer wanted is never shown late. A change that does not change the weapon in its hands never
  makes a new player, so the idle never restarts for it. A change of something the character does
  not draw (a medkit, ammunition, a pocket) reaches the character as nothing at all.
- Today there are three predictions that do not know each other (the movie's guesses, patch 300's
  armour, the workbench preview) and two whole redraws a click. The measurements below show what
  that costs: a 50 to 66 ms frame at the click and a 69 to 134 ms frame at the answer (a normal
  frame is 13 ms), and 31 of 69 changes in the owner's test fell off patch 300's fast path.

## What happens today

### The path of one click

```
movie: drop / double click
  |  Guesses: the guess shown (the whole paper doll and list drawn again)
  v
exe: relocate_item 0x288D60  -- adds its own moves (below), locks the panel
  |  patch 300 `asked`: an armour-only list is dressed now
  v
46 00 on the lobby link (sent at its 500 ms tick)  +  the movie's mark (3B at ACTION_MARK)
  v
server: rules::relocate, then the account pushed whole: 89 / 87 / 8B, then the mark's 91 row K1;1
  v
exe: the account parsed; setup_profile 0x284B10 for the character (a whole new player unless
  |  patch 300 `compare` finds the kit it dressed); the movie handed the whole kit again
  v
movie: Guesses.answer: the server's state drawn (the whole paper doll and list again)
```

### Three predictions

| who | what it predicts | from what | what it draws |
|---|---|---|---|
| the movie (`Guesses.as`, #3186) | moves of items that are no stack, buys, sales, rerolls | the server's state at the last answer, its own guesses replayed on it | the panels |
| patch 300 (`lobby_dress.rs`) | moves that are armour only | the account as the server last sent it, **not** the movie's guesses and not its own last click | the character |
| the workbench (patches 32, 45, 46 05's own write) | attachments, decals, camouflage | its own preview state | the weapon on the table |

They share no state. Each has its own idea of "the kit now", and each falls back to the stock
path (wait for the server, make a whole player) when a case is outside what it knows.

### The owner's test, 2026-12-05 (the fix build of #3289, an account with 268 armour pieces)

69 kit changes. The lobby packet log of the same run gives each request's moves; they pair one to
one, in order, with patch 300's `kit move asked` lines:

| patch 300 said | n | what the request was |
|---|---|---|
| a look worn lately put on at once | 20 | one armour move (masks, exo helmets) |
| its skin alone asked for | 18 | one armour move; shown after a median of about 500 ms (84..1021) |
| not an armour change | 10 | a torso and relocate_item's pocket moves (`13->13`, `14->14`; once `15->100`, `16->100` too) |
| not an armour change | 2 | the same item put in the slot it is in (nothing to do; still sent, still answered with the whole account) |
| not the lobby's own character | 8 | a torso and relocate_item's ammunition recount (`8->100 x240`, `100->8 x210`) |
| a player asked for | 11 | one armour move (once two: the mask off and a closed helmet on), made while an earlier player or skin was still being cooked |

So 31 of 69 changes left the fast path, 18 of the 31 torso changes among them. Why, read in the
code:

1. **One click is several moves, and patch 300 judges the list.** relocate_item adds moves of its
   own to the one the movie asked for: a take-off of what the item covers (0x288F34..), the other
   weapon when the two change places (0x28962D..), the pockets a smaller vest closes or shrinks
   (0x289A50..), the ammunition split again when the ammo bags change (0x289EB2..). `planned`
   returns None for any list with a move outside slots 0..6, so a torso with other pockets or
   bags "is not an armour change" although armour is all the character would draw of it.
2. **A misread on the same path.** `asked` takes the account from relocate_item's frame (+18h,
   written at 0x288DC1) and compares it with the menu's. The ammunition code reuses that stack
   slot (`mov [esp+18h], ebx` at 0x289DB0, `mov [esp+18h], ecx` at 0x289F60; a factor at
   0x28A042 and 0x28A0A3), so after a recount the frame no longer holds the profile and the click
   is called "not the lobby's own character". All 8 such lines are recounts; no recount is
   called anything else.
3. **The plan is made on the server's last kit.** `asked_of` reads the account's kit, which does
   not have the clicks still waiting for their answers. A click made before the last answer came
   is planned on an older kit (a put of what the server already has is "no change"; a put next to
   a waiting one is planned without it).
4. **One cook at a time, and every look in the queue is shown.** `dress` takes the fast path
   only when no query is held (`query == FFFFFFFFh`, nothing waiting). A click during a cook goes
   to setup_profile, which waits for the cook, then makes a whole player (0.5 to 2 s), and the
   next click waits for that one. Rows 36 to 46 of the test are eleven clicks in a row off the
   fast path: three torsos of cause 1 or 2 and eight single armour moves behind their players.
   A look arrives up to 2.9 s after its click (row 22), each older look shown on the way. In the
   run the chain ended at a pause of 2 s. The log does not say which of `dress`'s conditions
   failed for each row; a query held is the only one the rows before them explain.
5. **What is not drawn still makes a player.** The recount of rounds in slot 8 changes nothing
   the character shows and costs a whole player (the stacked branch `feat/lobby-dress-drawn-only`
   stops the remake on the answer, not the fall off the fast path at the click).

Worked example, a torso with one ammo bag less, clicked while nothing waits:

```
the movie asks:        {torso, inventory -> slot 2}
relocate_item sends:   {torso, 100 -> 2}, {rounds, 8 -> 100, 240}, {rounds, 100 -> 8, 210}
the movie's guess:     the torso in the paper doll, at once; the rounds unchanged until the answer
patch 300:             "not the lobby's own character" (the frame's slot reused): nothing dressed
the request waits:     up to 500 ms for the link's tick
the server's answer:   setup_profile makes a whole player: 0.5..2 s
on_player_ready:       the same weapons and pockets: the model goes on the shown player (the
                       idle goes on), about 0.7..1.6 s after the click
```

A torso that closes a pocket instead (row 7: `{pocket, 15 -> 100}`, `{pocket, 16 -> 100}` added)
ends the other way: the pockets differ, so the players are swapped and the idle starts over.

In the design this is one operation, `Equip {torso, slot 2}`. Its consequences (rounds, pockets)
are part of applying it, the panels show all of them at the click, and the character gets a new
look and nothing else, because rounds are not part of a look.

The exo helmets and the masks (rows 1 to 6, 14 to 18, 52 to 69): each switch is **one** move
(`{helmet, 100 -> 0}`). There is no mask move (the mask had been taken off earlier by the closed
Keeper, the one two-move request of the run: `{mask, 1 -> 100}, {helmet, 100 -> 0}`), no move for
the neck (it is part of the helmet's model) and none for the visor (the item's form, its own
request `46 0B`). Patch 300 did treat each as an armour change (two were the item already worn:
nothing to do): the first visit of a look was a skin cook, every later one a kept look put on in
the click's frame. A second click within a first visit's half second takes cause 4's path (read
in the code; these rows were further apart): the first look is put on late, then a whole player
is made for the second. What is left to feel there:

- two long frames a click, on every click of the run whatever patch 300 did: 50 to 66 ms at the
  click (51 of 69 at 50 ms or more; the others below the log's 50 ms threshold), 69 to 134 ms at
  the answer (median 91);
- on a first visit, the look about half a second late: the combined skin is finished a median of
  128 ms after the click, and put on a median of 359 ms (31..805) after that (the 14 first
  visits with both times in the log). Where that second wait goes is not known (the outer skin
  query's other work, or the dispatch of its callback);
- not proven, to measure: whether a model put on the player is drawn once with bones that are not
  this frame's (a kept look was last posed when it was taken off). The swap runs wherever the
  click or the query's callback happens to run in the frame. That would be a one-frame jump of
  the pose "sometimes", depending on where the idle is.

A true idle restart ("the players swapped") happened once in the run: row 7, a torso that
closed two pockets.

### The frames

| | measured | of it explained |
|---|---|---|
| the click's frame | 50..66 ms, the same whether patch 300 dressed, kept or did nothing | not patch 300's work. The movie draws its guess: a new data provider for the whole paper doll (`PlayerProfileBase.fillProfileItems`) and `itemsTileList.dataProvider.invalidate()` for the whole list (`showKit`) |
| the answer's frame | 69..134 ms, median 91 | the timed calls into the movie sum to a median of 21 ms (`fill_player_profile_items` 10..16, then a `ranking_set_data` of about 6, most likely the mark's row). The other 70 ms is not timed: `showKit(fromServer = true)` draws the kit again for every server kit, equal or not, asks the presets again and invalidates the list; the list is laid out after the call returns |
| the lobby's start | `setup_inventory_data` 69.8 ms; one frame of 835 ms during the first cook | not looked into here |

## 1. The model

```
   clicks                                   the server (slow, has the last word)
     |                                              ^        |
     v                                              | send   | pushes, answers
 +--------------------------- LobbyView (one owner) ---------------------------+
 |  confirmed: the server's state at the last answer                           |
 |  pending:   the operations sent and not yet answered, oldest first          |
 |  view  =  pending applied, in order, on confirmed          (never stored    |
 +----------------|--------------------------------------------- by anyone else)
                  | what changed in the view (may be nothing)
        +---------+----------+
        v                    v
  the movie's panels    the character
  (one cell, one tile)  (the newest look)
```

- **The view** is one value: the three kits, which one is shown and which is played, the
  inventory, the silver. It is what the player sees. Only `LobbyView` computes it.
- **The server** keeps the last word. Its state is `confirmed`.
- **The queue** (`pending`) holds operations. An operation is what the player meant by one click:
  `Equip`, `Sell`, `SwitchKit`. It is not a list of server moves: how it is said to the server is
  the sender's business, and it is said in one request.
- **The rule of consistency:**
  1. *At a click* the operation is checked against the view (the same checks the server makes).
     Refused here: nothing happens, nothing is sent. Accepted: it joins `pending`, the view is
     the old view with it applied, and what changed is drawn, all in the click's frame. A click
     that changes nothing (the item already there) is no operation.
  2. *The view may differ from the server only by `pending`.* It never waits for the server.
  3. *An answer* removes the oldest operation and makes `confirmed` the server's state. When the
     server did what we applied, the view is the same value as before: nothing is told to the
     panels or the character, so nothing can flicker. This is the normal case.
  4. *The view changes without a click* only when (a) the server refused an operation or did
     something else than we applied: that operation's effect goes, the later ones are applied
     again on the server's state, and the player is told why; (b) the server's state changed for
     another reason (a match's reward, a gift, another session): shown at the next answer, or at
     once when nothing waits; (c) the link was lost: every operation not answered goes.
  5. *It converges:* each sent operation gets exactly one answer, in order, or the link resets.
     With `pending` empty the view is the server's state.
- **What the server decides alone** (a drop card's content, a new item's id) is not guessed. The
  view shows the part that is known (the card gone, the silver spent, an item of that kind with a
  name of ours) and the answer fills in the rest in place. A name of ours never reaches the
  server (as `lobby-prediction.md`, "Guessed ids never sent": an operation that names an item not
  yet named is held, and sent at that item's answer).

## 2. The interface

Four sides, one owner. Rust-like; names are proposals.

### (a) Input: what a click means

```rust
/// A click, parsed once where the movie's call enters the exe. Ids are newtypes.
enum Intent {
    Equip { item: ItemRef, kit: KitIx, slot: Slot },      // the inventory, or another slot -> a slot
    Unequip { kit: KitIx, slot: Slot },
    SwapWeapons { kit: KitIx },
    Stacks { kit: KitIx, rows: Rows },                    // the ammo window, a pocket drag or swap
    QuickSlots { kit: KitIx, a: Slot, b: Slot },
    Buy { dict: DictId, steps: u16, seller: Seller, into: Place },
    Sell { item: ItemRef, steps: u32 },
    Attach { host: ItemRef, part: ItemRef, slot: PartSlot },
    Detach { host: ItemRef, part: ItemRef },
    Paint { item: ItemRef, what: Paint },                 // camouflage, a decal
    SwitchForm { item: ItemRef },                         // the visor
    Reroll(Reroll),                                       // open, roll, choose, donor upgrade
    UseCard { card: ItemRef }, Use { item: ItemRef },
    ShowKit(KitIx), PlayKit(KitIx), Preset { kit: KitIx, preset: u8 }, RenameKit { kit: KitIx, name: Name },
    Skills(SkillSet), Perk(PerkSlot), Autobuy(Autobuy),
}

/// An item as an operation names it: the server's id, or ours until the server names it.
enum ItemRef { Named(ItemId), Ours(TempId) }
```

### (b) The view, its owner and its one transition

```rust
/// What the player sees. A plain value: comparing two views says what to draw.
struct View { kits: [Kit; 3], shown: KitIx, played: KitIx, items: Items, silver: Silver }
struct Kit  { slots: [Option<Worn>; 23], name: Name }      // Worn: the item and, for a stack, its units

/// One operation: the intent that passed the checks, with what applying it needs.
struct Op { seq: Seq, what: Intent }

enum Sync {
    /// Nothing waits: the view is the server's state.
    Settled { server: View },
    /// `base`: the server's state at the last answer. `latest`: its newest push (it may already
    /// hold the oldest operation's result, so it is not shown before that operation's answer).
    Ahead { base: View, latest: View, pending: NonEmpty<Waiting> },
}
enum Waiting { Sent(Op), Held { op: Op, until: TempId } }  // held: it names an item not yet named

enum Event {
    Click(Intent),
    Pushed(Push),                 // 87 kits, 89 inventory, 8B silver: parsed into typed parts
    Answered(Seq),                // the mark's row: the oldest sent operation is done
    LinkReset,                    // a sign-in or a reconnect ended (K1;0)
    LobbyLeft,                    // the lobby menu unloads (a match)
}

enum Action {
    Send(Request),                // one request and its mark, in order, on the lobby link
    Draw(Changes),                // never empty
    Tell(Notice),                 // "the server refused: ...", "connection restored, n changes lost"
}

/// The only way the state changes. Total: every event in every state has a row below.
fn step(state: Sync, event: Event, rules: &Rules) -> (Sync, Actions)

/// The rule of one operation, used at the click and again when replaying. The server's own
/// (`session::rules`): one function for both sides, so a guess cannot differ from the answer.
fn apply(view: &View, op: &Intent, rules: &Rules) -> Result<View, Refused>
```

| state | event | new state | actions |
|---|---|---|---|
| any | `Click`, `apply` refuses or changes nothing | the same | none (a refusal: `Tell`) |
| Settled | `Click`, accepted | Ahead {base = latest = server, [op]} | `Send`, `Draw(changes)` |
| Ahead | `Click`, accepted | the op pushed (`Held` when it names an item of ours) | `Send` unless held, `Draw` |
| Settled | `Pushed` | Settled {server with the part} | `Draw` when the view differs |
| Ahead | `Pushed` | `latest` with the part | none |
| Ahead | `Answered(seq)`, seq the oldest sent | base = latest; names of ours resolved; held ops on them sent; the rest applied again on base (one that no longer applies waits for its own answer and shows nothing); Settled when none is left | `Send` for each released, `Draw` only when the view differs (then `Tell`) |
| any | `Answered`, another seq or none sent | as `LinkReset` | as `LinkReset`, and a log line: this is a bug |
| any | `LinkReset` | Settled {server = latest} | `Draw` when the view differs, `Tell` when operations were lost |
| any | `LobbyLeft` | Settled {server = latest} | none (the next lobby begins with a reset) |

`view(&Sync) -> View` is derived (it may be kept ready, written by `step` alone). `Changes` is
`diff(old view, new view)`: cells, items, silver, the look.

### (c) The two renderers

```rust
struct Changes {
    cells:  Vec<(KitIx, Slot, Option<Worn>)>,      // each paper doll cell that differs
    items:  Vec<ItemChange>,                       // Added(entry) | Changed(id, fields) | Gone(id)
    silver: Option<Silver>,
    look:   Option<(Look, Hands)>,                 // only when what the character draws differs
    waiting: Option<bool>,                         // the clock by the balance, when it flips
}

trait Panels    { fn draw(&mut self, changes: &Changes); }         // the movie: one call a change
trait Character { fn target(&mut self, look: Look, hands: Hands); } // section 5
```

- A renderer keeps what it drew (to draw the difference) and no idea of its own about the kit.
- The movie's side: `srp_view(changes)` updates one cell or one tile by slot and by item id. It
  holds the item cards it was given; a card for an item of ours is made from the dictionary entry
  (as the guess of a buy makes it today).
- The character's side takes a `Look`, never a kit, so a change of rounds or pockets cannot reach
  it: there is nothing in the type for it to arrive in.

### (d) The server link

- **Send:** one operation, one request, then its mark, on the lobby's ordered channel, by one
  sender. The request is built from the view the operation was applied on.
- **Answers:** in the order sent. Today's mark (`3B` at `ACTION_MARK`, answered by the `91` row
  `K1;1` after the request's pushes or its `84`, `lobby.md` 2.16.8) is enough: the oldest sent
  operation is the one answered. Proposed: the mark carries the operation's `seq` and the row
  echoes it, so a mismatch is seen instead of being put on the wrong operation.
- **Refusal:** no verdict is needed on the wire. The answer makes `base` the server's state; an
  operation the server did not do is simply not in it, and the view loses it. The `84 <op>` before
  it gives the notice its reason.
- **Resend:** never by the queue. The lobby link is the reliable ordered one; it delivers or it
  breaks.
- **Reconnect:** every sign-in ends with `K1;0`: `LinkReset`.
- **No timers.** Nothing is dropped or assumed after a time; only an answer or a reset ends an
  operation.

### Who owns the state

**The exe, in a safe Rust module. The movie becomes input and drawing.**

- The exe has everything the rule needs and the movie does not: all three kits (the movie has
  only the shown one's items, so it cannot show a kit switch before its answer), the game's item
  data (what covers what, the pocket layout, the bags), the moves relocate_item adds, the
  character, the link.
- The rule can then be the server's own code (`session::rules` is Rust): one `apply` on both
  sides. Today the rule exists three times: the server's, `Relocation.placed` (no covering, no
  layout), `lobby_dress::planned` (armour only).
- A typed state with one transition and unit tests, against plain objects in ActionScript; and a
  replay of the queue in native code instead of the movie's VM.
- It is where the Rust client goes anyway (`PLAN-RUST-CLIENT.md`, T8: the lobby's typed state).

**How the other side reads it without a second prediction:** it does not predict. The movie
calls `srp_intent(...)` at a click and draws nothing of its own; it draws when `srp_view(changes)`
tells it. `Guesses.as`, `Relocation.placed`, `RerollPreview`'s arithmetic and the workbench's
preview state end as operations of the one queue. Until the queue has moved (section 7), the
movie's queue is the one owner and the exe's character reads **its** view: at every stage there
is exactly one queue.

## 3. The operations

For every one: the answer is recognised by the mark sent after it, in order; a refusal removes
the operation and replays the later ones. "Look" says whether the character can change.

| operation (today's request) | at the click, the view | drawn | sent | look | a refusal undoes |
|---|---|---|---|---|---|
| put on, take off, move between slots (`46 00`, relocate_item) | the item in the slot; what it covers and what covers it off; pockets and rounds fitted to the gear | the cells that differ, the tiles' worn marks, weight, kit bonuses | one `46 00` with every move | armour: yes. The weapon held: hands. A second weapon behind the first: no | all of it, as one |
| the two weapons change places | slots 7 and 10 exchanged, their rounds with them | their cells | one `46 00` | hands | the exchange |
| pockets, grenades, medkits, artefacts: a stack into a pocket, two pockets exchanged (`46 00`, apply_profile_items) | the cells' stacks; the inventory's stack less | those cells, that tile | one `46 00` (the window's list, built on the view) | no | the cells back |
| the ammo window's Accept (`46 00`; rounds not owned are bought by the server) | the slots' rounds; the stack; the silver for rounds bought | cells, tile, silver | one `46 00` | no | rounds, stack, silver |
| quick slots, quick keys, a perk slot (srp's `3B` rows) | the order, the key, the perk | their marks | their row | no | the mark back |
| buy into the inventory (`47 00`) | an item of ours of that kind, or the stack's units; the silver less | one tile, the silver | `47 00` | no | the item and whatever was done with it since; the silver |
| buy into a slot (`47 00` with a slot; relocate_item from the shop) | as a buy, and the item in the slot | tile, cell, silver | `47 00` | as put on | both |
| sell, sell all, sell duplicates (`47 01`) | the item gone (off the kit too) or the stack less; the silver more | tile, cell, silver | `47 01` each | when it was worn | the item back in its slot, the silver |
| attach, detach a part (`46 01`, `46 02`), set its value | the part on the host; off its old host | the two tiles; the workbench weapon | its request | the held weapon: its model. Others: no | the part back |
| camouflage, a decal (`46 05`) | the item's paint | the tile; the workbench item | `46 05` | when worn or held | the paint back |
| the visor (`46 0B`) | the item's other form; the mask off when it closes | the tile, the cells | `46 0B` | when worn | the form, the mask |
| a modification: open (`46 06`), roll (`46 07`), choose (`46 08`), donor upgrade (`46 09`) | the silver; the offer and the choice by the shared cursor (`lobby-prediction.md`); the donor gone | the item's tile, the window, the silver | its request | no | the roll, the silver, the donor |
| a drop card (`46 03`), use an item (`46 04`) | the card or the item gone; what it gives is the server's | the tile gone; the result at the answer | its request | no | the card back |
| show another kit (no request) | `shown` | the paper doll's cells | nothing | the other kit's look | - |
| play with another kit (`49 02`) | `played` | the kit's mark | `49 02` | no (the look follows `shown`) | the mark |
| a preset onto a kit (srp's `3B` row; the server's `fill_kit`) | the kit's slots as the preset has them, fitted as the server fits them | the cells that differ | its row | yes | the kit as it was |
| rename a kit (`49 00`) | the name | the title | `49 00` | no | the name |
| skills set or reset (`48 00`, `48 01`) | the points; the kit fitted to the new slots, pockets, carry | the tree; cells that differ | its request | only when a slot closes | points and kit |
| autobuy (`49 01`) | the box | the box | `49 01` | no | the box |
| repair | there is none (`47 03` is refused) | | | | |
| a nickname, a report, the squad, quests | not the view: as today | | | | |

Notes:

- **One click, one operation, applied whole.** The moves relocate_item adds today (covering
  take-offs, the other weapon, the pocket trim, the recount) are consequences inside `apply`, the
  same ones the server derives (`relocate_covering`, `keep_to_layout_after`). There is no list to
  judge and no partial result to draw.
- **An item of ours** (bought, not yet named) can be worn, sold, painted at once. Operations on
  it are held and sent at its buy's answer with the server's id, in the order made. If the buy
  is refused they go with it.
- Bundles and premium offers are gone (#3176). Rounds bought by the ammo window are priced by
  the same table the buy dialog shows.

## 4. The frame budget

The target: a click never makes a frame longer than one refresh (13.3 ms at the owner's 75 Hz),
and a confirmation costs nothing because it draws nothing.

| | today (section "The frames") | budget | how |
|---|---|---|---|
| the click's frame | 50..66 ms | under one refresh; the lobby's own work under 3 ms | `step`: tens of microseconds. `Send`: a packet written. `Draw`: one or two cells and tiles in the movie (2 ms). The character: a pointer swap when the look is held (0.1 to 0.2 ms measured for on_player_ready's own swap), else a query started |
| the answer's frame, the guess right | 69..134 ms | nothing added | `Answered` gives no `Draw`. The push is parsed into `latest` and not handed to the movie |
| the answer's frame, a refusal | the same | under one refresh | the same small `Draw` as a click, in reverse |
| a look's arrival (a cook ends) | inside the 69..134 | under 1 ms | a swap at the start of the character's update |

What has to change in the movie for it:

1. **Cells and tiles are updated by key.** A paper doll cell by its slot, an inventory tile by
   its item id. No new data provider for the paper doll, no `dataProvider.invalidate()` for the
   list, unless the list's members or order change; a tile added or gone is put in or taken out
   at its place. The worn mark of an item is that tile's own redraw.
2. **A server state equal to what is drawn draws nothing.** Today the inventory has this
   (`Guesses.same`); the kit does not (`showKit(fromServer = true)` always draws, and asks the
   presets again).
3. **The mark's answer is not a ranking row drawn by the movie** (a `ranking_set_data` of about
   6 ms an answer): the exe takes it.
4. Texts (tooltips, modifier lines) are made when a tile is shown or hovered, not for the whole
   inventory at a fill (the 69.8 ms at the lobby's start; not a click's cost, a separate step).

Measuring it (`SKHID_LOBBY_TIMING=on`, extended):

- one line a click and one an answer: the frame's length, the exe's own time (`step`, the
  character), each movie call and its time, and **the movie's own advance** for that frame (not
  timed today: it is where the missing 70 ms must be);
- every lobby frame over 1.5 refreshes (today's threshold of 50 ms hides 14 to 49 ms frames: 18
  of 69 clicks left no line);
- at the lobby's end: the clicks, and how many frames over one refresh fell within a second of
  one. The target is 0. The baseline is the run above: 2 a click.

## 5. The character

### What it draws: the look

```rust
/// What the lobby character draws of a kit. Built by one function, `look_of(&Kit, &Items)`.
struct Look  { armour: [Option<Appearance>; 7], face: Face }   // helmet, mask, torso, back, legs, gloves, boots
/// The weapon in its hands: slot 7's, else slot 10's (base_player::initialize 0x2DADC6..).
struct Hands(Option<Appearance>);
/// What makes a piece look as it does: its kind and its paint and parts. Not its item id:
/// two items that look the same are one appearance (one cook, one kept skin).
struct Appearance { dict: DictId, paint: Paint, parts: Parts }
```

Ammunition, pockets, artefacts, grenades, a second weapon behind the first: not in it. This is
the stacked branch's `drawn()`, made the type the character takes.

### One owner, one transition

```rust
struct Stage {
    shown: Shown,             // what is on screen
    cook: Cook,               // at most one query of ours
    target: (Look, Hands),    // the newest the view asked for
    kept: Looks,              // skins held, within a byte budget
}
enum Shown { Nothing, Player { player: OwnPlayer, wears: Look }, Lent { back: Option<OwnPlayer> } }
enum Cook  { Idle, Skin { of: Look, query: Query, wanted: bool }, Player { of: (Look, Hands), query: Query } }

enum Event  { Target(Look, Hands), SkinMade(Query, Skin), PlayerMade(Query, OwnPlayer), Failed(Query),
              Ahead(Look), Frame, Lend, Return, Unload }
enum Action { Wear(Skin), Swap(OwnPlayer), CookSkin(Look), CookPlayer(Look, Hands), Keep(Look, Skin), LetGo(..) }

fn step(stage: Stage, event: Event) -> (Stage, Actions)
```

In words:

1. The target is what is shown: nothing to do.
2. The same hands, another look: a kept skin goes on at the next `Frame`. Not kept: its skin is
   cooked, the old look stays meanwhile. A cook already running is left to finish; its skin is
   kept, never shown unless it is the target by then.
3. Other hands: a whole player is cooked for the target; the old one stays until it is ready.
4. **Only the target is ever put on.** A look the player has clicked away from is not shown
   late, however the cooks finish. There is no queue of looks, so nothing to pile up.
5. `Wear` and `Swap` happen in `Frame`, at the start of the character's update, before that
   frame's bones are made: a model is never drawn with bones of another frame.
6. Every event has a row; none says "leave it to the game". The game's own setup_profile for
   this character becomes an event of this machine (the server's kit reaches the character
   through the view, like everything else). Patch 300's "not ours", "another kit", "a player
   asked for", "not put on" paths are gone, with their different behaviours.

### The appliers, from instant to slow

| when | what is done | time |
|---|---|---|
| the look did not change | nothing; the character is not told | 0 |
| the look is kept | `Wear`: the kept skin on the shown player | the click's frame (20 of 69 in the run) |
| it was cooked ahead (below) | the same | the click's frame |
| the same hands, a new look | `CookSkin`, the old look stays, then `Wear` | 128 ms median to the skin today, then the unexplained 359 ms; first target: under 150 ms in all |
| other hands | `CookPlayer`, the old player stays, then `Swap` in one frame | 0.5..2 s today; the armour's skin is kept or shared, so mostly the weapon's cost |

Not proposed: showing a single piece's own model over the body while the combined skin is cooked
(`lobby-dress.md`, "Not built"). It needs a second way to draw armour, skinned each frame. Cooking
ahead reaches the click's frame with the one way that exists.

### The crash of revision 85, made impossible

The crash: a kept player was put on a newer profile than the one its inventory was made from; the
game's removal (`inventory::unload_to_profile` 0x2FD2D0) walks the two together.

```rust
/// A lobby player of ours: the player, the profile it was made from, nothing else.
/// The profile is this player's alone from the moment it is made, and no function writes it.
struct OwnPlayer { player: Player, made_from: OwnProfile }
impl OwnPlayer {
    fn wear(&mut self, skin: Skin) -> Skin;   // model and material only; returns the old skin
    // no access to the profile or the inventory; dropped only through the game's own removal
}
```

- A look change touches the model and its material, the draw side, and nothing the game pairs
  with the inventory.
- A change that needs another inventory (other hands) makes another `OwnPlayer`. There is no
  third kind of change.
- The profile is ours from the player's birth, not one of the character's three copies that
  setup_profile rewrites (#3289 pins it at the first keep; here there is no moment before the
  pin). It lives in a small pool; a place is used again only when its player's last reference
  is gone.
- The check that exists (`check_lobby_dress_026g.py` runs the game's real unload_to_profile over
  the pair, in the two crashes' shapes) stays, run over every action of `step`.

### The idle goes on

- `Wear` does not touch the animation player (checked today byte for byte: the clip, its time,
  its weight).
- In `step`, `Swap` is made in one branch only: the target's hands differ from the shown
  player's. A test over event sequences holds it: no `Swap` while the hands are the same. So an
  operation that does not change the weapon in the hands cannot restart the idle, by the shape
  of the code and not by a list of cases.
- When the hands do change, the idle may be another clip (a rifle's, a pistol's). What is kept:
  the place and facing, the armour's look, no frame without a character (the swap is one frame).
  When the old and the new weapon use the same idle, the new player starts it at the old one's
  time, so it does not jump. To prove first: that the animation player's clip and time can be
  read and set at the swap (+750h, its mixing tree +E850h).

### Loaded before it is chosen, within what there is

What is known (the texture research): about 64 MiB of free texture-pool places without growing
the pool; a piece is 1 to 5 MiB; a median account has 14 armour pieces (34 MiB, it all fits), the
90th percentile 46, the largest 133 (the test account: 268). So: everything for most players, a
choice for the rest.

- **Kept looks by bytes, not by count.** Today the last four. Instead: least recently worn out
  first, inside a budget set at the lobby's start from the free places measured then, less a
  reserve. Each skin's size is measured when it is made. Keyed by `Appearance`, so two items
  that look the same share one.
- **Cooked ahead on the player's own signals, no timers:** the press on an item that a double
  click or a drag would put on (the press comes 150 ms or more before the operation), and the
  item under an open tooltip. `Ahead(look)` starts the cook when none runs. Its skin is kept.
  The click then finds the look kept, or its cook already running.
- **While nothing else is asked:** the other two kits' looks (a kit switch at the click's
  frame), then the looks kept in the last lobby (the keep is emptied for a match; their keys are
  remembered), one at a time. Only after the measurement below shows that a cook in the
  background costs the lobby's thread nothing.
- **Never** everything owned.

### Sharp at first sight, without waiting

- A fresh cook's textures start at 5 mips (64 x 64) and sharpen about a second later. The look is
  shown at once all the same (holding it back is rejected).
- A kept look's textures stay referenced: sharp when it goes on.
- A look cooked ahead has had its second by the click: sharp when it goes on. This is the main
  answer.
- For the rest (a click with no press before it): the lobby character's textures asked at full
  size first. To measure: whether the cook can ask so, and what it costs.

## 6. Failures and edges

- **A refusal in the middle of the queue** (a, b, c waiting, a refused): a goes; b and c are
  applied again on the server's state. One that no longer applies (b put on what a bought) shows
  nothing and waits for its own answer, which will be the server's same no. One `Draw` for the
  whole difference, one notice. The character: a new target, usually a kept look.
- **A push not ours before our answer** (a reward lands while a move waits): kept in `latest`,
  shown at the next answer, with everything still waiting applied on it. It cannot be shown
  before: a push does not say whether it already holds the oldest operation.
- **Reconnect:** `LinkReset`. What was sent on the old link was done by the server or not; its
  state after the sign-in says which. One `Draw` when it differs, and a notice when operations
  were lost.
- **Into a match with operations waiting:** those sent are ahead of the match's own request on
  the same ordered link, so the server plays the kit the view showed, unless it refuses one (then
  the server's kit is played, as today). Operations still held (on an item not yet named) keep
  Play off until they are sent; the movie already has the place for such a reason
  (`mayPlay`). At the unload: `LobbyLeft` for the view; `Unload` for the character (the cook's
  result dropped, the kept looks let go, the player removed by the game with its own pair).
- **Two quick clicks:** two operations, two requests, in order. The panels draw both. The
  character's target is the second; the first look is shown only if it was ready before the
  second click.
- **The same click twice** (the item already there): no operation.
- **The workbench and the attachments window:** the character is lent (`Lend`): what it shows is
  the window's. Kit changes meanwhile move the target only. `Return`: the target is shown (one
  cook at most). The window's own preview becomes `Attach` and `Paint` operations when the queue
  moves to the exe; until then it stays as it is, as the one predictor of those operations.
- **The squad panels:** other players' kits, the server's alone. Not the view; the game's path,
  untouched. They are two other `lobby_character` objects; the machine above owns only the
  menu's own.
- **Another kit shown than the one played:** two fields of the view. The character draws
  `shown`'s look; moves name their kit. With the queue in the exe, showing another kit needs no
  server.
- **A cook fails or the player is let go:** `Failed`: the cook is idle again, and the target, if
  still not shown, is asked once more; a second failure of the same look is logged and left (the
  old look stays). Nothing falls back to another path.
- **The exe's panel locks** (`set_ui_element_lock_state`): no longer set for an operation of the
  view (the movie unlocks them today right after a guess).

## 7. Stages

Each can ship alone. At every stage there is one queue.

| | what | the owner would feel | size, risk |
|---|---|---|---|
| 0 | #3289 as it is (the pinned profile) | no crash | open, proven headless. Ship first |
| 1 | **The character draws the view.** The machine of section 5 replaces patch 300's prediction (`asked`, `planned`, `compare`, the revision tags). The view's kit comes from the movie's queue: one call when the shown kit changes (slot, item id, kind), plus the exe's own item records for paint and parts. Newest target only, skins kept as they finish, swaps at the frame's one place, `OwnPlayer` | every armour change shows without a restart of the idle, a torso with other pockets or bags too; switching fast never plays old looks back; a medkit or rounds do nothing to the character | exe only, about the size of patch 300. The risk is the engine's player lifecycle; the checks exist |
| 2 | **The movie draws differences.** Cells and tiles by key, nothing drawn for an equal server state, the mark taken off the ranking's path; the timing extended first (the movie's advance) | no jolt at the click and none at the answer | movie only. Measured before and after with the same clicks |
| 3 | **Looks ahead.** The keep by bytes; cooks at a press and under a tooltip; then the other kits | a piece never worn before is there at the click, sharp | exe and two movie signals. Needs the three measurements below |
| 4 | **The queue moves to the exe.** `LobbyView` in Rust with the server's `apply`; `srp_intent` / `srp_view`; pockets, rounds, kit switches and presets at the click; the mark with its `seq`; `Guesses.as` deleted | pockets, rounds and a kit switch at once too; a refusal undoes exactly one operation | the large one: exe, movie and server together. Proven before the switch by running both queues over the same recorded clicks and answers |
| 5 | optional: the request sent at the click instead of the link's 500 ms tick; one request kind that names the operation | the clock by the balance is gone sooner | small |

Stages 1 and 2 are independent and give most of what is felt. Stage 4 is what makes it one
system; it is last because it is the largest and changes the least on screen.

**#3289** ships now. Stage 1 keeps its rule (a player stays on the profile it was made from) as
`OwnPlayer` and deletes its special case (the pin at the first keep).
**`feat/lobby-dress-drawn-only`** (the stacked branch): its `drawn()` and `held()` become `Look`
and `Hands`. If stage 1 is more than a few days away it can ship as it is (it stops the remake
for what is not drawn, on the answer); it does not fix the fall off the fast path at the click.

Risks:

- The engine keeps lifecycle rules Rust cannot see (the crash of revision 85). Answer: one owner
  of the lobby's player, a type with no way to edit the pair, the real unload run in the check.
- The queue in two languages while it moves (stage 4). Answer: never two queues live; the switch
  is one step, proven against recordings.
- The arena's room. It was reported at 99.2 % of its limit after patch 274; stage 4 adds the
  most code.
- Memory before a match: the keep must be empty when the lobby unloads (it is today).
- A cook in the background that costs frames would make stage 3 a loss: measured first.

To measure before committing (each a line of `SKHID_LOBBY_TIMING` or a headless run):

1. **The movie's advance per frame** at a click and at an answer: where the 40 and 70 ms are.
   Before stage 2.
2. **The 359 ms** between the combined skin's end and its callback. Before stage 1 is called
   done: it is most of a first visit's wait.
3. **The pose at a swap:** the animation player's clip and time before and after `Wear`, and one
   captured frame pair, for a kept look and a fresh one. Settles the "sometimes resets".
4. **A background cook's cost:** the longest lobby frame while a skin is cooked with no click.
   Before stage 3.
5. **Bytes per kept skin** and the free texture places at the lobby's start, on a small and a
   large account. Sets stage 3's budget.
6. **Press to operation:** the time from a press to the double click's or the drop's operation,
   from the owner's own clicks. Says how much of a cook is done by the click.
7. **The idle at a weapon change:** whether clip and time can be read and set (stage 1's last
   part).
8. **The arena's free bytes** against the size of `LobbyView` and the shared rules. Before
   stage 4.

## 8. Open questions

1. **Who owns the queue in the end: the exe (stage 4) or the movie for good?** Recommended: the
   exe, after stages 1 to 3. Staying in the movie is cheaper and keeps what is played today, but
   pockets, rounds, kit switches and presets cannot be shown at the click from there, and the rule
   stays written three times.
2. **Stage 1 or stage 2 first?** Recommended: 1 (it removes the late looks and the restarts,
   and what replaces #3289's special case), then 2 at once; they do not touch the same code and
   could be two workers.
3. **A weapon change: is a cut of the idle accepted when the two weapons stand differently?**
   Recommended: yes, in one frame, with the idle's time carried over when the clip is the same.
   The alternative (changing the weapon on the living player) edits its inventory: the crash's
   own ground.
4. **A refusal: say it?** Recommended: a short line by the balance ("not saved: <reason>") for a
   few seconds, in the 11 languages. Without it a piece jumping back looks like a bug.
5. **Into a match while operations are held** (only possible right after buying): Play off for
   that moment, or let the match start with what the server has? Recommended: Play off; it is
   well under a second.
6. **How much memory may the lobby hold for looks?** Recommended: what measurement 5 shows free,
   less a quarter, never growing the pool; emptied for every match.
7. **Cook at a press and under a tooltip: both, or the press only?** Recommended: both, one cook
   at a time; the tooltip one only if measurement 4 shows no cost.
8. **Ship the stacked branch now as a stopgap?** Recommended: only if stage 1 will not start this
   week.
9. **The link's 500 ms tick** (stage 5): worth its own patch once nothing waits for it?
   Recommended: later; after stage 4 it only shortens how long the clock shows.
