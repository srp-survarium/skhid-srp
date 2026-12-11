# Clocks and late inputs: which clock scheme, and the bound on a delayed input

Design note, 2026-12-11. Nothing in it is built except where it says so. It answers two
questions for the staged networking design (the confirmed view of other players, with an age
per target):

1. Should each game's clock stay the match clock, or be steered ahead by the game's own way
   to the server (as 0.69 does), or something between?
2. How late may an input be and still land at its own tick, and what becomes of one that is
   later?

Tags: **[code]** read in the match server; **[exe]** from the notes on the 0.26g executable,
with the address; **[rec]** measured on recordings of live matches (238 recordings, 1,453
games, 10.2 million inputs); **[model]** computed from the rules; **[open]** not established.

The goal it is judged against: players from different regions in one match, nobody waiting
for the server, every screen as close to what happened as the distance allows, a more or
less good game for everyone, and no advantage to be had from a slow or uneven line.

## 0. Short version

- **Keep the clocks synchronous** (scheme 1 below), with the age per target and its pair
  limit. Do not steer.
- In every scheme the two directions of a pair add up to the same lateness: both round trips
  and about 30 ms. A scheme only decides how that sum is split. Synchronous clocks split it
  evenly, and that is the only split in which a 20 ms player and a 200 ms player both stay
  under the 150 ms cap (125 ms each way). Steered, the far player sees everyone 215 ms late
  and guesses all the time, and his trigger counts 90 ms after the near player's.
