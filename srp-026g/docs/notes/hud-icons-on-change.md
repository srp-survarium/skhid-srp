# The players' icons: a frame's moves set on the markers (patch 321)

The owner, 2026-12-09: a full 8v8 match drops the frame rate a lot where an empty one is smooth;
urgent. One piece of what grows with the players: the icons over players' heads (and over grenades,
traps, batteries) cost the logic thread an ActionScript call every frame.

## What the game does

`game_world_ui::update_player_icons` (0x23AA10, every frame from `update_ui`, on the logic thread)
keeps a table in the hud, a row an icon id (0..66h: a player's place below 25h, the match's objects
from 25h), `game_world_ui` +374h, 18h bytes a row:

| +  | field | written by | dirty bit | sent as |
| -- | ----- | ---------- | --------- | ------- |
| 0, 4, 8 | x, y, scale | set_icon_position 0x23C050 when one differs | 1 | `x`, `y`, `z` (Numbers) |
| 0Ch | rgb | 0x23C0C0 | 4 | `rgb` |
| 10h | alpha by the distance | 0x1F2D69, 0x23AC8C | 8 | `a` |
| 11h | in use (the movie has the icon) | create_hud_icon 0x23BD75 | | |
| 12h | on the screen | point_to_screen's answer | 10h | `visible` |
| 13h | name shown | 0x1F2F1A | 20h | `name_visible` |
| 14h | carry mark | 0x1F2D98 | 40h | `modifier_visible` |
| 15h | dirty byte | | | |

Players' rows are written by `player::update_icon` (0x1F2AD0, a teammate's, or everyone's in a
replay), the objects' by update_player_icons' own loop. Then its flush (0x23ACBE..0x23B1EA) builds an
Array with an Object a changed row (`id` and the changed fields, each a SetMember), zeroes the row's
dirty byte and, when a row was changed, invokes `root.set_player_icons_props(array)`, which loops in
ActionScript (`HUDIconLayer.set_player_icon_props`: the marker by id, may it show, its place, name,
colour, alpha).

So the game already sends only what changed. But a player on the screen moves on it every frame the
camera or he moves: his row's place changes every frame, and that is an Object, an Array and the
ActionScript loop every frame for every icon shown. In the replay measured below (16 players) the
logic thread spent 2.1 to 3.3 % of its time under update_player_icons, 1.9 to 2.8 points of it inside
that Invoke (ActionScript's VM: `ExecuteCode`, slot lookups), the exe's building of the array the rest.

## What changes a frame (measured)

Counted in the game (a diagnostic build, not in the patch: at the flush, before the patch, every
row with a change), headless replay of live match 3ab3ee24 (2026-12-06, 16 players at 400 s), the
camera on place 0 in first person as a player's own, the whole replay to 440 s:

| | 400..440 s (16 players) | whole replay |
| --- | --- | --- |
| frames | 8000 | 71000 |
| frames with a changed row | 6510 (81 %) | 54574 (77 %) |
| changed rows a frame (a frame with one) | 3.8 (4.7) | 3.1 (4.0) |
| rows whose only change is the place | 30069 of 30330 (99.1 %) | 218376 of 220330 (99.1 %) |
| frames whose every changed row is a place one | 6304 of 6510 (96.8 %) | 53002 of 54574 (97.1 %) |
| other changes: visible, name, carry mark, colour, alpha | 243, 18, 2, 0, 0 | 1685, 236, 18, 49, 18 |

So nearly every frame has rows, and nearly every changed row changes only its place: the saving
is not in sending fewer rows but in what a place costs to send.

## The patch

Exe patch 321 (Rust `icons_on_change`, site `player_icons.flush` at 0x23ACBE) runs before the flush:

- A row whose only changes are its place and its alpha (dirty bits 1 and 8) is set on its marker,
  the movie's own display object `HUDIconLayer.markersById[id]` (the movie's GetVariable once a
  frame with such a row, then GetElement, GetMember `baseScale`, SetMember), with the members the
  movie's own code sets for those fields and in its order: `x`, `y`, `scaleY` and `scaleX` (z times
  the marker's baseScale), `alpha` (a / 255). The row's dirty byte is then zeroed, as the flush does
  after a send. No ActionScript runs: the setters are the display object's own.
- Every other change (visible, colour, name, carry mark) goes the game's way with the rest of its
  row, and the movie is invoked only on a frame with such a row; on a frame without, the flush is
  skipped (no Array is made).
- A movie without `markersById` (an older one) gets every row the game's way.

The movie (`flash/player_icons`, HUDIconLayer): `markersById`, the markers by id, filled where
`_markers` is (create_player_icon). **The exe and this movie ship together**: the exe alone works
as before; the movie alone changes nothing.

### Why the picture is the same

