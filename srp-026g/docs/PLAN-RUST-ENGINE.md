# The whole engine in Rust

Status: **started**, 2026-12-23, on the owner's word. No release is authorized by this plan.

The 0.26g client is replaced from the inside out, one part at a time, while people keep
playing it. It ends when the 2015 executable is no longer needed and everything that runs
is built from Rust source.

- How to do one part: the skill `ship-of-theseus`.
- How to prove one part: the skill `verify-port`.
- Networking in detail (T0 to T8): [PLAN-RUST-CLIENT.md](PLAN-RUST-CLIENT.md).
- Hooks and layers: [rust_patches.md](notes/rust_patches.md).

## Roadmap

Each row is swapped inside the running game and comes in a normal release. Update the status in
the PR that changes it: **open**, **in work**, **built**, **played**, **released**, **native code gone**.

| # | Part | Status |
|---|---|---|
| 0 | Ground: compare two builds tick by tick on replays; how Rust gets into the game (arena or DLL) | open |
| 1a | Physics: closest points of two shapes (GJK, EPA) | **built**: patch 470, the original's bits on 480,000 calls, about a quarter fewer cycles. Not played, not on main |
| 1b | Physics: sweeps and rays through the world | **mostly built**: a moving shape's first touch (patch 471, the original's bits on 482,400 calls) and where a ray meets an object (patch 472, on 439,200 rays). Not played, not on main. Open: the walks through a mesh's and a compound's tree |
| 1c | Physics: the character controller | open, written for the bots |
| 1d | Physics: thrown and dropped things | open |
| 2 | The match: movement, damage, weapons, bullets, equipment, map objects, modes | open |
| 3 | Networking and rollback | open, first part on an old branch |
| 4 | Interface without Scaleform | in work on `feat/rust-ui`, `feat/native-ui-kit` |
| 5 | First person: weapon in hands, camera, sounds, particles | open |
| 6 | Renderer on wgpu | in work: a map viewer draws still maps with their materials, decals, sky and fog, without glass, grass and light ([plan](notes/rust-renderer/README.md)). Nothing in the game yet. Shaders recovered on `feat/shader-sources` |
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
| **Close** | Grenades and dropped things, traps, anomalies, the parts of animation that decide no hit | The same rules and numbers. Results within bounds set before the work, from how the original behaves. A better method is allowed |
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
| Walk tick, sweep, GJK, EPA, ray | In `crates/mapdata/src/controller`, for the bots. The cast is exact to the bit. The walk tick was within 0.1 mm in 881 of 1,000 steps when last measured (2026-11-12) |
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
  solver need not be ported for them. Rapier can be fitted to the original's throws, and it does
  not let them fall through floors, which the original does. Rapier must then give the
  same bits on every player's processor (`enhanced-determinism`). Test that first. Where it does
  not, patch our copy of Rapier.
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
- Decide where large parts live: the arena is 4.25 MiB with no allocator. Proposed: hooks in
  the arena, large parts in one DLL shared with the interface.

**Done when** `world-diff` finds nothing between a build and itself, and finds a planted
one-bit change.

### 1. Physics

1. Shapes, broadphase, ray, sweep and contact queries, moved out of `mapdata` into
   `crates/physics`, which the game and the bots both use. A move that changes no result renames
   no bot map: `built-keys.tsv` is recorded again, with the reason in the PR. A changed result
   moves an `*_ALGO` number, all 16 maps are rebuilt, and the bot gate in `AGENTS.md` applies.
   Done: closest points (patch 470), the time of impact (patch 471, in place of 403 and 404) and a
   ray at one object (patch 472).
   Patches 225, 235, 262, 264 and 268 (rays and trees) go when their native callers do.
2. The character controller, every remaining difference bounded and written down.
3. Rigid bodies (grenades, dropped items, batteries, traps) on Rapier, patched where it needs it.
4. The whole world object behind the native interface.

