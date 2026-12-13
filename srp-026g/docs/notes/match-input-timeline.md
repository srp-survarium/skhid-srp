# A match's input timeline (client patch 316)

Each game logs the inputs its player makes in a match, for diagnostics, and sends them to the
match server, which writes one line a connection to `logs/timeline.log`, by the match's id, so it
can be laid beside that match's replay. Code: `client-patches/rust/patches/src/input_timeline.rs`,
`vostok/match_input.rs`; the format `crates/srp-validate/src/timeline.rs` (client report kind 7);
the server `servers/match-server/src/v026g/client_report.rs` (`Timeline`).

## What is recorded

- **Keys**: each key pressed and let go, by its DirectInput code (`DIK_*`), whether the game binds
  anything to it or not; not the held repeats.
- **Mouse buttons**: each of the eight pressed and let go.
- **Each second**: the mouse's movement the game's polls read in it (its counts, summed), while
  the view follows the mouse (no cursor of the match's own: not the kits, the Tab list's cursor or
  the menu); and the view's turn the game's inputs carried in it (summed): the yaw in radians, the
  pitch in the game's look-pitch units (one unit 60 degrees up, 67.5 down; `mouse-pitch.md`).
- **When**: the match's clock (the world core's time, ms, the match server's clock that the
  replays are timed by): a second of it, and each event's millisecond in its second.

## What is never recorded

- Anything outside a match: from the connection's first world to the match's end or close only;
  never in the lobby, the login or a replay.
- Anything while a text input has the keyboard. In a match that is the chat being typed in, and
  two things make sure of it:
  - the keys are read where the game world gets them (`game_world::on_keyboard_action`, input
    priority 7). The chat handler (priority 5) is in the input world only while the chat is open
    (`chat_handler::focus` adds and removes it, 0x209BE2) and takes every key
    (`chat_handler::on_keyboard_action` answers 1 on every path, 0x208922, 0x2089A4); the console
    and the main menu (both 5) take every key as well (`game_options::on_keyboard_action` answers 1
    on every path). So no key typed into them reaches the timeline;
  - every sample (key, button, movement, turn) is dropped while the game counts a text input open
    (game +586Ch: `chat_handler::focus` adds 1 and takes it off; `switch_to_game_world` sets it to
    0 at a match's start).
- No text, no key's character, no window, no other program.

## How it is sent

- A second is written when the next one starts (or at the end), only when something happened in
  it. Seconds go into pieces of one carrier each (at most 465 bytes: 24 quiet seconds, or 147
  events); a full piece is sent at the next frame with room in the packet pool, plain and resent
  until acked like every client report. Pieces are numbered from 0; the last says how the
  recording ended: `finished` (the match's results), `closed` (left early or the link lost) or
  `full`.
- At most 255 pieces a match (about 115 KB, an hour and a half of quiet seconds); after that
  nothing more is recorded (`full`). At most 147 events a second (more in one second are not
  kept). A piece made while eight wait for the pool is lost (its number missing on the server).
- Size: about 19 bytes a second the mouse moved, 3 an event: 25 to 35 KB for a quarter of an hour
  of play, 60 to 80 carriers.

## The server

- Each carrier is parsed whole at the boundary (`timeline::Piece::parse`: the piece's number and
  ending, seconds rising, events in order within their second, milliseconds under 1000, codes of a
  key or one of eight buttons, finite turns, no empty second, the exact length), else refused.
- A connection's pieces are gathered; one line is written once the last piece and every one before
  it are in, or when the connection's peer is dropped (the match over, its place taken again) with
  what came (`unfinished` without a last piece; `missing` lists the numbers not heard):

  ```text
  <name> (account <id>), match <id>, finished|closed|full|unfinished, pieces <n>[, missing <i>,<j>]: <second> | <second> ...
  second: <match second>[ m <x>,<y>][ t <yaw>,<pitch>][ <event> ...]
  event:  k<code hex>|b<button> then + (pressed) or - (let go), then its milliseconds into the second
  ```

  e.g. `812 m 34,-2 t -0.0571,0.0012 k11+120 b0+300 k11-480`.
- `logs/timeline.log`, 16 files of 16 MB.

## The hooks, and why they see what they claim

- `tab_cursor.key` (0x25CD00, game_world::on_keyboard_action's start; order -1, before patch 86,
  which may take a key): the key and its kind (1 down, 2 up, 3 held: only 1 and 2 are kept).
- `mouse.read` (0x3B96DE): every poll that read the mouse comes here: the poll's own read, the one
  after a re-Acquire (the jge at 0x3B9738), and patch 271's raw input (its `read` exit is this
  address, so through this hook). On all three ways ESP is the poll's frame: the device calls are
  stdcall (the reads at 0x3B96D8 and 0x3B9734 push `lea [esp+14h]`, the same state), and patch
  271's entry gives back ESP as at 0x3B96CC. The state's x, y and rgbButtons (a byte not 0 held, as
  the game's copy 0x3B9610 reads them). Patch 202's handler is order 0, this one 1.
- `input_builder.end` (process_first_person_mode's epilogue, order 4): the handler's turn +338h,
  two halves (yaw, pitch) that `on_before_processing` sets to 0 at each frame's start (0x241107)
  and `on_mouse_move` (the yaw at 0x240374, the pitch at 0x2403D1) and the turn keys (0x24142A..0x24151F) add to; what the
  frame's input carries.
- `world_load.loaded` (order 10), `game.tick` (order 11), `game_world.finish` (order 2),
  `match_recovery.close` (order 9): the connection's life, as patch 125's input report.

## Checked, and not

- Unit tests: the format and the recorder (`srp-validate`'s `timeline`: pieces in order, the last
  one's ending, a full timeline, the most a second keeps, every rule of the parse), the patch's
  state machine (`input_timeline`: nothing before the first world or after the end, the typed keys
  dropped, the buttons' first poll no press, the movement only while looking, a resync, a close, a
  lost link, full pieces frame by frame), the halves' values, the server's gathering and line.
- Not played, not run on Windows; not built in a game yet.
