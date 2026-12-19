# "Go to shooting range": the lobby movie's entry and launch (0.26g)

**Status: built and checked in Ruffle (`tools/check inventory-menu`, `tools/check range-sandbox`);
played in local games (2026-12-19), released in revision 109 (2026-12-19).** The lobby's side (`SR1`, the `R1` answers), the game's (the `range <token>`
link, the updater, the local host) and the bench patch behind `srp_range_preview` are other parts of
the feature.

## The entry

The inventory's right-click menu (`InventoryList.showContextMenu`) lists "Go to shooting range"
(`st_srp_range_go`) on every weapon that is no stack (`UpgradeWindow.isWeaponCategory`): an
inventory row, a kit's weapon, a shop entry, a shop entry locked at its seller.

- A locked shop entry used to get no menu at all: its data is not `enabled` and it is not buyable,
  and the menu's list and its `show` were both inside that gate. The list is now made before the
  gate and shown after it whenever it has an entry; the gate's own entries are as before.
- Every weapon, owned or not, is handed on as one event, `RangeEntry.CHOSEN`, dispatched by the
  inventory list with the item's data (an owned one's inventory item; a shop entry, its item id 0);
  nothing is sent. The lobby opens the workshop's sandbox for it (below); its Go starts the launch.
  The short form `SR1;<dict id>;<item id>` is no longer sent from the menu
  (`RangeLaunch.ownedText` still makes it).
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
3. Once a second `request_players_range(2 085 000 000, 1)`, 210 times at most (the lobby waits 200 s). Each answer is one `91`
   row at that start (`PlayerRanking.fillPlayers` hands it to `RangeLaunch.take` before the replay's
   `R1` rows, which are told by their own start):
   - `R1;prepare`: the first one calls `video_tutorial_link_clicked` (the game starts the updater
     with the `range <token>` link the lobby sent just before); later ones nothing.
   - `R1;starting`: the box stays; the game leaves the lobby by itself.
   - `R1;no;<code>`: the code's text in the box, with Close: 2 `st_srp_range_refused_bad`, 3
     `_busy`, 4 `_old_game`, 5 `_host`, 6 `_no_map`, 7 `_timed_out`, 8 `_off`; any other code
     `st_srp_range_failed`.
   - `R1;none`: stops, the box closes.