**Done when** on the reference replays every tick matches or differs only as the table of
differences says, and Bullet's native code is unreachable.

**1b, sweeps and rays: how** (2026-12-23; built: the time of impact, patch 471, and a ray at one
object, patch 472; open: the walks through the trees).

- The cut: `btCollisionWorld::objectQuerySingle` 0xA14E0 (one sweep, one object) and
  `rayTestSingle` 0xA02D0 (one ray, one object). Both are plain functions with two and four callers,
  and every sweep of the game comes through the first (`convexSweepTest` 0xA36E0, 13 callers).
- Behind them: the mesh's tree, a compound's children, each triangle's cast, the time of impact.
  Patch 268 ends with it. Patch 225 (the broadphase's tree) stays outside.
- The code is the bots'. In the physics crate already: `cast.rs`, `motion.rs`, `ray.rs`; still in
  `mapdata`: `mesh_bvh.rs` and `compound_dbvt.rs`, which build their trees from the map file, where
  the game's are read from its memory. Shapes may turn on the way: ten of the 13 callers are the
  character controller's and never do, but `object_query` 0x76920, `adjust_foot_transform` 0x778B0
  and Bullet's stock controller (0x9C780) can.
- The hits still go to the game's own callbacks (`addSingleResult`). They move with the controller, 1c.
- The closest hit so far ends a triangle's cast early, as patch 404 did. Speed is measured later.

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

Its own plan, with the order of work: [notes/rust-renderer/README.md](notes/rust-renderer/README.md). Its rules:
[renderer/AGENTS.md](../renderer/AGENTS.md).

- The cut is the old renderer's outer edge. The engine hands it a stream of commands
  (`scene_renderer`, a one-way queue), but these carry handles to objects of the renderer's own
  resource classes. So the Rust renderer takes both, and the few direct calls beside them. The old
  one never starts. The two never share a frame, a device or a loaded file.
- wgpu and the adapter live in one DLL; the arena keeps only the hooks' entry code. A missing or
  wrong DLL stops the game with a message.
- The thread that computes the match never calls wgpu or a driver. What the match reads from a
  model (a muzzle's place, a bind pose) comes from the file alone: the same bits on every machine.
- The renderer asks for a finished pose of a moment. Poses belong to the first-person part and the match.
- A separate 64-bit map viewer comes first: it needs no game and no pose, and shows a still map.
- To measure before the game's side is built: wgpu's address space in a 32-bit process.
- Shaders are written by hand from our recovered HLSL, each held to the shipped program's arithmetic.
- Players get it after the native interface (4) is complete: Scaleform draws with Direct3D 11,
  which wgpu does not have.

**Done when** every stage of the frame is within its limit or has a row in "Differences", and the
old renderer's code is gone from the player's download.

### 7. The old executable goes

What is left is the host: resources, sound engine, window, input, threads, start-up. When they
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
| 2026-12-23 | Part 6: rules first, strict, then design, then code; compile seldom while the machine is busy | owner |
| 2026-12-23 | Part 6: cut at the renderer's outer edge, not at the command stream alone | mine, from cut.md |
| 2026-12-23 | Part 6: deferred with a thin first pass; one set of light functions; lights by cells of the world | mine, from frame.md |
| 2026-12-23 | Part 6: WebGPU's default limits, but 1,024 texture layers; `primitive-index` and BC textures required | mine |
| 2026-12-23 | Part 6: FXAA stays a choice beside SMAA and TAA | owner |
| 2026-12-24 | Part 6: what the processor and the shaders share is declared once, by a plain Rust macro: no macro crate, no generated files | mine, from shaders.md 3.7 |
| 2026-12-24 | Part 6: a solid material is a key of two facts (form, sides), one row of numbers and 11 texture slots. What no program draws yet has a name, and the loader has to say it | mine |
| 2026-12-24 | Part 6: `shaders` knows no files. `scene` makes the key, the row and the textures of a material and keeps nothing else of it. Its draw list is sorted by that key | mine |
| 2026-12-24 | Part 6: the limits of the shaders' proof do not move. What lies over one is listed with its cause and a bound counted from the programs' steps, or it is a fault | mine, from shaders.md 6.4 |
| 2026-12-24 | Part 6: WGSL is written by hand. The shipped program, run by our interpreter, is the judge; ours runs on the processor for that (`renderer/shader-proof`) | mine, from shaders.md 6 |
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
| 2026-12-23 | The game's own closest-point function stays reachable for shapes the game never makes (a convex hull). It goes with the last native caller | mine |
| 2026-12-23 | The physics crate stays compiled for size: for speed it was slower (2,350 cycles a call against 2,050, with AVX2 2,300), with the same answers. More speed comes from fewer calls a sweep, in 1b | measured |
| 2026-12-23 | Patch 401 (hand-written capsule support) deleted: all its callers are behind 1a | mine |
| 2026-12-23 | Leaf functions are proven on the real CPU (`native_run_026g.py`), not in Unicorn, which flushes tiny numbers the other way round | mine |
| 2026-12-24 | Part 6: what a match changes of the still map is a bit a thing of the map, and what flies off a lamp has a fixed row. Only what comes and goes gets an id with a generation | mine, from scene.md |
| 2026-12-24 | Part 6: a texture of its own for each file and one bind group for each material, not arrays by class. The draw list is sorted by material, so a frame binds at most as many as the map has, 188 to 262 | mine, from frame.md 10.1 |
| 2026-12-24 | Part 6: a limit over WebGPU's default, or a feature, is asked for by the first pass that needs it. So far that is BC textures alone; `primitive-index` and 1,024 layers wait | mine, narrows the row of 2026-12-23 |
| 2026-12-24 | Part 6: the raster is held to a plain ray caster on the processor over the same scene, pixel by pixel, before light is built on it (`renderer/still-proof`). It bounds each number by counting a card's steps | mine, from proof.md 1.6 |
| 2026-12-24 | Part 6: tools and proofs draw on the processor's Vulkan driver and refuse any other. A graphics card is named by whoever wants it and never taken in its place | mine |
| 2026-12-24 | Part 6: a map's weather is one row of numbers, a table of 256 angles and three textures; sky and fog are functions of a direction and a place, without the game's dome and ball. A map whose sky cannot be read is refused by name | mine, from frame.md 5.3 |
| 2026-12-24 | Part 6: the last picture is kept in 10 bits a colour and encoded; sharpening and the player's gamma are one pass, the same for a window and for a file | mine, from frame.md 4.6 |
| 2026-12-24 | Part 6: the light from all sides asks for 1,024 texture layers, the first limit over WebGPU's default: a cube takes 6, so London's 157 make 942 in one array, Vector's 71 make 426, Rudnya's 70 make 420, and only Radar Station's 35 stay under 256. A browser without them cannot show such a map | mine, as the row of limits says |
| 2026-12-24 | Part 6: the probes' cubes lie in two arrays, sharp ones with the map's largest side and `_diffuse` ones. A smaller cube takes the lower mips, so its upper ones are empty: 4 MiB more on London and on Radar Station | mine; one binding for all probes of a cell |
| 2026-12-24 | Part 6: what a scene's mark means (0.69d's tiers, London's mirrored rays) is read once, by `scene`, into rows; no shader asks for a mark | mine |
| 2026-12-29 | The spatial index (#5111, [its note](notes/spatial-index.md)) is a free part: it decides only what is drawn. It still gives every object the game's own verdict, because that costs nothing | mine |
| 2026-12-29 | An engine crate that needs four floats an instruction uses `core::simd` (`portable_simd`, on the nightly we pin): `core::arch`'s intrinsics cannot be called from code that forbids `unsafe`. Each lane is written as the scalar sum, so results do not hang on the width | mine |
| 2026-12-29 | Rooms are laid out by what one pass reads, on 64-byte lines, and the host lends them: an engine crate never allocates | mine |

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

**The renderer** (part 6). Each has a recommendation; the reasons are in the notes.

| Question | Recommended | Needed before |
|---|---|---|
| Native interface complete before players get the renderer? | Yes | its release |
| Borderless window in place of exclusive fullscreen (wgpu has none)? | Yes | its release |
| Both renderers selectable at the start, with no automatic change from one to the other? | Yes, for a few releases | its release |
| Drop computers without Direct3D 12 or Vulkan, and which weak card must still run it? | After counting the players' cards | its release |
| Maps with an older build's look: one set of sources for all, their looks as map settings later? | Yes | line A, step 4 |
| Exposure metered from the place and not from what the screen shows? | Yes, as a difference with its row; the original's way until then | line A, step 5 |
| No reflections traced through the screen, no sun rays at first? | Yes; rays come back as light in the fog | line A, step 5 |
| Fewer graphics settings (frame.md 8), render scale as the main one for weak cards? | Yes | its release |
| The reference the picture is held to | The released game at one fixed revision, not the stock executable | line C, step 1 |
| Who accepts a difference | The owner what is visible; for the rest a reviewer who did not write it | the first row |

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

## Differences

Every place where the Rust engine knowingly gives another result than 0.26g as we ship it.

| Part | What differs | How much | Why | Since |
|---|---|---|---|---|
| 1a | Closest points of a pair whose allowed distance is under a billionth of their distance: the reported point | The original reports a point left over from the call before, Rust always the same one | The original reads memory nobody filled. No caller in the game asks this | patch 470 |
| 1a, 1b | Broken input (infinite, not a number): which not-a-number comes out | Unused bits of a not-a-number | Order of operands in the machine code. Nothing tells them apart | patches 470 to 472 |
| 1a, 1b | Answers while the x87 runs at 53 or 64 bits | Last bits of a float | The original rounds later there. The engine sets 24 bits on every thread, where both agree | patches 470 to 472 |
| 6 | Small things at shading quality 0 | The game leaves out their normal map under 0.75 of its measure on the screen. Here a surface has the same material at every distance and setting | Rules 3 and 4 of `renderer/AGENTS.md` | step 2a, in no build yet |
| 6 | Normals of a surface without a normal map, and between two layers | The game stores them at the length that interpolation left, which its encoding reads as another direction, one that changes as one turns: up to 1.7, 3.8, 8.4 degrees at a shape's edge between vertex normals 20, 30, 45 degrees apart; between two layers 0.7 at p99, 2.8 at most | The direction is what the author made (shaders.md 6.4) | step 2a, in no build yet |
| 6 | Normals of a model that is scaled unevenly | The game turns them by the model's own matrix, which is wrong for them. Of 29 map folders 21 have 1 to 85 such models with a normal over 1 degree off, of 263 to 2,237; the worst are stretched and flattened boxes, 84 degrees. Ours is within 0.00001 degrees of the true one | The inverse transpose is right, and equal at even scale | step 2a, in no build yet |
| 6 | The second layer on a mesh without colours | The game takes the uv's x for its weight, by accident of what is bound (0x1DE124). Here the colour is white, so the first layer covers all. Two parts on the four maps, both on Vector | White is what a missing colour is everywhere else in the engine | step 2b, in no build yet |
| 6 | Holes in passes that write only depth | The game's leave out the holes torn by a layer's weight, one reads mip 0, one takes a missing texture as alpha 0. Here every pass has the same cut | What is not drawn hides nothing | step 1, in no build yet |
| 6 | The weight of two layers at a vertex weight of 0 under a full mask | Not a number in the game, which the target stores as 0. Here 0 | The same picture without a number that is none | step 2b, in no build yet |
| 6 | The place on a tiled mask | At most 48/1024 of a texel of a mask 1,024 wide. Ours is off from the author's by 1.0/1024 in the mean, the game's by 1.8/1024 | Fewer roundings, and fewer steps in the shader | step 2b, in no build yet |
| 6 | The stored normal of what faces straight away from the eye | 2.3 degrees in the proof, 8.4 with other inputs, within 13.6 degrees of straight away, where nothing is seen | The game's encoding breaks down there; ours has no such place | step 2a, in no build yet |
| 6 | The colour of a bright layer under a dark one that covers it all but for a thousandth | 1.6e-6 where a step of the target is 3.9e-3, in 2 of 5.8 million numbers | Roundings of the same formula, in another order | step 2b, in no build yet |
| 6 | What is farther than the game's far plane | The game cuts it off, at 1,500 m in a capture. Here nothing is cut. Of the four maps that is the plane under London, 4.4 by 4.1 km, and the farthest corners of the Radar Station's mountains, 1,600 m from the map's middle | A reversed 32-bit depth needs no far plane, and nothing ends in the distance | step 1, in no build yet |
| 6 | Models past their last distance | Never out: drawn as their last level with surfaces. Only with "Distance detail" at Normal or High; at Normal, of the models placed on `day_4`, those that at least one respawn place is too far from are 157 of Vector's 2,206, 126 of London's 2,104, 42 of `level_01`'s 753, 36 of `level_06`'s 873 and none on the Radar Station. Most are chairs, lamps and bushes | In the game a byte nobody writes decides (scene.md 3.2), so players of one match see different worlds. The authors' last level is there to be seen | step 1, in no build yet |
| 6 | Surfaces without a material, models whose settings do not fit | The map is refused, with the names of the model and the surface, instead of a flat grey: 12 models in 107 projects of the players' files, six of them where a player sees it (scene.md 1.1) | The grey is the engine's sign for a fault of the data. `map-table all` finds it before a release, so no player has to | step 1, in no build yet |
| 6 | The normal under a decal | The game shortens a decal's normal by its strength before it packs it, which bends it towards the eye: 0.5 degrees in the median at a strength of 0.99, 4.8 at 0.9, 8.6 at 0.8, 14 at 0.5. Here it has length 1. Its mix with the surface's is off the true halfway by 0.08 degrees in the mean at 5 degrees apart, 2.1 at 30 (the game's own encoding: 0.04 and 1.4) | A surface must not turn as the player does (rule 1) | step 3, in no build yet |
| 6 | Decals at the edges of things, and at their own | The game takes the mip from the next pixels, which may lie on something else, so seams stand along edges; its samplers repeat, so the texture's far side shows at the border. Here the mip comes from the surface under the pixel, and the texture ends at its edge | An edge is no seam | step 3, in no build yet |
| 6 | The order of decals with the same `draw_priority` | Chance in the game (`std::sort` 0x179650). Here the order of the map's file | The same picture for all players | step 3, in no build yet |
| 6 | Decals that are not meant for still models | Not on them: 72 in 18 of 292 projects, none of the four maps. The game reads the flag (0x28EA40) and paints all the same | The author said so | step 3, in no build yet |
| 6 | Decals without a depth | Not drawn, and counted by name: 116 in 29 of 292 projects, 4 of them London's (`decal_far_distance` 0.01, the near plane). The game divides by 0 and draws what comes of it | A box without a depth holds nothing. To be mended in the content | step 3, in no build yet |
| 6 | The sky's angles | The game reads its table at the corners of a dome and its clouds at those of a ball, and goes straight between them, which moves the air by up to 0.73 degrees and the clouds by up to 1.1 (0.24 and 0.23 in the median); here each pixel has its own angle. Below 100 degrees from straight up, where the dome ends, the last colour goes on instead of black, and the clouds' picture ends instead of beginning again from 93.75 to 97.65 degrees | A direction has one sky | step 4, in no build yet |
| 6 | The sky's table without an angle around the sun | At most 2.8 % of the brightest colour of a height (0.11e's: 5.1 %), 0.6 % at p99 (1.2 %), in the median nothing | The game's 128 columns are nearly the same, and a texture less is read | step 4, in no build yet |
| 6 | The clouds' haze | By the direction from the eye; in the game from the map's middle to a ball 200 km wide (0xA2DC6C): 0.06 degrees at 200 m | One function of a place for all fog (frame.md 5.3) | step 4, in no build yet |
| 6 | Fog nearer than 2.5 m | The game reads half of the table's other end there, as its sampler repeats. Here the first row | The far end of the air has no part in what is near | step 4, in no build yet |
| 6 | Fog of the maps with 0.11e's sky | By the distance to the eye. In the game by the depth straight ahead, so that fog thins towards the picture's edges as one turns: at 65 degrees and 16:9 up to 1.6 times | Rule 1 | step 4, in no build yet |
| 6 | Maps with 0.21d's sky | 64 of 292 projects, all ports, are refused by name | Their formulas are another set, not read yet | step 4, in no build yet |
| 6 | Exposure | One number, 0.18, where the game measures the picture | Until `Meter` (frame.md 10, step 10) | step 4, in no build yet |
| 6 | Maps without a grading texture, 7 projects | Every number of the picture is 17/16 of the game's | The game's own neutral cube ends at 240 instead of 255 (0x1AF3B0), a slip | step 4, in no build yet |
| 6 | Sharpening | Once, by the map's `sharpen_amount`, from the four next pixels in place of a picture of half the size, which has another phase at every second pixel; before the player's gamma and not after it. The game's other two sharpenings are gone | A thing must not change as it moves by a pixel. Gamma is the screen's, not the picture's | step 4, in no build yet |
| 6 | Sharpening where dark lies beside bright | The game takes the root of a negative number there; here 0 | A number that is none has no place in a picture | step 4, in no build yet |
| 6 | Shade by what is near (the game's SSAO) | None yet: 1 everywhere, so corners and the undersides of things are lighter than in the game. On 0.11e's maps the 2.5 of their programs, which meets the 0.4 that their SSAO has in the open, is left out with it | The bake replaces it (frame.md 10, step 8) | step 5, in no build yet |
| 6 | The order of probes and ambient lights with the same `radius` | The larger box or ball below, then the order of the map's file. The game adds 0 to 0.1 m to the radius by the object's address in memory (0x1C36F0, 0x1C4339), so there it changes from game to game: 15 pairs on Vector, 21 on Radar Station in the evening | The same picture for all players | step 5, in no build yet |
| 6 | Sums of light from all sides | In 32-bit floats. The game keeps the tint of the ambient lights, and the packs the sum of a tier's shares, in 8 bits, and the light in small floats | Fewer steps | step 5, in no build yet |
| 6 | The edge of a ball probe | Round. The game draws 180 flat faces, which cut off a share under 0.02 in the last 2 to 3 % of the radius | A ball is round | step 5, in no build yet |
| 6 | The mip of a probe's `_diffuse` cube | Always the largest, 16 texels a side. The game takes it by how the normals of the next pixels differ, so coarser on edges and bumps | Light must not change with the distance of the eye (rule 3) | step 5, in no build yet |
| 6 | Mirrored light of 0.11e's probes | Their program dims it where the screen shows something at the end of the ray. Here nothing does | Rule 3 | step 5, in no build yet |
| 6 | The rim of a ball probe whose side is under 0.02 of its radius (one of Rudnya, one of the shooting range) | A round shell, the last 2 % of the radius, as lit as in the game, where the 180 flat faces cut into it. Inside it both give nothing | The same ball as above. The content is to be mended, not the renderer | step 5, in no build yet |
| 6 | An ambient light's box without a side (`side_width` 0) | Ends at once. The game divides by 0 | A number that is none has no place in a picture | step 5, in no build yet |
