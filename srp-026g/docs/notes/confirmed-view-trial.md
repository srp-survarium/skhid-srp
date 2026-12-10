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
  at, in the byte of a kit choice (0xDE, relayed as 0xF3). The byte is `3 + target x 11 +
  level`: 15 ms levels from 0 to 150 ms; target 0 is every place.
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

In a trial match, each place's player state carries a 73-byte record under tag 0x57
(`rewind::Record`, its layout in the crate's documentation): the ring and the declared age.
It is in every history item, the hash and an uploaded world, so a late joiner or a resynced
game holds it from its first tick. The exe patch that writes it adds its view to
`srp-validate` in the same PR, with the kit byte's domain (`rewind::Choice`) and the
static-info entry.

## Parts

| Part | State |
|---|---|
| Rules: `crates/rewind` (view, ring, kit byte, declared age, record, path) | implemented, host-tested |
| Exe patch 324: draw, rewind, record, estimator and sender | not started |
| Checks: record view, kit byte, static-info entry in `srp-validate` | not started |
| Server: the switch (off by default), the entry, bots' world reader | not started |
| Measurement: per-match summary at a match's end, hit registration, kills behind cover | not started |
| Saving: remote players simulated only to the confirmed time | design only |

## Open with the owner

Built on these until he answers; each is one constant or one server setting to change:
feel first; a private-room option as the first switch; forward share 100; cap 150 ms; no
`simulation_changes.tsv` row while off is byte-identical; bots keep today's hits; yaw from
the turn history, crouches of the last `age` ms not rewound.