- What steering was wanted for (one far player raising everybody's age) is already removed by
  the age per target: a far player then costs only the pairs he is in.
- **A bound on late inputs is needed in every scheme** (section 4): an input later than its
  game's own line explains does not land at its tick. Today such an input lands up to 300 to
  400 ms in everybody's past. The bound is anchored on the game's pings, so a game cannot
  raise it by sending its inputs late. With the executable as it is the bound cannot go under
  100 ms; under that it needs one change of the executable, named in 4.3.
- The server's clock loop already turns a constant delay on one way of a line into the same
  thing as a longer even line (section 4.5). That, the bound, the age per target and the pair
  limit together leave nothing to gain from delaying one's own traffic.

## 1. Today

- **Clocks.** The server pings each game once a second, reads the game's clock from the
  answer and corrects it (0xE7) when it is more than 10 ms off the match clock
  (`sample_lag`, `correct_clock`, `correction_for` in `game.rs`) [code]. The game takes a
  correction of N ms by running at 1.3 or 0.7 of its speed for N / 0.3 ms
  (`floating_timer`, `set_offset` 0x1EE9E0; a new correction replaces what is left of the
  one before; `match.md` section 29) [exe].
- **So an input's way is the sender's way up.** An input reaches the server late by half its
  game's round trip and 2 ms at the median; its slow inputs (the 95th percentile) by 11 ms
  more, 30 ms more for the most uneven tenth of the games [rec]. Where a comment in the
  server says "a game's clock runs about a way ahead of the match clock", the measurement
  says otherwise: the clocks are equal.
- **Lateness at another game.** An input of X is shown by Y's game after
  `up(X) + gather + down(Y) + Y's frame`: with even lines, half of both round trips and about
  15 ms (2.5 ms until it is sent, 3 ms of gather, 8 ms of a frame at 60 fps) [rec]. The same
  number in both directions of a pair.
- **Late inputs.** `SRP_LATE_INPUTS` is `relay` (the default and what runs live): an input is
  relayed at its own tick while it is less than `425 - (the largest usual round trip of the
  other games)` ms behind the match clock (`late_relay_reach`), and refused past that: its
  owner is told to drop it (0xF1) [code]. In a match of players under 100 ms that is 325 ms
  and more. How late inputs really are [rec]:

  | round trip of the game | 100 ms late or more | 150 | 200 | 250 | 300 |
  |---|---|---|---|---|---|
  | under 30 ms | 0.10 % | 0.03 % | 0.02 % | 0.01 % | 0.01 % |
  | 30 to 50 | 0.35 % | 0.14 % | 0.10 % | 0.08 % | 0.07 % |
  | 50 to 80 | 0.76 % | 0.15 % | 0.06 % | 0.04 % | 0.03 % |
  | 80 to 120 | 1.73 % | 0.51 % | 0.18 % | 0.12 % | 0.09 % |
  | 120 to 180 | 4.32 % | 0.75 % | 0.27 % | 0.14 % | 0.09 % |

  (These count the second after a game enters, while its clock is still brought up.)

## 2. The three schemes

`r` is a game's round trip to the server, `lead` how far its clock is ahead of the match
clock. With even lines an input of X is late at Y by

```
 up(X) - lead(X)  +  gather  +  down(Y) + lead(Y)  +  frame
```

1. **Synchronous** (today): `lead = 0`. Late by `(r(X) + r(Y)) / 2 + 15`.
2. **Steered**: `lead = up + allowance`. Late by `r(Y) + 15`: the viewer's own round trip,
   whoever sent it.
3. **Partly steered**: `lead = share x up`; with a share of a half, late by
   `r(X) / 4 + 3 r(Y) / 4 + 15`.

Add the two directions of a pair: `r(X) + r(Y) + 30` in all three. No clock scheme makes
anything arrive sooner; it moves lateness from one side of each pair to the other.

**What follows the lead besides the view.** A shot keeps its exact millisecond on its
shooter's clock (`change_input`, 0x1FB2AE..0x1FB2E6) [exe]. With equal clocks two triggers
pulled at the same moment have the same stamp and both shots happen. With leads, the game
with the larger lead stamps later by the difference of the leads: its shot is the later one,
and does not happen if the earlier one killed.

**The table** [model]. Each cell: ms late / the age that lateness asks for (lateness and
15 ms, rounded up to a level of 15 ms; the cap is 150 ms). "Limit" is the pair limit of the
age per target: a shooter's age for a target is at most the target's age for the shooter and
30 ms.

| pair (round trips) | 1: each sees the other | 2: near sees far | 2: far sees near | 3: near sees far | 3: far sees near | far trigger later (1 / 2 / 3) |
|---|---|---|---|---|---|---|
| 20 and 20 | 35 / 60 | 35 / 60 | 35 / 60 | 35 / 60 | 35 / 60 | 0 / 0 / 0 |
| 20 and 60 | 55 / 75 | 35 / 60 | 75 / 90 | 45 / 60 | 65 / 90 | 0 / 20 / 10 |
| 20 and 100 | 75 / 90 | 35 / 60 | 115 / limit 90 (wants 135) | 55 / 75 | 95 / limit 105 (wants 120) | 0 / 40 / 20 |
| 20 and 150 | 100 / 120 | 35 / 60 | 165 / limit 90 (past the cap) | 67 / 90 | 132 / limit 120 (wants 150) | 0 / 65 / 32 |
| 20 and 200 | 125 / 150 | 35 / 60 | 215 / limit 90 (past the cap) | 80 / 105 | 170 / limit 135 (past the cap) | 0 / 90 / 45 |
| 20 and 250 | 150 / past the cap | 35 / 60 | 265 / limit 90 (past the cap) | 92 / 120 | 207 / past the cap | 0 / 115 / 57 |
| 60 and 60 | 75 / 90 | 75 / 90 | 75 / 90 | 75 / 90 | 75 / 90 | 0 / 0 / 0 |
| 60 and 100 | 95 / 120 | 75 / 90 | 115 / limit 120 (wants 135) | 85 / 105 | 105 / 120 | 0 / 20 / 10 |
| 60 and 200 | 145 / past the cap | 75 / 90 | 215 / past the cap | 110 / 135 | 180 / past the cap | 0 / 70 / 35 |
| 100 and 100 | 115 / 135 | 115 / 135 | 115 / 135 | 115 / 135 | 115 / 135 | 0 / 0 / 0 |
| 100 and 200 | 165 / past the cap | 115 / 135 | 215 / past the cap | 140 / past the cap | 190 / past the cap | 0 / 50 / 25 |
| 150 and 150 | 165 / past the cap | the same | the same | the same | the same | 0 / 0 / 0 |
| 200 and 200 | 215 / past the cap | the same | the same | the same | the same | 0 / 0 / 0 |

"Past the cap" means the game shows that player partly from a guess, as every game shows
every player today, and a shot at him is tested where the inputs put him in the end.

**Reading it.**

- *Scheme 1.* Both sides of a pair see each other equally late and hit each other with the
  same age. A pair stays under the cap while its two round trips add up to 240 ms or less:
  20 with 200, 60 with 150, 100 with 100. A far player is past the cap only for those who are
  far themselves. The near players' view of each other is untouched by him, because the age
  is per target.
- *Scheme 2.* The near player has the best view there is of everybody (35 ms). The far
  player sees everybody one round trip late: past the cap from a round trip of about 120 ms,
  for every target, whoever they are. With the pair limit his shots are tested at the near
  target's age and 30 ms, not where his game drew the target: he aims at a guess all the
  time. His trigger counts later by the difference of the ways up. Players of 150 ms and more
  play a worse game than today's; players under 60 ms play a better one.
- *Scheme 3.* Between the two in every column: it helps the near player less and still puts
  the far player past the cap against a near one from about 200 ms. It has all the machinery
  of scheme 2.
- A pair of two far players (200 and 200) is the same in all three: nothing done to clocks
  helps two players who are near each other and far from the server. A direct input between
  them does (section 6).

## 3. What each scheme needs to be stable

| | 1: synchronous | 2 and 3: steered |
|---|---|---|
| The clock loop | Today's, live since October: one correction when the pings show the clock 10 ms off; 6 an hour of 11 ms in steady play [rec]. | The same loop aimed at a lead that is itself estimated from the inputs' arrival. A second estimate moving the first one's target. |
| The age estimate | Reads the same lateness all match. | Every move of a lead shifts every lateness the game measures by the move: the age must be frozen while a clock is corrected, or it follows the clock. |
| Roster changes | 300 ms ahead of the match clock, with every game before their tick [code]. | Must be stamped ahead by the largest lead as well, or a far game gets them after their tick (`enter_match` 0x2D1470: what it does then was not read) [open]. |
| Late relays | A relay must reach a game before its history (500 ms) has passed the tick. | A led game's history passes the tick its lead sooner: the reach of a late input and the time a lost relay may be sent again shrink by the lead. A lost copy is survived up to a round trip of about 280 ms today, about 170 ms steered (230 with the lead capped at 100 ms) [model]. |
| The server's bots | Their inputs are stamped 50 to 100 ms ahead of the match clock and reach every game before their tick up to a round trip of 100 to 200 ms. | They reach a led game late above a round trip of about 75 ms. Their lead would have to follow the slowest human. |
| A far player | Past the cap only for players who are far themselves. | Past the cap for everyone; needs the pair limit, or his age lands on his targets. |

A steering rule was prototyped for this note and run over the recorded arrivals (not in this
pull request; no steering is proposed): the lead from the 95th percentile of the last 128
inputs' ways and 5 ms, raised for 10 ms, lowered for 20 ms, 20 ms a move, 100 ms at most. It
leads a game by half its round trip and 24 ms at the median (40 ms for the most uneven
tenth), leaves 1.7 % of its inputs later than their tick, and moves the lead 0.23 times a
minute at the median, 1.7 times for the most uneven tenth [rec, model]. A rule on the worst
arrival of the last 2.5 s (0.69's signal) moves 3.7 times a minute on the same lines. On a
line that stalls every ten seconds the percentile rule went up and down by 20 ms with every
stall in a constructed test: the damping 0.69 has (a small step that doubles, slowing down
only when the whole window is early) would be needed as well.

## 4. The bound on a late input

Required whichever scheme is chosen. Its purpose: **what a game has shown of a player can be
rewritten only as far back as that player's own line explains.** Holding inputs back and
releasing them must not put them into a past the others have already seen and acted on.

### 4.1 The rule

For each game the server keeps its **allowance**: how late an input of that game may reach
the server and still land at its own tick.

```
 allowance = half its usual round trip
           + half the spread of its round trips (90th percentile less the shortest, of the last 32)
           + a fixed part (60 ms: a slow frame and the clock's tolerance)
 never under the floor (4.3), never over the most a game may have (150 ms)
```

- It is made of the **pings**, not of the inputs' own lateness. A game whose inputs are
  slower than its pings explain does not earn a larger allowance by that. A game whose whole
  line is slow has slow pings, and the clock loop and the ages count that on both sides of
  every pair it is in (4.5).
- The round trips' spread is the same measure the resync's clock margin uses
  (`resync_clock_margin.md`).
- An input within the allowance is relayed at its tick, as today.
- An input past it **does not land at its tick**. It is moved to the first tick inside the
  allowance, where the sender's game can take it there (4.2, 4.3), and refused where it
  cannot. Either way the others never see it at the old tick.
- The most a game may have, 150 ms, is the longest way an input may take at all: it serves a
  round trip of about 180 ms with nothing moved, and a longer one with its slow inputs moved.
  It replaces today's `425 - round trip` and the 250 ms of the other two settings.

What it would touch of today's play [rec]: with a floor of 100 ms, 0.1 % of the inputs of a
game under 30 ms, 0.3 % at 30 to 50, 0.6 to 0.8 % from 50 to 180 ms. In the median game that
is 0.2 to 1.8 inputs a minute, in the most uneven tenth of the games 2 to 17 a minute. That
is too many to refuse (4.2); it is why the rule moves.

### 4.2 Moved or refused: what is safe in this lockstep

Both exist in the executable, as answers the server gives a game about its own input [exe,
`match.md` section 16]:

- **Refused** (0xF1, `discard_input` 0x27D820): the game unlinks its input at that tick and
  replays its world from there. All worlds agree: the input never happened. This is what the
  server does today past its reach, so it is played live. Its cost is the input: an input is
  the state of the keys and a turn, so the player's keys stay as his input before had them
  until his next input, and the turn is taken back on his own screen.
- **Moved** (0xEF, `move_input` 0x27D2D0): the game takes its input out at tick A and puts it
  in at tick B through the code a relay goes through (0x1FAB50), and replays. The others get
  the relay at B. The change is kept, only later. The server's rules for it are written and
  tested (`place` in `game.rs`, `SRP_LATE_INPUTS=move`): never past a later input of the same
  player, an input at a tick a moved one sits at is moved on, four ticks at most. **It has
  never run live.**
- Both are refused by the game when it no longer has the tick's state: A at or before its
  last loaded world, or older than its history (500 ms). Then its input stays and the game is
  out of step. The server already holds such answers back while a game loads a world.
- **So an input 500 ms and more behind its owner's clock ends in a resync whatever the
  server answers.** After a frame gap of that length a game can neither take its input back
  nor move it ("cannot discard local player input: cannot find game state"; seen in a local
  match with an input 692 ms late), and an own input that fell behind the history before it
  was sent is never sent at all (the sender starts from the first history item newer than
  500 ms, 0x27CD11, 0x27E70C..0x27E75E), so the game keeps a key nobody else has. The bound
  does not change this class; it needs the executable (a game's unsent own inputs stamped
  again at the current tick after a long frame), which is a separate piece of work. The
  measure of step 3 counts these inputs apart.

So: **moved where it can be, refused where it cannot.** A refusal is safe but loses the
input; with one to two late inputs a minute in an ordinary game it would be felt. A move
loses nothing.

**What the sender's own game does.** It showed its own player with the input at A. On the
move it replays from A with the input at B: its own body and aim are put where the others
have them. That is a correction of the sender's own view and nobody else's, which is where
the cost of a late input belongs.

### 4.3 The floor, and the one change the executable needs

A moved input must sit on a tick the owner's game has left behind. If the owner makes a new
input on the tick a moved one was put on, its local input path merges the new one into the
same node without keeping it apart (0x1FB2F2..0x1FB367 writes no own part at +0x10, unlike
the relay path at 0x1FB568), and the server can no longer move the new one on [exe,
`match.md` section 16]. `place` therefore moves only to a tick at least 50 ms behind the
owner's clock.

- **With the executable as it is**, the first tick inside the allowance must itself be 50 ms
  behind the owner's clock. For an input on the 50 ms grid that holds from an allowance of
  **100 ms**; for one that keeps its ms into the tick (a shot) only from 150 ms, and under
  that such an input is refused. So the floor of the allowance is 100 ms: the bound becomes
  `max(100 ms, the line's own)`, 150 ms at most, in place of 325 to 400 ms. This part is the
  server's alone. (Whether the whole tick of distance is needed, or less for a moved input
  that is precise, is for the reading of 0x1FB2F2..0x1FB367 that the bound's own pull request
  starts with.)
- **Read in the executable since** (the original's `change_input`, local path): the merge at
  0x1FB2F2..0x1FB367 takes the node chosen before it, drops its event at the node's old time
  (0x2D1340), puts one in at the new input's time (0x2D1100), sets the node's time to it
  (`[node+0x20]`), and writes only the combined input (0x2C5B60) to +0x08 and +0x0C: no own
  part, no flags. A precise input never merges (0x1FB2EE). So a moved input's node that were
  chosen would be pulled to a new time in its owner's game alone. Which node is chosen
  (0x1FB216..0x1FB265): the newest node of the player's list with a time under the new
  input's (0x1FB240..0x1FB24A), and only if it is not precise (+0x24, 0x1FB256) and its time
  is over the grid point under the new input (0x1FDCC0's result, 0x1FB260..0x1FB263). So a
  moved input on the grid before the owner's clock is never chosen (no grid time lies
  between the grid point under a later input and that input), and a precise one never.
  What a move needs of the game is a tick before the owner's clock when the 0xEF is taken,
  not a whole tick of distance. `place` keeps its tick of distance all the same in the first
  build: the server knows the owner's clock only within the clock's tolerance, the snap of
  the tick's own node onto the next grid point (`snap_input` 0x2D4E40) was not read again,
  and no move has run live. With that distance made a clock-error margin of 20 to 25 ms the
  floors could be 75 ms on the grid and 125 ms for a shot; that is one constant, after a
  local match has shown moves to work.
- **Also read in the executable for this** (the network path of `change_input` 0x1FAB50):
  an input at or past the horizon (`T + [core+0x18FB4] <= [core+0x18FC4]`, 0x1FAD37..0x1FAD47)
  is stamped by the receiving game onto a time made of its own newest time and its own
  +0x18FC8 (0x1FAD4D..0x1FAD99), which differs from game to game: the bound keeps every
  relay 150 ms and a way behind at most, far inside. An input ahead of the world is moved
  only past `5 x horizon` ahead, 2.5 s (0x1FAFA3..0x1FB00C), and only when it came from the
  network and the history is not empty; under that it goes in at its time. `enter_match`
  0x2D1470 takes a roster change whose tick is behind the game's newest time by less than
  the horizon at its own tick (0x2D15C2..0x2D15E0, on to 0x2D171B); only one a horizon and
  more behind is refused by a game (0x2D15E8 to 0x2D1744), and the "CORRECTED" stamping
  (0x2D15EE..0x2D1606) is the server's branch alone. So the 300 ms a roster change is
  stamped ahead spares a rollback; it is not what keeps the games in step.
- **An answer that comes before its game has simulated the input's tick is refused too**
  ("cannot discard local player input: too new", the newest history item older than the
  input: seen in a local match after a frame of over two seconds). The copies of an answer
  that come in a later frame are taken; after a long frame the first ones are not.
- **Under 100 ms** (a near game's own allowance is 70 to 80 ms) the executable needs this:
  the local input path must keep an own part beside a network part in one node (fill +0x10
  and +0x25 as the relay path does), so that a moved input may sit on the owner's present
  tick and the owner's next input there can be moved on. A game with the change says so when
  it connects, and the server drops the 50 ms rule for it. Not written; the merge function
  0x2C5B60 was not read.
- **After a refusal** the game should make its input again from the keys as they are (today
  it makes one only when the keys change, so a refused release keeps the key down in the
  world until the next change). Where the local path keeps what it last sent was not read
  (`game_world::tick` 0x1F77E0, `change_local_input` 0x1EEDE0) [open].

### 4.4 Steered clocks and the bound

With steered clocks inputs arrive about at their tick and the allowance could be 20 ms for
everyone, which is what 0.69 has. But the tick a late input is moved to is then the owner's
present tick for every game, so the change of 4.3 is needed before any of it works, and the
bots, the roster lead and the relay rules of section 3 with it. With synchronous clocks the
first form of the bound needs no change of the executable.

### 4.5 Lines that are not even

The rules are meant to leave nothing to gain from a line that is slow one way, slow at
times, or made so. What each rule does:

| The line | What the rules make of it |
|---|---|
| **Slower up than down, all the time** | The pings cross both ways, so the clock loop reads the game's clock as behind by half the difference and brings it forward by that. From then on its stamps are later and its view older by half the difference each: in everything the world computes it is a longer even line. The pair's lateness grows on both sides alike, and the ages with it. |
| **Slower down than up, all the time** | The mirror case: the clock is brought back by half the difference; again a longer even line. The pair limit keeps its larger age off its targets. |
| **A stall, then everything at once** | The inputs of the stall are past the allowance (which follows the pings' usual spread, not one burst). The first is moved to the newest tick it may have, the rest are refused or moved on behind it. Nothing lands in the stretch the others played without them. |
| **A delay that grows slowly** | The allowance follows a line that really is slower, up to 150 ms and no further. While it grows the clock loop keeps it an even line, so the game's own view ages with it, and the ages of its pairs rise on both sides. |
| **An uneven line** | The spread of the pings raises the allowance by half the spread; the age the others have for this game rises with the lateness of its inputs, and with the pair limit its own ages are held to theirs. Inputs made late apart from the pings are past the allowance. |

Two things make this hold and must stay as they are: the clock is corrected from the best of
several pings (one held-up ping does not move it), and the allowance is made of round trips,
which a game cannot shorten.

## 5. "The server closes ticks": what of it is worth having

In 0.69 the server closes each tick by its own clock, sends every game one update for it,
and an input that comes after is confirmed at a later tick, which its sender then moves to
(`netcode_069.md` 2.4). Three things are in that:

1. **The bound.** Section 4 is that close with a window per game. It is worth having with
   synchronous clocks, and it is the part that the stability and the fairness of the design
   need. Risk: the move path has never run live, and the floor rests on one reading of the
   executable. It goes in behind a setting, measured first (section 9).
2. **"Closed up to T" told to every game**, so that the age is knowledge instead of a
   percentile and a margin. It needs a field the games read (a change of the executable) and
   is only as tight as the window. With synchronous clocks the window is the allowance, 100
   to 150 ms: the gain is the margin, 15 to 30 ms of age. Later, if at all.
3. **One update a tick from every game** (a heartbeat). Not needed for either of the above:
   the close is a deadline, not a wait.

## 6. A direct input between two games

Two games near each other may send each other their inputs directly, ahead of the server's
copy. The server's copy stays the one that counts.

- **Lateness.** A direct input is late by the direct way, the receiver's frame, and the
  receiver's lead less the sender's. With synchronous clocks that is the same both ways and
  the whole gain of the short way is had: two players 200 ms from the server and 20 ms from
  each other see each other after about 20 ms in place of 215. With steered clocks two such
  players have about the same lead and the same holds; a near and a far player with a direct
  way between them get it lopsided by the difference of their leads, and the far one's
  inputs arrive stamped ahead of the near game's clock (taken and applied at their time:
  `change_input` has no rule against an input ahead of the world under 2.5 s [exe]; the
  direct path's own check refuses one more than 100 ms ahead, `peer_prediction.md`).
- **The age.** With an age per target, a pair with a direct way gets the age of the direct
  way. That is what makes direct inputs worth having, in any scheme.
- **The bound.** A direct copy is a prediction until the server's copy comes. When the server
  moves or refuses an input, every game that may hold its direct copy must drop the copy at
  the old tick: the relay at the new tick is not a duplicate of it. The direct path already
  treats what it took as provisional and replaces it by the server's (`peer_prediction.md`);
  whether it does so for a moved input has to be shown before the bound and direct inputs run
  together [open].
- So the scheme that fits direct inputs is the synchronous one: one clock for all, the
  lateness of each pair its own shortest way, the same both ways.

## 7. The server's bots

Nothing changes for them with synchronous clocks. Their inputs are made by the server, never
late, and need no allowance. They are stamped 50 to 100 ms ahead, so a bot is under the cap
for any game with a round trip under about 250 ms.

## 8. Recordings and replays

- A recording holds each input at the tick it was relayed at (`accepted_input`,
  `relay_to_others`) [code]. A moved input is recorded at the tick it was moved to, a
  refused one not at all. A replay plays what the games played.
- The bound changes which tick a late input lands on, not what a tick computes: no row in
  `simulation_changes.tsv`, and replays recorded before it play as before.
- The allowance in force and each move or refusal go into the match's log line and the
  recording's notes, so that a match can be studied afterwards.

## 9. Order of the pull requests

1. The resync's clock margin from the line's own round trips (`resync_clock_margin.md`):
   server only, drafted.
2. This note.
3. **Measure.** The server computes each game's allowance and counts, without acting, the
   inputs past it and what `place` would have done with each (moved, moved on, refused). In
   the log and the recording. Server only, changes no traffic.
4. **The bound with a floor of 100 ms**, behind a setting that is off by default
   (`SRP_LATE_INPUTS=bound`): moved where it can be, refused where not. Server only. First in
   scripted matches, then a local match of several games with one line held and released,
   then a private room.
5. The executable, later and on its own word: an own part kept beside a moved one (4.3), an
   input made again after a refusal, and (the separate work of 4.2) a game's unsent own
   inputs stamped again after a long frame. Then the floor goes for games that have it.
6. The ages assigned by the server, per pair, from its own pings (half of each game's usual
   round trip, a spread term and a margin, the same both ways), in the confirmed view's own
   pull requests: no game declares an age, so there is none to check. The allowance here and
   that age are made of the same round trips.
7. Only if still wanted: "closed up to T" on the datagrams.

Steering is not in this list.

## 10. Not established

- `enter_match` 0x2D1470 and `leave_match` 0x2D18A0 for a roster change that arrives after
  its tick but inside the history.
- (Read since: the guard a game keeps after a 0xE5 against making an input at or before its
  newest own one, `resync_clock_margin.md`.)
- The merge of an own and a network part (0x2C5B60), and the local path's record of what it
  last sent.
- Moves live: `SRP_LATE_INPUTS=move` has run in tests only.
- The lateness figures assume even lines for the way down; the ways up are measured.
- Nothing of this note was played.