For a row of only a place and an alpha, `set_player_icon_props` sets those members when the icon
may show (`canShow`: not a live match's enemy, not an object while the objects are hidden), and
otherwise hides the marker. A marker is made hidden and is shown only by a row that may show it,
and whether it may show does not change while it is shown (a place keeps its team for the match;
the enemy list and a replay's enemies are told before any marker; hiding the objects hides them at
once): such a marker is hidden already, and the place the exe sets on it is never drawn. A
replay's enemy is given its red again by the movie at every row; it is the same red each time.

`check hud-icons-on-change` (Ruffle, `scripts/hud-icons-on-change`) feeds two markers of each kind
the same rows, one through set_player_icons_props and one as the exe sets markersById, and compares
what each shows after every step (place, scale, alpha, visibility, matrix, every part's colour, the
name): a teammate, two objects, an enemy shown in a replay, a live match's enemy, a marker off the
screen and back. 96 checks.

In the game, held frames (a diagnostic build, not in the patch: from 1.5 s before each of 20 match
times, 60 to 440 s, the replay sought back to that time every frame for 70 frames, so every frame
shows the world of that time; then the picture saved and, in the same frame, the game's table of the
shown icons and the movie's shown markers read: x, y, scaleX, scaleY, alpha, visible, each as a CRC).
Same replay, the replay's own fixed camera, before against after:

- 11 held times compared (60 to 260 s; the before run was stopped by the owner's game starting after
  its 11th): the game's table of shown icons the same at all 11, and the movie's shown markers' state
  the same at all 11 (2 to 6 players shown, 3 to 7 markers with the research layer).
- The pictures are not byte-equal, in any pair (412 000 to 439 000 of 480 000 pixels differ): the
  scene itself is not reproducible between runs here, grass and trees move with the wall clock (the
  largest differences are in the foliage). With the camera on a player (first person), the camera
  depends on the frame times too, and the game's own table differed already between the runs, so
  those runs (20 held times each) show only that the icons are where the scene puts them.

## Measured in the game

The same replay, the camera on place 0, the window 400..445 s (16 players), sampled in the game
(the d3d11 proxy's sampler, 5 ms, stacks), a busy machine (other lanes' games and builds: the frame
rate swung from 33 to 175 between runs); each exe run three times, interleaved. Shares are of the
logic thread's busy samples (waits left out), by the return addresses on the stack; ms a frame is
the share of the thread's CPU a frame (GetThreadTimes).

| run | fps | logic CPU ms/f | update_player_icons | of it the props Invoke | in ms/f | every Movie::Invoke |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| before 1 | 92 | 5.07 | 2.45 % | 2.13 % | 0.124 | 11.3 % |
| before 2 | 33 | 9.29 | 2.08 % | 1.93 % | 0.193 | 13.9 % |
| before 3 | 124 | 4.48 | 3.31 % | 2.82 % | 0.148 | 10.7 % |
| after 1 | 72 | 6.95 | 1.08 % | 0.07 % | 0.075 | 11.0 % |
| after 2 | 136 | 10.39 | 1.25 % | 0.04 % | 0.130 | 7.9 % |
| after 3 | 175 | 3.59 | 1.05 % | 0.01 % | 0.038 | 7.7 % |

- The ActionScript call is gone: its share 1.9 to 2.8 % before, 0.01 to 0.07 % after (the frames
  with a visible, name or carry change).
- update_player_icons as a whole: 2.1 to 3.3 % before, 1.05 to 1.25 % after, about half. What is
  left is the patch's own writes: Scaleform's SetMember on the markers (85 % of the samples left
  under it: each member's name looked up, `FindFixedSlot`, then the setter), four a row and a
  GetMember for baseScale.
- In ms: about 0.05 to 0.1 ms a frame of the logic thread (the quietest pair: 0.148 to 0.038).
  In these runs the render thread took more CPU a frame than the logic thread, so the frame rate
  does not show it; it is that much less on the logic thread, growing with the teammates on the screen.
- Not taken: `SetDisplayInfo` (the object interface's slot 24, one native call a marker, no name
  lookup) would cut most of what is left, but it computes the matrix by its own code
  (0x789E70: x87, its own scale and rotation path), not the setters', so the same picture would be
  a measurement, not a construction.

Nothing a match computes: the patch reads the hud's table after the simulation and writes only the
movie's display objects and the table's dirty bytes, which nothing but the flush reads. The worlds
of a `-dump_hashes` replay (the whole replay to 445 s, the counting runs above): 7417 ticks on the
50 ms grid from the same key frames, 0 differ. (Off the grid, the states of a frame's part step,
which depend on the frame's time: 8320 of 8559 the same.)

## Not done

- Not played; not run on Windows (Wine and DXVK only, headless replays).
