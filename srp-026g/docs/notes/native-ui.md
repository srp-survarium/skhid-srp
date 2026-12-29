# Native interface for 0.26g

The owner's decisions: the game's interface becomes a UI of our own in
Rust, for every screen, with ActionScript dropped and Scaleform with it
(2026-12-21); scripts and all in native Rust, the familiar look kept and
how it works made new (2026-12-29). Players notice nothing: the same
pictures, the same behaviour, the same calls between game and interface.

The interface is class Free in the [engine plan](../PLAN-RUST-ENGINE.md):
any design, judged by what the player sees and waits for.

## Where it stands

No script runs any more. The script player, its ActionScript port and
the lobby's helper process are gone from the build (2026-12-29). What
replaced them is of two kinds, and only one of them is the goal.

| Movie | State | Rust |
| --- | --- | ---: |
| player_icons | **screen** (below) | 1,297 lines |
| cursor | converted panels; its tiles are drawn by `cursor.rs` | 119 |
| login_menu | converted panels | 1,924 |
| debug_animations | **dropped**: the game cannot show it ([why](native-ui/small-movies.md#debug_animations)) | 0 |
| replay_player | converted panels | 8,426 |
| main_menu | converted panels | 27,205 |
| hud | converted panels; [its screen is in work](native-ui/hud-core.md#building-a-part-into-the-frame) | 45,931 |
| lobby_menu | converted panels | 195,506 |

Shared by the converted movies: 33,344 lines of converted CLIK controls
(`panels/src/common`) and 1,478 of our own (`panels/src/shared`).

**A screen** is what the rules below ask for: typed state, the game's
calls parsed once into a closed set of messages, drawing through typed
handles.

**Converted panels** (`client-ui/panels`, 320,000 lines) are the movies'
ActionScript classes rewritten line by line as Rust functions, once, by
a tool that is not kept. They compile, and nothing interprets a script,
but they are the same program in another syntax: every object is a bag
of members found by name at run time (`u.get(this, "_data")`,
`u.send(win, "render", &[])`), a class is a table of names, and the view
they run on (`client-ui/src/ui`, 12,000 lines) is the object model those
scripts expect: dynamic values, a class library with inheritance, a
garbage collector, Flash's event phases and frame order. A misspelt
name, a wrong argument count or a missing child is found when that line
runs in a game. None of the project's rules on types and states holds
inside them. They are the bridge now, as the script player was before,
and they go movie by movie.

Inside the converted lobby, HUD and menu some state already has a typed
owner in `client-ui/model` (3,064 lines): settings tabs and their
drafts, the video options, the kit preview, the shooting range's launch,
Rooms' requests and polls, the performance readout, languages. Each is a
state machine with tests of its own, and the panels around it are
adapters. They carry over to the movie's screen unchanged.

## Rules

- A screen is typed state, one function from (state, message) to the new
  state, and the picture kept in step with it. No member is looked up by
  name, nothing is `Value`, and a state that cannot happen has no value.
- The game's calls into a movie are a closed enum, parsed once at the
  boundary with their real types (`Message::parse`). The set is what the
  0.26g executable and our patches call, found in the executable's
  strings and `client-patches`: a function of the old movie that nothing
  calls is not ported. A call outside the set, or with other types, is
  refused, as the movie refused a missing function.
- A movie's file is the container of its art: shapes, bitmaps, fonts,
  each sprite's frames and the names of its children. It is read from
  the bytes the game mounts, so a content patch reaches it as before.
- A screen touches the picture only through `ui::Scene`: handles of a
  fixed kind (`Clip`, `Label`, `Canvas`) made once from the art's names,
  a missing name being a failure when the screen opens. A screen keeps
  handles only to nodes still in the picture.
- A screen never calls into the view's dispatch. What it wants of the
  game it returns, and a reply is a message like any other.
- A movie has a screen or panels by one table in code
  (`ui/native.rs`, `program`), never by a switch a player can find.
  `SKHID_RUST_UI` stays the owner's handle until the default changes.
- The game's side does not change: the same hooks, view methods and
  compositor ([startup and view hooks](rust-ui.md#startup-without-scaleform)).
- Something a screen cannot draw stops with an error. Nothing is skipped.

## How a movie gets its screen

1. List the calls the game makes into it: the executable's strings, then
   `client-patches` for ours. This is the whole interface.
2. Read the art: its exported symbols, their frames and child names.
3. Write the screen in `client-ui/src/native/<movie>.rs`, with the
   movie's source in `srp-026g/flash/<movie>/src` as the description of
   what players see today. Design it anew: dead paths stay behind.
4. Run it beside the converted panels on one script of calls and clock
   steps that covers every message, and compare every frame byte for
   byte. Break the screen on purpose and see the comparison fail.
5. Delete the movie's panels in the same change. Whatever of
   `panels/src/common` and of the view only they used goes with them.
6. The game's own picture and feel (`compare` against Scaleform, input
   delay, the owner's play) are proven separately and gate the default.

When the last movie has its screen, `panels`, the dynamic values, the
class library and the collector are deleted, and the view is the scene,
the text and the painter.

Order, smallest first, the lobby panel by panel: login_menu,
replay_player, main_menu, hud, lobby_menu (top bar and status, chat,
rooms, players, inventory with shop and workshop, character, clan,
missions, results). The cursor's two panels go when its movie no longer
needs a view.

## The screen's parts

- **Scene** (`ui/display/scene.rs`): makes a node from an exported symbol,
  an empty group, a canvas or a bitmap; finds authored children by name;
  place, scale, alpha, visibility, tint, a glow; a clip's frame; a
  label's text and colour; a canvas's drawing (`Pen`: fills, strokes,
  lines, curves, circles). Authored clips play their frames by the
  movie's clock unless stopped.
- **Screen** (`ui/native.rs`): `call` for a game call, `set` for a value
  the game writes, `resize` when the window has another size, `frame` for
  each frame of the movie, `tick` when the view's clock moved.
- **Motion and waiting** (`native/motion.rs`): a `Tween` or a `Deadline`
  is a value the part owns and asks. [Below](#motion-waiting-and-layout).
- **Clips that play a part of their frames** (`ui/display/scene/timeline.rs`):
  `section` finds a label's frames, `play` runs them once, back to the
  first frame or round, `playing` says whether they are over.
- **Layout** (`native/layout.rs`, `ui/display/scene/layout.rs`): the
  movies' scale rules, places by anchors, parts held to a box's edges.
- **For tests and traces**: `Stage::node(path)` reads a node by its
  names from the root (place, size, scale, alpha, frame, text).
  `Stage::open_trial` (unit tests only) opens a test's own screen over a
  movie's art.
- Not there yet, built when a movie needs them: pointer and keys, focus,
  text input, lists and scrolling, what a screen asks of the game (typed
  actions and their replies), translations.

The scene still sits on the converted movies' view, and makes its nodes
through that view's constructors. Its own operations are typed; the
string-keyed ones stay behind it until the view is cut down.

## Motion, waiting and layout

The numbers are the old movies' to the last bit, since the picture cuts
an alpha to 1/256 and a place to 1/20 pixel: at the round times a test
steps by, an error in the sixteenth digit is a visible step. So a part
says which of the old clocks its tween ran on.

| In the movie | In a screen | Asked in |
| --- | --- | --- |
| `TweenLite.to(x, 0.2, {delay: 0.5, ..})` | `Tween::new(Span::seconds(scene.tween_start(), 0.2).after(0.5), Ease::OutSquare, from, to)` | `frame` |
| `TweenLite.delayedCall(0.3, f)` | `Span::seconds(scene.tween_start(), 0.).after(0.3)`, `over` | `frame` |
| CLIK's `new Tween(500, ..)` | `Span::millis(scene.last_frame(), 500.)`, without an ease `Ease::Linear` | `frame` |
| Its own, from `getTimer()` | `Span::millis(scene.moment(), ..)`, `Pulse`, `Moment::since` | `frame` |
| `setTimeout`, `Timer(ms, 1)` | `Deadline::after(scene.now(), ..)` | `tick` |
| `setInterval`, `Timer(ms)` | `Interval::every(scene.now(), ..)` | `tick` |
| A button's `autoRepeat` | `HeldRepeat::pressed(scene.now())` | `tick` |
| `gotoAndPlay("over")`, a script's `stop()` | `scene.play(clip, section, Then::Stay)`, its end by `playing` | `tick` |

- Both libraries' tweens begin at the last frame of the movie, not at the
  call. Only the first `TweenLite` of a movie begins at the call, and the
  seconds of all later ones count from it (`Scene::tween_start`). A
  part compared before the parts around it exist can have another first
  tween than the movie, and then its last bits differ: step its script by
  times that are not round.
- A tween starts from what its node has. Read it from the scene (`alpha`,
  `position`, `size`), not from what was asked for last. A delayed
  `TweenLite` read it when the delay was over, and until then an older
  tween of the same thing went on: a part that has both keeps two slots.
- A value put in a slot replaces the running one, as `killTweensOf` did.
- A label's section ends where the next label begins. That is where the
  old scripts stopped in 1,416 of the 1,459 labelled runs of the six
  movies. Of the rest, those a screen may meet: `ButtonChatTabBottom`'s
  `blink` runs over the next label (frames 80 to 101, `Section::new`);
  `SrvBindKeyListRender`'s `selected_disabled` ends at 79; seven states of
  three check boxes and `SrvModifierLabeledRendererSlectable` stand at their
  first frame (`stop_at`); the kill row, the short messages and the warning
  have no stop, their script took them away.
- After a long frame an `Interval` says how many times it was due. The old
  timers fired them all at once; a part decides.
- `Anchor` places a part by what it covers, hidden children included, and
  is applied again when the window or the part changed. `Held` is CLIK's
  `Constraints`, along one axis.

Proof, 2026-12-29 (`native/motion/compared.rs`, on the published movies):
small screens moved the same art beside the converted panels, equal on
every frame but one: a chat line's end, a [difference](../PLAN-RUST-ENGINE.md#differences)
made on purpose. The sign-in form's fade (`TweenLite` with a delay), an
ammunition tab opened, closed and turned round half way (six tweens, three
of them after another), a chat line coming in, waiting seven seconds and
going (CLIK's tween, an interval), "Connection lost" (clip frames, a
deadline, an anchor through four resizes), and the scale of five movies at
six sizes. Eight faults put in on purpose were each caught: a tween begun
at the call and not at the frame, seconds counted from zero, a clip's end
one frame early, a timer that fires at its very time, a middle rounded to
a pixel, and `p * (2 - p)` for `1 - (1 - p)^2`, among them. Not proven:
anything in a game, and no lobby part.

## Player markers

`client-ui/src/native/player_icons.rs`: the markers over players and the
match's objects, and Research's units.

The game makes eleven calls, and they are the screen's messages:

| Call | From | |
| --- | --- | --- |
| `create_player_icon` | stock | an icon: a nameplate or a glyph |
| `set_player_icon_name` | stock | |
| `set_player_icon_type` | stock | the arrow's frame; a grenade, trap or smoke |
| `set_enemy_icon_ids` | stock | |
| `set_player_icons_props` | stock | each frame's changed rows |
| `research_markers` | Research | the units on the screen |
| `freeze_tag_markers` | Freeze Tag | frozen places |
| `srp_show_enemies` | replays | |
| `srp_show_carriers` | Artifact Hunt | |
| `force_interface_hidden` | Blackout, Faction Wars | |
| `hide_interface` | the hide-interface key | |

The old movie had fourteen more functions nothing calls (labels through
a CLIK control, glow, rotation, a colour setter, a demo): not ported.
With the Rust interface the executable sends every row through
`set_player_icons_props` (patch 321 writes markers directly only into
Scaleform's own objects).

States that were flags and timers in the movie are types here: a name's
half-second delay (`Name`), who holds the markers' visibility
(`Interface`: the player's key, or a mode), a unit's alert, an icon's
kind with only the parts that kind has.

Proof, 2026-12-29:

- Against the converted panels: one script of 262 steps over all eleven
  messages (ten icons of both kinds, names, colours, carry marks and the
  artefact's orb, frozen places, a replay's enemies, smoke marks,
  Research with fades and alerts, the interface taken and handed back),
  rendered after every step at 1280 x 720 and 1920 x 1080. All 262
  frames equal byte for byte at both sizes, 213 of them with a picture.
- Broken on purpose, each caught by that comparison: see the
  [work log](../RUST-CLIENT-WORK.md).
- Not proven: against Scaleform itself in the game (`compare`), input
  delay, the owner's play. The converted panels are another port, not
  the original. Nobody has looked at these markers in a game.

Differences from the movie, both outside what the script compares:

- An icon made again under an id it already has replaces the old one.
  The movie left the old marker drawn where it was.
- A nameplate's arrow keeps the game's colour when its type changes.
  The movie dropped it until the next colour, unless frozen.

## Stage 4 boundary for revision 116

The [startup and independent view hooks](rust-ui.md#startup-without-scaleform)
are the cut between the game and this UI. They still handle the movie cook
at 0x2AEB47, the view methods, game callback registrations, reference
counts and graphics device. No additional executable function, memory
field or site is needed for a screen. The host writes the same movie +8
state bag and keeps the game heap slot at 0xAF30E0 empty on an exclusive
start.

| Input | Owner and effects |
| --- | --- |
| Mounted movie bytes | The UI reads the named art, text fields, fonts, timelines and dimensions. Code tags are inert. |
| Create, resize, advance, restart and close | Each view owns its display tree, input, timers and state. Time comes from Advance, independently of simulation ticks. Restart retires the whole old view. |
| Game calls and input | The view handles a path or input synchronously, including any nested settings replies. Only typed actions leave for the game thread. |
| Draw | The existing painter hands a premultiplied frame, damage and scene effects to the compositor in view order. |

Compare the same mounted assets, calls, layout, actions in order and
frames over time. Check the original game path and changed path through
the linked hooks and the 32-bit DLL. Gate rollout on the game's picture
comparison, input delay, address space and owner play. A passing host
fixture alone cannot establish levels 5, 6 or 7.
