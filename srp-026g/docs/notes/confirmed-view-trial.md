# The confirmed-view trial: others drawn where the world has confirmed them, hits tested there

The owner, 2026-12-10: try 0.69's design "in one future revision to see how it feels for
players". This note is the trial's design and its shared rules. It builds on
`pixel_correct_shooting_069.md` (0.69's mechanism and the backport ranking),
`subtick_bullet_hits.md` (patch 103, on main) and the unmerged patch 105 (PR #1291, branch
`feat/delayed-draw-rewind`, `past_poses.md` there), whose rules it reuses.

Status: the shared rules (`crates/rewind`) are implemented and host-tested. Nothing in a
game uses them yet: no exe patch, no server switch, no world or message change. Not played,
not released.

## What a player notices in a trial match

- Other players are shown from places the world has confirmed. How far forward of such a
  place is the match's number (the forward share): at 0 they stand where they stood a
  moment ago, at 100 where they are now if they went on as they did then.
- A shot is tested against the target where the shooter's game showed him. The hit he sees
  is the hit every game computes, and the target's late move does not take it away.
- The cost at a forward share of 0: a target can be hit for up to the drawn age longer
  after he reached cover on his own screen. At 100: he can be hit a few centimetres from
  where he was, when he changed direction inside that age.
- His own player, and the one the camera follows when he spectates, are at the present.

## The display policy, measured

The owner, 2026-12-10: "135 ms sounds too much for competitive shooter", and "as close to
reality as possible, for some that might mean interpolation into the future, for others it
might mean showing in past". Measured on 8 recorded matches (96,557 frames a ping class,
both players at that round trip): the shown place against the target's true place at that
moment, in cm. The places are the bots' movement model (held keys, the 0.3 s speed blend,
turns; no walls, jumps or hits), so a runner stopped by a wall is not in these numbers.

| Shown | 20 ms | 40 ms | 60 ms | 100 ms |
|---|---|---|---|---|
| Today: predicted, snapped (mean / p90 / p99) | 0.3 / 0.7 / 3.4 | 0.5 / 1.5 / 5.8 | 1.0 / 2.8 / 10.1 | 2.1 / 6.5 / 19.7 |
| Forward by the whole age, from the ring (age 60 / 75 / 90 / 135) | 0.9 / 2.4 / 5.7 | 1.5 / 4.0 / 9.5 | 2.3 / 5.8 / 13.2 | 4.7 / 11.9 / 25.8 |
| The confirmed past, the same ages | 18 / 30 / 30 | 23 / 38 / 38 | 27 / 45 / 45 | 41 / 68 / 68 |
| 0.69's rule on a 50 ms tick (age 100 / 150 / 150 / 200) | 30 / 50 / 50 | 45 / 75 / 75 | 45 / 75 / 75 | 60 / 100 / 100 |

- Forward is 10 to 20 times closer than any past view, also in the 250 ms after a change
  of the movement keys (40 ms: 2.7 cm mean against 21): a change moves a body only a few
  centimetres in its first 100 ms.
- Switching between forward and past by how steady a target is was worse than always
  forward (12 cm mean at 40 ms, and the switch is itself a jump of 19 to 40 cm).
- An input is known to another game its sender's and receiver's one-way latencies and
  about 16 ms after its time (27 ms at p90, 49 at p99). The ages above keep the confirmed
  place final in over 99 % of frames. Patch 105's 135 ms was the latest player's p90 with
  its margins, one age for everyone.
- Recommended, pending the owner: forward share 100, the age each game declares, cap 150.
  The ring rule needs no simulation of the other player, which is what the saving below
  needs to show him near the present.

## Two results, one after the other

| | Feel | Saving |
|---|---|---|
| What | Others drawn at a confirmed past place; hits rewound to it | Other players not simulated past the confirmed time |
| Changes what a match computes | Yes, in a trial match | No: the kept ticks are the same full ticks |
| Needs the other | No | Yes: a player not simulated past a time can only be shown there |
| Size | M-L (patch 105 brought to main) | XL |

The first trial revision is the feel alone. The saving follows only if the feel is kept.

## The saving: what is left to simulate for another player

