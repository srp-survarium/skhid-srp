---
name: ship-of-theseus
description: Replace a part of the Survarium 0.26g client engine with Rust, in the order of srp-026g/docs/PLAN-RUST-ENGINE.md - pick the next part, draw its boundary, read it in the 0.26g exe with the v0.100b source, 0.21d symbols and Bullet source as guides, write the engine crate, install it in the live executable, remove the native code and our old hooks, and record it. Use when asked to continue the Rust rewrite, port a subsystem or native function (physics, collision, movement, weapons, animation, networking, UI, sound, renderer), work on the standalone wgpu client, or say how far the rewrite is. Proof is the verify-port skill.
---

# Ship of Theseus

One part of the engine at a time becomes Rust, and the game stays playable after each.
Read `srp-026g/docs/PLAN-RUST-ENGINE.md` first: it holds the rules, the stages and what
exists. For networking also `PLAN-RUST-CLIENT.md`, for hooks `docs/notes/rust_patches.md`.

## 1. Pick the part

Take the first unfinished part in the plan whose dependencies are done, unless the owner
names one. Before starting:

- Search every branch for earlier work, not only main:
  `git log --all --oneline -- <path>` and `git for-each-ref | grep -i <topic>`.
  Networking, the interface and the shader sources were all written outside main.
- Say in one line which part it is, what will be native after it, and what will not.

A part is small enough when one person can review it and one replay difference points at it.
If it is not, split it by function or by class, never by "first half".

## 2. Draw the boundary

Write this down before any code, in the part's note under `srp-026g/docs/notes/`:

| | |
|---|---|
| Functions | every native function that goes, with address, and who calls it |
| Reads and writes | each field, and which native code outside the part also uses it |
| Our hooks inside | every row of `sites_026g.tsv` in those functions, with its patch |
| Effects | sounds, events, allocations, calls out, and their order |
| Cut line | where the game will enter Rust: a vtable, a call, a function's start |

- The behaviour to keep is the executable **as we ship it**. Our patches inside a function
  become ordinary code of the port, and their hooks go.
- Prefer a cut line the engine already has: an abstract class, a command queue, a tick list.
- Another native reader of a field means the state stays in the game's memory for now.
  Move the logic only.
