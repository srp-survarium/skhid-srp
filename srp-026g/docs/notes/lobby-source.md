# The Flash movies from source

The owner, 2026-10-20: "instead of doing patches, we want to fully transition to this"; "we first
use that to compile all .swf, then we apply all we have already", "this can be stored in a repo".

Every Flash movie of the game is a committed ActionScript source tree, `srp-026g/flash/<movie>/src`
([../../flash/README.md](../../flash/README.md)), first exported from revision 24. Every change of
ours is an edit of a tree, and a movie is built from its whole tree; nothing is patched in bytecode.

## Where things are

- `srp-026g/flash/<movie>/src`: the source (LF). `movie.json` names the original movie, whose
  graphics, fonts and symbol bindings the build keeps.
- `private/actionscript/` (ignored by git): `tools.json` (a JDK and Flex 4.16.1;
  `tools/actionscript/README.md`).

## Writing a lobby feature

The owner, 2026-10-21: "we now got the source code" "and we just modify it".

- Put the code in the game's class that owns the behaviour, in that class's style:
  - a window's payment: its dialog (`MessageRepair`, `MessageRerollItem`);
  - a right-click menu: the list that builds it (`InventoryList`); a dialog's buttons: the dialog
    (`MessageCraftItem`);
  - a request and its answer: the class with the answer's handler (`LobbyMenu`); the click that asks:
    the window clicked (`PlayerRanking`).
- New classes only for genuinely new UI, in a package of their own (the rooms window:
  `survarium/rooms`). The game's classes call the new UI's API (`RoomsWindow.me`) and keep what is
  theirs (`TopMenu` draws its own tab, `StatusPanel` its own Play button).
- No `Srp*` class for a feature.

## Making a change

Edit the tree: change any `.as` file, add a file for a new class (any package), delete the file of a
class that goes. Then build.

## Building

```sh
python3 srp-026g/client-patches/build_lobby_026g.py <lobby_menu.swf of resources.db.patch_24> <new lobby_menu.swf>
python3 tools/actionscript/flash_tree.py build srp-026g/flash/<movie> <the original> <new movie>
```

- One Flex run compiles the whole tree (about 5 seconds for the lobby); its code goes into the
  original movie in place of the original's code. The graphics are the original's.
- The build checks that every ABC block parses and every class a symbol is bound to is defined.
  Whether the movie works is checked in the game.
- `flash_tree.py original srp-026g/flash/<movie> <archive> <out.swf>` cuts an original from its
  archive.
- Tests: `python3 -m unittest discover` in `srp-026g/client-patches` and in `tools/actionscript`;
  `SRP_AS_TOOLS=private/actionscript/tools.json` adds a real compiler run.

## The port of 2026-10-20

Everything main's bytecode driver applied is now an edit of the lobby tree:

- the rooms (`SrpRooms` with #219, #211, #212, #209, #229, #233, #234; the results hook in
  `LobbyMenu.show_victory_screen`);
