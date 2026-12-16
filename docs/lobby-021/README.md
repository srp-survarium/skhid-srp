# The 0.21d lobby with Skhid's features

Work for [#4027](https://github.com/srp-survarium/skhid-srp/issues/4027). The local build uses the
[0.21d lobby](../../srp-026g/flash/021d/lobby_menu) and
[0.21d Esc menu](../../srp-026g/flash/021d/main_menu).
The [page layouts](../../srp-026g/scripts/lobby-021/layouts.py) include the
original Squad panel, Inventory, profile, paper doll, faction journal, player
ranking, friends and chat symbols. Character, Clan, room creation and the
workshop combine the original controls with the current game services. The
release manifest still selects the shipping movies.

Start with the [review checklist](review.md) for what the harness covers, which
0.26g dialogs remain and the outstanding play tests. The release manifest
does not isolate changes to shared classes and server rules.

## Building and trying Home

The [builder](../../srp-026g/scripts/lobby-021/build.py) opens the original 0.21d
movie by SHA-256. It keeps Home's native IDs, timelines and controls. It walks the
controls' dependencies after removing obsolete placements. The original root has
one frame and no placed children. Its new document class `HomeLobby` inherits
the current `LobbyMenu` callbacks and page construction. Home supplies its own
implementations of the panels, tabs and buttons. Secondary pages and shared game
services come from the normal lobby tree. Their graphics use a separate ID range.
This avoids assuming that two identical symbol numbers refer to the same artwork.
Matching font styles use the extended alphabet.

The build needs the original lobby and main menu movies from both versions and the usual font donors in
`~/.cache/skhid-checks/originals`, and the ordinary Flash toolchain. The stock
0.21d movie hash is in [movie.json](../../srp-026g/flash/021d/lobby_menu/movie.json).
For kit insignia, the builder reads the cached 0.11e inventory movie or
`SKHID_011E_DB`, the path to its original resources.db. It verifies the
[donor hash](../../srp-026g/scripts/lobby-021/kit_icons.py). If unavailable,
the existing profile sheet supplies the icons.

The checks use fixture data. The local test patch builds the derived tables from the
setup's game data and keeps the installed game content atlases by class name.
Use the movie directory as input so the patch includes the complete display tree
and the translated labels.

```sh
tools/check lobby-home-021
tools/test-patch <local-setup> srp-026g/flash/021d/lobby_menu srp-026g/flash/021d/main_menu --name home-021
```

An older test patch may have omitted the large camouflage atlas. For that setup
only, set `SKHID_021_ATLAS_BASE` to the last mounted revision with the full set of
added icons for one build. Subsequent builds take the atlases from the latest movie.

If the patch changes the dictionaries, use the generated server data, minimum
revision and matching local executable as printed by `tools/test-patch`. A later
movie-only patch leaves those settings in place.

The check runs the root movie with a test driver on its timeline at 1920 × 1080
and 2560 × 720. It adapts Scaleform placements and slider labels in the Ruffle
copy. It opens all six destinations, checks the bot form without submitting it,
switches between Inventory and Shop, opens Factions, exercises Face and Lobby and
opens the separate Esc movie and each Options tab. It checks closing Bots via Back, X and Esc,
the in-room view, three registration states, the faction chooser and switching between missions
and history. It checks magazine counts for two types at zero silver, capacity and auto-apply,
kit restrictions, inline kit, loadout, item and nickname edits, comparison keys,
chat, modifier windows and prestige rollover. The shop check exercises the owned filter, upgrade tab
and translated checkboxes. The account is a fixture. Native client calls
are stubbed.

Pair these movies with a server from the same tree for free magazine allocation,
free nickname changes and lifetime faction totals. Build it with
`tools/test-build <revision> <folder> server`. Test with the game before
shipping, including saving a kit with no prior stack, changing kits,
reconnecting after a match and checking the account balance. The remaining
page plans below are design notes except where indicated.

Start from the 0.21d movies. Keep their root timeline, page hierarchy, controls, geometry,
state frames, separate windows and typography wherever the page still exists. First subtract
the obsolete actions. For each remaining job, find its place on that screen. Only build a
new window where there is no 0.21 page for it. In particular there are six tabs, one
equipment window, and a Factions page that includes missions.

Use the 0.21d originals and their decoded source under `srp-026g/flash/021d` at
[24878796](https://github.com/srp-survarium/skhid-srp/tree/2487879637c93cff839dbed85aa975f06db46046/srp-026g/flash/021d)
in [#4028](https://github.com/srp-survarium/skhid-srp/pull/4028) as the reference. Leave its
experimental composite out. The initial route comparison used [cf01b311](https://github.com/srp-survarium/skhid-srp/tree/cf01b3111b6daf4661d47bf7bee9a9f66784d167/srp-026g/flash)
for the behavior of 0.26g at the start of the redesign. The [route inventory](routes.md)
maps the functions, including obsolete ones and calls carrying data for several pages.

The [0.26g review](backports-026.md) lists fixes that can move independently
of the visual redesign and the checks each would need.

The [native rendering experiment](native.md) tests the original controls
with a Rust renderer and records which UI behavior still needs a host.

## Reviewing the windows together

The [overview generator](../../srp-026g/scripts/lobby-021/overview.py) takes four
capture directories. Use the same lobby and Esc movies for both widths. These
commands create a local review folder for a second reviewer.

```sh
review=srp-026g/scripts/lobby-021
bash "$review/check.sh" "$lobby_swf" "$work/home" 1920x1080
bash "$review/check.sh" "$lobby_swf" "$work/wide" 2560x1080
bash "$review/check.sh" "$menu_swf" "$work/menu" menu 1920x1080
bash "$review/check.sh" "$menu_swf" "$work/menu-wide" menu 2560x1080
python3 "$review/overview.py" "$work/home" "$work/wide" "$work/menu" "$work/menu-wide" "$work/review"
```

Open `overview.html` in the output folder. **Compare** on two thumbnails puts them
side by side. **Focus panes** centres the controls. **1∶1** shows actual pixels.
Drag either zoomed view to move both. Left and right arrows follow the suggested
comparisons. Copy a fragment such as `#set-progress~set-active` or
`#inventory~shop~wide` to identify a pair. Compare `#comparison~alt` for preview
placement and `#attachments~appearance-page` for the two sides of one item. The reviewer needs the review folder
with its PNGs. The same IDs, paths, focus rectangles and pairs are in `overview.json`.

Pass `--originals DIR` to include unmodified 0.21d reference captures named
`original-021d.png`, `original-inventory.png` and `original-shop.png`.
The original is useful evidence of visual intent. Check its alignment, contrast
and button feedback just as critically as the current panels. With
`--movies DIR`, point to the folder containing the two compiled movies to include
the dialog audit at `#dialogs`. It compares registered timeline placements.
A match can still have different runtime behavior or be hidden. The harness
holds each state until the image is saved. The generator rejects incomplete
runs, stale files, duplicate images and unexpected dimensions.

The gallery exercises the lobby, private rooms, workshop, social panels, Esc
and settings with sample data. Server-driven events, a live match, login, and
every combination of skill, localization and transient popup are outside this run.

## Home

At 1920 × 1080 the original top bar has three distinct pieces, with the player and account
anchored to the edges. Keep the centre of the scene clear down to the chat strip.

```text
  portrait    name ✎         │ Character  Inventory  Bots    PLAY    Rooms  Clan  Players │  faction name     badge    ×
              level ▰▰▱▱     │                           online games                     │  rank ▰▰▱▱                  ⚙

                     squad, invites           character and scene

  Friends   channel tabs …                                                                              History
```

Keep three round buttons on each side of Play. Activate Clan when available.
Ranking reads Players. Open Face and Lobby together from the portrait. The faction panel
opens Factions. The third button opens bot room creation.

### Third button and the faction panel

| Version | Button immediately left of Play | Missions | Shop |
| --- | --- | --- | --- |
| Original 0.21d | Missions, with the target | Dedicated tab | Inside the equipment window |
| Skhid 0.26g | Shop | The right faction button opens the quest window. The movie retains the Missions index too. | Direct entry into the equipment window in seller mode |
| Home build | Bots, with the original target | Click the right faction panel | Beside Inventory in the list header. The Shop key also opens it directly. |

[The current top menu](../../srp-026g/flash/lobby_menu/src/survarium/controls/TopMenu.as)
selects the same list in two modes. A Shop button saves one click from Home. Bots
opens the creation form directly with **With bots** already selected. The Shop
alternative in the study uses a new market stall symbol. It leaves bot creation
under Rooms. Do not add a seventh button or another copy of the Inventory icon.

Follow [0.26g](../../srp-026g/flash/lobby_menu/src/survarium/controls/StatusPanel.as)
in showing progress and opening Factions from the right. Use the original 0.21d badge, name and
segmented progress style. Put the localized rank title on the left and the current
and target reputation on the right, one line above the meter. Centre the badge vertically. Make the whole
faction area clickable, excluding Exit and Settings. Before joining, show **Choose
faction** in this space and keep the first-choice prompt.

### Original reference and Rooms icon

The two short original bridges join the corner panels to the centre. Leave the space
below them open. The continuous chat strip starts at y 1049 in the 1080p reference.
Keep its backing across the centre and pass clicks through the empty space to the
scene. On wide screens the bridges stay with the centred controls.

Keep the original **compass** and label the former Map tab **Rooms**. Enable it
when room browsing is available. The grey compass in the reference is the
disabled state. Use the complete fifth row of `LobbyMenu_TopPanelIcons` through
`HomeTab` for normal, hover, pressed and disabled. No new icon art is
needed. Membership or queue indication persists independently of hover and the
currently open page.

### Face and Lobby

Click the masked portrait to open one window on the left, clear of the character. The pencil next to the name
edits the nickname in place. Picking a card updates its selection and keeps the window
open for the other choice. Esc or X returns to the preceding page.

- [Face](../../srp-026g/docs/notes/face-choice.md) is account-wide. Show the faces
  provided by the game in stable ID order, up to two rows of five. Hide this section
  when there is only one face.
- [Lobby](../../srp-026g/docs/notes/lobby-scenes.md) shows Room, Basement, Bunker
  and Hangar as four scene renders under a matching title. Highlight the player's saved choice, even when the
  commander determines the scene on screen. The scene itself remains visible.

### What fits in the bar

Measured with the 0.21d `SrvStatusPanel` and `TopMenuBar` in Ruffle at 1920 × 1080.
Numbers are guides for those instances at this resolution. Keep the original scaling
and edge anchors.

| Area | Layout and behavior |
| --- | --- |
| Player | Portrait about 77 × 77 at (62, 9). Clan abbreviation, name and a small pencil share the first line. Reserve the pencil width, truncate a long name with its full text on hover. Level, XP and the level cap star stay below. Extend XP into the space the badge freed. |
| Centre | Keep the 175 × 71 Play button at about (873, 18). Keep the original player and match counts underneath. Leave out the mode menu. |
| Right | Match the left panel's full 447 × 99 footprint at x 1473. Keep the 92 px bridges equal on both sides. Retain Exit and Settings at the edge. Use the old premium and currency space for the faction name, rank, progress and badge. |
| Rename | The pencil edits the nickname in place. Enter checks availability before submitting, Esc cancels and a rejected spelling stays editable. The default fee is zero. Only a server that explicitly charges for the change gets a purchase confirmation. |
| Information | Keep the connection/status line, busy indicator and time available. Route maintenance text and its time, offline reason, replay link and admin notices to a stack below the bar. Keep Play and the faction panel clickable. Longer announcements open their own dialog. Omit dormant tutorial, store and obsolete site links. |
| Bottom | Keep the original spacing and paint behind the controls. Friends and count on the left, chat tabs in the middle, History at the right. Reuse the old report position. Invites can expand above the strip. |

Home has no silver readout. Both panels retain their dimensions when no faction
is selected. A temporarily empty mission list does not remove access to factions.

### Wide screens

Use the 0.21d scale switch at 1.85. Use a
centred 1920-unit strip for interactive controls. Use the full viewport for the
scene. Anchor player, faction, squad, chat buttons, History and the two
edges of equipment to that strip. Centre Play and modal windows on the viewport.
Keep the same bridges and continuous chat backing as at 16:9.

| Viewport | Scale | Left panel starts | Play centre | Right panel starts | Outer margin per side |
| --- | --- | --- | --- | --- | --- |
| 1920 × 1080 | 1 | 0 | 960 | 1473 | 0 |
| 2560 × 1080 | 1 | 320 | 1280 | 1793 | 320 |
| 3440 × 1440 | 4/3 | 440 | 1720 | 2404 | 440 |
| 3840 × 1080 | 1 | 960 | 1920 | 2433 | 960 |

Use the same origin and scale for drawing, hit tests, drag targets, popups and
tooltips. Apply the offset once. Recompute it on resize, including during an open
menu. These are preview coordinates. Still check in the game that Play clears the
inner tabs and that a click in an outer margin reaches only the scene.

The reference uses the 0.21d movie in Ruffle with sample English labels and account
data, shown on a plain background and on the same captured Skhid scene as the proposals.
The local test fixture adapts Scaleform placement tags and slider labels for Ruffle.
It supplies missing labels when the stock localization callback fails. The original
game client has not been run for this comparison. The pickers retain local selections.
The 3D scene, character, balances and other
windows are illustrative. Before deciding, check 4:3, 16:9, ultrawide and 4K, all shipped
languages and fonts, a long clan/name pair, large silver amounts, a single face, a squad
guest, a maintenance notice and an open page. No blank gold row, press-state coin, clipped
caption or invisible hit target.

## Play and loading

The current PvP label opens `MatchMakingSettings`. Its other choices are a separate
bot queue and, when available, clan play. Retire this selector, including any arrow,
old keyboard target or hidden queue selection. A player returning with a saved mode
must get the same quick play as a new account. Keep the existing service contracts.

| Entry or state | Placement and behavior |
| --- | --- |
| Play | Keep the 0.21 button. Invoke the current quick-play action. Label, availability and reason come from the game. Allow one request until answered. Show Leave, Ready, Not ready, squad member status or rejoin as appropriate. Enter acts once only on enabled PLAY at bare Home. |
| Bots | Open [Rooms → New room → With bots](#rooms) in one click. Show the existing form with the saved compatible choices. Only Create submits. Back returns to the opener. Keep the ordinary path through Rooms and the same membership restrictions in both. The standalone bot queue has different rules and rewards and stays out of this UI. |
| Clan matches | Enter from [Clan](#clan-and-team) when available. Team readiness belongs to that page. |
| Searching | Quick play goes straight to rooms. Only show search progress for an active request that supplies it. Keep cancellation in Play. If a room or its queue is active, show Leave there and mark Rooms even when its window is closed. |
| Match found and loading | Close menus without answering pending questions. Take over the original loading page with the current map picture, map and mode, icon, description, team rosters and progress. Refresh when players change. Release the input lock on return or refusal. |

## Equipment and Shop

The Home movie uses the original outfit plate, named slots, category row and
equipment buttons. One pair of panels serves both Inventory and Shop. The selected list tab uses
the original Play texture and top menu type. The active kit has a lighter
plate and a warm caption. The equipped items, edits
and skill choices belong to the same kit as the three indicators below it.

| Review state | Where to look | What stays live |
| --- | --- | --- |
| Inventory | A loadout name and level at the top, three named kits along the bottom | The kit pencil edits its tab in place. The five loadouts can be edited in their rows. Enter submits, Esc or clicking away cancels. Clear a custom loadout name to restore the stock one. |
| Skill choices | The two short columns beside pants and boots, and the second large slot | The skill and kit callbacks decide which of the six quick slots are pockets or artifact containers. The red lock moves with the restriction. Hover and the existing switch action stay on the affected slot. |
| Magazines | One to three icons per row, with clickable magazine counts | Occupied capacity greys out positions on the right of the other rows. Each click applies immediately. Weight stays on the kit. |
| Stat row | Regen, Speed and Weight have three equally spaced wells below the doll | The game supplies each value and its tooltip. A client with no kit or movement data leaves the corresponding indicator hidden. |
| Shop | The same list header, coin, filters and search well | Hide owned replaces the inventory-only bulk sale action. Comparing items uses the original check mark. |
| Compare | Two cards between the panels | The key strip sits above the additional rows on each card. Held keys light up independently and together. Ctrl neutralizes comparisons, Shift expands details and Alt includes the selected kit and skills. |
| Rename | Inline editor on the selected item | The original item name is the placeholder. Cancelling leaves the selected kit and item intact. |
| Appearance | Slot column beside the filtered list | The original selection, editing, compatibility checks and close handling remain in the current modifier controller. |
| Reroll | Selected item and modifier options with one silver cost | The existing choice and keep-old flow still owns the outstanding offer. |
| Upgrade | Target and donor together in the centre | The existing donor picker, cost calculation, confirmation and result stay in the same window. |

The render driver uses sample items and simulated client callbacks. It opens
these views, including a simulated kit rename. No request reaches a real account.
The following notes also cover behaviors to verify in the game.

The list uses the original 0.21d window and attached tabs. Inventory opens the
owned list. The Shop key opens the seller list from Home. The top-level Inventory
tab stays selected in both modes. Keep the existing rules for typing into search.

The **silver balance** sits in the list header beside the two tabs, clear of the
close button. The coin and amount ignore clicks. Five categories share the row
below the tabs. There is no Ammo category or balance tile.

Keep the available balance near the cost whenever a purchase, upgrade
or modifier dialog covers the header. Clan registration also needs the balance when Inventory is closed. A confirmation shows the
effect of the transaction once. Results show the match's net change. The balance
continues to update with the window closed.

```text
  loadout I–V ▾                    selected item / comparison       Inventory           Shop    ×
  [ 21 active slots       ]       [ two columns of properties ]    categories            silver
  [ pockets and shortcuts ]       [ modifiers and set effects ]    [ 185 × 133 ] [ … ] [ … ]
  [                       ]       [ context actions          ]    [     …     ] [ … ] [ … ]
  regen  speed   weight                                            search · list actions
  [ kit 1 ][ kit 2 ][ kit 3 ]                                      compare · sell or hide owned
```

| Part | Keep from 0.21d | Fit the current behavior here |
| --- | --- | --- |
| Left column | `PlayerProfile`, `PaperDoll`, original named slots | [Loadout](../../srp-026g/docs/notes/presets.md) dropdown with five choices and rename, then three named kit tabs. Selecting applies immediately. Show the associated skill build. Kit edits belong to that loadout. Keep locked slots, compatibility, the six quick places and their key picker, perk-dependent pockets, oxygen and the current kit's effects. |
| Below the doll | Weight strip | Equipment level beside the loadout name. Regen, Speed and Weight below the doll, each with its own breakdown. Leave out old gauges with no source. Open Magazines from the strip just below the two large slots. Validate limits before committing. |
| Centre | `SrvSelectedItemControl` and `SrvItemCompare`, the paired values and eight bars | Keep the selected item stable while browsing. Show current names, quality stars, modifiers, bonuses, set membership, Equip whole set and compatible form changes. Fit long detail in the expanded view. Alt shows in-match values, Shift expands, Ctrl shows neutral values. Keep the selected context through a list refresh. |
| Right column | `SrvInventoryList`, original three-across tiles and scrolling | One list with Inventory and Shop sub-tabs. Keep a separate search, category, scroll and selection per mode. Loadout badges I–V and current kit marks stay on owned items. Use current level ordering. Reserve the row below the grid for [search](../../srp-026g/docs/notes/item-search.md) in every mode, including the bench. Keep fuzzy and transliterated names, level, kind, faction and bonus filters. |
| Shop only | Seller selector above the grid | Faction, rank and availability, active offers, owned mark and Hide owned. Show only the silver price and the current reason for a locked offer. |
| Inventory only | Footer under tiles | Sell duplicates opens a count and total for the whole inventory regardless of filter. Use the existing exclusions, including equipped and saved items, stacks, ammunition, cosmetics and fully modified items. No bulk action in Shop. |

The original star has five artwork frames. Use blue (frame 2) for the first
rolled modifier, green (frame 3) for the second and gold (frame 5) for the
third. An ordinary item with only fixed properties has no star.

Hover uses the existing paired item cards. Keep their headers aligned and the
legend above the extra rows, even while the values change. Retain the game's
pointer positioning and scaling for long comparisons. The review centres a
sample pair so it is easy to compare the same items with and without keys held.

### Equipment sets

The mark beside the helmet shows progress as soon as a set piece is worn.
Hover to see the equipment icons and bonus values. Worn pieces appear in
color with a green underline and missing pieces are dim. The figures turn
green once the set is complete. For mixed outfits this space shows the set
with the fewest pieces left to equip. Ties favor more worn pieces, then
the first in slot order. The small emblem on an Inventory or Shop card
shows that item's set on hover and stays out of the way during a drag.
The emblem uses the same equipment art and lit state as the category filter.

The movie takes the translated name from `Sets.label`. It counts covered
slots and alternate forms with the existing `ArmourSet.missing` logic. The
server still owns the bonus. The review uses a shortened set fixture to show
the transition and checks that changing kits removes stale progress.

### Magazines

Inventory and Shop have five categories. All, Equipment, Weapons, Items and
Upgrades share the same exclusion for ammunition, including search results.
Use **Magazines** on the active kit to choose the count for each compatible
type. Click a magazine icon to change the count. The icons on each row show
how much room the other types occupy. Grey positions are outside the clickable
track. Each change goes straight to the kit. Closing the drawer sends nothing.
The kit has one weight readout.

The server supplies the selected amount at zero silver when the kit is saved.
The existing item stacks keep older saves and client callbacks readable.
Direct purchases and sales are refused. Match settlement retains these stacks
and the selected counts. Carry limits, minimums for Play, consumption during
a match and charges for other consumables keep their existing rules.

### Item actions and dialogs

| Action | Entry, contents and return |
| --- | --- |
| Move, use, equip | Retain drag targets and the context menu. Show legal destinations, count or swap confirmation when required, then refresh both locations. A rejected move restores both and the previous selection. Keep the 3D preview in step with the displayed kit. |
| Buy | From a tile, card, drop on a slot or the customization page. Keep seller, variant, destination and quantity together. Show unit cost, total and resulting silver. Respect existing defaults and confirmations for consumables. Route the purchased item back to the requesting slot. |
| Sell | From owned tile, card or equipped item when allowed. Show the actual current proceeds, including the quarter-price rule where applicable. Discard the old half-price calculation. Preserve modified-item handling and reconcile the visible balance once. |
| Attachments and appearance | Open a child of the selected owned item, including one selected while shopping. Keep the preview central with slots around it, compatible owned and purchasable choices on the right, and camo or decal controls in that same window. Back from decal editing returns here first. Close restores the same card and filter. |
| Upgrade | From the item card open a bench with target left, eligible donor list right, resulting modifiers and silver total in the centre. Warn on loss of extra modifiers. Cancel the warning to clear the donor alone. Keep Buy, Sell and Continue to Upgrade on eligible items. Show possible modifiers beside the bench, then one pending state and the result. No second price or chance selector. |
| Change modifier | Separate from Upgrade and from skill reset. Select the modifier, inspect possible replacements, pay once in silver, then choose the offered value or Keep old. Keep the choice open while required. Do not submit a second request on repeat input. |
| Rename | Name the item, kit or loadout from its own title, retain the target while validating and refresh its references on success. Account rename is only on Home. |

All these views read the same [predicted inventory and balance](../../srp-026g/docs/notes/lobby-prediction.md).
Keep temporary items local until the server supplies their identities. Search, duplicate
sales, badges and the doll must agree even if an answer arrives with the page closed.

## Character and skills

The 580-wide inventory plate holds the Character tree. Place the [five build buttons](../../srp-026g/docs/notes/skill-loadouts.md)
across its top, points available in the band underneath, then branch tabs
above the grid. Each tier has its own Roman numeral and segmented meter. The build applies to all three kits of the current loadout. Mark a shared build
so the effect on other loadouts is clear.

- Clicking a build selects it. Right-click or click the selected build to open the icon
  chooser anchored to that button. Group icons by branch. Esc closes only the chooser.
- Use current skill ranks, row requirements, mutually exclusive choices and explicit
  effects, including Medical, Technical and Knowledge of the Forest. The old perk tree
  supplies the frame and indicators. The actual grid must accommodate all current nodes.
- Left-click spends a point. Right-click refunds one when the remaining allocation
  meets the branch requirements. Each accepted edit applies immediately. Clear at
  the bottom resets the open branch. A dimmed skill and the meter show a tier
  requirement. The central lock marks a conflict or a blocked refund.
- Level-up opens the existing unlock panel with actual skill point and silver awards and
  an action into Character. Inspection of another player uses a read-only tree.

## Missions and factions

The [current quest rules](../../srp-026g/crates/session/src/v026g/quests.rs)
assign up to three active missions and pay completed ones automatically. A player
can earn progress without opening the page. Changing factions discards old active
missions, so show the consequences before confirming a switch.

The header shows the selected faction. Its rank and progress share a baseline.
On reaching the last threshold for that faction, the next cycle starts at the
first rank with prestige I. Each full cycle increases the Roman numeral. A
reward that crosses a threshold carries excess points into the next cycle.
The meter counts the points within the current rank. The account keeps every
seller unlock and its existing quest difficulty. See [the server and movie
contract](../../srp-026g/docs/notes/lobby.md#214-0x8e-reputations-old-0x36-09--proven-0x271740-021d-0x19e4cd).

Show missions only inside Factions. The journal receives mission updates directly.
The separate tracker was removed in [#4070](https://github.com/srp-survarium/skhid-srp/pull/4070). The 1250 × 710 journal has four reputation cards on the left and a
scrolling list of illustrated objectives on the right. Each card shows the
emblem, rank, prestige and progress. A check mark identifies the joined
faction independently of the one being viewed. Apply reward multipliers once.

| Entry | Where it goes |
| --- | --- |
| Right panel | Open the page focused on the current faction. Opening a faction cannot silently join it. |
| No faction | Open the faction chooser. Only Join commits. A mission detail shows objectives and rewards. Leave out old swap, accept and manual claim actions. |
| Joined faction | Click the card to alternate between the illustrated objectives and the faction description. Open Shop from the equipment panel. |
| Rank gained | Show the faction and newly unlocked items. An item opens its listing. Keep rank-up separate from account level-up. |
| Update or removal | Update the matching row. When empty, keep the faction rail and show the empty state in the mission list. |

## Rooms

Use the former Map tab and R. Give [Rooms](../../srp-026g/docs/notes/rooms.md) the combined equipment area, its
header, X, buttons and list controls. Chat can sit above it. Closing hides the page while
preserving membership. Membership and selection are different states. Bots enters
the same creation form as New room. Back, X and Esc end a Bots visit. Reopening Rooms shows the list. Apply the bots filter after loading account
defaults. Retain compatible choices, hide unsupported maps and weather and leave saved
settings unchanged on cancel. Never leave a room or queue just to open this form.

| Page | Layout and return |
| --- | --- |
| All rooms | Left table with name, max level, next map and weather, players, free places and phase. Show PIN, bots and queue marks with the row. Right preview has map, mode, state, members and their levels. Keep the selected room through refreshes by identity. Up and Down move, Enter or double-click joins. |
| Join or queue | Focus the PIN field for a locked room. A full room offers Queue when eligible. A friend's Join room opens the same flow with that row selected. Show a compatible loadout or lower bracket offer over the list with Switch and enter, Enter anyway or Queue where allowed, and Exit. On refusal retain prior membership and explain why. |
| New room | Private only. Put PIN and With bots at left, offered team sizes below when bots are on. Require four digits unless bots permit an empty PIN. Use the rest for the map and weather grid, modes and FFA variants. Remember current per-account choices. Submit once. Back restores the list. |
| My room | My room and All rooms switch the body in place. Put countdown, level, owner and phase above the vote. Roster below, split only when the mode and phase provide sides. Show eligibility, away, full and reconnect states. Keep Move, Kick and Start conditional on host permission. Include the lower-level room offer and a separate explicit Leave. |
| Vote | Up to four columns. In mixed public rooms put PvP first and bots second, even when data arrives in reverse order. A lone player or squad needs a bot vote to start. Private ballots have up to four cards. Keep FFA-only joinable from the list with its own eight variants. Show mode, votes, map, weather and the player's choice. Keep the countdown and sound alive with the window shut. |
| Return | With a room or queue active keep the Rooms icon and caption yellow and Leave room or Leave queue red. Reserve Play for rejoining when offered. Results cover the room. Incoming room state updates the page underneath without taking focus. |

## Clan and team

Reuse the dormant Clan tab, the Missions split and the Players list parts. These are
destinations for supported service states. Keep unavailable actions disabled or absent.

| State | Where the controls go |
| --- | --- |
| Reserve | Name and abbreviation on the left, live validation, eligibility and reservation action on the right. |
| Registration | Keep the reserved name visible. Put required and ready members, contribution progress, the supplied cost in silver and registration state together. Show the player's available balance by the contribution field. Gate Create on the service answer. |
| Invited | Show inviting clan and sender with Accept and Decline. Hiding an invite keeps it available in the invite list. |
| Overview | Clan identity and progress in the left rail. Daily message above members, ranks and actions on the right. Invite through the shared player search. |
| Manage | Reuse that roster with rank and permission editor beside it. Validate the daily message inline. Recheck permissions when membership changes. Back goes to Overview. |
| Team and tournament | Open from Clan. Show roster, open places, invites, readiness and the match action in one panel. Fold it on Esc without leaving the team. Respect team restrictions on quick play. |

## Players and inspection

Keep the 0.21 ranking window and its My place and Top 100 views. Retain player count,
page navigation and local highlight. Put the favourite weapon in the old rating column.
Restore the selected row on return from inspection.

- Rankings and room lists share the right-click player menu. Keep the applicable friend,
  private message, squad, clan, ignore, mute and inspection actions. Filter by relationship,
  role and availability. Keep moderation actions restricted to authorized users.
- Open a read-only version of the doll with that player's three kits and skills. Show
  their pockets and slots using their data. No edits, purchases or build selector.
- Double-click a result row to inspect that match's snapshot. Keep the result's right-click
  social actions, report and compliment separate. A missing snapshot must not silently
  turn into the player's current gear.

## Friends, squad, chat and History

| Surface | Placement and behavior |
| --- | --- |
| Friends | Original bottom-left button or F. Open above the strip with online state, friends, ignored players, incoming requests and player search. Show the request count on the button. Search results go back to whoever opened that search, including squad and clan. |
| Squad | Keep the 0.21 side panel with two places, commander, ready state and current kit icon. An empty place opens player search. The commander's Play and Join include the other member. Keep squad status visible during a page change. |
| Invites | Expand the old invite strip above the bottom bar. Squad, clan and team invites have separate actions. Closing the prompt hides it. Only explicit Decline rejects it. A withdrawn invite disappears in both places. |
| Chat | Original channel tabs with overflow. Room Chat directly after General while a member, plus squad, clan and private channels as supplied. Raise or hide a panel from its tab. Preserve focus, unread marks, timestamps, escaping, mute and history. Keep it below equipment and above Rooms. |
| Notices | Short-lived notifications above History for rewards, progress, invites and results. Clicking a result opens that report. Longer notices and blocking questions use dialogs. |
| History | Reuse the old bottom-right report control. Open a transient list above it with room for Watch replay, progress and failure text beside the match. A match opens its results. Dismiss on an outside click. Leave out the retired Matches tab and rating. |

## Results

Keep the 0.21 `SrvVictoryScreen` with the score and mode at the top, two team lists or
one FFA standings list, and individual earnings below. Fit the mode-specific leaders,
score breakdown and kit time in their respective sections. Use the current map and
mode resources in results, loading, room cards and History.

- Present XP, reputation and silver once, with a breakdown for replenishment.
  Include any [daily win](../../srp-026g/crates/session/src/v026g/bonus.rs) or item
  bonus in the awarded totals. Show a separate amount only if supplied. Keep the
  net silver total legible without expanding. Omit the sign-in popup and daily calendar.
- Put the drop and card action beside earnings. Maintain the pending, refused and used
  states by report. A consumed card stays disabled on reopening. Handle the map item
  independently. A refusal opens above results and closing it returns to the card.
- Closing current results shows My room if still a member, otherwise Home. Room changes
  under results must never dismiss them. A report opened from History uses the same
  page and returns to the previous context. Test both while votes change.

## Esc, settings, login and cursor

| Page | 0.21 starting point and additions |
| --- | --- |
| Esc | Keep the old vertical menu, Back, Settings and context-appropriate exit actions. Show match-only actions only during a match. Dismiss an open portrait menu or picker before opening Esc. |
| Game | Language and field of view near the top. Group HUD options for names, crosshair, markers, scores, chat and respawn below. Open view settings and previews as a child window. |
| Controls | Retain sensitivity with vertical lock. Open bindings in the old frame with keyboard and mouse picture, assigned actions, tap or hold and hold duration. Capture next key, resolve collisions, return focus to that action. |
| Graphics | Keep monitor, display mode, resolution, quality presets and separate gamma panel. Group renderer, Vulkan options, borderless mode, frame limits, latency, supersampling and performance readout. Retain row hints and preset dependencies. |
| Sound | Game and music volume, voice enable, device and volume with microphone test on this page. End a running test on close or device change. |
| Settings dialogs | Keep Apply, discard, reassignment, key capture and conditional promo entry with validation. Return from a child to its originating row. Preserve actual option availability and restart requirements. |
| Login | Original fields, saved-login choice, submit, connection status, failure and retry in the existing form. Show the agreement and exit confirmation over it. Keep the original localization and focus order. Do not invent a registration destination for the empty handler. |
| Cursor | Keep the 0.21 cursor art, hotspot and frame changes. Follow stage resize with a minimum scale of one. Verify hover and drag targets at 4K. |

The HUD itself, player markers, replay playback UI, launcher and website are outside this
movie redesign. Their settings and entry points remain available.

## Remove from the 0.21 base before adding pages

These are source and timeline edits for the future movie. Hiding a button on the first
frame won't prevent a redraw, hotkey, context menu or callback from bringing it back.
Follow the current [silver rules](../../srp-026g/docs/notes/silver-only.md) and [account and reward rules](../../srp-026g/docs/notes/premium.md).

| Area | Subtract | Keep and prove |
| --- | --- | --- |
| Status | Remove premium button, timer, hint, store and exchange actions, both currency displays, plus buttons, focus and hover states. Check `SrvStatusPanel.frame1`, `StatusPanel.configUI`, `draw`, listeners and width calculations together. | Keep one balance for equipment and payments. Verify login, resize and account change with Inventory closed, then open it to check the latest amount. |
| Profile | Remove paid character creation, extra paid slots, premium-only kit states, `buy_new_profile` and old per-character XP. | Three kit tabs per loadout. All enabled or locked for actual game reasons. |
| Checkout | Eliminate `PlayerInfo.coinsP`, `MessagePremium`, `ButtonPremium`, `go_to_store`, `accept_premium`, gold radio buttons and the payment branch in `MessageAsk`. Remove gold, exchange, premium time, discount and paid skill reset paths. | Use the supplied silver total and regular payment type. No client-side second conversion. No paid account benefits calculation. Keep only the drop card where the interface still calls it a voucher. |
| Cards and list | Remove the repair context action, `btn_context2` repair wiring, wrench, condition threshold, `InventoryItemRenderer.btn_repair`, `InventoryList.btn_fix` measurements and `fixElement`. Remove condition and reliability lines. | `btn_wear` equips an item. Keep it. Preserve the count in `condition_or_stack` for stacks. Show Sell duplicates only where applicable. Keep the star for item quality and real item bonuses. Neither grants a currency. |
| Doll and allocation | Delete the old autorepair and autobuy checkbox wiring, dependencies on those controls and repair deductions. Check the allocation panel for reads of a removed checkbox. | Quantities, limits, actual replenishment and resulting silver still update. No extra opt-in box. |
| Results and rewards | Remove `VictoryScreen.updatePremiumState`, synthetic 1.5× rows, `textFieldPremium`, offer, timer and repair lines. Ignore obsolete repair arguments at the boundary. Omit Daily and its popup. | Display server awards once and actual supply spend. Reopen through History with the same totals. |
| Other dormant paths | Leave out old test buttons, tutorial slides, Matches, numeric rating, old PvP queue and shop offers that no longer exist. | Keep current help text, live refusals and supported offers. Check unreachable handlers as well as visible strings. |

## Input, drawing and integration

1. Start a separate build from the original 0.21d movies and their own decoded classes.
   Verify them in isolation first. Keep 0.26g shipping until the complete set works.
   Use the 0.21d timeline as the owner of the display tree. A new window uses its actual
   frames, tabs, buttons, scrollbars, focus cues and sounds. Bind unnamed frame sprites
   from the same movie where needed. Keep data tables, current icons and translated text
   by meaning, never by assuming matching numeric sprite IDs between movies.
2. Keep the current movie-facing function names, argument shapes and nested targets
   at one boundary. Decode incoming updates there. Each feature owns its data even
   with the page closed. Views subscribe on open and release focus and listeners on
   close. No live request should depend on which unrelated page happens to be visible.
   Check the [route inventory](routes.md) before declaring a page complete.
3. Follow [Esc](../../srp-026g/docs/notes/esc.md), [transient windows](../../srp-026g/docs/notes/transient-windows.md) and [lobby keys](../../srp-026g/docs/notes/lobby-keys.md).
   F11 hides the whole interface. Restore it before consuming the next Esc or loading
   the match. Close a transient first. Give a context menu priority over text focus,
   otherwise release the text field before closing its parent. Close one visible layer
   at a time, menus above messages above windows. Respect non-closable choices. An
   unsolicited sync or loading transition cannot count as a player's answer.
4. Scale with the stage using width / 1920 below aspect 1.85 and height / 1080 above.
   Anchor both panels as in [Wide screens](#wide-screens), centre the side windows vertically on narrow screens
   and align tooltips, menus, drag ghosts and the scene hit region to the same transform.
   Compare original Calibri and the current extended fonts side by side in the same
   controls, including Cyrillic, Polish, Czech and Hungarian. Check all 12 languages
   before accepting a page.

## Review sequence

| Round | Put side by side | Failure to look for |
| --- | --- | --- |
| 1 · Home | Original and revised bar, Bots versus Shop, faction panel before and after joining, portrait and both pickers, compass for Rooms, wide screens | Unequal panels, clipped names, blocked gaps, duplicate counts or Missions, ghost currency or premium state, daily popup |
| 2 · Equipment | Inventory and Shop with the same loadout, Alt in the centre and on hover, both font sets | Lost selection, cropped comparison, a second balance or hidden repair hit area |
| 3 · Item actions | Buy, sell, upgrade, reroll and customization in normal, pending and refused states | Wrong target or duplicate charge after returning |
| 4 · Progression | Skills with shared build and draft, Missions before and after joining, level and rank messages | Wrong kit changed or wrong seller on return |
| 5 · Play loop | Quick play, list, join offer, create with and without bots, vote, loading, results over room and reopened report | Old mode survives login, Play fires twice, room state steals focus, reused card |
| 6 · Social | Clan states, Players, inspection, friends, squad, invites, chat and History over open pages | Wrong player or search target, Esc declines an invite |
| 7 · Other movies | Esc, every settings tab and child, login, cursor, language and scale extremes | Focus loss, missing glyphs, wrong screen on return |

Only the first round has a visual study here. For subsequent rounds show the original,
the modified page and its open dialogs at the same scale. Then exercise the agreed
layout with fixtures and the real client, including relogin and transitions between
movies. Review page by page and ship the complete set together.