- If the part cannot be separated, stop and record what it hangs on. Do not widen it quietly.
- Every 50 ms in the part is found and named: is it the tick, or a duration that only happens to
  be 50? The tick is handed in (the plan's rule 7), durations are milliseconds.

## 3. Read it

In this order. The first is the authority, the others save time.

1. **0.26g executable**: `tools/port read code <address or name>` (a function with the names and conventions of what it calls,
   its constants and our hooks), `read callers <address>`, `read list <class>`.
2. **v0.100b source** (github.com/srp-survarium/vostok, branch `v0.10b`): find the function, read it
   with its class. It is from May 2013 and its rebuilt executable still differs from the original.
   Compare every constant, branch and field with 0.26g and note each difference.
3. **0.21d symbols**: names, types, layouts.
4. **Bullet 2.79** (`sources/bullet` in the v0.100b tree): the algorithm. The order of float operations
   comes from the executable.
5. **The other builds** in `tools/re-kit/`, and the notes in `private/ship-of-theseus/sources.md` of the
   main checkout where it exists. What they say is compared with 0.26g, every constant and branch. The
   private notes are not named or quoted in anything committed: this repository is public.

Add each name and calling convention to the re-kit as soon as it is known.

## 4. Write it

- An engine crate under `srp-026g/crates/`: no addresses, no Windows, no Bevy, no clock,
  thread, file or socket of its own. `#![forbid(unsafe_code)]`. It must build for i686 and
  x86-64, and simulation crates for `wasm32-unknown-unknown` too.
- State as types, transitions as one total function (`AGENTS.md`, "Types and states").
- Simulation floats: `f32` operators, for close-exact parts in the executable's order, with a comment
  where that differs from the source. No `mul_add`, no fast-math, no `sin` or `cos` from the platform.
- An adapter in the patches crate reads the native state, calls the engine crate and writes back.
  It holds no rules of the game.
- **Every decision is explicit.** A choice goes into the plan's "Decisions", a result that differs
  from the original into its "Differences", in the same commit as the code that makes it.
- Close-exact parts: no improvements on the way. List faults of the original and port them.
  Close parts may use a better method inside their bounds. Free parts are designed anew.

### A part of the match, step by step

The model is part 2a: `crates/game-core/src/stamina.rs`, `rust/patches/src/vostok/stamina.rs`, `rust/patches/src/stamina.{rs,toml}`,
`check_player_numbers_026g.py`. `tools/port` runs every step.

1. **List** the part's functions and their callers. An **entry** is one that code outside the part calls. The others go with the
   entries and need no hook. Loaders of configs (`*_cook`) belong to the resources, not here.
2. **The rule** in `crates/game-core/src/<thing>.rs`: no address, no pointer. The state a world keeps is one type; what a config
   gives is another; what a call decides is a method. Something the rule needs from elsewhere is an argument or a trait (`Modifiers`).
3. **The memory** in `rust/patches/src/vostok/<thing>.rs`: one type that reads the game's fields into the rule's type at the start
   of a call and writes them back at its end. Each field is a row of `fields_026g.tsv` (owner, name, offset, type, where seen).
4. **The hooks**: a row of `sites_026g.tsv` for each entry (`lohook`, span the first whole instructions of 5 bytes or more, one
   exit at the function's plain `ret`, `holds` its registers and `x=ESP:<arguments>`), and in `<thing>.toml` `replaces = true`.
   Arguments above the return address are fields of a made-up struct from +4h. An answer goes back with `ctx.set_reg(Reg::Eax, …)`
   or `ctx.set_xmm_f32(0, …)`. All other registers are given back as they came, so look whether a caller uses one the original
   left behind.
5. **Our old hooks inside** become plain calls in the port. Delete their rows, handlers and `[[hook]]`s, and move their older
   checks to calls of the whole function. A native function that is still called gets a row in `engine_026g.tsv`, which needs
   the re-kit's `abi.tsv` and `abi_inputs.tsv` rows with the same words.
6. `tools/port gone`, `tools/port exe`, then the check: a file of random rows of calls over `calls_026g.py`, with its row in
   `tools/checks.tsv`. It must notice every changed sum, product and branch of the original, or say in `untold` why it cannot.
7. The plan's row and "how", a row in `client-patches/README.md`, a line in `patch_026g.py`'s list, the notes that named old hooks.

What costs time otherwise: the arena's code is `no_std`, without `transmute`, literals of 0x10000 and more, `extern` blocks and
64-bit division; a site's name ends at the generated module `raw::site::<name with _>`; a boolean argument is a byte, the rest of
its word is anything; `a > b` written the other way round treats what is no number differently, so keep the original's side.

### Several parts at once

Independent parts can be ported side by side, each in its own worktree and branch from the stack's tip, with its own
`PORT_TARGET`. The one who puts them together merges each branch into the stack in turn and does what they share there: patch
numbers, `gone_026g.tsv`, the plan, the README's row and the docstring. The others leave those alone and hand over the text.
The rows of the TSVs are merged by union (`.gitattributes`).

## 5. Prove it

Use the `verify-port` skill. The part's class (close-exact, close, free) and its bounds are fixed before
the code is written, not after seeing the results.

## 6. Put it in

1. **Shadow**: Rust runs beside the native code on the same input and only compares. Local
   builds only.
2. **Swap**: Rust's result is used, native code no longer called.
3. **Trap**: `replaces = true` on the hooks, then `gone_026g.py <original> --write` (in
   `client-patches`): it lists every native function nothing gets to any more, and each build fills
   those with `int3`. `check_gone_026g.py` proves the list; run the part's checks and the replays on
   that exe. A path that still reaches old code stops loudly instead of running quietly.
4. **Remove**: delete our hooks, NASM, C and engine rows that only served the old code.

A release may hold several parts, so each must build and run without the others: when one makes
trouble, the release is built again without it. Merging, releasing and starting a game window each
need the owner's word at that moment.

## 7. Record it

- The part's row in the plan: what is Rust now, at which proof level, what is next.
- The work log (`RUST-CLIENT-WORK.md`): commands, results, what was tried and dropped.
- Keep these words apart: written, proven (level), played, released.
- **One PR per part, stacked on the one before.** Commit and push to the part's own branch as the work
  goes. The last PR of the stack deletes the C++ completely.
- **Is it on main?** Say so every time. Work only on a local branch is not done, and can be lost.

## Asked "how far are we"

Answer from the plan and from git, not from memory: parts finished on main, parts on branches,
the next part, and what blocks it. Give no percentage without saying of what. Give no date
that is not calculated from the pace of finished parts.