- Get Gold (#213);
- the exchange (#214);
- Buy on owned items (#215);
- the craft window (#216);
- Optics (#217);
- the player gear (#232).

The tree builds to `bdd66ed5…`. Against the driver's last movie (main's `e626a01a…`):

- Both change the same 15 ABC blocks; the other 861 blocks are revision 24's in both.
- Decompiled with FFDec, 878 of 882 scripts are the same text. The rest differ only in compiler
  encodings:
  - `SrpExchange`: `String(x)` compiles to `convert_s`, as in revision 24 and as the source says. The
    driver's FFDec compile gave `coerce_s`. The values are numbers, so the text is the same.
  - `SrpRooms`: the same 135 methods; its fields are declared in another order. The source build keeps
    revision 24's fields first and appends the new ones.
  - `InventoryList.showContextMenu`:
    - the craft lock reads `_inventoryLocked` after looking up `SrpCraftMenu` (the driver: before;
      neither has side effects);
    - Buy's test is `!rank || itemAvailable` as written (the driver: `!(rank & !itemAvailable)`,
      built without a jump);
    - the modifiers loop is laid out by Flex: it decompiles as `while`, with no `continue` in it.
  - `LobbyMenu.try_buy_item`, `fill_victory_screen_player` and `showContextMenu`: an edited method is
    the compiler's own output, without the original's debug names of locals (no effect in the game).

## In the game's classes (2026-10-21)

The lobby's features moved into the game's classes they belong to, and the rooms window into a
package of its own; no behaviour changes:

- Optics: `InventoryList.isUpgradeable` and `upgradeLabelKey` (was `SrpScopeContextMenu`);
- the craft window's Donor, Buy and Sell actions in `InventoryList.showWindowMenu`,
  `placeCraftItem` and `buyFromCraftMenu`, with the slot selection, Continue and Exit in
  `MessageCraftItem.placeItem`, `offerContinue` and `onContinue` (was `SrpCraftMenu`);
- Get Gold and the exchange: `MessageMoneyExchange.buyGold` and `MessageMoneyExchange` (was
  `SrpBuyGold`, `SrpExchange`); both removed with gold (the owner, 2026-11-08: [buy-gold.md](buy-gold.md));
- the player gear: `LobbyMenu.showPlayerInfoMenu`, the ask in flight, `takePlayerInfo`;
  `PlayerRanking.onPlayerRightClick` (was `SrpPlayerGear`);
- the rooms: `survarium/rooms` (was `SrpRooms`, removed from the movie); their parts in `TopMenu`,
  `StatusPanel`, `LobbyMenu`, `BottomPanel` and `PlayerRanking`.

The tree builds to `a3b76872…`. Against `bdd66ed5…` (this tree before):

- Every method, trait and class no change touches is revision 24's byte for byte (the build's
  check then).
- Decompiled with FFDec, 860 of 889 scripts are the same text; the others are the edited game
  classes, the rooms package and the `Srp*` classes gone.
- Each method of `SrpRooms` is the same source text in the package but for the names it now reaches
  through another class (`win.`, `look.`, `RoomsWire.` and the like): 103 of 135. The rest are
  written anew around the same statements: the window's constructor and its API for the game's
  classes, the hooks now in the game's classes (`topLabel`, `topIcon`, `topColour`, `skinTint`, the
  button half of `applyPlay`, `overPanels`), `render`'s three views, and `banner`'s
  `TEXT[why] != null` as `RoomsText.known(why)`.
- The other features' methods decompile as their `Srp*` methods did but for the move itself (the
  game object a static method was handed is now `this`) and Flex's encodings (`Boolean(x)` around a
  test, locals declared at the top, a parameter a closure keeps copied to a local).
- Two differences of form, none of behaviour:
  - Continue after a craft is a method listener, not a closure (`addEventListener` keeps one): a
    craft window shows one result;
  - the null checks of a value that cannot be null there (`SrpScopeContextMenu.isUpgradeable`'s,
    `SrpExchange.accept`'s window, `SrpCraftMenu.locked`'s slot) are gone.

The login and main menu builders (`login_hint_026g.py`, `fov_slider_026g.py`) went the same way.
Their released movies (patches 12 and 22) are the `login_menu` and `main_menu` trees, whose
`SrpLoginHint.as` and `SrpFovSlider.as` are the repository's sources byte for byte.

## One Flex run (2026-10-21)

The owner: "we don't need anything for decomp matching now". The movies are no longer built over
revision 24's compiled code: the whole tree is compiled in one Flex run, and none of the classes
keeps revision 24's bytes. The byte-exact proof, the per-class compiler settings and the
reconstruction diffs are in git history. The lobby of 6064476c built this way (882 classes, 883 ABC
blocks) was checked in the game by the owner: "good, it works". compc lays the code out by where
the source lies, so the build compiles every tree from one place (`/tmp/srp-flash-build/<movie>`);
the tree of 6064476c gives `8b099212…`, the movie checked was `c3898574…`, the same tree compiled
from another place.

The HUD tree took three source fixes Flex asks for (those classes had been compiled with FFDec's
compiler): `Minimap`'s `§default§` written as `["default"]` and a field initializer without
`this.`, and `CombatLogRenderer.logItem` typed by its own package's `CombatLogItem` (the global one
extends it).

