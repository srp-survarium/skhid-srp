# The Rust renderer: rules

The part "Renderer on wgpu" of `srp-026g/docs/PLAN-RUST-ENGINE.md`. These rules hold for everything in this
folder, together with the repository's `AGENTS.md`. A change that breaks one is not merged; a rule that turns out
wrong is changed here first, with the reason, and then the code.

Two things decide the design. Types carry the proofs, so that code past a boundary never checks anything twice. And a
frame is designed from its data and for the machine from the first line, not in a later pass. The code will be
rewritten many times: internal APIs need no stability. What has to survive a rewrite is the recorded frames, the
comparison with the old picture, the end-to-end tests and the benchmarks.

## The picture

1. **Nothing is guessed.** A value comes from the map's geometry, the materials, the lights, the poses, or from
   something computed exactly from them. What is not known is not drawn, or the engine is changed to provide it.
2. **No fallback.** A feature has all its data or it is not offered. No quiet second way, no "if missing, assume". The
   console says in red what is missing and which feature is off for it.
3. **Nothing depends on the camera** except what does so in the world (a reflection, a highlight). Light and shade
   on a point are the same when one turns, steps back, or something leaves the screen. No light is computed from what
   the screen happens to show.
4. **Stable before pretty.** No flicker, no crawling, no pop. A feature that is better in a still picture and worse in
   motion is worse.
5. **Every difference from the old picture is written down** before it ships: what, why, how large, in the plan's
   "Differences". One without a row is a bug. Data the authors set (light, colour, brightness of a room) stays theirs
   unless a row says otherwise.
   The original is what differences are measured against, not the measure of what is right: it has faults of its own
   (light that follows the camera, water without light, shade that forgets what is off the screen). Where it is wrong,
   the row says what is true and how that was found, and the true picture is drawn.
6. **Everything drawn can be switched** in a debug build, one feature at a time, and off is exactly the picture
   without it. So a fault is found by switching, and not by guessing.

## Crates

7. One crate a boundary. A dependency that crosses a boundary the wrong way is a design error, not a convenience.

   | Layer | What it is | Knows of |
   |---|---|---|
   | `scene` | What is drawn: models, materials, textures, lights, a map; parsed from the game's files | the types of `shaders`, so that a material is kept as the card reads it; no GPU, no window, no old engine |
   | `frame` | What a frame is: its passes, what each reads and writes, in which order, for which view | scene; still no GPU |
   | `gpu` | The only crate that calls wgpu: buffers, textures, pipelines, submission | frame |
   | `shaders` | WGSL and the types that both sides share | nothing |
   | hosts | the map viewer; the adapter in the old game; the tools | all of them |

   No crate but the hosts opens a file, a window, a socket, a clock or a thread. No engine and no Bevy. The names are
   a proposal until the design is written; the boundaries are not.

## Types

8. **Parse, don't validate.** Files, configs and the old engine's commands are parsed once, at the boundary, into
   types that can only hold correct values. Nothing past it takes the raw form or checks again. `is_valid(&x) -> bool`
   followed by a use of `x` is the pattern to replace. An unknown kind is an error with its name, never skipped.
9. **Illegal states are unrepresentable.** Two fields that cannot both be set are one enum. A field with a meaning in
   one state lives in that state's variant. No sentinels. A struct of `Option`s and flags of which only some
   combinations make sense is an enum that has not been written yet.
10. **State is an enum, a transition is a function,** total over its events, taking the old state by value. No `bool`
    says where something is in its life (`loaded`, `ready`, `visible_last_frame`).
11. **Newtypes over bare numbers.** Units and spaces are part of the type: metres, pixels, texels, linear light and
    encoded colour, world, view and clip space, the depth's convention, a frame's moment. Only the operations that make
    sense exist: an encoded colour cannot be added to a linear one, a view-space normal cannot be dotted with a
    world-space direction. Every index is typed by its table.
