# The mission report (lobby message 0xA8)

A mission's facts for one player, which the results screen shows. The lobby sends it; an exe patch reads it and
gives it to the lobby movie. The bytes have one definition, `crates/mission-report` (`write` for the server,
`Report::read` for the game).

## When it is made and sent

- The facts are taken when the player's part ends: at the verdict, or when they leave before it, by the same
  function. Tasks stand as they stood then; open ones are open; there is no reason while the mission was not over.
- They are kept in the player's row of the match's report, so results seen later (back after the match, signed
  in again) have them.
- The message goes before `0x97`, wherever `0x97` is sent, for a mission's match only.

## The id, and a game without the patch

`0xA8` is 0.26g's premium store message, which srp never makes (there is no premium account). The patch takes it
before the dispatcher, as patch `reticle` takes `0xA9`. No new id: the lobby's transport takes ids `0x80` to `0xAA`
only and drops the datagram of any other (`transport.md` §4.1), so a new one would not arrive. `0xA8` is of the
reliable, ordered class, so it is at the client before the `0x97` sent after it.

A game without the patch would read the body as a premium offer and open that window with wrong numbers
(`premium.md` §2). So it is sent only to a player whose panel spoke in that match (`L <language>`: the panel's
patch, `mission_panel.md`); the handler's patch ships in the release that first has missions, and a test build's
exe and server are made of the same commit.

The server holds this in a type: the message is made only by `MissionPage::message`, whose `MissionPage` holds a
`PanelSpoke` that the panel's first word gives, and only for the session that asks if it is that one.

The match server takes a player's `MissionPage` when the player leaves, or at the verdict for those who are there
(`game/story.rs`, `Story::keep_page`), with the mission as it stood (`missions/tell/report.rs`); it goes with the
match's result into the kept report, and `MatchReport::screen_for` puts `0xA8` before `0x97` wherever the screen is
sent.

## The game's side (patch 615)

`rust/patches/src/mission_results.rs`. The last report's body is kept, on the game's heap (the patches' arena has no
room for the longest one). The lobby movie asks for its match's report
as it shows the results, `ExternalInterface.call("srp_mission_report", <match>)`, and before the call returns is
given `root.srp_mission_report(title, map, difficulty, lost code, lost words, seconds, restarts used, restarts
allowed, stashes found, stashes total)` and then `root.srp_mission_task(state, flags, counted, of, title, why code,
why words)` for each task, every value as text; a value of a part the report does not have is empty. A movie asked
about another match, or with no report kept, is given nothing. Checked by `check_mission_results_026g.py`.

Then what each found stash gave, one item a stash: the report carries the item as the lobby's `0x98` writes it,
and the patch gives it to the client's own item reader (`inventory_item_descr::deserialize` 0x1F1350) and drop-card
builder (0x29F140), which calls `root.fill_victory_screen_drop_item` with the item's modifiers, as for a drop card
(`vostok/drop_item.rs`). The inventory is not touched: the items reach it with the results. Bytes that are no whole
item of the game's dictionary reach neither.

The server rolls them as the match is settled (`session`'s `rewards`): at a won mission's end, one roll of
`drop_card_drop` at the player's equipment level for each stash the squad had found, for every player who is there,
once a match (the mark is the account's drop card mark, which a mission makes no other use of). The report's
`found` is the number of items given, so a player who left early, or whose mission was lost, is told of none.

## The results screen

`flash/lobby_menu` (`MissionResults.as`), over the game's own screen, for a mission's match with a report: the
mission's title, map and difficulty on the map's picture, the objectives in their column, the time and the restarts
under the players' list; the pay stays in the screen's own table. Without a report the screen is as stock.
With a report the lobby's notice of the match and its row in the log are called by the mission's title, not the
map's name (`VictoryScreen.setData`, before they are made of its data).

- A task's box is the game's: ticked for done, crossed for failed, empty for not reached. An optional one that
  was lost has a grey cross and is never red. The task that lost the mission is red with its reason.
- The mission's own tasks stand first, in its order; after a thin line the optional ones, in the same order, each
  with the word "optional" at the right; then the stashes. The column has its full height, down to the box under it.
- A page that fits keeps the screen's own sizes. A longer one is drawn closer: smaller names and labels, rows
  closer together (eleven rows of usual names fit so). When that is still too long, the reasons of lost optional
  tasks go, if that alone makes it fit. Else every task stays, with its reason, and the list scrolls inside its
  column (`MissionScroll.as`): whole rows only, the line between the two kinds with them, the heading fixed. The
  wheel and the lobby's own slim scroll bar turn it. It always opens at the first task. No task is told together
  with another or left out. The bar's track is a 9-slice bitmap (its scaling grid keeps the ends): Ruffle does
  not apply the grid to it, so the check's pictures slice it themselves.
- Stashes are one more row, with how many were found. Under the columns, where the game shows a card's find, a won
  mission has a round slot a stash (`StashBox.as`): a found one closed with a magnifier until a press shows its
  item, which is in the inventory already; one not found dim. "Everything is in your inventory" once all are open.
  The box holds three slots, the most stashes a mission has; a lost mission keeps it empty. A mission takes no
  drop card.

Checked in Ruffle by `scripts/mission-results/check.sh`.

## The bytes

The message is the lobby id `0xA8` and this body (`write` makes the body, `Report::read` takes it). All numbers
little-endian. A string is one byte of length and that many bytes of UTF-8, in the player's language.

```text
u32  match id (as in 0x97)
then parts, until the message ends; each:
    u8   tag
    u16  length of what follows
    ...  the part
```

A reader skips a part whose tag it does not know, and the bytes of a part past what it knows: a later field goes
at a part's end.

| Tag | Part | Fields |
|---|---|---|
| 1 | head | string: the mission's title; string: the map, by its folder's name (`level_01`, worded by the movie); u8 difficulty (0 easy, 1 normal, 2 hard); u8 why the mission was lost (0 nothing to say, 1 time is out, 2 nobody left standing, 4 the mission's words); string: the words with 4 |
| 2 | time | u32 seconds played; u8 restarts used; u8 restarts allowed |
| 3 | tasks | u8 count, 0 to 32, in the mission's order; then each task as below |
| 4 | stashes | u8 found; u8 total; then, for each item given (to the part's end): u16 length, u8 rarity level, the item as `0x98` writes it (`survarium`'s `item_bytes`). Left out while a mission has none |

A task:

```text
u16     length of what follows
u8      state: 0 open, 1 done, 2 failed
u8      flags: 1 optional, 2 the task of the goal that stood when the mission was lost
u8      counted: how many so far
u8      counted: of how many; 0: not counted
string  title
u8      why it failed: 0 nothing to say, 1 time is out, 2 nobody left standing, 3 somebody died, 4 the mission's words
string  with 3: their shown name; with 4: the words; else empty
```

The reasons 1 to 3 are worded by the movie (`st_srp_*`), 4 is the mission's own text.

A message is at most 20 KiB, more than the longest the writer makes. A reason number a reader does not know is
read as nothing to say. What fits on the screen is the movie's matter: the server sends every task and folds
nothing.
