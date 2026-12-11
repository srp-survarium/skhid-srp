# Resyncs after line loss: the classes, and a history deep enough to put a game right

Written 2026-12-11. A study of why games are resynced today, and the order of the changes that
remove the largest classes. Sources are tagged: **[rec]** measured on match recordings (every
datagram both ways with the server's time), **[log]** the match server's log, **[exe]** read in the
0.26g executable, **[code]** this repository, **[model]** computed from the measured parts.

Related notes: `transport.md` (acks, lifetimes, the server's resend), `match.md` sections 5, 16, 30,
35 and 38 (inputs, late inputs, resync), `side-state.md` (what our patches keep per load),
`clocks_and_late_inputs.md` (the bound on a late input; draft #3547).

## 0. Short version

- **Most resyncs are a line that carried nothing for a few hundred ms, on a few lines.** Of 250
  resyncs of games that were playing (431 recordings, 123 player-hours of matches of two and more
  players, revisions 90 and 91), 60 % are line loss; on revision 91 alone 73 %, and ten players'
  lines hold 77 % of that revision's resyncs.
- **The transport already recovers within one or two resend slots** (50 to 100 ms). What is late
  is late by the silence itself. More copies do not help a dead line.
- **The game cannot take the correction when it comes.** It keeps 11 states of its world (500
  ms). The server's word on a late own input, or another player's input, that arrives after that
  finds no state to go back to: the game keeps a world nobody else has and is resynced. 90 to 94 %
  of those corrections arrived within a second of their tick.
- **So: keep a second of states (21), and let late corrections be applied.**
  Step 1, the count of states: removes the own-input class (29 % of all resyncs by the model).
  Step 2, a relay older than the horizon applied at its tick while the game has the state, with
  the server's relay life lengthened to match: removes the missed-relay class (28 %).
- **The horizon does not move, and neither does the past a delayed input can reach.** How late an
  input may land at its tick is the server's decision, bound by the games' event horizon of 500 ms
  and the other games' round trips today, and by the sender's own line once the bound of
  `clocks_and_late_inputs.md` is in. Nothing here changes it. The deeper history only decides
  whether a correction that arrives late can still be *applied* by the game it is for; it gives
  no input a tick it could not have had before.
- Step 3 is the server's resync itself: 93 syncs were done again inside the 250, most of them by
  rules written for the 27-node input stores that revision 91 replaced (section 6).

## 0.1 In plain words: why half a second of history was not enough

The game was built to keep 11 states of its world, one per 50 ms tick: half a second. That is
also where it treats the world as final. The history was sized to cover that window and no more.

There are two clocks, and the original design gave both the same half second:

1. **Is a late input still accepted?** Decided when the input reaches the server.
2. **Can the game still undo an input that was refused?** Decided when the server's answer
   reaches the game, which is always later than the first, by at least the trip back.

On a clean line the answer is back in 30 to 50 ms and the two clocks never part. After a burst of
lost packets they do, because the line that made the input late also delays the answer. One key
press on such a line, in ms after the press:

```text
   0   The key is pressed. The game applies it in its own world and sends it.
       The datagram is lost; the game sends it again every 50 ms.
 400   A copy reaches the server, 400 ms late. The server refuses it:
       for every other game that key press never happened.
 400   The server tells the game to take the key press back.
       This answer has to cross the same line, and may need several copies too.
 600   The answer reaches the game.
```

To undo the key press the game goes back to its state from just before 0, drops the input and
plays forward again.

- **With 11 states** the oldest one is from about 100 ms. It already holds what the key press
  did, so there is nothing to go back to. The game keeps a world nobody else has and is resynced.
- **With 21 states** the state from before 0 is still held. The game drops the input, replays
  600 ms in one step and plays on.

On the recordings the answer came later than 450 ms in every case of this class, and within a
second in 93 % of them (section 1).

### What a player notices

| | Today: a resync | With a second of history: a correction |
|---|---|---|
| The line's gap itself | Other players run straight on for a few tenths of a second | The same; the history does not change the line |
| Then | He plays in a world nobody else has, 2.6 s at the median and up to about 10 s. His shots may not count. | The game takes the one input back within a second and replays; a stall of about 40 ms |
| What jumps | Everything at once, when the server sends a new world: he, the other players, the fight | His own view, by the turn that was refused, or his own place, by what a refused key had moved him: up to about a metre |
| Afterwards | About half a second until the world is right, a moment of slow motion, and in over a third of the cases another resync | Nothing: no new world, no slow motion, the other players do not jump |

The refused input is lost in both cases: that turn or key press happened for nobody.

### Who is affected

- **A player on a steady line: not at all.** His answers arrive in tens of ms, long before either
  window closes. The patched game takes the same decisions at the same ticks as before.
- **A player on a line that loses packets in bursts:** a small snap of his own view or place
  where he gets a resync today. On revision 91 ten players' lines held 77 % of the resyncs.
- **Everyone else in his match:** one player fewer who drops out of step for seconds.

### What it costs

- About 8 MB more memory for the ten extra states, inside the 112 MiB room the game already
  reserves when a match is made.
- When a correction for something up to a second old is applied, the game replays up to 19 ticks
  in one frame.
- The server repeats its answer for up to 950 ms instead of 450 ms: a few more small datagrams
  to a line that is losing them.

### What it does not change

How far in the past an input may land. That is the first clock, and it stays where it is: an
input that is refused today is refused after this change too. The deeper history only lets the
game obey the refusal.

## 1. The classes [rec]

**How.** A resync is a new 0xE5 generation sent to a game that was playing. Its first wrong tick is
its first hash report (0xDF) against the majority's for that tick; on the evening with a log it is
the log's "wrong from" in 53 of 63. Around that tick the recording gives: every relay sent to the
game with the datagrams it went in and which of them the game acked; the game's own inputs and how
late they came; the answers on them (0xF1, 0xEF) and when the acked copy left; the game's datagram
sequence (a jump is datagrams lost on the way up); and the game's echo of the server's newest
datagram (standing still while the game keeps sending is a downlink that carries nothing). A
correction's age is the match time when the acked copy left, plus half the game's round trip, less
the correction's tick: good to about 30 ms.

| class | all 250 | revision 91 (114) |
|---|---|---|
| b: an own input refused as too late, the server's answer older than the game's history when it lands | 79 (32 %) | 26 (23 %) |
| a1: relays missed, the downlink carried nothing (echo still for 200 ms and more) | 40 (16 %) | 33 (29 %) |
| a2: relays missed on a line that carried: all 5 to 8 copies of a relay lost in a stretch of 40 to 60 % loss | 32 (13 %) | 21 (18 %) |
| b2: the uplink dead for 450 ms and more, no answer sent (an own input never arrived) | 3 (1 %) | 3 (3 %) |
| c: a frame gap (the game's own messages silent for 250 ms and more, its datagram sequence unbroken) | 30 (12 %) | 13 (11 %) |
| d1: wrong again within 1.5 s of a world | 20 (8 %) | 5 (4 %) |
| d2, d3: at a roster change; at a clock correction | 6 (2 %) | 4 (4 %) |
| e: none of these: no loss, no gap, no late input, every relay acked | 26 (10 %) | 4 (3.5 %) |
| f: no report against the majority in the recording | 12 (5 %) | 3 (3 %) |
| line trouble seen, mechanism not pinned | 2 (1 %) | 2 (2 %) |

- The server's own tag, "(a relay it missed)", agrees with a1 and a2 in 41 of 44 on the evening
  with a log [log]. It does not show class b: 7 of 13 are untagged.
- **Class e fell from 0.29 to 0.10 per player-hour between revisions 90 and 91.** Revision 91 is
  the first with patch 318 (128 inputs a place and 512 input events, where the game kept 27), and
  a game that replays more than it keeps is out of step on a healthy line. That this is the
  cause of the fall is reasoned, not shown. What is left on revision 91 is 4 cases; one has a
  capture (an item's body, active in one world and not in the other).
- **Class c is counted wide here**: any gap that overlaps the 100 ms before to the 600 ms after
  the first wrong tick.
- By round trip: b is at 120 to 199 ms in 45 of 79; a1 is under 40 ms in 17 of 40; a2 is at 80 to
  199 ms in 25 of 32. A class b line loses 15 to 21 % of its datagrams on the way up; an a2 line
  leaves 10 to 16 % of the server's datagrams unacked.

**How old the correction was when it landed** (the share inside a history of that depth):

| class | 750 ms | 1000 ms | 1250 ms | 1500 ms |
|---|---|---|---|---|
| b (79) | 89 % | 94 % | 99 % | 99 % |
| a1 (40) | 70 % | 90 % | 92 % | 92 % |
| a2 (32) | the line carried again within 20 to 80 ms; see section 2 | | | |

Of all 1,114 answers on refused inputs in the recordings, resync or not, 58 % landed under 450 ms
after their tick, 27 % at 450 to 699, 4 % at 700 to 949, the rest later or never (one session).

**What a resync costs the player:** the wrong world before it, from the first wrong tick to the
0xE5: 2.6 s at the median, 9.7 s at the 90th percentile; then 0.46 s (2.9 s) to its first right
report. Section 7.

## 2. The transport's recovery [rec, code, exe]

- **Up.** The game sends each input again every 50 ms until it is acked, for 500 ms (its table's
  lifetime), and several messages share a datagram. An input whose game lost datagrams arrives 0
  ms later than that player's usual at the median, 50 to 75 ms at the 90th percentile, 100 to 250
  at the 99th (4.98 million inputs).
- **Down.** The server sends a relay again every 50 ms until acked or until its last copy could
  no longer reach the game inside its horizon: 5 to 8 copies. 98.7 to 99.9 % of 40 million relays
  were acked on the first copy, 0.1 to 1.1 % on the next one or two, 0.003 to 0.02 % after 200
  ms, and 0.008 to 0.06 % never: 27 to 200 an hour for each game, of which a fraction falls on an
  input that changes the world.
- **An answer on an own input** goes again every 50 ms until acked or for 450 ms. "Three copies
  before an ack" is the round trip, not a timer: at 145 ms the ack comes after the third or
  fourth.
- **Silences, per player-hour.** Up, 250 ms and more: 0.6 (24 at 120 to 199 ms of round trip);
  500 ms and more: 0 to 0.3 (1.9); a second and more: 0 to 0.2 (0.5). Down, 250 ms and more: 0.8
  to 2.6; 500 and more: 0.2 to 1.1; a second and more: 0 to 0.5.
- **More copies.** Both sides already put what is unacked into a datagram every 50 ms. Twice as
  often costs about 600 B/s a game and gains one slot, 25 to 50 ms of a lateness of 370 to 520:
  nothing for b or a1. It would help a2 (a relay that died after 8 copies at 50 % loss dies once
  in 256; after 16, once in 65,000), and so does a longer life, which step 2 gives.

## 3. The game's history and its horizon [exe]

Two numbers, set apart:

- **The count of kept states** is made in `pvp_match_core_cook::on_resources_loaded`
  (0x2CBFDC..0x2CC012): 128 with `-debug_hash_mismatch`, 1 on a server, and on a game
  (`max_ping_time_in_ms` + 250) / 50 + 1 = 11. It becomes bytes (a state is 0C0BCCh), which the
  cook tests against its room and the states' pool turns back into its capacity (0x2D3EA0). The
  pool evicts the oldest state for a new one (0x2D3F90).
- **The event horizon** (`game_world_core` +18FB4h, 500 ms, from the same option at
  0x2D5691..0x2D56A4). Its readers, all of them: a relayed input older than it is moved to a tick
  of the game's own (0x1FAD37, and the profile input's twin 0x1FB916), one too far ahead is moved
  back (0x1FAFA3, 0x1FBB84); the sender starts at now less the horizon (0x27CD17, 0x27E70F); the
  state that is hashed and uploaded is the newest one that old (0x2D0B30, 0x2D1070); a roster
  change older than it is refused (0x2D15D0, 0x2D1A00); world events older than it are shown as
  final (0x1FB678, 0x1FB6E4); and `move` times a rollback that long (0x2D2E97).
- **Nothing else assumes the count.** `move` goes back to the newest state at or before the
  earliest changed tick, or to the oldest it has (0x2D2ECD..0x2D2FE3, the search 0x2D3C20).
  `discard_input` and `move_input` take an answer when a state before the tick exists (0x27E6B0)
  and do not read the horizon.
- **A state's hash is made once.** A tick played again is captured into the state it had
  (`tick_events`, 0x2D22F5..0x2D230A), and a state's hash, once made, is kept with it (+0C0BB8h,
  cleared by the constructor alone, 0x32469A). The game hashes a state when it reaches the
  horizon and is reported, once (`match.md` section 14). So after a correction older than the
  horizon the states between its tick and the horizon keep the hashes they were reported with,
  which nothing reads again: the next report is of a state not hashed before, and an upload
  serializes the horizon's state anew (`snapshot_upload_026g.asm`). The game's own code never
  played a hashed state again; with more states it does, and this is what it relies on.
- **In our patches** [code]: the late join's shift walks the list; the upload and the exact-world
  ring follow the horizon; `side::ByTick` has no user yet and says 26 states at most; the weapon
  pickup's record of a copy's picks holds two within a rollback's reach
  (`weapon_pickup.rs`, `Served`), which a longer reach makes a little more likely to overflow
  (`side-state.md`, case 1). The server's 500 ms values are the horizon's
  (`RELAY_USEFUL_MS`, the `+ 500` of `check_in_flight`) except two that are the history's
  (`ANSWER_REACH_MS`, `DROP_ORDER_LIFE`).

**Memory.** The states are not allocated: `pvp_match_core` is built in the cook's own room, 112
MiB of the executable's zero-filled data (0x2261E38, its size set at 0x2CBBB7), which is why 128
states fit under the debug option. The room holds the match object (19240h bytes), the states, and
21C00h bytes more, exactly sized at the match's creation (0x2CC020, 0x2CC08F..0x2CC0CB) and tested
there ("not enough memory for creating new match"); nothing is taken from it later. So 21 states
use no address space the game does not have already: 10 states more are 7.9 MB of that room
touched at most (the sections' inline buffers in a state are unused since patch 98), and 10 times
the six section blocks (0C000h together) from the multithreaded arena, about 0.5 MB. To be
measured in a full match before release (the memory report of a 16 to 20 player match with bots:
free address space and the arenas at the peak, 11 against 21).

**Time.** A state is made each tick whatever the count. A rollback of a second plays 20 ticks
again, about 13 ms at 10 to 12 players, once, when a late correction lands.

## 4. What does not change: the bound on the past

- An input lands at its tick only while the server relays it there: today while every other game
  can take it inside its horizon (`late_relay_reach`: 425 ms less the others' largest usual round
  trip), and with `clocks_and_late_inputs.md` within the sender's own allowance (150 ms at most).
  Later than that it is refused, or moved, by the server.
- The games' horizon stays 500 ms, so the tick that is hashed, uploaded and final for the
  server's rules is the same.
- The history's depth is not a reach. With 21 states a game can go back a second **to take out
  an input of its own that the server refused, or to put in at its tick an input that every other
  game already has there.** Both make its world equal to the others'. Neither puts anything into
  a past the others have not already played.

## 5. The steps, in order

By the model on the 250 [model]; a class b resync that also missed a relay is counted to step 2.

| step | removes, of all 250 | of revision 91's 114 | changes |
|---|---|---|---|
| 1. 21 states | 73 (29 %) | 24 (21 %) | the executable: one number; the server: an answer's life |
| 2. late relays applied inside the history | 69 (28 %) | 51 (45 %) | the executable: one test; the server: a relay's life and what counts as missed |
| left | 108 (43 %) | 39 (34 %) | frame gaps 30, class e 26, d 26, f 12, corrections older than a second 9, b2 3, other 2 |

A history of 1500 ms would remove 5 more of the 250 for twice the memory: not worth it.

**Step 1: a game keeps 21 states.** The count at 0x2CC012 is 21 for a game (the debug option's
128, a server's 1 and a larger `max_ping_time_in_ms` as they are). The server's answer on an own
input goes until the owner's history has passed the tick (950 ms after it, less the way), not
for 450 ms. A game that applies a late answer has reported two to ten ticks wrong by then; the
server already takes a disagreement that ends for what it is ("disagreed ... and agrees again; not
resynced"), and resyncs only one that lasts a second.

**Step 2: a relay inside the history is applied at its tick.** At 0x1FAD37 (and 0x1FB916) a
relayed input older than the horizon is applied where it belongs while the game has the state
before it, and moved, as today, only past that. The server sends a relay until its last copy can
reach the game inside its history (some 18 copies, not 5 to 8), and counts one as missed
(`RelayMiss`) only past that. The reach for late inputs keeps the horizon's 500 ms
(section 4): step 2 splits the server's one number into those two.

**Step 3: the resync that does not take.** Section 6.

**Later, smaller.**
- b2: a game gives an input up 500 ms after it was made (its table's lifetime, 0x279AE0), and
  then keeps it alone. With 21 states its lifetime can be the history's, so that the server sees
  it, refuses it and the game takes it out. 3 of 250.
- Sooner detection: section 7.

**Weighed and left.**
- *A partial world* (the server sending the one place's state): the world is one body that
  `game_world_core::deserialize` loads whole, after clearing the history; the format's parser and
  both checks are of the whole body; and what differs after a missed input is not one place (a
  shot it fired is in the bullets, the hits and the other players). A new loader, format and
  check for a worse result than applying the input.
- *More copies in each datagram*: section 2.
- *A longer reach for late inputs*: it is what the bound forbids.

## 6. Resyncs done again [log, rec]

In the 250 episodes the server started 93 further generations before the first one's world was
taken, and on revision 91, 26 of 114 resyncs came within 6 s of the game's last one. On the
evening with a log (203 resyncs, 122 syncs done again), the reasons the server gave:

| reason | count |
|---|---|
| its world was not loaded 1200 ms after the snapshot's time (`RESYNC_LOAD_BY_MS`) | 66 |
| a player has 26 and more inputs after the snapshot, the game keeps 27 (`INPUT_RING_SAFE`) | 43 |
| answers to its own inputs, held while it loaded, were past its history by then | 9 |
| the snapshot did not arrive | 4 |

- **The first two rules, 109 of 122, are for stores the game no longer has.** A game replayed a
  loaded world wrong once it held more than 27 input events since the snapshot (1.35 s of ticks,
  less with shots), and the server made a new world rather than send one that would not take.
  Since revision 91 a game keeps 128 inputs a place and 512 events (patch 318). On that revision
  loads acked 1200 to 1599 ms after their snapshot were followed by another resync in 3 of 17,
  those at 800 to 1199 ms in 35 of 126: late loads now take as well as early ones (small
  numbers). The rules should follow the stores: 512 events across the match and 128 for a place.
- The third goes with step 1 (the answers' reach is the history's).
- **What is left of d1** (5 on revision 91) are a line still bad when the world arrives: the
  classes a and b again, which steps 1 and 2 take. The resync's clock margin (`resync_clock_margin.md`)
  was not looked into here.

## 7. How long a game is wrong before it is resynced [code, rec]

- A report is judged when it is 2.5 s old (`hash_settle_ms`), so that the majority for its tick
  is known; then the game must be wrong for 1 s of its own reports
  (`divergence_confirm_ms`) or 3 s; then the interval since its last resync applies (15 s, 5 s
  after a resync that took). That is 3.5 s after the first wrong tick at the least.
- After a missed relay the server acts on the first report against a final majority (more than
  half of the games named one hash: `match.md` section 38), about 0.6 s after the tick.
- Measured: 2.6 s at the median, 9.7 s at the 90th percentile.
- **The settle wait can go where a final majority exists**: it adds nothing once more than half
  of the games agree. That is about 1.9 s less of a wrong world for every resync of a match of
  three and more. **The confirm wait must stay**: with steps 1 and 2 a game that takes a late
  correction is wrong for up to half a second of ticks and then right, and resyncing it would
  undo the gain. Ties (two games) keep the settle wait. Not built.

## 8. Versions

- **Step 1.** Nothing on the wire changes and no world differs: a game with 21 states computes
  what one with 11 does. The two parts can ship apart. A game with 21 states under today's server
  already takes the answers that server sends (they are sent for 450 ms and land up to 600 ms
  after the tick). A game with 11 states under the new server refuses a late answer as today;
  the only difference is that an answer never acked counts as lost up to half a second later.
- **Step 2.** The server's part needs every game of the match to have the executable's part: a
  game without it moves a relay that comes after its horizon, while the server would count that
  relay as delivered in time and act on the disagreement by the slow rule only. The executable's
  part alone is safe under today's server. One client revision is supported at a time, so they
  ship in one release, the server's part not before.
- Neither changes what a match computes when every input lands where the server put it: no row
  in `simulation_changes.tsv`.

## 9. Not established

- That class a2's relays were lost and not merely unacked: reasoned from the first wrong tick
  being the unacked relays' tick.
- What a kill feed or a hit marker shows when a correction older than the horizon takes back an
  event already shown as final (the game shows it final at 500 ms). Today that case ends in a
  resync, which also changes the world under the feed.
- The memory at a full match's peak with 21 states (section 3).
- A match played with either step.
