# Aim and scope sensitivity, mouse acceleration and typed values (patch 112)

The owner, 2026-12-19: "let's also add sensitivity in scope option, it is just a multiplier over
normal sensitivity (either >1 or <1)", "also maybe sensitivity sliders should also allow numbers to
be written", then "also there is this option in games for sensitivity acceleration, right?", "would be
cool to have it here too", "though it should be nicely done". The rest below are the coordinator's and
the worker's picks, marked **(mine)**, for him to correct. Code: patch 112 (`mouse_pitch.rs`,
`vostok/mouse.rs`; [mouse-pitch.md](mouse-pitch.md)) and the main menu movie
(`flash/main_menu/src`: `survarium/menu/OptionSlider.as`, `SrpMouseSlider.as`, `SrpAccel.as`,
`SrpMouseVertical.as`, `survarium/menu/Settings.as`).

## What the stock game does while aiming

- `on_mouse_move` (0x240200) multiplies both axes' steps by the camera handler's +94h, which
  `update_camera` (0x1F34EB..0x1F351B) sets every frame to 1 + (f - 1) x the held gun's aim progress
  (+5FCh), f the optic's `fov_factor` (+1808h, +114h) or the gun's own 1 / `aim_zoom_factor` (+5B4h).
  So the stock game already turns slower aimed, by the zoom: through a x4 scope (f 0.25) a count turns
  a quarter of the angle it turns at the hip, with iron sights by their own zoom. Patch 161 sets +94h
  between two sights during a switch.
- The options below multiply whatever the game does today: nothing of the stock scale is taken away.

## Aim and scope sensitivity

- **The owner, 2026-12-19,** on whether a x2 red dot is a scope: "let's do this for now", taking the
  Call of Duty way: "Two multipliers: low zoom and high zoom. Call of Duty splits aiming into low zoom
  (iron sights, red dots, small magnifications) and high zoom (real scopes). A x2 sight falls on the
  low-zoom side there."
- **Settings:** `srp_mouse_aim` "Aim sensitivity" (low zoom) and `srp_mouse_scope` "Scope sensitivity"
  (high zoom), each a multiplier of the normal sensitivity: x0.10 to x4.00, default x1.00 (nothing
  changes for anyone at the update) **(mine: range)**. Shown with two decimals (x0.50, x1.75), not as a
  percent; the slider steps by 0.05, a typed value by 0.01 **(mine)**.
- **Where:** Settings, Controls, the left column: "Aim sensitivity", then "Scope sensitivity", under
  "Vertical sensitivity".
- **Which slider applies:** one test, of the sight in use. The local player, alive, holds a client
  weapon; its main sight is high zoom when its optic (+1808h) has `hide_weapon_on_aim` (+11Ch), the optic
  whose aimed view replaces the gun's (the built-in PSO-1, Giperon and Leupold; the sold optical sights:
  aperture, TA01, Leupold 3-7, ...). That byte is the game's own test of a scope
  (`add_aimed_rifle_scope_to_scene` 0x244BCF hides the gun by it); a zoom threshold would be a number of
  ours. Every other sight is low zoom: iron sights, every red dot (also the x2 ones: the gun stays drawn
  under them) and patch 206's second sight (only red dots ship as one). Hip fire takes neither.
- **Effect:** the yaw's and the pitch's steps x m, on top of the stock zoom scale, the main and the
  vertical sensitivity and the acceleration (both axes alike). With p the gun's aim progress (+5FCh, the
  value the stock zoom eases by, held to 0..1) and w the main sight's share of a switch (patch 206's state
  at the user's last tick: 1 settled on the main sight, 0 on the second, 1 - s and s while switching):
  m = 1 + p x (w x (g_main - 1) + (1 - w) x (aim - 1)), g_main the main sight's slider (aim or scope).
  One formula for every case: the hip (p 0: x1), iron sights or a red dot (x aim), a scope (x scope), a
  switch either way (the two blended: a scope's gain fades to the red dot's). Both at x1.00: exactly 1.
- **Edge cases:**
  - switching sights mid-aim: w follows the tick's s, so the blend moves in 50 ms steps of a tenth over
    the switch's 500 ms (accepted);
  - leaving the aim: m follows the progress back to x1;
  - a weapon switch while aimed: m follows the held item, as the stock zoom does (both read the same
    weapon and progress);
  - a grenade, a medkit, nothing held, a dead player, a spectator: x1.
## Typed values