Design only; nothing is built. With the forward share a player is placed by the ring, so
past the confirmed time nothing of him has to be simulated to show him or to test a shot at
him. In a step past that time (a frame's partial step, a re-run from the confirmed time to
now), whose state is thrown away:

| For another player | Past the confirmed time |
|---|---|
| His tick list (animation, stamina, weapon, effects, our hooks on them) | not run |
| His character controller's step | not run; his body stands at the shown place |
| His block of a world capture and of a load | skipped (a history item has a fixed block a place) |
| His pose on screen | his confirmed pose; between two confirmed ticks it stands still unless the draw samples his animation on its own (open) |
| Bullets, grenades, world objects, rules, the own player | as today |

The kept ticks do not change: when the confirmed time moves on a tick, that tick is run for
every player from its complete capture, as today. So the saving changes nothing a match
computes, and its proof is a replay's hashes with it on and off.

The prize, from the measured costs of a 16-place replay at 60 fps (a partial step 1.6 ms,
a whole tick 3.0 ms, a re-run tick 2.1 ms, a load 0.79 ms, a capture 0.25 ms) and a live
match's 100 re-run ticks a second; milliseconds of the logic thread a second, an estimate:

| Part | Today | With rollback pacing | With the saving |
|---|---|---|---|
| The frame's partial step | 108 | 108 | 16 |
| Whole ticks, every player | 54 | 54 | 60 |
| Re-run ticks | 214 | 107 | 25 (the own player only) |
| Loads | 47 | 47 | 22 |
| Captures | 35 | 20 | 8 |
| Sum | 458 | 336 | 131 |

The partial step and the loads grow with the frame rate, so the saving is larger above
60 fps. It reaches a player's frame rate only where the logic thread limits it.

## The confirmed bound

A game's own estimate, declared into the world, as 0.69's `ping_input` is:

- Each game measures how late the others' inputs reach it and declares the age it draws them
  at, in the byte of a kit choice (0xDE, relayed as 0xF3). The byte is `3 + level`, 3..=13:
  15 ms levels from 0 to 150 ms, one age for every other player. 0..=2 are the kits, 0x80 is
  patch 180's Dead Man's Switch; every other byte is nobody's (`rewind::Choice`).
- A game sends its age at a grid time, as patch 180 sends its switch: the wire carries a kit
  choice's time as a tick, so only a grid time is the same in the sender's game and the
  others'. This game's kit choices never share a wire tick (patch 180's rule); the age goes
  through the same queue.
- The declared age is world state. A shot is tested `crossing - age` back, the age its
  shooter had in force when it was fired, no further back than the match's cap.
- No new message and no per-tick protocol. A server "inputs complete up to T" message or
  0.69's per-tick updates would shorten the age and close the gap below; they are later work.

Patch 105's estimator declared one age for every target, the latest player's: on 60
recorded matches a mean 135 ms (`past_poses.md`). Under a forward share the age costs
little (4.7 cm instead of 1.5 at 40 ms pings), so one age is enough for the first trial.

## Drawn body against hit test

- **Place: equal.** The draw (`now - age`) and the test (`crossing - age`) place a target
  with one function over the ring of his last four grid places and the match's forward
  share (`rewind::Path::shown_back`), so there is no error between ticks.
- **Late inputs.** When a target's input arrives after the age (under 1 % of frames at the
  ages above), the ring's place then was a prediction and the hit is tested at its final
  one: usually within 1 cm, 10 to 14 cm at p90.
- **Pose.** The rule moves the body, it does not pose it. The drawn bones are the
  predicted present pose; the tested bones are the pose at the bullet's grid step. They
  differ by up to one tick of animation, and by any turn or crouch of the target's last
  `age` ms. The yaw of that time is in the world already (the observer turn's history,
  `srp-validate/src/world/turn.rs`): the exe patch takes it from there.
- **Walls.** A forward share shows a runner who is stopped dead up to his speed times the
  age past where he stopped, for one age. Not measured; the trial counts it in the game.

## The switch

- A match plays the trial when its static info has the entry `{13, 2, cap ms, forward %}` in
  srp's block (`rewind::View`: cap 1..=150, forward share 0..=100). The server writes it;
  without it the match is today's. Both numbers are tuned by the server, a match at a time.
