# The confirmed-view trial: others drawn where the world has confirmed them, hits tested there

The owner, 2026-12-10: try 0.69's design "in one future revision to see how it feels for
players". This note is the trial's design and its shared rules. It builds on
`pixel_correct_shooting_069.md` (0.69's mechanism and the backport ranking),
`subtick_bullet_hits.md` (patch 103, on main) and the closed patch 105 (PR #1291,
`past_poses.md` there), whose rules it reuses.

Status: closed unmerged on 2026-12-13 and kept as the design. Its four PRs are closed and
their code is readable on their pages: #3473 (the rules, `crates/rewind`), #3482 (the
server's switch), #3484 (exe patch 324) and #3508 (the checks). The later work this note
describes (the pairs' ages, the rule of 2026-12-11) was never pushed. "Parts" below says how
far each part got. Nothing of it is in a game.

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
- Recommended, and the owner's answer "let's try it": forward share 100, an age for each
  pair of players, cap 150.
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

## The ages: the server's

How old a place two players' games show and test each other at is the pair's **age**: one
number for the two of them, the same both ways. The match server assigns it; no game says
its own (`servers/match-server/src/v026g/ages.rs`).

- **What it is made of.** The server's own pings of the two games, nothing a game reports:

  ```text
   age(A, B) = (usual round trip of A + usual round trip of B) / 2   the input's two ways
             + 30 ms                                                 the server's gather, a frame, the rest
             + 1.5 x (spread of A + spread of B)                     their slow inputs
   rounded up to a level (0, 15, .. 150 ms), no more than the match's cap
  ```

  The usual round trip is the median of a game's last 32 pings (one a second), the spread
  half of their 90th percentile less the shortest. Measured on 10.2 M recorded inputs
  (`clocks_and_late_inputs.md`): beyond the two half round trips, how long the round trips
  are does not matter and how uneven they are does. One's input is at the other's game 32 ms
  after the two halves at the 94th percentile for two steady lines, 71 ms for two uneven
  ones; the rule covers that percentile for every such pair. For two players at 40 ms it
  gives 75 ms; 92 % of the games have a spread under 15 ms.
  - The two numbers are the server's setting, `SRP_CONFIRMED_VIEW_AGES=<margin> <factor>`:
    `30 1.5` by default, `40 2` covers the 98th percentile.
  - A game's first 8 pings: its longest round trip stands for the usual one, or the age
    would start too small.
  - What the pings do not see is not in it: a game's own frame stalls, and anything that
    delays its inputs apart from its pings. The games count how late inputs really came
    against the age they were shown at; the first live matches settle the two numbers.
- **Why the server's.** Two things at once. A game that declared its own age put one more
  input of its own into the lockstep, and a game's own inputs are what a frame over half a
  second loses (a stall then split a game that had pressed nothing). And an age a game says
  is an age it can raise: the server's is the same for both of a pair, from pings neither
  chooses.
- **How it travels.** A profile input of the pair's lower place whose byte names the other
  place and the level (`rewind::Choice::Pair`: 220 bytes from 3 on, stepping over 0x80,
  which is patch 180's Dead Man's Switch; 0..=2 are the kits). The server relays it (0xF3)
  to every game, the place's own too, stamped two ticks past its clock's, as a bot's kit
  choice is: it reaches a game before its tick, so nothing is predicted, taken back or
  replayed for it. A game that sends such a byte itself (0xDE) is refused it.
- **When it changes.** Slowly, or every body a pair shows would step with each slow ping
  that enters or leaves a game's 32. A pair's first age and an older one are relayed at
  once (an age under the lateness shows a body from a guess); a younger one only after
  every age the pair wanted for 10 s was younger, and then the oldest of those. A place
  gets at most one such input in 200 ms (its list holds 128, client patch 318).
- **In force from its tick.** At the end of the grid step to the input's time every game
  writes the level into the lower place's record. From then on it is the pair's age for
  every frame drawn and every hit tested, bullets already in flight too: the body a shooter
  sees when his bullet arrives is drawn with the age in force then. A change is one level
  (15 ms) at a time in practice, which is the most a bullet in flight across it is tested
  apart from what its shooter saw when he fired.
- **Who has none.** A pair with a bot (the server's bots' inputs are stamped ahead of the
  clock and reach a game before their tick), a game not in the world yet, a game the
  server has not pinged yet. Their age is 0, or the match's floor.
- **A game's own measurement** stays, for the log and the counts only: how late each other
  place's inputs reach it (the second latest of its last 16). The log says it beside the age
  a place is shown at when that changes: an age under the lateness is a place shown from a
  guess.
- Later: a game's own report, sent outside the lockstep, that the server may use only to
  lower a pair's age below this baseline (two players on a direct path). Not built.

## Where a target is shown

One function places a target for the draw and for the hit test (`rewind::Path::shown_back`),
over a path of his places: where he is now, in a bullet's step where the step began, then
his ring of the last six grid places.

- **The confirmed moment** is the pair's age before the moment looked at: `now - age` in a
  frame, `crossing - age` for a bullet (the crossing no earlier than its step's start).
- **Moved on** from his place then by the match's share of the age (`on` ms), with the speed
  he had there and that speed's change:

  ```text
   shown = place + on x v + on^2 / 2 x g
   v   his speed over the step before the moment's, to the moment's own step's: lerped across it
   g   that speed's change a ms, of the step before to the moment's own: lerped the same
  ```

  Both lerps end a step at what the next begins with, so the shown place has no jump at a
  grid time. The first draft moved him on at the moment's own step's speed alone and stepped
  once a tick whenever he sped up, slowed or turned: 246 steps over 3 cm a minute against
  today's 66, measured (the rule study, its R1 and R3s). It needs the two steps before the
  moment's: six roots where the draft kept four.
- **No further than he has been.** On each axis the shown place stays between the least and
  the most of his places from the confirmed moment to the moment looked at. A runner who
  stopped at a wall is shown at it, one who landed is shown on the floor, and nobody is
  shown ahead of where the world has him. It is the cheapest treatment of the walls and of
  the vertical axis there is (about twenty comparisons a target a frame, no ray against the
  level), deterministic, and it uses his newer places as a bound only.
- **What it steps** [model, final places, 60 fps; the crate's test]: the largest step a
  frame of the shown place apart from his own motion, cm, at an age of 75 / 135 ms:

  | Change | The first draft | This rule |
  |---|---|---|
  | A start from rest (3.5 m/s) | 3.9 / 7.8 | 1.9 / 3.5 |
  | A stop from a run | 3.9 / 7.8 | 0 / 0.9 |
  | A strafe reversal | 5.6 / 11.1 | 1.4 / 2.2 |
  | A run to a backpedal | 7.3 / 14.5 | 1.8 / 3.1 |
  | A stop from a sprint | 5.6 / 11.1 | 0 / 1.3 |
  | A turn at speed | - | 1.9 / 3.5 |
  | A one-tick tap (6 cm in all) | - | 2.8 / 5.8 |

  The tap is the worst left: his move is seen the age late and then at once.

### The vertical axis and walls: what was weighed

| Treatment | What it gives | A frame's cost |
|---|---|---|
| No forward move on the vertical | A jump is seen the age late; on stairs and slopes the feet sink or float by his climb over the age (37 cm at 5 m/s up 30 degrees, age 150) | none |
| The rule on all three axes, unbounded | A jump's arc is right in the air (it is a parabola); a landing sinks him up to his fall speed times the age under the floor for one age, a stop at a wall the same into it | none |
| **The same, bounded by where he has been** (built) | The arc in the air, the floor at a landing once a root has it (50 ms at most), the wall at a stop; a turn round a corner can cut the corner's very edge | about twenty comparisons a target |
| A sweep against the level's collision | The exact wall and floor | a capsule query a target a frame and one a tested bullet, from two threads; the engine's query is not reached from the draw's thread today |

## Drawn body against hit test

- **Place: equal.** The draw and the test place a target with the one function above, from
  the same ring, so there is no error between ticks.
- **Late inputs.** When a target's input arrives after the age, the ring's place then was a
  prediction and the hit is tested at its final one: usually within 1 cm, 10 to 14 cm at
  p90. The bound reads his newer places, which a late input moves too: when it binds, the
  drawn place follows the correction at once.
- **Pose.** The rule moves the body, it does not pose it. The drawn bones are the
  predicted present pose; the tested bones are the pose at the bullet's grid step. They
  differ by up to one tick of animation, and by any turn or crouch of the target's last
  `age` ms. The yaw of that time is in the world already (the observer turn's history,
  `srp-validate/src/world/turn.rs`): the exe patch takes it from there.

## The switch

- A match plays the trial when its static info has the entry `{13, 3, cap ms, forward %,
  floor ms}` in srp's block (`rewind::View`). The server writes it (`SRP_CONFIRMED_VIEW`);
  without it the match is today's. The numbers are the match's, tuned by the server a match
  at a time:
  - **cap** (1..=150): the most any applied age is;
  - **forward** (0..=100 %): how far on from his confirmed place a target is shown;
  - **floor** (0..=cap): the least any applied age is, whatever the pair's. For a test on
    short ways and against bots: in a local room a pair's age is 30 to 45 ms, and a pair
    with a bot has none, so without a floor such a match is today's.
- The age the games of a pair apply to each other (`rewind::Rule::applied`): the pair's
  level, capped, and no less than the floor. Every game reads it from the lower place's
  record.
- **Off is byte-identical.** Without the entry the exe writes no record and rewinds
  nothing, and the server relays no age: worlds, hashes and replays of such a match are
  unchanged.
  So the exe part can ship dormant, and turning the trial off is a server setting.
- `simulation_changes.tsv` gets its row at the release that first turns the trial on for
  public matches: until then no existing match computes anything else.
- A pair with a bot has no age: its shots are today's, or the floor's.

### How the server sets it

The lobby decides a match's view when it makes it, from one setting read at start,
`SRP_CONFIRMED_VIEW` (`servers/lobby-server/src/v026g/trial.rs`):

| Value | Matches made with the confirmed view |
|---|---|
| unset, empty or `off` | none |
| `rooms <cap ms> <forward %> [floor=<ms>] <name>[,<name>...]` | a private room's (with a PIN, with bots or both) whose owner is a named account |
| `everywhere <cap ms> <forward %> [floor=<ms>]` | every match |

`floor=<ms>` is the match's floor: `everywhere 150 100 floor=105` plays every pair at 105 ms
at the least, which is how the trial is felt in a local room or against bots.

A value srp cannot read stops it at start, saying what it expected. The room window has no
tick box for it yet: naming the accounts is its first form, which needs no movie change.
The match server writes the entry into the match's static info (`static_info::
SRPX_CONFIRMED_VIEW`), the same in a late joiner's 0xE4 and so in its recording and replay;
the log's line of the match made ends `, confirmed view (cap 150 ms, forward 100 %, floor 0
ms)`, the
recording's header has `confirmed_view`, the `.sur` converter prints it. Turning it off is
the setting and a restart: a match keeps the view it was made with.

- **The ages.** In a trial match the server assigns each pair of players its age and relays
  it ("The ages" above); the log says each: `the places 0 and 3 are 75 ms old to each other
  from 61150 ms`. They are kept with the relayed inputs: a game that starts from a world
  gets those after it (its own place's too), and a recording has them for its replay.
- **Kit changes.** The result counts a kit choice (0..=2) made before play, as before; the
  Dead Man's Switch (0x80) is relayed and never counted; any other byte from a game, a
  pair's age among them, is dropped (`srp_validate::messages::ProfileInput`, "The checks"
  below).
- **The server's bots.** A pair with a bot has no age: a shot between a human and a bot is
  tested at age 0, where the target is, as today, or at the match's floor. The bots aim from the worlds as before and need no
  change. They read a world through the server's world check, so the record (tag 0x57) is
  read or refused there: the check's part.

## What is in a world

In a trial match every player's state carries the record (`rewind::Record`: the ring of his
last six grid places and the ages of his place's pairs with the higher places, a nibble
each; its 108 bytes in the crate's documentation). It is in every history item, the
hash and an uploaded world, so a late joiner or a resynced game holds it from its first tick.

**The framing.** The block is 109 bytes: the tag 0x57, then the record's 108. No length prefix
(the size is fixed; another version is another tag). It comes first of the blocks our patches
add to a player's state:

```text
 ...                                  base_player::serialize's own fields
 bool  m_respawn_disabled             the last native field (0x00 or 0xFF)
 109   0x57, rewind::Record           every state of a trial match; none in any other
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
  static info has the trial's entry (tag 13), refused when it has not. The check knows
  the match as it knows its mode.
- The exe writes it at `player_state.save` and reads it at `player_state.load` before the turn's record
  (hook order -2; the turn's is -1, the carry's 0), for the dead as for the living (a dead
  player's ring keeps his last life's roots, which no path uses).
- The record's times are checked against the world's (`Record::decode`'s `now`): the time
  of the history item the state is in. Its ages are checked against the place the state is
  of: a pair's age is in its lower place's record alone.
- The record's first version (73 bytes: four roots and one declared age a game) was never
  in a released game; version 2 is the only one read.

**The checks** (`srp-validate`, #3508):

- The static info's entry: `messages::options` (the games' check of 0xE4) and the server's
  `static_info::read_srp_block` read tag 13 with `rewind::View::from_entry`, once; a cap of 0
  or over 150, a share over 100, another length, twice or in a late joiner's profile is
  refused. The server's world check takes the match's `View` from `Formed::view` (live) or the
  recording's options (`srp-world-check`, the `.sur` converter) as `Roster::view`.
- The record: `world::AfterItems::confirmed_view` (`world/confirmed_view.rs`), read after
  `m_respawn_disabled` with `Inventory::view` and the world's time; each `rewind::Fault` is
  its own refusal, and so are a missing record in a trial match and one in any other. Only a
  walk with the kits reaches it: the server's check. The game's own check (patch 87) stops at
  the inventory header, as it does for the turn's record; the exe's `player_state.load` reads it.
- The kit byte: what a game sends is a kit (0..=2) or the switch (0x80)
  (`messages::ProfileInput::sent`); the server drops any other 0xDE (its owner told to
  discard it, counted as a refused input) and counts kit changes of kits alone. What is
  relayed for a place is one of those or the age of a pair with a higher place
  (`ProfileInput::relayed`): the game's dispatch, which has no match, refuses any other
  0xF3.

## What the trial counts

For the per-match summary (the measurement's part). Every count is a game's own: of what it
showed and of shots its own player fired or took.

- **Shown against final.** Once a grid tick G for each other living player: the place this
  game drew him at in its first frame at or after G, against his final place then (the
  ring's root of G once G is behind the event horizon). In cm, as counts in the bins 2, 5,
  10, 20, 40 and over, with the sum and the greatest. Kept apart by what he finally did
  around G: a jump or fall (over 1.5 m/s up or down), a reversal (his horizontal velocity
  turned by over 120 degrees within 150 ms, above 1.5 m/s before and after), an abrupt stop
  (over 2.5 m/s lost in one tick), a crouch change (his crouch key changed within the age
  before G: his head's height is not placed by the ring), and the rest.
- **Shown from a place that later moved.** The same ticks, counted when the ring's root the
  draw used was not its final one, with the cm it moved.
- **Rewound hits.** Each kept hit of a bullet on a player with an age over 0, where this
  game's player is the shooter or the target, each side counted apart: the age (ms, sum and
  greatest), the cm from the place tested to the target's own feet at that grid step (the
  same bins), and how many had the level between the bullet's start and the target's middle
  at that step (hit behind cover).
- **Markers.** Of this game's player's bullets: hit markers shown at once with no kept hit
  of that bullet, and kept hits with no marker.

## Parts

| Part | State when it stopped |
|---|---|
| Rules: `crates/rewind` (view, ring, kit byte, pairs' ages, record, path) | implemented, host-tested |
| Exe patch 324 (`confirmed_view.rs`): record, ring and age at a step's end, the draw, the hit in patch 103's test, the lateness it measures | implemented; host-tested (its own tests); native code run in Unicorn (`check_subtick_hits_026g.py`: 27 cases of a trial match and of a match without the entry; `check_world_roundtrip_026g.py`: the block before every kind of tail); not run in a game |
| Checks: record view, kit byte, static-info entry in `srp-validate`; the server's world check and 0xDE take the match's view | implemented, host-tested; no trial world checked yet |
| Server: the switch (off by default), the entry, the pairs' ages, the kit-change count, recording and log | implemented, tested in the match server's scripted matches |
| Measurement: per-match summary at a match's end, hit registration, kills behind cover | not started |
| Saving: remote players simulated only to the confirmed time | design only |

### What patch 324 does not do yet

- **The pose is not rewound**, neither turn nor crouch: the bones tested are the grid
  step's, as patch 103 has them (with the observer turn's sampling between the step's ends,
  unchanged). The turn's own history is another lane's to keep or drop; this patch builds
  nothing on it.
- **Rollback pacing.** A postponed re-run leaves the ring's newest places up to 50 ms stale,
  so with pacing on a pair needs 50 ms more; the server's ages do not know pacing yet (the
  two are not on one branch).

## Open with the owner

Built on these until he answers; each is one constant or one server setting to change:
feel first; a private-room option as the first switch; forward share 100; cap 150 ms; no
`simulation_changes.tsv` row while off is byte-identical; bots keep today's hits; yaw from
the turn history, crouches of the last `age` ms not rewound.
