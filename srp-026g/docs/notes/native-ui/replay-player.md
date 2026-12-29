# Replay player: the screen's interface and parts

The controls over a `.sur` replay: play and pause, seek, speed, camera
smoothing, the list of players to follow, the free view. The game loads
`replay_player.swf` only for a replay (0x1F8FA6) and holds it at `game_world_ui` +14h. A live match has none.

Read from `flash/replay_player/src`, `client-ui/panels/src/replay_player`,
the 0.26g executable and `client-patches`, 2026-12-29. Nothing here was run.
The calls and the state were read again, against the executable's senders,
when they were written (`src/native/replay_player`, package 1).
Addresses are of the stock executable, times are milliseconds.

The movie, as mounted: stage 550 x 400, no scale mode, top left, one frame
on the root, frame rate 120. The game advances it at its 25 Hz interface
tick and only while it is shown (patch 257), so a hidden movie takes calls
but gets no frame. It has no translated text: `free view`, `1st` and `3rd`
are in the code.

## Calls in

Eight calls: six from the stock executable, two from patch 140. All return
nothing.

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.set_data` | one object, `match_time: Number`, always 1000000 | stock, 0x23422C in `game_world_ui::initialize_resources` (0x233F40), once when the movies are loaded | Seek bar from 0 to `match_time`, position 0; speed limits 0.01 to 10, speed 1. The first time it also calls out `update_play_speed(1)` |
| `root.set_camera_smooth` | `Boolean`, always true | stock, 0x23429D, right after `set_data` | The camera button's state |
| `root.set_players_list` | `Array` of `{id: int, team: int, name: String}`: the roster place, 1 for the team that is the game world's own (+344h) and 2 for any other (0x235523), the name without the clan | stock, 0x2356DD in `initialize_match` (0x234880), once a match, every place of the match options | Replaces the player list |
| `root.set_match_time` | `uint` | stock, 0x219374 in the replay client's match start (0x218FC0), after `initialize_match`: the replay's end less its start | The seek bar's end |
| `root.set_position` | `uint`, the clock less the replay's start, unsigned (0x218C0A). A clock before the start wraps; the movie reads it on as an `int` and stays at 0 | stock, 0x23A691 (`set_replay_position` 0x23A660) from `replay_network_client::tick` (0x218BF0), every frame of the game, paused or hidden too | The playhead, unless the thumb is held |
| `root.set_play_state` | `Boolean`: **true is paused** | stock, 0x23A6F1 (0x23A6C0), the same tick, right after the position | The play button's glyph |
| `root.srp_key` | `String`, one of ten names below | patch 140 (`replay_keys.rs`), at the frame's end (`game_world.after_move`), at most one a frame | What a key asks |
| `root.srp_places` | 20 `Boolean`, one a roster place | patch 140, at the frame's end when they differ from the last told, and once for a new movie | Who is in the match now; follows a returning player again |

- `set_play_state`'s flag is the game's pause word 0x1F1DA3C, which
  `game::pause` (0x1ED5C0) sets to 1 and `resume` (0x1ED650) clears; the
  tick passes it at 0x1ECC05.
- The executable has three senders of `root.set_match_time`. The other two
  (0x235904, 0x236A9C) send text to the HUD.
- `root.setData` in the executable (23 senders) goes to other movies'
  holders, never to this one.
- `movie_view::set_viewport` (0x2AF400) also tries `root.set_viewport` with
  the window's width and height at every show. This movie has no such
  function. The screen refuses it, as the movie does; the size arrives by
  the view's resize.
- In the Rust host the two patch calls come typed (`ui_abi::Event::ReplayKey`,
  `ReplayPlaces`, `ReplayRequest` in `src/replay.rs`) and `src/screen.rs`
  turns them back into the two paths. Only a movie that has presented a
  frame takes them that way; before that the executable invokes the paths.

`srp_key` names and the keys behind them:

| Name | Key | Effect |
| --- | --- | --- |
| `back`, `forward` | Left, Right | seek 5000 back or on |
| `strafe_back`, `strafe_forward` | A, D | the same, but nothing in the free view |
| `tick_back`, `tick_forward` | comma, full stop | seek 50 back or on |
| `pause` | Space | as the play button |
| `followed` | F1, F3 | the game's view keys: not the free view any more |
| `free_view` | F2 | the free view |
| `another` | F5, F6 | the game's previous or next player: the row clicked is no longer the one watched. In the free view the game does nothing (0x242D50 and 0x242F00 return without a player), and the movie forgets the row all the same |

A seek key is clamped to the bar's ends and sends nothing when the position
does not change.

What the view gets besides calls: show and hide (`show_replay_ui` 0x23A9D0,
toggled with the cursor by the hide-interface key, 0x25CEDB; hidden at
first), the window's size, mouse moves with a wheel event each
(0x25D160), mouse buttons while the cursor is shown (0x25CF60). It never
gets a key.

In the old movie, never called by the game: `show_buttons`,
`set_active_label`, `set_markers_list`, `show_scene_options`,
`set_scene_settings`, `setData`, `setPosition`, `roundValue`, `updateTest`,
`updatePos`, and `no_players_list`, the label for a list that is not an
array.

## Calls out

All by `ExternalInterface.call` into `game_world_ui::scaleform_callback`
(0x233D30). The host parses them into `ui_abi::ReplayAction`
(`src/replay.rs`) and the arena delivers them at the frame's end
(`vostok/rust_ui.rs`, `replay_tick`: 32 a frame at most, a seek ends the
frame's delivery).

| Name | Arguments | When | In the game |
| --- | --- | --- | --- |
| `button_play_clicked` | `Boolean`, the new state: true is playing | play button, Space | 0x1ED590 toggles the pause; the argument is not read |
| `update_position` | `uint` | any seek: thumb released, track pressed (twice, below), start, end, frame buttons, seek keys | 0x1EE2E0 seeks at once |
| `update_play_speed` | `Number`, 0.01 to 10 | the stepper's value changed; `set_data` the first time | the playback rate at 0xA70298, as `f32` |
| `camera_smooth_changed` | `Boolean`, the new state | camera button | the flag at 0xA711BB |
| `select_free_view` | none | free view button | the replay client's slot +84h |
| `select_player` | `uint` place, `uint` view: 0 first person, 1 third | a row or its `1st` and `3rd` clicked: one call for every place of the row; a followed place that comes in (`srp_places`): one call for that place | 0x26DF70 or 0x26E0D0; nothing for a place not in the match |
| `sound_play` | `int`: 0 click, 1 hover | see Controls | `play_ui_sound` 0x1EDBF0 |

Dead: `scene_setting_checked(uint, Boolean)` and
`scene_setting_updated(uint, Number)` come from the scene options the game
never fills, and the game has no branch for either. `__handleEvent` has no
caller in this movie.

While the Rust host drives the replay, an action raised inside a stock call
is dropped (`Driver::mirror`, `src/callbacks.rs`). Only input, `srp_key` and
`srp_places` reach the game. The comparison harness records every call, so
`set_data`'s `update_play_speed(1)` shows there.

That one is needed. The rate at 0xA70298 is the game's own, starts at 1 and
is written nowhere else but here (0x233E60) and by the console, so it
outlives a replay. `set_data` comes at the load, before the host sends
anything: by the code, a replay opened after one left at 4 plays at 4 under
a panel that says 1. `replay-finish` has to let it through.

## Parts

Line numbers: ActionScript in `flash/replay_player/src`, Rust in
`client-ui/panels/src`. `fla` is `replay_player/replay_player_fla.rs`, `ctl`
is `replay_player/controls_controls.rs`, `sym` is `replay_player/symbols.rs`,
`btn` is `replay_player/buttons.rs`.

State of the whole movie: `replay_player_fla/MainTimeline.as` 40-804, `fla`
1287-2798. About 230 of its 765 lines are dead: the markers, the scene
options, test data (`temp_data`, `temp_players`, `temp_options`, behind
`Extensions.isGFxPlayer`, which is false here), `updateTest`, `updatePos`.

### Bottom panel

A dark box of 350 x 55 at the bottom centre, 10 from the edge. Symbol
`replay_player_fla.bottom_staff_1` (placed as `bottomPanel`), frame 1.
`bottom_staff_1.as` (659 lines, `fla` 3-1285) only writes each control's
authored defaults. Its frame 2, everything hidden and the panel at 25 below
the edge, is reached only by `show_buttons`: dead.

| Part | Shows and does | Symbol (instance) | ActionScript | Rust |
| --- | --- | --- | --- | --- |
| Seek bar | A hairline track and a thumb at position / length. Dragging the thumb seeks when it is let go; pressing the track seeks at once | `SliderSrvF` (`slider`), `sliderTrackRp` (`track`), `sliderThumbReplay` (`thumb`) | `Slider.as` 362, `SliderTrack.as` 23, MainTimeline 302-385, 395-411, 429-440, 463-491 | `ctl` 3051-3744, `common/controls.rs` 1709-1745, `sym` 43-174 |
| Play and pause | Webdings `;` (pause) while playing, `4` (play) while paused | `SvButton4` (`btn_play`) | `SvButton4.as`, `UnfocusedCheckBox.as` 70, `ButtonClick.as` 165, `Button.as` 854 | `sym` 232-320, `common/controls.rs` 2114-2206, `btn` 3-239, `ctl` 3-1435 |
| To the start, to the end | Grey and off at that end | `SvButton5` (`btn_start`, `btn_end` mirrored) | MainTimeline 302-305 | `sym` 321-409 |
| One back, one on | Move by 1, not by a game tick of 50. Grey at the ends | `SvButton7` (`btn_previous_frame`, `btn_next_frame` mirrored) | MainTimeline 220-223 | `sym` 511-599 |
| Previous and next marker | Always grey: the game sends no markers | `SvButton9` (`btn_previous_label`, `btn_next_label` mirrored) | MainTimeline 215-218, 413-418 | `sym` 600-688 |
| Speed | A box with the number and two arrows | `OptionStepperSrvBig` (`speedStepper`), `OptionStepper_Arrow` (`prevBtn`, `nextBtn` mirrored) | `NumericStepper.as` 364, `NumericStepperSrv.as` 148, `ButtonOver.as` 191, MainTimeline 201-207, 333-346 | `ctl` 2449-3050, `common/controls.rs` 1187-1513, `common/symbols.rs` 576-689, `btn` 240-528 |
| Camera smoothing | The camera glyph, at 0.4 of its alpha when off | `SvButtonCamera` (`btn_camera`) | MainTimeline 120-129 | `sym` 689-777 |

Fed by `set_data`, `set_match_time`, `set_position`, `set_play_state`,
`set_camera_smooth`, `srp_key`. Asks `update_position`,
`button_play_clicked`, `update_play_speed`, `camera_smooth_changed`,
`sound_play`.

Dead in it: `trackValue` (`sliderTrackSelRp`, the played part) is placed with
alpha 0 and never seen. The two marker buttons keep their picture and need
no behaviour.

### Player list

At the right edge, centred by height and 25 up: a black box at alpha 0.3
(`ButtonBarContext`, `playersBar`), one row of 25 a player, the box
25 x rows + 2 high and hidden without rows. A row is `SvButtonPlayerRenderer`:
the name (white for team 1, 0xCF4242 for team 2), a light bar when selected,
and two small `SvButton1` (`btnFirstView`, `btnThirdView`) with `1st` and
`3rd`.

ActionScript: MainTimeline 139-177, 278-300, 526-558; `ButtonBar.as` 621,
`ButtonGroup.as` 184, `PlayerViewButton.as` 36, `SvButtonPlayerRenderer.as`
142. Rust: `fla` 1405-1497, 1721-1750, 2134-2212; `ctl` 1436-2448; `btn`
529-572; `sym` 778-987; `common/symbols.rs` 146-155.

- One row a player of a team, by `team/name`, with every place they had. The
  first place's row stands for all.
- Rows are sorted by team with the original's own order for ties
  (0x72B4A0; `order` in `client-ui/src/ui/arrays.rs`): past nine rows it is
  not the order received. It decides who a click selects.
- A row clicked: selected, followed in first person. `1st` or `3rd` clicked:
  the same row selected, followed in that view, once, though both the button
  and the row see the click (the movie's `_ignoreEvent`).
- Selection is what was clicked last here. The keys F1 to F6 do not move it;
  only the free view button clears it.
- Fed by `set_players_list`, `srp_places`, `srp_key` (`followed`,
  `free_view`, `another`). Asks `select_player`, `sound_play`.

Who is followed, as one state (the movie keeps a flag and a nullable
record): in the free view or not, and in either case perhaps a row's places
and the view last asked for. A row click leaves the free view and sets the
row. The free view button enters it and drops the row. F2 enters it and
keeps the row; F1 and F3 leave it. F5 and F6 drop the row. A place of the
row that was out and is now in is asked for again, only outside the free
view.

### Free view button

`SvButton1` (`freeViewButton`), 140 x 25, at the right edge under the list.
MainTimeline 131-137. Asks `select_free_view`, `sound_play`.

Its height has two rules in the movie. After a resize it is 4 under the list
box. After `set_players_list` it is the list's top + 25 x rows - 30, which
lies over the last row. If the list comes before the layout's first frame,
the list is still at its authored place when that is computed.

### Layout

No class of ours: `Layout.as` 569, `LayoutData.as` 55 (`common/controls_layout.rs`
3-1145), MainTimeline 184-199 and 719-745. In units of the scale:

- scale = width / 1920 when width / height is below 1.85, else height / 1080,
  and never below 1. The root is drawn at it.
- panel: x = (W - panel width) / 2, y = H - panel height - 10.
- list: x = W - list width - 10, y = (H - list height) / 2 - 25; its width is
  the box's authored 161 x 0.87.
- free view: x = W - its width - 10.

### Dead panels

- Marker list: `labelsBar`, `SvButton6` (`sym` 410-510), MainTimeline
  362-393, 420-427, 502-524 and `markerStarts`. Always hidden: the game sends
  no markers.
- Scene options: `optionsContainer`, `SrvOptionSlider`, `OptionSlider.as` 156
  (`replay_player/menu.rs`, 325 lines), `SliderSrv`, `SrvSliderLine`,
  `SrvSliderThumb`, `CheckBoxSkinned`, `CheckBoxMultiline.as`. Always empty.
- `mc37` to `mc40`: bitmaps no code or art places.
- Of the CLIK classes: tooltips (no control sets a renderer), drag manager,
  pop-ups, auto size, keyboard handling (no key reaches the movie).

## Controls

| Control | Uses | Behaviour relied on |
| --- | --- | --- |
| Button | 8 in the panel, 1 free view, 2 stepper arrows, 1 thumb, 1 track, 2 in each row | below |
| Seek slider | 1 | below |
| Stepper | 1 | below |
| Selectable row list | 1 vertical, up to 20 rows | single selection, a click never deselects, two inner buttons, selection cleared from outside, no scrolling, no wheel |
| Text | row name, `1st`, `3rd`, `free view`, speed | plain, Calibri Bold from the art with its authored drop shadow; colour set by code for the row name only; clipped to its field |
| Layout | 3 parts | bottom centre, right middle, right under another part; one scale of the root |

None needed: check box (all toggles are glyph buttons), tab bar, drop-down,
scroll bar, text input, context menu, window, drag and drop, tween, html
text, timeline animation.

**Button.** States up, over, down, disabled, and the same four selected. In
every symbol the picture changes only on the labelled frames, so a state is
one frame and `stop_at` shows it. What differs by state:

| Symbol | Frames of the labels (from 1) | Pictures |
| --- | --- | --- |
| `SvButton1` | 1, 5, 9, 13 | up, over, down; `disabled` never used |
| `SvButton4` | 1 to 71 by 10 | the glyph by `selected` only |
| `SvButton5`, `SvButton7`, `SvButton9` | 1 to 71 by 10 | white, grey when disabled; no hover picture |
| `SvButtonCamera` | 1 to 71 by 10 | alpha 0.4 up, 0.5 disabled, 1 selected |
| `SvButtonPlayerRenderer` | 1 to 71 by 10 | the light bar when selected |
| `OptionStepper_Arrow` | 1, 11, 21, 31 | over differs; down and disabled look as up |
| `sliderThumbReplay` | 1, 11, 21, 31 | brighter over, darker down |
| `sliderTrackRp`, `OptionStepperSrvBig` | | all alike |

- A click is press and release on the same button with the left button. The
  callback comes before the click sound.
- Sounds, when enabled: the 8 panel buttons play hover twice and click twice
  (`UnfocusedCheckBox` repeats what `ButtonClick` did). `SvButton1`, the thumb
  and the arrows play each once. Rows and the track are silent. A button the
  click just disabled (to the start, to the end, a frame button that got
  there) plays no click. An arrow does not ask: it clicks at a limit too, and
  when it is let go after repeating.
- Start, end and the frame buttons are toggles in the movie. Their selected
  pictures are the same, so the toggle is not visible.
- The stepper's arrows repeat while held: after 500, then every 200. A
  release after a repeat is no further click. By the code an arrow that greys
  while held (`mouseEnabled` goes with `enabled`) never hears its release, so
  its timer goes on and pushes the speed back to the limit each time the other
  arrow leaves it. A new arrow stops repeating when it greys.
- Focus shows in two places. The thumb stays bright after the track was
  pressed, until another control takes the focus or the pointer passes over
  the thumb. An `SvButton1` pressed while it has no focus takes it in the
  press and, in the converted panels' event order, shows over, not down.

**Seek slider.** Value from 0 to the length, not snapped.

- The thumb's centre is at value / length of the bar's width; pressing off
  the centre keeps the offset while dragging.
- Held thumb: the game's positions are ignored, the thumb follows the
  pointer outside the bar too, nothing is sent. Release sends one
  `update_position`, even without a move. Any other seek during the hold (a
  key) ends the ignoring early, but not the drag: the pointer and the game
  then both move the thumb, and the release seeks to where it happens to be.
- Track pressed: the thumb jumps there and `update_position` is sent twice
  with the same value.
- Neither press checks the mouse button: a right or middle press drags and
  seeks as the left does.
- The position sent is cut to a whole number. The bar keeps the fraction
  until the next position.
- After each change: start and one-back are on when the position is not 0,
  end and one-on when it is not the length. The original writes `enabled`
  only on a change, so hover survives playback. A drag is no such change:
  the four keep their look until the thumb is let go.

**Stepper.** Up and down add or take the step, round to a multiple of it and
clamp to 0.01 to 10. The step is 0.01 at 0.1 and below, else 0.1.

- Up from 0.1: 0.11, 0.2, 0.3. Down from 0.11: 0.01, not 0.1.
- The text is the raw double: 35 of the 100 values from 0.1 to 10 print as
  0.30000000000000004 does, clipped by the field. `roundValue`, written for
  this, is never called.
- The arrow at a limit is disabled.

What the scene and the screen lack today for this movie: pointer input,
actions out, the view's size and a resize event, the root's scale taken
after a screen changes it, unequal scale of a node, a text field's own size
inside a scaled button.

## Typed state that exists

`client-ui/model` owns nothing of this movie.

Typed at its edges, to keep: `ReplayAction`, `Position`, `PlaybackRate`,
`ReplayPlace`, `Perspective`, `ButtonSound`, `REPLAY_SEATS`
(`client-ui/abi/src/lib.rs` 236-309), `ReplayRequest` and the parser of the
calls out (`client-ui/src/replay.rs`). `ReplayRequest::Key` still carries a
string. The arena's `ReplayKey` enum (`replay_keys.rs`) is the closed set the
screen needs too.

## Tests that exist

No fixture files; the rows are made in the tests.

| Test | Covers |
| --- | --- |
| `tests/movies.rs`, `mounted_movies`: the replay lines at 2649 and 2918 | the first state (not selected, marker buttons off), length, play state |
| `replay_roster` (3259) | 17 places in 16 rows, the tie order, the two views of the second row, leave and return, the free view |
| `replay_transport` (3376) | play, one on, one back, camera, by clicks |
| `replay_markers` (3329) | the marker list only: dead |
| `interactive_replay` (837) | the driven view: keys and places taken, a mirrored call silent, `Toggle` and `Seek` in order |
| `src/replay.rs`, `only_replay_controls_can_reach_the_frame_end` | the parser of the calls out |
| `src/ui/arrays.rs`, `original_order_for_tied_rows_on_both_sides_of_the_cutoff` | the tie order, from the original's code |
| `src/render/text.rs` | glyphs of this movie on whole pixels |
| `examples/d3d11.rs` 1529, `examples/profile.rs` 37 | the Windows DLL's pause round trip; draw timing |
| `scripts/replay-controls` (check `replay-controls-ui`) | the SWF itself in Ruffle: buttons at the ends, a held thumb, hover during playback |

Not covered by any: the stepper, a dragged thumb and a pressed track with
real input, A and D in the free view, sounds, a scale above 1, any picture.
`replay_roster` and `replay_transport` are usable as the start of a script
for `tests/support/compare.rs`.

## Work packages

Shared work these need, not counted here: pointer input for a screen (move,
press, release anywhere, topmost hit), actions returned by a screen, the
view's size and resize, and the button, slider, stepper and row controls.

Regions for `against_panels` at 1280 x 720 (scale 1): the panel
`[455, 645, 370, 75]`, the list with the free view button `[1120, 0, 160, 720]`.
Run 1920 x 1080, 2560 x 1440 (scale 1.33) and 3840 x 2160 (scale 2) too.

1. **replay-state** — the messages and the state, no picture. Written:
   `src/native/replay_player` (`message`, `state`, and the parts of the state
   `seek`, `speed`, `roster`), with unit tests against the old movie's own
   arithmetic and the answers of `tests/movies.rs`. No screen uses it yet.
   - `state::Replay::apply(Event)` is the one function: a call of the game
     (`Event::Game`) or what the viewer did to a control (`Event::Input`) in,
     `ui_abi::ReplayAction`s in order out. `action::call` gives an action the
     old movie's name and arguments, for the string path and the comparison.
   - `ui::order` is the original's sort, for any rows.
   - Not a step of a script: `set_data` twice. The game sends it once a
     movie; the state tells the speed each time, the movie only a change.
2. **replay-panel** — the bottom panel.
   - Covers: the seek bar, eight buttons, the stepper, their enabled states,
     sounds, the panel's place, the scale.
   - Reads `bottom_staff_1.as` (defaults only), `Button`, `ButtonClick`,
     `ButtonOver`, `UnfocusedCheckBox`, `Slider`, `SliderTrack`,
     `NumericStepper`, `NumericStepperSrv` and the symbols, 3,200 lines.
     Writes about 650 lines.
   - Depends on: replay-state; shared input, actions, size, button, slider,
     stepper.
   - Maps its controls to `Input::{Hovered, Clicked, Arrow, Track, Thumb}` and
     draws from `bar().along()`, `playback()`, `speed()` (its `Display` is the
     box's text), `smooth()`, `enabled(button)` and `arrow_enabled(arrow)`.
   - Compare: the panel's region. Hover, press, leave while pressed, release
     outside; drag the thumb past both ends with positions arriving; press
     the track; hold an arrow for 1.5 s; every speed from 0.01 to 10; resize.
     The roster must be accepted and undrawn until package 3, or left out.
   - `against_panels` compares the calls of each step whole. The panels' doubled
     sounds and the track's doubled seek (see the decisions below) are equal
     neighbours: it has to take such a pair on the panels' side as one.
   - Can go wrong: the slider's width is measured from its art with the
     thumb in it and then rescaled by CLIK's constraints. Take the panels'
     final numbers (`stage.get("root.bottomPanel.slider.thumb.x")` and the
     like) instead of deriving them. Mirrored buttons have their origin at
     the right. The bright thumb after a press on the track.
3. **replay-roster** — the player list and the free view button.
   - Covers: rows, selection, the two view buttons, the free view button,
     placing under resize.
   - Reads `ButtonBar`, `ButtonGroup`, `PlayerViewButton`,
     `SvButtonPlayerRenderer`, `SvButton1`, `Constraints`, `Layout`, 2,000
     lines. Writes about 450 lines.
   - Depends on: replay-state; shared input, actions, size, button, rows. Can
     run beside package 2.
   - One row a `rows()`, lit by `is_lit(row)`. A row gives its own `seats` back:
     `Input::Row(seats, RowPart)`, once a click, though the row's button and the
     row both see it. The free view button is `Clicked(Button::FreeView)`.
   - Compare: the list's region with 0, 1, 9, 10, 16 and 20 rows, long and
     Cyrillic names, both teams, a second list over a selected row, clicks on
     a row and on both its buttons, then the free view button; the list sent
     before the first frame and after it; a resize after each.
   - Can go wrong: by the code a row is 120 wide in a symbol of 140 and is not
     rescaled, while its name's field is: the name is drawn 1.17 times as wide
     in a field of 80. Whether the game shows it so was not looked at. The
     free view button's two heights.
4. **replay-finish** — the switch.
   - Covers: `Program::Screen` for the movie; typed keys and actions through
     `src/replay.rs`, `src/screen.rs`, `src/callbacks.rs` without the string
     paths; the test points (`Control::PlayPause`, `NextFrame`,
     `PreviousFrame`, `SmoothCamera`, `FirstPerson`, `ThirdPerson`,
     `FreeView`) answered by the screen for the layout trace; the script kept
     with its digest; the tests above moved to it, `replay_markers` deleted.
   - Deletes `panels/src/replay_player` (8,426 lines), its table of 84 panels
     and the lookup in `panels/src/shared/symbols.rs` 405-478. Of the 59
     shared panels it lists, `clik_player_icons` and
     `ui_component_player_icons` have no other user; nine more
     (`UnfocusedCheckBox`, `SliderTrack`, `SvButton1`, `OptionStepper_Arrow`,
     `CheckBoxSkinned`, `SrvOptionSlider` with its slider's three symbols)
     only `main_menu`.
   - Writes about 300 lines. Depends on 2 and 3.
   - Compare: the whole frame, every message, both parts at once.
   - Can go wrong: the host drops actions raised by a stock call
     (`Driver::mirror`), and 64 undelivered actions stop the view.

## Decisions

Changed on purpose, each with its row in the
[engine plan](../../PLAN-RUST-ENGINE.md)'s Differences: the doubled sounds,
the doubled seek of the track, the drag a key interrupts, 0.11, the long
speed text, the lit row after F5 and F6.

Kept:

| What | Why |
| --- | --- |
| The frame buttons move 1 and not a tick | So since the game's release, and `replay_transport` pins it. The tick is on the comma and the full stop |
| A button its own click greyed plays no click | It is grey, and grey ones are silent |
| An arrow clicks when let go after repeating | The one sound of a held arrow |
| Start, end and the frame buttons keep their look during a drag | Nothing was asked of the game yet |
| A followed player who returns is shown in the view last clicked, whatever F1 or F3 said since | `srp_key` does not say which of the two it was |
| F2 keeps the row lit, the free view button does not | F1 and F3 return to it |
| The order of rows past nine | It is the list players know |

Left to their packages: seeks with the right and the middle button (the
slider's, for every movie at once), the free view button over the last row.

Not established: where the free view button lies when a player first opens
the controls (it depends on whether the game resizes the view between the
list and the first show), and how the original draws the row names.
