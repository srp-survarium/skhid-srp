# Preserve assigned clocks across resync retries

A resync initially puts the client ahead of its measured clock by a 100 ms
safety margin. Previously only an answered E5 assignment established the
separate `clock_given` baseline. After a timeout, sending the world updated
the lag estimate to include the assigned lead. Retrying without an answer
then added the margin again. Repeated retries could walk the clock forward
by another 100 ms each time.

`AssignedClock` owns the baseline as `Unknown` or `Bound`. Every successfully
queued E5 records the maximum projected assignment. Retries and delayed
answers do not discard or lower it. A new E7 clock correction invalidates
it. Failed sends cannot manufacture an assignment. The existing same-datagram
E7-stop/E5 ordering is preserved.

Queue time intentionally bounds delivery time from below. If an assignment
S queued at Q reaches the client at R >= Q, its uncorrected clock at N is
S + N - R, at most S + N - Q. Keeping the maximum projected assignment also
handles reordered copies. Clock selection still respects the newest own
input plus its margin and the measured client clock.

The production `begin_timing` -> `send_sync` -> `redo_sync` regression
produced leads 347, 447, 547, 647 and 747 ms before the repair. With the
repair all five remain 347 ms. A second test covers newer own inputs,
delayed answers to lower assignments, clock-correction invalidation and
sending after disconnection. These tests use constructed server states;
they prove the retry mechanism, not a complete historical match replay.

Review regressions also pass the three queued E5 payloads through the client
clock/generation model in all six arrival orders, with delivery delays and no
replies. The projected assignment stays above each possible client clock and
the next retry adds no extra margin. Failed sends are checked with an existing
bound and a full reply history, both for an ordinary E5 and one joined with
E7-stop: neither the bound nor a reply-history entry changes.

This server-only change does not alter packet formats or the client binary.
The independent transmission-timing fix addresses queue-inflated RTT; it
is not required for this retry regression to pass.

# The margin is the line's own (2026-12-11)

The first assignment of a resync put the clock 100 ms past its measured
clock, for every line. The game then walks that back: the next 0xE7 is of
about -100 ms, which the game takes at 0.7 of its speed for a third of a
second (`match.md` section 29). After every resync the whole world, the
player's own movement included, ran slow for that long.

**What the margin is for.** The measured clock is the match clock, half the
last round trip (the way of the 0xE5) and the lag the pings showed. The
game's own clock when it takes the 0xE5 is further on by:

- what that 0xE5 took longer than half the last round trip;
- the frame its game held it before reading it;
- what the lag estimate was off (a lag under `CLOCK_TOLERANCE_MS`, 10 ms, is
  never corrected).

A 0xE5 below that clock puts the game back, and a game put back made inputs
again for ticks it had sent (`match.md` section 30). The margin has to cover
those three and nothing else.

**What recorded resyncs needed.** From recordings of live matches (281
game-hours, 1,257 resyncs of games that play, 1,078 of them a first
assignment with the margin): the clock offset of each game before the
resync and after it, read from the pings as the server reads them, gives how
far the 0xE5 put the clock forward; 100 ms less that is the margin the
resync needed.

| | needed margin, ms |
|---|---|
| median | 1.5 |
| 90 % | 9.5 |
| 95 % | 17.5 |
| 99 % | 101.5 |

The 1 % past 100 ms are 0xE5s that arrived 100 to 900 ms late (the resync
often follows a stall of the line): no margin of this size covers them, and
they are put back today as well.

**The rule** (`resync_clock_margin`, game.rs): 20 ms, and half of what a slow
round trip of the line (the 90th percentile of its last 32) takes longer than
its shortest; 100 ms at most, and 100 ms for a line with fewer than 8 round
trips measured. The newest own input seen gets the same margin.

**Model on the same resyncs** (each rule's margin against what the resync
needed; a clock left under 10 ms ahead gets no 0xE7):

| | 100 ms for every line | the line's own |
|---|---|---|
| margin, median | 100 ms | 26 ms |
| clock left ahead, median / 90 % | 98 / 116 ms | 25 / 72 ms |
| slow motion after the resync, median / 90 % | 328 / 388 ms | 83 / 238 ms |
| resyncs followed by 150 ms or more of slow motion | 99 % | 17 % |
| clock put back | 1.0 % | 2.3 % |

A constant of 30 ms gives 97 / 160 ms and puts 3.2 % back; 40 ms gives
128 / 192 ms and 2.4 %. The spread term is what keeps an uneven line at the
old margin.

**The 1.3 % more put back.** In the recordings a resync is followed by
another within 6 s in 17 % of all cases, in 1 of the 11 that were put back
with the 100 ms margin, and in 8 of the 47 that needed more than 20 ms: no
sign that a clock put back by some ms fails its resync.

**Open.** The guard the game stores at a 0xE5 (no own input at or before its
newest one, `match.md` section 30; the handler is
`network_client::process_set_time_request` 0x27B570) was not read in the
executable: neither its address nor what it does when the clock is put back
by less than a tick is established. By the note's description it covers
exactly that case (the game makes no input until its clock has passed its
newest own one, and a put-back of some ms crosses one own input at most);
the live failure it did not cover was a put-back of 250 ms and more, before
the server stopped doing that. So the 2.3 % are safe by the note's reading
and by the recordings, not by a reading of the code.

**Tests.** `a_resync_margin_is_the_spread_of_the_lines_round_trips`,
`a_resync_puts_a_steady_lines_clock_its_margin_ahead_once` (units);
`a_resync_on_a_steady_line_puts_its_clock_a_little_ahead` and
`a_resync_on_an_uneven_line_puts_its_clock_further_ahead` (scripted
matches: the clock is never put back, the 0xE7s after the resync walk back
35 ms at most on a steady line). Not played in a game.

**Not changed.** A resync of a game that got no 0xE7 since its last 0xE5
goes by that 0xE5's bound (`AssignedClock`) and its measured clock, with no
margin, as before: in 49 of the 1,257 recorded resyncs the 0xE5 was within
15 ms of the measured clock, and 10 of those put the clock back (2 by more
than 10 ms). The scripted tests force a correction first for that reason.

A game that enters a running match starts its clock at its
snapshot and 350 ms (`SYNC_LEAD_MS`), behind the match clock by the
snapshot's age less that: in the same recordings 5.3 entries a game-hour
are followed by a 0xE7 of +277 ms at the median (393 at 90 %), 0.9 to 1.3 s
at 1.3 of the game's speed. That is the larger part of the long corrections
after a clock set, and another rule's.
