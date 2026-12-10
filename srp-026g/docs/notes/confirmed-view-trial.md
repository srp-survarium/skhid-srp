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

- Other players are drawn a little in the past, at places the world has confirmed: a player
  who stops or turns no longer slides on and snaps back.
- A shot is tested against the target where the shooter saw him. The hit he sees is the hit
  every game computes, and the target's late move does not take it away.
- The cost: a target can be hit for up to the drawn age longer after he reached cover on his
  own screen (at most the match's cap, 150 ms), on top of today's route between the two.
- His own player, and the one the camera follows when he spectates, are at the present.

## Two results, one after the other

| | Feel | Saving |
|---|---|---|
| What | Others drawn at a confirmed past place; hits rewound to it | Other players not simulated past the confirmed time |
| Changes what a match computes | Yes, in a trial match | No: the kept ticks are the same full ticks |
| Needs the other | No | Yes: a player not simulated past a time can only be shown there |
| Size | M-L (patch 105 brought to main) | XL |

The first trial revision is the feel alone. The saving follows only if the feel is kept.

## The confirmed bound

A game's own estimate, declared into the world, as 0.69's `ping_input` is:

- Each game measures how late the others' inputs reach it and declares the age it draws them
  at, in the byte of a kit choice (0xDE, relayed as 0xF3). The byte is `3 + target x 11 +
  level`: 15 ms levels from 0 to 150 ms; target 0 is every place.
- The declared age is world state. A shot is tested `crossing - age` back, the age its
  shooter had in force when it was fired, no further back than the match's cap.
- No new message and no per-tick protocol. A server "inputs complete up to T" message or
  0.69's per-tick updates would shorten the age and close the gap below; they are later work.

Measured on 60 recorded matches with patch 105's estimator (`past_poses.md`): mean age
135 ms, at the cap half the time; 4 % of another player's inputs arrive after the age, for a
median 16 ms (p90 61 ms).

## Drawn body against hit test

- **Place: equal.** The draw (`now - age`) and the test (`crossing - age`) place a target
  with the same function over the same ring of his last four grid places
  (`rewind::Path::back_at`), so there is no error between ticks.
- **Late inputs.** When a target's input arrives after the age (about 1.5 % of the time he is
  drawn), his drawn place was a prediction: off by 16 ms median, 61 ms p90, so 8 cm and
  30 cm at 5 m/s.
- **Pose.** The rewind moves the body, it does not pose it. The drawn bones are the
  predicted present pose at the old place; the tested bones are the pose at the bullet's grid
  step. They differ by up to one tick of animation, and by any turn or crouch of the target's
  last `age` ms. The yaw of that time is in the world already (the observer turn's history,
  `srp-validate/src/world/turn.rs`): the exe patch takes it from there.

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
feel first; a private-room option as the first switch; cap 150 ms; no
`simulation_changes.tsv` row while off is byte-identical; bots keep today's hits; yaw from
the turn history, crouches of the last `age` ms not rewound.
