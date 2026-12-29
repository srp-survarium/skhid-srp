# Cursor, debug_animations, login_menu: the screens' interfaces and parts

Three small movies in one note, a section each: [cursor](#cursor),
[debug_animations](#debug_animations), [login_menu](#login_menu). Read
2026-12-29 from the ActionScript, the converted panels, the 0.26g executable
(addresses are its VAs, preferred base 0x10000), the patches, the host and the
art in the mounted movies. Nothing was run: no game, no test, no build.

| Movie | Calls in | Calls out | ActionScript, own / all | Converted panels | What is left to do |
| --- | ---: | ---: | ---: | ---: | --- |
| cursor | 1 | 0 | 76 / 76 | 119 | delete the panels, no screen is needed |
| debug_animations | 5 | 0 | 796 / 6,831 | 2,752 | one table, or drop the movie (a decision) |
| login_menu | 8 | 6 | 2,429 / 11,121 | deleted | nothing: [its screen](../native-ui.md#login) |

"Own" leaves out the CLIK, Scaleform and GreenSock classes in the movie's
folder. Besides calls, every movie gets the size, the clock and the input from
the game's view methods; those are the host's and not listed.

# cursor

## Calls in

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.setCursor` | frame: uint, 1 to 13 | stock: `login_menu::set_cursor` 0x28D2D0 and `lobby_menu::set_cursor` 0x225130 | the pointer's picture |

The number is a byte widened to uint. The login passes on what its movie asked
for in `set_mouse_cursor`. The lobby does the same (0x28C30C), only when the
number changes, and also calls it from `lobby_character` while a decal is placed
(0x2639A1, 0x263ABB, 0x265BEE, 0x265C06).

Four places mount the movie: `login_menu::query_resources` (0x21ED69),
`lobby_menu::query_resources` (0x21E5B0), `game_options::initialize` (0x1FFCA8,
the menu over a match) and `game_world::load` (0x1F8F3B). The last two never
call `setCursor`: there the pointer stays on frame 1.

In the old movie, never called: nothing. `onMouseMove`, `onStageResize` and
`frame1` are its own event handlers.

## Calls out

None.

## Parts

**The pointer.** One picture at the mouse, its origin on the hot spot.

- ActionScript: `cursor_fla/MainTimeline.as` 22-54 (56 lines), `mouseSymbol.as`
  (20 lines, stops on frame 1).
- Converted: `panels/src/cursor/cursor_fla.rs` 3-90, `symbols.rs` 3-29.
- Rust that draws it now: `src/cursor.rs` (`CursorAtlas`), owned by
  `Source::Cursor` in `src/layers.rs`. It bakes each frame of `mouse_mc` once
  per window size, moves the tile with the mouse and applies the movie's scale
  (width / 1920 below an aspect of 1.85, else height / 1080, never below 1).
- Art: `mouseSymbol`, 13 frames, placed on the root as `mouse_mc`. Frame 2 is
  the same shape as frame 1, so arrow and hand look the same.
- Names of the frames (`survarium/constants/Cursor.as` in the login's tree):
  1 arrow, 2 button, 3 open hand, 4 grab, 5 rotate, 6 I-beam, 7 move, 8 and 9
  the two diagonal resizes, 10 add, 11 remove, 12 wait. Frame 13 has no name.
- Dead: both converted panels, in the game. No mode of `SKHID_RUST_UI` opens
  them: `ffi.rs` and `ffi/native.rs` send the movie to `Layers::open`, and
  `Screen::create` and `Layers::open_screen` refuse it. Only
  `tests/movies.rs` opens them, through `Stage::open`, as the reference the
  tiles are compared with.

## Controls

None. No focus, keys, text or tween.

## Typed state that exists

Nothing in `client-ui/model`. `layers.rs` has `Pointer { x, y, selection }`
and `Tiles { Empty, Baked, Failed }`. `selection` is a raw u32: 0 and anything
past the last frame draws nothing (`CursorAtlas::place`). That was for the
fallback to the original renderer, which an exclusive start does not have.

## Tests that exist

- `tests/movies.rs`, `mounted_movies`: the `Movie::Cursor` arm (frame, place,
  scale at 4K, a missing function refused).
- `tests/movies.rs`, `cursor_layers` and `assert_tile` (called from that arm):
  every frame's tile against the converted movie, two views at once, half
  pixels, 1280 x 720 and 3840 x 2160, reuse of a closed id.
- `tests/movies.rs`, `login_layer`: a cursor opened under an id the login had.
- `examples/d3d11.rs`, `independent`: the tile through the game's ABI.

## Work packages

**small-cursor: delete the cursor's converted panels.**

- Covers: `panels/src/cursor*`, `CURSOR` in `panels/src/lib.rs`, the
  `Movie::Cursor` row of `program`. `Stage::open(Movie::Cursor, ..)` becomes an
  error. About 80 lines of test code change, 122 lines go.
- Depends on: nothing.
- Compare: first record a digest of all 13 tiles and their origins at
  1280 x 720, 1920 x 1080, 2560 x 1440 and 3840 x 2160 while the panels still
  agree with them. The tests keep the digests.
- Also here: parse the number into a frame type at `Layers::select`, with one
  stated answer for a number the art has no frame for.
- Could go wrong: `mounted_movies` and `Movie::ALL` walk every movie and expect
  a stage for each. What the stock player shows for a frame the art lacks was
  not checked.

# debug_animations

**Whether a player ever sees it: no.** Despite its name the movie draws the
network statistics tables.

- The one place that mounts it is `game::on_base_resources_created` (0x1EB00C),
  behind the byte game+5870h. The constructor sets that byte only when
  `-net_stats` is on the command line (0x1E9B84, key 0xA9CE04). Without it the
  movie is never read and never created.
- With it the game asks for 22 instances at once (count 16h at 0x1EB01C) and
  gives them to eleven tables (0x1EB3C0, game+5364h to +538Ch).
- `network_client::draw_match_stats` (0x27F780) fills and shows them, called by
  `game::tick` (0x1EC94C) for every network client, in the lobby too. Its stack
  frame is 5.8 MiB. Patch 128 gives the logic thread 2 MiB, so the option is
  read to crash the game at the first tick with a network client, before a
  table shows ([client_patch.md](../client_patch.md) 3.77). Not run.
- Nothing we ship passes the option.

| Table (`survarium::network_stats_*`) | Instances | `setShift` of each |
| --- | ---: | --- |
| `seconds` | 2 | (20, 0) (20, 20) |
| `orders_channel` | 1 | (1280, 665) |
| `packets` | 2 | (20, 65) (20, 85) |
| `packets_sequence` | 1 | (652, 0) |
| `ports` | 1 | (652, 63) |
| `match_received_messages` | 3 | (20, 626) (20, 646) (20, 666) |
| `match_rejected_messages` | 2 | (1240, 866) (1240, 886) |
| `match_sent_messages` | 3 | (20, 258) (20, 278) (20, 298) |
| `lobby_received_messages` | 3 | (20, 0) (20, 20) (20, 40) |
| `lobby_sent_messages` | 3 | (20, 0) (20, 20) (20, 40) |
| `lobby_torrent` | 1 | (20, 60) |

A table of two or three instances uses the first ones for the headings over
groups of columns, and the last for the columns and rows.

## Calls in

All from the stock executable. When a table is made, each of its instances gets
the shift and the offsets (`packets_sequence` and `ports` send the offsets
first), then the columns, then an empty `setData`. After that only `setData`.

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.setShift` | x: uint, y: uint | the eleven tables, 22 sites (first 0x1F5AE8, last 0x2162A8) | the table's top left corner |
| `horizontal_offset` (a set, no `root.`) | 1: uint | `packets_sequence` alone, 0x20F0BB | meant as the space between rows |
| `vertical_offset` (a set, no `root.`) | 1: uint | 9 sites (first 0x1F5BA6) | meant as the space between columns |
| `root.setProps` | `[{width: uint, name: String, textAlign: uint}]` | 8 sites (first 0x1F5FFA) | the columns and their headings |
| `root.setData` | `[[cell]]`, a row per line, a cell per column | 23 sites (first 0x1F603C) | the rows |

`textAlign`: 0 left, 1 centred, anything else right. A cell is one of two
closed shapes, and no other field name of a cell is in the executable:

| Cell | Fields the game sends | Built at |
| --- | --- | --- |
| Text | `text`: String, `txColor`: uint, `textAlign`: uint | 0x1F56E0 |
| Colour | `text`: " ", `backgroundAlpha`: 0.25, `progressAlpha`: 0.5, `cur`: 1, `pgColor`: uint | 0x20F8E0, `packets_sequence` only |

The two offsets need care:

- The movie spells its setter `vertival_offset`, so `vertical_offset` never
  reaches it. `horizontal_offset` exists.
- Neither path starts with `root.`. Whether the stock player resolves such a
  path was not established.
- The Rust host refuses it as `Error::Path` (`ControlPath::parse`), and
  `refused` in `src/screen.rs` lets only `Error::Rejected` pass. So the first
  such set stops the view, for panels and for a screen alike.

In the old movie, never called:

- `getHeight`, `setOffset` (only from inside), the `vertival_offset` setter.
- `Row.addElement`, `DListItemRenderer.updateText`,
  `DListItemRenderer.configUI`.

## Calls out

None.

## Parts

**The table.** Columns side by side, a heading over each, cells below.

- ActionScript: `debug_animations_fla/MainTimeline.as` 58-252,
  `survarium/debug/Row.as` (112 lines, a column),
  `survarium/debug/DListItemRenderer.as` (209 lines, a cell),
  `survarium/constants/TextAlign.as`, `Rower.as`, `DebugItem1.as`.
- Converted: `panels/src/debug_animations/debug_animations_fla.rs` 3-305,
  `debug.rs` 3-278 (cell) and 280-392 (column), `constants.rs` 3-24.
- Fed by all five calls. Makes none.
- Art: `DebugItem1`: `_txback`, `_back` and `_progress` (each 128 x 24 at 0.833
  of its height, alpha 0.5; the last two hold a `body` that takes the colour)
  and `textField` (13 px, white, no wrap). `Rower` is an empty sprite. Both
  names are the art's only live ones.
- Geometry: a heading at y + 5, the first cell at y + 25, rows 22 apart,
  columns 2 apart, a heading 2 in from its column. A cell's text field is its
  column's width less 2.
- Dead in it: the ten columns `frame1` makes before the game's own, `names`
  (the game names every column), a partly filled bar (`cur` is always 1 and
  `tot` never sent), `bgColor`.
- Also dead: `DebugScrollingList` and `InventoryToggleButton`, exported but
  never placed or made, and with them every CLIK class in the folder (6,035
  lines): `controls_controls.rs` (1,435 lines), `controls_managers.rs` (224),
  `controls_utils.rs` (66) and `symbols.rs` 13-296.

What the converted panels already do otherwise: the ActionScript adds a cell to
every column at each `setProps`; the panels keep two placeholder rows instead
(`debug_animations_fla.rs` 263-265). Both are gone after the first `setData`.

A text cell comes without `backgroundAlpha`. The panels turn the missing value
into alpha 0, so no ground shows behind the text. The stock player was not
checked.

## Controls

| Need | Uses | Behaviour relied on |
| --- | ---: | --- |
| Label made in code | a heading per column | the `tahoma` font, white, aligned left, centre or right in a set width, a dark shadow (distance 0, blur 4, strength 1.5) |
| Label of the art | a cell each | text, colour, alignment, a set width |
| Tinted, stretched clip | up to 3 a cell | width set on its own, alpha, one solid colour |
| Rows | 1 | their number follows the data; no scrolling |

No button, list, scroll bar, focus, keyboard, pointer or tween is live.
`Scene` lacks today: a label made in code, left and right alignment, a width on
its own, and a drop shadow.

## Typed state that exists

Nothing in `client-ui/model`.

## Tests that exist

- `tests/movies.rs`, `animation_table_rebinds_headers_and_replaces_data`:
  columns 2, 1, 1, 2, text and bar cells, a row too long refused, rows to zero
  and back. Usable as a script, but its cells carry `backgroundAlpha`, `tot`
  and `bgColor`, which the game never sends.
- `tests/movies.rs`, `mounted_movies`: the `Movie::DebugAnimations` arm calls
  `root.setOffset`, which the game never does. It goes with the panels.

## Work packages

**small-debug: the statistics table, or no table.** A decision comes first.

- Write it: `src/native/debug_animations.rs`, about 350 lines of Rust from
  about 600 of ActionScript. Messages: `Shift(x, y)`, `Columns(Vec<Column>)`,
  `Rows(Vec<Vec<Cell>>)` with `Cell::Text` and `Cell::Colour`, and the offsets.
- Drop it: no screen, and `Movie::DebugAnimations` leaves the table of movies.
  Then `-net_stats` under an exclusive start ends with the host's refusal
  instead of a crash. This costs a few lines and loses nothing a player can
  reach.
- Either way 2,752 lines of panels go, and `tooltip::DEBUG`
  (`panels/src/tooltip.rs`), which nothing else uses. No class of
  `panels/src/common` belongs to this movie alone.
- Depends on: a label made in code with alignment and shadow (shared with
  small-login-form). No control.
- Compare: one instance, whole picture, 1280 x 720 and 1920 x 1080. Calls:
  `setShift` (20, 65), `setProps` with 2, then 15 columns of all three
  alignments, `setData` empty, 8 rows of text cells, 2 rows of colour cells,
  fewer rows, more rows. Leave the two offsets out: they stop the panels.
- Could go wrong: the column positions of the old movie depend on a column
  having a width at the moment of `setProps` (`if(column.width)`), which holds
  only because the placeholder cells are still there. The order of the calls
  above keeps to that.

# login_menu

## Calls in

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.save_checkbox.selected` (set) | Boolean | stock, `login_menu::on_resources_ready` 0x28D910 | the saved setting, once, before the texts |
| `root.set_localization_data` | Object: key to String | stock, 0x28DB65 | every text of the screen, once |
| `root.set_status` | String | stock, 0x21F767, from `set_status` 0x21EEA0, `update_online_queue` 0x21F430 and the handler 0x28CE30 | the line under the form |
| `root.sign_in_btn.enabled` (set) | Boolean | stock, `enable_button` 0x21F3D0, and false at 0x28CEB3 and 0x28D0E1 | whether one can sign in |
| `root.login_input.text` (set) | String | stock, 0x21F23E, with each status | the saved name |
| `root.password_input.text` (set) | String | stock, 0x21F28E, with each status | `******` for a saved password, else empty |
| `root.show_eula_wnd` | none | stock, 0x21F13D, status 10 | the agreement window |
| `root.save_checkbox.selected` (get) | answers Boolean | stock, 0x28CF68 inside the sign-in handler; the host after a submit and at the start | the check box |

What the sender relies on:

- `set_localization_data` carries the 1,269 rows of `login_menu_strings`
  (`localization/flash_movies_localizations.options`), translated, and `EULA`,
  the agreement's text. The movie reads 14 keys of it: `login_label`,
  `login_default_text`, `password_default_text`, `save_password_str`,
  `st_srp_login_account_hint`, `exit_game_confirm_text`,
  `exit_game_confirm_accept`, `exit_game_confirm_cancel`, `EULA_label`, `EULA`,
  `accept`, `cancel` and, with no visible effect, `exit` and
  `registration_str`. It also asks for `ok` and `label_cancel`, which the table
  does not have: a missing key shows as `#key`.
- The status is one of 26 codes (table 0x21F2A4). 3 is "ready" and enables the
  button; every other code disables it. 0, 1, 2 and 8 set a wait
  (login_menu+F0h) after which `login_menu::tick` enables it (0x21EB99). 4 shows
  nothing. 11 is the online queue, which enables it when its turn comes. 12 to
  25 are bans. 5 has no entry.
- The codes 3, 4 and 10 send an empty status. The queue's text and the ban's
  come ready made; patch 116 writes the ban's anew (0x21F217).
- Our login server never answers with the code that leads to status 10 (0x24,
  `sign_in_eula_check_failed`), so on Skhid the agreement window does not open.
  The executable can still call it.
- Patch 631 sets `root.save_checkbox.selected` once more, to the submitted
  form's own value, just before it hands a submit to the game's handler
  (`set_save` in `rust/patches/src/vostok/rust_ui.rs`). In an independent start
  that set reaches our view.

In the old movie, never called: `Message.hideMessages`, `Message.showMessages`,
`LocalizationData.logNullLocals`. `onRegistrationClicked` is empty.

## Calls out

`ExternalInterface.call` names, parsed by `Pending::parse` in `src/login.rs`
into `ui_abi::LoginAction`. The game's handler is
`login_menu_external_handler::scaleform_callback` (0x28CE30). It runs in the
next login tick (`rust_ui.login_tick`, 0x21EBCB), not inside the click.

| Name | Arguments | When |
| --- | --- | --- |
| `sign_in_button_clicked` | name: String, password: String | the button, or Enter in either field while it is enabled |
| `exit_button_clicked` | none | Exit confirmed in its dialog |
| `eula_agree_button_clicked` | name, password | the agreement accepted |
| `eula_not_agree_button_clicked` | none | the agreement cancelled, or closed with Esc |
| `set_mouse_cursor` | 1 arrow, 2 button, 6 I-beam | what is under the pointer changes |
| `sound_play` | 0 click, 1 hover, 4 typing, 8 erasing, 13 a dialog opens | below |

- The host adds the check box to a submit (`Pending::finish` reads
  `root.save_checkbox.selected`). A screen can return the whole form at once.
- `cancel_changes` is sent too, when the agreement is cancelled
  (`MessageEULA.as` 100). The login's handler does not know it and `Pending`
  drops it. Not ported.
- The game's handler also takes `registration_button_clicked` (0x28D1B3, opens
  the old forum's sign-up page). The movie never sends it.
- The game copies at most 99 bytes of the name and 47 of the password
  (0x21F7A0, 0x21F7E0), cut without a word. The fields take 120 characters.
- A submit is ignored while the wait above runs.

## Parts

Line numbers of `LoginMenu.as` unless another file is named. The converted
document class is `panels/src/login_menu/symbols.rs` 224-974, its constructor
637-973. Shared converted classes are in `panels/src/common`.

**1. Background and scale.** The picture over the whole screen, and the scale
of everything.

- 137-140, 291-315. Converted 398-482 and 200-222.
- Scale: height / 1080, cut to a hundredth. The width has no say; the lines
  that compare the aspect (294-301) are overwritten.
- The picture is 2090 x 1080. Past an aspect of about 1.94 it grows from its top left corner
  until it covers the screen, and only then is it smoothed.
- Art: `LoginBackground` (a bitmap).
- Calls: none, only the size.

**2. The form's column.** The dark strip at the right that holds all fields. It
fades in.

- 56, 145-146, 192-202, 277-284; `PanelContainer.as`. Converted 360-383, 976-994.
- Its right edge is 40 from the screen's right, its top at 0, x cut to a whole
  number. It fades from 0 to 1 in 0.8 s after 0.5 s, easing out.
- Art: `PanelContainer`, one frame: the strip 553 x 1080, a picture above the
  fields, and the named children `login_input`, `password_input`,
  `save_checkbox`, `sign_in_btn`, `register_btn`, `status`, `loadingIndicator`,
  `spriteMail`, `spritePass`.

**3. Name and password.** Two fields with a small icon in each.

- 151-155, 109-128, 172, 176-177, 203-205; `survarium/controls/SrvTextInput.as`;
  `EnterTextArea.as`, `SpriteMail.as`, `SpritePass.as`. Converted 102-149,
  996-1060, and `common/controls.rs` 1810-2028.
- Calls in: the two texts, the two placeholders. Out: `sign_in_button_clicked`,
  `sound_play` 4 and 8, `set_mouse_cursor` 6.
- An edit of the name by the player empties the password. A text from the game
  does not.
- Art: `EnterTextArea` (frames `default`, `focused`, `disabled`), `SpritePass`.
  `SpriteMail`'s own bitmap is removed and a person's outline drawn in code.
- Dead: the `disabled` frame, the over and out states.

**4. "Save password".** A check box with its text.

- 149, 181; `CheckBoxSkinned.as`. Converted 13-100 and
  `common/controls_controls.rs` 3118-3199.
- Calls in: the check box's set and get. Out: `sound_play` 0 and 1.
- Art: `CheckBoxSkinned`, eight states of ten frames.

**5. Sign in.** The button, the status line and the spinner beside it.

- 75-81, 150, 156-158, 161-162, 173, 219-233, 286-289, 317-324;
  `SvButton1Focused.as`, `LoadingIndicator.as`. Converted 266-301, 385-396,
  484-498, 1120-1175, and `common/symbols.rs` 528-554.
- Calls in: `set_status`, `sign_in_btn.enabled`, `login_label` (upper case).
  Out: `sign_in_button_clicked`, sounds, cursor.
- The status line is at alpha 0.2 until the first submit and at 1 from then on.
- The spinner starts at a submit and stops when the button is enabled again. It
  stands left of the status text's first line: line start less its own width
  plus 5. Each new status moves it.
- Art: `SvButton1Focused`, `LoadingIndicator` (33 frames: eight dots join one by
  one, then keep turning), the text field `status`.

**6. The hint under the button.** "Account created on first sign-in".

- 207, 252; `SrpLoginHint.as`. Converted 1062-1118.
- A text field made in code: at the name field's x and the register button's y,
  269 wide, 56 high, Calibri 18, white, centred, wrapped.
- It hides `register_btn` for good. Dead with it: `SvButtonEmptyBack.as`,
  `ButtonLink.as` (converted 1177-1239 and `buttons.rs`), `registration_str`.

**7. Exit.** The cross at the top right, and Esc.

- 82-108, 141-144, 175, 187-191; `ButtonCloseWindow2.as`. Converted 555-598 and
  `common/symbols.rs` 156-219.
- 20 from the top and the right edge. It takes no focus. Esc closes the open
  dialog, or opens the exit dialog when none is open.
- Art: `ButtonCloseWindow2`. It has no text field, so its label `exit` never
  shows.

**8. The exit dialog.** A text and two buttons over a dark screen.

- 96-104, 163-168; `survarium/controls/Message.as`; `MessageBase.as`,
  `MessageInfoBase.as`, `MessageAcceptBase.as`, `MessageAccept.as`,
  `MessageApply.as` in `survarium/messages`. Converted
  `login_menu/messages.rs` 3-372, `common/controls.rs` 580-1185,
  `common/messages.rs` 3-368.
- Out: `exit_button_clicked`, `sound_play` 13 when it is made.
- 300 wide, as high as its text needs, the buttons 119 wide side by side at the
  bottom. A longer accept text widens both buttons, and the box if they would
  stand out of it.
- Art: `MessageSmallBackground`, `SrvButtonSkinned`, `BackBlack`.
- Dead: the pattern (`ContextPattern`, `_patternSprite`, `_patternOverSprite`):
  drawn into sprites that are never added. Only the widening in
  `updatePattern` has an effect. The queue of several dialogs is not reachable
  here except the agreement arriving while the exit dialog is open.

**9. The agreement.** A title, a long text with a scroll bar, two buttons.

- 235-245, 326-334; `MessageEULA.as`, `EulaTextArea.as`, `BigLabel.as`,
  `SrvScrollBar*.as`. Converted `login_menu/messages.rs` 374-662, 151-198, and
  `common/controls_controls.rs` 4564-4945 (label), 5681-7203 (scroll bar),
  9092-9873 (text area).
- Calls in: `show_eula_wnd`. Out: the two `eula_` calls.
- 532 x 684. The accept button stays disabled until the text was at its last
  line once.
- Art: `BackgroundEULA`, `EulaTextArea`, `BigLabel`, `SrvScrollBarSkinned` with
  `SrvScrollBarTrack`, `SrvScrollBarThumb` and `SrvScrollBarArrow` (the arrows
  are 14 x 1 px, all but invisible), `SvButton1Focused`, `SrvButtonSkinned`.
- A fault of the old movie: `label_ok` is given twice (242-243) and the second
  wins, so the accept button reads `#label_cancel`. The converted panels do the
  same (303-320). A screen should show `accept`.

## Controls

| Need | Uses | Behaviour relied on |
| --- | ---: | --- |
| Button | 6 in 3 skins: sign in and agree (`SvButton1Focused`), two in the exit dialog and one in the agreement (`SrvButtonSkinned`), exit (`ButtonCloseWindow2`) | states up, over, down, disabled at frames 1, 11, 21, 31; focus looks like over; Enter or Space presses on key down and clicks on key up; a click needs press and release on it; hover sound when enabled, click sound with the mouse only; the hand over it even when disabled; label in capitals where the caller says so |
| Check box | 1 | the same with a second set of states, frames 41 to 71; hover and click sounds, also when disabled; its text is part of the target |
| Text input | 2 | placeholder in italic grey, shown as plain text also for a password; dots for a password; 120 characters; focus selects all; shift and ctrl selection, copy and paste (not of a password), Home, End, Delete; ctrl with an arrow jumps by a space; typing sound on a change and on a caret move, erasing sound on Backspace and Delete with something to erase |
| Focus | 1 order | the name has it after 10 ms; Tab and Shift+Tab over the two fields, the check box and the button, arrows too (from a field only at its end); not the cross; a dialog keeps Tab inside and gives the focus back when it closes |
| Text area with a scroll bar | 1 | read only; wheel; arrows one line; Page Up and Down a page; Home and End; thumb dragged; a click in the track one line, repeated while held; thumb size by the page's share |
| Dialog | 2 | modal, centred, dark ground at once; opens and closes in 0.1 s with alpha and a scale of 0.9; Enter up accepts; Esc closes |
| Label | 1 | the agreement's title, centred, wrapped |
| Text made in code | 2 | the hint; the exit dialog's text with a shadow (2 px down, blur 3) |
| Timeline animation | 1 | the spinner: play from frame 1, stop at frame 1 |
| Tween | 2 kinds | the form's fade, the dialogs |
| Autosize and metrics | 3 | the status line's first line start; the dialog's text height; a button as wide as its text (text width plus margins plus 5) |
| Layout by the stage | 4 | form right -40, cross right -20 and top 20, dialogs centred, background covers |

None of: radio or tab bar, list, slider, drop-down, tooltip, context menu, drag
and drop, html text, controller. The ActionScript links `ToolTip`,
`DragManager`, `PopUpManager`, `ButtonGroup` through CLIK and uses none.

What `Screen` and `Scene` lack for it today: pointer and key events, focus, a
text field to type in, set and get of a path (`View::dispatch` answers every
request but a call with `Fault::Target`), an answer to `Stage::controls()`,
actions to the game, text made in code, text metrics, a drop shadow, a width or
height on its own over the art's nine-slice, a bitmap without smoothing
(`Scene::picture` always smooths).

## Typed state that exists

Nothing in `client-ui/model`. Typed already, at the edge:

- `ui_abi`: `LoginAction`, `Form`, `Field`, `LoginCursor`, `LoginSound`.
- `src/login.rs`: `Pending`, which parses the movie's calls into them. With a
  screen that returns `LoginAction` itself it is not needed.

States the screen should name, now flags and listeners:

- Sign-in: ready, asked (spinner on), refused for now (the game disabled it).
- The status line before and after the first submit.
- Dialog: none, exit, agreement not read to the end, agreement read.

## Tests that exist

- `tests/movies.rs`, `login_dialogs`: Esc, cancel, submit, Esc twice, the
  agreement declined, read with the wheel and accepted, exit confirmed.
- `tests/movies.rs`, `login_keyboard`: texts sent three times with focus in a
  field, typing, select all, Tab, Shift+Tab, the emptied password, Backspace,
  Home, Delete, End, Enter; the submitted form.
- `tests/movies.rs`, `mounted_movies`: the `Movie::LoginMenu` arm (the fade at
  0.5, 0.9 and 1.3 s, status, Enter, the three cursors, one submit a click),
  with `interactive_login` and `login_layer` before it.
- `src/login.rs`, `only_login_actions_with_exact_arguments_can_leave_the_movie`.
- `examples/d3d11.rs`, `login` and `independent_login`: the same through the
  game's ABI.
- `tests/support/compare.rs`, `against_panels`: the step-by-step comparison to
  use for the new screen. Its steps have calls, sets, clock, input and resizes.

Most of these read members of the old movie (`root.sign_in_btn.label`,
`root.panelContainer.alpha`, `point_at_login`). They need `Stage::node` and
`Stage::controls()` for a screen.

## Work packages

**Done, 2026-12-29**, all four: [the screen](../native-ui.md#login), its
differences in the [engine plan](../../PLAN-RUST-ENGINE.md#differences). The
converted files named above are deleted. What follows is the plan as it was.

In this order. Together about 1,500 lines of Rust.

**small-login-host: what a screen may be asked and may ask.**

- Covers: `Screen` gets sets and gets of a path, input events, the control
  points for `Stage::controls()` (names used here: `SignIn`, `Confirm`,
  `Cancel`, `ReadToEnd`, `TermsText`) and a typed action out. For the login that
  action is `LoginAction` with the whole form, and `ReadSave` a typed question.
- Reads: `src/ui/exchange.rs`, `src/screen.rs`, `src/callbacks.rs`,
  `src/login.rs`. About 250 lines.
- Depends on: nothing here. Other movies need the same; one worker should do it
  for all.
- Compare: `player_icons` keeps its digests; a set to it is still refused.
- Could go wrong: `Screen::create` for the login fails when the check box has no
  answer before the first frame (`src/screen.rs` 842).

**small-login-form: parts 1 to 7.**

- Covers: messages, background, column, fields, check box, button, status,
  spinner, hint, cross. About 750 lines from about 1,100 of its own
  ActionScript.
- Depends on: small-login-host; shared button, check box, text input and focus
  order; text made in code; text metrics.
- Compare: `against_panels`, whole picture, at 1280 x 720, 1920 x 1080,
  2560 x 1080 (the background grows) and 1024 x 768. Steps: the check box set,
  the texts, each kind of status, the two fields set, button on and off, the
  clock in 100 ms steps through the fade, hover and press on each control, Tab
  through all, typing in both fields, Enter, the texts again, a resize.
- Could go wrong:
  - The spinner after a click with the mouse. The converted panels stop it at
    the button's next state change if the button is still enabled then. The
    original disables it inside the call; here the game answers a tick later. So
    the panels likely lose the spinner on a mouse click. This was read, not run.
    The screen should keep it until the game enables the button, and the script
    should submit with Enter.
  - Focus on the name comes twice, at once and after 10 ms, and selects its text.
  - A status always comes with both texts, so it can overwrite what the player
    is typing. The old movie does that too.
  - Names in Cyrillic with accents, and text wider than the field.

**small-login-dialogs: parts 8 and 9.**

- Covers: the dialog (one enum, one open at a time), the exit question, the
  agreement with its scrolled text. About 500 lines from about 1,100 of its own
  ActionScript.
- Depends on: small-login-form; the shared dialog, text area and scroll bar.
- Compare: the same script tool, whole picture. Steps: Esc, clock in 20 ms
  steps, Tab, Enter up; the cross with the mouse; Cancel; then
  `show_eula_wnd`, wheel to the end, drag the thumb, track, Page Down, both
  buttons, Esc; a resize with each open; a long exit text and a long accept
  label.
- Could go wrong:
  - After a resize the first dialog opens without the scale: `updateBack` puts
    it at full size at once and only the alpha runs. Later ones scale. Keep it or
    leave that frame range out of the comparison, and say which.
  - The accept text of the agreement differs from the panels on purpose.
  - The agreement asked for while the exit dialog is open: the old movie queues
    it.

**small-login-finish: the switch.**

- Covers: the four tests on the new screen, a digest of the script, then the
  deletion of `panels/src/login_menu*` (1,924 lines), `LOGIN_MENU` in
  `panels/src/lib.rs`, `Pending` in `src/login.rs`, the login's rows in the
  shared inspector (`panels/src/shared/symbols.rs` 483-552).
- Depends on: the three above.
- Every shared class the login uses is used by another movie as well, so
  `panels/src/common` gets no smaller here.
- Not proven by it: the picture against the original in the game, input delay,
  and a sign-in to a real server.