4. After 210 polls with no end: `st_srp_range_no_answer`.
5. The game leaving the lobby (`show_loading_screen(false)`, the lobby menu's `on_deactivate`) ends a
   launch still running.

## The range's results screen

The range makes no result. If the game opens its results screen after a range session anyway (a
match ended by the server), it would wait for results that never come. So: `R1;starting` marks the
next match the game plays as the range's (for 5 minutes); when the lobby goes for it the mark
stays; the game's results screen (`show_victory_screen`, not a History report) opened while the
mark is set is closed at once and clears it. The lobby going for any later match, a refusal after
`starting`, and a new launch clear it too.

## The sandbox (`UpgradeWindow.openSandbox`, `survarium.range.RangeSandbox`)

`LobbyMenu.openRangeSandbox` opens the workshop window as `openModifierWindow` does for an owned
weapon (the list on the inventory's attachments, the kits hidden), but for any weapon's data and with
no `start_item_upgrade`: the game's window is never asked for an item it may not own.

- **One state.** `RangeSandbox` holds the whole build: the weapon's dict id, the owned item it starts
  from (0 for a shop or locked weapon), each attachment slot's item (the window's indexes: scope 3,
  muzzle device 4, grip 5, second sight 6, the parts' slots 7 to 13), the second sight's side and the
  round. The window's slots show it; the window keeps no other sandbox flag than that object.
- **The start.** An owned weapon starts from what it wears (its kit record and its parts, as the
  workshop reads them); a shop or locked one from nothing (stock). Reset goes back there.
- **The list.** Every attachment that fits the weapon (the pairs, `SecondSights`, the parts' sets):
  owned ones, and the shop's entries of the others whoever sells them, locked or not, one tile a kind,
  with no price (`ItemRendererInv`). A double click or a drop puts one in the slot that takes it, as in
  the workshop (the slot chosen first; `PartExcludes` keeps out what a part stands in the way of); a
  slot's drop button or a drag out takes it off. No right-click menu; a double click on anything else
  does nothing (no Buy, no Wear).
- **The strip** below the model (`SandboxPanel`): the round with its arrows (the rounds the weapon
  takes, `InventoryList.roundsFor`; first the chosen kit's round for it, else the lowest), Reset, and
  "Go to shooting range". The footer's button is Close (Esc too). No Appearance page, decal, reticle
  edit or camouflage. A weapon with nothing that fits opens with a line saying so
  (`st_srp_range_nothing_fits`), the round and Go.
- **The numbers** are the workshop's: the card of a slot's or the list's attachment, compared with
  the weapon's own values.
- **The bench.** `srp_range_preview(weapon, scope, muzzle, grip, second sight, side, parts mask, owned
  item)` when it opens and after each change (the parts mask: bit i the i-th of the weapon's
  `PartMods` parts in their dict ids' order), `srp_range_preview_exit()` when it closes, however it
  closes. A game without that patch ignores both; the sandbox is the same in 2D.
- **Go** closes the window (the bench's exit first) and starts the launch with the long form:
  `SR1;<weapon>;<owned item>;<scope>;<muzzle>;<grip>;<second sight>;<side>;<round>;<parts>` (0 for
  none, the side 0 without a second sight, the parts' dict ids in their slots' order joined by `,`).

### One guard

While a sandbox is open `RangeSandbox.refuses` says no, with a trace, at every door of the account in
the movie: `LocalPlayerProfile.itemCall` and `itemCallTold` (every item call: an attach, a drop, a
side, a reticle, a decal edit, a rename, a craft or reroll; a waiting caller is told `DROP`), the
kit's moves (`relocate_item`), the sales and `LobbyMenu.try_buy_item` (every buy). The sandbox's own
paths call none of them. `tools/check range-sandbox` records every call the movie makes while one is
open: only the bench's, the interface's sounds and the list's look-ahead (`srp_near_items`) leave.

## The workshop's button (`UpgradeWindow.rangeGo`)

The workshop of an owned weapon (the Attachments and Appearance pages, opened from the inventory as
before) has its own way to the range: a strip (`RangeStrip`, in the second sight's strip's look) with
the sandbox's round picker (`RoundPicker`, the one control both strips use: "Ammunition", the round
between its arrows, a long name made smaller down to 12 px) and the sandbox's Go ("Go to shooting
range", `st_srp_range_go`, a `SightButton` 260 x 38). It is centred below the model at the strips'
scale, 8 px above the band where the second sight's strip or the preview hint shows, so it covers
and moves neither, and nothing of the window's column.

- **When.** Offered for a weapon the account owns with the server's item id (not a guessed one),
  outside the sandbox (its strip has its own round and Go) and the decal editor, with no attachment
  bought from the list still waiting for its buy's answer before its attach goes out, and only where
  the inventory's entry is offered: one gate, `RangeEntry.offered` (a weapon that is no stack, and
  `RangeLaunch.canGo`), used by `InventoryList.offersRange` and the button. The window shows it
  again at each of its updates; a press checks again and does nothing when it is not offered.
- **The round.** As the sandbox's: the rounds the weapon takes (`InventoryList.roundsFor`), first
  the chosen kit's round for it, else the lowest. It lives while the window shows the weapon (the
  account's updates keep it); the window opened again starts from the first again. The arrows
  change nothing of the account.
- **What it sends.** The window closes first (as the sandbox's Go: the lobby's `exit_item_upgrade`
  goes before the ask), then `RangeLaunch.start` with the long form of the weapon as the account has
  it and the round shown: `RangeSandbox.text()` of its saved fit (the kit record and the parts, as
  the sandbox reads an owned weapon; no sandbox is begun, so no guard and no bench). The workshop
  holds nothing unsaved: each put, drop and second sight side went out when it was made, so what it
  shows is what is sent. For an owned gun the lobby keeps the gun's own record of each module and
  part the ask names in the same slot (its item id: an optic's chosen reticle belongs to it), so the
  range gun is the one shown with the round shown. The button saves and buys nothing.
- **After it.** The launch is the inventory's (the box, Cancel, the refusals). While it runs the
  button is not offered; after a refusal, a time-out or Cancel it is again.
