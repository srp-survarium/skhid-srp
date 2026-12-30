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
| 4 | Interface without Scaleform | in work on `feat/scaleform-rust`: no script runs, one movie of eight has its screen |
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
| Native interface | `feat/scaleform-rust` (not on main): the game runs without Scaleform and without scripts. The player markers and the login are typed screens; five movies run their scripts converted line by line to Rust, the HUD with its screen in work beside them (`docs/notes/native-ui.md`) |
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

In the order of `docs/notes/native-ui.md` on `feat/scaleform-rust`: player markers and login
(screens, 2026-12-29), then replay player, main menu, HUD, lobby last. It depends on
nothing above and removes the largest single piece of native code.

The scripts no longer run, but five movies are their scripts converted line by line to Rust: that
code is a bridge like the script player before it, not the port. A movie is done when it has a
screen and its converted panels are deleted.

**Done when** Scaleform is gone, and with it the converted panels and the object model under them.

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
| 2026-12-29 | The interface keeps its familiar look; how it works is made new | owner |
| 2026-12-29 | A movie's screen takes only the calls the executable and our patches make. A function of the old movie that nothing calls is not ported | mine |
| 2026-12-29 | A screen is proven against its converted panels frame by frame before they are deleted. Against Scaleform it is proven in the game, separately | mine |
| 2026-12-29 | `debug_animations`, the tables of `-net_stats`, gets no screen and its panels are deleted. The one function that shows them needs 5.7 MiB of stack on a thread that has 2 MiB, so the game dies before a table is drawn ([evidence](notes/native-ui/small-movies.md#debug_animations)) | mine |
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
| 4, player markers | An icon made again under an id it already has | The old marker is removed. The movie left it drawn where it was | A marker nothing owns can never be moved or hidden again | `feat/scaleform-rust` |
| 4, player markers | A nameplate's arrow after its type changes | It keeps the game's colour. The movie dropped the colour until the next one was sent, unless frozen | The colour belongs to the marker, not to the frame's parts. The game gives the type before any colour, so no match shows the difference | `feat/scaleform-rust` |
| 4, login | The terms' accept button | It says `accept`. The movie showed `#label_cancel` | The movie asked for a word the game does not have | `feat/scaleform-rust` |
| 4, login | A password the game fills in after the field's hint was drawn | Stars. The movie drew it in plain letters until the field had the focus | The mask went with the hint and came back only with the focus | `feat/scaleform-rust` |
| 4, login | Tab and the arrows after a click beside every control | They enter the form or the dialog at its first control. The movie did nothing, or did it, by what was clicked and when | One rule, and no way to be stuck without the mouse | `feat/scaleform-rust` |
| 4, login | A held Escape, a held Enter in a field | One dialog, one sign-in. The movie opened and closed the exit question, and signed in, with every repeat of the key | A repeat of the key is not another wish | `feat/scaleform-rust` |
| 4, login | Shift, Ctrl and an arrow in a field | Extends the selection by a word. The movie dropped the selection's start first | The movie moved the caret itself before the selection was extended | `feat/scaleform-rust` |
| 4, login | The right and middle buttons on a button, the check box or the scroll bar | Nothing. The movie played the click's sound for a button, and dragged the thumb | Only the left button clicks | `feat/scaleform-rust` |
| 4, login | A dialog that was closed and still fades, 0.1 s | Takes no press. In the movie a click on Yes in that time left the game after the question was closed | A closed question has no answer | `feat/scaleform-rust` |
| 4, login | The picture of the frame in which a dialog opens | The field or button behind it gives up the focus's look at once, and the terms' scroll thumb is there. In the movie both came a frame later, and the focus look stayed if the focus had moved within the same frame | The controls draw what is, not what was asked for in the last frame | `feat/scaleform-rust` |
| 4, login | Before the movie's first frame, and its first 10 ms | The button has the keys and the panel its place at once. In the movie the check box had them first, and the panel stood elsewhere, faded out | Nothing of it is seen | `feat/scaleform-rust` |
| 4, login | The scroll bar's two arrows | They do nothing. They are 4 by 1 pixels and empty in the art | Nobody can find them | `feat/scaleform-rust` |
| 4, login | `cancel_changes` when the terms are declined | Not sent | The game's login has no such call and dropped it | `feat/scaleform-rust` |
| 4, replay player | Hover and click sounds of the eight buttons under the seek bar | Played once. The movie played each twice at the same moment | Two classes of the button each played it. The other buttons of the panel play one | `feat/scaleform-rust` |
| 4, replay player | A press on the seek bar's track | One seek. The movie asked for the same one twice | Each loads the world again, the second a frame later | `feat/scaleform-rust` |
| 4, replay player | A key that seeks while the thumb is held | It ends the drag. In the movie the pointer and the game then both moved the thumb, and letting go sought to wherever it was | The end depended on which moved it last | `feat/scaleform-rust` |
| 4, replay player | The speed above 0.1 | 0.2, and back down 0.1. The movie went to 0.11, and from there down to 0.01 | 0.11 was left over by a step that changes at 0.1 | `feat/scaleform-rust` |
| 4, replay player | The text of 35 of the hundred speeds from 0.1 to 10 | `0.3`. The movie wrote 0.30000000000000004, cut by its box. The game gets the same number as before | The movie's own rounding was never called | `feat/scaleform-rust` |
| 4, replay player | The list's lit row after F5 or F6 | None, and a player clicked before stays followed when the key did nothing (in the free view). The movie left the row lit and forgot whom to follow | The game is on another player, and does not say whom | `feat/scaleform-rust` |
| 4, HUD | An effect over the scene (pain, blood, a grenade) that starts while the same one runs | It starts over. The movie drew a second one over it and at its end took only that away: the first stayed on the screen from match to match, and blood that came later was not put in its place | The game has one place for each effect and fills it without looking (0x2A9849), as two grenades within 4 s would have it. A picture nothing owns can never end | `feat/scaleform-rust` |
| 4, HUD match bar | A gauge whose goal comes after its points, or changes with the same points | As full as the goal says. The movie filled it by 15, the art's goal, and moved it only at the next points: a late join to Research showed two full gauges | The goal is part of what the gauge shows | `feat/scaleform-rust` |
| 4, HUD match bar | A second match in one HUD, of another mode or with fewer artefacts | As its first one. The converted panels put the respawn line 97 px left and took out a slot too many | The place of a part does not depend on another match. The game makes a HUD for each match, so none shows it | `feat/scaleform-rust` |
| 4, HUD match bar | Heads in a team's row | They move the bar and show as soon as they are told. The movie counted them one word later, up to 3 px when a hunt's sudden death begins with ten or more on one side and fewer on the other, for a second at most, and by reading showed one dead head for a team without tickets whose heads the game did not repeat | The heads are drawn with the call that tells them | `feat/scaleform-rust` |
| 4, HUD modes' rows | The box round the countdown's text under a row, a black of one level at most, from the second match with a row on | Where it is in the first. The movie hung it 194 units further right | `force_interface_hidden`, once a match, tells the empty countdown again, which makes its field 4 units wide. The row's layout kept that width and gave it back at the match's end | `feat/scaleform-rust` |
| 4, HUD modes | A mode's call in a match of another mode, a mode's number outside the nine | Refused. The movie switched to that mode, or to a dead frame of the bar | The game always tells the mode first, and only these | `feat/scaleform-rust` |
| 4, Rooms | The button whose press waits for its answer | Grey until then, 6 s at most. In the movie it lit again whenever the window was drawn anew, and a press did nothing | It says what a press would do | `feat/scaleform-rust-rooms-model` |
| 4, screens | A CLIK tween running while a newer one ends | It keeps its pace. In the movie it lost that frame's time and ended a frame or more later | The movie's round over its tweens stopped at one that was over. Seen in the chat's last line, already faded out by then | `feat/scaleform-rust` |
| 4, a player's menu | "Join room" when the server says after more than 5 s where the friend is | It comes to the menu if that is still open. The movie dropped the answer, as one for a menu long gone | The menu finds its own friend in any answer | `feat/scaleform-rust-lobby-menu` |
| 4, a player's menu | "Invite to clan" after leaving a clan in which one had the right | Not offered. The movie kept the right until another clan's was told, and the server refused | The right is a member's | `feat/scaleform-rust-lobby-menu` |
| 4, HUD | The light of a quick cell's icon when a cell before it goes or comes | It stays with its item, and a cell that comes back starts anew. The movie left the light, and the numbers it compares, at a place in the row: the next item took over a light that ran, and could light, or not light, at its next number | Ten frames of the movie of a light on one icon | `feat/scaleform-rust` |
| 4, friends list | What a text in the search field narrows | Whatever is listed, in the list's order: friends, requests or the ignored. In the movie one who typed with the ignored on saw friends, and every request came back at the next change of the list | The list is made of the switches and the text, not of the last thing done | `feat/scaleform-rust-lobby-friends` |
| 4, friends list | Players found by a search | They stay until the text, a switch or the cross ends the search, and the cross goes with them. In the movie the next friend to come or go took them off the list, and an answer after the cross put them there | The answer belongs to the search that waits for it | `feat/scaleform-rust-lobby-friends` |
| 4, friends list | Friends among the players found | Each has its friend's row, with its state and menu. The movie gave that to the first of them only | The movie's loop stopped at the first | `feat/scaleform-rust-lobby-friends` |
| 4, squad | The level's arrow and the gun, seen by a squad's soldier | The leader's are at the leader's place, and the soldier's own place has none. The movie had the leader's at the soldier's own place | The game counts them from the player and the places from the leader. It tells a soldier nothing of its own | `feat/scaleform-rust-lobby-friends` |
| 4, squad | The same of a new mate, until the game tells them | None. The movie showed the last mate's | They were kept by place | `feat/scaleform-rust-lobby-friends` |
| 4, notifications | The silver of a match's line, when an inventory comes while its results are open (a drop card bought or used) | It stays less what the kits cost. The movie then showed it without them | Every inventory tells costs, and only the one before a report tells a match's | `feat/scaleform-rust-lobby-notices` |
| 4, HUD | A mark of a hit that lands after a death and before the player has turned | It keeps its side when the player turns. In the movie it jumped by the whole turn: a death forgot which way the player faced | The mark is where the shot came from | `feat/scaleform-rust` |
| 4, HUD | A kind of ammunition without a name in its item's description | A tab without a text. The movie wrote `null` | The word stood for a missing value. All 47 kinds in revision 116 have a name | `feat/scaleform-rust` |
| 4, HUD | The warning of a lost connection, after a last word that came while it was going out | The next time it comes in as always. The movie began that time with the end of its going, 8 frames, and came in after it | A timer went on for a warning that was gone | `feat/scaleform-rust` |
| 4, HUD | The same warning, told again within 1.3 s of a match's start that took it away | It comes in over its 9 frames. The movie showed it at once | The movie only hid it, and it went on unseen | `feat/scaleform-rust` |
| 4, skills window | Points picked and not confirmed, when a piece of armour put on or taken off changes the points sets give, and nothing of the build | They are dropped, as every other answer of the server drops them. The movie kept them: a set's points could show below zero, and Confirm could name a skill twice | The server refuses a skill named twice | `feat/scaleform-rust-lobby-skills` |
| 4, skills window | Reset, in a tree whose only points are a set's | Grey. The movie lit it | The server resets a tree only for points of the account's own and refuses this one | `feat/scaleform-rust-lobby-skills` |
| 4, skills window | Confirm and Cancel, from a press of Confirm to the server's answer | Grey until something else is picked. The movie lit them again when another tree was opened | It sent the same build again | `feat/scaleform-rust-lobby-skills` |
| 4, skills window | The builds' buttons and the tree until the server's next list, 2 s at most | A build's icon and points follow a confirmed change at once, and a build just chosen keeps its own ranks when the answer to an earlier Confirm comes. The movie changed the buttons with the list, and drew the other build's ranks under the chosen button | One table of the builds, which both are drawn from | `feat/scaleform-rust-lobby-skills` |
| 4, HUD | The artefact's ring on the maps, for the player who has it | One, round the arrow. The movie drew a second one 4 units beside it | It ringed the player's own dot too, which has no picture, only a transparent box off its middle | `feat/scaleform-rust` |
| 4, HUD | The maps in a match of Catch the Artifact that follows another one, until its first report | Empty of artefacts. The movie drew the last match's | The movie kept the mode's state over the end of a match | `feat/scaleform-rust` |
| 4, clan window | Rank up, rank down, kick and invite | Grey when the server would refuse them for the member chosen or the name typed: one who is not below, who would become an equal, oneself, one of the clan already, a full clan. The movie lit them by the own right alone, and the server's box said that it was an error | The server's rule is known here | `feat/scaleform-rust-lobby-clan` |
| 4, clan window | "Reserve" while one of the two names was just typed on | Grey until both last answers are good. In the movie an answer on the other name lit it for a moment, by the answer to the name as it was before | The server refused what it sent then | `feat/scaleform-rust-lobby-clan` |
| 4, clan window | The count of members | Follows each who comes or goes. The movie wrote it when the clan's level was told, and it stood still until the window was opened again | It is the length of the list beside it | `feat/scaleform-rust-lobby-clan` |
| 4, clan window | The daily message while it is typed | It stays when another's message arrives. Emptied or unchanged, Enter sends nothing and the clan's own is shown. The movie threw the typed one away, showed an emptied one as empty to that player alone, and sent an unchanged one into the clan's chat again | The game never sends an empty message | `feat/scaleform-rust-lobby-clan` |
| 4, clan window | The leader's settings after a rank is made or removed, a right refused, the lead lost | The new rank is lit, or the one that was; a refused right is unticked; the page closes with the lead. The movie lit the lowest rank, or the one of the same number, kept the tick, and left the page open with grey boxes | Ranks are followed by their names, for their numbers move | `feat/scaleform-rust-lobby-clan` |
| 4, lobby chat | The lit tab after another is taken away, the squad's or the clan's | It stays the one it was. The movie counted places: the light went to the tab after it, or Enter to another window's input | A tab is known by which it is | `feat/scaleform-rust-lobby-chat` |
| 4, lobby chat | A window that goes while the player types in it: the squad's, the clan's, the room's | The lobby gets its keys back. In the movie they stayed with a chat that was gone until the next window was typed in and left | One place tells the game, by where the focus is | `feat/scaleform-rust-lobby-chat` |
| 4, lobby chat | A window's oldest lines | It keeps 180 lines. The movie kept 180 rows, by the window's width | A text of two rows took two older lines with it. Nothing the movie kept is lost | `feat/scaleform-rust-lobby-chat` |
| 4, lobby chat | A click on a name, when more than 2,048 others have spoken since | It works. The movie had let the name go | The line holds its name | `feat/scaleform-rust-lobby-chat` |
| 4, HUD | The tasks, on by the setting, before the game's first list of a session (it sends none before the match's state is 2, 0x2A2FFF) | Nothing. The movie drew four empty rows beside each other at the top right: a dark blot, a circle and a bar without a task | The art's list has room for four before anybody tells it how many there are | `feat/scaleform-rust` |
| 4, lobby boxes | Two factions' new ranks at once | Each has its box, one after the other. The movie gave both the number 100: the second took the first's place in the queue, and the first could not be closed | The boxes are counted | `feat/scaleform-rust-lobby-dialogs` |
| 4, lobby boxes | A box asked for again while it is there: Exit pressed over its own question, a second daily bonus | It is one box, as it was asked last. The movie put another one over it, and both had to be closed | It is the same question | `feat/scaleform-rust-lobby-dialogs` |
| 4, lobby boxes | The game's text over a box of the results (a card is bought) | That box comes back as the text closes. The movie kept it hidden until the results were closed | What was asked for over the results is one line of boxes | `feat/scaleform-rust-lobby-dialogs` |
| 4, lobby boxes | The OK of a text without an id | The game hears nothing. The movie told it the box's own number | The game looks for the maintenance's 666 alone (0x28CC70) | `feat/scaleform-rust-lobby-dialogs` |
| 4, lobby boxes | Enter on an invitation whose Accept is grey | Nothing. The movie accepted it, and the invitation was used up | Enter is the button | `feat/scaleform-rust-lobby-dialogs` |
| 4, lobby boxes | The player's own name typed again in the box that changes it, and the button there | It is not asked and cannot be bought, and the button follows the silver while the box is open. The movie asked for it, the server found it good, and the button sold the name the player had | It is no change | `feat/scaleform-rust-lobby-dialogs` |
| 4, lobby boxes | Another name for a kit, an item or a loadout, typed back to the one it has | The button is grey again. The movie sent it | It is no change | `feat/scaleform-rust-lobby-dialogs` |
| 4, workshop | An attachment that a weapon holds only with one of its parts, while that part is off | Kept out, with the part named. The movie offered it and the server refused | The server's rule. No game data has such an attachment yet, so nobody sees it | `feat/scaleform-rust-items-catalogue` |
| 4, missions window | The time of a mission that ran out before the lobby was told of it, until the server replaces it | `00:00`. The movie left the text its row had before | 0 minutes counted as no time to write | `feat/scaleform-rust-lobby-missions` |
| 4, missions window | A faction joined that has no mission to give | Its empty list. The movie stayed at the description, Join grey, until another tab was pressed | It waited for the first mission, not for the list | `feat/scaleform-rust-lobby-missions` |
| 4, top bar | The tabs when a room opens under the results | The Rooms tab is lit at once, and a window left open behind them closes. In the movie both waited for the results to close | There a change of the tabs closed the results. Here only the player does | `feat/scaleform-rust-lobby-top` |
| 4, top bar | A window's key while its tab is locked | Nothing. The movie opened the character and the shop, and kept only the inventory shut | A key does what a press on the tab does | `feat/scaleform-rust-lobby-top` |
| 4, search panel | "Match found" in no room, when it comes within 10 s after a press in the rooms | It shows once they are over, if the match does not load before. The movie did not show it at all | Whether the panel is shown is asked each time, not once | `feat/scaleform-rust-lobby-top` |
| 4, results | The own row of a clan's member | Lit and marked as any other player's own, and without a menu. The movie looked for the name without the clan's tag and did not find it | The game marks the row by its colour | `feat/scaleform-rust-lobby-results` |
| 4, results | What a match cost, in a report opened from History, or once an inventory comes while the results are open (a drop card used) | It stays. The movie then showed 0, and the silver without it | The costs are a part of the report. Every inventory tells costs, and only the one before a report tells a match's | `feat/scaleform-rust-lobby-results` |
| 4, results | A drop card used, when the results are closed before the answer, or the answer never comes because the server was started again | The report has its item, or a grey slot, when it is opened again; after a new sign-in the slot is open. The movie lost the item from the report, and after a refusal or no answer no report took a card until the game was started again | The slot belongs to the report, not to the window | `feat/scaleform-rust-lobby-results` |
| 4, results | The number of cards beside a slot that has given its item | It follows the inventory. The movie left it as it was until the next report | The account's cards do not depend on the slot | `feat/scaleform-rust-lobby-results` |
| 4, results | The two bars of a Team Deathmatch at 0:0, for a player of the second team | Each side's players of that side's places. The movie filled each bar by the other team's players | The game counts the players by the match's teams (0x29AB20), and all else by the player's side | `feat/scaleform-rust-lobby-results` |
| 4, Players window | Where a row stands | At the place it says. The movie gave rows to its asks in their order: one answer that never came, as when the server was started again, moved all that came later | Each row names its place | `feat/scaleform-rust-lobby-players` |
| 4, Players window | "My place" after the list jumps by more than 20 rows, by its bar | All the rows in sight are asked for. The movie asked for 20 and left five of those in sight empty until the list moved again. It also asked again for rows on their way | It asks for what is in sight and not there | `feat/scaleform-rust-lobby-players` |
| 4, Players window | The own place or the number of players, new since they were told last | "My place" goes to the new place as the server tells it, right after the window opens, and a player who has signed up gets a row. The movie stayed around the old place until the tab was pressed again, and left the row empty | The list is made of the place and the number | `feat/scaleform-rust-lobby-players` |
| 4, search for a player | Who gets the answer | The part that asked, for the last text it asked with. In the movie the last one to press Enter, "Send message" or a request's button got the next answer: two searches at once were mixed up, and one was lost | The server answers in order, so who asked is known | `feat/scaleform-rust-lobby-players` |
| 4, search for a player | What the box offers | The friends as they are now that the text matches, or whom the last search found. The movie offered them as they were when it opened, all of them whatever was in the founder's field, and nothing in a box opened again after a search until something was typed | The list is made of the friends, the switch and the text | `feat/scaleform-rust-lobby-players` |
| 4, a player's information | Two rows of the results pressed twice, one after the other, before the first answer | The second player's kits under the second's name. The movie showed the first's under it, and kept them so with the report | One ask is on its way at a time, whoever asks | `feat/scaleform-rust-lobby-players` |
| 4, the player's things | What is asked right after something about a thing just bought, before the purchase is answered (0.1 to 0.2 s) | It is shown at once and goes out after it. In the movie it overtook it: of two helmets put on in that time the server kept the first | Everything goes out in the order it was asked | `feat/scaleform-rust-items-account` |
| 4, the player's things | One of the offered modifications taken | The item has it at once everywhere: tile, card and kit. The movie changed the window alone until the server's answer | The window and the item are drawn from one state | `feat/scaleform-rust-items-account` |
| 4, the player's things | The name typed for a thing just bought | It stays when the server gives the thing its id. The movie showed the stock name until the answer to the rename, and an answer to another rename took the typed one away | A rename follows its thing, and is answered only once it was sent | `feat/scaleform-rust-items-account` |
| 4, the player's things | A stack just bought and moved in the kit before the purchase is answered | The kit is locked until the answer, as for any stack | The server alone reckons a stack in a slot. The movie sent a mark for it and opened the kit, with nothing shown | `feat/scaleform-rust-items-account` |
| 4, upgrade window | An upgrade whose result the lobby cannot draw: with offers of a change still open, or right after a lobby movie's start | The clock by the silver shows until the answer | Every guess is marked. The movie marked only those it had drawn | `feat/scaleform-rust-items-account` |
| 4, HUD | A name in the Tab list when its row changes | With the rest of the row, in letters of one width. The movie wrote it one of its frames later, and after the scores were hidden or shown drew it 3 parts in 10,000 off its width until the row changed again | The name is a control of its own, which waits for a frame, and which rounds its box before its text is fitted | `feat/scaleform-rust` |
