# The whole engine in Rust

Status: **started**, 2026-12-23, on the owner's word. No release is authorized by this plan.

The 0.26g client is replaced from the inside out, one part at a time, while people keep
playing it. It ends when the 2015 executable is no longer needed and everything that runs
is built from Rust source.

- How to do one part: the skill `ship-of-theseus`.
- How to prove one part: the skill `verify-port`.
- Networking in detail (T0 to T8): [PLAN-RUST-CLIENT.md](PLAN-RUST-CLIENT.md).
- Hooks and layers: [rust_patches.md](notes/rust_patches.md).

## Physics and collision in #5104

Draft #5104 combines parts 1a through 1h on top of main. They share one pending replay boundary.
Keep recognizable movement and throws. The release checks cover handling, floor contact, stable replay of the new
simulation and bot routes. A particular bounce in the old engine is useful for diagnosis, never a target by itself.
The branch is under test. It has not merged or shipped. The owner's playtest is still open.
See [the integration log](RUST-CLIENT-WORK.md#physics-and-collision-in-5104) for current evidence.

## Animation in #5143

Draft #5143 puts parts A1 through A9 on top of main, without part 2: the animation's own branches were written on the match's
rules in Rust, which stay where they are. Every entry of the engine's animation that the game's code calls is a hook; what
calls them is the game's own code here. Each part's check calls the original exe and the built one and compares every byte;
none differs. Not played: the option for far players is off, and how a pose looks in a game is the owner's to see.

## The match in #5148

Draft #5148 puts parts 2a through 2q on main, over the physics and the animation: the branch they were written on merged, and
what main had got since brought into them. Its exe compiles and links. Of the parts' checks three have run on that exe (2a,
2b, 2c: no row differs); the others have not, by the owner's word that day ("less testing, more coding"). Nothing of it is
played or released. Patches 424, 425, 494 and the head pain of 229, which main had hooked into functions that are Rust here,
are called from that Rust. See [the work log](RUST-CLIENT-WORK.md#the-match-in-5148) for what was decided and what is open.

## Roadmap

Each row is swapped inside the running game and comes in a normal release. Update the status in
the PR that changes it: **open**, **in work**, **built**, **played**, **released**, **native code gone**.

| # | Part | Status |
|---|---|---|
| 0 | Ground: compare two builds tick by tick on replays; how Rust gets into the game (arena or DLL) | open |
| 1a | Physics, closest points of two shapes (GJK, EPA) | **built** in #5104. Patch 470 matched 480,000 calls in the original comparison. |
| 1b | Physics, sweeps and rays | **built** in #5104. Patches 471 and 472 matched 432,000 single-object queries in the original comparison. |
| 1c | Physics, character controller | **built** in #5104. Patch 473 shares the bots’ step. 256,000 steps matched on the combined build. |
| 1d | Physics, thrown and dropped things | **built** in #5104. Patch 474 matched free flight on whole ticks. See [Differences](#differences) for impacts and split ticks. |
| 1e | Physics, world queries | **built** in #5104. Patch 475 answers rays, blasts, traps and sensors. See [Differences](#differences) for ordering and penetration. |
| 1f | Physics, contents of the world | **built** in #5104. Patch 476 owns membership, motion and sensor overlaps. The map overlay uses the same world. |
| 1g | Physics, shapes, bodies and their lifetime | **built** in #5104. Patch 477 keeps the engine’s aligned deallocation. The combined build traps 398,870 bytes across 850 retired functions. |
| 1h | Physics, walker lifetime and saved state | **built** in #5104. Patch 478 keeps the 67-byte record and the collision group the game reads when spotting. Cross-load, re-save, cursor and hit-object checks pass. |
| A1 | Animation: the pose the clips make, and where they bring their object | **built**, not played (patch 560): the original's bits for all a bullet hits over 10,000 rows, all 189 changes of the original that can be told are told; the picture within 1e-5 |
| A2 | Animation: what plays goes on in time: a tree's lexemes with their speeds, weights and events, who hears of them, and the player that owns the tree | **built**, not played (patch 561): the original's bits wherever the original comes back (15,000 rows, all 701 changes of the original that can be told are told; 78 more are the change of target's check's), see "A2: how" |
| A3 | Animation: a clip is cooked from its splines | **built**, not played (patch 562) |
| A4 | Animation, an option that is off: less of a far player's pose is worked out, by three levels | **built**, not played (patch 563, `SKHID_DISTANT_POSES=1`, `2` or `3`) |
| A5 | Animation: a tree is built: what game code says is to play becomes a tree, and a player who is given another mix gets a tree with the changes to it | **built**, not played (patches 565, 566; the expression's conversion, which was to be 564, is part of 566): the original's bytes over 6,000 made-up rows and 3,868 recorded pairs of trees |
| A6 | Animation: a tree in a world: written to its bytes and read from them, copied for the past a game keeps, put back, and bound to whose it is | **built**, not played (patches 568, 569) |
| A7 | Animation: what is done to the bones after the pose: the hands on the gun, the fingers around it. The game's legs go | **built**, not played (patches 570 to 572) |
| A8 | Animation: how skeletons, clips and tracks come into memory | **built**, not played (patches 573, 575, more of 562); patch 574 leaves out two cooks nobody asks |
| A9 | Animation: scenes of clips, which windmills, fans and strips of cloth on maps play | **built**, not played (patches 576, 577) |
| 2a | The match: a player's modifiers and stamina | **built**, native-tested, not played (patches 479, 480). On #5148's exe: `check_player_numbers_026g.py`: 20,000 rows, none differs, 104 of 104 turned sums, products and branches told |
| 2b | The match: a gun's spread, its sway with the breath, its saved recoil | **built**, native-tested, not played (patches 481, 482, more of 274). On #5148's exe: `check_gun_numbers_026g.py`: 20,000 rows, none differs, 109 of 109 told |
| 2c | The match: a gun: what it does and goes on to, how it is loaded, what its user may do meanwhile | **built**, native-tested, not played (patch 483). On #5148's exe: `check_gun_026g.py`: 20,000 rows, none differs, 192 of 192 told |
| 2d | The match: a gun's life: given to somebody, taken up, shown, shot, saved, loaded, put away | **built**, not played (patch 484). The original's bits on its own branch (2026-12-24); on #5148's exe its check has not run |
| 2e | The match: what a gun does: shown, loaded, chambered, shot, struck with, thrown past | **written**, built into #5148's exe (patch 485); its check has not run there, and had not passed before |
| 2f | The match: how a player stands, moves and jumps, and how fast | **written**, built into #5148's exe (patch 486); its check has not run there, and had not passed before |
| 2g | The match: a body, what a hit does to it, and what is worn against that | **built**, not played (patches 490 to 492). The original's bits on its own branch (2026-12-24); on #5148's exe its check has not run |
| 2h | The match: bullets and blasts | **built**, not played (patches 495, 496 and 524). The original's bits on its own branch (2026-12-24); on #5148's exe its check has not run. The bullets' state is Rust's columns on `feat/theseus-match-base` ("The match's state in Rust: how"), a bullet by its gun's config: **checked against the original** on this design on an exe of `feat/theseus-match-state-parts` (2027-01-02, the branch at 6b66c998e0, exe SHA-256 126c5937...67b6), its three whole checks on a staged match pass: the flight's 20,000 rows, none differing, 682 of 682 turned sums and branches told (a log line's own branch, which the new rows reach, is untold with its siblings); the manager's 20,000 rows, none differing, 71 of 71 told (its rows let a full match load, which tells the freeing of each bullet); the blast's 20,000 rows, none differing, 58 of 58 told. A replay on the exe before it stopped at a match's start: the world's clear writes the bullets' time by itself (0x2D078C), which is a site now (`bullets.cleared`) and a row of the manager's check. Not played to a hash yet |
| 2i | The match: what a player carries: medicines, oxygen tanks, artefacts and their containers | **built**, not played (patches 501 to 504 and 526). The original's bits on its own branch (2026-12-24); on #5148's exe its check has not run |
| 2j | The match: its rules: statistics and scores, respawns, time, tickets, batteries | **built**, not played (patches 505 to 509). The original's bits on its own branch (2026-12-24); on #5148's exe its check has not run |
| 2k | The match: a player's tick, what an input makes them do, what a fall does | **written**, built into #5148's exe (patches 487 to 489); its check has not run there, and had not passed before |
| 2l | The match: what a player throws and lays: grenades and booby traps | **written**, built into #5148's exe (patches 498 and 525); its check has not run there, and had not passed before |
| 2m | The match: who is in what: sensors, zones and anomalies; what players use; ammo crates | **written**, built into #5148's exe (patches 510 to 514); its check has not run there, and had not passed before |
| 2n | The match: batteries: who takes one, carries it, strikes with it, throws it and puts it in, and the teams' containers | **written**, built into #5148's exe (patches 515, 516); its check has not run there, and had not passed before |
| 2o | The match: what a player has: the slots of a kit, its weight, its keys, what comes of it from the profile and goes back, a crate's fill | **written**, built into #5148's exe (patches 517, 518); its check has not run there, and had not passed before |
| 2p | The match: a player's life: they come into the world, die and go out of it, what a world has of them, and what a match is told of a hit, a kill and a shot | **written**, built into #5148's exe (patches 519 to 521); its check has not run there, and had not passed before. The head of a player's kept state is rows of the match's state on `feat/theseus-match-state-parts` ("The head's second stage", 2027-01-02): written and built, not played; the checks that save or load a player alone do not run on that design yet |
| 2q | The match: its world: it goes on from step to step, is saved and is loaded | **written**, built into #5148's exe (patches 522, 523); its check has never run |
| 2 | The rest of the match: movement, damage, weapons, bullets, equipment, map objects, modes | open |
| 3 | Networking and rollback | open, first part on an old branch |
| 4 | Interface without Scaleform | in work on `feat/rust-ui`, `feat/native-ui-kit` |
| 5 | First person: weapon in hands, camera, sounds, particles | open |
| 6 | Renderer on wgpu | open, shaders recovered on `feat/shader-sources` |
| 7 | The rest: resources, sound engine, window, input, start-up. **The old executable goes: only Rust source** | open |
| 8 | Browser build | open |

Rows 3, 4 and 6 do not wait for 1 and 2. Rows 1 and 2 go in order.

## The rules

1. **All clients agree with each other, always.** Every client computes the whole match, so one
   release must give the same bits on every machine. This cannot be relaxed. A match is always
   played on one build, so a 32-bit and a 64-bit build need not agree (the owner, 2026-12-23).
   Agreeing with the *2015 executable* is something else: a way to prove a port, used where it
   pays ("How close", below).
2. **Close-exact, and every decision explicit** (the owner, 2026-12-23: "no need to keep matches
   bit-exact, but close-exact and all decisions should be explicit"). A difference from the
   original is allowed when it has its row in [Differences](#differences) before the part ships:
   what, why, how large. A difference without a row is a bug. One that changes a match also has
   its `next` row in `simulation_changes.tsv`.
3. **Logic moves first, state second.** Rust first works on the state where the game keeps it.
   A field moves into Rust's own types when nothing native reads or writes it any more.
   For the match this was replaced on 2026-12-30: its state belongs to Rust, part by part, and native readers get a
   shell ("The match's state in Rust: how").
4. **One crate, two hosts.** Engine crates know no addresses, no window and no Windows. The
   old executable calls them through hooks. The standalone program links the same crates.
5. **Releases go subsystem by subsystem, sometimes several in one** (the owner, 2026-12-23). So each
   part is proven alone and can be taken out alone: a problem in a release with three parts is
   found by building it without one of them.
6. **Old wood is thrown away.** A part is finished when its native code cannot be reached and
   our hooks, NASM and C for it are deleted.
7. **The tick's length can change** (the owner, 2026-12-23: "it might make in the end game more
   smooth"). It is 50 ms today, and written into the 2015 executable in 102 places
   (`notes/netcode_port_069.md`, section 6). In Rust it is one value of the match, handed in:
   - Times and durations are milliseconds, never a count of ticks. Speeds and rates are per second.
   - No `50`, `20` or `0.05` that means a tick outside that one value, and no buffer sized for it.
   - Where a result hangs on the step (falling, stepping down, ground contact, damping), the port
     gives the original's result at 50 ms and names the dependence. Walking, jumping, falling and
     recoil must then feel the same at another tick, which is a test of its own.
   - The whole match runs on one tick, sent by the server and kept in its replay.
   - **A pose is a function of time**, not something stepped once a tick (the owner, 2026-12-23:
     today's animations are "not smooth at all"). The picture asks for the body at the frame's
     time, a bullet for the body at the millisecond it arrives. One function answers both, so the
     body drawn is the body hit. Blending between two ticks was tried and dropped in November: it
     drew players up to 30 cm from where they were hit.
8. **Ready for threads.** An engine crate has no global state and takes everything it reads as an
   argument, so its work can be shared among cores. Results are joined in a fixed order (by player,
   by object), never in the order threads finish, or games would differ.
9. **Code first, speed later** (the owner, 2026-12-23). A part is written and proven correct without
   timing runs. Speed is measured before a release that carries it.

## How close to the original

| Class | Parts | What must hold |
|---|---|---|
| **Close-exact** | Walking, jumping, stance, recoil, spread, fire rate, reload times, bullets, damage | The same results. The same bits where that is cheap, which is most of this arithmetic. Any rest is bounded and has its row |
| **Close** | Grenades and dropped things, traps, anomalies, the parts of animation that decide no hit | Preserve the rules and feel. Check outcomes such as shallow skids, direct hits, settling and crossing thin floors. A new method may change the path. |
| **Free** | Interface, renderer, sound engine, resources, memory, networking internals, rollback | Any design. Judged by what the player sees, hears and waits for |

- A part starts in the class above. It moves to a looser one when exactness costs more than it
  protects, with its row in the decisions. For walking, recoil or damage that is the owner's.
- For a close part, each tick is compared starting from the original's own world. Otherwise the
  first small difference grows and hides everything after it.
- A finished part may be improved afterwards. The ported version is then the thing to compare with.

## What there is to replace

Machine code by module, measured on v0.100b (6.5 MB). 0.26g has 8.8 MB, so read these as
proportions.

| Code | KB | Share | Fate |
|---|---:|---:|---|
| Scaleform GFx | 2,611 | 40 % | removed by the native interface |
| Bullet | 504 | 8 % | the part the game uses is ported |
| boost, STLport | 636 | 10 % | nothing to port |
| vorbis, ogg, zlib, OPCODE, WildMagic, SpeedTree | 141 | 2 % | crates, or nothing |
| The renderer | 802 | 12 % | rewritten on wgpu |
| The game and its rules (`game`, `game_core`) | 591 | 9 % | ported |
| The rest of the engine | 1,203 | 19 % | ported or replaced by the standard library |

So about 60 % is other people's libraries, and one of those is 40 % of the whole.

## What we have

| Asset | State on 2026-12-23 |
|---|---|
| Rust hook framework | On main: 1,339 hooks, typed raw layer, safe patch modules |
| [v0.100b source](https://github.com/srp-survarium/vostok) | Branch `v0.10b`: 96 % of the code matched by weight. May 2013, so older than 0.26g |
| 0.21d symbols | Names, types and layouts one year closer to 0.26g |
| Bullet 2.79 source | In the v0.100b tree, zlib licence |
| Walk tick, sweep, GJK, EPA, ray | In `crates/mapdata/src/controller`, for the bots. The cast is exact to the bit. So is the walk step in 220,096 of 220,994 steps of a long replay (`docs/notes/exactness_rig.md`, 3h and 3l). That note puts most of the rest down to ties: two contacts at one fraction, offered in another order |
| Ragdolls | Our own solver, live |
| World format | Parsed whole by `world-frame` and `srp-validate` |
| Networking T1 to T3 | **Not on main.** Snapshot commit `50defd1f46`, a later subset on `feat/direct-paths-exe`; both local, not pushed |
| Native interface | `feat/rust-ui` and `feat/native-ui-kit`: the game runs without Scaleform, the cursor is native, seven movies still run their ActionScript |
| Shader source | `feat/shader-sources`: 14,505 of 14,745 stock programs rebuild byte for byte |

## Physics

The physics library is Bullet 2.79, linked into the executable.
Survarium's own code on top is small: `vostok::physics`, about 4,000 lines, mostly the
character controller. The engine's other collision library (`vostok::collision`, on OPCODE) is
used in v0.100b almost only by the editor. Confirm that for 0.26g before leaving it out.

- **What a player's body and bullets touch is close-exact**: shapes, the broadphase, ray, sweep and
  the controller. Port the part of Bullet they use, with its order of operations. Read the
  public source for the structure and the executable for the order of each sum. Most of it
  exists already.
- **Things that fly and roll are close**: grenades, dropped guns, batteries. Bullet's contact
  solver need not be ported for them to the bit. The first plan was Rapier, fitted to the original's
  throws. Read whole, the game has three such bodies, each nearly always alone, so the step is a
  small one of our own (stage 1, "1d: how").
- **The cut line is already there**: `vostok::physics::world` is an abstract class (vtable
  `0x9E2EBC` in 0.26g). Rust can stand behind the same interface.
- Watch for: the 24-bit x87 control word, x87 sine and cosine, denormals flushed to zero
  (MXCSR `0x9FC0`), and the broadphase's order, which decides ties.

## Stages

Four lanes can run side by side: the simulation (1, 2, 3), the interface (4), the renderer (6),
and the standalone program (7).

### 0. Ground

- Bring the networking code back onto a branch from main, and the interface branches up to it.
- Build `world-diff`: one replay through two builds, every tick's world compared, the first
  difference named by tick, object and field.
- Choose the reference replays: every mode, weapon class, grenade, trap, anomaly and artefact,
  late joins and long matches.
- List every function of physics and `game_core` with our own hooks inside it. The thing to
  reproduce is the executable as we ship it, not the stock one.
- Decide where large parts live: the arena is 4.5 MiB. Since 1f its Rust may allocate, from the
  process's own heap. Proposed: hooks in the arena, large parts in one DLL shared with the interface.

**Done when** `world-diff` finds nothing between a build and itself, and finds a planted
one-bit change.

### 1. Physics

1. Shapes, broadphase, ray, sweep and contact queries, moved out of `mapdata` into
   `crates/physics`, which the game and the bots both use. A move that changes no result renames
   no bot map: `built-keys.tsv` is recorded again, with the reason in the PR. A changed result
   moves an `*_ALGO` number, all 16 maps are rebuilt, and the bot gate in `AGENTS.md` applies.
   Done: closest points (patch 470), sweeps (patch 471) and rays (patch 472), in place of patches
   225, 262, 264, 268, 401, 403 and 404. Patch 235 (a box moved with its thing) goes when
   its native callers do.
2. The character controller, every remaining difference bounded and written down.
3. Rigid bodies: grenades, the Sponge and batteries. Dropped guns and traps are none: they are put where they lie.
4. The whole world object behind the native interface.

**Done when** on the reference replays every tick matches or differs only as the table of
differences says, and Bullet's native code is unreachable.

**1b, sweeps and rays: how** (2026-12-23, built).

- The cut: `btCollisionWorld::objectQuerySingle` 0xA14E0 (one sweep, one object) and
  `rayTestSingle` 0xA02D0 (one ray, one object). Both are plain functions with two and four callers,
  and every sweep of the game comes through the first (`convexSweepTest` 0xA36E0, 13 callers).
- Behind them, all in Rust now: the mesh's tree, a compound's children, each triangle's cast, the time
  of impact. The walk through the world's own trees came with 1c, which moved the sweep's cut up to
  `convexSweepTest` and gave the ray's a second one at `rayTest` 0xA33A0; patch 225 went with it.
- The port knows the shapes the game makes: `Shape` in `vostok/shapes.rs` is one enum over a primitive, a
  mesh and a compound of any of them (a model's mesh is the last child of its primitives' compound). There is no way back to Bullet's code, so nothing native is left behind the cut. An unknown shape
  stops the game with its number.
- The code is the bots'. In the physics crate: `cast.rs`, `motion.rs`, `ray.rs`, and `trees.rs`, new,
  which walks the game's trees where they are. `mapdata` keeps `mesh_bvh.rs` and `compound_dbvt.rs`: they
  build those trees from the map file, which the port needs once Rust owns the shapes.
- Shapes may turn on the way: ten of the 13 callers are the character controller's and never do, but
  `object_query` 0x76920, `adjust_foot_transform` 0x778B0 and Bullet's stock controller (0x9C780) can.
- The hits still go to the game's own callbacks (`addSingleResult`). They move with the controller, 1c.
- The closest hit so far ends a triangle's cast early, as patch 404 did. Speed is measured later.

**1c, the character controller: how** (2026-12-23).

- The cut: `bullet_character_controller::updateAction` 0x7B730, which only the physics world calls, by its slot in the
  controllers' vtable. Behind it are `player_step` 0x7BDA0, the steps up, forward and down, the slides, the jump, the stand
  test, nine kinds of sweep with their callbacks, and nine caches. It is one call above the first choice, `player_step`: that
  way the question whether a part of a tick is stepped at all is Rust's too, and four older patches of ours could go.
- The code was the bots' `tick.rs`, now `crates/physics` (`controller/`). It asks its world through one trait, `World`: the
  closest contact on a sweep, the ground under a sweep (each contact judged as it comes, because the order decides), a short look
  at one object, and what a face says about walking on it. The bots answer it from the map file, the game from its own Bullet
  world (`walk_step.rs`), whose order then decides the ties as it does today.
- The controller stays where it is in the game's memory: read once at the start of a step into a typed
  value, written back once at the end. The match still saves and loads it with the game's code, until part 2.
- The nine caches (257 answers each, about 180 KB a body) are not ported. A cache is emptied only when its body goes, so its
  answer can be older than a door or a box that moved since; Rust always asks the world. A row of the differences table.
- What stays native: `initialize`, `insert`, `remove`, the transforms, saving and loading, `on_ground`, `end_jump`. Rust
  calls three engine functions: the capsule's size, the landing told to the owner, a face's material and how it is walked.
- Proof: `check_walk_step_026g.py`, whole lives of bodies of the game's own constructor in made-up yards, in both exes on the
  real processor, the whole controller compared after every step. It checks itself by turning every conditional jump of the
  original's step. Then `world-diff`, part 0.
- The core of the move test's cylinder rounds again when its margin is set. The complex move test sums a length in
  another order than the simple one. The facing goes through a quaternion at each new stance. The step reports
  a landing before rounding the body.
- A side slide can meet a wall as the body goes over a ledge. When there is no ground below it, the client retains
  the wall normal. The map walker keeps the bank's normal, as it did when the published routes were built. Which
  normal carries into the next step can change the landing. The two worlds supply this through `World::slide_normal`.
  See also the other differences in `mapdata/src/controller/tick.rs`.

**1d, thrown and dropped things: how** (2026-12-23).

- The cut: `bullet_physics_world::tick` 0x75550, which the match calls once a step. Behind it are Bullet's dynamics
  world, its narrowphase, its islands, its solver, the pass that parts two enemies who walked into each other, and the
  notices of contacts. All of the tick is `world_tick.rs` now, and patch 371 goes with the loop it was in.
- What moves by itself in that world: a grenade and the Sponge (a capsule), a battery (a box). The players' hit targets
  have a mass there too, but their players move them, and their groups meet none of the three.
- `crates/physics` `thrown.rs` is one body's step: the fall, the push of what it touches, the swept ball that stops it at a
  surface (`grenade_ccd.md`), and sleep. The flight before the first contact is the original's arithmetic, in its order.
- **Contacts are found anew in every step.** The original keeps up to four of a pair from step to step. They are in no
  saved world and in no game's own history (`outside_a_world.md`), so after a rollback a game has the contacts of the
  future it left. Without them a thing's next step hangs on the saved world alone.
- A fast impact uses one point per fixed primitive or triangle. A rounded throw keeps that rule even at low speed,
  so it can slide past a fence without catching on the other tip. At a seam, a point on the same mesh can replace
  a nearby one instead of giving the tip a second push. Slow boxes and contacts between moving bodies keep their
  support points. The contact notifications are collected separately.
- A sweep that limits linear speed scales spin by the same factor. Otherwise the next contact can throw a stopped
  grenade back across the floor. No extra sweep, old broadphase grid or contact history is needed.
- Why not Rapier: it wants its own copy of a map's meshes in a 32-bit process that is short of room, and an allocator, which
  the arena has not; and its contacts are kept between steps too.
- `Reach` selects triangles for the swept ball without adding the mesh's margin. A shallow throw can skid a long
  way. The regression test starts it at 246 and 247 mm above the floor. Both must keep sliding and stay above it.
- Proof: `check_physics_tick_026g.py`. The game's own functions make the world, on the real processor, in both exes: the
  flight bit for bit, enemies who walk into each other bit for bit, and after the first touch the ends of thousands of throws
  as a spread. With `--crate` it holds the crate alone against the original in seconds, before there is an exe.

**1e, what the match asks its physics world: how** (2026-12-23).

- The cut: the questions in the world's own vtable that the game asks. `ray_test` 0x75E20, `ray_query` 0x77560,
  `get_all_objects_in_radius` 0x760C0, `recover_from_penetrations` 0x763D0, each whole; and the contact test of a sensor,
  inside `ghost_object_contact_test` 0x357C20. `object_query` 0x76920 has no caller. `adjust_foot_transform` 0x778B0 goes with the legs'
  animation, part 2: until then its sweep is patch 471's.
- With it Bullet's narrowphase, dispatcher and manifolds have no caller left. The box trees do, until 1f.
- One kind of answer serves the tick, the blast, the trap and the sensor: `overlap.rs`' `WayOut`, how to get one shape out of
  another. `parts.rs` asks it for each primitive, child and triangle within reach.
- A hit model is posed when a ray first asks for it. The original did that in the middle of its walk and went through the
  world once more after it; Rust poses before it tests, so one walk is enough.
- Every list has an order that hangs on the world alone: the nearest first. The original's radius search has the order of
  its box tree, which hangs on each game's own past, rollbacks too, and a blast deals its damage in that order.
- Patch 103's rays, at where a player stood when a bullet crossed him, are the same code.
- Two shapes of which one is round do not give the same answer the other way round. The game has its own near callback
  (0x8F860) for that: the object nearer the world's origin goes first, so every player's game starts from the same one.
  `parts.rs` keeps that rule. Two boxes, two capsules and two balls have a formula each (`formulas.rs`).
- Proof: `check_world_questions_026g.py`, real worlds with hit models that are posed as they are asked, in both exes. With one
  push instead of three, 2,009 of 2,015 pushes end within 0.1 mm of the original's.

**1f, what is in the physics world: how** (2026-12-24).

- The cut: Bullet's world itself. `bullet_physics_world` keeps its place for one at +3Ch, and what it points to is ours from
  the world's making (0x74B20) to its end (0x74F20). The game puts things in and takes them out through that world's table of
  methods: ours has the six slots the game calls, and 0 in the others, so a call nobody knew of stops there and says where.
- What every object has at +C8h, Bullet's proxy, is now our entry: the object, its group and its mask at the places where the
  game reads them, and behind them what only we read.
- `space.rs` finds what a box meets: a tree of boxes (`box_tree.rs`, which the bots' compounds had already), and each thing's
  own box beside it. It answers in the order things joined, whatever the tree looks like.
- Gone with it: the sweep of the three axes, its two trees, the cache of pairs and the ghost pairs' callback. A sensor asks
  what its box meets when it wants to know, and nobody keeps pairs up to date in between.
- The first Rust in the arena that allocates: the process's heap, as `alloc`'s global allocator.
- Proof: `check_world_contents_026g.py`. Both exes make a world with their own functions, then things join, leave, move, fall
  asleep and are woken at random; after each step every sensor's list, a ray, every body's weight and state and the count of
  triangles are compared. The checks of 1b to 1e ran again on the new exe, with their hand-made worlds put into it by its own
  functions (`laid_world_026g.py`): the same bits as before.

**1g, shapes, bodies and sensors: how** (2026-12-24).

- The cut: every function that makes a box, ball, cylinder, capsule, compound, mesh, body or sensor, changes it or ends it.
  The game's own code still asks for them, still holds their memory and still reads their fields, so the fields stay where
  they were; what only Bullet read is ours now. A mesh holds our tree in the place of the one with 65,536 steps a side, a
  compound our tree of boxes.
- Most of these take their arguments in registers no convention names. A hook that `replaces` its code may now begin
  anywhere and hands over the machine's registers; it leaves by one named exit.
- With that nobody calls Bullet. `gone_026g.py` finds what no code gets to any more from the exe's own relocations and
  instructions, `gone_026g.tsv` lists it, and the build writes `int3` over it. So a way there nobody saw stops the game with a
  report at the place, where it would have run old code on objects it no longer knows. A patch that still writes there stops
  the build. Each later part makes that list longer; the last one makes it everything.
- The traps found two ways the search had missed, both calls through a method table: a walker that crouches had its list of
  pairs told so (`0x7F18D`), and whatever comes to stay is asked for its box, by which the world's bounds grow (`0x75972`).
  Without the traps the first would have called through memory nobody writes any more. Both are Rust now, and with the second
  the rule that thrown things leave the bounds alone (bullet_bounds.md). Then every indirect call in the physics layer that is
  left was read, and the whole exe searched for calls through a shape's table: there is no other.
- A body and a sensor come from the aligned allocator. Their deleting destructors keep the original flag test,
  indirect free and return value. The hooks at 0x8B2A3 and 0xA6763 skip only the inner cleanup of data Rust never
  made. Calling the underlying free directly at lobby teardown crashed on a body eight bytes into its allocation.
  The aligned free reads the original block from the header. The native test checks both paths with offset blocks.
- Proof: `check_world_things_026g.py`. Both exes make, change, push and end things at random with their own functions, and
  every word of them that is not a side's own is compared; each sum and product of the original's, turned the other way, is
  told. `check_gone_026g.py`: nothing gets to what is gone. What a check itself asks of Bullet it asks of a copy of the
  original's code at another place (`native_run_026g.py`), so a trap it meets is always the game's own. The checks of 1a to 1f ran again on the exe without Bullet, their
  shapes made by each exe itself (`made_shapes_026g.py`).

**1h, a walker between its steps: how** (2026-12-24).

- The game makes a controller for each player and bot, starts it anew when they live again, puts it in the world and out of
  it, puts it where the player is, asks it where it is and whether it stands on ground, ends its jump, and saves and loads
  it with the world. All of it is Rust now, on the same `Controller` the bots walk by. Its capsule and its sensor are parts
  of it, and only Rust makes and changes them.
- One type, `Kept`, reads and writes a controller's memory: for its step, for the world's tick and for the game's calls.
- 182 KB of a controller were rings of old sweeps, which nobody reads since 1c. Now nobody makes or ends them either. The
  room stays until the player's own code, which asks for it, is Rust.
- Proof: `check_world_things_026g.py` has walkers' lives too, of any size, saved by one and loaded by another, all bytes of a
  save compared. In `check_physics_tick_026g.py` some leave the world on the way and come back.
- What is left of the native layer, 50 KB, goes with whoever asks it, not as a part of its own: the makers of shapes and hit
  models from configs with the resources (7), where the feet are put with the animation, a random place on a body and the
  velocity of its parts with the player (2), the writers of a world's bytes with the networking (3).

### 2. The match

In this order, because each uses the ones before:

1. Random numbers, time and float functions.
2. The animation state that is part of the world, with the bones that decide hits: a pose for any
   millisecond (rule 7). A clip's movement and its events also move the player, so those stay exact
   while the poses between them become smooth.
3. Movement: stance, jump, ladder, stamina.
4. Inventory and weapons: states, recoil, spread, reload.
5. Bullets, armour and damage.
6. Grenades, traps, anomalies, artefacts.
7. Rules, scores and statistics: what happens in a match is a typed event, what a rule can do is a
   typed action, and a game mode is a set of rules over both.
8. The world itself: step, save, load, hash.

**2a, a player's modifiers and stamina: how** (2026-12-24).

- Everything else in a match asks these two: 68 kinds of number that skills, worn items, artefacts and drugs change, and the
  bar that sprinting, jumping and hits empty. So they come before what asks them, and set the pattern for all of stage 2.
- The pattern: the rule is a pure function or type in `crates/game-core`, which knows no address (`Modifier`, the trait
  `Modifiers`, `Stamina`). A type in `vostok/` owns the game's memory of the thing, reads it into that type at the start of a
  call and writes it back at its end. A patch module hands each of the game's calls over. The fields stay where the game has
  them until nobody native reads them (rule 3).
- The artefact skills, the hunt's artefact and two skills that make sprinting cheaper hung on five hooks inside the game's own
  functions. They are plain calls now, in one sum and one price, and their hooks are gone.
- The order of a sum is part of the rule: a kind's numbers are added in ascending order, because the last bit hangs on it and
  two games may have linked the same items in another order. Among more than 16 numbers of one kind, two that are equal may
  stand the other way round than in the original; the sum is the same.
- What a modifier changes is asked many times a tick, and each asking from native code saves the registers first. For most
  kinds the old hooks only cost a compare. No speed work now (rule 9); it goes with each asker that becomes Rust.
- Proof: `calls_026g.py`, for every later part too. A check describes rows of calls into the exe with random things; the
  original and the built one make them, and every answer and all that is left in memory is compared. Then the check itself is
  checked: each sum, product and branch of the original's code is turned into another one, one at a time, and must be noticed.
  `check_player_numbers_026g.py` notices all 131. The lives of 1g and 1h are checked by the same code, now their branches too
  (213 of 221). (On main since #5148 they are checked by `check_world_things_026g.py` as #5104 left it, with its
  aligned blocks and walker records and without the turned branches.)

**2b, a gun's spread and sway: how** (2026-12-24).

- Two rules in `crates/game-core`: `spread` (what stance, steps, wounds, tiredness and shots add to a gun's own spread, each
  on its way from one value to another) with `scatter` (where in it a shot and each pellet goes, from the gun's own random
  numbers), and `breath` (the lying eight a gun draws at the eye, holding it, running out of it). The recoil was Rust
  since patch 274; now its save, load and reset are too.
- The breath was a machine of three state objects with predicates between them. It is one `match` over an enum now. The
  objects stay, because the game's constructor makes them and the sound of a held breath hangs on one: Rust only sets which
  is the current one.
- The second sight and the oxygen tank hung on six hooks in the middle of these functions. They are two questions now
  (`second_sights::lowered`, `effective_aim`) and one factor (`technical::steady`).
- What hangs on the tick's length (rule 7): the eight's size goes a share of its way each tick, the share being how much of
  the sway a held breath leaves. At another tick it needs a power of that share. All else is per second or a function of time.
- `gone_026g.py` looks at the match's code too, not only at the physics: what only the replaced functions called goes with
  them, and a hook nobody gets to any more is named (one was: the stamina's `decrease`).
- Proof: `check_gun_numbers_026g.py`. All 224 changed sums, products and branches of the original are noticed; 20 more
  change nothing, each with its reason there.

**2c, a gun: how** (2026-12-24).

- One rule in `crates/game-core`, `gun`: what a gun does is one of eight things (shown, hidden, idle, loaded, fired, a round
  chambered, a grenade thrown past it, a strike). What may come after each is a list in order; whether it may now is one
  `match` over the pair. The original built 38 transitions for every gun that is made, each a predicate bound to it, and a
  shotgun other ones than a rifle. With the same `Gun` go the questions of its user's body (may they sprint, jump, aim) and
  how rounds go between a magazine, a chamber and a stack.
- What a gun does stays an object of the game's for now, with its clips, sounds and events: Rust begins it, goes on with it
  and leaves it by the object's own methods. They are the next parts. How a user stands and moves is the game's machine too,
  asked by five calls.
- A tick of a gun was made of calls to parts that were Rust already, with hooks of ours between them. It is one function now:
  mechanism, spread, recoil, breath, second sight, zoom, ammunition. 16 hooks became plain calls or are gone: the mechanisms'
  six, the second sight's tick, Sharp Eye's two, the grenade's and the sponge's way in, the recoil's tick, and the four of 2b
  that only a gun's tick or aim called.
- The rule asks what a user *could* do only where the original did, and in its order: the kit that answers sorts its list
  then, and a world is made of that order.
- What hangs on the tick's length (rule 7): a gun goes on to one next thing a tick, so what it does lasts whole ticks. At
  another tick the pause between a shot and the chambering after it would be another one.
- Proof: `check_gun_026g.py`. A gun of a random make is put together, then ticked and updated while its user presses keys,
  jumps, tires, breaks arms, runs out of ammunition, dies and takes something else in hand; the game's own movement brings it
  to the eye and down. All 244 changed sums, products and branches of the original are noticed. `check_gun_numbers_026g.py`
  goes through the gun's tick now.

**2d, a gun's life: how** (2026-12-24).

- The rest of what a gun does by itself, thirteen functions: it is given to somebody, taken up, shown and put away; it shoots;
  it waits for a sprint's clip and hears its end; its user dies; three questions about it; and a world has it. A shot is one
  function now: where it goes, its pellets, what the mechanism adds, the rounds, the recoil, the spread, the wear.
- A world's bytes are parsed whole before any of them is used (`Saved`, `SavedInHand`): which ammunition, how many rounds and
  which way of firing are bounded there, where four hooks of patch 115 corrected them one by one.
- 23 hooks are gone, most of them into plain calls: the mechanism's four, the flamethrower's shot, the second sight's end,
  those four guards, and all that 2b had at the spread, the breath and the recoil that only a shot or a world called. Patch 482
  has no hook left: the breath is called by the gun.
- Still the game's: a gun's constructor and its config, how a bullet begins, the flash, the clips, and the object of what it
  does, which saves and loads itself.
- What hangs on the tick's length (rule 7): nothing here. A shot has its own time.
- Proof: `check_gun_life_026g.py`. A gun is given to somebody and taken up; they do this and that, shoot, sprint and die; it is
  saved and loaded; it is put away. What the game's own parts are told is written down and compared too, in its order. Of 240
  changed sums, products and branches of the original 217 are noticed; the other 23 change nothing, each with its reason there.
  The older checks that called into the middle of these functions call a whole shot, save or load now (`gun_user_026g.py`).

**2e, what a gun does: how** (2026-12-24).

- Eight things, of twenty makes: a pistol and a pair of barrels reload and shoot with clips of their own, a gun loaded round
  by round and a throw have three parts each, and every one of them exists twice, plain and with sounds. The original has
  about ninety functions for that, in four layers of classes. Here a state is one type (`State`), whose class says what it
  does, how many clips it has and where its sounds are, with one function each for its beginning, its tick, its end, a clip
  that is over, a shot, and a world. The rules behind them are plain Rust: `Burst`, `Loading`, `Throwing`.
- The objects are the game's still, and so are their clips and sounds: how a user's arms are drawn reads them. Nobody calls
  their methods any more but for that.
- 26 hooks and one changed branch are gone; four took their place, where a clip tells a state something. The twelve guards of
  patch 115 are rules of the type: a clip past its class's is none, a grenade past its set's is none. Patch 205's five are a
  reload that hears its magazine seated. Patches 59 and 417 are what a throw holds and how a pair of barrels shoots.
- What hangs on the tick's length (rule 7): a throw and a gun loaded round by round go on to their next part once a tick, and
  a burst looks at the trigger once a tick. At another tick these pauses would be other ones.
- What the game's classes of a state with sounds wrote of the match inside their own functions is the type's (read again
  2026-12-30, #5145): a reload's round out of the chamber (0x250F5B, 0x252FBB) is `Rounds::unchamber`; with which clips a
  pair of barrels or a pistol shoots (+16Ch: 0x2529F9, 0x2533E9, a world's 0x252B48), that a hidden gun is not away yet
  (+12Ch: 0x250B69, a world's 0x250C57) and that a strike's first clip is not over (+158h: 0x25430E) are `State::begin` and
  its load. Those functions are gone whole; nothing of them stayed native.
- Proof: `check_gun_states_026g.py`. A gun is told to do one thing after another; its clips tell it that they are over, that
  they shoot, or that they are another's; its user lets go of keys, chooses another grenade, dies; a world has it in the
  middle of that, and it goes on from there. Nine older checks had called into the middle of these functions, and have a
  whole gun do it now.

**2f, how a player stands and moves: how** (2026-12-24).

- Two rules in `crates/game-core`: `posture` (standing, running, sprinting, crouching, walking crouched, jumping, dead: what
  comes after each and whether it may now, and the parts of a jump) and `pace` (how fast that goes, and how much the last hits
  slow it). The original has a machine of seven state objects for every thing in somebody's hands, with a predicate bound for
  each of about forty ways between them. Here it is one enum and one `match`.
- A jump is a leap (on the spot, out of a run, out of a sprint, each its own way) in one part of three: it begins, falls,
  lands. The body leaves the ground when its clip says so, so the clips still have the last word (item 2 of the list
  above makes them a function of time).
- The objects are the game's still: what draws the arms and legs reads them, and a world has their numbers.
- 14 hooks are gone: the speeds' five (Adrenalin, Oxygen Rush, Fleet Foot, the trousers' and the boots' rolls), the artefact
  hunt's, the two that kept slowing hits off whoever has an active Spring or Unflinching, and what 1h, 2a and 2c had where
  only these functions called it: on ground, landed, may jump, has stamina for it, carries too much.
- What hangs on the tick's length (rule 7): who sprints, jumps or crouches is asked once a tick, and each part of a jump lasts
  whole ticks but for what its clip ends. The speeds are per second. A hit is felt for a time, whatever the tick.
- Proof: `check_posture_026g.py`. A player with a gun or a battery runs, sprints, crouches, jumps out of every way to go, tires,
  breaks legs, is hit, loses the ground and dies; the clips tell of steps and of a jump's parts, on time or not; a world has
  them in the middle of that. Other rows ask how fast they go every way and what the last hits do.

**2g, a body and what hits it: how** (2026-12-24).

- Three rules in `crates/game-core`: `body` (a part's health, how it comes back, and what is wrong with it for a time), `hit`
  (what of a hit gets through to a part, and what it does there) and `armour` (what a worn piece adds to the parts it covers,
  and how it wears). A hit's way is written in one function, in the order the original has it: who is safe, whose damage
  counts how much, what protects the part, its armour, its health, what breaks, bleeds or hurts, and what is passed on to
  other parts.
- Between the lines of that way hung thirteen hooks of ours, some of them three patches deep: the kill with a gun's stock,
  Blast Drill, Bear Trap, blast protection, the shared Onyx and Lifebone, isolation, a drug and a held breath that a hit ends.
  They are calls in that one function now, and their order is the order of its lines.
- A body's parts stay in the game's memory, and so do the pieces: they are made, saved and loaded by the game, and the
  interface reads them. Who listens to wounds and to healing is told as before.
- A hit can come on a thread of the bullets' own. Nothing here keeps anything between calls.
- What hangs on the tick's length (rule 7): how much a part heals in a tick is counted in ms, so two half ticks heal what a
  whole one does, but for a rounding.
- Proof: `check_body_026g.py`, `check_player_hit_026g.py` and `check_armour_026g.py`. Bodies with random parts, kits and pieces
  live, are hit by everything the game has, heal, are saved and loaded. All 120, 178 and 51 changed sums, products and
  branches of the original's are noticed, but for those named there with their reason.

**2h, bullets: how** (2026-12-24).

- `game-core`'s `bullet` is one bullet from its shot to its end. Its path is made of stretches, one from the shot and one from
  every wall it goes through or off, and a place on it is a function of time alone. That is the original's own good idea, and
  what makes rule 7 easy here: any tick looks at the same path. Only the straight pieces a tick looks along are cut otherwise.
- `bullets` says which of them fly on, `blast` whom an explosion hurts. What is there to be met is asked from the match, by a
  trait: the physics world's rays now, any other world's later.
- A bullet and the pool it lies in stay the game's memory, and so does the queue of what is shown of it: another thread draws
  from there. What a bullet leaves behind (marks, sounds, sparks, its trail) is asked for by the game's functions, in its order.
- Nineteen of our hooks and three changed instructions on that way are lines of it now: hits at the millisecond a bullet
  crossed a player, no falloff of what it pierces, every wall's price, lamps, ragdolls, bolts, pressure.
- The original ticks more than 255 bullets on several threads, with other results. A match has room for 192: that way is gone.
- A bullet's tracer number (+8Ah) stays the game's (2026-12-30, #5145): `game_world`'s add and remove of a tracer (0x25B6B0,
  0x25B790) give it a place in the scene's table, counted on by the process (0x2260AD0) and not by the world. No world has
  it: a loaded bullet has none. The rules read it only to say whether there is a tracer to take away.
- Proof: `check_bullet_flight_026g.py`, `check_bullet_manager_026g.py` and `check_blast_026g.py`: 20,000 bullets among made-up
  walls and bodies, whole matches of them, and blasts. All 683, 74 and 58 changed sums, products and branches of the original's
  are noticed, but for those named there with their reason.

**2i, what a player carries: how** (2026-12-24).

- `game-core` has three things: `medicine`, that works for a time and is over; `oxygen`, a tank that spends its air while it is
  on; `artefact`, that is in one state (nobody's, growing in a container, grown, carried, active, its player dead).
- None of them changes a player by itself. They put what they give on the lists of 2a, and on two lists of a part of the
  body: who protects it, and whom it asks how it heals. When they are over they take it back.
- What a Spring, a Lifebone and an Onyx are is only what begins and what ends with their states. The states, the press that
  fires all of a kind, the cooldown and the wear are every artefact's, written once.
- A container's search is one question (may this player) and one time (how long), and the artefact's change of hands at its end.
- Twenty-eight of our hooks, and most of what was assembly for patch 54, are plain calls in these.
- A world takes an artefact in (slot +70h; 2026-12-30, #5145): which world it is of (+248h) is written by Rust, where each
  kind's own class had that store in its function (0x25EB64, 0x25F0B4, 0x25F5F4, 0x25FB34). The class keeps what it does
  after it: its drawable goes to the end of the scene's list. The Onyx's end (0x260810, which empties its lists of parts and
  protectors) is a destructor and stays.
- Proof: `check_carried_026g.py`, `check_artefact_base_026g.py`, `check_artefact_kinds_026g.py` and
  `check_artefact_container_026g.py`: used, worn, hit through, saved and loaded in the middle of it, by players with random
  skills. All 127, 41, 89 and 46 changed sums, products and branches of the original's are noticed, but for those named there
  with their reason.

**2j, the rules of a match: how** (2026-12-24).

- What a rule decides is a type of its own in `game-core` that knows nothing of the game's memory: `statistics` and `kills`
  (what counts, for whom, and how much), `respawn` (who comes back when, and at which points), `time_limit`, `tickets`,
  `batteries` and `deliveries`. The client reads its memory into them and writes the answer back.
- Chance is a part of the rules: `order` has the game's generator, its shuffle and its sort, which puts equal ones in an order
  of its own. Every game of a match must draw the same.
- A rule that told another something reads again what that may have changed.
- Our modes that hold, make or refuse a respawn (Freeze Tag, Artifact Hunt, Free for All, the shooting range, kit changes,
  points with a body on them) are asked in one place, in one order, where thirteen hooks and two pieces of assembly were.
- The rules are still made by the game's code from the game's configs.
- The client's time rule is ticked by a function of its own (0x267AA0, which its constructor stores over the core's,
  0x267A75). It calls the step, which is Rust, and wrote the rule's clock itself after it (+130h, 0x267AB5; a world has it):
  that store is Rust's now, where it stood (2026-12-30, #5145). The function keeps what it does then: the camera of the
  match's state.
- Proof: `check_match_statistics_026g.py`, `check_respawn_rule_026g.py`, `check_match_rules_026g.py` and
  `check_batteries_026g.py`: whole matches of made-up events, saved and loaded between them. All 180, 115, 52 and 138 changed
  sums, products and branches of the original's are noticed, and 276 with the batteries' part of the statistics, but for those
  named there with their reason.

**2k, a player's tick: how** (2026-12-24).

- Two files say in which order everything comes: `player_tick.rs` and `player_input.rs` of the client patches. Every line is
  a step of the game's or a patch of ours. What was sixteen hooks in the middle of these functions, one of them with ten
  patches behind one another, is a call in its place.
- The rules are in `game-core`: `walk` (where a body goes along with its clips, and in the air as the keys steer it), `hands`
  (which gun the keys ask for, which key went down or up) and `landing` (what a fall does to the legs).
- A step of the world has two halves. Before the bodies go, the inputs that came for it are applied, each at its own time,
  and then the tick; after, the player stands where the body came to.
- What only this called is Rust with it: whom one looks at to spot them, what one uses, what the hands hold next, who hears
  of a walk. The clips, the effects, the interface and the death are the game's still.
- What hangs on the tick's length (rule 7): a body goes as far as its clips went in that time. What the hands do next, what is
  seen and what is used is asked once a tick. How fast a player is said to be is a whole tick's.
- Proof: `check_player_tick_026g.py`. Players with two guns and a battery are taken through steps of the world, with inputs
  on time, late and too early; they press every key, change hands, spot, use, land at every speed, kill themselves and die.
  All 197 changed sums, products and branches of the original's are noticed, but for those named there with their reason.

**2l, grenades and traps: how** (2026-12-24).

- Two rules in `game-core`: `grenade` (when one goes off, what a touch does to it, how it leaves the hand, what its thrower's
  skills make of its blast) and `trap` (what it is and for how long, whom it spares, how far its disarming is, which one of a
  set is laid next, on what ground one stands and how it is turned).
- A set of either is an item with all its things in it from the start; each of them is in the world only between its throw or
  its laying and its end. What a trap becomes is one function, `turn`: it lets go who disarms it, leaves the physics world, and
  knows from the set how long it stays what it is now.
- Our own skills for traps (Sapper, Rearm, Trophy Trap) and the gun's stock that disarms one are lines of that code, not hooks
  in the middle of the game's.
- Still the game's: how both look and sound, and their configs. The sensor that says who steps into a trap, and what it is to
  be used by somebody, are shared with zones and containers (2m).
- What hangs on the tick's length (rule 7): a trap's clocks go on by the ms that passed, but only at the end of a whole tick,
  and a fuse ends at the start of one, as in the original.
- The game's own grenade stops its fuse and goes off by functions of its own (0x2484A0, 0x248720), which had the core's
  part in the middle and did not call it: out of the world's ticks with no time to go off (0x2484C0 to 0x2484DC), and
  spent (0x248758). Both are one rule now, `Fuse::after`, called where they stood (2026-12-30, #5145). The class keeps its
  model in the hand, the mark on the ground, the particles and the sound; the getter of the set's holder before the first
  (0x2484AA) stays too, whose answer nobody reads.
- Proof: `check_grenades_026g.py` and `check_traps_026g.py`.

**2m, sensors, zones and what is used: how** (2026-12-24).

- A sensor is some shapes and who is in them. Once a tick it asks the physics world whom its shapes meet, tells its owner who
  came, who is there and who left, and forgets the dead. A trap, a zone of an anomaly, a base's zone and the bots' and modes'
  volumes each say what they do with that in one place, `Watcher`.
- The rules are in `game-core`: `zone` (how much it hurts, by how deep somebody is in it and how fast they go, and when it does
  so next), `reach` (how deep somebody is in a shape), `curve` (the curves of a config), `anomaly` (which state comes next,
  which zones of it are on, when an artefact grows and in which container) and `ammo_crate` (whom one serves, how long it takes).
- What everybody can use has one list of who uses it and one way to be saved: batteries, containers, crates and traps.
- An anomaly is told of a player who walks, runs, sprints, jumps, shoots or is hit in one of its zones. The first three give it
  energy by how long they do it, the others at once; a state may wait for a shot too. A kill it is never told of, though its
  configs have a number for it.
- What hangs on the tick's length (rule 7): a zone that hurts all the time hurts by the ms that passed, one with an interval at
  the first tick after it. Who is in it is asked once a tick.
- The game's own zone stores a tick function of its own over the core's when it is made (0x298A8E): it is one jump to the
  core's tick (0x299480), which is Rust. Nothing of the match is computed there (read 2026-12-30, #5145).
- Proof: `check_zones_026g.py` (anomalies, zones and bases with players who walk through a real physics world that each exe
  makes: `live_physics_026g.py`), `check_usables_026g.py`, and `check_traps_026g.py` for the sensor and the use of a trap. All 393,
  37 and 227 changed branches of the original's are noticed, but for those named there with their reason.

**2n, batteries: how** (2026-12-24).

- What a carrier does with a battery is one machine in `game-core` (`battery::Action`): take it, carry it, put it away, and the
  two strikes of patch 143 with their swings and recoveries, which were states added to the game's machine by hand. What comes
  next is one function of what they do now, whether its clip is over, and what the carrier is about.
- The game's state objects stay where they are, because a world names a state by its place among them; their work is Rust. The
  world's format is the same.
- A battery that lies follows its body, and is put back where it last was safe when it falls out of the map. It is let fall
  with ten times the speed of the hand, as before.
- A container is who may use it, for how long, and which batteries are in it. The rules of the modes (2j) hear of every one that
  is put in or taken out.
- What hangs on the tick's length (rule 7): a clip that ends between two ticks is over at the second. A use takes its time in ms.
- Still the game's: how a battery is made and read from its config, its clips by name, and its camera.
- A battery taken out of a container is of none (+1A8h), and one put in is the last of its list. The game's own classes
  had both in the middle of their functions (0x246BA0; 0x295F8F to 0x295F9A, and the list's growth behind it): they are
  Rust's, called where they stood (2026-12-30, #5145). Where the list has no room the game's allocator makes more, asked by
  Rust (0x1DBB0). The classes keep the models: one into the hands, one at the container's place for as many as it had.
- Proof: `check_battery_026g.py` (a life of a battery in a physics world that each exe makes, and its containers),
  `check_battery_hit_026g.py` (the strikes) and `check_batteries_026g.py` (the rules).

**2o, what a player has: how** (2026-12-24).

- `Supplies` (`vostok/supplies.rs`) is the one owner of an inventory's 23 slots: only its `set` and `remove` change what one
  holds, with the reference to it, whose it is and that the whole weighs otherwise. What wrote the slots, the weight or the item
  in hand by itself before (batteries, crates, containers, pickups, the player's input and tick) asks it.
- The rules are in `game-core` (`supplies`): which slots are whose (guns, rounds, pockets, what is worn), how much of what they
  own comes into the match and goes back, what a crate still has for them, how many artefacts a kit takes and which goes when
  another is put on, and what it all weighs.
- An item of no class of its own is patch 518: how it wears, is filled up, saved and loaded. Those with a class (medicines,
  tanks, artefacts, grenades, traps, guns) begin with that and go on with their own.
- That the back has no key (patch 254) and that an artefact's number past the world's list loads as none (patch 115) are lines
  of that code now, not hooks.
- The world's format is the same.
- What hangs on the tick's length (rule 7): nothing.
- Still the game's: how an inventory and an item are made from their configs, and their end.
- Proof: `check_inventory_026g.py`. 280 of the original's 307 changed branches are noticed; the others are named there with
  their reason.

**2p, a player's life: how** (2026-12-25).

- Three patch modules hold an order, and nothing else: `player_life` (519) that of a birth, a death and a removal, `player_state`
  (520) that of a player's bytes in a world, `player_events` (521) that of what a match is told. What eleven other patches hung
  on these functions as hooks (starting guns, artefacts, second sights, the observer's view, weapon statistics) are lines there.
- A world's format is the same, to the byte: the records of other patches stand where every game looks for them.
- A hit, a kill and a shot are told by the code that makes them (2g, 2e). The three functions keep their place in the exe for
  the checks that call them alone.
- What hangs on the tick's length (rule 7): nothing.
- Still the game's: how a player is made from their config, their bones and which clips they play.
- The game's own class of a player (2026-12-30, #5145). Its death (0x1F28E0) is Rust whole, since this part. Who came with
  no gun holds the class's own object (+0F47Ch) as what is in the hands and comes next, shown and with its clips chosen:
  the class had that after the birth (0x1F25A4 to 0x1F25EF), and it is a line of the birth now (`hold_own`), called where it
  stood. The class keeps its own fields after it. No match has such a player.
- Who shows a player's effects to this game (+3A0h, and the effect player's +390h; `set_effect_presenter` 0x1F3740) stays
  the game's. It is the first-person presenter for whom this game watches and a third-person one for the others, so two
  games of one match differ in it, and a world has it only in the part each game writes for itself.
- Proof: `check_player_life_026g.py` (born, moved about, killed, saved, loaded into another player and taken out; all of the
  original's 94 changed branches are noticed) and `check_player_events_026g.py` (53 of 54).

**2q, a match's world: how** (2026-12-25; this section written from the code when the parts were put on main, 2026-12-30).

- One rule in `crates/game-core`, `step`: where a world that is at one time and goes on to another stops next. It stops at the
  end of the step it is in, and on the way at each time at which what a player does changes (`Steps::next_stop`). With it
  `Places`, who is in the world, a bit each.
- Two patch modules hold an order, and nothing else. `world_step` (522): at a stop where something changes, who comes and who
  leaves; then the world passes to the stop, its seven tick lists in their order (`vostok/ticks.rs`); at a step's end what it
  is then is kept in a state. `world_state` (523): the parts of a world in the game's order, into a state and out of it: the
  players, the bullets, the statistics and the rules, the things of the map, the effects.
- Who was in the world when is a list of its own (`vostok/presence.rs`): a world of the past is loaded with those who were in
  it then, and they come and go by it as it is loaded.
- In place of patch 295 (the count of loads, first at a load's start) and of the hooks patches 109 and 210 had at a load's
  start and end: they are lines of `on_load`.
- What main had hung on these functions since is called from here (2026-12-30): patch 425 where a place leaves and where one
  comes, patch 494 before each step and after the last of a move.
- What hangs on the tick's length (rule 7): this is where the tick is. A step's length is one constant handed to `Steps`
  (`Tick::MS`, 50 ms); when the first one ends the world says.
- `-dump_hashes` (tick_events 0x2D2432..0x2D254C): at every stop the world is laid into a state that is nobody's, on the
  stack as in the original, and that state's hash is a line of the game's log (`hash : <s>.<ms> 0x<hash>`, the channel
  `atomic_tick`). Two games that play one replay are compared by those lines, and `SKHID_WORLD_DUMP` writes the world
  from inside that hash. The first writing of the step had left it out: no replay could be compared (found 2027-01-02).
- Still the game's: which state a move goes back to and to which time (`move` 0x2D2E40), the states' memory, the inputs'
  events, the nodes of the tick lists and what the game's own things do when they are called, the effects' player.
- An effect that begins is made by the game's own classes: their constructors set the core's part of it (+0Ch to +2Ch;
  0x2AE020, 0x2AE1E0, 0x2AE300), and who emits it counts a reference to it (+1Ch; 0x299D70, 0x29A020, 0x29A250, 0x29A5E0).
  They stay as they are (read 2026-12-30, #5145): when and which effect begins is the effects' player's, which is the game's
  still, so no Rust makes an effect.
- Proof: `check_world_026g.py`. A match in which some come and leave at any time goes on to a time and keeps what it is at
  each step's end; an input may come late; the world becomes one of the states it kept and goes on from there. Who plays,
  the rules, the things of the map and what goes by the world's time are stand-ins that say what they are asked.

**The match's state in Rust: how** (2026-12-30; the bullets are the first part, and the pattern for the other eight).

For the match this replaces rule 3 (the owner, 2026-12-30): a part's state belongs to Rust, laid out for the simulation, and
native code gets a shim that does not decide the layout. Why: a load and a save walked objects and wrote bytes, on every frame
and every tick played again (#5145).

- **The host** (`vostok/match_host.rs`). One `World` of `match-state`'s columns, one `Ring` of kept worlds, the match's
  `Setup`, a second world for one read of another game, and the shells' records, in one room the process gives when the
  first match begins (VirtualAlloc, once; every later match uses it again, emptied at a match's start and end). One lock
  holds it; everything goes through `match_host::with`, and nothing of the game is called inside: an adapter takes rows out,
  calls, puts the answer back.
  - *When.* The state is the match's own: it begins where a match is made (`match_core.made`, 0x2D5603 in
    `pvp_match_core`'s constructor, before the bullets' manager and the world), and ends where the game's world has
    unloaded the match (`match_core.unloaded`, 0x1F8B5E in `game_world::unload`, where `pvp_match_core::unload` returns:
    every part has let go of what it had of the game by then, the bullets at `bullets.forget`). The hooks are patch 523's
    (`world_state.toml`). A match's destructor is no end: a match is a resource, destroyed when its last reference goes, which need not be
    before the next match is made.
  - *Who takes what.* A part's adapter takes its own rows and the setup to read, through the part's accessor
    (`Host::bullets`, `heads`, `items`, `rest`, `trees`, `statistics`, `objects`, `rules`, `effects`), never the world. Who
    copies a world: the world's save and load alone (`Host::keep`, `Host::restore`). Who writes the setup:
    `vostok/match_setup.rs` alone (`Host::setup`).
- **The setup** (`match_state::Setup`, #5152's tables; `vostok/match_setup.rs` fills it). What the rules read that no world
  holds: fixed for the match, the same in every game, never kept. It is emptied where the match is made and filled from
  where the game has each thing: when the match is ready (`match_setup::at_start`, at `match_core.insert`: the place for
  every table that is fixed with the roster and the map; today the world's gravity alone), and for a gun and its rounds
  where one of that name is first met (below). A late joiner's tables have no hook yet: no table needs one today.
  - *Settings are of the setup* (2027-01-02, from the replays: a console setting's word in the exe's data holds the
    exe's default only until the game reads `startup.cfg`; a port that wrote the default as a constant computed what
    revision 118 does not). Of the 237 console variables the exe has, 44 are read by code that is Rust now. Those a
    match computes with are read once, where the match starts (`match_setup::at_start`), from the game's own words,
    into one row of the setup, and the rules take that row as an argument: no constant in Rust stands for one, and
    every game of a match has the same values by construction, as it has the same roster. They are:
    - the jumps: `jump_prepare_interval_length` (0.1 in the exe, 0.040 in the game), `short_jump_transition_time`,
      `long_jump_speed_factor`;
    - a shot: `dispersion_bullet_sigma`, `dispersion_buckshot_sigma`, `ammo_switch_delay`;
    - what a player may use: `usable_objects_detection_distance` (2 in the exe, 1.80 in the game);
    - the character controller's 28 (`cc_step_height` 0.6 and 0.80, `cc_wall_full_slide_dot` 0.9 and 0.50,
      `cc_wall_slide_bouncing_factor` 0.001 and 0.080, the other slides, slopes, margins and speeds);
    - the length of a bullet's trail, `bullet_tracer_exposition` (shown alone, and read by the flight's rule);
    - not a match's (a view's, read where they are used): the hands' and fingers' transition
      times, the hit mark's factor; the legs' two (`ik_foot_capsule_radius`, `ik_adjust_hip_position`) are a match's
      only if the feet a world saves hang on them, which is to be read with the turn's record.
    The original read each word where it used it, every time. A setting changed on a console in the middle of a match
    so changed what that one game computed from its next use on, and its world parted from the others'. With the row
    the setting is fixed for the match: a change takes effect at the next match's start. The row
    (`match_state::setup::Settings`) is written where the match is made (`match_setup::made`, `match_core.made`): a
    setting is the game's own and hangs on nothing of the match. It has the trail's today, the one setting a rule of
    the built parts reads; each of the others comes with the rule that takes it, and the check of that rule sets the
    word to another value before the match is made, so a constant fails it (the flight's check does).
  - *The inputs* are a table of the host beside the world, as the setup is (no world saves them): by place, sorted by
    time, the step's index a derived cell. Not built: it comes with the rest's part. Before anything reads it, a
    generated test holds it to the game's list over every writer (the sorted insert, the local path, the eviction of
    the oldest, a replay's seek); nothing about when an input is applied changes, only how it is found, and the proof
    is the same replays with forced rollbacks, hash for hash.
- **A kept world is in two places until the last part.** `match_host::OURS` names the parts that are Rust's (the nine of
  `match_state::world::Part`: heads, items, rest, trees, bullets, statistics, objects, rules, effects); it is the one switch.
  The game's kept state stays, and the game still decides which state it makes and which it goes back to. Each of the game's
  states has a room of the ring, found by the state and never by a time, so a room lives exactly as long as the state.
  - A save (`world_state::save`, every step's end): for a part that is ours, `Host::keep` at the part's place in the order.
    A copy of its live rows; no walk, no bytes in the state.
  - A load (`world_state::on_load`: every frame, every rollback): `Host::restore` at the part's place in the order. A copy
    back; a load of a state whose part was not kept stops the game.
  - A world of another game (a join, a resync, a replay's key frame) is read where the game reads it, whoever calls
    (`world_load.read`, the start of `game_world_core::deserialize` 0x2D0B70: a 0xE8's two loads after patch 87's check, and
    `replay_seek_to`): every part that is ours from the world's bytes, by `match-state`'s reader of that part alone
    (`match_state::wire::part`, one function a part, so the game holds no reader of a part that is not ours), into the
    host's second world. The context is the one patch 87's check reads a world with (`world_check::read_with` over
    `Match::context`, the one place a context is made): a part whose reader needs more of the match adds it there, for the
    check and the read alike. The game then loads the state it read the world into (`history_item.resolves` is 1): the
    first part asked gives every part of ours the ring's room of that state, and from there that state is a kept one like
    any other: its load, and every later load of it, is the copy. A part that binds what it read to this game's things (a
    bullet to its gun) does it at that first load and keeps the part again (`Restored::Read`).
  - Where the game writes a state as a world's bytes (`game_state_history_item::serialize` 0x324BE0: the hash of the event
    horizon's state, the upload, a mismatch's dump), the game's writer of the part is handed a record of its own layout whose
    bytes are the kept rows written by `match-state`'s writer (`world_bytes.bullets`, before 0x323F90). The bytes stand where
    they stood: the format does not change. The other parts' writers are 0x324090 (statistics), 0x324210 (objects), 0x324110
    (rules), 0x324310 (effects) and, for a player's four parts, 0x33FDE0.
  - What a patch of ours keeps in a section beside the section's owner (the lamps and the fire, behind the bullets) stays
    bytes in the state until it is rows too: written behind, read behind, and put behind the part's bytes where bytes are made.
- **The shell.** What native code, or a patch that is not the part's own, still reads of a thing in place gets a record in
  the game's layout that Rust writes before anything is called with it. Nothing a match computes is read back from a shell,
  but what a call's own callee answers in the record it is handed: who takes a bullet's hit writes the most the bullet's
  hits did to a body into it (`hit_impl` 0x2D9C84, `hit_body_part` 0x2E50EC: the one number of a bullet that another
  part writes), and the flight takes that number into the bullet's rows when the call is back
  (`bullet_flight::dealt`, `deals`). So a hit's receiver needs no bullet that "is the one that flies": any record
  handed to it is its in and out.
  What goes through a function is a replaced call instead. For a bullet: one record for each bullet in the air (the whole
  8Ch bytes: who takes a hit, the statistics, our ray, mark and hit-marker patches read most of it); the tracer's number in
  it is the game's own and is only handed back to the game; a bullet keeps its shell, and so its tracer, over a load. The
  manager's three words (time, chance, next id) are written to the native manager the same way, and a word the game changed
  there stops the game. What a shell names of the game is no state either: its shooter's player (the game's own lookup by
  place, each flight), a live gun of the bullet's config (the host notes one where a gun is met and forgets it where it is
  destroyed, `sights.destroyed`), and the data of a stack of the round's kind in that gun's list now.
- **A thing by its config.** What a thing is made of is an id into the setup, given once, and its system reads the setup's
  rows by it: no walk of native objects in a pass. For a bullet (the owner, 2026-12-30): its row holds the ids of its gun
  and its round (`bullets::Config`), fixed at the shot, and it flies by `Setup::rounds` (the round's flight with its
  barrel's share, its damage and the least of it, what a wall's armour is divided by, its mass, its kind of hit). A gun of
  a match is one of a closed set, whoever holds it: a kit's own (place, kit, slot: a gun picked up is its first owner's
  still), a ladder's, a desk's (`weapon_pickup::Recipe`; `setup::GunIx::of` is that name as an id, the same in every game).
  The slot's gun is named by the place's synced pickup record and its kit (`match_setup`). A round is named by its gun and
  its ammunition's kind (the item's number in the dictionary), never by its rank in the gun's list: a gun in other hands
  has its list in another order. A row is written where a gun or a round of that name is first met: a ladder's and a
  desk's guns are not made when a match starts. The bytes name a bullet's gun and round by place, slot and rank still,
  kept in the row for `encode` alone; a bullet read of them is bound once, by the gun that slot holds at that load and the
  kind of the stack at that rank of its list, as the original bound every bullet at every load. A blow's damage is the one
  number that is no config: it goes through its shooter's kit's modifiers as they are when it is asked, as in the
  original.
- **The steps for a part**, each a commit that compiles:
  1. *Who touches it.* Its rules, the other parts' rules, the game's code outside the rules, our patches.
  2. *Outside writers move.* Every write from outside becomes a call of the part's owner. For the bullets: the most a
     bullet's hits did (a body's hit wrote the bullet; it says it through `bullet_flight::deals`), and a grenade's id, which
     is of the bullets' count (`Bullets::next_id`).
  3. *Rows.* Its columns in `match-state`: what a world's bytes say, and what the game carries between loads that they do
     not (a bullet's place and speed, its round's drag), each said to be no byte of a world, with who writes it after a read.
  4. *The system.* The rule of `game-core` runs on values taken from the rows and put back. What is a function of the rows
     alone is a pass over the hot columns alone (`bullet_manager::place`: where each bullet is, after every load). What
     the compiler made of it: the arena is built for size, so the rule's two functions are called for each bullet and
     count in single floats (`mulss`, `addss`, `subss`, `divss`, `maxss`); nothing is packed, and nothing is fused (the
     target has no such instruction). Four bullets at once would need the pass built for speed and the rule without
     branches over columns of x, y and z; the flight itself asks the world and takes the match's chance in the
     bullets' order, and stays one bullet after another.
  5. *Save and load through the ring*: the part into `OURS`, its native save and load deleted, its bytes' writer hooked.
     With the part in `OURS` the host reads it of another game's world by itself; what the part's reader needs of the match
     goes into the check's context, and what its rules read of configs into the setup (`match_setup`).
  6. *The shell*, as little as its readers need.
  7. *Native code gone*: `tools/port gone`. For the bullets the pool, its allocator and the bullets' own save and load went.
- **Bounds.** A table's bound is the game's own where the game has one (192 bullets: the pool, read at a match's start and
  held against the table), and a full table stops the game with the table's name.
- **What the other parts need**, seen on the way:
  - *Heads, items, rest* are one native save and load of a player (`base_player`'s, one call a place); they come apart only
    by hooks inside it, or move together. A player's object is the game's client object too, and the game's own code calls
    its methods and tick delegates: its shell stays an object, with far more read in place than a bullet has.
  - *Trees* are the nearest: part A6 already keeps a tree as a copy of its own.

**What each part costs, and the order** (2027-01-02). In instructions, which no load of the machine changes; nothing here
is a time.

- *Before* (revision 118, a replay of 16 places seen from above, 244 loads and 96 saves a second, the game thread's
  sampled stacks of 2026-12-31 on a quiet machine; issue #5145's harness). A part's share of a load and of a save is
  measured (22,749 samples of the thread, 2,994 in loads, 615 in saves). Its instructions are an estimate: the thread's
  counted 149.7e9 instructions of the same 45 s shared out by samples, as if every function ran at the thread's mean
  instructions a cycle. A sample is a part's when the first frame below the world's load or save that names a part
  names it.

  | part | a load, thousand instructions (share) | a save (share) | what it is made of |
  |---|---|---|---|
  | rest | 643 (35.9 %) | 121 (13.0 %) | the head's bone after a load 263, the body parts 175, the controller put into the physics world 43, the turn samples 44 |
  | items | 584 (32.6 %) | 312 (33.5 %) | the guns made active with their clips' listeners 227, the trees put back 83 (they hang under the inventory in the stacks), a gun and its states read 53, armour 44 |
  | objects | 262 (14.6 %) | 120 (12.8 %) | every anomaly's sensor asked anew who is in it 191, the anomalies read 67 |
  | heads | 69 (3.8 %) | 67 (7.2 %) | the profile's amounts 47 of a save |
  | bullets | 62 (3.5 %) | 12 (1.3 %) | every tracer made again 41 (revision 118's: they are rows since) |
  | rules | 60 (3.4 %) | 23 (2.4 %) | the batteries put where they were 30 |
  | effects | 43 (2.4 %) | 8 (0.8 %) | |
  | statistics | 34 (1.9 %) | 42 (4.6 %) | |
  | trees | 1 | 3 | a block's copy since part A6 |
  | nobody's, and stacks that were not rebuilt | 35 | 224 | |
  | **all** | **1,792** | **932** | |

- *The order*: the players' three (rest, items, heads: one save and one load of a player, so they move together), then
  the objects, the rules, the statistics, the effects. The trees stay a block's copy until the animation reads columns:
  a tree copied is 455 cycles and read of bytes 25,100 (part A6's numbers).
- *What the table says.* Under half of a load reads bytes. The rest is worked out of the state again at every load, and
  every drawn frame loads the newest kept state: the head's bone (263), the guns made active (227), the anomalies'
  sensors (191), the trees put back (83), the controllers put (43): 807 of 1,792. A copy of rows takes the first half
  away; the second half goes only where a load of a state that was loaded before does not do the work again.
- *What a load makes of a state is kept with it* (`match_host::Derived`, 2027-01-02): a result
  that is a function of the kept state alone is a row beside the state's, no byte of a world, good for exactly the state
  it was made of. A state kept anew has none, nor has one that came of another game's bytes (its room is given it only
  when its first part is restored). Where the work has effects in the game's own objects, the second choice is to do it
  only where the state differs from what the objects have. Of the five:

  | work at a load | which | why | what ends the kept result |
  |---|---|---|---|
  | the eye (`update_head_matrix` 0x2DA4B0: the head's bone by where the player stands, +44Ch) | **kept**: written (`player_kept::head`) | a function of the kept tree, the state's time and the skeleton; it writes 16 numbers and nothing else | the state kept anew; a state of another game's bytes has none |
  | the guns made active (`weapon_core::activate`, the listeners of the player's clips) | not yet: a difference against what the objects have | it writes into the gun, the hands' solver and the lists of who hears the clips, whose order decides the order of what they are told | to be read: whether a gun whose state the load did not change hears the same in the same order |
  | the anomalies' sensors asked anew (`post_deserialize_resolve` 0x31C0C0) | not yet: kept, as the list of who is in each sensor | a function of where everybody is in the state; the list is of the game's objects, which live as long as the match, but a thrown thing's does not | the state kept anew; an object of the list that is gone |
  | the trees put back (patch 569) | not yet: a difference | the tree's block is the state's own copy already; what costs is the listeners disposed and sorted | to be read |
  | the controller put (`walker::put_at`) | stays | a player who moved in the partial tick is put back: nearly every one, every frame | |

  `SKHID_CHECK_KEPT=1` in the game's environment does the full work wherever a kept result is taken and stops the game
  where the two differ: a replay played so is the proof, load by load.
- *The players' three parts, staged* (2027-01-02). The rules of a player compute on the game's
  object today, in some 35 modules. First the kept state becomes rows: a save gathers the object's fields straight into
  the rows (no writer, no bytes), a load scatters them with the calls the load makes today, and bytes are made only for a
  hash, an upload and another game's world (`match-state`'s writer and reader of the part, at `player_history_item`'s
  0x33FDE0 and at `world_load.read`). Then the rules move to the rows group by group, each a commit that can be taken out
  alone, and what a group computes on is no longer gathered. New modules stand beside the parts' own; a part's file
  changes only at the call that takes or puts rows.
- *After: the columns' own side*, counted (`crates/match-state/tests/corpus.rs` with `MATCH_STATE_COST=1`; the
  processor's own count of the thread's instructions, 2027-01-02): every one of the 4,691 recorded worlds of 16 places
  and more (of 9,089 worlds in 146 recordings; 7,167 pass the format's check and all read and write back as the same
  bytes), this crate built for speed on the host. The mean of a world, and the dearest world's:

  | part | kept bytes | bytes of a world | a keep | a restore | written as a world's bytes | their CRC | read of another game's bytes |
  |---|---|---|---|---|---|---|---|
  | heads | 4,756 | 3,903 | 1,596 (1,805) | 1,550 (1,759) | 56,583 (70,119) | 11,261 | 471,837 |
  | items | 10,996 | 4,595 | 1,682 (1,728) | 1,657 (1,715) | 92,640 (101,190) | 13,250 | 623,852 |
  | rest | 9,826 | 7,445 | 2,337 (2,467) | 2,286 (2,404) | 240,086 (321,651) | 21,443 | 614,889 |
  | trees | 13,450 | 3,450 | 5,392 (6,970) | 5,195 (6,773) | 740,497 (1,482,554) | 9,959 | 569,466 |
  | bullets | 848 | 467 | 415 (1,209) | 395 (1,189) | 5,465 (63,690) | 1,380 | 5,744 |
  | statistics | 15,757 | 2,070 | 4,186 (4,400) | 4,103 (4,325) | 235,708 (261,089) | 5,991 | 294,440 |
  | objects | 6,857 | 2,492 | 1,923 (2,218) | 1,879 (2,174) | 92,469 (109,043) | 7,205 | 382,438 |
  | rules | 1,270 | 896 | 714 (838) | 684 (808) | 8,574 (15,120) | 2,618 | 14,944 |
  | effects | 23 | 26 | 126 (128) | 114 (116) | 291 (864) | 119 | 268 |
  | **all nine** | **63,788** | **25,348** | **18,375** | **17,868** | **1,472,318** | **73,229** | **2,977,883** |

  A whole hash of such a world (written and its CRC taken) is 1,542,356 instructions.
  - A keep and a restore of a whole world are 18 thousand instructions each, where revision 118's save is about 932
    thousand and its load about 1,792 thousand (of which about 985 thousand read bytes and 807 thousand are the work a
    load makes of the state again). A copy's instructions say little of its time: 64 KB are moved by a few instructions
    that repeat, and what they cost is the memory's. The time is to be measured on a quiet machine.
  - A hash gets dearer by the rows written as bytes: 1.5 million instructions 20 times a second, against a copy of
    25 KB of bytes and their CRC today. The trees are half of it (their bits are packed one lexeme at a time), the
    rest's parts and the statistics a sixth each. Against it stand 96 saves and 244 loads a second. The writers are
    the place to work on when the parts are there: a tree's bytes change only when its lexemes do, and a part whose
    columns were not written since its bytes were made last has the same bytes (the columns' marks say which).
  - A read of another game's world is 3 million instructions: each of a player's three parts walks the player's state
    from its start again. It happens at a join, a resync and a replay's key frame.
- *The hash of a world is to be taken over its rows* (the owner, 2027-01-02: it need not be a CRC of the world's bytes).
  Who uses the number, read in the server: the games of a match report it for every tick (0xDF) and the server holds the
  reports of one tick against each other (`game.rs`, `majority`, `trusted_crc`); and the server makes the same number of
  every uploaded world's bytes itself (`snapshot::crc`): an upload counts as its game's report, becomes the world that
  joining and resynced games start from only when its number is the majority's of its tick with enough who vouch, and
  the worlds it saves for a look are named by it. The server's bots report nothing. Recordings hold each game's reports
  and uploads. So the number must be the same in every game, and the server must be able to make it of an upload.
  - *Why*: written as bytes for a hash the rows cost 1.47 million instructions, and the marks save little, for the
    trees (a playing lexeme's seconds), the rest, the heads, the statistics (patch 165's milliseconds), the bullets'
    and the rules' clocks are written every tick: about 1.1 million a tick with them. The rows a world keeps are 63.8 KB:
    hashed a word at a time that is 60 to 80 thousand instructions for all of them.
  - *One definition*, in `match-state`, for the game and the server: a part's hash is of the values its rows say of a
    world, column by column and row by row in the tables' order, each table's length first; integers and floats by
    their bits, least byte first. A row whose every byte is said by its value (numbers, yes-or-no, a closed set without
    data, an id or none of one) is taken as its bytes; a row of a state whose variants carry data is taken value by
    value, never its unused bytes; what another crate defines with bytes of its own in a world (a pickup record, the
    second sights, a rule's state) is taken as those bytes. Rows that are no byte of a world stay out: a bullet's place,
    its config and its round's drag (which so becomes a column of its own), and what a load keeps of a state. The nine
    parts' hashes, the world's places and nothing else are combined in the order of `Part`.
  - *The function*: XXH32, word by word in four lanes (its published test values hold the plain version; an SSE2
    version stands behind the same function with the plain one as its oracle). 32 bits are reported as today. Telling
    two different worlds apart is its only task: the server makes the number itself of the bytes it hands on, so a game
    cannot pass a world off by choosing a number.
  - *Made again only when written*: a kept world's part has its hash beside it once it was asked; a part kept while its
    columns were not written since the keep or the load before says which room it is the same as, and takes that
    room's.
  - *The server* reads an uploaded world into rows (it has the context) and takes the same hash; an upload that does
    not read is refused, as its check refuses it today. Until the switch it makes both numbers and compares the CRC.
  - *The guard*: over every recorded world, the hash of the rows read of its bytes is the hash of the rows read of
    those rows written again; a bit turned in the bytes that leaves a world the format takes turns the hash; how
    often two different recorded worlds have the same 32 bits is counted.
  - *The switch* is one commit when the ninth part is rows: what the game reports and what the server compares, with
    its words in the `next` row of `simulation_changes.tsv` and its row in the Differences. Until then the game reports
    the CRC of the bytes, whose writers are not made faster than the columns' marks make them.
  - *Built*: the function and its stream (`match_state::told`); the trait every row type has (`Tells`: what the value
    says, and whether it is its bytes), given to the `row!` rows by the macro from their fields, to ids and to closed
    sets of one byte by two macros that hold the claim to the type's size, to the crate's states that carry data by
    impls generated from their definitions (variant, then its values), and to other crates' rows by the bytes or fields
    those crates write of them into a world; a table feeds its length and every column's live rows (`Keep::tell`, from
    the macros that make tables), a column marked `derived` nothing; a world's number is of its places and its nine
    parts' numbers (`World::number`, `part_number`). What the values are fed to is a trait (`Sink`): the hash's stream,
    or a copy of the bytes, which is the part as its rows lie on a wire (`World::tell_part`); the corpus test holds the
    number of a part's rows to the hash of those bytes. The server's side is `world_number::numbers` (match-server):
    the CRC of an upload's bytes and the number of the rows it reads of them with the context its check takes them
    with. Nothing reports or compares the rows' number yet.
  - *Run* (2027-01-02, the corpus of 9,089 recorded worlds, 7,167 of them read): the number of the same world read
    over another, kept and restored, fed value by value, hashed as the bytes fed, and taken by the server: none differs;
    of 28,668 single bits turned 20,338 leave a world the writer writes, and each has another number; no two of the
    7,166 different worlds share a number (0.006 pairs expected by chance). Counted, a world of 16 places and more: the
    number over today's rows 733,681 instructions (trees 299,459, items 122,377, objects 116,368, rest 85,909, heads
    48,889, statistics 45,246, rules 8,960, bullets 6,053, effects 416) against 1,542,595 for the bytes and their CRC;
    today's check of the bytes 1,390,555. So today's rows, most of them states and options fed value by value, are
    twice as cheap to hash as the bytes, not twenty times: the twenty come with rows that are their bytes (the note's
    three ways a state lies) and a stream that takes a small value in a few instructions (it takes about thirty now).
    Weighed: a world of 16 places is 49,624 bytes as its rows fed (the largest 59,736), 11,833 packed as an LZ4 block
    (the largest 17,837), against today's 25,426 bytes (30,768), which the same packer makes 10,751 (16,048).
  - *What is no byte of a world*, so far: a bullet's `here` and `config` (columns marked `derived`) and its round's
    drag (`Unsaid`, a field that says nothing, so the flight's row is fed field by field). The match's setup says
    nothing: no game asks its number.
  - *The rule the parts' adapters owe it*: rows are the world's values in one form. Two games that would write the same
    bytes hold the same live rows, whatever each did before: a place that leaves has its rows emptied where the game's
    own objects go, a table's order is the order a world lists it in, nothing a pass works out is kept in a told
    column. `match-state` holds to it where it can see (a tree's operands lie by place, a list past its length is no
    part of it); for a part in the game the check is the hash taken twice at a kept state: of the rows, and of the rows
    read of the bytes written of them (a switch of the game's, with `SKHID_CHECK_ROWS`; the generated bullets' test
    does it at every world read).
  - *The fast way and its oracle*: rows that are their bytes are fed whole; `Stream::slowly` feeds every value by
    itself, and the corpus test and the bullets' test hold `World::number` to `World::number_slowly`. No SSE2 version:
    the function's step multiplies four 32-bit lanes, which is SSE4.1's (`pmulld`); made of SSE2's two-lane multiply it
    is about as many instructions as the plain one (counted by hand, not built).
  - *The format changes with it* (the owner, 2027-01-02): at the switch a world on the wire is its rows, cleaned to
    one meaning a field, packed for transport, and the check is the parse of those bytes. The design, with what is
    unclean in today's format part by part, what it buys and costs and how it is staged:
    `docs/notes/world-rows-format.md`. Nothing of the wire side is built before the switch.
  - *Not built*: the hash kept beside a kept part and taken from the room a part is the same as (how often a part is
    unchanged between two ticks is a game's number: the replays say it first); the game's use; the switch with its
    tools (`world_check`'s recordings hold reports, the scripted clients report, the end-to-end test).
- *The head's second stage* (2027-01-02: **written and built**, not played; `vostok/player_rows.rs`): `Heads` is one
  of `OURS`. The head's rows are the kept state, and the game's kept state holds the items and the rest alone.
  - *The check's context has each place's profile* (`world_check::Match`, filled by `world_context` from the match's
    places: the kits a place has a player for, and its profile's item count), so `wire::part::heads` reads a world's
    heads with it, without the kits. The check reads a state's head with the same count, and asks the host's reader of
    the parts that are ours after the format's rules (`Host::reads`): what passes is what is read, by construction, for
    a 0xE8 and for a replay's key frame (`replay.key_frame`, before its load). What no row can hold the format's own
    reader refuses where the bytes say it (a player's effects: `PlayerState::read`), so the server refuses it too.
  - *A save* (`player_rows::save_head`, at the head's place in a player's save): the head is gathered from the objects
    into the rows of its place, the kits from the place's entry. No writer of a value is called (the kits in
    `world_state::save_players`, the pickup record, the head's part of `player_state`, `stamina::write`, the
    inventory's header). The game's own writers of both streams are called where they were, so what this game keeps
    for itself is written as before: the player's effects, who shows them, and a carried battery with its portable
    object. What they write of the world goes into the state's buffer and is taken out again: the effects' time and
    two empty lists (held against the row; anything else stops the game), and the battery's record, which is read
    into its rows by the format's view of it (`wire::decode_carried`). The heads of the places that are not in the
    world are emptied; `Host::keep` keeps the heads where the players are saved.
  - *A load* (`world_state::Loading::players`, then `player_rows::Head`): `Host::restore` before the first player; the
    kits of the place, then each value where its loader read it of bytes, in that order: the pickup record
    (`weapon_pickup::on_load`), the amounts, the life and the look, the effects' time through the game's readers of
    both streams (a reader over twelve bytes made of the row), what the hands hold and take next, the stamina
    (`stamina::put`) and the inventory's header (`Supplies::load_header`, which asks a source value by value: a
    world's bytes or the rows, one function for both orders). A carried battery goes through its own reader, over its
    record written of the rows (`wire::encode_carried`).
  - *A world's bytes* (`world_bytes.head`, `player_serialized_state::serialize` 0x33FD00): the game's writer is called
    with a record whose bytes are the head's, made of the kept rows, then the state's own. A place the state has
    nothing of is written as the game writes it.
  - *A world of another game*: the heads are read where the world is (`Host::receive`), which also notes where each
    state's items begin; behind the state's own reader of a player (`world_read.head`, 0x33FEF3) the head's bytes are
    taken out of the state. Each part of ours is said to be as read the first time its adapter asks it, so the
    bullets are bound behind the heads as they were alone.
  - *The proof in the game* (`SKHID_CHECK_ROWS=1`): a save writes the whole head by the writers it had, at their
    places, holds the rows' bytes against it and takes it out; a load gathers each value again right where it was put
    back and holds it against the row (an object or an artefact the world has none of under its number is none, as
    the loader has it; of a carried battery the number alone). Not held at a load: the kits and the pickup record,
    which are handed on as they are, and a carried battery's record, which its own reader takes.
  - *Open*: a replay on the exe, plain and with the switch. `check_world_026g.py`, `check_world_roundtrip_026g.py`
    and every check that saves or loads one player alone (`whole_life_026g.py`) do not run on this design: they need
    the match's state begun, the heads kept or read into a state's room and restored by the world's load before a
    player's, what a save gathered read back through `world_bytes.head`, stand-ins for the effects' two writers and
    readers that write and take their twelve bytes, and each place's profile in their made-up match (the work log
    has the list).
- *The statistics, when their turn comes* (after the players: under a hash of the rows about 14 million instructions a
  second at 16 places, and the most code in other parts' files). On #5148's exe a save with statistics is 85,461
  instructions and a load 46,516, against 4,126 and 6,332 without (a stand-in match of 16 places, counted under
  Unicorn by the world's part): nearly all of it the writer called for every value of twenty places' records. The
  part's bytes change every tick: patch 165 counts the milliseconds each living place holds its weapon. Its rows are
  gathered from five sources, each with a save and a load of its own today:
  1. the handler's records of each place (`vostok/match_statistics.rs`, `Kept::save_record`, `load_record`: the events
     by kit, the damage received by place and kit, the last hits, the streak, the newcomer's share), its tail (the
     teams' points and batteries, the winner, who is in the match) and the points counted anew at a load (a result to
     keep beside the rows);
  2. the batteries' records (`vostok/deliveries.rs`, `Deliveries::save`, `load`: the distances carried, the nearest
     positions, the owner, the first finder);
  3. patch 92's progress of each battery, written behind its record (`battery_progress::saved`, `loaded`, the
     `SavedBattery` bytes);
  4. patch 165's weapons of each place and who killed whom (`weapon_stats::save`, `load` over `vostok/weapon_stats.rs`'s
     tables);
  5. patch 425's notes of the places that are out (`departed::save`, `load`).
  Its bytes are written by `statistics_history_item::serialize` (0x324090, beside the bullets' 0x323F90 in
  `game_state_history_item::serialize`); its save and load are called from `world_state::save_match` and `the_match`.
- *The bullets, before and after*: a load 62 thousand instructions (estimated, revision 118, of which 41 thousand are
  tracers made again) against a restore of 395 counted and a place pass; a save 12 thousand against a keep of 415; its
  share of a hash about 5,465 + 1,380 instructions counted. What the game's side of them costs (the shells matched by
  id, the manager's words) is counted when a replay plays on this exe.
  - *Items*: a gun's row of the setup (`Setup::guns`) has what the bullets read; the gun in the hands adds its spread, its
    sway and each round's load where the rows are written (`Setup::arm`, `Setup::load`). With the guns' state in columns a
    world's writer can name a bullet's gun by the slot it is in now, and the shell's pointers to gun and round go.
  - *Statistics*: written by every part (a bullet that is over, hits, kills, shots); its owner needs a call for each.
  - *Objects*: two streams (what a world says, and what this game keeps for itself, `things_own`), walked through the
    world's list of saved things; grenades and blasts take their ids from the bullets' count.
  - *Rules*: each rule's own virtual save, two words of the blackboard, and whether the match is over, which a save asks.
  - *Effects*: a load makes every effect again; like the tracers, they should be kept by who they are of.
  - Every part: what its reader needs in the check's context (the game's has no profiles, kits or map objects today: the
    players' three parts and the objects cannot be read with it until it has them); and the lamps and the fire as rows, so
    that the bullets' section has no bytes.
  - A system that is to run in the server too wants a crate over `match-state` and `game-core` with no engine type; the
    bullets' pass is in the patch's module until a second host needs it.
- Not measured, not run: compiled and linked only. The comparison that proves it: the same replay through this exe and
  #5148's, every kept state's bytes (the hash's input) compared tick by tick.

**A1, the pose the clips make: how** (2026-12-25).

- The crate `animation` is the library's rules: no engine, no clock, no files. `clip` reads a clip as the game's cook leaves it,
  in the one place that knows its format: nine channels a bone, each a cubic between every two knots. `pose` mixes the clips
  that play into a bone, layer over layer. `movement` is how far they have brought their object.
- A pose is a function of the clips, their weights and their times, and of nothing else, so it can be asked for any moment
  (rule 7). Times are seconds and never ticks. Who says which clip is where at that moment is still the game's tree.
- The same function gives the bones the picture draws, the bones a bullet hits and the place a player's clips have brought them
  to. They differ only in which bones are asked for and in whether the clips' scales count.
- The engine asks five questions, each replaced whole at the place the game asks it: every bone against its object (0x39F750),
  every bone against its parent (0x39F7A0) and those joined (0x39F7F0), one bone (0x391A20), where the object stands (0x39F360).
  A question holds each clip once, and lets it go when it is answered.
- One bone asked alone is scaled only when it hangs on the object itself, as in the original. Every bone asked together is
  scaled for itself, and its children hang on it unscaled.
- Taken in: patch 296 (a bone's layers found in one walk), and of patch 136 the arc tangent. The rest of patch 136, and
  patch 299, still serve the tree's own steps and the particles.
- Still the game's: the tree itself, how weights and times go on, its events, how it is saved, built and taken apart.
- Proof: `check_poses_026g.py` (40,000 trees of clips, all five questions, every bone the same bits; all of the original's 177
  changed sums, products and branches are noticed).

**A2, what plays goes on in time: how** (2026-12-29).

- The crate `animation` has the rules: `blend`, `weight` and `speed` (a number, a change from one to another, weights joined),
  `lexeme` (where a lexeme is and how it gets on), `events` (what it comes to and when), `order` (who is before whom), `tree`
  (all of them from one event to the next, and where they bring their objects), `listen` (who hears). The tree stays in the
  game's memory in its layout: the builder, the change of target and a world's save still write it natively. `vostok/lexemes`
  reads it through one type each.
- Nineteen entries are Rust (the note `docs/notes/animation-playback.md` has each with who calls it): the tree's tick, its
  construction, the order of its events, the comparison of two lexemes, an object set to a place or forgotten, what a change
  of target ends; the player's tick with its hold of the tree over callbacks and its long-gap rule, its reset, its two
  questions, a tree's end; and the subscriptions (subscribe, unsubscribe, clear, compact), which take patch 408's compaction
  with them. Patch 136's knot search in assembly is gone: the tree's first movement is sampled by the pose's own sampler.
- Time is milliseconds handed in, never a tick: a tree is asked for any moment, and a changing speed is followed in its own
  steps of 10 ms, which belong to the mixer (rule 7).
- Proof: `check_lexemes_026g.py`. Its trees are what the game's builder can make, every number wide; its docstring has the
  five rules and where each comes from. The first version of it had been narrowed until the port passed (2026-12-29); widened
  again, the port needed no change for playing forwards: over 15,000 rows, one tree in five with a speed below nought or a
  turn, no word differs in the 11,378 the original comes back from, and the built exe comes back from all 15,000 (the tree with every part, 2026-12-30; 1,505 of the rows are trees that are looked at). What the rows do not hold is in the "Differences" below.
- Of the original's 871 sums, products and branches of these functions, turned one at a time, 132 cannot be told, each named in
  the check's `untold` with its place in the original: what is written over before anybody reads it (the gathered movement of a
  lexeme whose weights begin to change or come to rest, 36; the queue while a lexeme leaves it, 4; the slot of a change that is
  over, 1), what nobody reads (the turn and the scale of a gathered movement, 62; since when a weight is nought, 3), how deep a
  sort without ties cuts before it goes on as a heap sort (5), a sort of what is in order (1), the clip a record holds only while
  a pose is computed (10), destructors that do nothing (1), an event search asked only one way (4), spans of 2^31 ms (4), and
  since when a changing speed counts where only its sign is asked (1). The other 739 are all told. Since the change of target is Rust (A5), 78 of them, in what a change of target ends and in how
  two lexemes compare, are the change of target's check's; the playback's tells its 661 of 661 over 15,000 rows, and all 40 of the walk of who looks.
- Who looks at the clips that play (0x39EDE0, `lexemes/look.rs`): the jump asks so how much of its sprint's step is left, and
  a player who takes something in hand which leg they stand on, each through a dumper of the game's that is told of one
  record after another until it wants no more. The tree stays as it is: a speed and a weight are asked as for one who only
  looks (`speed::seen`, `weight::seen`), with the count of changes on the way that the original's two calculators kept.
  This was found, not planned (2026-12-30): the walk had stayed native and called the lexemes' and the changes' own methods
  through their tables, and those went with their last native maker when the change of target became Rust. In the exe of
  the tree with every part the walk ran into code that is gone (not played: the rows below show it); no check ran the
  path. Tables our own code makes objects with are named in `gone_026g.py` (`HANDED`), since what gets to the code that
  is gone is worked out from the game's own code alone. The playback's check looks at one tree in ten between its
  ticks, with a dumper that writes down all it is told and with the game's own two; on the exe before the fix 131 of 136
  such rows stop in code that is gone.
- What closing it needed was rows the game makes and the check had not: the two or three blends every tree is built with; changes
  that one change of target begins together and that end together; groups whose lexemes come to their ends a millisecond apart and
  stay there; the clip's end inside an interval; trees of up to twenty lexemes (the most of the recorded ones) in the sort of the
  queue; lexemes that are alike but for their drivers; clips that others hold, and that the allocator waits for; up to five lists
  of marks (the most of the 2,613 clips); ends that nobody, or only one clip's or one object's listener, hears. The port needed no
  change for any of them.
- One state had been in the check that the game cannot make: a record that holds a clip (+50h) when its lexeme leaves. Only a
  question for a pose fills that word, and it empties it before it answers. The rows no longer have it.
- **Backwards and turning speeds** (2026-12-29). The original looks for what comes next only ahead of a lexeme, whichever way
  it plays: 0x3B42F0 hands the interval's own length to 0x3B4400 as the limit (0x3B4330), so 0x3B4400's search towards the
  start is never entered. A lexeme with a steady speed below nought therefore hangs the original at its first search, unless
  something else moves it, it stays at its end already, or the match is younger than the way back (the time wraps and is taken
  for one far ahead). One whose speed is on its way to nought and above comes to its turn, and the original returns.
  `events.rs` does that search first (`Looks::Ahead`) and gives its bits. Where it never ends, and only there, ours is made
  (`Looks::Along`): marks, the clip's start and the interval's start behind the lexeme, and a turn whose moment is behind
  already at the end of its 10 ms step.
- What says that the original's search never ends (`Endless`):
  1. `follow`: the change is over, and the lexeme stands still or goes away from the place.
  2. `search`: a turn whose moment is behind already, playing forwards. The original goes half a step back a round, at the same
     millisecond and the same speeds.
  3. `creep`: the same playing backwards goes there. More than 524,288 rounds (80 ms of the original's time), or steps too small
     for an `f32`, count as never. Fewer are done as the original does them.
  4. `Rounds`: the search comes to an interval, a place and an origin it had in the same millisecond.
  Proof: an exe in which each stops the program was run on 4,000 rows; it stopped in none of the 2,749 the original returns from.
  (The older device for a weight that comes to rest at the same moment again, in `after_next`, is as it was.)
- A held weapon's activation compacts its player's subscriptions at every world load. Ours leaves what already is in its
  place and moves the rest once: 333, 1,408 and 2,062 instructions for a player of 4, 9 and 12 channels, where the game's took
  1,744, 4,506 and 6,684 and patch 408's assembly 607, 1,557 and 2,375. With the unsubscribe that leads to it: 583, 1,698 and
  2,376, against 2,013, 4,835 and 7,049, and 876, 1,886 and 2,740. `check_weapon_activate_026g.py` refuses more than patch
  408 took. A subscription takes 33 to 76 instructions more than the game's (336, 376 and 400 for a new channel against 263,
  328 and 367; 226 against 151 for a known one): entering Rust from the game's code is 56 of them. Counted under Unicorn; not
  timed on a quiet machine.
- Not run in a game. Recorded trees of two local matches (3,901 trees, 32,169 lexemes) say what the game makes: chains of
  changes up to six deep, each to a plain number, blends of 0.3 and 0.1 s, speeds from nought up, no joined weight.

**A3, a clip is cooked: how.** `animation::cook` sizes a cooked clip and writes it into the game's own allocation: the bones
by name, nine channels of cubics each, the lists of marks (0x3B50D0, 0x3B4F40). What the original leaves unwritten between
them is nought, so a cooked clip is whole as bytes. Proof: `check_clip_cook_026g.py` on made-up clips, which asks for nine in
ten of the original's changed sums and branches; the earlier session also compared all 2,613 installed clips once, outside
the tree.

**A4, the option: how** (2026-12-29). The owner: far away, animations need not be as smooth, "at least this can be an option", and
a skipped frame must not make the frames uneven ("maybe that old idea has more better approaches").

- `animation::detail` has the rules, without an address. One decision a frame for each body, from how high it is on the screen and
  how far from the aim, with other edges on the way back: whole; its small bones held (fingers, toes, eyes, jaw: 35 of the player's
  69, told by name); the rest mixed on every other frame; on every fourth.
- A body is shown one frame late at half rate and three at a quarter, always between two poses that are there: the moment shown is
  the time of the frame that many before, so each frame goes on by exactly the step of an earlier one, also when frames are uneven.
  The first experiment showed the last pose twice and then a new one, a stop and a leap on every pair of frames.
- Whose turn it is is settled when the frame begins, from what was drawn on the one before: no frame mixes more than its share
  (half, a quarter) of the bodies, whatever their places and whatever order the threads come in.
- The adapter marks the thread that draws a body from `player_draw.pose` to `player_draw.posed` (0x247655, 0x2476AD), and the pose
  entry finds the mark. No return address is read any more.
- Of this frame at every level: where the body stands, the gun's own bones, the hands', feet's and fingers' solvers, events, the
  clock, and every question of what a bullet hits.
- A far player costs 69 mixed bones a frame as the game has it, 34 at level 1, 17 at level 2, 8.5 at level 3.
- Proof: the crate's tests, and `check_pose_rates_026g.py`, which draws eleven players over 230 uneven frames through mt_draw's own
  code in the original and in the built exe. With the option off every matrix has the original's bits; with it on those posed whole and
  every question of hits do, and each other matrix is the rule's of the original's poses to 1e-5.
  Seventeen things changed on purpose, in the port and in the rule, were each noticed.
- Not seen in a game: the edges of the levels are chosen by arithmetic (a finger is under a pixel and a half wide at 1/8 of a
  1080 line screen), not by eye.

**A5a, an expression becomes a tree: how** (2026-12-29).

- `animation::build` reads what game code says is to play, an expression of lexemes, weights and sums, into a mix: each lexeme
  once, in the order they are mixed in, with the weights that are its own and who it goes in step and comes and goes with. The mix
  knows how large its tree is and lays it into memory it is given, as words, in the original's layout to the byte.
- `Says` has the three shapes game code can write, a lexeme, something weighed, two together, so an expression that subtracts, or
  adds two weights, cannot be said. A weight is a number of nought or more (`Share::new`).
- The expression's nodes stay game code's: it writes them out in some thirty of its functions. They are only read, one type for
  all of them (`vostok/lexeme_build.rs`), at the converter's three entries, 0x397EC0, 0x399410 and 0x398030, which `set_target`
  alone called. `set_target` is Rust too now (below) and calls `Target::of` and `Target::lay_out` itself: the three hooks went.
- For the change of target and the restored tree the crate has a node laid with its intervals (`Room::lexeme`, 0x397C30 and
  0x397D30) and the start of a record (`Begins::record`, 0x3B0F70). Those three native functions go with their last callers.
- Patch 565: how a clip is cut into intervals (`Interval::of`), in place of the three functions game code and the restored tree ask.
- Gone: the converter, the visitors of the binary tree (the simplifier, the weaver, the initializer), the library's sorts of their
  types: 19 KB.
- A lexeme's start is told with the marks and ends that are right where it starts (0x3B4800 for a lexeme that starts), and a mark of
  the very moment whose list was not heard yet is the next event: `Events::first`, `starting`, and `told` in `next_in` and `after`.
  The tick tells every list, so nothing changes for it.
- Proof: the expressions are rows of the change of target's check (below); `check_lexeme_build_026g.py` has the intervals of a
  clip: 20,000 rows, none differs, all 50 of the original's sums and branches that can be told are told.

**A5b, a player is given another mix: how** (2026-12-29).

- `animation::transition` has the rules: which lexemes of the tree that plays and of the target are the same, what becomes of
  each (it stays, comes, goes, comes back), its weights and its speed in the new tree, where it starts, and which marks of this
  moment were heard already. The note `docs/notes/animation-transition.md` has every function that went, the order of the steps
  and the memory's layout.
- One walk instead of two. The original has a comparer that decides whether anything changes and counts the bytes, and a builder
  that decides everything again; where the two disagree the builder writes past what was counted. Ours writes into a `Room`: the
  first is one that only counts, the second is the player's other block. The two cannot disagree, and the second ends with a
  check that it came out as large as the first said.
- The whole call is Rust: `set_target_and_tick` 0x391860 is the one entry left, with the player's hold of its trees, the two
  blocks, what a listener hears of a lexeme that is ended, and compaction after the outermost dispatch, all through the types
  that A2 has for a player (`Held`, `Dispatch`). A2's hooks `lexemes.tell`
  0x3A0FE0 and `lexemes.ends` 0x3A1830 went: nothing native calls those two any more.
- Proof: `check_lexeme_target_026g.py`, the original against the built exe on this CPU: 6,000 rows of one mix after another, a
  first mix of any expression, mixes given by who listens, lexemes that come back, a group's new leader, marks right where a lexeme
  goes on. No row differs in the 5,704 the original comes back from, and the built exe comes back from all. Of the original's
  sums, products and branches of the change of target, the converter and what a change of target ends, turned one at a time, all
  1,295 that can be told are told; 298 more are named in the check, each with its reason. The recorded pairs of trees that two matches have one
  after another give the original's bytes too: all 3,868 on the lane's own exe, and on the tree with every part 3,851, with
  17 whose clips in the new layout take more room than a row of the tool has.
- One fault found by the rows and put right: a lexeme that begins to go while it goes by another's time has no speed of its
  own in the original (0x3A3480); ours had kept it.

**A6, a tree in a world: how** (2026-12-29).

- What a world says of a player's clips stands once, in `crates/world-frame/src/animation.rs`: the parts of a tree with their
  bits, and one walk along them (`pass`). The world check counts with it, the game's reader is told by it and the writer says
  to it, so the three cannot come apart. `animation::saved` has what the parts mean: which of a lexeme's numbers go into a
  world, and what a game makes of them again. `vostok/lexeme_world.rs` has the game's memory.
- Five entries are Rust (the note `docs/notes/animation-world.md` has each with who calls it): a tree into a world's bytes and
  out of them (patch 568); a player's tree copied for a kept world, a kept one put back, and one that a world brought bound to
  its objects, drivers and clips (patch 569). The two patches can ship apart.
- The bytes and the memory are the original's. A tree out of a world is laid out as the original lays it out, for the native
  builder and change of target go on from it, and copies are taken of its whole block.
- A world has four words for how a change goes: at once, a sprint jump's prepare, a short jump's, and 0.3 s for all others. How
  long the two of the jumps take are settings (`jump_prepare_interval_length`, 0.040 s in `startup.cfg` and 0.1 in the exe;
  `short_jump_transition_time`, 0.1 s), read where the game has them. The recorded trees told it: with the exe's own numbers
  535 of 3,901 came back with another word.
- The walk holds a tree to what a game can take: its 7000h bytes, intervals that a lexeme has, operands that are a speed and
  then weights. What is written goes through the same rules, so no game writes a tree that another refuses.
- Proof: `check_lexeme_world_026g.py` (20,000 rows: made-up trees written, read, bound and written again; copies put back at
  other times; the same bits in every row; all of the original's 329 turned sums and branches that can be told are, 17 more cannot, each with its reason). With
  `SAVED_TREES`: all 3,901 trees of two recorded matches out of their worlds and into them again, the same tree and the same
  bytes in both exes. The walk refuses none of the 6,748 worlds of the local corpus
  that `srp-world-check` checked, and the game's check and the server's agree on 7,088 worlds
  and their mutated copies.
- Speed, on 100 recorded trees on a busy machine: a tree written takes the original's time (14,300 cycles against 14,000), copied
  and put back a little less (455 against 841, 1,472 against 1,607). Out of a world it takes 25,100 against 9,700: only a world
  that comes over the network is read so. The world check takes about a quarter more a tree (0.63 against 0.50 us).
- Not run in a game.

**A7, what is done to the bones after the pose: how** (2026-12-29).

- The crate's `ik` has the rules: `hands` bends an arm so that its hand is where the gun is held, `fingers` puts thirty joints
  to one of a gun's four sets, and `Change` says where either is between what it did and what it does. The boundary, the
  readers, and what a skipped frame leaves are in `docs/notes/animation-ik.md`.
- Only the picture has it. The bones a bullet hits, a single bone that is asked for and the worlds games send each other do not;
  what the hands do is kept with a world in what a game keeps for itself.
- One entry each for a body that is drawn, a function of the pose, the gun's bones and the moment, so a body far away can go
  without either. What the finger corrector needs of patch 563's `Placed` and `Held` is in the note; the two are not wired.
- An arm is bent without an angle and without inverting a matrix: the elbow from the three lengths, each bone's turn from the
  two directions it goes from and to, and every matrix undone by its transpose, in four lanes (`core::simd`: the arena is built
  for size, which vectorizes nothing by itself).
- A gun's locators are found in one walk over its model's, for the hands at every world load and for the fingers once.
- Taken in: patches 408 (its other half was A2's) and 226, and patch 161's hook at a change of view.
- The legs' solver is not ported but gone: no game runs it (`ik_on_legs off` in startup.cfg), and one that did would write it into
  the worlds it sends, which nobody else can read. With it goes `adjust_foot_transform` 0x778B0, the last sweep of Bullet's.
- Proof: `check_hand_ik_026g.py` (10,000 lives of a solver, all 201 changed sums, products and branches told that can be),
  `check_finger_ik_026g.py` (10,000, all 65) and `check_leg_ik_026g.py` (2,000: with the switch on as with it off). Besides, outside
  the tree, 10,000 rows of each over 520 poses of the game's own clips and 1,212 of its guns' own bones and locators: none differs.
  The first wide run found a fault of ours: an arm that cannot reach was bent by up to 0.1 mm by what rounding left under a root.
- Instructions a call, under Unicorn (a `rep movsd` counts one a word): a body's hands 12,163 to 4,040, on their way 14,304 to 5,655; its fingers 868 to 1,052 at rest at a set,
  27,463 to 20,251 on their way; the locators at a world load 10,748 to 1,790 for a gun of few (patch 408's own count was 1,954 for
  the game's); a gun's sets 215,164 to 78,164, once and not at every change of view. Cycles are not measured.

**A8, how animation resources come into memory: how** (2026-12-29). The note is `docs/notes/animation-resources.md`.

- The line is where the resource manager gives a cook its files and takes back what was made. Names of files, requests and
  configs stay for the resources part.
- `skeleton` makes a skeleton of its config: whose child a bone is, in which order bones lie, and which of a clip's tracks is
  its own. `spline` reads a clip's file as it is on the disk; `cook` makes the clip the pose reads out of it, in safe code,
  into bytes it is handed. `track` is another kind of animation, Maya's curves, along which a camera flies.
- `vostok/animation_resources` is the adapter: a cook's callback in, one outcome out (made, filled, failed, no memory), and one
  place that finishes a query. Patch 562 replaces the clip's four cook functions whole now, not two calls inside of them.
- Every reader of a skeleton in Rust goes through `vostok::world::Skeleton`, every reader of a cooked clip through
  `animation::clip::Clip`. The note lists the native ones that are left, with what each reads: a new layout waits for them.
- Patch 574: the cooks of one clip with its blend (class 200h) and of a collection of those (202h) are not registered. Nobody
  in the game's code or in its 123,571 configs asks for either.
- Proof, all by the original exe and the built one on this CPU: `skeleton-cook` 10,000 made-up skeletons, `clip-cook` 10,000
  clips from their file to what the pose reads, `tracks` 10,000 tracks with 12 moments each; none differs, and every sum,
  product and branch of the original's turned is told, but for those each check lists with a reason (50, 77 and 22: most are
  the library's sort, whose last pass puts right what the others did). Also all 93 skeletons and all 2,613 clips of the
  game's files (954 MB compared), by a script that is not in the repository: none differs. Not played.

**A9, a scene of clips: how** (2026-12-29). The note is `docs/notes/animation-scene.md`.

- A scene (`.avs`) is a config of the engine's animation viewer: targets, clips, mixes and links. The only one who asks for one
  is a map's `object_skeleton_visual`. 820 objects of the game's maps name 19 scenes, and each of those is one clip that plays
  for ever.
- `scene` makes a scene of its config once: what a target plays, what comes after it, and mixes with one share at least that end
  somewhere are types; a config that says otherwise is refused with the node and what is wrong with it.
- The scene stays in the game's memory in the game's records, because the object that plays it is native and reads its targets
  (three fields). It is one piece of memory now, where the game made one for each node, list, interval and blend; so its end is
  ours too.
- What a target plays goes to the player as an expression, whose nodes the game's code still lets go. `scene` lays it as words,
  the adapter copies those into the asker's buffer.
- When `object_skeleton_visual` is Rust, scene and expression can both go: it hands its clips to the builder as `build::Says`.
- Proof: `scene-cook`, whole lives of made-up scenes by the original exe and the built one on this CPU, every word of the scene
  and of each expression, and the game's own 19 with their real clips by a script that is not in the repository. 10,000 lives, 0 differ; 196 of
  196 of the original's sums, products and branches, turned one at a time, are told, and 19 have a reason why no row can tell
  them; 19 of 19 real scenes the same. Not played.

**The pose, fast: how** (2026-12-29 and 30). The owner: "optimize it properly for the ability to skip animations for players
further on, for CPU line caches and array SIMD access".

- **A pose is worked out four bones at a time** (2026-12-29). The bones asked are listed parent before child in one walk of the
  skeleton, each clip that plays has its tables cut once, and each four bones go through all clips of all layers before the next
  four: a clip's channel is read for four bones in one go, and what is kept meanwhile fits the processor's registers and a few
  hundred bytes of stack. Nothing is asked of the process's heap for it: a pose is worked out in a `Room` that the next one gets.
- Two ways through the same clips. **What a bullet meets** (`pose.rs`: readers 2, single bones, every bone against its object)
  has the original's bits as before. **What is only drawn** (`shown.rs`: the bones against their parents, readers 1, without the
  clips' scales) is class "free": the same rules in single precision, four lanes wide, without a sine, an arc or a branch of the
  other's. Its places have the other way's bits; its turns are within 1e-5 of it in every number of a matrix, a hundredth of a
  millimetre at a metre. Where the two could choose differently (both ways round nearly as long, a turn just at the edge of what
  is mixed in a straight line, a weight that is no part of a whole, an angle past 200) the bone is worked out the exact way, so
  the drawn body never stands where the hit one does not.
- The lanes are `core::simd` vectors: the arena is compiled for size, where the compiler makes no vectors of loops. No
  intrinsics, no `unsafe`, no fused multiply-add: the same bits on every machine, and it builds for wasm.
- The bones are asked in the order in which the clips have their curves, so a clip is read from its start to its end; the knots
  of a curve are looked for first where the moment should be. Reading the clips is still two thirds of a pose, half of it
  waiting for memory: what is left to win lies in the clips' own layout (the lane's `format.md`), not in the arithmetic.
  Fetching the curves ahead was tried and did not pay.
- Proof: `check_poses_026g.py` asks for the drawn bones by themselves and allows them 1e-5, on 10,000 made-up trees with times
  far past the clips' ends too; every other question to the bit. `cargo test -p animation` with `ANIMATION_CLIPS` naming a
  folder of the game's cooked clips measures the worst case and prints a sum of all bits, the same from a 32-bit and a 64-bit
  build. `tests/speed.rs` prints what a pose costs.
- A clip is pinned by its memory's own count: two locked operations a clip and question, where the engine's pinned pointer
  takes and gives back three references on the way (eight).

**A cooked clip in a layout of our own: how.**

- **A cooked clip has a layout of its own** (2026-12-29; the note `docs/notes/animation-resources.md`, "What a cooked clip is", has
  it with the counts behind it). The knots and the cubics are the original's to the last bit; where they lie is not. A pose asks
  six or nine channels of every bone at one moment, and in a body's clip 308 of the 420 drawn channels never change: those are one
  number each now, side by side for four bones. A channel of one cubic shares a line of 64 bytes with three others and is worked
  out with them. The others keep their records, and a guide says which of them holds at a moment, so nobody searches. A bone's row
  is the number its skeleton has for its track, so nothing is looked up between the two.
- `Shape` in `clip.rs` says what lies where, once, for the cook and for the reader. A clip is cut into its arrays when a pose is
  made (`Clip::at`). A question of many bones then reads all rows of a clip in one go, four channels at a time, into the room the
  pose has, and mixes from there; a question of one bone reads that bone's channels alone.
- **What native code still reads of a cooked clip stands where it did**: the marks (+08h, +0Ch), how long it is (+14h leads to two
  knots in the original's form) and its kind (+18h, one reader, which the note had missed). Each goes with its reader; the words
  are named in one place (`clip::head`).
- The cooked clips of the installed files take 0.853 of the bytes they took (the body's 0.842).
- Proof. Every channel of all 2,613 installed clips at nine moments each (10,780,047 values: at the ends, before and behind them,
  on knots and between) has the bits that the original's sampler (0x3B3180) gives for the clip as the original cooks it, by a
  script that is not in the repository. `check_clip_cook_026g.py` cooks 10,000 made-up files with both exes and compares every
  channel's knots and cubics, the guide, the marks, what the game reads, and the poses each exe makes of its own clip;
  `check_poses`, `check_pose_rates` and `check_lexemes` have each exe cook the clips it reads, so the two layouts never meet.
- **A fault of patch 560 found on the way and put right** (2026-12-29): the sine of an angle of nought below nought came out as
  nought above, where the x87's has the angle's sign, so a turn's matrix could have a nought of the other sign. 34 of the 2,613
  clips have such an angle. `engine_math::trig`'s kernel gives a sine its angle's sign now; no other bit of any sine changes. The
  checks had only asked for angles of nought above.

**Fingers on the gun: how.**

**A1, A4 and A7 together, whose the fingers are: how** (2026-12-29).

- A hand's fifteen finger joints are the gun's while its fingers are at one of the gun's sets or between two of them: the corrector
  writes all of each matrix from the sets. `ik::fingers::on_the_gun` says so of a hand, from the same `Stage` that places the
  fingers, so the two cannot disagree. In 0.26g: 0x390961..0x39097D copies a set, 0x390A04..0x390A28 mixes two; only 0x3909A0 and
  0x3909DF (from or to the clips') read the user's matrix.
- `update_bones_matrices` asks for its user's bones at one place, and that place is ours now (`pose.of_a_holder`, 0x2FF6E0, to
  0x2FF6F6): there what is held, whose it is and the moment are at hand, so nobody looks for the asker by a return address. For the
  picture alone (reader 1) the joints on the gun are left out of the mix and written as the corrector will write them. It writes
  them again after the hands' solver: thirty matrices, so that no memory is ever left as it was.
- A pose is asked with the bones it is to leave out (`BoneSet`); the walk of the skeleton is as before, so what hangs on a bone that is
  left out is not lost.
- Of a body with less (patch 563) the fingers around a gun are not held but the gun's on each frame, and those the clips have to
  say something of are mixed with the body, on its frames, and shown of its two poses. The older pose and the newer one are kept by
  the bones' numbers, not by the order in which they were mixed, as they may not have the same bones.
- `Body::fingers` (`Placed`, `Held`) is gone: with the corrector on every frame there is nothing to hand back and no hold to end.
- Proof: `check_pose_rates_026g.py` draws eleven players, six of them with a gun, by mt_draw's own code and all of
  `update_bones_matrices`, in the original and in the built exe, over 230 uneven frames, while their fingers rest on the gun, go from
  one set to another, do as the clips say and are told something else on the way. Over nine seeds, with the option off and at each
  level: 1,562,640 joints on the gun have the original's bits; 552,600 between two sets are within 8e-7 and 1,018,440 that have
  to do with the clips within 3e-6 of it, or of the rule's far away; 1,322,400 bones of the questions for a bullet too are its bits;
  the bones joined are within 4e-6, and behind an arm on a gun within 3e-4, which is the arms' solver's (patch 570). The crate's tests
  have the rules by themselves. Eleven things changed on purpose were each noticed, seven by the crate and four by the exe.

- A player posed whole who holds a gun: 39 of the 69 bones are mixed, 54 while one hand does as the clips say, 69 while both do.
- "A far player costs 69 mixed bones a frame as the game has it, 34 at level 1, 17 at level 2, 8.5 at level 3" goes on: "A near one
  with a gun costs 39. A far hand whose fingers do as the clips say costs 15 more, a half and a quarter of that at levels 2 and 3."

**What it costs now**, counted by the processor in whole exes (instructions; six clips a bone as recorded matches have them), on
the tree that holds every part (`check_poses_026g.py` and `check_pose_rates_026g.py` pass on it):

| | The picture's pose | What a bullet hits | All of `update_bones_matrices`, a gun at rest | both hands on the clips |
|---|---:|---:|---:|---:|
| 0.26g | 559,902 | 559,902 | 592,979 | 592,666 |
| ours | 118,530 | 270,029 | 124,239 | 149,158 |

Not timed on a quiet machine, and not seen in a game.

**What of the animation is still the game's** (2026-12-30, on main with the animation). Of the 171,584 bytes of code between
0x38DCF0 and 0x3B7B30, 157,661 are gone; 104 functions (12,640 bytes) still run whole, by `gone_026g.py`:

- What game code itself writes an expression with: the node of a lexeme from its parameters (0x394BB0, seven callers in
  weapons and the player's states), the copies and operators of weights, the blends' own methods (0x395360 to 0x395460,
  0x396010 to 0x396100), which those call to copy a blend, and two visitors of an expression whose table game code names
  (0x395E00, 0x398F80). They go with the game code that says what is to play (stage 2).
- Of the player: how its resolvers are set (0x395480), its end (0x390E90), and the call of a clip's resolver (0x395D70),
  all of them copies and ends of the game's functors. Its entries to its tree are Rust.
- What asks the resource manager for a skeleton's, a clip's and a scene's files (0x3AA030 to 0x3AAB00, 0x3ABF40, 0x3AC210,
  0x3AD250): names, memory and answers passed on. They belong to the resources part.
- The legs' solver's parameters, a scene's constructor that ours calls, and library code of the above.

Nothing native walks a tree of lexemes any more: who looks at the clips that play (0x39EDE0), the last that did, is Rust.

**Done when** a 32-bit program with no window and no original code plays the reference replays
and gives the same worlds as the live game of that release, byte for byte. This is the centre of
the ship. From here the rules of the match exist as Rust source.

### 3. Timeline and networking

T4 and T5 can start after stage 0. T6 (rollback) becomes simple after stage 2, because the
world it rolls back is then a Rust value. T8 covers login and lobby.

### 4. The interface

In the order of `docs/notes/native-ui.md` on `feat/native-ui-kit`: cursor (done), player icons,
HUD, login, replay player, main menu, lobby last. It depends on nothing above and removes the
largest single piece of native code.

**Done when** Scaleform, the ActionScript and the AVM bridge are gone.

### 5. What the player sees and hears in first person

View model, camera kick, view bob, sounds, particles, decals, footsteps. None of it is in the
world hash, so it needs its own traces against the original (`verify-port`, level 5).

### 6. The renderer

Swapped inside the running game like every other part, in a release of its own (the owner,
2026-12-23: "just one of many ship of theseus things which will come as one of the releases").

- The engine already hands its renderer a stream of commands (`scene_renderer`, over a one-way
  channel). The cut is there: the Rust renderer takes those commands and owns the window's
  picture. The two renderers never share a frame.
- wgpu needs the Rust standard library and an allocator, so it lives in a DLL (stage 0).
- To measure before building: wgpu in a 32-bit process, its memory beside the engine's, and its
  frame time against today's renderer.
- Shaders go from our recovered HLSL to WGSL, each checked against the original's arithmetic.
- The native interface (4) should come first, or Scaleform needs a wgpu backend for a while.
- Both renderers stay selectable until players have used the new one for some releases.

### 7. The old executable goes

What is left is the host: resources, sound engine (and whether it knows the walls: "Open decisions"), window, input, threads,
start-up. When they
are Rust, a 64-bit program with winit and wgpu and **no Bevy** links the same crates and becomes
the download. It plays in the same matches as the old one, so players are not split.

The whole port is a stack of PRs, each on the one before. **The last PR of the stack deletes the C++
completely** (the owner, 2026-12-23): the 2015 executable, and with it the patcher, the arena, the hook
and engine tables and our own C and NASM. It adds nothing. **From this point there is only Rust source.**

**Done when** the new program finishes live matches beside old clients with no differing world
hashes, and the old one is no longer offered.

### 8. After

A browser build (WebAssembly and WebGPU), and the improvements listed on the way. Known work
for a browser: no UDP, so the servers need another way in; memory limits; assets streamed
instead of installed; WebAssembly cannot flush denormals, so that rule must first change for
everyone in one release.

Until then the only duty is not to block these: engine crates use no threads, clock, files or
sockets of their own, and the renderer stays within WebGPU. To check early: which stock effects
use geometry shaders or more textures than WebGPU allows in one stage.

## Order and dates

No dates yet. The first two parts of stage 1 are the measurement: afterwards this section
gets the pace they really had and an estimate for the rest.

## Where to look

| Question | Source | What it is worth |
|---|---|---|
| What does it do? | The 0.26g executable, as we ship it | The only authority |
| How is it built? | [v0.100b source](https://github.com/srp-survarium/vostok) | Structure, names, intent. Never proof |
| What is this field or type? | 0.21d symbols | Strong, check in 0.26g |
| What does Bullet do? | Bullet 2.79 source | Algorithm yes, order of sums no |
| How was it in other builds? | `tools/re-kit/` | Names and shapes. Never proof |

[iw4L](https://github.com/vladtrc/iw4L) (Apache-2.0) made the move from Bevy to winit and wgpu.
Its commit `a576a28` reports 79.9 to 210.3 FPS on one map, 43 % shorter cold loads and 1.8 GiB
less memory. The same commit also fixed frame pacing, added caches and moved work to other
threads, so not all of that is Bevy. It supports the choice and is worth reading for its runtime.

## Toolchain

Cargo with LLVM stays. [Forge](https://github.com/0xtlt/forge) is a Cargo wrapper with its own
code generator instead of LLVM and a shared build cache (v0.2.3, first commit in November 2026).

- It lists no 32-bit x86 target, and everything inside the old executable is 32-bit.
- Windows is experimental.
- Wrong code from its optimizer was reported and fixed this month (#829). The simulation must
  give the same bits on every machine, so a second young compiler is a risk with no gain there.
- Its published "twice as fast" is for its own benchmark after a one-line edit.

Worth a trial later for development builds of the 64-bit client. Never for a shipped build
until its simulation passes the same replays.

## Decisions

| Date | Decision | By |
|---|---|---|
| 2026-12-23 | The whole engine becomes Rust, from the inside out | owner |
| 2026-12-23 | No Bevy. In the end a normal WebGPU build | owner |
| 2026-12-23 | Close-exact with the original, not bit-exact. Every decision explicit | owner |
| 2026-12-23 | Clients of one release still agree to the last bit: the game resyncs any that does not | how the game works |
| 2026-12-23 | The renderer is one part among the others: swapped in the running game, in one of the releases | owner |
| 2026-12-23 | Start where it makes sense, with a roadmap. Started with physics, because most of it is written | owner; the start is mine |
| 2026-12-23 | Cargo with LLVM, not Forge | proposed, told to the owner |
| 2026-12-23 | A match is always played on one build: 32-bit and 64-bit builds need not give the same bits | owner |
| 2026-12-23 | Thrown things may differ from the original's bits. Where Rapier is not the same on every machine, our copy of it is patched | owner |
| 2026-12-23 | The tick's length is a value of the match, not a number in the code. It stays 50 ms until the ported match is cheap enough to try 25 or 20 | owner; the order is mine |
| 2026-12-23 | Animations become smooth by the same rule: a pose for any moment, the same one for the picture and for hits | owner's wish; the way is mine |
| 2026-12-23 | A stack of PRs, one per part or group of parts. The last one only deletes: the C++, completely | owner |
| 2026-12-23 | The parts are built on their branches first and shipped later, on the owner's word | owner |
| 2026-12-23 | One physics crate for the game and the bots, not a copy each | mine |
| 2026-12-23 | 1a keeps the original's order of sums, so its results are the same bits: it was already written that way and costs nothing | mine |
| 2026-12-23 | 1a computes in SSE floats only. The answer no longer hangs on the x87's mode, which a foreign DLL can change | mine |
| 2026-12-23 | The game's own closest-point function stays reachable for shapes the game never makes (a convex hull). It goes with the last native caller: gone with part 1g | mine |
| 2026-12-23 | The physics crate stays compiled for size: for speed it was slower (2,350 cycles a call against 2,050, with AVX2 2,300), with the same answers. More speed comes from fewer calls a sweep, in 1b | measured |
| 2026-12-23 | Patch 401 (hand-written capsule support) deleted: all its callers are behind 1a | mine |
| 2026-12-23 | 1b replaces two whole functions, not seven small ones inside them. A shape the game never makes stops the game instead of going to Bullet's code | mine |
| 2026-12-23 | One walk step for the game and the bots, each with its own world behind a trait | mine |
| 2026-12-23 | The walk's settings are numbers in the code, as the game's `startup.cfg` sets them. The console variables that held them (`cc_...`) do nothing now | mine |
| 2026-12-23 | A walk step keeps no answers from one step to the next | mine |
| 2026-12-23 | Thrown things get a small step of our own, not Rapier: three kinds of body, nearly always alone. Rapier would need a second copy of the map, an allocator, and patches for the same bits | mine, against the first plan |
| 2026-12-23 | Contacts of thrown things are found anew in every step, so a rollback cannot make two games part | mine |
| 2026-12-23 | Lists from the physics world are ordered by distance, not by the box tree, so two games never deal a blast's damage in two orders | mine |
| 2026-12-23 | A trap that is put down looks around anew after each of its three pushes. The original keeps to what it met at first, and can be pushed into something else | mine |
| 2026-12-23 | A compound's tree is walked by its nodes' parents, with no array of waiting nodes: the same order, no memory, no deepest tree | mine |
| 2026-12-24 | What a question finds comes in the order it joined the world, not in the order of a tree | mine |
| 2026-12-24 | Who is in a zone is kept in the order of their places in the match, so every game hurts them in one order | mine |
| 2026-12-24 | A sensor's list of what its box meets is made when it asks. Bullet kept every pair in the world up to date all the time | mine |
| 2026-12-24 | Rust in the arena may allocate, from the process's heap. Before, everything had a fixed room | mine |
| 2026-12-24 | A thing put into the world twice, or moved when it is in none, stops the game with a report | mine |
| 2026-12-24 | Native code nobody gets to any more is overwritten in the exe we ship, not only in a test build | mine |
| 2026-12-24 | Shapes and bodies stay in the game's memory in Bullet's layout until the code that reads them is Rust too | mine |
| 2026-12-24 | Small native functions around the physics are not ported for their own sake. Each goes when its last caller is Rust | mine |
| 2026-12-23 | Leaf functions are proven on the real CPU (`native_run_026g.py`), not in Unicorn, which flushes tiny numbers the other way round | mine |
| 2026-12-29 | The spatial index (#5111, [its note](notes/spatial-index.md)) is a free part: it decides only what is drawn. It still gives every object the game's own verdict, because that costs nothing | mine |
| 2026-12-29 | An engine crate that needs four floats an instruction uses `core::simd` (`portable_simd`, on the nightly we pin): `core::arch`'s intrinsics cannot be called from code that forbids `unsafe`. Each lane is written as the scalar sum, so results do not hang on the width | mine |
| 2026-12-25 | A clip that plays is mixed as the original does it, its odd corners too: which rotation of a mix is scaled, which bone of a chain. Better mixing can come after the parts that read it are Rust | mine |
| 2026-12-25 | A pose holds its clips in memory for as long as it is asked, once each. The original kept its hold in the tree's own records, so only one question of a tree could run at a time | mine |
| 2026-12-25 | The skeleton and the clips stay in the game's memory in its layout. The crate reads them through one type each, so where they come from can change later | mine |
| 2026-12-29 | A check's rows are what the game can make, not what the port passes. The rules that bound them are written in the check with the place in the original or its source each comes from, and the numbers inside them are as wide as they go | mine, after the lexemes' check had been narrowed |
| 2026-12-29 | Where the original never comes back, ours does. Such rows are counted by the check and the built exe must come back from each | mine |
| 2026-12-29 | A lexeme that plays backwards: the original's search first, ours only where that never ends. The original's bits where it has an answer, a game that plays on where it has none | mine (lane a2-back); the owner: "we don't need 100% matching of original and we can improve it significantly" |
| 2026-12-29 | The compaction of the subscriptions (0x391E10) is entered as a function, not as a detour: only a change of target calls it from the game's code (0x391586), which keeps nothing in a volatile register there. What is in its place in the buffer stays unwritten; a list with a function that has a manager of its own makes the game's round trip | mine (lane subs-speed) |
| 2026-12-29 | Animation needs no 50 ms: a tree goes on to any millisecond it is asked for. The match's own clock stays the tick until the match's parts are all Rust (rule 7) | the owner asked whether the tick can go; the way is mine |
| 2026-12-29 | The rules of a skeleton's and a clip's cook are functions from bytes to bytes in safe code; the adapter only finds the memory. What the engine's own layout is stands in one function each | mine |
| 2026-12-29 | A clip's file is read as it lies on the disk. The game's step that wrote addresses into it is gone | mine |
| 2026-12-29 | Two cooks nobody asks are left out, not ported: one clip with its blend, a collection of clips | mine |
| 2026-12-29 | A track is a function of the time. The original keeps the span it found last in the curve and looks there first | mine |
| 2026-12-29 | The format of a saved tree is one walk over typed parts, not a parser, a reader and a writer. A stream (count, read, write) and whose tree it is are its two arguments | mine |
| 2026-12-29 | The world check holds a tree to the memory a game has for it, to the intervals its lexemes have, and to one kind in each change. None of 6,748 recorded worlds is refused by it | mine: an index is bounded by its table (AGENTS.md) |
| 2026-12-29 | The reader does not check a tree a second time by other rules: a tree that breaks the walk's rules there was never checked, and the game stops with a report | mine: every world is checked before its load (patch 87) |
| 2026-12-29 | The writer writes into its own room and hands the bytes to the engine's writer, which grows the world's memory first. The original writes and then grows | mine |
| 2026-12-29 | The hands and the fingers are only for the picture, so they need not have the original's bits: a clearer and cheaper way is taken where every number of a matrix stays within 1.5 thousandths of the original's (1.5 mm, 0.09 degrees), a finger's within 0.00002. The hands' bound is the original's own noise: it takes an arc cosine of a number next to one, which is off by up to 0.0005 for each of two turns | mine, on the owner's "we don't need 100% matching" |
| 2026-12-29 | A gun's places for a hand are the same from both views in the exe, so they are kept once, and the fingers' sets are not made again when the view changes | mine |
| 2026-12-29 | The game's legs go without a port. Feet on uneven ground would be a new thing, for the picture alone and with nothing in a world | mine; the owner may want it |
| 2026-12-29 | How long a hand takes (300 ms, 100 for a quick one) is a constant, no console variable: startup.cfg sets the four to what they are | mine |
| 2026-12-29 | A scene keeps the game's records: a native object reads them. It is one piece of memory, and ends in Rust | mine |
| 2026-12-29 | All a scene's config can say is kept (several targets, their times, mixes), though the game's 19 scenes are one clip each | mine |
| 2026-12-29 | A1: the bones that are only drawn (against their parents, readers 1, no scales) need not have the original's bits: within 1e-5 of the exact pose in every number, measured over all 1,754 body clips of the game in mixes of one to six | They decide no hit. The bound keeps the picture where a bullet hits, so no plain normalized lerp |
| 2026-12-29 | A1: a drawn bone that could go the other way round is worked out the exact way | At such a point no bound holds: the two could be half a turn apart |
| 2026-12-29 | A1: the weapon's and an object's bones in one go against the object (0x39F750) stay exact, also for the picture | A chain of bones adds the differences up, and there are few of them |
| 2026-12-29 | Far bodies: shown a little late and even, never the last pose twice (patch 563) | owner's worry ("1 skipped frame makes uneven frames"); the way is mine |
| 2026-12-29 | Late is counted in frames and shown by the frames' own times, not by the middle of the last two mixes: the same on even frames, and even on uneven ones | mine |
| 2026-12-29 | A body gets later by an eighth of a frame a frame and is whole again at once: what is aimed at is never late | mine |
| 2026-12-29 | Turns between two poses are the normalized sum, not an arc: the same half-way, and under 0.0002 rad off at a quarter for a bone that turns 20 degrees between two mixes | mine |
| 2026-12-29 | Up to 80 ms between two mixes: level 3 from 50 frames a second, level 2 from 25. The experiment had stopped below 59 | mine; slow machines need it most |
| 2026-12-29 | The Weapon bone is as late as the hands: the gun stays in them | mine |
| 2026-12-29 | Off, by an environment variable, until the owner has seen it | owner: "at least this can be an option" |
| 2026-12-29 | The fingers around a gun are not mixed for the picture, for everybody and at every distance: the corrector writes over them unread | the integrator's task, from the IK lane's finding |
| 2026-12-29 | They are written where the pose is asked for, too, and not only by the corrector after it: the same matrices twice, and never what was in the memory before | mine: about a thousand instructions for having no order to rely on |
| 2026-12-29 | With the option of patch 563 on, no finger around a gun is held; those that do as the clips say are mixed with the body and not held either, so a far player's fingers leave the gun in a reload. Holding what the corrector made would cost as many matrices a frame as the corrector does | mine |
| 2026-12-29 | A cooked clip's layout is ours, made for reading all bones at one moment; its knots and cubics stay the original's | The pose spent two thirds of its time reading clips, half of that waiting for some 710 lines of memory a clip. It touches 148 now, and every hit stays where it was |
| 2026-12-29 | The guide to a clip's cubics is as fine as an eighth of their bytes allows (1, 1/2, 1/4 ... rows a frame) | For a body two frames mostly: finer saves 6 lines of 100 for 8 in 100 bytes more, coarser costs 14 for 4 less. The process is short of addresses |
| 2026-12-29 | No layout by time, no three records to a line, no 16-bit values, no common clock of knots | The first two are a fifth and a fourteenth more bytes for 15 to 20 lines; the others change what a bullet hits |
| 2026-12-29 | A question of one bone reads that bone's channels and not the whole clip | Read whole it took 60 in 100 instructions more than before, and it is asked for every head |
| 2026-12-29 | The words that native code reads stay at their places in the head until that code is Rust | 16 places when the layout was made, 13 on the tree that holds every part (the scenes' node, a restored tree's links and one of the playback's are Rust there): they ask how long a clip is, for its marks or for both |
| 2026-12-29 | An expression is read and never written. The original links its lists through the nodes and copies some of them into the expression's buffer; nobody reads either after `set_target` (0x2D9762, 0x292719) | mine |
| 2026-12-29 | What the original leaves of a tree's memory as it was (the matrices of a new object, the movement of a new record, the bytes between fields) is nought, as in a cooked clip | mine |
| 2026-12-29 | The converter's functors are asked where the player has them. The original copies three of them, with their managers, and lets them go | mine |
| 2026-12-29 | A clip's number is asked once for each interval. The original asks for it to put the lexemes in order and again to lay them | mine |
| 2026-12-29 | A clip is cut into intervals by one sum, the one its lexemes get. The original has another for one interval alone, for a jump and for a tree a world brought: where the two part by a last bit, the game that joined late has another tree than the others and is sent the world again. They give the same bits for all 52 clips of the game that are cut | mine |
| 2026-12-29 | Game code's own small functions that write an expression (`animation_lexeme_init` 0x2969A0, the node from its parameters 0x394BB0, the copies 0x2966F0, 0x296830, 0x340E80, 0x340FB0, 0x2DEE00, the operators) stay native, as do the interpolators' own methods, which they call to copy a blend: each goes when its last caller is Rust (the rule of 2026-12-24) | mine |
| 2026-12-29 | A change of target walks both trees once to count and once to write, by the same code, in place of the original's comparer and builder | mine |
| 2026-12-29 | The trees keep the original's bytes, down to the order in which a change and its ends lie. It costs nothing, and a world saved by either build is the same | asked for by the integrator |
| 2026-12-29 | A tree that would not fit a player's block (7000h bytes) stops the game with a report. The original writes on into the other block | mine |
| 2026-12-30 | An entry that nothing native calls any more is no entry: its hook goes, and the rows of a check that called it go to the check of what calls it now (what a change of target ends, what is told of it, how two lexemes compare: from the playback's check to the change of target's). The two a check makes its own trees with stay, named in `gone_026g.py` (`PROVED_ALONE`): a tree made of its nodes (0x39EC60) and its events put in order (0x3A1BA0) | mine |
| 2026-12-30 | A table of the game's that our own code makes an object with is named in `gone_026g.py` (`HANDED`): what gets to the code that is gone is worked out from the game's own code, which no longer names such a table once its maker is Rust. The leg's dumper was the case: its method was gone, and the walk that calls it was alive | mine |
| 2026-12-30 | A native function that walks what Rust makes, through the methods of what it walks, is ported with the last native maker of those things, or before it: the tables' methods go with the maker, and nothing that works out what is gone sees a call through a table. Found on the walk of the clips that play (0x39EDE0) | mine |
| 2026-12-30 | Who looks at a tree gives no resolver: the built exe stops at one who does. The player, its one caller (0x2D78D5), has a tree with its clips | mine |
| 2026-12-29 | Rooms are laid out by what one pass reads, on 64-byte lines, and the host lends them: an engine crate never allocates | mine |
| 2026-12-30 | The match's state belongs to Rust, laid out for the simulation; the native code is decoupled from it by a shim that does not decide the layout. For the match this replaces rule 3 (logic first, state second) | owner |
| 2026-12-30 | `unsafe` is allowed where the state needs it: placing the host's room, a shell's record, a copy. Each one small, behind a safe function | owner |
| 2026-12-30 | A kept world is in two places until the last part: Rust's parts in a ring's room, the others in the game's kept state. One set (`match_host::OURS`) says whose a part is; the game still decides which state is made and loaded, and each of its states has a room | mine |
| 2026-12-30 | The room of a match's state is asked of the process once, at the first match, and used again by every later one: no hole of 10 MB has to be found in the address space at each match's start | mine |
| 2026-12-30 | A bullet names its gun by its shooter's place and the gun's slot at the shot, and its round by its rank; they are looked up at every flight. It holds no pointer | mine |
| 2026-12-30 | A match has room for 192 bullets, the game's pool (0x321A45), where `match-state` had taken the 890 a world's bytes can say | owner asked for the exe's bound |
| 2026-12-30 | A part's old path is deleted with the change that puts it on the columns, not kept beside it behind a switch: taking the part out again is reverting its PR | mine |

## Open decisions

**Who computes the match** (raised by the owner, 2026-12-23: "debatable, but possible"). Decide
before stage 3 is built, because the two need different networking.

| | Every game computes the whole match (today) | The server computes it |
|---|---|---|
| CPU in the game | Every player, and again after late inputs: 46 to 57 rollbacks a second with 12 to 17 players, about half of all steps in one live fight | Its own player, the others only drawn |
| Exactness | Same bits on every machine, else a resync | Not needed between games |
| CPU on the server | Little | The whole match for every room, with lag compensation |
| Shooting | A hit is a hit in the world every game computes | The server decides, from where the shooter saw the target |
| Seeing the others | At their predicted place, corrected by late inputs | Smooth, but a little in the past |

Nothing before stage 3 depends on the answer: physics, movement, weapons and rules are the same
crates either way. So the match is written to be run by a game or by a server, for one player or
for all. How the two feel is judged by playing both, and shooting comes first.

**Mathematical proofs** (raised by the owner, 2026-12-23, with github.com/anthropics/rattle, a
Rust-like language whose programs are proved down to the bytes of the executable).

- Not for the engine's code. It builds only for 64-bit Linux, and its authors call it an
  unmaintained research preview that should not be used in production.
- Its model of the processor covers 32-bit code and x87, so in principle it could prove a port
  equal to the original for every input. Not tried. For a function the size of the closest points
  that would be a research project; a small one is the place to start.
- For our own Rust, a checker that reads ordinary Rust (Kani) is the first thing to try. Two uses:
  that the world parser cannot panic on any bytes, and that a simpler version of a small function
  gives the exact port's answers. The simpler version then replaces the exact one.
- A proof says nothing about how the game feels, and does not replace running the original.

**Sound that knows the walls** (an idea the owner brought, 2026-12-25). Undecided, and not before the sound engine's own
port (step 7): built into the old engine it would be done twice.

- **Muffling**: rays from who listens to a sound. With a wall between, it is duller and quieter, by the material.
- **Around corners**: a sound comes from the doorway that it travels through, not straight through the wall. This helps most
  with hearing where somebody is.
- **Echo of the real place**: rays measure how big and how open it is and set the reverb. Last, after the other two were
  heard in a match: the recordings from 0.69 have their room's echo in them already, and a second one would double it.
- The rays are the Rust physics' own. What they say goes to the sound alone, never into what a match computes, so it cannot
  make two games differ. A few dozen rays for a sound that is heard, some 10 times a second and off the match's thread, is an
  estimate, not a measurement.
- It changes how the game plays: steps behind a wall are quieter. So it is the same for everybody, never an option that one
  turns off to hear better.
- Until now all sound follows 0.69. This would not, which is the owner's to decide.

## Differences

Every place where the Rust engine knowingly gives another result than 0.26g as we ship it.

| Part | What differs | How much | Why | Since |
|---|---|---|---|---|
| 1a | Closest points of a pair whose allowed distance is under a billionth of their distance: the reported point. In a sweep: one that starts or ends 10^19 m away or more | The original reports a point left over from the closest-point call before, Rust always the same one | The original reads memory nobody filled. No caller in the game asks this | patches 470, 471 |
| 1a, 1b | Broken input (infinite, not a number): which not-a-number comes out | Unused bits of a not-a-number | Order of operands in the machine code. Nothing tells them apart | patches 470 to 472 |
| 1b | A shape that turns on its way (`object_query`, `adjust_foot_transform`): its turn | The last bit of a sine, a cosine or an arccosine, for about one input in a million | Our own functions, the same on every player's machine. The original's come from the processor and the C library | patch 471 |
| 1a, 1b | Answers while the x87 runs at 53 or 64 bits | Last bits of a float | The original rounds later there. The engine sets 24 bits on every thread, where both agree | patches 470 to 472 |
| 1c | A walk past a door, a box or another thing that moved: the body may stop or stand differently | The original could answer from one of a body's last 257 sweeps of a kind, if one had started and ended at the very same place; Rust asks the world | The original's caches are not emptied when things move. The cause is read in the code, not measured | patch 473 |
| 1d | Where a grenade, the Sponge or a battery goes after contact | In a 4,800-case run on whole ticks, 976 ordinary throws hit something and stayed in both test areas. After 4 s the median separation was 0.12 m, p90 1.25 m, worst 37.21 m. Twelve disagreed about stopping immediately. On nine recorded grenades, the largest difference just before detonation was 0.58 m. | The solver rebuilds contacts each step. A swept stop also slows the spin. The separate thin-floor difference below remains. | patch 474, #5104 |
| 1d | A step that is no whole number of sixtieths of a second (a part of a tick) | The original drops the rest of the time, up to 16 ms; Rust flies all of it, in steps no longer than a sixtieth. A whole tick is the same three steps | A thing's flight must not hang on how a tick was cut | patch 474 |
| 1d | What a moving thing is stopped by | The original finds it by a box that is brought up to date once a tick; Rust asks where the thing is, every step. Of 4,300 things the original lost one through a thin floor, Rust none | A fast thing left its box within the tick | patch 474 |
| 1d | The notice of a contact | One a tick, of the deepest place, where the thing is after the tick. The original gives one for each thing it touches, from where it was before the last step | Contacts are not kept. The game's listeners remember one contact alone | patch 474 |
| 1d | Two enemies who walked into each other | Whether they did may part in the last bit of the distance (0.76 m) | Two upright segments, written as such and not as any two | patch 474 |
| 1e | The order in which a blast reaches the objects around it | The nearest first. The original's order is that of its box tree | That order hangs on each game's own past, so it could part two games | patch 475 |
| 1e | A trap put down deep in something | Up to 10 cm deep it ends where it did, to 1 mm, but for 1 in 100; deeper than that 1 in 30 ends elsewhere | It looks around anew after each push. The original keeps contacts of the push before, up to four a pair, and they can hide a deeper one | patch 475 |
| 1e | Whether a trap's place is free | Less than 0.1 mm deep is free. Of the places the original refused, about half are taken now; none of up to 10 cm that it took is refused, but for 1 in 500 | After a push by the whole depth the rounding alone said whether the trap still touched | patch 475 |
| 1e | A ball at the edge of a triangle | It gets out by the nearest edge. Bullet takes the last of the three that is within reach | The last one is a slip of `SphereTriangleDetector`'s loop | patch 475 |
| 1e | All hits of a ray: how far along it each is | The hit's own distance. The original writes 1 for each | Nobody reads it | patch 475 |
| 1f | A ray that passes a thing's box by less than 5 cm | It does not meet the thing. In the original about 1 ray in 10,000 did, at a point up to 0.7 m outside of it | The original's trees keep 5 cm of room around a box that moved, and its cast, asked about a shape the ray misses, now and then ends anywhere | patch 476 |
| 1f | What a sensor's list holds, and what a leaving thing wakes | Exactly what the box meets. The original's has about 1 in 30 more, and wakes a body beside the box once in 1,000 times. Who is *in* a sensor is asked after that and is the same | Its broadphase rounds every box outwards, to 1/65,536 of the map | patch 476 |
| 1f | Two things a ray meets at the very same distance | The one that joined first. The original: whichever its tree offered first | That order hung on each game's own past | patch 476 |
| 1f | The order in which bodies walk after one has left | The others keep theirs. The original put the last one in the gap | Same order for all who saw the same joins | patch 476 |
| 1f | How many triangles the log says a map has | The number it has. The original adds a mesh's vertices, and for a box, a ball or a cylinder the number of its kind | Only the log shows it | patch 476 |
| 2b | The sway of a gun whose shooter is wholly out of breath | Less than 10^-15 of a radian, where the original has another number below that | It is 1 less a sine that is 1 to its last bits: the x87 keeps 64 of them, our own function 53 | patch 482 |
| 2e | A grenade set that says more are left than it has grenades | There is none to throw. The original reads past the end of its list | The game keeps both alike. Only a broken world could have it, and those are refused | patch 485 |
| 2f | A hit felt for longer than four and a half hours | Its age in ms is a number of 24 bits, so its end may part in the last bit | Nothing is felt for longer than a second | patch 486 |
| 2f | A thing in the hands that is neither a gun nor a battery, a way to go that has no speed, a state, leap or part that is none | The game stops with a report. The original asserts, or reads whatever is there | A world is checked before it is loaded; nothing in the game makes one | patch 486 |
| 2g | How long a tick is, where it heals or hurts | The same bits below 2^24 ms, four and a half hours | A tick is 50 ms | patch 490 |
| 2g | A body part with more than eight things wrong with it, a wrong that is none of the nine, a kind of hit past the last | The game stops with a report. The original writes past a list | A world is checked before it is loaded; nothing in the game makes one | patches 490, 491 |
| 2g | A grenade's hit that nobody dealt | It hits. The original stops with a fault | The game always names somebody | patch 491 |
| 2h | A blast at a bone its victim's hit model has not, a bullet with no gun, more bullets than there is room for | The game stops with a report. The original reads or writes past the end | A world is checked before it is loaded; nothing in the game makes one | patches 495, 496 and 524 |
| 2h | A stretch of a bullet's path longer than 2^24 ms, a number below 1e-38, the last bit of an arc cosine | May differ | A bullet lives seconds; the processor makes such numbers nothing | patch 495 |
| 2h | More than 255 bullets at once | One way of ticking them, the original's for fewer | There is room for 192 | patch 496 |
| 2h | A bullet in the air whose shooter's slot gets another gun or none (a pickup's swap, another kit) | It flies on by the gun and the round it was shot from: their rows of the match's setup, whose ids it holds since the shot. The original bound it anew at every load, to the gun the slot had then, and so does a game that reads the bullet of another game's world (a join, a resync, a replay's key frame), once: the bytes name a gun by place, slot and rank alone, as they were at the shot. A bullet read so whose slot holds no gun is over | Only a bullet that is in the air while its shooter's slot changes: it keeps its own flight, damage and piercing where the original gave it the new gun's from the next load on. Where it meets another game's read, that game's bullet is of the new gun and the two worlds differ in it until it lands (a resync can repeat for as long, a second or two); before the state was Rust's a load could leave such a bullet out, with the same result. What its hit reads of the round in the game's own records (how much it slows and tires, its icon) is that of a stack of its kind in its gun's list now, and the gun's blow's when the list has none of the kind any more | patch 496, the state in Rust; the owner, 2026-12-30 |
| 2h | A bullet's tracer over a load | The bullet keeps it. The original took every tracer away and made it again at every load | The picture only | patch 496, the state in Rust |
| 2h | A bullets' manager with no world of the game behind it (its engine none) | The game stops with a report where a bullet's shooter is asked of the world. The original flies its bullets and shows nothing of them | No client has one: a match's manager is made with the game's world | patch 496, the state in Rust |
| 2h | The names of the values in a dump of a state (`-debug_hash_mismatch`), and a state older than the ring's 21 rooms there (it keeps 128) | The bullets' values have no names; a load or a dump of a state whose room went to a newer one stops the game | A developer's switch | patch 496, the state in Rust |
| 2i | A world that ends inside a thing, a search that ends on an empty container, a kit's number above 2 | The game stops with a report. The original reads what is not there | A world is checked before it is loaded; nothing in the game makes one | patches 501 to 504 and 526 |
| 2i | How long something is used or cools down, past 2^24 ms | May differ by the last bit | Four and a half hours; a match is shorter | patches 501 to 504 and 526 |
| 2i | How full a cooling artefact's cell is drawn when its kind has no cooldown and time is left | Another number | No artefact of the game has none; it is only drawn | patch 502 |
| 2j | A place from 20 on, a kit from 3, a team from 2, more than 512 points or spawners, 10 batteries on the hud or 5 areas | The game stops with a report. The original writes past its lists | A world is checked before it is loaded; no map has as many | patches 505 to 509 |
| 2j | Who found or took a battery is no place of the match | It is nobody. The original counts for memory past the list | Only a broken world says so | patch 509 |
| 2j | A choice between points where none is left to choose | The game stops with a report. The original looks for ever | No map has none | patch 506 |
| 2j | Who is in the match (the statistics' `m_active_in_match_players_mask`), once statistics are made and once a match starts | Nobody: 0. The original leaves the word as the memory was: its constructor (0x2F4B40) and its start of a match (0x26D8D0) do not write it | Only a team match's rule writes it, as a player enters or leaves; a world has it | patch 505 |
| 2k | A gun in neither of the two slots, when the key of the next or the previous gun is pressed | It counts as the second. The original reads past its table for one of the two keys | A gun in hand is in one of the two | patch 488 |
| 2k | Somebody with nothing in their hands moves, or an empty answer of what a ray's shape belongs to | They walk; it belongs to nobody. The original stops with a fault | Whoever plays holds something, and every shape of the game's says whose it is | patches 488, 489 |
| 2k | How a turned player faces | A sine or a cosine in a million differs by its last bit | Our own functions, the same on every player's machine | patch 489 |
| 2k | A ray that looks for others meets a battery's body | It spots the battery, as the owner decided on 2026-10-19. What we ship takes only `victory_item_core` for a battery, which no client makes, and goes on to what is behind | The rule we meant to have since patch 38 | patch 488, `docs/notes/spotting.md` |
| 2l | A set whose traps stay no time at all when they fired or were disarmed, a trap that exploded with time left in its state | It is gone, once. The original takes it out of its lists twice, which breaks them | No set of the game's is so | patch 525 |
| 2l | Something that is no player steps into a trap | The game stops with a report. The original stops with a fault | A trap's sensor meets only players | patch 525 |
| 2l | How a grenade lies in a hand | A sine or a cosine in a million differs by its last bit | Our own functions, the same on every player's machine | patch 498 |
| 2m | Several players in one zone, a base or a trap in the same step | They are told of in the order of their places. The original's order is of when they came and of where they lie in memory, which differs between two games | Every game the same | patch 510 |
| 2m | An anomaly's zone that rests after it hurt somebody, and hurts two in the same step | It rests, once. The original takes it out of the world twice, which breaks its lists | No map has such a zone that is ever on | patch 512 |
| 2m | Somebody whose memory is given back while a zone still has them | They are forgotten. The original stops with a fault | A player's memory lives as long as the match | patch 510 |
| 2m | A world is loaded while a zone's effect plays for somebody | It plays on for who is in the zone and ends for who is not. The original compares two lists that it takes to be in order, and may end or start one too many. Only seen, never computed with | The lists are in no order | patch 511 |
| 2m | How far into its effect a zone is, whose effect has several spans | The last bit. The original adds every other span apart | One plain sum. Only seen | patch 511 |
| 2m | An anomaly none of whose states has what it wants, more than 20 who use one thing in a loaded world | The first state, without the original's line in the log; the game stops with a report, where the original writes past its list | A world is checked before it is loaded | patches 512, 513 |
| 2l, 2n | The fourth float of each axis of a place that is another's times a third: a grenade and a battery in a hand | A zero of the other sign. The original multiplies them too, one by a wrong number (0xEE919) | Nobody reads them; a world has their bytes, and every game has the same | patches 498, 515 |
| 2n | A container's list that has room but ends nowhere | The game stops with a report. The original writes at address 0 | A list ends at its begin or behind it | patch 516 |
| 2o | The weight of a gun with rounds in it, whose player has no slot of such rounds | The gun's own. The original reads the weight from behind the last slot | No kit has a gun without its rounds | patch 517 |
| 2o | A battery is put down by somebody who had nothing in hand before | Their hands stay empty. The original takes what is behind the last slot for an item | It is only so before their first choice | patch 517 |
| 2o | A kit whose skills add up to less than no artefact | It takes none. The original gives them every pocket that is free | No skill takes a slot away | patch 517 |
| 2p | Somebody comes into the world with no gun, and their class has no object for the hands | The game stops with a report. The original writes that they hold nothing and stops with a fault (0x1F25BF) | The server leaves a kit without a gun out of a match (`notes/match.md`, section 23) | patch 519 |
| 2p | A bullet whose shooter has no player any more hits somebody | No mark is made. The original stops with a fault | Nobody is there to see it | patch 521 |
| 2p | A kill's record of the killer's own last hit (+73Ch), and the unused numbers beside a death in the statistics | Not written, not computed | Nobody reads them | patch 521 |
| 2p | The word before the memory of a loaded world's clips (FFBDDDDDh) | Not written | It marks an array for a debugger | patch 520 |
| 2p | A player who has an effect of its own or a hit effect where it is saved, or carries a battery whose record the world's format has no view of (a user who is not its carrier, a container past the rule's two, a clip to wait for that is none of its two) | The game stops with a report at the save. Revision 118 wrote the state, and the match server refused the world it was in | The head of a state is rows, which hold what the format's check lets through; none of 269,438 recorded states has such an effect | patch 520, the state in Rust |
| 2h | A console setting of a bullet's trail changed in the middle of a match | It counts from the next match on. The original read it at each tick of a bullet | The setting is a row of the match's setup, the same for the whole of it; the trail is only shown | the state in Rust |
| 2p | A replay's key frame that is no world of its match, by the check a world sent passes | It is not loaded, a line in the log says why, and the replay stays where it was, as when it has no key frame for the time | One check for every world of another game | patch 87, the state in Rust |
| 2p | A world of another game with a player at a place this game has no player for, in a kit this game has no player for, or whose state's head is not as long as the place's profile says | Refused before the load, and a new one asked for | The heads are read into rows with the place's profile, and the check reads with what the reader reads with | patch 87, the state in Rust |
| 2q | A game started with `-dump_game_states_start_time` or `-dump_all_game_states_occurances` | No file of a step's state is written (tick_events 0x2D2357..0x2D242A called dump_game_state 0x3285D0) | Two debug keys nobody starts a game with: a tick's world is written by `SKHID_WORLD_DUMP`, and `-dump_hashes` says each stop's hash as before | patch 522 |
| A1 | A bone's turn, and its scale | A sine, a cosine, an arc tangent, an arc cosine or a power in a million may differ by its last bit; in 40,000 trees of clips none did | Our own functions, the same on every player's machine | patch 560 |
| A1 | A clip with fewer than two knots in a channel, with knots that go down, or shorter than its own offsets say | The game stops with a report. The original reads whatever is behind it, or looks for ever | No clip of the game is so: all 1,214,721 channels of the 2,645 clips in its files and patches have two knots or more, in order | patch 560 |
| A1 | A bone's scale of less than nothing at a weight that is no whole number | It is no number, as in the original, without the C library's report of it | A clip that shrinks a bone to less than nothing would be a broken one | patch 560 |
| A2 | A tree the original never comes back from: a speed that stays below nought, a turn whose moment is behind already, a place the speed's change never reaches, a round of intervals or a weight's rest that takes no time | Ours comes back: a lexeme that plays backwards comes to the marks and ends behind it, a turn is at its step's end, and a place that is never reached and a round without time have no event (`events.rs`) | A game that met one would hang. 2,923 of the check's 15,000 made-up rows are such | patch 561 |
| A2 | A lexeme that plays backwards into its turn by less than 1/524,288 of what is left a round | As above. The original comes back after 80 ms or more of one search | Longer than a frame; no recorded speed is below nought (0 of 9,878) | patch 561 |
| A2 | A change of weights that goes to joined weights | Ours takes the weight the change comes from for what it rests at. The original takes the address of the first joined weight for a weight (0x3B6ADD) | The builder never makes one where a lexeme has one weight, and no recorded lexeme has more or any joined weight (0 of 32,169) | patch 561 |
| A2 | A change right among a lexeme's joined weights, in no other change | Ours puts what the change goes to in its place. The original also takes the lexeme's last weight away (0x3B0C7D finds the change in no slot and counts one less) | The builder puts a change only in a lexeme's own slot, or under another change | patch 561 |
| A2 | A follower whose leader ended with its clip, while something else moves it, or beside another lexeme of the group without a driver | The game stops with a report when the record that stands in the leader's place is in an interval the leader has not. The original reads a length that is not there | No expression says a clip that ends its lexeme (playback 2): 0 of 32,169 recorded lexemes | patch 561 |
| A2 | A change that was over before the tree's time | Both go back in time for it; ours looks for the next event before, the original after the change is taken out: an event 5 ms apart in one made-up row | The tick that passes a change's end takes it out | patch 561 |
| A2 | The link of a lexeme that left (+38h), a record that is nobody's any more, the turn and the scale of a lexeme's gathered movement | Other bytes, or not written | Nobody reads them | patch 561 |
| A2 | The log line of a tree that skips a long gap (0x3915F0) | Not written | A debug line | patch 561 |
| A2 | Who looks at the clips that play is told of each in 260h bytes (0x39F278) | Ours gives nought where the original leaves what its stack held: the bytes of the name's and the path's room behind their noughts, and the bytes between fields | Neither of the game's two dumpers reads them (0x2FBA00, 0x344640) | patch 561 |
| A2 | A tree a world brought is looked at, with a resolver for its clips | The game stops with a report. The original makes each clip of its number for the path it tells | Nobody asks so: see the decision | patch 561 |
| A3 | The bytes of a cooked clip the original leaves as they were: behind a bone's name, a spare cubic, the end of a list's name | Nought | So a cooked clip is whole as bytes | patch 562 |
| A5a | A weight of nought is said before another weight in a sum (`a * 0 + b * 0.5`) | Ours leaves out `a`. The original gives the nought to `b` too (0x3B02A0), leaves both out and reads a node that is not there (0x39A069) | Only sums of three, or inside another weight, meet it: with two, the other weighs 1. No recorded tree has it | patch 566 |
| A5a | The same lexeme twice, and not last in the order | Ours has it once with both weights. The original leaves the second one in the list, and drops as many lexemes from the list's end (0x398CDA) | Its own fault: a part of the body would have no clip | patch 566 |
| A5a | The same lexeme twice, without a weight or with weights that change in two ways | The game stops with a report. The original reads through 0 (0x398770, 0x3980E0) | Both stop: the original's fault is a crash | patch 566 |
| A5a | One and the same node twice in an expression | As two lexemes that are the same. The original looks for it only among those of the first sum it has read, and else makes a ring of its list (0x3B0306) | It never comes back from that | patch 566 |
| A5a | A lexeme weighs nothing and others come and go with it, and its blend or its group is nobody else's in the tree | They have its blends. The original takes the word behind its table of blends for one, or writes behind its list of groups (0x39A6D0, 0x398F67) | The original reads or writes what is not its list's; what comes of it depends on what stands there | patch 566 |
| A5a | A lexeme in step with one that weighs nothing | The game stops with a report. The original reads through 0 (0x39A0DB) | Both stop: the original's fault is a crash | patch 566 |
| A5a | The two matrices of a new object, a new record's movement (+0..+4Fh), the bytes between fields | Nought, where the original leaves what the memory held | Found by laying 825 trees into memory of CDh. `set_target` writes where each object stands right after the first tree is made (0x391290), the tick where it is moved to before it reads it, and a lexeme's start, the first thing that happens to it, its movement | patch 566 |
| A5a | One interval of a clip alone (0x395100, 0x3952A0) | Its length may differ by a last bit for a clip that is not in the game | See the decision; now the same as for its lexeme | patch 565 |
| A5 | A weight group of several lexemes that comes at once but goes over some time, taken out whole | Ours takes all of it out over that time. The original counts room for the first of them and writes all (0x39CCB6 asks the old leader's blend in, 0x3A32D8 the new one's blend out), over its own queue and objects | Recorded trees have such groups (623 of 7,802), none of them on its way out | patch 566 |
| A5 | A target for a player whose every lexeme has ended | Everything in it comes. The original reads address 44h (0x39E395) | A game that met it would stop | patch 566 |
| A5 | A lexeme of two weights or more, or of a joined one, that comes over some time | It comes from nought to all of them. The original takes their count for a blend and stops (0x3A46E9) | No recorded lexeme has two weights | patch 566 |
| A5 | A lexeme that leads a time group and has fewer intervals than who led before | It starts anew. The original reads an interval that is not there (0x3A2967) | All lexemes in step with each other have as many (9,103 of 9,103 recorded groups) | patch 566 |
| A5 | The size a tree says it has, when a target starts its time group's leader in another interval than the old one was in | What it takes. The original counts by the old one's interval (0x39C8D2) and writes by the new one's (0x3A2942), up to 3Ch bytes apart | Only a copy of the tree reads it, and it has 7Ch bytes to spare | patch 566 |
| A5 | The log's line "oooops!" for a lexeme of two weights (0x3A3B43, 0x3A3F92, 0x3A54B3) | Not written | A debug line | patch 566 |
| A6 | A tree the original writes so that no game can read it: more than three operands or 63 lexemes, an interval that is not its clip's, joined weights, a blend that is slow at both ends | The game stops with a report. The original writes too few bits, or calls what is not there | None of 3,901 recorded trees has any | patch 568 |
| A6 | Two blends in a tree that a world does not tell apart (0.2 s and 0.3 s) | Written once, and read again as 0.3 s. The original writes an index the reader has no blend for | The game asks for at once, the jumps' two and 0.3 s only | patch 568 |
| A6 | A lexeme whose start is still to come | Its start is not said. The original writes nought for what comes and goes on with what a reader takes for the next lexeme's | A world is saved after the tick that starts them | patch 568 |
| A6 | A tree of no lexeme | It is read. The original never comes back from it (0x3A9ECC) | Only the tests make one | patch 568 |
| A6 | A world that names an interval its clip does not have | The clip's last. The original takes what stands behind the clip's marks | The clips of a match are the same in every game | patch 569 |
| A6 | A float that is no number, in a tree that is written | It is written and found again. The original writes the place behind the last | Every game refuses either; patch 118 leaves none to write | patch 568 |
| A6 | The byte of nought behind a tree whose last byte is full, the room's rest as its owner told it, a line of the log for a number with too many bits | Not written | Nobody reads them | patch 568 |
| A6 | A kept world without the player's tree, put back | The player has none. The original stops with a fault (0x395C39) | A player in a match has one | patch 569 |
| A7 | A hand, or fingers, told to go back on their way (a sprint begun and ended within 0.3 s) | They turn where they are, and are back after as long as they were gone. The original starts the way back elsewhere on the curve: a hand is there up to 59 ms earlier or later, and fingers count what was left as what is behind, so they jump | The jump is a fault that is seen | patches 570, 571 |
| A7 | The bones of an arm that holds a gun | Up to 0.0011 in a matrix over 1.3 million of them, half of them to the bit. The elbow is at most 0.19 mm away and the hand on the gun 0.01 mm | See "Decisions" | patch 570 |
| A7 | A hand on its own shoulder, or an arm so straight that its elbow is on no side | An arm. The original divides by nothing, and that frame has no numbers for it | Only the original's fault. No clip or gun of the game comes there | patch 570 |
| A7 | A gun without a place for a hand, or without the bone that leads it | The hand, and the fingers, are where the clips have them. The original reads whatever is there | No gun is so: 2,249 models and 73 skeletons read | patches 570, 571 |
| A7 | Fingers in a world a game kept for itself | How long their change takes comes with it (8 bytes more, in what is never sent). The original leaves it out, and one that a rollback brought back went on by the length of a later one | A rollback must bring back all of a state | patch 571 |
| A7 | A mark 9 of a clip's `left_hand_corrector` or `right_hand_corrector` (the lobby's set, quick) | Quick, as every other odd mark. The original takes 300 ms, one comparison is missing (0x390AC1..0x390AD7) | No clip has it: all 2,613 read | patch 571 |
| A7 | The console's `ik_on_legs`, `ik_on_legs_debug_draw`, `ik_foot_capsule_radius`, `hands_ik_*_transition_time*`, `fingers_*_transition_time` | Nothing that is seen comes of them | See "Decisions" | patches 570 to 572 |
| A8 | The three bytes behind a bone's reader bits (+19h) | Nought. The original leaves them as the memory was | So a skeleton is whole as bytes | patch 573 |
| A8 | Two bones of one name in a skeleton of more than 16 bones | The first told has the first of the two tracks. The original's sort does not say which | No skeleton of the game has a name twice (0 of 93) | patch 573 |
| A8 | A skeleton's config with another number of roots than one, or a `mask` that is no whole number | The game stops with a report. The original takes the first value for the root, and the mask's bits as they are | None of the 93 is so | patch 573 |
| A8 | A clip's file that ends early, has more behind its last list, a curve without a point, or a list with fewer kinds than marks | The game stops with a report when the file was read. The original reads what is behind it | All 2,613 files are whole to the last byte | patch 562 |
| A8 | The slots for addresses in a clip's file | Left as they were | Nobody reads them any more | patch 562 |
| A8 | A track's curve with weighted tangents, one that never changes (`is_static`), or one that goes on before its first key or after its last (`pre_inf`, `post_inf`) | The game stops with a report when the map is loaded. The original can do these | None of the game's tracks (three, in 14 maps) has one, and only the console command `demo_play` follows a track | patch 575 |
| A8 | A track's key that goes to the next by a mark instead of a tangent (the value stays, or jumps at once) | The game stops with a report when the map is loaded. What the original answers hangs on what the curve was asked before | None of the 258 keys of the game's tracks with another after them has one | patch 575 |
| A8 | A track's channel that is no place and no turn; keys that do not go up in time | The game stops with a report. The original writes behind its six channels; of two keys at one time it finds either | None of the tracks is so | patch 575 |
| A8 | A track's turn | A sine or a cosine in a million may differ by its last bit | Our own functions, the same on every player's machine; only a camera sees it | patch 575 |
| A8 | A request for class 200h or 202h | The manager finds no cook, as for any number the game does not know | Nobody makes one | patch 574 |
| A9 | A scene's config with a link that leads nowhere, into a clip, out of a target into a mix, or twice into one target; a target or a mix of nothing; a mix that is a share of itself; an id or a target's number twice; no target; a clip without an interval or one that repeats from one it does not have; a caption that is not `TARGET_<number>`; a type of node or interpolator the game does not know | The game stops with a report when the map is loaded. The original goes on with the last link, reads what is behind an array, or recurses until the stack ends | None of the 19 scenes is so | patch 576 |
| A9 | A clip that starts behind its last interval | The game stops with a report when an object plays it. The original starts with interval -1 | All 19 start at 0 | patch 577 |
| A9 | The memory of a scene with mixes | All of it goes back when the scene ends. The original loses each share's weight and blend | No scene of the game has a mix | patch 576 |
| A9 | The buffer an expression is in | Fewer bytes of it are used: the original lays each clip's intervals twice and reads the second ones | Nobody reads the first ones, and the buffer is the asker's own | patch 577 |
| A1 | The turn of a bone that is only drawn | At most 1e-5 in a number of its matrix against its parent (the worst found over all 1,754 body clips in mixes of one to six: 4.6e-6); its place not at all | Single precision, four bones at a time. What a bullet meets is unchanged | patch 560 |
| A4 | With the option on, the picture of a body under 1/8 of the screen's height and off the aim | Fingers, toes, eyes and jaw stay as they were against hand, foot and head | Too small to be seen; 35 of 69 bones | patch 563 |
| A4 | With the option on, one under 1/14, and one under 1/60 | Its bones are one frame late, or three (at most 40 and 60 ms), and mixed of two poses | Half and a quarter of the mixing, in even steps. What a bullet hits is not late, as before | patch 563 |
| A4 | With the option on, where a footstep of such a body sounds (0x2A63C0 reads the toes of the picture) | Where the toes were one or three frames before; when it sounds is the clip's event, as before | 0.1 m at a run at 60 frames a second, 0.35 m for one over 85 m away | patch 563 |
| A4 | With the option on, the fingers of a far player who holds a gun | None are held any more: they are around the gun as in the original, and in a reload where the clips have them, one frame late or three as the body is. Only who holds nothing, or a thing without places for fingers, has them held | They cost nothing at rest | patches 563, 571 |
| A3 | A cooked clip's bytes | Another layout. Its knots, cubics, marks, kind and length are the original's | Read faster, and smaller | patch 562 |
| A3 | A curve that takes no time (no two of its knots are 1e-7 apart) | The game stops with a report when the clip's file was read. The original leaves the cubic as the memory was | None of the 2,613 clips has one | patch 562 |
| A3 | A curve whose control points go back in time | The game stops with a report when the clip's file was read. The original counts its spans as if they did not | None of the 2,613 clips has one | patch 562 |
| A3 | A clip of more than 65,535 cubics in channels that have more than one | The game stops with a report when the clip is loaded | The largest has 50,020 | patch 562 |
| A3 | A cubic asked at a moment that is no number | A channel that never changes gives its number; the original gives none | A clip's time is a number, kept within the clip (0x39FFD0) | patch 560 |
