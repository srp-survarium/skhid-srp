# The screens, movie by movie

[What a screen is and the rules](../native-ui.md). This folder holds one
note a movie area: the calls the game really makes, the parts, the
controls they need, and the work cut into packages with their order.

| Note | Covers | Packages |
| --- | --- | ---: |
| [small-movies](small-movies.md) | cursor, login_menu; debug_animations, dropped | 5 |
| [replay-player](replay-player.md) | replay_player | 4 |
| [main-menu](main-menu.md) | the Esc menu and every settings page | 15 |
| [hud-core](hud-core.md) | hud, all but the modes; every call into the hud | 13 |
| [hud-modes](hud-modes.md) | the modes' panels of the hud | 8 |
| [lobby-frame](lobby-frame.md) | lobby_menu: every call in and out, the frame, the shared controls | 25 |
| [lobby-items](lobby-items.md) | inventory, shop, workshop, kits, skills | 24 |
| [lobby-social](lobby-social.md) | chat, rooms, players, friends, clans | 19 |

A note is a reading of the code on 2026-12-29, not a proof: a package's
worker checks what it relies on and corrects the note in the same change.

## How the code of a movie is laid out

So that many hands can work on one movie without meeting in one file:

- `client-ui/src/native/<movie>.rs` is the screen: it owns the parts and
  routes messages to them. `client-ui/src/native/<movie>/` holds one file
  (or folder) a part.
- `message.rs` is the movie's closed set of calls in, parsed once with
  their real types: `Message::parse(told: Told<'_>) -> Reply<Message>`,
  where `Told` is a call or a value the game writes (`login_menu/message.rs`).
  `Fault::UnknownMethod` is for a name the game never calls,
  `Fault::Argument` for a known one with other arguments. In a large
  movie each part has its own message type and parser in its own file,
  and the movie's enum has one variant a part: a new part adds one
  variant and one line to the router.
- State that needs no picture (what a server row means, what a click may
  do, a draft against a saved value) is plain Rust with unit tests, and
  takes no `Scene`. The part that draws holds it.
- A part is a struct that owns its handles and state, made once from the
  art (`new(scene, ..) -> Reply<Self>`: a missing symbol or child is
  `Fault::Artwork` there and never later), with `handle` for its
  messages and, where it needs them, `frame`, `tick` and input.
- What several screens need is used, not written again: tweens and waits
  (`native/motion.rs`), scales, anchors and margins (`native/layout.rs`),
  focus, the pointer, words, sounds and cursors (`native/`).
- Shared controls are in `client-ui/src/native/controls/`, one file a
  control: a struct with a state enum and one function from (state,
  input) to (state, what happened). A control a part needs and nobody
  has built is built there, for everyone, with a doc comment that says
  what it does not do.
- New operations on the picture go into `client-ui/src/ui/display/scene/`,
  one file a topic. Where the view has only a string-keyed function, the
  typed one is extracted and the string layer calls it: one implementation.
- What a part asks of the game is a typed action that its `handle` or
  input returns. The screen sends it with `Scene::ask`, parses what the game
  told the movie meanwhile (`Answer::told`) as it parses its calls, and
  applies it. Nothing re-enters a screen while it runs.

## How a package is proven

- State without a picture: unit tests of its transitions and of every
  refusal of its parser.
- Writing and comparing are two jobs (since 2026-12-29, the owner). The
  package that writes a part ends with: it compiles in the merged tree
  without warnings, the unit tests of its messages and states pass, and
  a smoke script of some thirty steps (open, each message once, one
  resize) is equal to the panels or its differences are listed in the
  package's entry. The full script below is owed then, and the entry
  says so ("Owed: the comparison"). Owed comparisons are worked off one
  after another, behind the writing; a movie's panels are deleted only
  when none of its parts owes one. Players see none of it before: a
  movie in work shows its panels, and the Rust interface is off unless
  asked for.
- A part with a picture: one script in `client-ui/tests/<movie>_<part>.rs`
  run by `support/compare.rs` (`against_panels`) on the movie's panels
  and on its screen in work (`Program::InWork`), every frame, answer and
  call to the game equal, over the part's region of the screen while the
  parts around it do not exist yet, at 1920 x 1080, with one resize to
  another size and back inside the script. The script goes through each
  state and each transition once, not through every value of a range.
  Then the screen broken on purpose in two different ways, each caught.
  (Since 2026-12-29, the owner: the three full sizes and the long scripts
  cost more than they found. The frame's layout is compared at five
  sizes once, in `tests/hud_frame.rs`.)
- A difference from the old movie made on purpose has its row in the
  [engine plan](../../PLAN-RUST-ENGINE.md)'s Differences and stays out
  of the script.
- The movie's last package runs whole sessions through both, switches
  the table to the screen and deletes the panels. The unit tests of the
  state and the messages stay; of the pictures one digest of one frame a
  movie stays, as a smoke test (`tests/finished.rs`), and the scripts go
  with the panels.
- In a game, against Scaleform, and by the owner: a played session for
  each finished movie, also at 1280 x 720 and at an ultrawide size. It is
  the acceptance: the comparison above cannot see what the panels
  already had wrong.
