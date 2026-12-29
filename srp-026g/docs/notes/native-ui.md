# Native interface for 0.26g

The owner's decision of 2026-12-21: the game's interface becomes a UI
framework of our own in Rust, for every screen. ActionScript is dropped,
Scaleform with it. An earlier standalone
native HUD is the model. Players notice nothing: the same pictures, the
same behaviour, the same calls between game and interface.

The [movie host](rust-ui.md) that plays the eight movies with an AVM2 is
the bridge: it already starts the game without Scaleform, and a movie
stays on it until its native screen replaces it. It gets no more work
than a movie still on it needs.

## Rules

- No script of a movie runs in a native screen. A movie is the container
  of its pictures only: shapes, bitmaps, fonts, each sprite's display
  list at each frame, nine-slice guides, the boxes of its text fields.
  They are read from the bytes the game mounts, so a content patch
  reaches them as before.
- One framework for all screens, in `client-ui/src/ui`. A screen is
  typed state, one function from (state, event) to the new state and its
  actions for the game, and one function from state to what is drawn.
- What is drawn is a list of pieces: a symbol of the movie at a frame,
  with what is set on its named children (text, frame, visibility,
  colour, place), through a matrix to the screen. Sizes and anchors
  follow the movie's own rules (1920 x 1080, scaled by the width up to
  an aspect of 1.85 and by the height above).
- The game's side does not change. Its calls into a movie by path are
  parsed once into the screen's typed messages, and a call the screen
  does not take is refused as GFx refuses it. What a screen asks of the
  game is a typed action (`game::Action`).
- A movie is native or on the bridge by a table in code, never by a
  switch a player can find. `SKHID_RUST_UI` stays the owner's handle
  until the default changes for everyone.
- The pictures go through the bridge's renderer and compositor
  (`render`, `d3d11`): partial repaints, the HUD's scene effects and the
  comparison with Scaleform (`compare`) work for a native screen as they
  do for a played movie.
- A native screen replaces its movie when its pictures equal the played
  movie's for the same game calls (host tests, on the published movies),
  its checklist of interactions passes in the game, and `compare` shows
  it no further from Scaleform than the bridge was.
- A picture the framework cannot draw yet stops the draw with an error.
  Nothing is skipped quietly.

## Order

| Movie | Our ActionScript | State |
| --- | ---: | --- |
| cursor | 76 lines | native (below) |
| player_icons | 2,013 | bridge |
| debug_animations | 796 | bridge |
| hud | 24,205 | bridge |
| login_menu | 2,429 | bridge |
| replay_player | 3,393 | bridge |
| main_menu | 15,384 | bridge |
| lobby_menu | 103,048 | bridge |

The lobby goes panel by panel: top bar and status, chat, rooms, players,
inventory with shop and workshop, character, clan, missions, results.
When it is native too, the AVM2, the port's ActionScript and the lobby's
helper process are removed.

## The framework's parts

Built as screens need them.

- **Art** (`ui/art.rs`, built): a movie's characters and each sprite's
  display list per frame, the shapes and bitmaps given to the renderer
  once. Draws a character at a frame through a transform. Not read yet,
  and refused: masks, filters, blend modes, morph shapes, texts and
  buttons.
- **Text**: the movie's fonts by their glyph outlines, the markup the
  screens use (colour, face, size, bold, links, line breaks), wrapping,
  autosize, vertical centring, caret and selection.
- **Pieces and sets**: a symbol at a frame with values set on named
  children, cached per change.
- **Timelines**: a sprite's frames played by the game's clock at the
  movie's rate, with its labels, for authored animations.
- **Layout**: CLIK's anchors as the HUD uses them, lists with rows made
  only while in view, scrolling.
- **Input**: the pointer tested against what is drawn on every frame,
  focus, keys by the game's own codes, the wheel, drags.
- **Widgets**: button, check box, tab bar, list, scroll bar, slider,
  drop-down, text input, tooltip, context menu, window and dialog,
  drag and drop.

## The cursor

- Native since 2026-12-21: `client-ui/src/cursor.rs` draws each of the
  13 frames of the movie's `mouse_mc` once, its origin on the hot spot,
  and moves the small texture with the mouse.
- Its scale is the lobby's and the HUD's, never below the art's own
  size (the movie's `onStageResize`).
- Checked: `mounted_movies` holds every frame's tile to the played
  movie's picture, pixel for pixel, at 1280 x 720 and at 3840 x 2160.
- Played 2026-12-21 with Scaleform skipped: two clients at 1280 x 720
  through login, the lobby and Rooms (make, join by PIN, leave, quit).
  The drivers read the game's own hover reports. Nobody looked at the
  cursor's picture in the game.

## Stage 4 boundary for revision 116

The [startup and independent view hooks](rust-ui.md#startup-without-scaleform)
are the cut between the game and this UI. They still handle the movie cook
at 0x2AEB47, the view methods, game callback registrations, reference
counts and graphics device. The native screens replace the player inside
that boundary. No additional executable function, memory field or site
is needed for a screen. The host writes the same movie +8 state bag and
keeps the game heap slot at 0xAF30E0 empty on an exclusive start.

| Input | Owner and effects |
| --- | --- |
| Mounted movie bytes | The UI reads the named art, text fields, fonts, timelines and dimensions. Code tags are inert. |
| Create, resize, advance, restart and close | Each view owns its display tree, input, timers, handlers and model. Time comes from Advance, independently of simulation ticks. Restart retires the whole old view. |
| Game calls and input | The view handles a path or input synchronously, including any nested settings replies. Only typed actions leave for the game thread. |
| Draw | The existing painter hands a premultiplied frame, damage and scene effects to the compositor in view order. |

Interface is class Free in the [engine plan](../PLAN-RUST-ENGINE.md).
Compare the same mounted assets, calls, layout, actions in order and
frames over time. Check the original game path and changed path through
the linked hooks and the 32-bit DLL. Gate rollout on the game's picture
comparison, input delay, address space and owner play. A passing host
fixture alone cannot establish levels 5, 6 or 7. A missing handler or
unsupported picture is a failure, never permission to execute a script.
