---
name: verify-port
description: Prove that a Rust port of Survarium 0.26g engine code behaves as the original, so the feel of the game is kept and no bugs come in - choose the proof level, compare functions bit for bit on the CPU or under Unicorn, compare whole matches world by world from replays, compare camera, gun, sound and picture traces, check input latency, and test that the proof itself can fail. Use when a native function or subsystem was ported to Rust, when asked whether a port is correct or exact, when two builds disagree on a replay or world hash, or when a ported part "feels different".
---

# Verify a port

Two questions, two kinds of proof:

- **Does the match compute the same?** Every client of a release must agree to the last bit. How
  near the port must be to the original depends on its class in the plan: close-exact, close or free.
- **Does it look, sound and feel the same?** Measured against the original, then played by the
  owner. No measurement replaces that last step.

## Which levels a part needs

| Part | Levels |
|---|---|
| Close-exact, changes the world (movement, recoil, bullets, damage) | 1, 2, 3, 4, 7 |
| Close, changes the world (thrown things, traps, anomalies) | "Close parts", 3 between our own builds, 7 |
| Decides when input or packets are applied (timeline, networking, input) | 1, 3, 4, 6, 7 |
| Only shown or heard (camera, view model, sound, particles, UI, renderer) | 1 where it calculates, 5, 6, 7 |

Choose the class and levels before writing the port. A looser class later needs one line saying
why. For walking, recoil or damage it needs the owner's word.

### Close parts

1. Record the original: many throws, hits or triggers, in real maps and states.
2. Set the bounds from it before writing the port: where the thing ends, when, how fast, what it
   hits. Include cases a player would notice, such as a known throw over a known wall.
3. Start each comparison from the original's own state, so differences do not add up.
4. Report the spread and the worst case, not only the average. Name each case that ends
   differently (another room, a hit instead of a miss).
5. The port itself must still be deterministic: one build gives the same bits on every processor
   (no library sine or cosine, no fused multiply-add, no approximations), and rolling back and
   replaying gives the same world. A match never mixes builds, so 32-bit and 64-bit may differ.

### 1. One function, the same bits

Run the original's own bytes and the port on the same input. Compare results, every byte
written, and the calls out in order.

- A function that calls nothing of Windows runs natively (`client-patches/native_run_026g.py`):
  tens of thousands of calls a second, the real CPU's float behaviour, and its speed. Unicorn is
  for code that needs stubs or watching, and for coverage. It flushes tiny numbers in the x87 and
  not in SSE, the opposite of a CPU.
- Inputs: recorded from a running game first, then edge values, then random ones.
- Every basic block of the original must have been entered. List any that were not, with why.
- A function of one `f32` has 4.3 billion inputs: test all of them, natively.
- Set the game's float state: x87 control word `0x007F`, MXCSR `0x9FC0`.
- Run the original twice with other bytes in the memory it does not own (stack, scratch objects).
  An answer that changes was made of leftovers: it is a Difference, not a bug of the port.
- Unicorn does not watch code it has already translated: add its hooks to a fresh machine.
- Unicorn's x87 sine, cosine and arctangent match a real CPU once stored as `f32`, not at 80 bits.

Models: `client-patches/check_closest_points_026g.py` and `check_convex_cast_026g.py` (native),
`check_compound_sweep_stack_026g.py` (Unicorn), `client-patches/port/equiv_026g.py`, and
`crates/physics/src/pair_detector.rs` for how to write an exact port.

### 2. One system, on the game's own memory

Whole ticks from states a real game was in (`docs/notes/exactness_rig.md`): trace the running
game, save the memory it touched, replay the step in the emulator and in the port. This
catches what single functions hide: order, ties, and state nobody knew was read.

### 3. Whole matches

The same replay through the original and the port, every tick's world compared as bytes.

- The first difference is the only one that matters. Name its tick, object and field, then go
  back to level 1 with exactly that input.
- Use the reference replays of the plan. Say which weapons, modes and objects they contain:
  what never happens in them is not proven.
- Save and load in the middle too: a late join and a resync must continue the same.
  `check_world_roundtrip_026g.py` covers our patches' part of that.

`world-diff`, the tool for this level, is stage 0 of the plan. Until it exists, say
"level 3 not done", not "exact".

### 4. Beside the original in a live game

Shadow mode: the native result is used, Rust's is compared and differences are logged with their
input. Local matches, including two clients with poor connections, so rollback is exercised.

### 5. What is seen and heard

- **Motion**: record camera, gun, hands and bones for every frame of a scripted run in both.
  Compare the curves and the worst frame, not averages. The bound is how much the original
  differs from itself between two runs.
- **Picture**: same camera, same time, still and moving. A still picture proves nothing about
  flicker. Include the places where the owner has reported faults.
- **Sound**: the list of sounds started, with time, place, volume and pitch.
- **Shaders**: the original's arithmetic and ours on the same inputs.

### 6. Delay

Time from key or mouse to the simulation, and to the screen, must not grow by any amount that
can be measured. Also compare frame time, with its worst 1 %, and free address space.

### 7. The owner plays it

Give him one part at a time, the release to compare with, and what to try. "Feels different"
is a finding even when every level above passed: look for what they did not cover.

## Can the proof fail?

A check that cannot fail proves nothing. Before trusting one:

1. Break the port on purpose: one constant, one swapped sum, one skipped call.
2. The check must fail, at the right place.
3. Put it back. Report which breaks were tried.

Do this once for each check and each kind of fault it is meant to catch.

## Never

- Accept a difference without its row in the plan's "Differences" (what, how much, why), or any
  difference between two clients of the same release. Look for the same bits first: a port that
  is "nearly the same" usually has one wrong order or constant left.
- Change the check or its bound to make a port pass.
- Use another build, the v0.100b source or the port's own tests as the expected answer. Only the 0.26g
  executable, as we ship it, gives the expected answer.
- Say "exact" for a sample. Say "same in 22,727 of 22,727 recorded calls".

## How much, and when

This is the proof of the ported part, run when the part is ready. It does not bring back the
general check suites during development: those still run at the release. One reviewer who has
not seen the port reads it against the original before it is merged.

## Report

```
Part:       <what>, class close-exact/close/free, commit <hash>, on main: yes/no
Original:   <exe revision and hash>
Levels:     1 <n of n inputs, blocks covered>  2 ..  3 <replays, ticks>  ...
Not proven: <what the inputs did not contain, levels not done>
Broken on purpose: <what was changed, caught by>
Faults of the original kept: <list>
```