- **The owner, 2026-12-19,** in the game: "it is not obvious which can and cannot be written down". So
  every slider of the Controls tab and its Bindings window (Mouse sensitivity, Vertical, Aim and Scope
  sensitivity, Mouse acceleration, Acceleration limit, Key hold time) shows its value in a field that can
  be typed into, and no slider of another tab does (the piece is opt-in a slider: kept to Controls): one piece, the stock `OptionSlider`'s own `editable` mode (which the stock movie has, unused
  and live on every keystroke), made to these rules:
  - Enter or leaving the field applies it; a value outside the slider's range is held to the range;
    a text that is no number (or empty) puts the shown value back; the value is rounded to 0.01 (Key
    hold time to its 0.05, the exe's positions);
  - the slider follows the field, the field follows the slider; an applied value is a change of the
    tab as a drag is (Apply saves it, Cancel puts the saved one back).
- **The main slider keeps the stock range and step:** the options' "sensitivity" item (0x262C97) is
  a float slider of step 0.05 (0x9CC878) over the console variable's range, 0.01 to 10 (its
  registration 0x851EF6); a drag snaps to 0.05 as before, a typed value keeps its hundredths (the
  stock item stores the double it is given, 0x261760, and the console variable keeps any value in its
  range). The vertical slider takes the main one's range and step as before.
- **It looks typeable:** a dark box behind the number, the field's own background and border over its
  rectangle: the main menu's text input look (`TextInputFriendName`, the promo code's field) at a lower
  contrast, so it reads as part of the row in both columns (fill 0x121416; frame 0x333537 at rest,
  0x494B4D on hover, 0x696B6D focused), the caret while focused, the whole number selected by a press
  so typing replaces it; the number where it was (its place and baseline). Greyed sliders (the locked
  vertical one, the start and the limit while acceleration is 0) look greyed (no frame) and take no
  focus.
- **Nothing is added to the slider's clip.** A script-added child of an `OptionSlider` (the box as a
  Sprite with the library's `backTx` in d69a914d1b, as two Shapes in 2b9dcc7440, whatever its index,
  in a Sprite with the pointer off, or drawn as fills only) makes the game's Scaleform send every press
  on the Controls tab to one slider: the topmost greyed one (the acceleration limit's, whose
  `mouseChildren` is off), else the acceleration's track. No slider dragged, no field took typing, Invert
  mouse did not toggle (the owner, 2026-12-19: "sliders no longer work", "cannot write text", "i cannot
  write numbers, nor I can scroll sliders"); the other tabs, and the Bindings button over the tab,
  worked. Found in a headless game (a press's target written on the screen); Ruffle does not do it, so
  the harness passed throughout.
- **A press gives the field the focus as CLIK's TextInput does** (in the game Scaleform's
  `FocusManager.setFocus`, elsewhere `stage.focus`): CLIK's FocusHandler refuses a text field the focus
  a press would give it.

## Default settings

- **The owner, 2026-12-19,** on whether the Controls tab's "Default settings" resets the new sliders:
  "I think it should wdyt?". It does: Aim and Scope sensitivity to x1.00, Mouse acceleration to 0 (off),
  Acceleration start to 0 and Acceleration limit to x2.00, with patch 258's Key hold time, in the button's one handler
  (`Settings.controlsDefault`); each shows its default as a move would (the field, the greyed limit),
  pending until Apply saves it as any changed value, Cancel puts the saved one back.
- What the button does in the stock game: the exe's callback (`button_default_controls`,
  `game_options::scaleform_callback` 0x1FF854) resets the key bindings alone (`key_binder::
  set_default_controls` 0x2078A0, `reset_bindings` 0x201CF0, `apply_key_bindings` 0x201F20): the stock
  Mouse sensitivity and Invert mouse stay as they are. So does Vertical sensitivity (it follows the main
  one's rule: left alone).

## Mouse acceleration

- **The curve** (mine: Quake Live's `cl_mouseAccel` with its offset, Raw Accel's "linear"): gain =
  min(1 + a x max(0, speed - start), limit): x1 up to the start, then the ramp, then the limit, kinks at
  both and no jump. The smoothed speed is what is compared with the start. The speed is the mouse's in counts per millisecond, of both axes together (the length
  of the step: a diagonal move is accelerated as a straight one); the gain scales both axes alike.