12. **Proofs through types.** An invariant that code relies on is held by a type whose constructor establishes it
    (normalised, sorted, in bounds, already in the GPU's layout), stated in its doc comment as a predicate.
13. **The CPU and the shader share one definition** of every struct, binding and constant. Written twice by hand, they
    will differ. Size, alignment and offsets are generated or asserted at compile time.
14. **A pit of success.** The simplest use is the correct one. A pass declares what it reads and writes, and the order,
    the transitions and the lifetimes follow from that; nobody has to remember them.

## Data

15. **Design from the data.** Before a type is written: what the data is, how much of it a real map has, how often each
    part is read and written, what is read together. The layout follows, then the code. Numbers from real maps, not
    from feeling. Kinds that differ only in parameters are rows of a table, not branches.
16. **Ids and dense columns.** A thing is a typed index. What is known of things lies in columns by that id, hot facts
    apart from cold ones. Work is plain functions over whole columns. No graph of `Arc<Mutex<_>>`, no `Box<dyn Trait>`
    a thing, no virtual call a thing in a frame.
17. **Cache first.** Contiguous memory, read forwards, in batches. Size and alignment of every hot type are asserted.
    What different threads write lies on different cache lines.

## Memory

18. **Allocate at loading, not in a frame.** After loading a frame calls no allocator and creates no GPU object: no
    buffer, texture, bind group or pipeline. Capacities come from stated bounds, and what happens at a bound is decided
    in the code. Scratch of one frame comes from an arena reset at its end.
19. **Pipelines are known before the match.** The set of pipelines a map can need is worked out from its materials
    and built while it loads. None is first compiled when something comes into view: that is a hitch.
20. **One owner.** Lifetimes are named for what they borrow from (`'frame`, `'map`, `'bytes`). `clone()` and `Arc` are
    not ways to quiet the borrow checker; each one in a frame needs a reason about the data. What lives as long as the
    process is leaked, and says so.
21. **Video memory has a budget by kind** (textures, geometry, targets, baked light), counted from the first day and
    shown by a tool. Until the old executable is gone the process is a 32-bit one: the renderer takes no more address
    space than the one it replaces.

## Speed

22. **Measure, and keep the measurement.** Nothing is called faster without a benchmark on a real map's data, which
    stays in the repository with its numbers. Tails (p99, the worst frame) before means: one slow frame is the one
    a player sees. Runs that need timings wait until the machine is quiet, and the owner decides when speed is due.
23. **Let the compiler vectorise first,** then `std::simd` or intrinsics, and `asm!` where neither can say it. Each use
    sits behind a safe function, is chosen by what the player's processor has, and has a plain version that a generated
    test holds it to. Players' builds never use `target-cpu=native`.

## Unsafe

24. `unsafe` only in the host that touches the old engine's memory, and there in a thin layer: small blocks, one
    operation each, a `// SAFETY:` comment that says what makes it sound for every input. All other crates are
    `#![forbid(unsafe_code)]`. No raw pointer or address leaves a safe API.

## WebGPU

25. Stay within WebGPU: a browser build comes last, but must stay possible. A native-only feature of wgpu needs a row in
    the plan's "Decisions" with what it buys and what the browser would do. Limits are checked when a map is
    prepared, not when a player loads it.

## Tests

26. **End-to-end tests count.** A recorded frame or a map with a camera goes in, and the picture and the numbers behind it
    are checked whole. Compare stages (depth, normal, material, light, final), so that a difference has an address.
27. **Unit tests are few** and check edges: a parser's bounds, an empty and a full table, a transition easy to get wrong.
    Tests written to get something working are deleted when it works.
28. **Generate tests instead of listing them.** A fast version is held to the slow plain one on random input, shrunk to
    the smallest failing case. A light formula in WGSL is held to the original program on the same input.
29. A comparison with the old picture needs its noise measured first (the same frame twice). A limit is set before the
    result is seen, never after.

## Errors

30. Errors are enums that say what went wrong and with which file or object. `anyhow` only in the hosts' `main`. No `unwrap`
    outside tests; an `expect` names the invariant that makes it safe.

## Working on a change

31. Follow the whole path first: who provides the data, who reads it, on which thread, in which space and unit, what
    the player sees. Judge a change by the whole picture and not by its own diff.
32. Every decision goes into the plan's "Decisions" in the commit that makes it, with whose it is.
33. No new warnings. Comments say what the code cannot: why, what bound, what was measured, and the address or file a
    formula comes from. They do not tell the story of the change.
34. Compile seldom. Read and design first, check one crate (`cargo check -p`), at most four jobs, and never while the
    owner plays or measures.
