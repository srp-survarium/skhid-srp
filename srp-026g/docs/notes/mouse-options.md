# Scope sensitivity, mouse acceleration and typed values (patch 112)

The owner, 2026-12-19: "let's also add sensitivity in scope option, it is just a multiplier over
normal sensitivity (either >1 or <1)", "also maybe sensitivity sliders should also allow numbers to
be written", then "also there is this option in games for sensitivity acceleration, right?", "would be
cool to have it here too", "though it should be nicely done". The rest below are the coordinator's and
the worker's picks, marked **(mine)**, for him to correct. Code: patch 112 (`mouse_pitch.rs`,
`vostok/mouse.rs`; [mouse-pitch.md](mouse-pitch.md)) and the main menu movie
(`flash/main_menu/src`: `survarium/menu/OptionSlider.as`, `SrpMouseSlider.as`, `SrpMouseVertical.as`,
`survarium/menu/Settings.as`).

## What the stock game does while aiming

- `on_mouse_move` (0x240200) multiplies both axes' steps by the camera handler's +94h, which
  `update_camera` (0x1F34EB..0x1F351B) sets every frame to 1 + (f - 1) x the held gun's aim progress
  (+5FCh), f the optic's `fov_factor` (+1808h, +114h) or the gun's own 1 / `aim_zoom_factor` (+5B4h).
  So the stock game already turns slower aimed, by the zoom: through a x4 scope (f 0.25) a count turns
  a quarter of the angle it turns at the hip, with iron sights by their own zoom. Patch 161 sets +94h
  between two sights during a switch.
- The options below multiply whatever the game does today: nothing of the stock scale is taken away.

## Scope sensitivity

- **Setting:** `srp_mouse_scope`, a multiplier of the normal sensitivity: x0.10 to x4.00, default
  x1.00 (nothing changes for anyone at the update) **(mine: range)**. Shown with two decimals (x0.50,
  x1.75), not as a percent; the slider steps by 0.05, a typed value by 0.01 **(mine)**.
- **Where:** Settings, Controls, a slider "Scope sensitivity" under "Vertical sensitivity".
- **When ("in a scope", mine from his word):** the local player, alive, holds a client weapon whose
  optic (+1808h) has `hide_weapon_on_aim` (+11Ch): the optic whose aimed view replaces the gun's (the
  built-in PSO-1, Giperon and Leupold, the sold optical sights: aperture, TA01, Leupold 3-7, ...). Iron
  sights, every collimator (also the x2 ones: the gun stays drawn under them) and patch 206's second
  sight (only collimators ship as one) are not a scope: normal sensitivity. That byte is the game's
  own test of a scope (`add_aimed_rifle_scope_to_scene` 0x244BCF hides the gun by it); a zoom
  threshold would be a number of ours.
- **Effect:** the yaw's and the pitch's steps x m, m = 1 + (scope - 1) x w, on top of the stock zoom
  scale, the main and the vertical sensitivity (both axes alike).
- **It eases in and out:** w = the gun's aim progress (+5FCh, the same value the stock zoom eases by)
  x the main sight's share of a sight switch (patch 206's state at the user's last tick: 1 settled on
  the main sight, 0 on the second, 1 - s and s while switching). No jump at the start or the end of
  the aim, nor through a switch.
- **Edge cases:**
  - switching to the second sight mid-aim: the scope's share goes to 0 over the switch's 500 ms, back
    to 1 on the way back; it follows the tick's s, so it moves in 50 ms steps of a tenth (accepted);
  - leaving the aim: w follows the progress back to 0;
  - a weapon switch while aimed: m follows the held item, as the stock zoom does (both read the same
    weapon and progress);
  - a gun without an optic, a grenade, a medkit, nothing held, a dead player, a spectator: m = 1.

## Typed values

- Every sensitivity slider of the Controls tab (Mouse sensitivity, Vertical sensitivity, Scope
  sensitivity, Mouse acceleration, Acceleration limit) shows its value in a field that can be typed
  into: one piece, the stock `OptionSlider`'s own `editable` mode (which the stock movie has, unused
  and live on every keystroke), made to these rules:
  - Enter or leaving the field applies it; a value outside the slider's range is held to the range;
    a text that is no number (or empty) puts the shown value back; the value is rounded to 0.01;
  - the slider follows the field, the field follows the slider; an applied value is a change of the
    tab as a drag is (Apply saves it, Cancel puts the saved one back).
- **The main slider keeps the stock range and step:** the options' "sensitivity" item (0x262C97) is
  a float slider of step 0.05 (0x9CC878) over the console variable's range, 0.01 to 10 (its
  registration 0x851EF6); a drag snaps to 0.05 as before, a typed value keeps its hundredths (the
  stock item stores the double it is given, 0x261760, and the console variable keeps any value in its
  range). The vertical slider takes the main one's range and step as before.
- Greyed sliders (the locked vertical one, the limit while acceleration is 0) take no typing.

## Mouse acceleration

- **The curve** (mine: Quake Live's `cl_mouseAccel`, Raw Accel's "linear"): gain = min(1 + a x
  speed, limit). The speed is the mouse's in counts per millisecond, of both axes together (the length
  of the step: a diagonal move is accelerated as a straight one); the gain scales both axes alike.
- **Settings:**
  - `srp_mouse_accel`, a: 0 (off, the default) to 0.20, in added sensitivity per count per
    millisecond (at 0.05 a move of 10 counts/ms turns x1.5; 800 dpi, 10 counts/ms is about 32 cm/s)
    **(mine: the top, a step of 0.01)**;
  - `srp_mouse_accel_limit`: the most the gain reaches, x1.00 to x4.00, default x2.00, step 0.05;
    greyed while a is 0.
  - The offset stays 0 and is no option (fewer knobs): the gain starts at x1 at rest.
- **Where:** Controls, the right column under the lobby's keys: "Mouse acceleration" (its label in the
  column's headings' look, as the gameplay tab's Field of view), "Acceleration limit", a picture of the
  curve (two axes and the line, no numbers: the speed across, 0 to 40 counts/ms; the gain up, x1 to x4;
  redrawn as the two sliders move, faded while the acceleration is 0) and a one-line tip ("Fast mouse
  moves turn further; slow ones stay as they are. 0 is off.") **(mine: the left column has no room for
  two more slider rows above the window's bottom)**.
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
- **Order:** the gain is of the raw counts; the main, vertical and scope multipliers come after it, so
  "Scope sensitivity" stays "x of normal" at any speed.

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
  not a number too (the console stores its least for one, 0: the scope's and the limit's ranges start
  above it, the acceleration's 0 is its default).
- **Texts:** `st_srp_mouse_scope_option` "Scope sensitivity", `st_srp_mouse_accel_option` "Mouse
  acceleration", `st_srp_mouse_accel_limit_option` "Acceleration limit", `st_srp_mouse_accel_hint` (the
  tip), in every dictionary; the exe hands the movie their translations with its answers.
- **Release impact:** the exe (patch 112) and the main menu movie; the dictionaries. No server change.
- **Accepted limits:** the second sight's share steps with the tick (above); the input journal's
  playback (a developer tool) keeps its own steps, as for patch 112.