- **Settings:**
  - `srp_mouse_accel`, a: 0 (off, the default) to 0.20, in added sensitivity per count per
    millisecond (at 0.05 a move of 10 counts/ms turns x1.5; 800 dpi, 10 counts/ms is about 32 cm/s)
    **(mine: the top, a step of 0.01)**;
  - `srp_mouse_accel_limit`: the most the gain reaches, x1.00 to x4.00, default x2.00, step 0.05;
    greyed while a is 0.
  - `srp_mouse_accel_start`: the mouse's speed below which there is no acceleration, 0 (from rest,
    the default: as built before) to 20 counts/ms, slider step 0.5, typed to 0.1, shown "2.5"; greyed
    while a is 0 **(mine: the top, half the picture's 40, so the ramp after it stays in sight)**. The
    owner, 2026-12-19: "kind of interesting whether when accel starts should be configurable or not",
    then, to a third slider: "let's ad it". The number alone depends on the mouse's dpi: the picture
    carries it (the flat x1 part up to it, a tick on the speed axis at it).
- **Where:** Controls, the right column, under the lobby's keys: "Mouse acceleration" (its label in the
  column's headings' look, as the gameplay tab's Field of view), "Acceleration start", "Acceleration
  limit" and the picture of the curve (in a hairline frame as wide as a slider, 36 px tall with 5 px inside:
  the axes in the labels' grey, the curve in the sliders' thumbs' gold; the speed across, 0 to 40
  counts/ms; the gain up, x1 to x4; no axis labels; a tick at the start, the limit's value, "x2.00", over
  the flat part in the value's own text; redrawn as any of the three sliders moves, faded while the
  acceleration is 0; the owner: "also where is the graph again", "also make it look beautiful"). The tip
  ("Fast moves turn further.") is the heading's hover tip, as the Graphics rows' hints **(mine: the
  column had no room for both the tip and a curve tall enough to read)**.
- **The layout (the coordinator's pick, the owner has not decided):** the tab is 400 px tall; with Aim
  and Scope sensitivity the left column (a slider row 54 px) has no room for Key hold time, so it is the
  Bindings window's, a row under the kinds' chips over the lists, beside the keys and holds it is about
  (still reset by Default settings, saved by the tab's Apply). Measured in the harness: the left column
  ends at 354 px (Default settings), the right one at 386 px (the curve's frame), the tab at 400.
- **The time:** the performance counter at every poll of the mouse (`mouse.read`, 0x3B96DE: every poll
  that read it, DirectInput's and patch 271's raw input alike, so both behave the same), the poll's
  counts over the real time since the last poll. A poll with no movement counts too (its speed is 0),
  so a move after a pause is timed by one poll, not by the pause. on_mouse_move runs right after the
  poll that read its counts (input_world::tick 0x3B7BD0: the device's execute, then its dispatch).
- **Smooth and the same at any frame rate:** the speed is smoothed with a time constant of 10 ms
  (exponential, its update exact for the poll's constant speed: e^(-dt / 10 ms)), and a poll's counts
  take the gain of the smoothed speed's mean over that poll's own interval. The same swipe at 30 and at
  300 fps then turns the same angle (exactly, while the gain is under the limit). The smoothing is in
  milliseconds, not in polls: at 300 fps a 125 Hz mouse's reports land on every second or third poll,
  and their mean speed stays within 4 % of the true one. No steps: the curve is continuous, the limit a
  kink, not a jump.
- **Nothing lost or invented:** the gain scales the float step the counts are multiplied by (the
  stock sub-count turn stays the game's own accumulation into the input's turn); no count is rounded.
- **Edge cases:** the first poll of a run and a poll with no time since the last one add no
  acceleration (no speed); a long stall (a load) is its counts over its whole time; the menus' polls
  move the speed but nothing applies it there.
- **Order:** the gain is of the raw counts; the main, vertical, aim and scope multipliers come after it,
  so "Aim" and "Scope sensitivity" stay "x of normal" at any speed.

## Common

- **Who and where it applies:** the local mouse only, in the player's first-person look (handler mode
  0). Not the warmup camera before the start (mode 3, its orbit), the death camera (patch 46, the game
  world's own on_mouse_move), the lobby's character view (`lobby_camera`), menus or the cursor.
- **Lockstep:** all three scale the yaw's and the pitch's float steps at `mouse.pitch_step` (0x2402E9),
  before they become the input's turn (+338h): an input carries the turn, the match computes with the
  input, replays hold the inputs. No world byte and nothing a match computes changes: no row in
  `simulation_changes.tsv`.
- **Saved:** with the other srp settings in user.cfg (saved console variables, set at once by the
  Settings' Apply). A missing value is the default; a hand-edited value out of the option's range or
  not a number too (the console stores its least for one, 0: the aim's, the scope's and the limit's
  ranges start above it, the acceleration's and the start's 0 is their default).
- **Texts:** `st_srp_mouse_aim_option` "Aim sensitivity", `st_srp_mouse_scope_option` "Scope sensitivity", `st_srp_mouse_accel_option` "Mouse
  acceleration", `st_srp_mouse_accel_start_option` "Acceleration start", `st_srp_mouse_accel_limit_option` "Acceleration limit", `st_srp_mouse_accel_hint` (the
  tip), in every dictionary; the exe hands the movie their translations with its answers.
- **Release impact:** the exe (patch 112) and the main menu movie; the dictionaries. No server change.
- **Accepted limits:** the second sight's share steps with the tick (above); the input journal's
  playback (a developer tool) keeps its own steps, as for patch 112.