- **Off is byte-identical.** Without the entry the exe writes no record, sends no
  declaration and rewinds nothing: worlds, hashes and replays of such a match are unchanged.
  So the exe part can ship dormant, and turning the trial off is a server setting.
- `simulation_changes.tsv` gets its row at the release that first turns the trial on for
  public matches: until then no existing match computes anything else.
- Bots declare nothing: their shots are today's.

## What is in a world

In a trial match every player's state carries the record (`rewind::Record`: the ring and the
declared age; its 73 bytes in the crate's documentation). It is in every history item, the
hash and an uploaded world, so a late joiner or a resynced game holds it from its first tick.

**The framing.** The block is 74 bytes: the tag 0x57, then the record's 73. No length prefix
(the size is fixed; another version is another tag). It comes first of the blocks our patches
add to a player's state:

```text
 ...                                  base_player::serialize's own fields
 bool  m_respawn_disabled             the last native field (0x00 or 0xFF)
 74    0x57, rewind::Record           every state of a trial match; none in any other
 var   the observer turn's record     optional (its first byte 0x54, 0x55 or 0x56)
 32    patch 78's carry snapshot      its first byte the version, 2
 11    patch 206's second sights      optional
 5     the last shared Spring move    optional (its last byte 0x53)
```

- Read forward, the byte after `m_respawn_disabled` says what follows: 0x57 this block,
  0x54..=0x56 the turn's record, 2 the carry. So a reader that does not know the match's rule
  can still find it, and the blocks after it keep their lengths and their own rules (the
  two optional ones at the end are told apart by what is left, which this block does not
  change).
- Whether it may be there is the match's rule: required in every player's state when the
  static info has the entry `{13, 2, cap, forward}`, refused when it has not. The check knows
  the match as it knows its mode.
- The exe writes it at `carry.save` and reads it at `carry.load` before the turn's record
  (hook order -2; the turn's is -1, the carry's 0), for the dead as for the living (a dead
  player's ring keeps his last life's roots, which no path uses).