## The weapon window (#244, 2026-10-21)

The weapon's upgrade window of #244 (camouflage and decals on weapons; `weapon-camo.md`), written
in the classes that own it:

- its two pages (Attachments: the scope; Appearance: the decals and the camouflage), their slots
  in armour's places and the inventory's filter of each: `UpgradeWindow` (`showPage`,
  `placeWeaponSlots`, `restoreSlots`, `weaponSlotCategory`, `isUpgradeableWeapon`); the title
  bar's places are its constants;
- the page arrows: `survarium/upgrade/PageArrow` (the Confirm button's art at arrow size), new UI;
- a move of a decal between slots sends no drop for the slot it left: `UpgradeWindow.holds`;
- the window's opening and its close (`start_item_upgrade` / `exit_item_upgrade` only for an item
  the game shows): `LobbyMenu.openModifierWindow`, `closeModifierWindow`;
- the Attachments button and menu entry for a weapon with any page: `InventoryList`, `ItemCard`,
  `ItemControlPanel` (`isUpgradeable`); the upgrades tab's All lists scopes:
  `ItemFactory.filterGroup`.

Its texts are data: `scripts/content-edit/weapon-attachments-1.json` (a manifest row).

## The item search (2026-10-22)

Ctrl+F over an item list ([item-search.md](item-search.md)), written in the classes that own it:

- the box, its keys and the matching: `InventoryList` (`makeSearch`, `onSearchKey`, `clearSearch`,
  `applySearch`, `searchItems`); the search narrows what `ApplyInventoryFilter` lists, after the
  list's own filters and its order (`LIST_ORDER`); the grid's height while the box shows: `onFilterShowed`;
- Esc in the box: `LobbyMenu.close_active_window`; the exe's window keys while Ctrl is held over the
  list: `LobbyMenu.windowKeysOff`; the Ctrl keys: `onKeyDownStage`, `onKeyUpStage`,
  `MainScene.isCtrl`, `KeyCode`;
