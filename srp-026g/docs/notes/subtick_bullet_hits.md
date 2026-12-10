# Player poses at bullet crossing time

Piece 1 of `pixel_correct_shooting_069.md` section 8 (PR #1274), the owner 2026-11-05:
"then let's do 1". The code is `client-patches/rust/patches/src/subtick_hits.rs` and
`src/vostok/ray_test.rs`; the evidence `client_patch.md` 3.67.

## Controller translation in patch 103

### What players notice

- A shot at a player running across the crosshair lands where he was when the bullet got
  there. Before, the game tested him up to 50 ms later (where the 50 ms step left him): up to
  25 cm off at a run, the trailing edge of a strafer missed, the leading edge hit.
- Nothing changes on screen, in the protocol or on the server.

### The rules

- Bullets are still tested on the 50 ms grid; at a grid step each player near the bullet's
  ray is tested where he stood at the ms the bullet reached him.
- That ms is the game's own hit time of the ray's point nearest his middle (0.9 m above his
  feet). One pass: in a step a bullet flies ~35 m, a player moves ~25 cm.
- Where he stood: back along the move his character controller made in the step (from
  `m_last_pos` to its position: world state every game holds, a late joiner's and a resynced
  one's too), by the share of the step between that ms and the step's end.
- A step the world took in parts (an off-grid input, a fire press, splits it): the last part's
  move, never further back than its start.
- Translation only: his bones keep the step's pose about his feet; crouching, turning and the
  animation are the step's.
- Nobody is put back who is dead, or was inserted (spawned) during the step.
- The level (walls, batteries, everything but hit models) is tested at the step's end, as
  before. The closest hit wins; a tie goes to the level, then to the lower place.
- The shooter's own body is never hit (the game's own filter), as before.
- No player moving near the ray: the game's own result, byte for byte.
- Nothing of the physics world is moved: a player is tested at a copy of his transform.

### What it does not do

- No rewind for the shooter's delay or view (that is piece 2, the owner's choice): a target is
  never put back before the step the bullet is ticked in.
- No change to explosions, grenades, melee or traps.
- No change to what is drawn.

### A simulation change

Every game computes the same hits from the same world, so worlds stay in agreement; replays
recorded before it play out otherwise and are refused (`simulation_changes.tsv` `next`).

### Checked

- `cargo test` (the crossing time, the share, the clamp at the step's start and end, a split
  step, a bullet spawned in the step, a ray of no length, the wrap of the clock).
- `check_subtick_hits_026g.py`: the game's own ray test end to end in both exes on made-up
  bodies; a still target byte for byte the original's; a moving target the original misses is
  hit exactly as the original hits him standing where he stood; walls, the shooter, a spawned
  or dead target, a split step; nothing of the world written.
- Not played.

## Rapid third-person turns and animated hit shapes (patch 266)

A mouse turn changes the player's aim immediately. The world model follows
small corrections over 50 ms. For a flick it can take up to 175 ms to reach
the new heading. The draw and damage skeletons apply the same rotation about
the feet after evaluating the active movement clip, and both stand the body
22 cm further forward, on that axis ([standing-turn.md](standing-turn.md)). The carried artefact
follows the same hand. First-person look, movement, jumping and the 20 Hz
simulation retain their existing timing.

Both paths accumulate signed inputs on the same clock. The longer path ramps
turn speed up and down over 20 ms at either end. When the two headings are
within 3°, the fast heading wins. Beyond that point its lead tapers to a
maximum of 6°. Applying the blend to the accumulated headings lets several
smaller inputs produce one fluid turn and lets a reversal take effect during
a previous turn. Signed turns can accumulate past a full rotation.

The step's damage shapes are not interpolated. Patch 266 posed every living
player's damage shapes at the start of each whole step, meant to interpolate
each shape between that pose and one after the physics transform. In matches
the start pose was computed and then refused (the real hit compound did not
pass its shape check), so no end pose was taken and no crossing interpolated:
on a 12-player replay, 0 of 1,861 crossings found a pose pair, while the start
pose cost about 57 us per player per whole step. The start pose is gone. Its
hook still marks the native pose cache stale (+344h, the player's time - 1),
so a step's bullets pose the player at the step's end, as when it posed. A
crossing uses that end pose, put back along the controller's move (patch 103
above). The hit body's broadphase box is now that of its last pose rather
than the step's start: a simulation change by rule, although on that replay
no grid tick's hash differed (plain and with forced rollbacks).

A world can carry the last 225 ms of signed yaw, one aggregate per occupied
millisecond. The visible turn needs up to 175 ms, and a bullet can cross up
to 50 ms earlier in the current step. The optional record sits
immediately before the carry state. Restoring a world rebuilds the turn
history. Older snapshots start with an
empty turn history. The simulation change is listed for the next release.

The linked-client regression checks that a whole step's start marks the pose
cache stale without posing, and that another step leaves the cache alone.
