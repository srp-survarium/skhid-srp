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

**The game's guard, read in the executable.** The 0xE5 handler
(`process_set_time_request` 0x27B570) ends by storing, in the network
client at +0x18, one more than the time of the newest event that holds an
input of the local player (0x27B75B..0x27B761; the time comes from
0x2D3780, which walks the core's event list from its newest end, +8, by
+0x1B8 to the first event whose record of the local place, 20 bytes a
place, has the input bits 0xC, and returns that event's time, +0x1BC; the
list's order is `insert_impl`'s, 0x2D122D..0x2D1248). `game_world::tick`
makes no local input while the frame's time is under that value
(0x1F78B5..0x1F78C1: `cmp [client+0x18], time; ja` past the call of
`change_local_input` 0x1EEDE0).

So a clock put back by some ms makes no input at or before the game's
newest own one, as long as that input's event is still in the list. The
list holds the latest events of all places together (27, `client_patch.md`
3.138; not read again here): in a full match about 120 ms of them, in a
small one a second. An own input of the last 80 ms is in it, and one that
has left it is older than the put-back and cannot be crossed. The margin
is 20 ms at least and the resyncs this rule puts back more than before
needed under 100 ms, so they are put back by under 80 ms: covered. The
put-backs of 100 ms and more (a 0xE5 that arrived that late, 1 % of
resyncs) are not covered by the guard in a full match, with this margin
or with the 100 ms before it; that is the failure seen live on 2026-10-14
with put-backs of 250 ms.

**Tests.** `a_resync_margin_is_the_spread_of_the_lines_round_trips`,
`a_resync_puts_a_steady_lines_clock_its_margin_ahead_once` (units);
`a_resync_on_a_steady_line_puts_its_clock_a_little_ahead` and
`a_resync_on_an_uneven_line_puts_its_clock_further_ahead` (scripted
matches: the clock is never put back, the 0xE7s after the resync walk back
35 ms at most on a steady line). Not played in a game.

**A resync after a clock that needed no correction.** The bound of the
0xE5s before (`AssignedClock`) stood until the next non-zero 0xE7. A game
whose clock was right after its entry or its last resync got none, so its
next resync went by the old bound and the measured clock with no margin at
all: in 49 of the 1,257 recorded resyncs the 0xE5 was within 15 ms of the
measured clock, 10 of those put the clock back (20 %, against 1 % with the
margin), and 13 were followed by another resync within 6 s (27 %, against
17 % of all). The bound is for the copies and retries of one sync. Now a
clock measured twice since its last sync or correction, with no correction
called for, drops it (`correct_clock`): the next resync is a first
assignment, with the line's margin. A resync done again before that (within
about two seconds) still goes by the bound, so margins do not add up. By
the margin's own model those 4 % of resyncs go from 20 % put back to about
2 %, for a clock left 25 ms ahead at the median. Tests:
`a_clock_measured_right_makes_the_next_resync_a_first_assignment`, and the
two scripted resyncs above no longer force a correction first.

**Not changed.** A game that enters a running match starts its clock at its
snapshot and 350 ms (`SYNC_LEAD_MS`), behind the match clock by the
snapshot's age less that: in the same recordings 5.3 entries a game-hour
are followed by a 0xE7 of +277 ms at the median (393 at 90 %), 0.9 to 1.3 s
at 1.3 of the game's speed. That is the larger part of the long corrections
after a clock set, and another rule's.
