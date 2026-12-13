# Other players' bodies that jump: the animation is per frame, the correction is not

The owner, 2026-12-10: "there is problems with animations right now, it seems like they are not smoothed at all
and go from tick to tick". Measured the same day on replays of live matches of revisions 78, 80, 85, 88 and 90
with a diagnostic build (not in the tree) that wrote, at every draw of every player, the frame's time, the
player's time, the animation tree's time, the root transform, the eye, the held weapon's transform and every
bone matrix as drawn. Virtual addresses, image base 0x10000; names in `tools/re-kit/v026g`.

## The answer

Nothing in the animation path steps at the 50 ms tick. A body that goes "from tick to tick" is another
player's input arriving late: until it arrives the game predicts "no turn, the same keys", and when it arrives
the game rolls back and the body jumps to the corrected state. In a live match every input of another player
is late, so this is what players see all the time; it is the stock lockstep with rollback, the same in
revisions 88 and 90, and worst on a change of direction or a fast flick.

## What moves every frame (no latency)

Revision 90, other players, a replay with every input on time, about 135 frames a second. "In" is the median
change per ms inside a tick, "at" the median at a tick crossing: equal values mean the quantity moves every
frame in proportion to the frame's time.

| state | animation tree time | root position | root yaw | drawn body heading | head, hand, foot, weapon |
|---|---|---|---|---|---|
| all | +1 ms per ms, every frame | per frame | only at ticks | per frame | per frame |
| run | | in 0.42 / at 0.42 cm/ms | | in 0.030 / at 0.029 deg/ms | head in 0.42 / at 0.42 cm/ms |
| sprint | | 0.56 / 0.56 cm/ms | | 0.053 / 0.053 deg/ms | equal |
| turning on the spot | | | in 0 / at 0.97 deg/ms | 0.114 / 0.116 deg/ms | head 0.03 / 0.05 cm/ms |

- At 50 to 70 frames a second the picture is the same (run 0.41 / 0.38 cm/ms, sprint 0.54 / 0.54).
- The root yaw steps at ticks in the stock game: an input's turn is applied once, at its time
  (`turning_and_jumps.md`). Since patch 266 (revision 79) the drawn heading is made continuous on top of it;
  revision 78 stepped the drawn heading at ticks (105 heading jumps over 10 degrees per player per minute while
  turning on the spot, against 0 to 0.7 since).
- One's own first-person view, followed in a replay: the eye, the hands, the weapon and the root yaw move
  every frame.
- Crouching, aiming and reloading were not told apart (the trace had no key state); their frames are in the
  totals.

The path, each frame:

- `game_world::tick` 0x1F77E0 calls `game_world_core::move` (the call at 0x1F7C37), which loads the newest
  kept tick (0x2D3568..0x2D357A, the deserialize 0x2D2770) and steps it to the frame's time (`tick_events`
  0x2D21E0, the call at 0x2D3595).
- `base_player::tick` 0x2DAA60 calls `tick_animations` 0x2D8EE0 (at 0x2DAADB), which runs
  `animation_player::tick` 0x3917D0 to the earlier of the tree's next event (0x392300) and the target, in
  whole ms.
- `player::mt_draw` 0x2474A0 does not tick a living player: it evaluates the bones from that animation player
  through the held item's vtable +44h (0x24768B..0x2476AB), then `update_skeleton` 0x22490.

The tree's time equals the frame's time on every frame: no cache keyed by the tick, no restore that loses the
partial step, no "first play of a tick" gate.

## What jumps (late inputs)

With every input applied 50 to 150 ms late through the game's own rollback path (`SKHID_FORCED_ROLLBACK=150`,
patch 292; from revision 85), per player per minute:

| run | head jumps over 10 cm | heading jumps over 10 degrees |
|---|---|---|
| revisions 80 to 90, every input on time | 1 to 19 | 0 to 0.7 |
| revision 90, late inputs, a 4-player match | 57 | 34 |
| revision 90, late inputs, a 16-player match | 75 | 46 |
| revision 88, late inputs | 49 | 32 |

At a tick crossing the departure from smooth motion is 16 to 22 cm for the head and 11.5 to 13.4 degrees for
the heading at the 99th percentile; the largest single frames were 84 cm and 53 degrees. One example: a
63 degree flick arrives late, the drawn shoulders jump 32 degrees in one 10 ms frame, then ease the rest.

Why:

- A remote player's turn is applied once, at its input's time. When the input arrives (one a tick for a
  player who turns or moves), `move` rolls back (the load at 0x2D2FF0) and plays the ticks again, and the body
  is where the corrected ticks put it.
- The turn easing of patch 266 (`observer_turn.rs`, `History::residual`) eases by game time and is over 50 ms
  after the input's time, so an input 50 ms or more late leaves the drawn heading within 3 to 9 degrees of the
  final one at once.
- A reversal of a strafe is mispredicted by about the speed times the latency.

## Drawn and hit

In one game at one moment the drawn body and the tested body are the same world and the same turn correction.
A shot is decided again after a rollback, against the corrected state, which differs from what the shooter saw
by the correction itself. (The hit test uses the pose of the tick's end, moved back by the player's move for a
bullet that crosses inside the tick; it does not interpolate the pose between ticks.)

## What could be done

| option | effect | cost |
|---|---|---|
| Lower the input's latency (send a key change at once, stamped with its tick; `resync_clock_margin.md`; `peer_prediction.md`) | smaller corrections; drawn stays equal to hit | a sender change, the simulation unchanged |
| Predict a missing input better (repeat the last turn rate, keep the last keys) | smaller corrections on steady turns | worse at reversals; predicted ticks change with their sounds, markers and feed lines; a design of its own |
| Smooth the correction in the drawing only | looks smooth | the body is drawn where the hit test does not find it for 50 to 100 ms: against the rule that the drawn body is the tested body |
| Ease late turns in the shared turn correction, by when this game got the input | | not the same in every game, so hits would differ between games: not possible except as drawing only |
| Show other players from their confirmed places (the confirmed-view trial, #3473) | no rollback of what is shown; its own overshoot at reversals | the trial |

Nothing was built for this note. Not measured: a live match (only replays with forced late inputs), native
Windows.
