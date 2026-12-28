# The mission panel's link (0xF6, report kind 10)

What a mission tells a player on the match screen, and what the player answers, go straight between the match
server and the game, on the match's own link. The lobby and the chat have no part in it. What each line means is
the panel's note, `mission_panel.md`; here is how a line travels.

## The form

`srp_validate::panel` holds it, for the server and for the game.

**To the game: message 0xF6**, `02`, then one line or more, each ended by a zero byte.

- A line is UTF-8 without control characters, 1 to 2000 bytes (1000 Cyrillic letters).
- A payload is 8000 bytes at most. The transport splits it, as it does the match's options.
- srp's other use of 0xF6, the upload request, has one or two bytes (`client_patch.md` 3.4), so the two are told
  apart by their length and first byte.

**From the game: a client report of kind 10** (`srp_validate::report`), one part: `u16 number, u8 length, line`, the
line 200 bytes at most. The number is one more with each line of a game.

A message that breaks the form is dropped whole and logged: bytes that are no UTF-8, a control character, an empty or
a longer line. Nothing of either is in the world, its hash or a replay.

## In order, not lost, each once

- **To the game.** 0xF6 is resent until it is acked and taken once, but the match link orders nothing
  (`transport.md`). So one message at a time is on its way to a game; what the panel is told meanwhile goes together
  in the next. The game sorts and keeps nothing.
- **Back.** 0xE0 is resent until it is acked, and a copy is delivered again. The server takes a line only when its
  number is newer than the last one's. The panel says one thing at a time, so no order is lost by it.

## In the game

Patch 601 (`client-patches/rust/patches/src/mission_panel.rs`) takes a message with lines at the dispatch
(0x27A31F), after patch 114 has checked its form, and calls the hud movie's `root.mission_line` with each line. The
handler of 0xF6 never sees it: the upload request's code reads no payload and would send the world.

The movie says a line with `ExternalInterface.call("srp_mission_line", line)`. The patch gives it its number and
sends it at the next frame that has room in the packet pool. One line waits at most, and it goes with its match.
A line that is said while the game has no connection to the match server is dropped without a word in the log.
A line back has only its number: one with a newer number makes an older one that is still on its way count as a copy.
So a panel says one thing and waits for what the server tells next; of two things in a row the first can be lost.

Seen in a game (2026-12-24, a local server, the hud with its panel): the movie is called straight from the received
message and may answer inside that call. It did both times: `L` from inside `M|`, and an answer to
the last of 41 lines that were sent at once, 23 ms after them. That answer told the lines' numbers in the server's
order and, of the longest line, all its 1093 letters (2000 bytes) and its last word.

A game without the patch drops the message with a line in its log.

## Limits

- **A game that takes nothing** (it hangs, or its link is bad): 64 lines wait for its panel at most. With one more
  they are all dropped, and what comes after them too. Once the game takes messages again, the mission hears the
  panel's first answer a second time and tells it all it should show, as for a game that comes back.
- **A game that says too much:** ten lines a second are taken from one panel. What is over is dropped, and the log
  has at most one line a second with their number.
- **A connection that is gone:** a line belongs to the connection it was said or told on, and no other takes it.

## Opening

A game empties its HUD as it loads (`on_match_ready` 0x27AA20: `initialize_match`, with `root.reset`, from 0x27AB1F)
and only then says that it is ready (0xDA, 0x27AEAE). So a panel opens on the server when its game has its first
world (`Game::open_panel`), in a mission alone (`MatchKind::Mission`):

1. The server tells it `M|`: this match is a mission.
2. The panel answers with its language, `L <language>`.
3. The mission hears the answer (`Game::hear_panel`) and tells the panel everything it should show.

A game that comes back is a new connection and opens a new panel, so it goes through the same three steps. What was
told before, or while no game was there, is not told again by the link. A game whose world is set right in the
middle of a match keeps its HUD, and its panel stays open.

## In the code

| What | Where |
|---|---|
| The form, both ways | `crates/srp-validate/src/panel.rs`; the check of a message `messages.rs`, the report `report.rs` |
| A message of the lines that wait | `crates/survarium/src/v026g/match_msgs/panel.rs` |
| The link of each connected game: `Game::tell_panel`, `Game::hear_panel` | `servers/match-server/src/v026g/game/panel.rs` |
| The game | `client-patches/rust/patches/src/mission_panel.rs`; its check `check_mission_panel_026g.py` |
| A game in the tests: the lines it was told, a line its panel says | `scripted.rs`, `Client::panel_lines` and `Client::say_on_panel` |