- The record's times are checked against the world's (`Record::decode`'s `now`): the time
  of the history item the state is in.

The exe patch that writes it adds its view to `srp-validate` in the same PR, with the kit
byte's domain (`rewind::Choice`) and the static-info entry.

## What the trial counts

A game counts them in a match that plays the trial while its hit registration is recorded (patch
286: the player ticked the launcher's "Measure performance"), and tells them in the hit report's
trial block (`srp_validate::hit_report::confirmed`, tag 1, 254 bytes of the block's 255; the exe's
`confirmed_view/counts.rs`): cumulative, a minute and the close, one line a player in
`logs/hits.log`. `release/perf-table <perf.log> --hits <hits.log>` makes the tables: by match and by
player, the player shooting and the player hit apart, and matches that play the trial against those
that do not. Every count is a game's own: of what it showed and of shots its own player fired or
took. In any other match nothing here is counted and the block is "none".

- **The age shown.** The seconds this game showed the others at each age level (0, 15, .. 150 ms:
  the age its player has in force, the watched player's while he spectates), from the frames' time.
  A match whose seconds are all at 0 did not exercise the trial (bots alone: nothing is declared).
- **Shown against final.** Once a grid tick G for each other living player: the place this game
  drew him at in its first frame at or after G, against where he finally was at that frame's time
  (between his final roots of G and G + 50; a root is final once the world's event horizon has
  passed it, so a tick is judged 550 ms later). Over the level (the horizontal distance): ticks by
  mm to 50, 100, 200, 400 and over, with the sum, and the greatest of all. Kept apart by what he
  finally did in the 200 ms to G: a jump or fall (over 1.5 m/s up or down in a tick), a reversal
  (his horizontal velocity turned by over 120 degrees, above 1.5 m/s before and after), an abrupt
  stop (over 2.5 m/s lost from one tick to the next), a crouch change (his controller's crouch
  changed in the 150 ms to G: his head's height is not placed by the ring), and the rest, told in
  that order.
- **Shown under the final place.** The same ticks, by how far under his final feet he was drawn:
  over 10 to 20, to 40 and over 40 cm (a body that has landed and is still shown falling).
- **Shown from a place that later moved.** The same ticks, counted when one of the two ring roots
  the draw lay between was written again 1 cm or more elsewhere by a later simulation of its step
  (a late input), with the cm it moved.
- **Steps of a drawn place.** Every frame for each drawn player: how far his drawn place went
  beyond smooth motion since the frame before, counted over 3 to 5, over 5 to 10 and over 10 cm.
  Smooth is any velocity between the frames' before and after: a stop, a start or a turn is no
  step, a place that jumps is its jump. By what happened in the frame: a late input moved a root
  the draw lies on, the shown age changed, the shown time crossed a ring knot, any other. Told a
  minute of a drawn player (the ticks are his time on screen).
- **Rewound hits.** Each kept hit of a bullet on a player tested at an age over 0, where this
  game's player is the shooter or the target, each side counted apart, once the world past the
  horizon has it (a shotgun's pellets of one ms are one): by the level of the age applied (the
  declared one as the match's rule applies it: its cap, a limit, a floor), with the sum of the
  ages the shooters had declared; by the mm from the place tested to where the target stood when the bullet crossed
  him (patch 103's place: the same bins, the sum); how many were behind cover (the level, its
  leaves let through, stood between the bullet's ray's start and the struck point of his body
  there, a quarter metre before it); and the same three for the hits whose target's own declared
  age was 30 ms or more under his shooter's.
- **Markers, kills and trades.** The hit report's own counts, in every recorded match: markers
  with no confirmed hit, confirmed hits with no marker, the player's kept kills and deaths, and
  the deaths within 100 ms of his own kill of his killer (both died).

Counted otherwise than first written here, and why:

- The final place is the one at the frame's own time, not the root of G: at 5 m/s a frame 10 ms
  into the tick is 5 cm from the root before anything is wrong.
- A rewound hit's distance is from where the target stood when the bullet crossed him, not from
  his feet at the grid step: that step's own move (up to 25 cm) is patch 103's, the same in a match
  without the trial. Cover is tested to the struck point of his body there, not to his middle: a
  head over a wall is hit with the middle behind it in any match.
- The ticks shown under the final place are ticks' first frames, not every frame: a frame's final
  place is known 550 ms later, and keeping every frame's draw of 19 players until then is a table
  the arena has no room for. A tick is 50 ms; a landing's sink lasts an age.
- For the block's room: no 2 cm bin, one greatest for all classes, no count of ticks shown over
  the final place, no count of frames, the declared ages as a sum.

## Parts

| Part | State |
|---|---|
| Rules: `crates/rewind` (view, ring, kit byte, declared age, record, path) | implemented, host-tested |
| Exe patch 324 (`confirmed_view.rs`): record, ring and age at a step's end, the draw, the hit in patch 103's test, the estimator, the age sent through patch 180's queue | implemented; host-tested (its own tests); native code run in Unicorn (`check_subtick_hits_026g.py`: 27 cases of a trial match and of a match without the entry; `check_world_roundtrip_026g.py`: the block before every kind of tail); not run in a game |
| Checks: record view, kit byte, static-info entry in `srp-validate` | another PR |
| Server: the switch (off by default), the entry, bots' world reader | another PR |
| Measurement: the trial's counters in the hit report (`hit_report::confirmed`, `confirmed_view/counts.rs`), the server's line, `release/perf-table --hits` | implemented, host-tested (the counting, the block's parse and every refusal, the line, the tables); not run in a game: the level ray of a hit behind cover and the crouch read have run nowhere |
| Saving: remote players simulated only to the confirmed time | design only |

### What patch 324 does not do yet

- **The pose is not rewound**, neither turn nor crouch: the bones tested are the grid
  step's, as patch 103 has them (with the observer turn's sampling between the step's ends,
  unchanged). The turn's own history is another lane's to keep or drop; this patch builds
  nothing on it.
- **Rollback pacing.** A postponed re-run leaves the ring's newest places up to 50 ms stale,
  so with pacing on a game must declare 50 ms more; the estimator does not know pacing yet
  (the two patches are not on one branch).
- **Per-target ages.** One age for every other player.

## Open with the owner

Built on these until he answers; each is one constant or one server setting to change:
feel first; a private-room option as the first switch; forward share 100; cap 150 ms; no
`simulation_changes.tsv` row while off is byte-identical; bots keep today's hits; yaw from
the turn history, crouches of the last `age` ms not rewound.
