# "Go to shooting range": the lobby movie's entry and launch (0.26g)

**Status: built and checked in Ruffle (`tools/check inventory-menu`); not run in a game.** The
lobby's side (`SR1`, the `R1` answers) and the game's (the `range <token>` link, the updater, the
local host) are other parts of the feature.

## The entry

The inventory's right-click menu (`InventoryList.showContextMenu`) lists "Go to shooting range"
(`st_srp_range_go`) on every weapon that is no stack (`UpgradeWindow.isWeaponCategory`): an
inventory row, a kit's weapon, a shop entry, a shop entry locked at its seller.

- A locked shop entry used to get no menu at all: its data is not `enabled` and it is not buyable,
  and the menu's list and its `show` were both inside that gate. The list is now made before the
  gate and shown after it whenever it has an entry; the gate's own entries are as before.
- An **owned** weapon (an inventory row or a kit's, owned by its item id) goes at once:
  `RangeLaunch.start("SR1;<dict id>;<item id>")`.
- Any other (a shop entry, its item id 0) is handed on as one event, `RangeEntry.UNOWNED`, dispatched
  by the inventory list with the item's data; nothing is sent. The workshop's sandbox takes it.
  Until the sandbox listens, the entry is offered for owned weapons only: `RangeEntry.sandbox`, read
  by `RangeEntry.offered`, is the one switch.
- No entry while a launch runs, in a room or a room's queue (`RoomsWindow.marked`), while a search
  runs (`MainScene.activeMatchMaking`), in a squad (`PlayerInfo.isInSquad`), and, as for every entry
  of the menu, while the inventory is locked, a craft or upgrade window is open, or a reticle is
  edited. The lobby refuses a busy player anyway (code 3).

## The launch (`survarium.range.RangeLaunch`)

One place for every launch: `start(text)` takes any `SR1` text, the short form above or a sandbox's
long form (at most 255 bytes), and refuses while another runs.

1. The text goes as the game's player search, `find_players(text)` (`4E 06`), as a room's create in
   one request (`lobby.md` 2.16.3).
2. A message box "Preparing the shooting range…" (`st_srp_range_preparing`) with Cancel. It is a
   message box (`MessageApply`), so it is a modal of the movie's rules (`esc.md`): Esc is its Cancel.
   Cancel only stops the polling and closes the box.
3. Once a second `request_players_range(2 099 000 000, 1)`, 90 times at most. Each answer is one `91`
   row at that start (`PlayerRanking.fillPlayers` hands it to `RangeLaunch.take` before the replay's
   `R1` rows, which are told by their own start):
   - `R1;prepare`: the first one calls `video_tutorial_link_clicked` (the game starts the updater
     with the `range <token>` link the lobby sent just before); later ones nothing.
   - `R1;starting`: the box stays; the game leaves the lobby by itself.
   - `R1;no;<code>`: the code's text in the box, with Close: 2 `st_srp_range_refused_bad`, 3
     `_busy`, 4 `_old_game`, 5 `_host`, 6 `_no_map`, 7 `_timed_out`, 8 `_off`; any other code
     `st_srp_range_failed`.
   - `R1;none`: stops, the box closes.
4. After 90 polls with no end: `st_srp_range_no_answer`.
5. The game leaving the lobby (`show_loading_screen(false)`, the lobby menu's `on_deactivate`) ends a
   launch still running.

## The range's results screen

The range makes no result. If the game opens its results screen after a range session anyway (a
match ended by the server), it would wait for results that never come. So: `R1;starting` marks the
next match the game plays as the range's (for 5 minutes); when the lobby goes for it the mark
stays; the game's results screen (`show_victory_screen`, not a History report) opened while the
mark is set is closed at once and clears it. The lobby going for any later match, a refusal after
`starting`, and a new launch clear it too.