- the empty box's word is the dictionary's `st_srp_inventory_search`, its dimmer examples
  `st_srp_inventory_search_examples` (`SrvTextInput.defaultTextMore`), its tip's cells
  `st_srp_inventory_search_tip_*` (`client-patches/localization`; the tip's rows:
  `ReasonsTip`'s `tipData.rows`, `anchor`); the item-kind words of every
  language and the bonuses' English words are the code's own (`InventoryList.SEARCH_KINDS`;
  `BonusOrder.tsv`'s `words`: search words, any language matches);
- the "+" words (2026-11-06): the text read once into a `SearchQuery` (a class of
  `InventoryList.as`'s own); checked in Ruffle by `scripts/item-search/check.sh`.

## Scaleform pitfalls

What the game's Scaleform did differently from Flash and from the test player, found in games;
each cost a game round to find. The calls a check can find in the sources are refused by
`tools/actionscript/refused_calls.py` (the mission panel's and the weight check run it): add a
new one there with its bullet here.

- **Presses on a control placed straight in a content Sprite go to that Sprite** (the event's
  target is the container); one nested a Sprite deeper works. Not masks, z-order or redraws.
  What works: a MOUSE_DOWN listener on the container that, when `e.target` is the container,
  finds the control under the point with `hitTestPoint` and calls its handler.
- **A fill of alpha 0 is not hit-tested:** use 0.01. A gap inside a Sprite takes no click: put
  a 0.01 hit Shape over the whole row.
- **`Array.concat` with more than one argument does not join the arrays:** each further argument
  came out as one element (seen 2026-11-10: `a.concat([heading],rows)` drew two rows reading
  "undefined" in the Regeneration tip and no heading; Ruffle joins them as Flash does). Join one
  array a call (`a.concat(b)`, as every other tip does) or `push`. Refused.
- **`String.replace` with a string pattern left a mark in the text** (`%1$s`; 2026-12-25, a
  mission's caption; the test player fills it). Refused for a mark: take it by its place
  (`indexOf`, the mission panel's `MissionLetters.filled`).
- **A `split` of a line that is the mark alone gave nothing to join** (2026-12-25: a fallen mate's
  name was missing; the test player gives two empty pieces). Refused for a mark.
- `drawCircle` after `lineStyle` draws a stray line from the pen: draw two filled circles.
- `BitmapData.draw` from a BitmapData that was itself drawn into shows red; repeated
  alpha-blended draws wash out to white. Draw once, from the library bitmap.
- **A lobby icon's pixels cannot be read back.** A sheet's cell (`IconContainer.iconData`, drawn from
  the sheet's Bitmap) shows, but `getColorBoundsRect` and `copyPixels` on it gave nothing: #3443's
  favourite weapon icons, cut to their picture so, were null in every row of the live game (each
  number stood where its icon begins; revision 90, the owner's screenshot of 2026-12-08) while Ruffle
  drew them. Show the cell itself in a Bitmap, as the inventory does; size or crop it by its known
  geometry, never by its pixels.
- **The items' dictionary has no `icon`.** The exe gives each entry its config's `ui_desc.icon` as
  `icon_row` and `icon_column`, from 1 (0x286680); the cell is `(icon_column - 1) * rows + icon_row - 1`
  on the item's sheet (`ItemFactory.createBaseItem`). A harness gives entries so too.
- A field's colour set by `textColor` before its text is replaced (LocalizationData) did not stay in
  the game: #3443's "Favourite weapon" box label came out greyed (Ruffle kept it). Set the colour in its
  `defaultTextFormat` too, which a new text takes.
- `trace()` reaches no log: debug with an on-screen TextField. Input sent by a helper inside the
  Wine prefix (SendInput) does not reach the game (DirectInput).
- The game's Calibri has no ★ (U+2605) or ■: use words.
- A CLIK button keeps its label at its natural height: don't squeeze its `setSize` height (a
  skinned server button: 32).
- A weakly held closure as a listener may be collected: keep listeners strong.

## League emblems for levels 100–105

The six `bitmaps/League028*.png` files come from the owner's Survarium28
archive, `game/resources.db`, `flash_movies/lobby_menu.swf` (compressed SWF
SHA-256 `09be76fb0ee4b43f1bde9732a4732f1002236346e09b79cfec897329f3c530fa`).
FFDec exported the 150 × 159 lossless bitmaps 3145–3150, symbols
`league_1` through `league_6`, in the [level table's order](skill-loadouts.md#account-levels-101105).

The player panel hides the old gold star. `StatusPanel.player_level`
shows the numbered ring below 100 and a single `LevelInsignia` bitmap
at 100–105. The badge is 28 px tall at design resolution, centred on the
22 px ring's midpoint with its aspect ratio preserved. `tools/check lobby-prediction`
checks size, alignment, visibility and clearance from the nickname and
progress bar at all six levels, then returns to 100 and 99.

## The top bar's level badge at level 100 (2026-11-10, superseded)

The owner, on a level-100 account: "100lvl is not aligned", "a circle shows over a bit".

- The badge left of the name is `txLevel` (sprite 713, `top_fla.topRankLabel_60`): a ring (shape
  711, 22 px with its line) and the number, placed in the player panel (sprite 737,
  `topPanelLeftContainer_56`) at 6, 1; the ring's middle is at 13.5, 14.5 of the panel.
- At level 100 (`StatusPanel.TOP_RANK_LEVEL`) the game showed `top_rank_icon` instead (sprite 736,
  a 31 px gold star bitmap), which the timeline places at 0, 0 at scale 0.785 (24.3 px), depth 28:
  its middle at 12.2, 12.2, so 1.3 px left of and 2.3 px above the ring's. The original only
  emptied the number, so the ring stayed and showed past the star's right and bottom edges.
- The previous fix hid the whole `txLevel` at the top rank and the panel's
  constructor put the icon's middle on the ring's, from their bounds.
- FFDec does not show the icon's placement: it is a PlaceObject3 (tag 70) whose "has visible"
  flag has no byte behind it, listed as `TagStub` in an XML dump and missing from an export.
  Read such a sprite's tags from the file's bytes.
