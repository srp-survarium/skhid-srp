# Rust client transition work log

Canonical plan: [PLAN-RUST-CLIENT.md](PLAN-RUST-CLIENT.md). Newest session first.
Statuses distinguish implementation, host/native testing, real play and release.

## The match in #5148

2026-12-30. Parts 2a to 2q of PLAN-RUST-ENGINE.md (the match's rules in Rust: patches 479 to 492, 495, 496, 498 and 501 to
526) put on main through 7ed71af547, with the physics (#5104) and the animation (#5143) under them: the branch they were
written on (`feat/theseus-25-world`, 173 commits on part 1h of the physics) merged, the fourteen files that were left
uncommitted after part 2q as a commit of their own, and what main had got since brought into them. A draft.

- Written: the crate `game-core` and the patches of the parts, as they were on their branch. Nothing was redesigned.
- Compiled and linked: yes. The arena is 0x54ab8c bytes (its limit 0x560000); 749,158 bytes of the game's code are traps
  (8.5 %), 193,432 of them of the match's 553,632 (702 of its 2,896 functions).
- Proven: see the table. Each part's check ran once, the original exe against the built one on this machine's CPU.
- Played: a recorded match replayed headless, see "In a game"; no live match to its end yet, and never by the owner.
- Released: no.

### What the merge decided

- Main's: the physics and the animation as they were integrated; `engine-math`; `check_world_things_026g.py` (so the lives
  of 1g and 1h are checked by main's code again, without the turned branches the stage 2 version had: the posture's check
  takes `UPRIGHT` from it); the physics' rows of `check_engine_026g.py` and `check_sponge_026g.py`; where both had written
  a re-kit row for one function, main's words.
- Stage 2's: the match's patches, crates and checks.
- Tables (`sites`, `fields`, `engine`, `tools/checks.tsv`, the re-kit) row by row, by key. A union merge of them brings back
  rows one side deleted: four of `abi_inputs.tsv` came back so, and were taken out again.
- Patch numbers: main has `plain_parts`, `match_start` and `shader_model` as 497, 499 and 500. Stage 2's blast, traps and
  medicines are 524, 525 and 526.
- `gone_026g.py` looks at the match again (0x2507D0 to 0x254A70, 0x2C4000 to 0x347000) beside the physics and the animation,
  with the leg dumper's table among those our code hands on; `gone_026g.tsv` is written anew by it.
- What main had hung since on functions that are Rust here is called from that Rust, and has no hook:
  - patch 424 (a place's kit at its entry): the respawn rule's entry, after patch 142's part;
  - patch 425 (what a place had left): the world's step where a place leaves and where one comes, and the statistics at a
    new match, a save and a load, beside patch 165;
  - patch 494 (sounds after a stall): the world's run, before each step and after the last;
  - patch 229's head pain (the wrapped Monolith helmet): where a hit is passed on to other parts.
- One `next` row in `simulation_changes.tsv`, with the match's words after main's.

### Checks

2026-12-30, on the exe of 9b40b03968 (SHA-256 `59b1b82f…8fb1`; the commits after it change tests, documents and the
server's image only), the original exe against the built one on one CPU, each once:

| Part | Check | Rows | Differ | Told |
|---|---|---|---|---|
| 2a | `check_player_numbers_026g.py` | 20,000 | 0 | 104 of 104 |
| 2b | `check_gun_numbers_026g.py` | 20,000 | 0 | 109 of 109 |
| 2c | `check_gun_026g.py` | 20,000 | 0 | 192 of 192 |

"Told" is how many of the original's sums, products and branches, turned one at a time, a row tells from the original.

Not run on this exe, by the owner's word that day ("less testing, more coding"): `gun_life` (2d), `gun_states` (2e),
`posture` (2f), `body`, `player_hit`, `armour` (2g), `bullet_flight`, `bullet_manager`, `blast` (2h), `carried`,
`artefact_base`, `artefact_kinds`, `artefact_container` (2i), `match_statistics`, `respawn_rule`, `match_rules`, `batteries`
(2j), `player_tick` (2k), `grenades`, `traps` (2l), `zones`, `usables` (2m), `battery`, `battery_hit` (2n), `inventory`
(2o), `player_life`, `player_events` (2p), `world` (2q). Nor `gone-code`, `hook-entry`, `selftest`, the round trip or any
check of main's own patches.

Also: `cargo check` of the patches crate (i686) and of `game-core`, `recoil`, `weapon-pickup`, `srp-validate`,
`survarium`, `session` and `match-server`: no error, no warning. The patches crate's tests: 1,112 pass, 3 ignored.
`game-core`'s: 155 of 156 pass.

### Parts 2m, 2n and 2o, and patch 424's check

2027-01-02, branch `fix/theseus-match-zones`. Written, built and native-tested; not played, not released, not on main.

First on the exe of #5148's tip (3120219148; SHA-256 `59b1b82f…8fb1`, the bytes of 9b40b03968's), then, after the one
fault below was fixed, on the exe of 99603f6fd1 (SHA-256 `e6997e07…7994`): the original exe against the built one on one
CPU, each check once and in full.

| Part | Check | Rows | Differ | Told | On the tip's exe |
|---|---|---|---|---|---|
| 2m | `check_zones_026g.py` | 20,000 | 0 | 405 of 405 | the same |
| 2m | `check_usables_026g.py` | 20,000 | 0 | 37 of 37 | the same, of rows without a user who left |
| 2n | `check_battery_026g.py` | 20,000 | 0 | 107 of 107 | the same |
| 2n | `check_battery_hit_026g.py` (Unicorn) | 68 things said | 0 | | the same |
| 2o | `check_inventory_026g.py` | 20,000 | 0 | 280 of 280 | the same |
| patch 424 | `check_entry_kit_026g.py` (Unicorn) | 4 things said (7 cases, 500 drawn) | 0 | | the same |

"Told" as above; what a check cannot tell is named in its `untold` with the reason. The Unicorn checks say things one by
one: each of them holds.

Found, by reading the port against the original, not by a check:

- Patch 513, who uses a thing in a loaded world (`vostok/usables.rs`, `Usable::resolve`): it asked the world for the
  active player of each place a world names as a user, and stopped the game when there was none. The original
  (`usable_object::post_deserialize_resolve`, 0x2F8520 to 0x2F8533) takes the player of the place's kit from the world's
  places and never asks who is active. Nothing ends the use of somebody who leaves the match (neither the original's
  `base_player::remove` nor ours), so a world has them as a user of a crate, a container, a battery or a trap until their
  place plays again, and every game that loaded such a world would have stopped. Fixed in 99603f6fd1. The check's rows had
  every user's place playing, so no row told it; now a user's place plays three times in four, and the exe before the fix
  stops on such a row (signal 4 in the arena: its own report).

What the two Unicorn checks needed to run on an exe whose respawn rule and battery are Rust:

- `check_entry_kit_026g.py` ran the middle of `spawn_player` (0x316DDA to 0x316DE6), which is a trap here. Both exes run
  the whole function now (0x316DA0), with the rule's `kit_changed` and the players' `initialize` and `insert` as stand-ins
  that say who was told what. One thing differs and has its row in the plan's Differences: the original hands the rule
  the whole word it was given for the place, ours the place.
- `check_battery_hit_026g.py` made a reader of a world that was only a cursor, guns whose items had no dictionary entry,
  and stood in for five of the seven writers. Ours reads within a reader's begin and size, asks an item's entry when a
  kill is counted, and writes three floats where the original writes a float3: the check's things are whole now, as the
  game's are. Nothing of what it says was changed.
- Both take `--patched <built exe>`; without it they link the tree as before.

How many instructions a call takes (`count_calls_026g.py`, new: a check's own rows in Unicorn, each call counted from its
first instruction to its return, with what it calls). 40 rows of each check, seed 1, the exe of #5148's tip; least,
middle and most of a call in the original and in the built exe:

| Function | Calls | Original | Built | Middle, built to original |
|---|---|---|---|---|
| An anomaly's tick (0x31B5B0) | 316 | 82, 4,641, 655,159 | 112, 8,959, 1,048,855 | 1.93 |
| A zone's tick, no anomaly's (0x319A70) | 76 | 245, 11,023, 151,826 | 1,979, 14,802, 240,335 | 1.34 |
| A base's zone's tick (0x31AC60) | 22 | 230, 72,960, 251,628 | 2,314, 117,348, 387,322 | 1.61 |
| A zone's effect's time (0x31A520) | 24 | 546, 829, 2,637 | 756, 988, 4,740 | 1.19 |
| A battery's tick (0x301240) | 117 | 128, 142, 3,154 | 316, 343, 6,632 | 2.42 |
| Is a battery carried (0x3018C0) | 117 | 6, 6, 6 | 132, 138, 144 | 23 |
| May a battery go (0x301270) | 117 | 13, 13, 21 | 138, 148, 161 | 11 |
| A tick at an ammo crate (0x2F8120) | 34 | 4, 356, 356 | 80, 2,676, 2,701 | 7.5 |
| May a crate be used (0x2F8080) | 35 | 10, 10, 340 | 108, 108, 1,892 | 11 |
| What is at hand (0x2FE7F0) | 48 | 38, 159, 272 | 192, 381, 576 | 2.4 |
| A kit's weight (0x2FC6E0) | 18 | 4, 380, 491 | 89, 994, 1,338 | 2.6 |
| A place enters the match (0x316BC0, patch 424's check) | 310 | 4 | 102, 155, 267 | 39 |
| A place's spawn (0x316DA0, patch 424's check) | 102 | 63, 73, 73 | 283, 308, 308 | 4.2 |

All calls of the rows together: zones 12.9 million in the original and 20.0 million in the built exe (1.55 times),
batteries 0.53 and 0.90 million (1.68), what a player has 0.10 and 0.17 million (1.77), what is used 0.32 and 0.40
million (1.25). The way from a hooked function into our code and back is 70 to 130 instructions by itself (a function of
3 instructions is 69 here). Nothing was made faster yet: these are where that starts.

Read, not run, against the original exe's code:

- The anomalies players know (the Sponge and its clouds, the maps' own with their zones, states, containers and grown
  artefacts, the Keeper's pool), the bases' zones and the sensors of traps and respawns: every branch from living native
  code into 2m's functions goes to a start that is hooked, no row of `engine_026g.tsv` and no slot of a table
  that a patch copies (the Sponge's over the Rattle's, its inflictor's) leads into a trap, and what our older hooks did
  inside these functions is in the Rust: the cloud's charge after the share of a step, who is to blame for its hits,
  patch 192's two lists, patch 179's protection, the trap's bypass, the Keeper's registration. No mode makes a zone grow or
  move: nothing but an anomaly's states turns one on and off.
- 2n and 2o, every place where ours stops the game: the original dereferences the same null or reads past the same list
  there, but for those of a broken world, which have their rows in the plan's Differences now. None of them asks who is
  active: a place that left is found by the world's places, as in the original.

Not done: no game was started; no replay of a match went through this exe (level 3); `gone-code`, `hook-entry`, the
patches crate's tests, `game-core`'s (which this branch does not change) and Clippy did not run. `cargo check` of the
patches crate (i686) with the fix: no error, no warning.

### The hooks' own cost, and parts 2m to 2o again (the same branch, 2027-01-02)

Written, built and native-tested; not played, not released, not on main. The exe of 9c5928c5c8 (SHA-256 `e0d2ef4b…bbe1`);
"before" is the exe of 99603f6fd1 (`e6997e07…7994`). Speed is in instructions (`count_calls_026g.py`: a check's own rows
in Unicorn, 40 rows, seed 1, each call from its first instruction to its return with all it calls): they say nothing of
cache or branch misses, whose tests are written down for a quiet machine and not run.

**Our own calls of what is ours** (`hooks_026g.py`, `direct_calls`; `docs/notes/rust_patches.md`). A call by the game's
address of a function that Rust stands in place of went through the jump, the entry's save of the whole machine, the shim
and back. The build now makes, for each of 123 rows of `engine_026g.tsv` that can lead to such a function (50 by address,
72 virtual, the tick lists' node; 197 addresses), a function of the row's name that lays out the registers and the stack's
words and calls the handler. No patch changed. `python hooks_026g.py --direct` lists each row with what is written at its
address: one handler at every one; at two (0x3041B0, 0x317F10) patches also have handlers in tables of their own, which
a direct call still comes to, since a virtual row asks the object's table first. Two things the first exe of it showed:

- A check stands in for the neighbours of its part by writing jumps at the game's addresses, over our hooks: a direct call
  went past the stand-in into the neighbour's real code (the battery's and the zones' rows stopped). Each direct call now
  reads the five bytes at the address first, and calls the address as before where they are not the jump the build wrote.
  A Unicorn check that stands in by a hook of the emulator's changes no byte and is passed still: it re-points the jump
  through a page of its own (`check_battery_hit_026g.py`, `seen`); every lane's Unicorn checks of that kind need the same.
- A virtual row whose method is not ours laid out registers and stack before it looked (about 40 instructions for
  nothing): the look comes first now. The player's tick (2k's check, its rows' stand-in items are none of ours): all calls
  2,083,146 before, 2,053,312 now; an input 5,478, then 5,730 with the layout first, 5,537 now; the hands 389, 483, 421.
  What is left there is the look itself, 4 to 8 instructions a call that is not ours.

**A bare entry** (`sites_026g.tsv`: `bare` in the callee column). For a function's start that stands in place of the whole
function and that no code which still runs calls or jumps to directly: the entry keeps the registers and the flags and
nothing of the floating-point machine (18 instructions around the shim, not 56). The generator refuses the word anywhere
else. 270 of the 434 replaced functions may have one; 58 have (55 of 2m to 2o, and `respawn_rule.entered`, `gun.is_away`,
`gun.is_usable` to measure by). Why only those: a count over the original's whole code (read from the start of its code,
3,005,847 instructions; after each call every way on, to the next call or ret) finds a read of an xmm register before any
write of it after 679 register-reads behind its 142,913 direct calls (266 of them of xmm1 to xmm7, after 48 functions),
and after none of its 34,742 calls through a register, a table or an import's slot. `check_hook_entry_026g.py` holds a
bare entry to: registers, flags, stack and what the handler saw as the reference entry's, no xmm registers given, and the
floating-point machine as the same handler by itself leaves it (all 58 bare entries: 1,392 cases, none fails; every
ninth entry of all: 5,860 cases, none fails; over every entry the check stops in its own reference for a lohook with
`only`, as it did before this work).

| Function (its check) | Original | Before | Now |
|---|---|---|---|
| Is a battery carried, 0x3018C0 | 6 | 138 | 56 |
| May a battery go, 0x301270 | 13 | 148 | 78 |
| May a battery be taken, 0x300D40 | 12 | 85 | 48 |
| May it stay in the hands, 0x300D70 | 13 | 74 | 37 |
| A place enters the match, 0x316BC0 (patch 424's) | 4 | 155 | 118 |
| Is a gun away, 0x2E2F00 (2d's) | 5 | 77 | 40 |
| Is a gun usable, 0x2E3800 (2d's) | 15 | 84 | 47 |

(Middle call.) A function of six instructions cannot be six while the game comes to it by a hook: the bare entry and the
shim are about 30 by themselves. That ends only when who calls it is Rust too.

**2m to 2o.** What changed, and all calls of the 40 rows together, original, before and now:

- A sensor's step has no list on the heap and takes no count of a thing for the step (`Seen`, 64 things on the stack;
  more stop the game); whose a thing is is asked once; a zone reads its shapes once for all who are in it, in place.
- A battery: whether it is carried and whether it may go by the state's kind; what its carrier is about asked only of a
  state that may go on; saved by the original's writers (a place or three floats a call: a save 737 in the original, 2,658 before, 1,053 now).
- Zones (these three counted on the exe of 3a5cdcce5b, whose code of them is the same): 8,315,315, 12,088,659, 11,494,818 (1.45 to 1.38 times the original). An anomaly's tick in the middle 447, 2,341,
  1,395; a zone's 12,707, 15,809, 13,487; a base's 11,566, 17,433, 16,324. Where the rest is (`--within 0x31B5B0`, by
  function): the tests of two shapes against each other (part 1's: 3.2 million against Bullet's 2.3), the physics world's
  walk for what a shape's box meets (0.45 against 0.2), and lists on the heap in the test of a shape of parts
  (`parts::primitives`). Not this lane's.
- Batteries: 570,798, 977,980, 921,939 (1.71 to 1.62 times). A tick in the hands 172, 359, 267; what is still far off is
  where it comes into the world and leaves the hands (2,343 and 3,640; 3,658 and 7,000), which were not looked into.
- What is used: 267,934, 391,896, 380,202. What a player has: 103,543, 194,223, 190,741; there the functions that tell
  every item something (join, give, dies, reset, save, load) are 4 to 12 % dearer than before, because the rows' items
  are stand-ins that are none of ours and each call looks first; with the game's own items those calls are direct. The
  crate's question of a kit (2,280 against 500) is mostly the picked-up gun's view, 1.1 KB copied a call
  (`weapon_pickup::installs`: main's patch, as released).
- Not reached: at or below the original. The parts' own code is near it where it was profiled (a sensor's, a zone's); the
  totals are not.

**Found and fixed on the way.**

- A setting copied as a number: a battery's and a container's use goes on within `usable_objects_detection_distance`
  (0x3008E0, 0x31CD8C read the word 0xA710D8: 2.0 in the exe, 1.8 in a game's `startup.cfg`); the port had 2.0. Now the
  adapter hands in the game's word, and the battery check's rows set it: the exe with the constant differs in 692 of
  4,000 rows. No other word that the game may write is read by 2m to 2o's original code (its relocations into the
  writable data: two floats that nothing stores to and no console variable names, and the log's and the allocator's).
- How long a zone's effect is: the original adds the lengths of every other span apart (0x31A560); ours added them in a
  row. The check's spans were all of eighths, which hid it; with any lengths the exe before differs in 5 of 2,000 rows.
  Exact now, and the plan's Difference is gone.
- A battery's places have the fourth floats of the game's product (`frame::then_whole`, the tick lane's): the check's mask
  of zeros of either sign is gone (the exe before: 219 of 2,000 rows), and the plan's Difference with it.

**The checks' exclusions, looked through** (every `own`, `faint`, `patched`, stand-in and what is never kept, and each row
of the plan's Differences of 2m to 2o): no field that escapes comparison is written otherwise than the original writes
it, by reading both. Done of it: the two masks above; a carrier's posture may be one that does not put away; the crate's
text is asked. Open, in the checks: players are made in the order of their places, so rows cannot tell a port that sorts
who is in a zone by address from ours by place (to tell, the original's lists of who came and who left must be sorted
where they are told, 0x307CF0, 0x307D90, 0x307A90; sorting what it finds breaks its own set differences: tried, taken
back); `battery.stand` (0x3009B0) is reached by no row; items that come into a slot in a row are not kept; the battery
check never has the strike's states (the Unicorn check has them, on the built exe alone).

Checks on the final exe, the original against it, each once and in full:

| Part | Check | Rows | Differ | Told |
|---|---|---|---|---|
| 2m | `check_zones_026g.py` | 20,000 | 0 | 405 of 405 |
| 2m | `check_usables_026g.py` | 20,000 | 0 | 37 of 37 |
| 2n | `check_battery_026g.py` (no mask of the fourth floats; the use's reach set by each row) | 20,000 | 0 | 107 of 107 |
| 2n | `check_battery_hit_026g.py` (Unicorn) | 68 things said | 0 | |
| 2o | `check_inventory_026g.py` (the crate's text asked too) | 20,000 | 0 | 280 of 280 |
| patch 424 | `check_entry_kit_026g.py` (Unicorn) | 4 things said | 0 | |

The other lanes' six on the exe of 3a5cdcce5b (`07bf71d1…554a`; the last exe differs from it in how a battery is saved): `player_numbers`, `gun_numbers`, `gun`, `gun_life`, `posture`: 20,000 rows
each, none differs; `gun_states`: 3 of 20,000 differ, the same three rows as on the exe before any of this (a gun a world
had, +1ECh).

Not done: no game, no replay through this exe; the patches crate's tests and Clippy; `gone-code`.

### Parts 2k and 2l (2027-01-02, `fix/theseus-match-tick`)

A player's tick (2k) and grenades and traps (2l): the original exe against the exe of 6102e68e81 (SHA-256
`f14bb0724726afdbdcb661d2a65e5f65a3f2803f428dc4999e0b06c4d5ae2cd0`: the fixes below, the changes for speed, and
`fix/theseus-match-zones` with its direct calls and bare entries), each check in full, on one CPU. The exe of the fixes
alone (4647542415, `1e6b0f61…e40a`) and the one before the input's changes (291893ee10, `33cf7fa3…b804`) gave the
same three lines:

| Part | Check | Rows | Differ | Told |
|---|---|---|---|---|
| 2k | `check_player_tick_026g.py` | 20,000 | 0 | 197 of 197 |
| 2l | `check_grenades_026g.py` | 20,000 | 0 | 56 of 56 |
| 2l | `check_traps_026g.py` | 20,000 | 0 | 227 of 227 |

`game-core`'s tests: 156 of 156. Broken on purpose (ten changes in one build, 1,000 rows of each check): the tick's rows
differ in 671, the grenades' in 699, the traps' in 363. One of the ten no row tells: a landing at exactly the harmless speed
(`>` made `>=`), whose hit of nothing leaves nothing.

Found, and what was done:

- **The walk's test was wrong, not its rule.** (30, 9, 40) held to a length of 5 is (2.9999998, 9, 3.9999998) in the
  original too: its own code (0x2D91B2 to 0x2D923B with `normalize_safe` 0x14E800), run on this CPU in the game's float
  modes, gives the bits `40 3F FF FF`, 9, `40 7F FF FF`. The rule is written in the original's order now.
- **A grenade in a hand** had a plain zero in the fourth float of each row of its place where the original has a zero with a
  sign (12 to 56 of 1,000 rows a word): `multiply_affine` (0xEE700) sums the fourth column too. `frame::then_whole` is the
  product with those sums. The check had called the two zeros the same in three ways (`faint`, the saved bytes evened out,
  and first a mask of mine over a loaded one's throw); all three are gone.
- **The traps' check never stepped into a trap.** It stood in for the world's update of a box (0x750F0) and did nothing for
  a ghost, so nobody who walks ever moved; where a shape is put (0x2F8FE0) was only written down; the engine had no memory
  for its lists. `on_enter` (0x304BD0) had no call in 60 rows, and 16 of its turns were told by no row, which is why the
  first full run went on to its 32nd group of rows and stopped there on a row 16 bytes too large. Now each exe updates the
  boxes of who walks and of the shapes itself, and `on_enter` is reached in 12 of 200 rows.
- **The place a trap's room is asked for** differed by the sign of a zero in 123 of 1,000 rows, which the check had taken
  out (`fadd 0`). The original makes it as the place times one that is 5 mm towards the eye (0x30669F, 0x3066B2); the port
  added to the position. It does the product now, and the check compares the floats as they are.
- **Where a controller is put** the original writes the origin's fourth float 0 (0x7F75A); `Kept::put_at` left it (425 of
  1,000 rows). Fixed in `vostok/controller.rs`, which is the physics' file; the check's exclusion of that word is gone.

What the checks still leave out, and why that is right:

- A grenade's +13Ch, the last word of whom its touches are told to: the original copies a word of its stack there that
  nobody wrote (0x303CD3). It is called where it lies (the world keeps its address, 0x783D4), and who calls it reads the
  three words before that one (0x202300). A row of the plan's Differences.
- Eight words of a body's two protector functions (`check_body_026g.py`'s `LEFT_OVER`, part 2g's): stack addresses and a
  return address in the original. Their readers are part 2g's to prove.
- Of every check of `calls_026g.py`: a word the original never wrote, and two addresses inside the exes' own room. In 500
  rows of each of the three that hides no word.
- In the tick's check, how far the ray of a use reaches: patch 23's reaches further than the original's, and has its own
  check.

Settings: none of the console is read in these parts, and no number of the Rust stands for a word the game loads (see the
plan's section of 2k). A fuse's end is put on a grid of 50 ms from the world's first step: the 50 is a number in the
original's code too (0x30A153 to 0x30A167), the first step its world's word (+18FBCh), which the Rust reads.

What a tick costs, in instructions (`count_calls_026g.py`: a check's rows under Unicorn, every
instruction between a call and its return counted, what the check answers itself left out). The middle call of 40 rows:

| | stock exe | the fixes alone | the first speed changes and the direct calls (291893ee10) | with the input's and the step's (6102e68e81) |
|---|---|---|---|---|
| a step of the world, before its bodies go (0x2DA9A0) | 5,013 | 12,670 | 12,095 | 10,121 |
| a tick (0x2DAA60) | 2,415 | 6,549 | 5,876 | 5,876 |
| an input (0x2D86E0) | 2,173 | 5,479 | 5,730 | 3,858 |
| a stand after the step (0x2D93A0) | 1,273 | 1,779 | 1,548 | 1,548 |
| a landing (0x2D8220) | 4,245 | 5,094 | 5,094 | 5,094 |
| the hands (0x2D7650) | 124 | 389 | 483 | 483 |

An input and the hands took more with the merged branch than before it (251 and 94); which of its changes does that is
not found. The last column: an input looks up what is at hand only when one of its keys changed, the catch rule's state
is copied for its own match only, and a step's speed does not look up the health it drops.
Of a tick in the last exe (mean 5,872): the modifiers' sums 1,448 and `apply_modifier` 323, the body 1,145 and its parts'
kits 109, the tick's own code 659, the drugs' walk 207, the clips 203, the gun in hand 139, the weapon statistics 178,
the weight 126. No `memcpy` is left in it (346 before). Of an input (mean 4,840): what is at hand, sought again for each
key, 1,170; a `memset` of the input's own code 380; a `memcpy` in `catch_battery::of_player` 377; the artefact carry 660.

With a full list of inputs (128, patch 318; the check's rows have up to four), a step takes more by 997 in the stock exe,
by 1,396 with the fixes alone and by 839 with the search that goes on where the last one ended.

What players have today: the same rows through revision 118's exe (50 of 80 rows, those it gets through under Unicorn),
every instruction of a tick counted for the hook of the game's code that led to it (`count_calls_026g.py --sites` with revision
118's own table of sites). A tick is 8,791 instructions there, 1,799 in the stock exe and 6,322 in this branch's first exe (13363dcc65, before the
changes for speed):

| Where in the game's tick our code hangs | Instructions |
|---|---|
| `battery.carrier_tick` (0x2DAAD3): nine patches in a row (the battery's progress, the artefacts' skills twice, Forest Protection's glow, the Keeper, the weapon statistics, the technical skills, Toxic Smoke, the overdose) | 2,113 |
| `medical.regenerate` (0x32A53F), once for each part of the body | 1,975 |
| the game's own code | 1,912 |
| the modifiers' sums: `artefact.shared_modifier` 1,013, the hook at `apply_modifier` +8Dh 431, `artefact.own_modifier` 205 | 1,649 |
| `carry.tick` (0x2DAAC1) | 363 |
| the pools of the body (`artefact.begin_pools`, `end_pools`) | 262 |
| the stagger's hook (0x2DBD89) | 196 |
| `freeze.player_tick`, `pickup.tick_active`, the rest | 320 |

### Found

- `game-core`'s `walk::tests::a_step_is_as_long_as_its_clip_up_to_a_length` fails (`crates/game-core/src/walk.rs:61`):
  (30, 9, 40) held to a length of 5 gives (2.9999998, 9, 3.9999998), and the test wants (3, 9, 4). The rule is part 2k's,
  which had not run. Left as it is.
- The patches crate's tests did not compile on the stage 2 branch: `vostok/side.rs` since 2q made a load's kind no option,
  `battery_progress.rs` since the statistics' `Cell::of` became `Cell::new`. Both tests say what they said, and compile.
- Checks of main's patches that call what is Rust here, and were not converted: `check_srp_modifiers_026g.py`'s rows of
  the head pain call `apply_damage` (0x33FA80), which is a trap in this exe; `check_departed_026g.py` calls into the middle
  of functions through `check_weapon_stats_026g.py`'s `call(stop=, pushed=, frame=)`, which the stage 2 version of that
  check no longer has; `check_stale_sounds_026g.py` and `check_entry_kit_026g.py` were not run. The head pain's place in
  the Rust hit (`vostok/body/hit.rs`, `pass_on`) has its rule's unit test and no row of a check.
- 5,284 bytes of Bullet that main's list had are not in it: the sensor's contact test (`ghost_object_contact_test`
  0x357C20) lost its hook with stage 2's sensors, and lies outside the regions `gone_026g.py` looks at, so what it calls
  counts as reached. Its one caller (0x307FF2) is a trap.
- The numbers a check tells differ from the plan's sections of 2026-12-24 (2a: 104 where the section says 131): later
  parts moved functions from one check to another.

### In a game (2027-01-02, `fix/theseus-match-play`)

"Played" here means a headless game on this machine, never the owner's play.

- **Started: yes, and it stopped in the lobby.** The first game ever started with this exe (#5148's tip) signed in to a
  local server and stopped while the lobby's character was made: `a patch panicked at vostok/body.rs:47`. Every player made
  with armour in the inventory did (fix 1). With the fix a replay makes all its players.
- **A live match to its end: not yet.** The machine was too busy on that day for a game at low priority to keep the
  server's clock: revision 118's own exe was dropped by the server after 160 s ("timed out", frames of up to 9.7 s). Live
  matches, their uploaded worlds and two games in one match wait for a quiet machine.
- **Recorded matches, replayed: yes.** Recordings of revision 118 (local bot matches, 16 places) through this exe and
  through revision 118's, with `-dump_hashes` and every tick's world written (`SKHID_WORLD_DUMP`), compared tick by tick:
  the worlds as bytes and the hashes. Both exes play every one to its end without a panic, a crash or an abort.
  - A pair of runs is only alike when both load the same key frames: a plain replay takes a key frame only if a frame
    happens to fall on it, so a slow run misses them and a fast one does not. Every pair here has
    `SKHID_FORCED_ROLLBACK=0` (every key frame taken), or is a replay with its first key frame only (the match simulated
    from its inputs alone).
  - Before fix 2 this exe wrote no hash line and no world at all: the Rust step had left `-dump_hashes` out.
  - The statistics' who-is-in-the-match mask is filled by nobody in Batteries: revision 118 has there what its memory
    held, a run with another value than the next. Without a key frame's load two runs' hashes differ at every tick
    although the worlds do not; worlds are compared with that word set aside. (This exe writes 0 there now, a row of the
    plan's Differences.)
  - Batteries on level_01, 102 s: all 2,050 ticks' worlds the same bytes, all hashes the same. The first recorded match
    in which the Rust match and revision 118 agree from the first tick to the last.
  - Batteries on level_01, 32 s: 677 ticks, the worlds the same.
  - Batteries on level_01, 111 s: the same for 80.85 s, then a kill (fix 3); with that fixed the same for 84.5 s (2,027
    ticks, bytes and hashes), then a sprint jump (fix 4); with that fixed the same to the end: 2,243 ticks both hashed,
    none differs.
  - The replay's key frames are the worlds the revision 118 game uploaded in the live match. This exe's world of the same
    tick is theirs byte for byte, but for that word, at 11.5, 21.55, 32.65, 42.65, 52.9, 62.9 and 73.5 s; revision 118's
    own replay is theirs up to 94.6 s.
  - Revision 118's exe agrees with itself: two runs, 2,373 ticks, no hash differs.
- **The worlds this exe saves** pass the server's check: the recording's 64 uploads and 2,235 worlds this exe wrote in the
  replay, as kept worlds of that match: 2,299 checked, 2,299 passed, 0 refused.

Fixes on the branch, each found by running the game and by no check:

1. `0fb0aa63fe`: a piece of armour put on takes its wearer's kit. `Part::put_on` went from the part to its body's owner,
   which base_player's constructor binds (0x2D7064) after it has handed the inventory its holder (0x2D6E80). The armour's
   check makes its wearer with the owner bound already.
2. `67bf851895`: the world's step says its hashes with `-dump_hashes` again (tick_events 0x2D2432..0x2D254C), which the hash
   comparison of two games, patch 292's forced-rollback check and `SKHID_WORLD_DUMP` all hang on. The world's check calls
   the step without the key and compares memory, not the log.
3. `aba57f2700`: a kill starts the killer's stamina boost (generate_killed_event writes the killer's +73Ch, 0x2DA1B1, which
   is their stamina's m_last_boost_time_in_ms). The events' check had that word taken out of its comparison, and the plan's
   Differences said nobody reads it.
4. `0d372bc1ab`: a sprint jump's run-up is hurried by the game's setting `jump_prepare_interval_length` (0xA6FB48: 0.1 in
   the exe, 0.040 once the game has read its startup.cfg), which the rule had as the constant 0.1. No check reads
   startup.cfg, so both of a check's exes have 0.1. The same was looked for everywhere: of the 237 console settings the
   exe makes, 44 are read by code that is Rust now; this one alone differed between the exe and startup.cfg and was a
   constant.

Not done here: the parts' checks (their lanes run them); `player_events` without its exclusion; a live match; two games.

### The speed pass of 2p and 2q, and what their checks do not compare, 2027-01-02

Branch `fix/theseus-match-life`, with `fix/theseus-match-zones` merged as of 3a5cdcce5b (our own calls direct, bare
entries, a method that is not ours found by its table). Exe of 5b758c5988 (SHA-256 `9741c263…bde2`), built in a second
worktree checked out at the commit. The exe before that merge's last part (a64bb12d40, `21de2c31…88b3`) passed the same.

| Part | Check | Rows | Differ | Told |
|---|---|---|---|---|
| 2p | `check_player_life_026g.py` | 20,000 | 0 | 94 of 94 |
| 2p | `check_player_events_026g.py`, no word of a player left out, the hit mark's setting set by the rows | 20,000 | 0 | 53 of 53 |
| 2q | `check_world_026g.py`, each kept state's hash of all its parts | 20,000 | 0 | 91 of 91 |

Under Unicorn on the same exe: `check_stale_sounds_026g.py` (29 lines), `check_departed_026g.py` (9 parts),
`check_world_roundtrip_026g.py` (its coverage and 90 loads and saves), `check_exact_world_026g.py` (23 lines: the sum of a
world's bytes is zlib's), `check_sync_log_026g.py` (43 lines; its hook at a load's start is a line of the Rust load, so it
runs the load from its start as far as its first act): no line fails. 2,000 rows of the world's check run twice, forwards
and backwards: no word differs, 3,281 hashes with all their parts.

Written, built, native-tested. Not played: no game was started. Not released.

What a step, a save, a load and a hash cost before and after is in the plan ("2q, a match's world: how"), with what is left
and whose. Per call of a player's life (the middle of 60 rows; the original, revision 118, before, after): a birth 4,839 /
5,337 / 6,833 / 6,412; a load 5,534 / 10,081 / 10,676 / 10,829; a save 5,428 / 10,065 / 11,319 / 7,437; a death 3,058 /
7,474 / 7,395 / 7,493; a removal 1,311 / 3,768 / 3,884 / 3,893; a placing 421 / 421 / 1,137 / 583; an affect 9 / 9 / 78 /
41; all the calls of the 60 rows 1,273,910 / 1,671,280 / 1,893,126 / 1,760,716. Of what a match is told (the rows before
the hit mark's setting came into them): a kill 10,487 / 11,145 / 13,193 / 12,620; a hit 430 / 676 / 1,037 / 957. Most of
what a load, a death and a removal have over the original is revision 118's too (the pickup's record and its log lines,
which the check's made-up players cause). A placing and a birth keep our own sine and cosine, which are instructions
where the original has the processor's one.

Found:

- A kill did not write the killer's stamina's boost time (+73Ch); the play lane's replay found it, and the check had the word
  among those it leaves out. Fixed, and the exclusion is gone.
- The hit mark's setting was a number in the Rust (`hit_mark_damage_amount_koef`, 0xA799A0). Fixed; the check's rows set it.
- The world's check had the statistics out of the hash for a reason that was a guess. The reason is the late join's change
  of the game's own save (twenty records); the original is told so and the hash is of every part.
- The whole-life fixture found the end of the game's own bytes by a call of the game's writer, which a game no longer
  makes: it saves with the dump's switch on for that, then as a game does, and requires the same bytes.
- The first exe of the pass was built while the working tree changed under it and is of no commit: it was thrown away, and
  an exe is built in a worktree of its own since.

What the checks of 2p and 2q do not compare, each with what was found of its readers in the original:

| Left out | Where | Found |
|---|---|---|
| A player's +73Ch | events | Read by the stamina's tick (0x329827): a bug. Compared now |
| The statistics in a state's hash | world | Differed by twenty records, not by our tables. In the hash now |
| A walker's +40h, +44h, +48h | life | The same in 976 of 976 dumps. Compared now |
| A walker's +8h, +14h, +138h | life | Addresses of memory each exe takes for itself (both large in all dumps that differ); whether it is in a world is asked apart |
| A walker's +190h, +1A0h and the low byte of +2C780h | life, from the walk's check | The ghost's list of what its box meets (1 and an address in the original, nothing in ours) and a constructor's argument (7, nothing): the physics' exclusions, not looked into here |
| Eight words of a body's two protectors (+3E0h.., +4C0h..) | life, from the body's check | Whatever was on the stack, in both exes other leftovers: part 2g's exclusion, not looked into here |
| The upper three bytes of the place a rule is told of | world (its stand-in says the byte) | Every rule class's two methods take a byte of it: the respawn rule (0x316BC0, 0x316BE0), the time limit (0x3180C0, 0x3180E0: `mov cl`), the kills (0x3239F0, 0x323A00); the other four classes have the empty method |
| Where the statistics have who counts the batteries' events (+2760h, 32 bytes) | departed, as the statistics' check | The seven functions of the original that use it are all gone from the built exe |
| EAX, ECX, EDX where the hash has its sum | exact world | The game takes all three anew before it reads them (0x32522C on, and 0x110520 reads ESI alone) |
| Registers after a load's first act | sync log | The load is the world's check's; here only that it tells the log and changes nothing before |

Every store of the ported functions to a displacement of 100h or more (found by a scan of their code) lies in what the
three checks dump. Of the turned branches that no row can tell (11 in the life's check, 3 in the events') the three of the events
were read again: the statistics' method for a limb is empty (0x31AD50), a player is never at the address 0, and the stance
of who hit goes to an argument the handler does not read.

Not mine, seen on this exe: `check_match_statistics_026g.py` stops in its first rows on #5148's exe and on this one alike
(a read of the address 8); `check_zones_026g.py` as of 71b384068e has 6 rows in 1,000 that differ (what a sensor tells of
players made in any order), and none as it was before that commit.

### A player's life and the match's world (2p, 2q), 2027-01-02

Branch `fix/theseus-match-life`, on #5148's tip. Its exe is that of 3120219148 (SHA-256 `59b1b82f…8fb1`, the same bytes as #5148's own: the commits of this branch change checks and documents only).

| Part | Check | Rows | Differ | Told |
|---|---|---|---|---|
| 2p | `check_player_life_026g.py` | 20,000 | 0 | 94 of 94 |
| 2p | `check_player_events_026g.py` | 20,000 | 0 | 53 of 53 |
| 2q | `check_world_026g.py` | 20,000 | 0 | 91 of 91 |

- Written, built and native-tested. Not played: no game was started. Not released.
- No change of the Rust was needed: no row of the three differs on #5148's own exe. What "had not passed before" meant on
  the branch the parts were written on was not found again.
- The world's check compares the hash of each state a row keeps (`game_state_history_item::hash` 0x325150, the game's own
  in both exes, by the list of who was in the world when). What the hash is of is in the plan ("2q, a match's world: how").
  The statistics' part was hashed as empty in the check that day: with it the hash was another than the original's in 369
  of 1,000 rows. (Why was guessed wrong here: see the entry above.)
- The same inputs give the same hash: 2,000 of the check's rows run twice on the built exe, forwards and backwards, so with
  other leftovers on the stack and in the memory a row does not lay out: no word differs, and the 3,281 hashes of kept
  states with all their parts (2,204 different values) are the same both times.
- Main's checks of what it had hooked into these functions call whole functions, in the original and in the build:
  - `check_stale_sounds_026g.py` (patch 494): the world's run (`tick_events` 0x2D21E0) with a thing in its tick lists that
    plays the sounds while it is called. It has a row in `tools/checks.tsv` (`stale-sounds`). All 29 of its lines pass.
  - `check_departed_026g.py` (patch 425): a place leaves and comes by the world's run to the time of an input's event, with
    the list of who was in the world and its pool as the game has them; a Metro gun's spring is what a world has of the
    whole gun (`gun_user_026g.py`); a record of a drop comes with a player's whole part of a world (`whole_life_026g.py`).
    Every row of the old check is there. One is told otherwise: a place that is in and comes again is the last event of
    its row, in a run that stays at its time, for the world would call that place's node for ever at its next step, in
    the original too. Where the original's statistics have who counts the batteries' events the bytes are left out, as in
    the statistics' own check (patch 509). All nine of its parts pass.
  - `check_world_roundtrip_026g.py`: 90 loads and saves of recorded worlds, every patch wrote what it read. Its list of the
    codec's patched places names the world's own save and load (this part's, with its check) and two of the animation's
    that it did not have on main either (the hand solver's save, the second place of the feet's).
- What a step, a save, a load and a hash cost is in the plan, with the two things that take most of it: the room of the
  tick lists' copies, and the statistics' part of a world. Neither is changed here.
- Not converted, and not these parts': `check_sync_log_026g.py` still runs a hook at the world's load's start (0x2D2770),
  which has been a line of the Rust load since part 2q.

### Parts 2g to 2j, the code that is gone and the hooks' entries (2027-01-02)

On branch `fix/theseus-match-bodies`. The exe is of commit 8e6d4f24df (SHA-256 `f36995b3…3e93`); what came after it
changes checks and documents, and three lines of `game-core` that clippy refused: the exe of 850010e6a6, built again,
is the same file byte for byte. Each check ran once, the
original exe against the built one on one CPU, 20,000 rows each:

| Part | Check | Rows | Differ | Told |
|---|---|---|---|---|
| 2g | `check_body_026g.py` | 20,000 | 0 | 120 of 120 |
| 2g | `check_player_hit_026g.py` | 20,000 | 0 | 173 of 173 |
| 2g | `check_armour_026g.py` | 20,000 | 0 | 51 of 51 |
| 2h | `check_bullet_flight_026g.py` | 20,000 | 0 | 683 of 683 |
| 2h | `check_bullet_manager_026g.py` | 20,000 | 0 | 71 of 71 |
| 2h | `check_blast_026g.py` | 20,000 | 0 | 58 of 58 |
| 2i | `check_carried_026g.py` | 20,000 | 0 | 127 of 127 |
| 2i | `check_artefact_base_026g.py` | 20,000 | 0 | 41 of 41 |
| 2i | `check_artefact_kinds_026g.py` | 20,000 | 0 | 89 of 89 |
| 2i | `check_artefact_container_026g.py` | 20,000 | 0 | 43 of 43 |
| 2j | `check_match_statistics_026g.py` | 20,000 | 0 | 276 of 276 |
| 2j | `check_respawn_rule_026g.py` | 20,000 | 0 | 115 of 115 |
| 2j | `check_match_rules_026g.py` | 20,000 | 0 | 52 of 52 |
| 2j | `check_batteries_026g.py` | 20,000 | 0 | 144 of 144 |

On the same exe: `check_gone_026g.py` (nothing gets to the 754,442 bytes of 2,237 functions that are gone; 6,329,237
places of ours looked at, 461 hooks in the place of the game's code) and `check_srp_modifiers_026g.py`, which builds its
own exe of the tree (33 lines, all ok). `check_hook_entry_026g.py` on the tables of that commit: 1,201 entries, 54,005
cases, 51,352 equal in everything compared, the rest in what it counts apart, no failure.
`check_world_questions_026g.py` on it: ok; of 57,600 questions whether something is in a sensor 14,613 say yes and 2 are
answered otherwise than by the original (those that only just touch; the check allows one in a thousand): the sensor's question is Rust's there
again.

Thirteen of the fourteen gave the same on the exe the merge left (3120219148), before anything was changed. What was
found, each with its cause:

- **A player made with armour stopped the game** (found by the first game started with this exe; the fix is that
  lane's commit, taken in here). `Part::put_on` (`vostok/body/armour.rs`) asked the part for its kit, which goes from
  the part to its body and from the body to its owner. `base_player`'s constructor gives the inventory its holder at
  0x2D6E80, which puts every piece on, and tells the body whose it is only at 0x2D7064; `set_holder` has no other
  caller. The original takes the kit of the wearer the inventory names (0x33F259..0x33F275), and only for a limb's
  piece. `check_armour_026g.py` bound the owner before: most of its rows have the owner 0 while the pieces are put on
  now. On the exe without the fix its first row stops.
- **`check_match_statistics_026g.py` stopped the built exe in two kinds of rows**, and had not run since 2026-12-24.
  Not the merge: two later parts made the statistics read what the game always has, and the check had not.
  A death's two positions (patch 521 reads where the killer and the victim stand, for patch 165's tables;
  `generate_killed_event` passes two float3s, 0x2DA278..0x2DA2B4 and 0x2DA438): the check passed 0. And where a
  team's container stands (patch 513: by its first shape, as `usable_object::get_transform` 0x2F8440 does, which is
  the +44h of the container's own table 0xA16D2C): the check answered that slot with a stand-in and had no shape.
  Its rows are the game's now. The port is unchanged.
- **`hook-entry` stopped at its first filtered hook.** `hooks_026g.py`'s filter has had no element index since the
  modifiers' sum became Rust (patch 479); the check still read it, and on a tuple without that field the name is the
  tuple's own method. Both indexed branches are out of the check: 1,201 entries, 54,005 cases, no failure.
- **5,284 bytes of Bullet were alive that main's list has gone.** `physics.sensor_touched` (0x357C4E in
  `ghost_object_contact_test` 0x357C20) went with the sensors' port, whose Rust asks `are_in_each_other` itself; the
  function's one caller is a trap, but it lies outside the regions `gone_026g.py` looks at, so it and what only it
  calls counted as alive. And `check_world_questions_026g.py`, which asks that function of both exes, compared the
  original with itself there. The hook, its frame's field and its handler are main's again: the list is 754,442
  bytes, main's ranges for Bullet, and the check asks Rust.
- **The head pain (patch 229) has its rows against the original again**, in `check_srp_modifiers_026g.py`: whole hits
  in both exes on this machine's CPU, over `check_player_hit_026g.py`'s rows with a face and a brain, in kits of the
  wrapped helmet's set, of other sets, two lines, none and no packing. The built exe must leave what the original
  leaves of the same row with the face's and the brain's shares into pain written as max(0, share + share x line)
  beforehand: 4,000 rows, 1,806 with such a share, in 413 of which that makes another hit; none differs. The rest of that
  check passes as before (33 lines).
- **`tools/check cargo:client-body` failed**, because the server's crates reach `game-core` now and clippy refused
  three of its lines (two closures it wants as `then_some`, a float with more digits than an f32 has: the same
  number). They are as it wants them; no value changes.
- The server uses one thing of `game-core`: the modifiers' 68 names (`crates/survarium/src/v026g/skills.rs`), which
  are main's list word for word. Its other differences from main are comments.

Read, and not a fault: at a spawn the original hands the kit change the whole word it was given for the place and ours
the place. Every reader of it takes its low byte (`is_player_local` 0x27B550, `get_player` 0x27A980 and 0x26D660; the
other rules' +60h and the statistics' +2Ch read nothing), and the other three bytes are leftovers of the respawn
tick's frame in the original itself (it stores a byte at 0x316994 and pushes the word at 0x3169B5).

The bots' gate, step 1 (`tools/check <name>`, one by one): `bot-routes` passes (a pass kept for the same inputs,
`eeab1353a2ec`), `toolchain-enum-tags` passes; `cargo:client-body` failed on clippy's three lines above and was not
run again; `cargo:mapdata` was stopped after 97 minutes in its build script, when the machine's queue was shut;
`match-server-features` and `cargo:match-server` were not started. Step 2 was not started. Step 3 is not due by this
branch: of what names a bot map (`crates/mapdata-srchash`: the tokens of `mapdata`, `physics` and `engine-math`, the
toolchain, the lock's registry lines) it changes a comment in `mapdata/src/pierce.rs` and adds a workspace crate to the
lock, neither of which is in a digest; said from the digest's rules, its tool was not run.

After those runs, written and not yet in an exe (the machine's queue was shut; the arena's Rust checks clean with
`tools/port compile`): so `match_statistics` and `player_hit` as they are now have not passed on any exe.

- **Who is in a match is nobody when its statistics are made and when it starts** (`vostok/match_statistics.rs`): the
  original writes that word in neither, so it is what the memory was. A Difference, with its row in the plan.
  `check_match_statistics_026g.py` states it word for word (the original must have what was there, the built exe 0),
  and so what its constructor does with the function that counted a battery's events, which seven words left out of
  the comparison stood for before.
- **What the checks of these parts leave out, looked at one by one**:
  - a body's eight words behind its two own protectors' functions (`check_body_026g.py`, `check_player_hit_026g.py`):
    kept. The game's binder writes a table and two words, the function and its object (0x332E30, 0x332E90), into a
    local whose other four words it never writes, and the whole is copied (0x2E4440). The invokers read those two
    words (0x332F20, 0x52440) and the managers copy those two (0x332F70). Nobody reads the four: the original has
    its own stack in them.
  - when a player killed somebody last (`check_player_hit_026g.py`, +73Ch): gone. It is the stamina's last boost,
    which a kill starts for who killed (0x2DA1B1). With it compared 325 of 6,000 rows differed on the exe above; the
    port's fix is the player's events' own commit, taken in here.
  - a tank's two words (`check_carried_026g.py`): narrowed. The game's byte in the first (how many things it keeps
    off) is compared, and patch 180's four bytes of until when its boost lasts; 6,000 rows, none differs. Patch 180's
    two bytes that count the air used stay out: the original has no such count, only patch 180 reads them, and
    `check_technical_skills_026g.py` has them.
  - the harness leaves out a word the original left as the check laid it with its mark of what nobody wrote. Counted
    over 1,000 rows of each of thirteen checks: the built exe wrote no such word.
  - turned branches the hit's check does not tell, for the most a part lost: the statistics drop that argument
    (`on_player_damaged` 0x26DA50 passes on its 2nd, 3rd, 5th, 8th and 10th; it is the 6th), in both of the handler's
    tables. And of a death's seventeen arguments the statistics read nine (0x26DA00) and patch 165 four more; the
    3rd, 7th, 11th and 13th nobody.
  - a Spring's four nodes of patch 54 are given kinds whose lists `check_artefact_kinds_026g.py` does not keep: what
    they change is read (a reload's speed among them), and is `check_artefacts_026g.py`'s and
    `check_artefact_skills_026g.py`'s to prove, which were not run here.

Not run: a game (that lane's), the 96-pair bench, replays. One reader who had not seen the port compared the entries
of these parts that can run while a thing is made, loaded or taken down with the original's code, and found no second
case of a thing asked for before it is bound; the entries it did not get to are named in the hand-back.

### Parts 2g to 2j: a setting, and what they cost (2027-01-02, later)

The three things written after the first runs are proven: on the exe of 0535c54811 (SHA-256 `9287faa0…f64f`) all
fourteen checks pass as in the table, `match_statistics` with who is in a match stated word for word and `player_hit`
with a player's +73Ch compared; `check_gone_026g.py` too.

- **A setting was a number of ours.** `bullet::tick` reads `bullet_tracer_exposition` from the exe's data each time
  (0x32C489), which the console sets; the rule had 0.5. The match hands it in now and the adapter reads the game's
  word; the bullet's check sets the word to other values. Found by the exe's relocations over the code these parts
  ported: of the writable words it names, this is the one setting. Three other floats (1.0 at 0xA70884, 100.0 at
  0xA710D0, 1000.0 at 0xA746B8) are only ever read, 1,473, 64 and 83 times in the whole exe, and no code takes
  their address. The rest are allocators, the log's state, registries and tables.
- **What a call costs, in instructions** (`count_calls_026g.py`, 40 rows of each check, the middle of a call: the
  original, the exe of the first pass, the exe of 2bbabe182e, SHA-256 `3566d7f9…2ada`). With `fix/theseus-match-zones` merged: our own Rust
  calls a function of ours directly, and 133 functions of these parts have a bare entry.

  | Call | Original | Before | Now |
  |---|---|---|---|
  | a hit on a bone | 2,601 | 3,317 | 3,262 |
  | a hit on a part | 2,578 | 2,883 | 2,856 |
  | a body's tick | 1,048 | 2,284 | 1,884 |
  | the kills' rule hears of a death | 11 | 152 | 60 |
  | the respawn rule's choice of points | 32,291 | 86,396 | 31,895 |
  | the batteries' choice of spawners, timed | 116 | 4,498 | 298 |
  | the batteries' choice of spawners | 1,119 | 6,066 | 1,850 |
  | a piece of armour is put on | 788 | 1,264 | 1,234 |
  | whether a container can be searched | 28 | 121 | 80 |
  | an artefact's tick | 42 | 120 | 87 |
  | an oxygen tank is pressed | 249 | 611 | 478 |
  | a blast | 6,206 | 6,169 | 6,152 |

  What was changed: a list of a map's points or spawners is neither written empty, nor copied from an empty constant,
  nor handed back by value (each was some 4,000 instructions of a choice); a body's tick asks its kit for the
  regeneration's sum once and again after a part that told anybody; the kills' rule, a container, the batteries'
  rule, a medicine and a piece of armour read what the original reads when it reads it.
- **What is left above the original** is mostly what our own features ask, not the port (where a hit's instructions
  lie, `count_calls_026g.py --within`): the shared artefacts' walk over the match's places for every part that is hit
  (150 a hit), the skills' packed numbers read anew at each question (some 110 a hit, 137 a body's tick), the smoke
  and the standings. A Lifebone's regeneration (616, the original's 30) is all of that kind, and the statistics'
  making and clearing (52,532, the original's 22,732) is the emptying of the weapons' and the departed places' tables,
  once a match. Not done: those questions answered once where a kit is put on; a blast's list of what a ray meets
  from a fixed room (a blast is at the original's count and is no part of a tick); the effects.

  On the exe of 2bbabe182e all fourteen checks pass (20,000 rows each, none differs), and so do `check_gone_026g.py`,
  `check_hook_entry_026g.py`, `check_srp_modifiers_026g.py`, `check_artefacts_026g.py` and
  `check_world_questions_026g.py`. `check_artefact_skills_026g.py` stops: its first 12 statements pass, and then
  `check_resonance_movement` starts the emulator in the middle of a function (0x2DB47E) and meets an exception. Not
  looked into yet; its other statements after that one have not run.

### Parts 2d, 2e and 2f

2027-01-02, on the exe of 8aed4ef4c9 (branch `fix/theseus-match-guns`, which changes checks and documents only;
SHA-256 `59b1b82f…8fb1`, the same bytes as the exe of 9b40b03968 above), the original exe against the built one on one
CPU, each in full. The posture's check ran before the two gun checks changed: its program and rows are the same bytes
with them (hashed over five groups).

| Part | Check | Rows | Differ | Told |
|---|---|---|---|---|
| 2d | `check_gun_life_026g.py` | 20,000 | 0 | 216 of 216 |
| 2e | `check_gun_states_026g.py` | 20,000 | 0 | 131 of 131 |
| 2f | `check_posture_026g.py` | 20,000 | 0 | 218 of 218 |

- No fault of the port was found: nothing of the Rust changed.
- `check_gun_states_026g.py` as it was gave 3 rows of 20,000 that differ (groups 9, 11 and 20 of seed 485): the rounds of a
  gun a world had, 255 in the original and the gun's capacity in the built exe. A shot with none left leaves 255 in a gun
  in both exes, and a world has 255 then. Where the original takes them from a world (`mov [edi+5E5h],cl`, 0x2E34F5) main
  has patch 115's hook (`deserialize.magazine`: more than the gun takes become what it takes), and the port has the same
  as a rule of its load (`vostok/gun_life.rs`, `saved.loaded.min(capacity)`). So the built exe is the exe as we ship it,
  and the unpatched original is not. The rows were meant to stay away from such a world and did not: a gun kept its 255
  rounds from one thing it did into the next.
- The checks state that now: the original is given the shipped bound at 0x2E34F5 (`rounds_loaded` in
  `check_gun_life_026g.py`, which `check_gun_states_026g.py` has too), and the rows no longer stay away from it: a gun
  with 255 rounds is put into a world and back as any other. The three rows agree with the bound in place and the rows as
  they were; without it they are how the check notices a load that does not bound the rounds.
- What a call costs is in the next entry, in instructions: the cycles first measured here, on a busy machine, are no result.
- Not done: a match in a game, the owner's play, the older Unicorn checks that call these parts through
  `gun_user_026g.py`, `gone-code`, `hook-entry`.

### Parts 2a to 2f: what they cost, the game's settings, and what the checks did not look at

2027-01-02, branch `fix/theseus-match-guns`. Its worker stopped before this entry was written: it is from that branch's
commits, code and logs. The exe of 5cb105dc79, the original exe against the built one on one CPU, 20,000 rows each, none
differs: `player_numbers` 104 of 104 told, `gun_numbers` 109, `gun` 192, `gun_life` 216, `gun_states` 131, `posture` 218.
The patches crate's tests pass (1,115, 3 ignored). Written, built and native-tested. Not played.

**What a call costs.** Instructions (`count_calls_026g.py`, the middle of 40 rows, seed 1). "Released 118" is the exe players
have: the original's functions with main's hooks in them. "Before" is #5148's tree as it was (3120219148).

| What | At | In the check of | Original | Released 118 | Before | Now |
|---|---|---|---|---|---|---|
| a gun's tick | 0x2e09e0 | `gun` | 858 | 4,546 | 3,951 | 779 |
| its update, its user standing still | 0x2e0ba0 | `gun` | 451 | 1,854 | 7,144 | 828 |
| its update, with how its user moves | 0x2e0ba0 | `posture` | 918 | 3,601 | 9,927 | 1,434 |
| may its user sprint | 0x2e3a10 | `gun` | 12 | 1,392 | 2,226 | 79 |
| jump | 0x2e3a70 | `gun` | 10 | 10 | 2,210 | 40 |
| aim | 0x2e3aa0 | `gun` | 12 | 1,390 | 2,215 | 130 |
| how a player moves, a tick | 0x2fb980 | `posture` | 282 | 326 | 2,472 | 396 |
| how fast the clips go | 0x2dbb50 | `posture` | 506 | 2,872 | 2,404 | 655 |
| how far the steps go | 0x2dc010 | `posture` | 205 | 764 | 696 | 398 |
| what the last hits do | 0x2dbcd0 | `posture` | 42 | 912 | 723 | 103 |
| a gun's tick, at the eye | 0x2e09e0 | `gun_numbers` | 1,086 | 4,975 | 4,640 | 1,456 |
| a stamina's tick | 0x329790 | `player_numbers` | 352 | 824 | 498 | 429 |
| a modifier applied | 0x2d5ae0 | `player_numbers` | 147 | 171 | 215 | 178 |

What was done, in the order it paid:

- A question about a gun (may its user sprint, jump, aim; what it goes on to) built the whole gun first: its make with two
  walks of its states' list, its user, its rounds, its mechanism's look-up in a table of 256. The rule is over a trait
  (`game-core`'s `gun::Facts`): the game's memory answers each thing as it is asked, so a question that ends at what the
  gun does reads that alone. What the original asks of a user's body is asked in its order still, as often as it asks.
- Three tables that every gun's tick asks (mechanisms, tuned recoil, second sights) are looked through as far as they are
  taken. A gun that has not fired has no recoil looked up.
- The spread's config numbers were copied at every tick: the rule's types are laid out as the game has them, and the
  adapter hands out references.
- A kit's sum asks the Springs with one bit test, and only about their six kinds. A player's health and drugs are looked up
  where a skill makes them count.
- How fast the clips go reads the two shares of its way, and a roll where it counts. A player who feels no hit: the hits' sum
  is said without the kit and the skill.
- Fourteen entries are bare.

**What changes the sum of a kit's kind**, for whoever keeps one (each of a kit's 68 kinds is its own number, and the numbers of
the nodes in that kind's list, added in ascending order; `vostok/modifiers.rs`):

| Event | Where |
|---|---|
| a node joins | `KitModifiers::link`: a piece of armour that is put on (`body/armour.rs`), a body's slowdown, a stamina's two and the stagger at a birth and a load, a gun's burden as it is taken up, a battery's as it is taken and loaded, a drug that begins to work, a Spring's passive and its active; `TankModifiers::link` (a tank's, at a birth and a load), which links by itself; and `link_modifier` (0x2D5A90), which the game's own booster calls |
| a node leaves | `KitModifiers::unlink`: a gun's and a battery's burden, a drug that is over, a Spring's passive and active; and the game's own way out of a list (`modifiers.unlink`) |
| a linked node has another number | `KitModifiers::set`: how a broken leg slows (`body.rs`), what the last hits do (`pace.rs`, each tick that a hit is felt or ends), what tiredness costs (`stamina.rs`) |
| all lists are empty | `KitModifiers::forget_nodes`: a birth, a round that begins again, a player's load; and the game's own constructor of a kit's record (0x2F7BB0) and `copy_kit` (0x284EA0) |
| the kit's own numbers | the same two functions of the game: a kit's record is made, or another is copied into it |
| another kit is the one in use | a player's kit byte (+115h) and profile (+6B8h) |
| nothing that is told | the Springs (kinds 3, 4, 13, 19, 42, 49): what teammates share is by where they stand now, and by what state and wear their copies have; the artefact hunt's prize (movement and regeneration): who carries it. Their share is asked anew each time, a kept sum is of the rest |

A list that is out of order is put in order by whoever reads its sum next, which a later reader of the list sees: a kept sum
must still have the list put in order where the original does it.

**The game's settings.** The game reads its console settings from `startup.cfg`; the exe's own value is the default. A rule
that had one as a constant computes what the released game does not, and a check whose two exes both have the default cannot
see it (found by a replay: a sprint jump's run-up). Each of these is read from the game's word now, and the checks' rows set
the word to other values in both exes:

| Setting | Word | Read by | Exe / startup.cfg | The rule had |
|---|---|---|---|---|
| `dispersion_bullet_sigma` | 0xA7108C | a shot's direction, 0x2E1DC4 | 0.5 / 0.5 | 0.5 |
| `dispersion_buckshot_sigma` | 0xA71090 | a pellet's, 0x2E218D | 0.5 / 0.5 | 0.5 |
| `ammo_switch_delay` | 0xA71094 | `set_next_ammo_type`, 0x2E269C | 1000 / 1000 | 1000 ms |
| `long_jump_speed_factor` | 0xA710D4 | a jump's beginning, 0x33706F | 1.0 / 1.0 | no factor |
| `jump_prepare_interval_length` | 0xA6FB48 | a sprint jump's run-up, 0x3375A3 | 0.1 / 0.040 | 0.1 |
| `not_holding_breath_delay` | 0xA70944 | a held breath, 0x31D15D and 0x31D26B | 1000 / 1000 | 1 s |

Every instruction of the six checks' ported ranges that names a word of the exe's writable data was listed from the original's
code, and each word looked up in the start-up code that registers the console settings. Beside these six there are two, which
"may it jump" (0x7EF90) reads and which are the walk's (part 1h): `cc_max_vertical_speed_to_can_jump` (0xA7AB10) and
`cc_max_slope_angle_cos` (0x21E51D8).

**What the checks did not look at.** Every word that either exe writes in a row was compared at the row's end, dumped by the
check or not (100 rows of each check, under Unicorn), and each exclusion of the six checks was read against the original:

- A shot ends the shooter's protection (patch 179, in the shot's telling): the built exe wrote it, no dump had it.
  `gun_life` and `gun_states` give the original the shipped patch at 0x2D7843 and compare the word.
- How many words the stand-ins were told was left out of `gun_life`'s comparison: compared now.
- A state's sound after a load was always none, so a load that took no sound agreed. What goes with a world is random bytes
  now, how much of it was read is compared, and the states kept at a row's end have the sounds. A reader of it that is there
  and ends short is no row: the game stops there (the plan's Differences).
- Whether a body can sprint asked the kit's ban before what the original asks first, so a kit's lists were put in order at
  other times (the answer was the same): asked in the shipped game's order now.
- A gun's machine callback and a state's ways to others (`own` of "gun" and "state"): the original has its transitions there
  and the port none. Their one reader that still runs is the gun's destructor (0x2DF6B7, 0x38CAF0), which frees what is there
  and takes nothing for none. The two words a state with parts takes from the stack are its inner machine's callback buffer
  past what its invoker (0x246160) reads.
- The recoil's words in `gun_life`: patch 274's rule, which `check_recoil_026g.py` proves.
- Six words of `posture`: the plan's Differences (stack leftovers in a predicate's buffer; invoker 0x2E4AD0).

Left over the original: the entry and the way back (18 instructions bare, 56 full); a kit's sum of a kind, some 26 a tick of a
player, about 30 instructions each where its list is empty; what a gun's user does, reached through three pointers each time; and
what main's patches do that the original does not.

### Handoff

Open before a merge: every check in the list above, on an exe of this branch; main's four checks named under "Found"
made to call whole functions; the walk's test; a match in a game (none was started); the bots' gate, since the server's
crates use `game-core` now (`crates/survarium`); one reader who has not seen the port.

## Physics and collision in #5104

2026-12-29. Integrated the eight parts of the Rust physics world with
main through 80dee41e2a. The private-room map overlay from #5101 reads
the same Rust world as the game. Armour bonuses, weapon switching and
physics share one pending replay boundary. The branch is under test,
off main and unreleased.

2026-12-30. Merged main through a2f2d8feae, after revision 117. The armour set
bonuses went out as 117, so physics now shares the pending replay
boundary with the Monolith helmet change alone, in one `next` row. On the
merged tree `cargo:session` (key `0d69d4b4f411`) and `cargo:physics` (key
`917b7266065f`) passed. Nothing else was rerun: the counts below are from
before this merge. Open before a merge into main: the from-scratch build of
all 16 bot maps compared with the published ones, one private match on the
merged build, and the owner's playtest.

The first Wine bot match aborted while destroying the lobby character.
The caller at 0x71727 passed a body to its deleting destructor at 0x8B2A0.
The draft freed the aligned pointer, eight bytes past the raw allocation in
this dump, and skipped the return value. Keep the engine's flag, aligned
free and return paths on both body and sensor. Skip the retired inner
destructors only. Against that draft, the new allocator check found 46
body and five sensor frees with the wrong block in 500 cases. It also
caught the wrong return value. The fixed client loaded the match and
returned to the lobby.

Native checks on the combined build ran through `tools/check`. The client
matched 120,000 closest-point calls, 256,000 walk steps and 41,408
whole-tick free-flight comparisons. `physics-tick` also compared 433,200 body
ticks with the cases reversed, including activation and contact notices.
`world-things` ran 20,000 lifetimes including 2,695 walkers. The walker
check compares the 67 bytes, the cursor, a load into another walker and
its next save. A changed payload, padding, re-save, length or read position
was caught. `gone-code` found no route to the 850 trapped functions.
`hook-entry` checks the single exit of a whole replacement directly.

An earlier `executable-report-native` result hid a failure in the
engine test. It stopped at the first floating-point callback and the
last command returned success. The runner now stops at the first error.
Ray and sweep callbacks return the fraction on the x87 stack. The test
caught a sign change in either result. The filters for compound shapes
forward the call to the original callback. The check follows both jumps
and found four bytes of stack arguments popped by every returning body.

Two private replays exposed an uninitialised collision group. On the same
inputs one client spotted an enemy for 10 s and another missed them. Two
diagnostic runs traced the same seven rays with the same 205 hits, but
only one marked the target at 102,750 ms. The world knew the capsule's
group, yet the spotter at 0x2D8832 calls the hit object's first virtual
method. This reads the controller at +0x2C700 through the hit object at +4.
The constructor now writes the group and mask and insertion uses those
fields. Nothing was added to the saved record.

`tools/check walk-step` now calls the getter on the ghost's actual user
after each step and compares the group and mask as well. With the earlier
client, every one of 250 controllers returned 0xCDCD over 8,000 steps
instead of the original's 0x824. All 256,000 steps passed on the fix.
Both local recordings now mark the players at the disputed ticks
(91,050 and 102,750 ms in one, 236,150 and 272,250 ms in the other).

### Throws and drops

The replacement rebuilds contacts from the current state. A grenade
sliding along a fence can snag if both tips push. Use one point there,
combine nearby points on the same mesh at a seam, and keep the support
points on slow boxes and between moving bodies. A sweep that limits
speed also reduces spin. In the previous draft a stopped grenade could
be flung across the floor on the next step.

Use the older game to find sensitive cases. In a flat yard two otherwise
identical shallow throws starting at 246 and 247 mm slid 29.46 and 0.65 m
in the original. The client should keep both skidding. Keep direct hits
slow and check for objects below the floor. No extra contact history,
broadphase cells or second sweep is needed. See the regression cases
in `physics/src/thrown.rs` and [Differences](PLAN-RUST-ENGINE.md#differences).

On e29c1fb150, `physics-tick` passed including the reverse-order run and
115,200 steps with enemies. In a second run with seed 0, all 80 ticks
at 50 ms, 4,800 cases and 5,415 bodies, 46,193 free-flight steps matched
the previous client. Reversing the cases preserved motion, activation
and notices on all 433,200 body ticks. Among 976 ordinary throws that
hit something and stayed in both test areas, the median and 90th
percentile separation after four seconds were 0.12 and 1.25 m. Twelve
disagreed about stopping immediately. The largest difference was 37.21 m.
Two bodies ended below the floor inside the yard on the previous build,
none on this one. Respectively 206 and 219 left the yard.

The `sponge` check now runs the replacement controller constructor through
its return. The old stop was inside the removed code. The simulated hit
manager supplies its targets at both direct query entries and the vtable.
The throw, contact, cloud, reload, lifetime and pack checks passed.

### Private match and replay checks

The private runs used Wine, a local server with the revision 116 data,
map 765 and 15 bots. On the aligned-free fix a match recorded 15,330 inputs
and 87 uploaded worlds. The server accepted all 87 without a resync.
The client with the collision group fix was byte-identical before and after
merging #5103 (SHA-256 `9d92430b5055c58d99c2eaf0dd7de71947cfe9ec70d27931a00ef09c17491b47`).

On the 158 s recording, the group fix agreed with the successful spotting
run at all 3,146 comparable ticks between snapshots. With only the initial
snapshot, two runs and a run with 200 ms of forced input delay matched in
both world bytes and hashes on all 3,160 ticks. A variable 50–400 ms run
under load first differed on aim at 78,000 ms during a 14.379 s frame.
The 354 s recording under load also diverged on aim during long frames.
See [forced rollback](notes/side-state.md) for what the replay test covers.

With the group fix and only the initial snapshot, the 354 s recording
matched on all 7,082 ticks across two normal runs and one with forced
50–400 ms rollback. The replay takes the same inputs through the client's
normal late-input path. A wall-clock stall can change which inputs
it has when it steps.

The 158 s recording from only the initial snapshot also matched on all
3,160 ticks by hash and bytes in two normal runs and one with 50–400 ms
rollback on e29c1fb150. The client used the Lighting High shaders with
revision 116 game data. With regular snapshots the pre-physics client
and this one had 553 common samples by object, id and fuse on nine
grenades. The median separation just before detonation was 5.35 cm.
The two largest differences on the earlier draft fell from 2.19 and
1.28 m to 0.43 and 0.58 m. Free batteries were at most 2.25 cm apart
and possession agreed. A longer recording first differed on possession
at 211,150 ms after earlier player differences. A match can change.

The two clients were also compared one step at a time from the same
recorded poses using the nearby shapes on this map. Of 542 steps,
540 reproduced the previous build's recorded positions within 1 cm on
that build. On those 540 the largest single-step difference between
the implementations fell from 20.68 to 6.76 mm. The largest spin
difference fell from 73.53 to 10.21 rad/s. These are isolated steps,
not full trajectories.

### Private late joins

Two clients exercised late joins before the last change to throws.
One of 15 bots gave way to the guest. Counts below compare final
world bytes and hashes on ticks both clients wrote, after corrections.

| Client | Added delay each way | Equal ticks | Observation |
|---|---|---|---|
| Group fix | None | 3,578 of 3,579 | 390 initially different predictions corrected. Only the last tick during exit differed. No server disagreement. |
| Group fix | 16–25 ms | 3,691 of 3,783 | One interval beginning at 139,300 ms. The guest retained older aim inputs for 12 bots, then a resync restored agreement. |
| Group fix | 55–80 ms | 754 of 3,589 | 53 missing ticks. All eight stretches of disagreement began with actions or aim. The server logged 69 late relays. |
| Main 58aa41416c | 16–25 ms | 2,396 of 3,122 | Five intervals starting on actions or aim. The server logged 53 late relays. |

The server accepted the uploaded worlds in these runs. The runs had
different loads and player inputs. They show that a delayed match can
diverge on both builds. They do not measure a relative rate.

### Bot routes

An initial release build reused all 16 published grids. Building from
scratch on the first map exposed a change under the same file name.
On level_01/day_4 there were 1,694 lost floors and four added. Sight
was unchanged. A side slide into a wall followed by a missed step down
left the wall normal in the map walker. This changed where a fall
landed, even though a sample of 1,339,456 walking and jumping steps had
no different positions. The game keeps its wall normal. The map walker
keeps the previous slope. The comparison on three maps agreed on all
14 disputed drops with this change. A synthetic bank and wall exercise
it in `cargo:mapdata`. The two builds also agreed on the positions and
contact normals of 6,776 side slides in the synthetic sweep.

## Animation in #5143

2026-12-30. Parts A1 to A9 of PLAN-RUST-ENGINE.md (patches 560 to 577) put on main through fc692f16a7, without part 2
(the match's rules in Rust), which their own branches were written on: every file those branches changed was brought
three-way, the tables row by row, and of the stack under them only the check harness (`calls_026g.py`, `tools/port`) and
the kit's rows that the animation's own code needs.

- Written: the crate `animation` and its eighteen patches; the pose's faster paths; the option for far players, off.
- Proven: see the checks below. Each compares the original exe with the built one on made-up inputs, byte for byte.
- Played: by nobody at a screen. Two matches against bots without a window, see "Test matches". The option for far
  players has not been looked at in a game.
- Released: no.

Found while it was put together, and put right: the engine's walk over the clips that play (0x39EDE0, which a jump out of
a sprint and a hand that takes something ask) had stayed native and called methods that went with the tree's native maker;
it is Rust, with rows of its own in the playback's check. The map builders' sine and cosine kernels (`engine-math`) stay as
main has them, so no built map changes: `bot-map-keys` passes with the record untouched.

### Checks

2026-12-30, on this tree's exe (9fd049f7d2), the original exe against the built one on one CPU. No row differs in any;
"told" is how many of the original's sums, products and branches, turned one at a time, a row tells from the original.

| Check | Rows | Told |
|---|---|---|
| `poses` | 10,000 bodies | 189 of 189 |
| `lexemes` | 15,000 (11,440 the original comes back from; 1,546 trees that are looked at) | 704 of 704 |
| `lexeme-target` | 6,000 (5,700 the original comes back from) | 1,297 of 1,297 |
| `lexeme-build` | 20,000 | 50 of 50 |
| `clip-cook` | 10,000 clips | 242 of 242 |
| `skeleton-cook` | 10,000 | 63 of 63 |
| `tracks` | 10,000 | 109 of 109 |
| `scene-cook` | 10,000 scenes | 196 of 196 |
| `lexeme-world` | 20,000 | 329 of 329 |
| `hand-ik`, `finger-ik`, `leg-ik` | 10,000, 10,000 and 2,000 | 201 of 201, 65 of 65, 3 of 3 |
| `pose-rates` | the option off and at its three levels | its own bounds |
| `weapon-activate` (Unicorn) | 400 sets of channels | 0 differ |

Also passed: `gone-code` (nothing gets to the 559,514 bytes that are gone), `hook-entry`, `patches-crate`,
`cargo:animation` (64 tests), `cargo:engine-math`, `cargo:world-frame`, `bot-map-keys`.
`cargo:srp-validate` fails its lint at `hit_report.rs:263`, as it does on main without this branch.

Later the same day, on the tree with the fixes below: `selftest`, `ffa-native` (the round trip, with the hands', the fingers'
and the feet's save and load named in it), `world-drift` over the local corpus (the game's check and the host's agree),
`message-check`, `packet-recovery`, `arms-race-native`, `cargo:session`, `cargo:physics`, `cargo:client-body`, and the eight
physics checks (`closest-points`, `object-queries`, `walk-step`, `physics-tick`, `world-questions`, `world-contents`,
`world-things`, `subtick-hits`). `world-check` over the local corpus: 4,829 worlds pass and 1,919 are refused, the same 1,919
as on main's trees the day before (old development recordings; none of the refusals is of the animation).

### Test matches

Two matches of one game against bots, without a window and without sound, map 765, each a little over four minutes with
walking, jumps out of a sprint, shots and reloads.

- The first (exe of 9202cc5ca1): no crash, no resync, 133 worlds; the server refused three, each with a bot's bullet whose
  velocity was no number, and no bullet hit anybody. Cause: the hook for `animation_player::compute_bone_matrix` (0x391A20)
  wrote the matrix and left EAX as it came, and the game's code that makes a player's head matrix reads the matrix through
  EAX (0x2DA4E8); a shot's direction is taken from the head matrix. The pose's check compared the matrix and not what the
  function gives back. Fixed in 72153c79c3; the check compares it now and fails on the exe before.
- The second (exe of 72153c79c3): 185 worlds, all pass `world-check` and `world-drift`; the server refused no upload and
  the game resynced 0 times. 934 bullet records in the worlds, none with a float that is no number; 26 deaths, all by
  bullets. A weapon switch was probably not exercised (the new account has one weapon).

After the first match every hook that replaces a function of the animation was looked at for what the game's own code
reads of its result: of 72 functions, eleven give something back that a live caller reads, and the other ten hooks gave it.

### Handoff

Open before a merge: the owner's look at it on a screen (no check sees whether a pose looks right); `cargo:match-server`
and the bot gate's rows (the server built from this tree ran both matches); the bots' A/B bench, which the gate asks for
because a saved world's parser changed; `cargo:mapdata`, whose crate and source digest are main's.

## 2026-12-29 — The spatial index (#5111)

The models' frustum queries are the crate `crates/spatial-index` now; `vostok/models_tree.rs` is
its adapter and patch 234's hooks are unchanged. The boundary, every caller of the scene's model
tree, the layout and the measurements are in [the note](notes/spatial-index.md). Built on
`feat/theseus-spatial-index` from main 1afc85195f. Not on main, not played, not released.

- **Read in the executable**: all fifteen references to scene +9B7664h. Seven of the tree's 17
  methods are ever called on it, the seven patch 234 hooks. The ten places that make a
  loose_oct_tree, and what `insert`, `move`, `erase` and `initialize` write into an object
  (re-kit: `initialize` 0x394C0, `update_bounds` 0x396F0).
- **Implemented**: the crate (no address, thread, clock or allocator; `forbid(unsafe_code)`;
  `core::simd`), with rooms on 64-byte lines and objects that keep moving held apart.
- **Tested**: `cargo test -p spatial-index`, 29 random histories against a direct scan, each
  saving switched off in turn, stopped and resumed queries. I broke it on purpose three ways
  and each was caught (the results are in this entry's check list below).
- **Measured** on a model of a match's frames, not in the game: 50.1 µs to 17.9 µs a frame of six
  queries over 4,000 objects (32-bit build), 924,000 instructions to 242,000, 7,100 first-level
  cache read misses to 2,900 (callgrind). In a real frame the index is under one percent before
  and after.
- **Not done**: a game run with `SKHID_CULLING_CHECK=1`; frame time in a replay; the owner's
  play. The game's own insert, erase and move still build the octree's nodes beside the index.

### Checks

On 587ef8eec9, each by `tools/check <name>`:

- `cargo:spatial-index` passed (the crate's tests and Clippy with warnings denied).
- `patches-crate` passed (the patches' tests and Clippy for the game's i686).
- `model-culling` passed (Unicorn: the scene's own add, update, remove, `select_models`, the
  frame's `unmove_all` and the destructor in the original executable and the patched build, the
  moved-only callback, erasure, ordering, growth past the first room, and the tree given back to
  the game's methods). Its text was not changed: it compares the models each query finds as a
  set, each object's box and each moved byte after every step.
- Planted in a copy of the crate, one at a time, and each failed three tests: a group's near
  corner half a metre short of a plane still sparing its objects that plane; the y and z rows
  swapped in an object's sum; a group's last object left out of its box.
- `timing` (ignored by default) gave the figures above through `~/.cache/skhid-heavy/run --measure`;
  the instruction and cache counts are callgrind's with `--cache-sim=yes`, 600 frames.
- Not run: the 250 other checks an executable change selects; a game.

### Handoff

Next is the models' tree without the native one (the note's "Next", 1): it needs the owner's word
on one difference first, a move that takes a box outside the tree's cube marking the object moved
as every other move does. Then the grass patches' tree.

## 2026-12-29 — Lighting High

Patch 440 selects the high-lighting programs for the standard trace and
resolve and binds the receiver material in both modes' final pass.
See [the renderer notes](notes/renderer-026g.md#opaque-screen-space-reflections-high-patch-440).

`tools/check smooth-reflections-draw` passed under Unicorn. It covers both
effect compiler modes, the shared final bindings, the six smooth depth
reductions and changing the option during a frame. `tools/check smooth-reflections`
passed on software D3D11, including the eight projection offsets and a
bright light on matte and reflective surfaces. Clippy passed for the
patches library with warnings denied. The combined local preview built
and passed startup preflight. In-game appearance and release remain open.

## 2026-12-29 — Client performance and map points

Integrated `perf/dense-client` (8f22623e5a) and `feat/collision-map-points`
(462dbc5750) together on main 546a4f8cb9. The overlay shares the existing
team spawn lists. The public-match restriction and camera commands remain.

All 13 named checks passed at 8b942dcd0c. `patches-crate` (81a19b58558d)
passed 1,144 tests with five ignored and passed Clippy. The linked client
passed `animation-layers` (7b9415e770ab), `animation-math`, `model-culling`
(d8c571c03245), `frustum-test`, `particle-actions`, `particle-bounds`,
`particle-order`, `particle-turbulence`, `collision-view` (059419067119),
`demorecord`, `spawn-clearance` and `executable-report-native`.
The December 21 entries cover earlier local play and CPU measurements.
No new match on this combined build. Unreleased.

## 2026-12-29 — Free-camera playback and lighting

`demorecord` and `demo_record` record the latest flight in memory.
The game's original `demo_play` plays that path in the current live
PIN-room match. The startup script keeps its native command. Esc or
the end of playback returns control to the player. No world or replay
format changes. See [room controls](notes/rooms.md) and
[the handoff](notes/client_patch.md#3160-free-flight-in-a-pin-room-patch-441-2026-12-20).

The six filtered tests in `cargo test --locked -p patches demorecord::`
and `cargo clippy --locked -p patches --lib -- -D warnings` passed in the
client-patches Rust workspace. `tools/check demorecord` (76f46de9c4d1)
verified the original command registration and startup dispatch, camera
transfer, a changed playback frame rate, mouse and key input, Esc, the
final frame, starting again, replacing the path, and releasing its memory.

Revision 116 left the free camera's environment track empty after activation.
The owner's screenshot on Vostok v0.11 evening shows the world nearly black
with the HUD and electrical effects still visible. The project's environment
includes the ambient light, sky and colour grading. Patch 441 now starts that
track once per flight while preserving the player's presenter. See
[the native switch](notes/client_patch.md#3160-free-flight-in-a-pin-room-patch-441-2026-12-20).

`tools/check demorecord` passed under Unicorn. It compared the original
switch with the patched flight, including the emitter, clock, listener,
reference count, movement, return and a project without a track. The
combined run also covered the startup and playback cases above. This
check uses an effect stub. In-game validation and release remain open.

## 2026-12-29 — Protective Device battery stations

Built the client with six scene operands changed in the station setup and cleanup functions.
The models now target the game world throughout texture loading. See client_patch.md §3.161.
The reported matches in Cologne and School used the earlier build. In-game verification of the fix is pending.
## 2026-12-21 — Player, Research and battery points in the collision view

Implemented after revision 111, unreleased. Patch 156 now includes nearby
fixed points in `collision` and `collision fill`. The named filters
`spawns`, `research` and `batteries` cover the map. The overlay still
requires a live PIN match or a replay. It reads the camera player's rules
and the project's timed station links. Only vertices go to the renderer.
See [controls](notes/collision-view.md#fixed-locations) and
[native layouts](notes/client_patch.md#3112-the-console-command-collision).

Host tests under Nix passed all 23 `collision_view` cases.
`tools/check patches-crate` (3bb77945aa73) passed 1,082 overall with five
ignored. The existing cosine assertion in `vostok::metro_ammo` still failed
at −645°. Library Clippy passed with warnings denied. All-target Clippy
reported the existing `manual_is_multiple_of` in `shader_share.rs:254`.

The linked client passed `tools/check collision-view` (869a13912b98),
`executable-report-native` (f3b61465f0f3), `demorecord` (d761c00c0a6b)
and `spawn-clearance` (b193bedf4aeb).
Unicorn checked the three spawn groups, including a zero-radius point
and a linked checker, the additional team cylinder, an oriented box,
sphere and cylinder on one Research unit, distant battery drops and
inactive station links. It also checked the public-match gate and
the replay path. The stock spawn loader at 0x2F466B..0x2F4692 gave
150.264° for the map 61 spawn at (68.372, 19.127, 49.587). Its arrow
points along (−0.496, −0.868) in XZ. The live view recorded
(−0.506, −0.863) there.

Played locally under Wine. A temporary lobby driver created PIN rooms through
normal room requests with the revision 111 server data. On map 61 the
console reported 39 player spawns and 37 battery drops. On map 145 it
reported 43 player spawns, three Research units and zero battery drops.
Checked the named groups, `fill` and `demorecord` on both maps using a
`tools/test-build 111` exe (SHA-256
`a06e390ba153f92933c6d7e6b573aa1f9b8a0673cd8c5341c9fde27b8bad479b`).
After adding inactive stations the timed match on map 62 reported 39
player spawns and all 24 battery drops (SHA-256
`6e85caf51b9a4a49c8e26bfab5b0778d07dc1c2167ca8259ceb66bf1f294f12b`).
The final local build (SHA-256
`af098eda980a984b07ec237e8647513b74178b78129ef8a4005572c6b06c44dd`)
ran an 8v8 PIN match on map 117 with 15 bots. Switching from `players` to
`spawns fill` changed the count from 16 bodies to 43 fixed spawns. After
switching to `demorecord` and flying up, `where` reported feet at 19.110 m
and eye at 30.915 m. The `spawn` alias still reported all 43 points.
These runs checked commands, counts and camera movement through the logs.
Vertex positions and colours were checked in Unicorn. No visual inspection
or live replay playback.

## 2026-12-20 — Free camera in live PIN rooms

Implemented after revision 111. Patch 441 adds `demorecord` and `demo_record`
to the client. The permission comes from the same static options read as
`collision`. PIN rooms with and without bots qualify. Replays, open rooms
and regular matchmaking do not. Commands and Esc request the handoff.
After input dispatch the world's camera director transfers control between
the local player and the existing free camera. The character stays in play.
There is no new match input, world field or recording format. See
[controls](notes/rooms.md) and [the native sites](notes/client_patch.md#3160-free-flight-in-a-pin-room-patch-441-2026-12-20).

The linked exe passed `tools/check demorecord` (8e1459424500). Unicorn
ran the options and console, the director, input dispatch, release of a held
player action, six directions, speed modifiers, mouse look, `where` with
separate body and eye, Esc, the warmup handoff and teardown. Also passed
`executable-report-native` (8caf1eddd3f6), `camera-walls` (63a01f6044e4),
`collision-view` (e921b4f72d8c) and `hud-options` (e37d5a951fcf). The
HUD fixture now includes the flight commands, current mouse and reticle
controls and the offline mode lookup.

`patches-crate` (36c6e372f9f7) passed 1,080 tests including the new state
and permission cases, with five ignored and the existing `metro_ammo`
full-turn cosine failure. Library Clippy passed. All-target Clippy flagged
the existing `manual_is_multiple_of` in `shader_share.rs`. Two standalone
Unicorn checks failed identically with the revision 111 arena and this
build. `check_console_where_026g.py` misses the weapon-view log entry and
uses the old map ID field. `check_tab_cursor_026g.py` passes 36 keyboard
cases then reads unmapped memory in the HUD callback.

Played locally under Wine with the `tools/test-build 111` exe (SHA-256
`f2729c9d94bc2f7a0a16eb1d1ff62456aca9f57bd1e93c4465a306317f3d7352`).
A temporary lobby driver created PIN rooms through the normal room requests.
In an 8v8 on map 61 with 15 bots, countdown refused flight. After spawning,
`where` showed the eye climb from 20.609 to 87.278 m with the body fixed
at (68.372, 19.127, 49.587). Esc restored the original eye and direction,
then D moved the player 2.15 m. Also checked mouse look and forward flight,
Ctrl, Shift and `demo_record 1` / `demo_record 0`. On the same map with
one player and no bots, I checked the toggle, explicit on and off, Esc,
and flight while `collision` was on. At 120.716 m from the original eye
the player was still at spawn. The camera returned to the original eye
and direction. Both matches reported the test exe's hash. These were
local controls and log checks on a private display. Unreleased.
## 2026-12-21 — Render model movement, particle batches and animation tracks

Implemented on `perf/dense-client` after revision 111. The Rust mirror
uses local slot IDs and movement masks through insert, erase, move,
growth, sorting and frame end. It appends visible objects to the unused
part of the caller's fixed buffer and publishes its end once.
The native loops borrow actions and clip channels for one call. Loading
reuses the counts written by the channel builder. There is no new owner
of a managed resource or change to a world field.

Tested with `model-culling`, `particle-actions`, `particle-bounds`,
`animation-layers` and `animation-math`. The native fixture compared all
2,546 clips and 781,308 transforms with revision 111. In `patches-crate`
1,078 tests passed, five were ignored and the existing `metro_ammo`
cosine test failed at −645°. The remaining tests and library Clippy
passed separately. All-target Clippy stopped at the existing
`manual_is_multiple_of` in `shader_share.rs:254`.

Played locally on map 61, 6v6 with 11 bots, then left for the lobby.
The [diagnostic run](notes/performance-026g.md#model-movement) found no
differences in 20,000 queries or 973,032 movement flags. Across two
[replay pairs](notes/performance-026g.md#replay-check), each build
reproduced both sequences of 1,737 non-keyframe hashes. The 207 opening
ticks can differ by one uninitialised mode 2 statistics byte in either
build. A second 6v6 match exercised the revised buffer with diagnostics
off. The server accepted all 17 inputs. In two [paired CPU measurements](notes/performance-026g.md#paired-cpu-measurements)
building the 2,546 clips took 25.70–27.67% less CPU time, and the model
workload with 32 moves took 24.08–24.29% less. Unreleased.

## 2026-12-20 — Inspect and take a weapon at the shooting range

Implemented after revision 110. The range uses the lobby's weapon list and attachment
window. The native lobby mouse handler supplies spin, tilt and wheel input to both
views. Both use the same rotation and balance estimate from measured surfaces, part
placements and item weights. The desk prepares one inventory at a time, reuses models
when fittings change and returns input at frame end on Take. Only a host-approved
inventory transfers to the pickup code. Taking a dropped primary clears the desk choice.
The simulation change is marked for release. No world fields changed.

The Windows offline host can prepare range data ahead of time. A clean run on 20 test
archives and a one-archive update made identical 53,611,560-byte data. Preparation took
67.29 s and 26.17 s respectively. Repeating it took 0.52 s. The updater and offline
tests passed (`updater-replays` 6eceb265a758). The range works offline.

The native desk test (`range-desk` d6b6a000f21d) drove the game's input dispatch,
the lobby and chat hit tests, dragging, wheel, cursor release, preview replacement,
host approval, timeout, teardown and pickup of a bot's gun. All 30 lobby camera
checks passed. The host tests compare the
classic bench view with the original camera at 2560×1440, including viewport bounds
through a full turn at both tilt limits. The range sandbox, attachments and native
pickup checks passed, as did the range-desk and weapon-pickup crates. Client production Clippy passed. The
patches crate passed 1,077 tests with five ignored and one existing failure in
`vostok::metro_ammo::tests::sin_cos_matches_std_across_full_turns`.

Played locally. Match `0x01e63ba3` had a prepared host in 4.86 s, then loaded the map.
It switched two weapons and logged target drops. Actual pickup was tested in the
native fixture. Match `0x12c91a4d` made four switches. The later client loaded 759 mesh
measurements, reused three models for a one-model edit and requested gun 89 after
183 ms of play. The final shared mouse path followed that session and has native test
coverage only. No player release at this point. See [the desk](notes/shooting-range-desk.md)
and [range startup](notes/shooting-range.md#8a-the-local-host-srp_offline-range).

## 2026-12-19 — Rattle II while crouched

Implemented after revision 108. A passive Rattle now bypasses a bear trap for
its crouched holder with skill 543. The contact filter uses the existing
controller stance and the same eligible copies as quiet steps. Active Rattles
still protect Cascade recipients. No change to world fields. The simulation
change is recorded for the next release.

`tools/check rattle` (`81f9c31d9e9b`) exercised the native trap tick, a held
key before crouch takes effect, a missing skill or item, standing up over an
armed trap, a pursuer, cooldown, sprint and Cascade. `patches-crate`
(`344c173df4b6`) passed 1,047 tests with five ignored and passed Clippy.
`localization` (`d7d192e0a622`) and `localization-harness` (`9db59bf1381b`)
passed. No playtest or release yet.

## 2026-12-19 — Sponge exit and physics references

The revision 106 Research exit fault at `0x30949F` came from the last
sensor reference to a destroyed physics object. Its holder lacked space
for the allocator read by the final release. Patch 415 keeps the allocator
in a third word. It leaves the world's teardown order, reference counts
and saved records alone. See the [native trace](notes/client_patch.md#3154-physics-reference-lifetime).

On the revision 106 base, `tools/check sponge` reproduced the fault before
the fix. With the fix it passed (`4bc69b08ce2b`), covering all five
constructors and final release by the owner, sensor destructor or zone
deactivation. The stock control also faulted on late expiry at `0x3094F2`.

The merge with `release/next` at `0a1fc1be3e` passed `sponge`
(`81458715299e`), `zone-guards` (`92681195e972`), `executable-report-native`
(`31e81646ce37`) and `hook-entry` (`11546b3bd412`, 46,211 cases). Two active
Sponge II zones queued independently. The first deletion left one reference
and the second freed it once. `patches-crate` (`1d43dc65cafd`) passed
1,047 tests with five ignored and passed Clippy with warnings denied.
The local `tools/test-build 106` executable
has SHA-256 `54a90d604dd5700eab2f38496198013a92f31ad7f6c6d1c0ccebb3c65433840c`.

For an in-game check, leave Research while a Sponge cloud overlaps a body,
then rejoin. Repeat with two active Sponge II clouds. In-game verification
and release remain open.

## 2026-12-18 — Cascade with Rattle and Coil

Patch 109 takes the recipients at activation. A shared Rattle uses the
holder's power for steps and shots and the holder's Rattle II for bear
traps. Patch 59 asks Rust for the emitter's gains before handing the
sound proxy to the sound thread. Patch 94 allocates up to 20 simultaneous
Rattle glows. Coil computes one set of targets around the holder and
around living teammates within 6 m. The existing active record holds the
result. The pending replay row covers both changes. Sponge is unchanged.

- `artefact-wear` passed (`2744df62444c`). Unicorn covered the 6 m and
  10 m boundaries, overlap, no relays, recipient and carrier movement,
  the four-copy limit, wear, a Coil cutting a shared Rattle, late loads
  and rollback. All 90 round-trip cases over eight fixture worlds passed.
- `rattle` passed for point and first-person proxies, the real trap tick,
  the carrier's skill and expiry in place. The standalone medical test
  passed on all three kits, including the 20-instance pool exercise.
  `footsteps` (`9cbb48bc772a`) and `hook-entry` (`c7b97d1a7b34`) passed.
- `patches-crate` passed 1,047 tests with five ignored. `cargo:session`
  passed 649 and `cargo:web-server` passed 201 with three ignored.
  Clippy passed for all three. The runner left the Rattle, patches and
  web-server results uncached because other inputs changed during testing.
- `localization` (`f0f64601ef17`) and `localization-harness`
  (`fd82202bd93f`) passed for the updated Cascade tooltip.

No live release or playtest. In a local match, check a teammate's mist,
footsteps and shots after leaving the 6 m circle, then cross a trap during
Rattle II. For Coil, place a teammate 6 m ahead and a target 16 m ahead.
The server bots' hearing model still has no artefact state.

## 2026-12-18 — London deposits

Both London ports now use an ordinary Sponge pool alongside Onyx.
The map gives each anomaly its own three containers. The two pools share
neither a draw nor a search site. All six types in the existing Keeper
pool still have no containers.

The shared Sponge reader accepts spawning and ready (1 and 2) only as
unarmed copies. The world reader passes the owning anomaly's container
count through both walks of its records. A hidden copy of any type still
cannot spawn. Worn items are ineligible to spawn. The merge retains
the release branch's support for Coil on Radar, Rattle on Chemical Plant,
Sponge on School and the independent clouds of Sponge II. London adds no
new record fields. Bot telemetry resolves the item ID from the existing
dictionary. The map display uses the localized Sponge name.

On the London feature branch, host tests passed for Sponge (9) and the
validator (173 unit, 10 and 5
integration tests). The validator's Clippy step stopped in the existing
constant assertion at `hit_report.rs:263`. The client and server were
built locally. A v0.42 Free for All replay rendered a Sponge during
emergence. The earlier live garage run checked lift impacts and radiation
with the previous item mix.

Local match `0x3892d66e` on map 163 recorded an ordinary Sponge (copy 121)
spawning at 54.55 s, ready at 59.55 s, in the player's inventory at
114.60 s and in cloud state 8 at 119.60 s. At 259.70 s Sponge 123 and
Onyx 128 were ready together. The Onyx occupied global container 3 in a
core with three containers. The owning core's count establishes eligibility.
The map as a whole supplies the index range. Copies 0–119 remained in the
separate Keeper pool. All 34 observed spawning or ready Sponge records in
this match had zero wear and an unarmed tail. No live late join checked.
The session suite passed 642 cases and stopped on the existing retired
modifier fixture in `persist.rs:1408`. The match-server suite and corpus
checks remain incomplete. The owner asked to stop CPU-intensive testing.

The final local scene export covered all 29 London projects. The client
started at 2560×1440 fullscreen, 75 Hz. That build preceded integration
with `release/next`. The two-pool regression now reads the state and
activation time from the borrowed Sponge II records. The merged tree
has not been built, tested, played or released.

## 2026-12-18 — Rattle II and active mist

Skill 543 uses bit 19 of modifier 40. Patch 109 skips only a bear trap's
contact with the wearer of an active Rattle. It does so before entry and
closest-player selection (0x307A02). No new saved fields. The existing
`next` replay row includes the changed simulation. See [Rattle II](notes/rattle.md#rattle-ii).

The pack maker checked all 14 original inputs and produced `rattle@8`
(82 files, pack.json SHA-256
`7df25d84de2a9fc6b31e86a83e374e8775ab8a06c9b6a8a84818ebf71d3913b4`).
The emission rate is 65% of the former rate. The mist and point light are
cool grey for all Rattles.

- Ruffle `medical-skills` passed (`db5eb5ccfcd7`). Row V, column 1, locked
  at 16 points, open at 17 alongside Sponge II and either sharing skill.
- Unicorn `rattle` passed (`533c0fa00762`). The original trap tick and
  entry logic ran with supplied physics overlaps. Cases included a silent
  sprint, the placer's own trap, allied and enemy traps, simultaneous and
  later entrants, expiry in place, the passive and unskilled controls and
  a sensor with a different vtable. Pack checks covered both views and
  23 worn tiers. The last tier emits nothing with a particle limit of one.
- `patches-crate` passed (1,045 tests, five ignored, Clippy, `b2a026fe83ec`).
  `cargo:web-server` passed (200 tests, three ignored, Clippy). The runner
  skipped caching the latter because its inputs changed during the run.
  `localization` (`08234d00a70e`) and `content-edit` (`f45f8b5527fa`) passed.
  All checks ran one at a time on one low-priority core.

No local match, visual playtest or release. Check the visibility of both
views in play. The outstanding Sponge world checks below still apply
before merging the combined changes.

## 2026-12-18 — Sponge II

Skill 536 uses bit 18 of artefact modifier 40. The pull records the
current holder's skill. At impact, Sponge II releases the native weapon
reference and inventory slot and leaves the same registered item on the
ground for either team. The first cloud keeps the charge at release. The
next holder gets 70% of that charge. Both gas damage per tick and cloud
duration scale with charge, as does toxin recovery. Burst damage stays
the same. Pilgrim restores charge while a living player carries the item
in a passive slot. The next thrower needs their own Sponge II to leave it
behind again.

The client and server parse the armed bit, cloud mask and each independent
cloud with `sponge::record`. Older records omit the extension. The weapon
can already save an empty throw slot while the animation finishes. Replay
compatibility has a pending entry in `simulation_changes.tsv`.

Implementation started from `82c735a1fa`. Before per-tick damage scaling,
the client patch suite passed 1,045 tests with five ignored and Clippy
passed. The Pilgrim and quick-slot checks verified 49% → 70% → 100% and
the armed state. All 190 validator tests passed. Clippy stopped at the
existing constant assertion in `hit_report.rs:263`.

Sponge II moved to row V, column 4, directly below Coil II. The normal
four-column layout is unchanged. The single-core Ruffle check
`tools/dev tools/check medical-skills` passed (`b52fd24231ab`). It verified
the slot clears Cascade, locks at 16 points, opens at 17 and allows either
Resonance or Cascade alongside Sponge II.

After adding per-tick scaling, the single-core rerun of
`check_sponge_026g.py` with sponge@12 passed. It covered enemy Use at
impact, a competing pickup, rethrows with and without the skill, owner
credit, rollback and independent expiry at 15, 10.5 and 7.35 seconds.
After reloading the three overlapping clouds, the native receiver got
0.008, 0.0056 and 0.00392 damage from the same 0.008 input. Penetration
was unchanged. The final wiki and translation edits have not been retested.

The native world round trips passed with the earlier build. The server
recording check and local game build were stopped to reduce CPU use.
A local match with the new records and both corpus checks remain pending
before merge. No release.

## 2026-12-18 — Duplet feedback and MP-27M

Patch 417 now handles the MP-27M (item 108, `izh_27_lancaster`) as
well as the TOZ-34 and TOZ-66. All three have two shells, two modes
and two muzzle particle systems. `duplet.rs` identifies a pair by the
gun, place and shot time. The display also recognizes the full queue
if the effect plays inside the first `instant_fire` call. The shot
decision still uses the saved game state alone.

- `duplet-1.json` adds a second sound slot to the three guns in
  first and third person. It layers a second direct shot 2 ms later,
  keeping the shared bass, room and reflection mix. `tools/test-patch`
  built the HUD and sound edit over the barrel trial. The command
  `srp-game-data compare` matched both composites and three options files
  byte for byte in the local patch.
- The HUD's frame 2 shared the three-round drawing with frames 3 and
  4. `tools/check hud-rewrites` passed (bd185be04345), including
  the two-circle mark and restoring both single and burst artwork.
- [Patch 417](notes/client_patch.md#3155-double-barrel-duplet-patch-417-2026-12-18)
  passed `tools/check duplet` for all three item IDs (28c5924079e7).
  It compared the linked selector, pellet calls, recoil, wear and clip
  end with the original callback. Renderer stubs checked both muzzle effects,
  the TOZ-66 hammer and trigger matrices and the unchanged source pose.
  The check covers both the immediate effect before the recoil update
  and a delayed effect, suppressed callbacks, halfway and full trigger
  travel, last-shell audio, old events and one-slot data. The four
  trigger and hammer curves end at the original empty idle pose.
- `tools/check patches-crate` passed (62ddd3c15bc4). The i686 tests had
  1044 passes, five ignored and no failures. Clippy passed with warnings
  denied.
- In the local movement and barrel-fire build (SHA-256
  `0173ad2713d901129722ee3af4e381acb520414795c6aefd3787878eaf26851c`)
  a scripted School replay used the MP-27M then the TOZ-66. At 3400,
  4500, 9000, 15800, 19600 and 20300 ms the client logged 1, 1, 2, 2,
  1, 1 shells and selected sound slots 0, 0, 1, 1, 0, 0. The second
  input fired the last shell in mode 2. `SKHID_SHOT_SOUND_LOG` recorded
  one third-person sound callback per input. The replay was muted.
- A local trace of the renderer calls recorded two distinct particle
  systems on each pair, 31.801 mm apart vertically on the MP-27M and
  23.600 mm apart horizontally on the TOZ-66, with 41 and 11 subsequent
  updates per system respectively. Both TOZ-66 duplet draws submitted
  the two hammer angles and two trigger angles of the empty pose.
  The trace is specific to the local build.
- On 2026-12-19 the owner played the one-client local trial and
  approved the duplet for merge. The match server recorded the same
  executable hash as the replay. The movement and sprint experiments
  in that local build are separate. Multiplayer remains untested.
- After rebasing #4254 on revision 107, `tools/check duplet`
  (1f40a0db08c3), `tools/check second-sights` (493ce63f99e1) and
  `tools/check content-edit` (67b202f81c41) passed. The new editor
  reproduced all five sound and weapon files from the playtest.
  Unreleased.

## 2026-12-18 — First TOZ double-barrel fire mode trial

The first trial of patch 417 gave the TOZ-34 and TOZ-66 a [duplet](notes/weapon_fire.md#duplet)
on the second position of the existing selector. The default stays single.
The release 106 data has two modes on both items (16 and 17), fire
states 305 and 312 respectively, and ten pellets per buckshot shell or
one per slug. The IZh-27 was a control in this trial.

- `duplet.rs` chooses the guns by item ID. The Vostok wrapper owns the
  one queue write and the jump back to the original call. The game
  runs both shells through dispersion, recoil and wear. No new fields
  or content. The new simulation timing is in `simulation_changes.tsv`.
- `tools/check duplet` passed (1c2c4c53a47b) against the original
  callback in the linked image. Both TOZs produced two pellet groups
  with one event time, two kicks and two charges of wear. The rig also
  checks the separate clip-end paths, trigger held and released, a
  single remaining shell, empty and duplicate events, and the Lancaster.
- `tools/check patches-crate` passed (df9bb965fa92). The i686 patches
  crate had 1044 tests pass, five ignored and no failures. Clippy passed
  with warnings denied.
- Built the isolated client with `tools/test-build 106 … exe`. A separate
  local build added the same hook to the movement and barrel-fire
  trial (SHA-256 `d855cfa540be6cec057d91ea122b47641f09efa7341f005707e45e1db340e9ae`).
  A scripted School replay in that client logged one TOZ-34 shot at
  3400 ms, one with the last shell in duplet mode at 4500 ms, then two
  at 9000 ms after reload. After switching weapons the TOZ-66 logged
  two at 15800 ms, then singles at 19600 and 20300 ms after switching
  back to single fire. Each pair shared the muzzle transform before
  spread and had one sound cue. The replay produced no world dumps.
  The timing evidence comes from `SKHID_SHOT_LOG` and
  `SKHID_SHOT_SOUND_LOG`. The same build launched locally with one client
  and its server. In play the owner reported that the duplet looked
  and sounded like a single, only the left TOZ-66 hammer fell and the
  icon showed three rounds. This trial was superseded and unreleased.

## 2026-12-18 — Faction Wars voting cards

The room deals a `Matchup` on each Faction Wars card and keeps it in
`twist::Played` through launch. The movie reads two optional faction IDs at
the end of the card row. The match registry chooses kits at the final
roster's level and preserves the advertised sides. Solo Player vs Bots
keeps its existing draw. Match options and saved world formats are unchanged.

I checked the local lobby movie's symbol 767 and the embedded pictures on
frames 2–5. They are Scavengers, Black Market, Renaissance and Border in
that order. All four frames share the same 56 × 61 bounds. Added tests
for both team orders across equipment levels, mixed and private ballots,
the bot vote's wire fields, late joins and the movie's actual emblem frames.
`tools/dev tools/check ffa-ui` passed (3d303e3b7b4a). The Ruffle harness
checked both rows, the four emblem frames and their bounds, with the
translated layouts at 1280 × 720 and 1920 × 1080. The first run exposed a
zero global scale in the lightweight fixture without a stage. It now checks
the clips in card coordinates. No game playtest or release yet.

For the in-game check, compare both cards before and after a player joins.
Vote for one and verify its two factions on Tab. Repeat on the other row,
then in a private room. Check that the map name and vote count remain clear.

## 2026-12-17 — Weapon parts on the original gun (#4190)

The account owns parts as upgrades in slots 7–13. The lobby and match
descriptors carry their weapon-specific modifiers after the real rolls.
One item has room for five parts and three rolls. The server checks its
tables at startup and rejects unknown, wrong-gun or repeated part slots.
The existing profile and uploaded world layouts stay unchanged. The change
to match calculation has an entry in `simulation_changes.tsv`.

Removed the 353 generated items and separate AK-74 and RPD variants. Older
IDs remain in the conversion data. Login reuses owned attachments and grants
missing ones once. The historical PPSh Drum also becomes the PPSh with its
drum attached. History, presets and reports use the same gun identity.

- Native checks passed for `upgrade-preview`, `native-weapon-kit`, `weapon-table`
  and `lobby-dress`. The preview test changes parts twice while keeping the
  same item, decal, rolls and defect. The movie tests include all 16 AK-74
  selections, the RPD and the PPSh.
- `reload-commit` checked native serialization, lookup and replacement of
  all ten reload paths. `second-sights` and `weapon-pickup` exercised the
  paired magazine through reload, interrupted play, transfer and restore.
  [Magazine reloads](notes/magazine-reload.md) gives the measured timings.
- Account, ownership, sale, preset and history tests passed. The history
  fixture merges both old drum IDs into one weapon without double-counting
  a match.
- The composed game data supplied 90 valid gun and part pairings on 32
  guns. `session/examples/check-weapon-forms.rs` tested 2,536 single-module
  pairings and 90 combinations. All 18 conflicts left the
  previous loadout intact. The same test converted 369 retired IDs, then
  serialized and read back every weapon in a match profile. Two tested
  selections filled all eight rows. The pre-v101 Drum also converted to
  the PPSh with its 71-round magazine. Measured hand tracks matched the
  drum and both AK-74 reload banks.
- The combined branch passed `content-edit`, `patches-crate` (1,044 tests,
  five ignored), `reticle`, `reticle-steppers`, `cargo:survarium` and
  `cargo:session`. The fitted reload clip prediction passed the focused
  gun tests (20 passed, two ignored). The full match-server test run was
  interrupted after its concurrent grid builds saturated the host.
  Production Clippy passed. All-target Clippy reported twelve pre-existing
  issues in other bot test files. All 188 validator tests passed before
  Clippy reported the existing constant assertion in `hit_report.rs:263`.
  The synthetic `release-scripts` test still lacks three maps required by
  `MEMORY_KNOWN`. The real content build passed its memory and stats checks.

- `message-check` and `weapon-part-stats` passed. With the sound pack fix
  from #4221, the quick build of `845e01c0be` checked 144,691 files for
  type changes, passed the stats and memory checks and produced game data
  with SHA-256 `922eb88e987c1d88b9def54a62201074c21f5afaedc9600c76c0c5e029d6dcbe`.
  Repeating the in-memory account exercise against that data gave the
  same results for all 369 conversions and all 2,626 attachment cases.
- `world-check` (`8ed0cee460ff`) failed on the 66 available local recordings.
  It accepted 1,313 worlds, refused 814 (722 marked revision 97 and 92
  marked 100) and could not check 288 marked 98–100. All 668 worlds
  marked 101 or later passed. No live corpus was present. Affected examples
  include map spawn counts and animation clip tables. The comparison with
  main and `world-drift` were stopped at the owner's request to free CPU.
  `scope-preservation` also remains unverified. Compare the failures against
  main before attributing them to a particular change. No world validation
  rules were relaxed.

The next play check is to fit, remove and swap the two special magazines,
watch both reloads, drop the weapons and collect them on a second client.
Check the hands, the moment rounds become available, the preview and the
inventory after reconnecting. No interactive playtest or release.

## 2026-12-17 — Locating a birth by sound (#4218)

The four stereo recordings had positional panning enabled. The mixer
kept a minimum gain of 0.25 on both channels and the stereo image varied
within each recording. The private `artefact-sense-mono@2` pack
mixes each take to one channel and rebuilds its RMS cache. Only skill 503
uses the new samples. The stock birth, #4204 queue and 75 m falloff remain
unchanged. See [the recipe](notes/artefact-skills.md#locating-a-birth-by-sound-4218).

- `tools/check artefact-sense-native` passed (`cdca9db62c96`). The game
  sent a point request for each of the four hooks, including a delayed
  request. Unicorn ran the native pan, room hook and voice bridge up to
  the XAudio2 device call. At 10, 37, 55 and 74 m, turning from right
  to left changed the gains from (0, 1) to (1, 0). The `force_mono` flag
  preserved the rightward pan. At 45 degrees right the gains were
  (0.383, 0.924). The native low-pass coefficient was 1 ahead and 0.798
  behind.
- The combined build refused version 1 of the pack because the playback
  options came from a later edit. Version 2 includes all four `.raw_options`
  companions. They match the old edited settings byte for byte. Only
  the collections, composite, SPL and particle copies remain in the edit.
  `content-edit` and `pack-sources` passed with these inputs.
  Regeneration reproduced the pack byte for byte. All four takes kept
  their sample counts and independent RMS calculations agreed within
  0.00000015.

The device and proxy allocation were fixtures. Listen in a match on
both sides of a single birth, including across rooms. No play or release.

## 2026-12-17 — Sense of Nature sound (#4204)

Revision 101 discarded a birth while the composite sound loaded. In the new
Unicorn fixture, a skilled player's birth 50 ms before the next ready frame
never reached play_sound (`9fd98641c450`). Patch 111 now retains recent points
and clears them on death, skill loss and scene exit. The world supplies the
point sound directly. The skill's v101 distance curve also dropped below the
engine's voice threshold before the advertised range. The retuned edit list
keeps 0.16 gain at 74 m and zero at 75 m.

- `tools/check patches-crate` passed (1,044 tests, five ignored, Clippy clean,
  `e3c899ee115c`).
- `tools/check artefact-sense-native` passed (`a04b4bf52cb1`). The delayed birth
  played once at its own position. All four sites passed and no sound was
  requested of the mixer for Gifts alone, a dead player or no local player.
- `tools/check content-edit` passed (`46440dfc8833`). Applying the edit in
  memory to the mounted stock sources reported 19 files and no unexpected changes.

The fixture intercepts play_sound before the mixer. Listen in a match at
25, 55, 74 and 76 m with and without skill 503. No listening test or release.

## 2026-12-17 — Gifts of Nature every eight seconds (#4205)

Changed patch 111's local pulse period from 6000 to 8000 ms and updated all
12 skill descriptions. The particles, skill bit and match simulation are
unchanged. The pulse test covers 7999, 8000, 15999 and 16000 ms and a reset
to the next match's first period.

On the combined tree based on `8505ed516e`, `tools/check patches-crate`
passed (1042 passed, 5 ignored, Clippy clean, `6cf2fc7a4999`), as did
`localization` (`a992deb1380b`) and `localization-harness` (`2515cec4dc19`).
The broad `tools/check` run stopped early after `weapon-death` failed at
`ON_PLAYER_DEATH` with `UC_ERR_READ_UNMAPPED` (log `847a83306ac5`, also
seen before these changes in `88e657cf7411`).

No playtest or release. Check successive flashes on a waiting artefact
with skill 514 active in a live match, then pick it up and check that
the next pulse leaves its empty container dark.

## 2026-12-17 — Faction Wars: the factions on the Tab list

The owner: "icon for your team is your faction + name and icon for enemy team
above their names left bound is their faction name + icon". The match's
options now carry the draw's two factions, team 0's and team 1's, in the
Faction Wars entry (`{2, 3, 2, a, b}`; `{2, 1, 2}` still reads, without them),
from `faction_wars::Teams` through `MatchOptions::factions`; srp-validate's
clients' check takes two different factions of 1 to 4. Patch 65
(`blackout.rs`) gives them to the hud (`root.srp_faction_wars_teams`) after
`force_interface_hidden`, and the hud heads each column of the Tab list with
its team's emblem and name ([faction-wars.md](notes/faction-wars.md),
"Interface and data"). The centred "Your faction" on Tab (#4181) is gone.

**Implemented only.** By the owner's word for this change nothing was built,
compiled or run: no cargo build or test, no movie build, no Ruffle, no game.

## 2026-12-17 — The artefact quick slot's one number

The owner on revision 100: "artefact opwer display is broken right now"; on
PR #4161's first version (12-16: power from wear in tenths plus a blue bar for
the progress to the next use): "it should still be one number", "just properly
displayed one". The bar, its sixth argument and the tenths were dropped; the
HUD movie is main's again.

The defect on main: the climb since 12-12 was the restoration's line, anchored
to the game clock's instants, not to the use. With the whole Pilgrim set and
the Artifact-master an Onyx used once showed `115% -> 109%` (or `115% -> 115%`
just before an instant) while it worked at 103.5%; a deep copy stood still up
to P - step (148 s at 5 spent, 80 %); pressed mid-climb it showed the climb's
value while it fired with a step less. Now ([artefacts.md](notes/artefacts.md),
Restoration, "What the player sees"): the number is the power its effects
have, the count and power it fires with while active, and for a restoring
copy a climb from that power, first seen, to the next use's power at that
use's instant (`Restoration::next_use`, the per-slot state of
`consumable_activity`). Match effects, restoration timing, wear and saves are
unchanged.

**Tested, not played, not released.** The patches crate's tests of
`artefact_skills` and `consumable_activity` and its Clippy passed;
`tools/check quick-slot-activity` (Unicorn at the native callback: Pilgrim set
and Artifact-master, 1035000 to 1149999 millionths over 125 s, 1150000 when
the use is back, the count before the press while active) and
`quick-slot-activity-hud` (Ruffle: `115% -> 92%` at the cooldown, `104%`
pressed mid-climb, `104% -> 93%`) passed. Ruffle with main's movie and main's
exe values showed the defect above; with this exe's, `115% -> 104%`, `104%`,
`104% -> 93%`. Ships with the exe only.

## 2026-12-17 — Faction Wars on main after revision 100

Merged main `6ad6f8d32c` into `feat/faction-wars-sets`. #4101 took ids
719–723 for five more Blackout maps, so the unreleased Faction Wars rows of
`ids.tsv` and `faction-wars-maps-1.json` were made again by
`make.py --faction-wars` from the live dictionary and Blackout configs
(base 96 with patches 97–100): 44 maps, ids 724–767.

**Built, not played.** `tools/test-build 101 --shared --slow` made the exe,
the debug server and the quick content (patch 101, server data SHA-256
`3211e5d4172361c77610f4778d4d055bc4c2149544de11b16a3f79c1f64e997b`).
The local server started on it, offered 144 of 144 bot choices and served
`/wiki/faction-wars` with 8, 5 and 6 draws (32, 20 and 24 kit cards) for
levels 1, 2 and 3, the same pairings as on 12-16. No check or test run, no
client started, no match played, not released.

The content build needed the two fixes of `fix/compare-streams-files`
(merged here): `srp-game-data compare` held every made file in memory, and
configs that drop rows retire counted as match changes.

The same day, on the owner's reading of the wiki page, the draw became
[six matchups a level](notes/faction-wars.md#the-draw): every two factions
meet, one pair of uniforms a faction and level, no exoskeletons, three
medkits, a Support container, the owner's guns for a matchup as rows of
`rooms.tsv`, and the faction named on Tab. Built again (quick content and
server) and served by the local wiki; the draw module's four tests passed
on the built data. Still no match played.

## 2026-12-16 — School and Chemical Plant v0.21 bot choices

The [bot map list](notes/player_bots.md#shared-bot-maps) adds 18 choices
on the existing 0.26 files. The lobby requests 255 rows for the 108 choices
and header. The five missing Blackout configs copy each weather's Batteries
config. Ship the server, lobby movie and content together.

Compared the 12 project pairs offline on base 96 with patches 97–99.
The initial server compiled before the v0.11 Chemical Plant merge. The
launcher timed out before opening a client. No combined build, playtest
or release. The release-data checks cover the 18 lobby choices, shared
file availability and map differences. Verify both ports in play, including
rain, battery pickup and the return to each base.

## 2026-12-16 — Faction Wars kits, bots and wiki

Local branch `feat/faction-wars-sets` on `88664ca051`. [Mode 21](notes/faction-wars.md)
issues Attack and Support profiles to players and bots. Each role matches
the opposing primary by category and original grade. The wiki renders
the same profiles before personal skills.

Built the combined local quick patch and server data. Database SHA-256
`1d5f0c6976fa689aa2e99e5c09939d20286b3864a67c9933dfefacc911e92bcf`.
The mounted-data draw and ballot checks passed. The scoped match and lobby
runs passed 8 and 41 tests respectively, with three lobby tests ignored.
The native Blackout check passed before the role labels. Both UI harnesses
passed with the labels. The web check reported unused translations for
Attack and Support. Changed both calls to literal translation keys and
built the server. No rerun after the owner asked to skip further tests.

The local server offered 120 of 120 bot choices. Its wiki returned 32,
20 and 24 kit cards for levels 1, 2 and 3. Started one client. No completed
match verified and no deployment of this mode. Before combining with
#4101 regenerate the map edits and IDs. That change uses 719–723 for
five additional Blackout maps.

## 2026-12-16 — Chemical Plant v0.11

[Chemical Plant](notes/chemical-v011.md) uses the v0.11 renderer for day,
evening and rain. It has 24 choices across eight modes. The five team
modes extend both spawn areas into the side buildings. The bot pool
uses two day layouts for nine of the choices. The older Vostok level 13
entries are retired. The existing map and world formats still apply.

The combined server and quick content built on `8fbcd50401`. All 60 bot
exports matched the preview byte for byte. The two ignored lobby tests
passed separately with the matching database and exports. They covered
90 choices, 24 independent layouts, four complete ballots, the loss of
six or three choices if a day file is missing, and 36 weather pairs.

Passed content-edit, lamp-authoring, localization, ffa-maps, ffa-ui
(30 Team Deathmatch rows), vostok-anomalies, bot-map-keys and
cargo:lobby-server (351 unit tests, six ignored, one doc test).
Session Clippy passed. The session suite passed 655 tests and failed
the existing starter-kit reload case on item 44, modification 1374.

Both day layouts passed grid, sight and tactics readback. All 52 starts
on each layout have paths to both new buildings. The eight new starts
have two-way paths, as do the 35 objective locations on the Batteries
layout. Bots can leave the original upper starts 8–18 but cannot get
back to them from the other team's side. The private file check verified
99 entries and all 24 sets of filenames against the combined database.
An isolated server accepted all 24 Chemical Plant choices and offered
the nine bot choices with just the two day files and their prebuilds.
The ten changed files passed SHA-256 verification in private staging.
No native bot match, release or change to the running game server.

## 2026-12-16 — Protective device: Faction Wars

Implemented on `feat/faction-wars` over `4b4dfa53e2`.
[Mode 21](notes/faction-wars.md) keeps Blackout's rules and supplies three
class- and level-matched kits per faction. The draw stays with the match.
The countdown and kit tabs name the player's faction. Match and replay
options select the stricter marker policy with tag 2, value 2. Saved
worlds and simulation are unchanged.

`cargo:survarium` passed with 631 library tests and 18 ignored.
The separate `all_live_pairings` test passed on revision 98 server data
SHA-256 `25f0e52e617aa7a4bb0c9f855781602e9f1d8c739cf6644812f3fef5a9d67a51`.
It checked both directions of 12 low, 3 middle and 5 high uniform pairings.
A matched pistol kit fills a missing third slot for the low-band Army
and Fringe draw. The live test checks that AKM and SKS appear opposite
each other. [Kit tables](notes/faction-wars-kits.md) record the draw.
That data predates the new maps. The test archive exercised 24 map variants.
The full match test run was stopped for thread load. A two-thread run of
the registry unit and bot objective modules passed all 19 tests, including
the late-join group. The 185 validator tests, `cargo:web-server`,
`content-edit`, `patches-crate`, `blackout-native` and `blackout-ui` passed.
The `ffa-ui` check passed after shortening the mode name on grid cards.
Ruffle checked the selected card at 1280×720 and 1920×1080 across all
12 languages.

The session test run still lacks modification 1374. Three lobby preset
tests expect level 5. The localization audit flags the existing
`st_srp_form_` prefix in InventoryList. Strict Clippy reports existing
findings in hit_report, rewards tests, the room list and bots.
No combined content build, playtest, deployment or release.

## 2026-12-16 — AK-74 stock and attachment scrolling

The [sixteen AK-74 models](notes/weapons-stk2.md) accept an independent
stock in slot 10. The player tried the stock build (private local 103)
with the new shop icon and four timing rows. The later scrollbar animation
was checked in Ruffle (`weapon-kit`, `cc6ba8c0ffc3`). It has no in-game
confirmation yet. No release.

The combined tree on `3ead2f4992` keeps main's patch 397 for both weapon
slots. The replay list has one pending row for both sets of changes.
`patches-crate` passed 980 tests with five ignored and Clippy clean.
`second-sights` (`826dbeac6c76`), `upgrade-preview` (`81d19aacaa81`)
and `lobby-inventory-native` (`afba0a61a856`) passed. The session run
passed 655 tests including all replay tests. Both this tree
(`6f09c00cda31`) and clean main (`c60c04aa71b5`) failed the same starter
account reload because item 44 cannot roll modification 1374.

## 2026-12-16 — Reticles on the local character during warmup

The local third-person draw resolves both fitted copies with the same
logic as first person. It has separate world models, including while a
load is pending. Changing cameras retires the previous marks even when
the game keeps drawing the weapon throughout. Editing stays in first person.

Passed `tools/check patches-crate` (54207256ce8d, 976 passed, five
ignored, Clippy clean) and `reticle` (39b1774a63fb). Unicorn exercised
the saved colour, scale, two transforms, both camera transitions, a late
callback for the second sight, hide and two lobby returns. The test stubs
the renderer. The local revision 99 test build in
`private/reticle-orbit-rev99` has SHA-256
`1f52ed5a9e31a5aa59ab397624f7c990655c7de1422bd102794a4d54aefd03e7`.
The orbit and disconnect still need a live match. No release.

## 2026-12-16 — Pilgrim, Onyx and the level cap

The full Pilgrim set adds 15% to effective power, including the HUD.
Onyx at ordinary full charge reduces both incoming damage and piercing
by 65%. The existing modifier slot carries the set bonus. No world fields
changed. Added a pending simulation change for replay compatibility.

Passed `tools/check` for artefact-wear (including the world round trip),
srp-modifiers, quick-slot-activity, quick-slot-activity-hud, set-bonuses
(6255c6e92815, installed FFDec), content-edit, localization,
cargo:srp-modifier-kinds and patches-crate (976 passed, five ignored).
cargo:survarium passed after adding the item-card order (442d2975c2af).
The local executable through these changes has SHA-256
`75efcf249c83c32ee2a886641bcbd7e02b4ffd5f43cbed3f294ea8fd718f1c88`.

The five new levels passed lobby-prediction, skill-builds and
cargo:web-server. For session, 655 tests passed and Clippy was clean.
`an_account_loaded_from_the_file_is_not_given_the_starter_kit_again`
still fails on missing modification 1374 in the sample data, as in the
December 6 log cargo_session-eb6fa1457ddc. No full resource build,
live play or release.

## 2026-12-16 — Two matching disconnect reports

The third revision 99 dump prompted a recheck of both downloaded dumps.
In both the failing node's sole member was the submitted reticle, confirmed
by model identity even though the resource name was unavailable.
[Addresses and tree links](notes/reticle-choice.md#the-drawing-as-built-srp).
Both reports predate the isolated model caches. Neither tested the fix.

## 2026-12-16 — One medkit per press

The group binding now uses the native Down event. Holding and releasing
leave the next ready type alone. Individual item keys and Next Artifact
keep their existing behaviour. Passed item-hotkeys (b23f5d466853) and
patches-crate (6b1922f0ada5, 975 passed, five ignored, Clippy clean).
No live play or release.

## 2026-12-16 — Previous reticle binding

Added action 61h with default kNEXT (Page Down), wrapping backwards.
Passed `tools/check` for item-hotkeys (f97cd3be6457), localization
(3bf4d8f0219d), patches-crate (94282ce57797, 975 passed, five ignored,
Clippy clean), reticle (00b0225627c6) and key-prompts (661ec796dbcf).
The last two ran serially after concurrent Rust archives collided.
No live play or release. Check both bound names in the editor in game.

## 2026-12-16 — Reticle scene ownership

Separated the lobby and match model caches after a revision 99 disconnect
left duplicate entries for a single reticle in the lobby scene. The second
report also shows a broken model tree, with no identifiable resource name.
The renderer and simulation are unchanged.

Passed `tools/check reticle` (26b234463803, Unicorn, two match visits
while the lobby retained its mark) and `tools/check patches-crate`
(10cd3cb252c1, 975 passed, five ignored, Clippy clean). No live game
or release. Still to verify in play with the same mark in both scenes.

## 2026-12-16 — Ammo choice when equipping a weapon

Patch 397 changes [the automatic lobby choice](notes/equipment-levels.md#changing-levels-with-ammo)
at both comparisons in `process_default_relocate_item`. The client uses
the active kit after the weapon move. Manual choices, purchases, bag
allocation and the network format are unchanged.

`tools/check lobby-inventory-native` reproduced the report on the
unmodified selection path (`9a68ed43eaa0`). A level 2 weapon in a level
3 kit picked the level 2 stack while a compatible level 3 stack was
available. The patched scan picked level 3. The final run
(`4f5a6f8c4e49`) covered both slots, shared stacks, inventory order,
insufficient quantities, fallback, alternate kits, outgoing slots and
empty pockets. The harness runs the real scan with synthetic inventory
and stubbed config values. `tools/check patches-crate` (`869c00cb484c`)
passed Clippy and 975 tests with five ignored.

Local executable built. No live play or release. Check the paper doll
after equipping the same item in level 2 and level 3 kits, then confirm
that a manual choice persists when the ammo dialog closes.

## 2026-12-16 — AK-74 tap timing

The [eight AK-74 configurations](notes/weapons-stk2.md) start at 0.24×.
Upward recoil rises by 0.30 per shot and reaches 1.44× on shot five.
The shared simulation checked 30 consecutive shots. A 199 ms gap kept
the streak and gaps of 200 ms and 250 ms restarted it. The mounted
config and server-data checks passed for all eight forms. The local
overlay changes only these eight files. No release.

## 2026-12-16 — AK-74 shop attachments and paired reloads

[Implementation and local checks](notes/weapons-stk2.md). The four parts
use the usual upgrade requests and their own filter. The AK-74 has eight
model combinations and the RPD has two. Each has a separate bipod.
The paired magazine uses four hand takes and two item tracks. A commit
sets the next turn. The quick exchange now spans frames 12 to 40 and
the spare changes sides. The pose follows the drop and pickup.
The shared sight and pickup decoders handle those records. Patch 397
chooses default ammo for the kit being equipped in either slot.

* `patches-crate` passed (955 tests, five ignored, Clippy clean).
  `second-sights` exercised all four takes, cancellation, posture changes,
  the pose after commit on all four paired models and the reload's own
  animation. `reload-commit`
  and `ffa-native` passed including the world round trips.
  `check_weapon_pickup_026g.py` loaded a second-magazine drop and followed it through
  the picker's pending switch restored from a save, death and another pickup.
  The validator's 185 tests passed. Its test Clippy still flags the constant
  assertion at `hit_report.rs:263`.
* `world-check` accepted 477 of 671 local uploads including all 52 from
  both earlier Tactical matches. The 194 rel97 uploads in five recordings
  still fail at the game object parser. No live corpus was present.
  `world-drift` found agreement on 671 uploads and their mutated copies
  across all 20 chunks.
  The new server checker accepted all 159 worlds from the four Tactical
  matches including 102 from the latest recording, `0x0e702fc8`.
* `cargo:survarium`, `cargo:weapon-modules`, `cargo:second-sight`,
  `cargo:weapon-pickup`, `weapon-kit`, `localization`, `weapon-modules-fits`,
  `weapon-iron-sights`, `weapon-modules-table`, `weapon-decal-uv` and
  `content-edit` passed. The session fixture still lacks modification 1374
  and three lobby preset tests still expect level 5.
* The mounted local build matched 166 animation pairs and decoded 556
  sounds. The model scan sampled 364 frames of paired reloads. On all four
  paired models the incoming shell matches the previous one's position
  within 0.01 mm, with the spare over 85 mm from its old position.
  The in-memory account bought all four parts for 6,000 silver each. All
  thirteen model changes passed both ways with two kits, 36 AK-74 or 27
  RPD attachments individually and three together. Selling the fitted part
  restored the previous model.
* The first client with the new preview crashed at 0x1F00D4 on a magazine
  removal. Its tracked assembly binary still passed three arguments, so
  the dictionary lookup received the scratch record. The upgraded
  `upgrade-preview` check reproduced it on the stale binary. With the
  rebuilt section it passed all install and removal cases and the ammo
  defaults, including descending levels, short stacks and reversed order.
  `lobby-dress` passed. The Ruffle test (`ca941276c333`) checked all six
  slots at the original scale, the footer strip and rule, Confirm at y=881
  in the 922 px frame and the return to 568 px on armour.
* The corrected client (`4d12b8ee932d`) was played in local match
  `0x4072775b` with the long paired AK-74. The updated client
  (`a663285102c7`) was played with both bipods fitted and the AK-74
  equipped. The log shows item 2304 drawn, dropped at death and picked
  back up after respawn. The saved RPD was 2300.
* The next test client (`f13325a371f0`) uses the recessed top, glove
  clearance and 2048 px materials. The native `second-sights` test
  (`4e9ba3d86372`) covers all four paired builds including 12/30 to 30/12,
  cancellation at 0/12, the return to 12/0 and an empty swap to 30/0.
  `check_weapon_pickup_026g.py` passed the three non-default states
  through a saved pending switch and a second death. The player tested
  this build in match `0x5b1a91df` and reported that `10/12` became `22/0`.
* With main at `60476126f5`, the shared recoil simulation verified all
  30 multipliers, including 0.72 at shot 1 and 1.44 at shots 13 through 30.
  A 299 ms gap kept the maximum and a 300 ms gap restarted the curve.
  The paired test reproduced `22/0` on the previous executable. On the
  rebuilt client the same callbacks gave `12/10` and then `10/12` on
  all four paired models, even with repeated seat and end callbacks.
  Client `957a72659164` passed 1,711 partial exchanges in model 2304,
  including end-only loads. Restoring immediately before or after
  the return still ended at `12/10` (`second-sights`, `8775a2752f9d`).
  `patches-crate` passed 979 tests with five ignored and Clippy clean.
  `second-sights`, `reload-commit`, `recoil`,
  `upgrade-preview`, `lobby-dress`, `reticle` and the pickup script passed.
  The new module pack includes the same reticle options as `409b160ac6`.
* The integrated tree initially combined the balance and AK-74 replay
  entries. After main recorded the balance at revision 99 (`10536b7eb3`),
  only the AK-74 entry remains pending. The replay tests and
  `cargo:lobby-server` now pass. The session run passed 655 tests and
  failed the existing account fixture for missing modification 1374.
  All 185 validator tests passed. Clippy still flags `hit_report.rs:263`.
* Local quick build `3c3b94f693` (server data `f69c52f7bd17`) passed
  the mounted checks and all 13 profile transitions. The two shells
  matched at the seat to 0.001 mm on all four models. Client
  `957a72659164` launched with 2304 and 2300 fitted. This is a private
  test build from before the release record. The AK-74 did not ship in 99.
  The combined tree built a byte-identical client and a new test server.
  The isolated setup launched both builds, most recently the server
  with the separate pending entry and client `957a72659164`.
  The server checker read all 2,196 uploads against this build. All 188
  in five Tactical matches passed, including 29 in `0x5b1a91df`.
  All 722 refusals were from `local-clients-rel97`. No live recordings
  were present. Using the completed quick build after the earlier
  manifest errors, all eight native drift chunks agreed with the host
  on all 2,196 worlds and their mutated copies (39,528 verdicts).
  The new partial exchange has native test coverage.
  A two-client handoff still needs a play test.

## 2026-12-16 — Reticle texture on first use

The reported blurry cross cleared after cycling through the patterns
back to the same one. All use [one atlas](notes/reticle-choice.md#the-drawing-as-built-srp).
Patch 396 now uses forward_default's resident texture settings for that
material. A low initial resolution could explain the symptom. The game
log does not record which mips were resident in the pictured frame.

`tools/check forward-effects` first showed both samplers requesting five
mips (`7a68766603f1`). The fixed build passed (`3853f4ed06bd`). The game's
DDS selector with zero quality bias returned 64×64 at five mips and
2048×2048 at ten. Mixed textures and a similar name kept the original
requests. `tools/check reticle` passed (`fc70ac9b5598`).
`tools/check patches-crate` passed Clippy and 974 tests with five ignored
(`b92a1b35ace3`, uncached because the Python check changed during the run).

Local executable built. No GPU or in-game verification and no release.
Check the cross on the first draw after entering a match, then cycle
back to it and compare at the same size and brightness.

## 2026-12-16 — Reticle settings on painted weapons

Some weapon paints change `srp_gun` while the profile still names the base
weapon. Using the model key for the profile check lost the fitted scope
and its input target. The [drawing code](notes/reticle-choice.md#sharing-a-mark-during-a-match)
now checks the inventory entry for the lobby character, first-person draw
and publishing a spawned weapon's marks. Placement still uses the model.

The new Unicorn case initially failed the saved colour and both edit
checks (`tools/check reticle`, `16b1d3c95791`). The fixed build passed
(`63b911fbbbd4`), including slot and kit switches, a painted lobby model
and a mismatched profile record. `tools/check patches-crate`
(`217370538186`) passed Clippy and 974 tests with five ignored.

Local only. Verify a shared collimator on two painted weapons in a match.
The separate report of a blurry mark clearing after cycling patterns
still needs a rendering reproduction.

## 2026-12-16 — Reticle colour on later surfaces

The revision 99 screenshots show red cabinet panels and window glass.
The [drawing notes](notes/reticle-choice.md#the-drawing-as-built-srp)
describe how patch 396 now limits its emission override to one draw.

`tools/check reticle` (`87677f811b66`) exercised the game's pixel table
assignment, appended material and constant buffer writes in Unicorn.
The original path left red in a shared table for the next surface.
The local build restored the previous value for red and green and marked
it for upload. Other materials, a pending parameter and an unbound host
also passed. Effect selection and GPU drawing were stubbed.
`tools/check patches-crate` (`65e117d97acb`) passed Clippy and 974 tests
with five ignored.

Local only. The two pictured surfaces have not been traced in a running
lobby. Check both panels and window glass with a visible custom pattern,
change the colour and verify the sight still shows it.

## 2026-12-16 — Offline launch and sign-in

The launcher shows progress on its download line. The updater sets
`SKHID_OFFLINE=1` for the game and passes only the registered server option
for local routing. Patch 389 requires both before selecting the offline key
and badge. See [offline mode](notes/offline-mode.md).

`patches-crate` passed (974 tests, 5 ignored). Unicorn checked the launcher
at two bases and the sign-in keys. The updater's Wine offline cases passed.
Using the project's qwave override under Wine, the rebuilt launcher and game
signed in to a local `srp_offline.exe`, loaded the lobby character and exited
with a clean server shutdown. No match or native Windows run. Unreleased.

## 2026-12-16 — Oxygen tank storage by item level

In `feat/equipment-buffs` the existing lobby hook reads the tank's
`parameters.item_level` and shares `TankHarness::pockets` with the server.
Levels 1–6 apply at most one learned rank of Tank Pocket or Tank Depth.
Tank Container stays independent. See [the tank table](notes/equipment-buffs.md#oxygen-tanks-with-full-skills).

`tools/check` passed for `cargo:technical-skills` (26 tests), `cargo:survarium`
(including the account and match layouts for level 3, 8 and 14 tanks) and
`patches-crate` (950 tests, 5 ignored). The Ruffle `weapon-details` test
checked the level 3, 6, 7 and 8 cards. The `player-kit` Unicorn check passed
with a stand-in for `apply_kit_parameter`. It does not exercise the native
config read in that function. The language dictionaries passed their checks.
The separate Flash key scan in `localization` still flags the existing dynamic
`st_srp_form_` prefix in `InventoryList.as`.

The local quick build's patch digests matched the 138 edited armour
configs (92 low, 46 middle). The Scavengers’ tank had 30 seconds and
modifier 1103, Breeze had 100 seconds and no built-ins. Zarya retained
its original 50 seconds and 1050 alone. The extra depth proposed for it
would have stacked with Tank Depth for +3. The level 14 tanks were
unchanged. The built Novice pack had 1050, 1030 and 1170. Paratrooper
had 1031 alone, giving the Army starter kit four pockets of one unit.
The same build contained all 51 expected primary damage changes, including
15 retired copies. It also contained the revised aim and equip times,
base spread and camera settings for Kashtan and FN FNC. Both
`bot-skills-live` checks passed.
All ten `weapon-balance` tests and the `wiki-model` check passed. See the
[same-band comparison](notes/equipment-buffs.md#fight-length) and
[handling changes](notes/weapon-bands.md#handling-changes).

No match played or release made. In the lobby, switch between the level 3
and level 8 tanks with two ranks learned, then remove the tank. Verify the
extra pocket or depth goes from one to two to zero and the artifact slot
stays until removal.

## 2026-12-16 — Vostok v0.11 bot choices

Level 33 adds six independent bot projects and nine choices in the
existing status format. The revision 98 game database test found 81
choices and four complete public ballots. Removing the rain Batteries
file left 79 choices, excluding just rain Batteries and rain Blackout.
The Ruffle `ffa-ui` check scrolled to rain on Vostok v0.11 in the
27-row Team Deathmatch list. The wider lobby check still has three
preset assertions expecting level 5. No native playtest or release.

## 2026-12-16 — Bot weather exceptions

Extended `feat/bot-map-reuse` after `f012ad8614` to 72 choices on the same
16 sources. Vostok and Chemical Plant have lamp differences. Fort lacks
three daytime barrel groups in both other weathers. Bots may still navigate
around those groups or expect cover there. No additional wire change.

The on-demand lobby test `shared_projects_have_only_reviewed_differences`
passed on 48 fresh dumps from local base 96 with patches 97 and 98. It
compares 23 matching pairs and checks the nine exceptions against the
reviewed pair digests. The two focused registry and objective tests
passed, as did 48 session tests and 155 lobby tests including rainy Fort
in a private Blackout room. The isolated release-data test on the same
local database as below verified all 72 choices and four public ballots.
The server end-to-end test reached results on Vostok rain (125).
Ruffle passed with 24 choices per mode. The web server check passed.
The wider lobby suite still has three preset assertions expecting level 5.
No native playtest or release.

## 2026-12-16 — Bot map weather choices

Implemented on `feat/bot-map-reuse` from `4b4dfa53e2`. Public bot cards,
private rooms and Player vs Bots offer 58 choices backed by 16 projects.
Only the bots resolve project equivalents. Players and match history keep
the selected id. The updated lobby requests 100 B1 rows and reads an optional
weather id. A 32-row request still receives the 24 daytime choices.
Release needs the server and lobby movie. Existing bot data, executable,
simulation and saved worlds are unchanged.

Compared 48 project dumps from local base 96 with patches 97 and 98.
The ignored lobby test `equivalent_projects_have_identical_map_data`
confirmed all 23 aliases after normalizing only the project name. Foliage
also matched. The remaining nine projects differ in collision. See
[shared bot maps](notes/player_bots.md#shared-bot-maps) for the exceptions.

The isolated ballot test passed against local game data SHA-256
`25f0e52e617aa7a4bb0c9f855781602e9f1d8c739cf6644812f3fef5a9d67a51`.
It checked all 58 room choices and the four public ballots. The focused
lobby and session runs passed 155 and 48 tests, including an evening
Blackout vote and a rainy private room. All 28 match registry and objective
tests passed with two test threads. The offline updater test confirmed
16 source projects. The server end-to-end test played
Rudnya evening (118) through results and checked the client's map id.
`cargo:survarium` and `cargo:web-server` passed. Ruffle checked the
weather labels, mode changes, fallback and scrolling to choice 20.

The wider lobby suite still expects level 5 in three preset tests.
Session and server account tests still lack modification 1374 in the
fixture. Clippy reported existing warnings in rewards, room list and bot
code. No native match, deployment or release.

## 2026-12-16 — Reticle history and the dot (#2760)

- The owner saw the mark again on `3cc3c01ab0`, with a square yellow dot
  and a one-frame trail on turns. The previous projection change had left
  the colour in temporal history.
- Patch 386 projects the current foreground surface bounds during the
  visible draw. Patch 347 sends up to two bounds through unused bits of
  `frame_index`. `temporal-aa@19` uses the current sample for bright pixels
  there and gives them an invalid depth code. That expires their light
  even if the mark moves, switches or disappears on the next frame.
  Bright background pixels within those bounds can also lose temporal
  filtering. A faint edge below the threshold may still blend.
- `weapon-modules@59` gives the standalone and chevron dots a dedicated
  tile. At 128 × 128 the dot quad now spans 21.2 texels instead of 5.3.
- `patches-crate` passed 974 tests with five ignored and clean Clippy.
  `first-person-occlusion` and `reticle` passed in Unicorn. `scope-reticles` passed.
  `temporal-aa` rebuilt the pack and passed software D3D11, including
  moving and removing two bright marks. The first run put the stationary
  wire at 64–192, also reproduced with the previous @17 shader. Returning
  invalid depth before the thin-detail case restored 102–133 on @19.
- Local client built with test patch 113. No new play session or release.
  Still to verify in motion on the owner's settings.

## 2026-12-16 — Restore the visible scene draw (#2760)

- On 2c1449a1a5 the owner saw no mark through the glass even at rest in
  the local Bath match. That supersedes the executable check as evidence
  of visibility. The attempted draw on the resolved target was removed.
- The new build returns to the 14a99bea99 hook at 0x1B29D3 with the native
  scene target and depth, including the plain-copy fallback. Only the mark's
  projection offsets at 0x13E0C2 differ from that visible build. The menu
  alignment, higher resolution atlas and lowered-view edits remain.
- `patches-crate` passed 973 tests with five ignored and clean Clippy.
  `first-person-occlusion` passed. Both paths bind the scene colour target.
  The 16 projection terms agree except for the marks' two sample offsets.
  `reticle` passed for both current and retired instances. These checks stop
  before GPU submission. `tools/test-patch` built the separate client for
  local test revision 110 with patch 112. No new playtest or release.
  Verify visibility and motion in play. Background history through the
  glass can still affect the temporal resolve.

## 2026-12-16 — Reticle stability in motion and badge alignment (#2760)

- The owner saw discontinuities and a second edge on a white ring while
  moving the view on 14a99bea99. The local configuration had temporal AA
  enabled and motion blur off. Higher atlas resolution alone was insufficient.
- Patch 386 now draws first-person marks on the resolved colour target
  after the temporal history copy and any motion blur. Only this extra
  draw zeroes the two projection offsets on the stack. The plain copy,
  weapon FOV, stamp history, world motion and graphics settings stay intact.
- `patches-crate` passed 973 tests with five ignored and clean Clippy.
  `first-person-occlusion` checked both target bindings and all 16 projection
  terms around the nested foreground draw in Unicorn. `reticle` passed,
  including the current main and second instances. `reticle-steppers`
  passed for the menu adjustment. The triangle has equal vertical margins
  and badges follow the label centre and the actual spacing of wrapped names.
- `tools/test-patch` read back the lobby movie in local patch 112 and built
  a separate client at test revision 110. Server data stays at 110.
  No native run of the new order. Check motion, brightness after tone mapping
  and the badge beside the label in play. No release.

## 2026-12-16 — First-person marks at the hip (#2760)

- Patch 396 follows the visible main and side models and keeps one input
  target on the selected sight. Patch 386 accepts the two submitted identities
  independently after bloom. No simulation, world or network change.
- `weapon-modules@56` updates the selectable atlas and ten models' UVs.
  A readback of all eleven quads showed nonempty masks. For the plain ring,
  720 evenly spaced samples of green × alpha at the stroke centre on the
  finest mip ranged from 0.269 to 0.760 in @53. At four times the linear
  resolution they all measured 0.609, rounded to three decimal places.
  This measures the texture alone. The movement report still needs play.
- `patches-crate` passed 973 tests with five ignored and clean Clippy.
  `reticle` and `first-person-occlusion` passed in Unicorn. The first
  checks the lowered main mark and changing the side colour at the hip,
  then raising the view with the same model. `scope-reticles` passed.
- The owner saw the empty glass and stepped ring on the shared build
  183da83997. `tools/test-patch` built a separate client at test revision
  110 and read back all 11 files of local patch 111. Server data unchanged.
  The new client has not been played. No release.

## 2026-12-16 — Sharing reticles and picking up another player's copy (#2760)

- Patch 396 shares the two mounted designs through the ordered lobby
  connection. The lobby checks the seat, match and model lists, then
  forwards the numbers within that match. Late joiners also receive
  the last drop. No new input bits, simulation changes or world fields.
- The pickup hook links the newly installed copy to the most recent
  holder. Personal edits stay in the item table. Borrowed edits belong
  to one pickup. A teammate's two models have independent transforms
  and emission in the world pass.
- `patches-crate` passed 973 tests with five ignored and strict Clippy.
  The handoff test covers a delayed update, a second drop, different
  choices on identical models, a late join and donor history eviction.
  `cargo:survarium` passed, including 636 library tests and Clippy.
  The combined arena took 0x3c04dc bytes. Raising the budget from
  0x3c0000 to 0x3d0000 left 64,292 bytes. No change to REVISION.
  `reticle` passed in Unicorn. The isolated lobby test on local data
  110 passed for the ten models, delivery to a peer, wrong match,
  invalid brightness and return to the saved settings. The wider
  lobby check passed 348 tests and ignored six. Its three existing
  room-preset failures remain.
- The last fullscreen Wine launch used the preceding build
  `655738ecb6`. No two-client playtest of live sharing or visual
  verification of teammate marks. No release.

## 2026-12-16 — Sight selection after respawn and reticle bloom (#2760)

- Patch 206 remembers the selected view per slot on the local kit.
  A same-kit respawn requests one ordinary switch on the first input
  holding that gun again. A new kit, match close or lobby return clears
  both slots. World records and simulation are unchanged.
- Patch 386 draws the fixed and custom marks after bloom and before
  tone mapping, or before the screen copy without post-processing.
  This uses the game's own foreground projection, two material groups
  and depth buffer. The emission curve and scene lighting are unchanged.
- In the private 1280×720 Wine build on Rudnya (local test revision
  110, match `0x1a2ad28a`), a respawn restored the side view with its
  temporary magenta design. Kit 1 to 2 and back restored the main view
  with its blue design. The player reached results. A green cross from
  the previous view lingered after the first switch. Added a check for
  the submitted model instance in addition to the material key.
- Passed individual checks for `second-sights`, `second-sights-view`,
  `item-hotkeys`, `first-person-occlusion` and `reticle`. The latter two
  include the final visibility check. Unicorn exercised both native
  material groups, the plain copy path, live and stale entries, the
  respawn press, playback exclusion and match exits. `patches-crate`
  passed 972 tests, 5 ignored, and strict Clippy.
- The final Wine build started another Rudnya match (`0x5a5e7b40`)
  on the saved green main cross. At maximum brightness the lines
  remained distinct with no visible halo. Switching to the side and
  changing its pattern left no trace of the main cross. Lowering the
  view hid the mark. The side view and pattern survived another
  respawn. Stock grids were checked in Unicorn only. No release.

## 2026-12-16 — Lobby choices and temporary match edits (#2760)

- Lobby edits persist per item. Match keys change the local copy until
  match close or lobby activation. The client keeps a valid override
  across inventory refreshes and respawns. It sends no edit. The lobby
  ignores requests from an older client during a match before changing
  the saved choice. No world, protocol or schema changes.
- The lobby character's displayed profile supplies the fitted copies,
  even with a cached player. Only the local held instance draws these
  marks outside the workbench. The two previews share a drag and zoom
  hint. The side controls take its place on weapons with a second sight.
  Level 6 now uses the old minimum emission of 2.5. Each step is a
  quarter stop. Global bloom is unchanged.
- Passed individual checks for `reticle`, `reticle-table`, `lobby-dress`,
  `hold-keys`, `weapon-table`, `reticle-steppers`, `weapon-kit`,
  `localization` and `localization-harness`. The client `patches-crate`
  check passed 969 tests with 5 ignored and clean Clippy. Its result
  was not cached because the Unicorn test changed during the run.
  Unicorn checked the character's normal model, removal, local-only
  presses without a lobby link, a hide and inventory refresh, both
  exit hooks and all eleven levels. Ruffle checked the hints in 12 languages.
- The isolated lobby test
  `reticles_in_the_built_game_data_keep_the_lobby_choice_after_a_match`
  passed for all ten items on the final LensTest archive. The broader
  `cargo:lobby-server` run had 348 passes, 6 ignored and the same three
  preset failures as before. Strict Clippy still flags rooms.rs:2013.
- Built fullscreen LensTest revision 110 and its debug server locally.
  Another fullscreen game was running. No new Wine session, real respawn
  or visual comparison of the new glow yet. No release.

## 2026-12-16 — Five reticle shortcuts (#2760)

- Page Up cycles patterns, End cycles sizes and Home cycles colours.
  Insert and Delete adjust brightness by one. The lobby slider stays.
  Brightness stops at 0 and 10. A press past either limit sends no edit.
  The editor uses the live bindings and marks the brightness directions
  with minus and plus. Page Down has no default reticle action.
- Patch 396 uses actions 5Ch through 60h. The table has 83 entries and
  Controls has 68 rows. The binder still needs 102 slots because it scans
  groups of six. Existing bindings save by name. No change to world data,
  server schema or protocol.
- Passed `reticle`, `item-hotkeys`, `key-prompts`, `hud-options`,
  `hold-keys` and `patches-crate` (967 passed, 5 ignored, Clippy clean).
  Unicorn exercised all five actions on F5, both limits and unbound Page
  Down. The Rust tests cover wraparound, both brightness directions and
  copy isolation. The ignored lobby test
  `reticles_in_the_built_game_data_round_trip_through_both_editors`
  passed against local test data 110 for all ten models.
- Passed `keys-window`, `reticle-steppers`, `localization` and
  `localization-harness`. Ruffle checked the default, rebound and unbound
  hints in the open editor. All five English labels fit at 1280×720 and
  1920×1080. Some translations clip on the small keyboard diagram at
  720p. The list below it has the full names.
- Local LensTest uses test patch 109 for the executable, menus, dictionaries
  and server data over test patch 108's expanded lists. The private Wine
  run remained queued behind an active fullscreen game and was cancelled.
  The five-action version has automated coverage only. No new match or release.

## 2026-12-16 — Silver offers and reticle controls (#2760)

- Patch 396 reads the six configured actions at the existing input hook.
  Controls has 69 rows, the binder 102 slots and the action table 84 rows.
  Patch 212 supplies the live key names. The editor uses the item name alone
  as its heading. Ten patterns and eight swatches on each of ten items keep
  the earlier lists as prefixes. There is no new wire field or schema.
- The first owned collimator carries the unowned A9 defaults for the movie
  to match with unlocked silver offers. The preview has distinct owned and
  shop subjects. The purchase queue applies the selected choice on success.
  The workbench requests the full model. In pack @53 the RSA-S body has
  913 vertices, the first-person body 512. CompM4 and PK-01 also have
  reduced first-person bodies.
- Passed individual checks for `item-hotkeys`, `key-prompts`, `hold-keys`,
  `hud-options`, `keys-window`, `reticle`, `reticle-table`, `reticle-steppers`,
  `patches-crate` (966 passed, 5 ignored, Clippy clean), `scope-reticles`,
  `content-edit`, `localization`, `localization-harness`, `inventory-menu`,
  `lobby-prediction`, `weapon-kit` and `lobby-reroll`. Ruffle checked the
  open panel on rebinding, silver preview without saving, the price and
  assigning the choice to the returned item ID. At 1280×720 some long
  labels on the keyboard itself still clip. The complete rows are below it.
  Unicorn checked all six actions reassigned to F5 one at a time.
- The ignored lobby test `reticles_in_the_built_game_data_round_trip_through_both_editors`
  passed alone on `private/local-clients-reticle-panel/content-palette-109/server-game-data.db`.
  The fullscreen setup has test revision 108 (`survarium_skhid.palette.exe`,
  dictionaries and server data) plus patch 109 for the two menus. The
  expanded picker and bindings have automated coverage only. Native testing
  is pending while another desktop game is running. No release.

## 2026-12-16 — One workbench camera and local brightness preview (#2760)

- Patch 45 now prepares both subjects with the same camera request, framing,
  drag, rotation and wheel code. The Rust flight runs on every tick. The item
  uses the model centre and a fixed display scale. Closing issues a flight back
  to the saved subject. Removed the movie's separate wheel and scale path.
- The editor keeps brightness local during a drag and submits the final value
  on release. The picker offers Modification, Buy and Sell on the clicked item.
  The two fitted shortcuts appear together or stay hidden. The XR308 thumbnail
  follows the 3D pattern and the text no longer describes it as a ring.
- Fixed the missing GetCurrentThreadId import in the Unicorn fixture that
  blocked the older patch 45 check below. `weapon-table` passed 30 checks,
  including the new item rotation and wheel test. Also passed `patches-crate`
  (966 passed and 5 ignored), `reticle`, `reticle-table`, `attachments`,
  `second-sights-view`, `upgrade-preview`, `inventory-menu`, `weapon-kit`,
  `lobby-reroll`, `localization`, `localization-harness` and `reticle-steppers`.
  The latter checks that intermediate
  slider steps send only local calls, followed by one save.
- In the isolated 1280×720 Wine lobby on the combined tree, tested wheel
  movement, both drag buttons, reset, switching fitted slots and rapid slider
  movement. Bought a second EOTech from the picker, changed its ring to a dot,
  and sold that copy. The first kept its green ring. The weapon's pose and
  zoom returned. This run used movie patch 108 over test revision 104 before
  shortening the XR308 label. No further match for this lobby change.
- The fullscreen setup `private/local-clients-reticle-dot` uses test revision
  107, `survarium_skhid.native.exe` (SHA-256 prefix `88c60e549c41`), the new
  dictionaries and matching server data. Confirmed sign-in and the 2560×1440
  window. The executable grew 16 KiB from the first PR build.
  No release, simulation or saved world change.

## 2026-12-16 — Switching copies on the Modification page (#2760)

- Patch 396 uses patch 45's mouse buttons, spin, tilt and camera transition.
  A model's local bounding box defines its pivot. The lobby sends the fitted item
  IDs for a weapon preview, so each slot can draw its own mark outside the active
  kit. The movie opens the editor only from the context menu and switches copies
  without exiting the page. Inventory badges use a smaller dot.
- Passed `patches-crate` (966 passed including the pivot and zoom test,
  5 ignored), `reticle`, `reticle-table`, `attachments`, `second-sights-view`,
  `upgrade-preview`, `reticle-steppers`, `inventory-menu`, `weapon-kit` and
  `lobby-reroll`. Ruffle checked the controls and text in 12 languages. The
  separate patch 45 test still has the baseline limitation recorded below.
- In the 1280×720 Wine lobby, tested right-click entry from the inventory
  and both fitted slots. Left-click in Attachments stayed on that page.
  Switched between the two NcSTAR copies and the EOTech in the grid, and
  between the NcSTAR and DeltaPoint using both fitted shortcuts. Checked both
  drag buttons, wheel zoom, double-click reset, the brightness slider, dot and
  triangle, Esc and X. The tilted and zoomed weapon returned at the same angle
  and zoom. Both marks appeared together in Attachments and Appearance.
- `private/local-clients-reticle-dot` used `survarium_skhid.panel.exe` (SHA-256
  prefix `81b0a89274e3`, test revision 104) and local movie patch 106. The isolated
  test used the identical executable and movie (patch 107 in its own setup).
  That build added 20 KiB to the first PR executable. No further match
  was played for this lobby change. No release or simulation change.

## 2026-12-16 — 3D reticle workbench (#2760)

- Patch 396 now renders the owned collimator in the lobby's Attachments scene.
  Rust saves the camera and any active weapon view and restores them on close or
  deactivation. The model and pattern rotate together around the glass. The editor
  shares the match material and previews a change while the server saves it. The
  movie owns the right-hand controls, drag, wheel and double-click reset.
- Passed `patches-crate`, `reticle`, `reticle-table`, `upgrade-preview`, `reticle-steppers`,
  `localization` and `localization-harness`. Ruffle checked the mouse events, hidden
  layers, closing and text fit in all 12 languages. The separate patch 32 Unicorn
  test passed all 40 checks. The patch 45 test (`check_weapon_table_026g.py`) fails
  with `UC_ERR_READ_UNMAPPED` at line 425 in the first camera comparison. Reproduced
  at both the previous head `1d024f5685` and base `cf01b3111b`.
- In Wine at 1280×720, opened item 88 from Inventory and item 92 from its fitted
  slot. Their framing matched. Drag, wheel, double-click, the four settings, Esc and
  X worked. Returning to Attachments restored the weapon, slots and hint. The other
  two models checked in the workbench were the EOTech 552 and the DeltaPoint.
- Played local match `0x33b62254` on School with bots and left before the timer.
  After using the editor, the fitted newer NcSTAR showed its green cross. Insert
  raised its brightness from 6 to 7. Back in the lobby, the workbench showed 7 on
  item 92. I restored it to 6 and checked that item 88 still had its blue bullseye
  at 8. Duplicate copies in the second slot have Unicorn coverage only.
- This test used `private/local-clients-reticle-dot` with executable
  `survarium_skhid.orbit.exe` (SHA-256 prefix `d883cd73b822`) and dictionaries at
  local revision 104 over release 98. Local patch 105 supplied that movie.
  The workbench added 4 KiB to the executable. No release or simulation change.

## 2026-12-16 — Blackout with bots

Implemented on `feat/blackout-bots` from `58b5c4c5be`. The eight daytime
Blackout maps use their Batteries projects and full bot awareness. The lobby
offers 24 map ids over 16 projects. The PvB menu preserves the selected level
when switching modes. Public votes and private bot rooms use the same list.
The existing wire format, simulation and saved worlds are unchanged.

The focused lobby run passed 155 tests with three ignored. An isolated run of
`release_data_has_four_complete_ballots` also passed on local game data
SHA-256 `25f0e52e617aa7a4bb0c9f855781602e9f1d8c739cf6644812f3fef5a9d67a51`.
All 24 eligible entries reached the room pool. Each public level ballot
had four bot cards including one Blackout card, and four PvP cards.
The 28 match registry and objective tests passed with two test threads.
`ffa-ui` passed in Ruffle, including the bot vote, private room creation
and PvB mode switch. The server's PvB end-to-end test and `cargo:web-server`
passed.

The wider session and end-to-end runs hit missing modification 1374.
Three lobby preset tests still expect a level 5 cap. Localization reported
`st_srp_form_` in InventoryList. Strict Clippy reported existing warnings in
session rewards, the room list and bot modules. The full match test run
was stopped for excessive thread load. No native match, deployment or release.

## 2026-12-15 — Per-scope reticle choice (#2760)

- Implemented in patch 396 and the lobby movie. Both the inventory dialog and unbound
  gameplay keys edit the same owned scope. The server persists choices at schema 38,
  sends ordered `A9` before inventory and defers the inventory refresh during play.
  The original ten shop collimators get lists from the content edit. Pack
  `weapon-modules@53` preserves the old surface names so mounted models retain their
  materials. No world, simulation or patch revision change. Unreleased.
- Host and native checks passed for `patches-crate`, `reticle-table`, `reticle`,
  `first-person-occlusion`, `attachments`, `second-sights-view`, `hold-keys`,
  `reticle-steppers`, `weapon-kit`, `inventory-menu`, `lobby-prediction`, `localization`,
  `localization-harness`, `content-edit`, `scope-reticles` and `cargo:survarium`.
  The isolated lobby test `reticles_in_the_built_game_data_round_trip_through_both_editors`
  passed using the local server archive. It changes all ten scopes, enters a simulated
  two-player match, steps each three times, ends the match and checks the inventory.
- Played locally with Wine and the debug server. On the AK-12 the NcSTAR responded to
  all six keys, including the 0 and 10 limits. Switching with Y to the DeltaPoint
  showed its own green triangle. After changing both, the lobby showed the main
  sight's green bullseye at 8 and the second sight's green dot at 10. The same
  NcSTAR on the AK-74M showed the same choice. A client and server restart kept the
  choice. Selling the DeltaPoint removed its row and buying another restored red at 6.
  The first trial exposed grey sight bodies when settings omitted a still-mounted
  surface. The next match confirmed textured models with @53.
- Local match `0x497f0a24` exercised the corrected NcSTAR and DeltaPoint pair.
  After the model-name pool adopted the shared lock, match `0x62f44a0` on the
  rebuilt client (`a267cb2e1cd0` SHA-256 prefix) exercised the EOTech 552 ring,
  XR308 and dot, and the repurchased DeltaPoint. Its triangle disappeared during
  sprint and returned on aim. The other seven collimators had content and server
  checks only. These were local Player vs Bots trials, exited before the timer.
- The inventory Modification action and the fitted slot now open the same item dialog.
  In the 1280×720 Wine client, the inventory button opened the NcSTAR. Its switch to
  blue and size 2/4 persisted on item 88. The context menu opened the EOTech and the
  second slot opened the DeltaPoint. Esc returned to the attachment slots. Left/Right
  still changed the weapon's record separately. This first dialog used a schematic
  preview. The 3D workbench above replaces it.
- Selecting by model previously chose the oldest copy in a match. The local draw now
  reads the current kit's actual weapon item. Its packed kit holds the main sight's ID.
  The ordered lobby table supplies the exact second sight where the kit only names a
  model. Drawing and key handling use the same resolved item. The extra data and code
  crossed the arena limit, raised by 64 KiB. The local executable grew by 8 KiB.
  Unicorn checked both slots with two copies. Ruffle also checked right-click Buy on
  a fitted grip, muzzle device and sight. In Wine, right-click Buy on the original
  NcSTAR gave item 92. Its green cross at 6 and item 88's blue bullseye at 8 were
  visible together in inventory. The floating weapon card showed item 91's green ring.
  After restarting, the local profile had item 88 on weapon 68 and I fitted item 92 to
  weapon 53. This first trial timed out under CPU load. The December 16 match
  verified the newer copy in play.
  Ruffle checked the two marks on the same floating weapon card, a single mark on the
  collimator's own card and no stale marks after reusing the card. The separate
  `lobby-reroll` harness passed with more time after its wrapper timed out.
- Base `cf01b3111b` reproduces the `weapon-details` harness failure at frame 130
  (a null label in `ModificatorListRenderer.updateText`) and four failing Rust tests. One session persistence fixture
  needs modification 1374. Three lobby preset tests expect room level 5 and receive 6.
  Strict Clippy also reports existing `clone_on_copy` in rewards tests and
  `obfuscated_if_else` in rooms. The reticle changes introduce no diagnostics there.
  See [reticle-choice.md](notes/reticle-choice.md) for controls and checks.

## 2026-12-13 — Public level rooms and PLAY

Implemented on `feat/standing-bot-room` after `1fe23fe39f`. The three
permanent level rooms and public overflow rooms split the vote into four
bot maps and four PvP maps. FFA-only keeps its own ballot. A lone player
or squad must pick bots to start a countdown. PLAY uses human population,
party size and gear limits. The alternative to an empty room can switch
a preset and join or queue. Without a suitable preset the popup offers
a return to the lobby. Bot rounds reuse the earlier roster implementation.

Host evidence includes 342 lobby library tests and one doctest, 44 session
room tests and 13 wire tests. The isolated `release_data_has_four_complete_ballots`
test passed with cached game data SHA-256
`4b43373709941e4257d8c229c2a38057e293b5060277116645e2fff4be19188f`.
It checked eight FFA cards and all three 4+4 splits. The older test
archive only provides six FFA variants.

The localization checks passed for all twelve languages. The standard
`ffa-ui` build gives the movie empty derived tables and fails on map
names. Rebuilt with `srp-lobby-tables` over the local base 96 game with
its mounted patches 97–99, the movie SHA-256 was
`71d75e842de510d6b3dcc555ded608798b094d630b28b64fde4e22c6b4b4ee7f`.
Both the FFA and room Ruffle suites passed, including labels, the solo
hint, alternate gear, queue and manual prompts. Broader Rust checks
reported one unrelated failure each in session persistence (fixture
missing modification 1374) and the survarium golden bonus UI parser.

No native match played, deployment or release. Check PLAY with a squad,
bot replacement, and a switch to PvP on the next map in a native game.
No change to the client simulation or saved worlds.

## 2026-12-13 — Standing BOT room

Implemented on `feat/standing-bot-room` from `5b5f56b4eb` and integrated
with #3830 at `3aae261381` and #3831 at `00a465e5f2`. The two standing rooms
have distinct identities. BOT uses ready PvB maps and tops each side
up to five at launch. After six solo arrivals a 5 v 5 reaches 8 v 8. Four
more can replace bots before the 20-place roster is spent. A pair can stay
together at 8 v 7. The server reserves indices for bots separately from
account seats and protects reconnects. Regular Play and player-created
rooms retain their existing rules.

Host testing covered one player, squads, starts with 3, 9, 10, 12 and 16
humans, six additions, four replacements and the next-map queue. The lobby
room suite passed 122 tests with one ignored after #3830, including a vote
for the eighth card that started on its chosen map. All 44 session room
tests passed. The ballot draws up to eight distinct maps from bot-ready
lobby entries. Ruffle displayed eight cards for one human and nine bots.

Match-server tests for `late_join`, `driven` and the registry passed 85 with
one ignored, including
delayed bot map loading, a failed join and catch-up on Batteries and Team
Deathmatch. Session tests passed for bot indices, growth and squads. Ruffle
showed 9, 9 and 5 bots with 1, 7 and 11 humans respectively, and switched
from Join to Queue at the roster limit.

The replay list fix in #3831 resolved the four lobby failures. The full
`tools/check cargo:lobby-server` passed (key `42b3243c658f`, 336 library
tests and one other test passed, three ignored). Library Clippy passed
for the four affected crates. Broader checks reported game data, map name
and tile failures and test lints outside the changes. The full match
suite was stopped during unrelated bot movement tests after the focused
server tests passed.

No native game was played for this change. It has not been released.
The next in-game check is a solo launch followed by late joins through
the first replacement and a map rotation.

## 2026-12-13 — Keeper gifts, Sponge and Rattle (#369)

Keeper now draws Larkspur, Spring, Sponge
and Rattle at 24% each and Onyx at 4% once per match. The new kinds have
20 copies each in the hidden pool. The server rejects them in ordinary
map anomalies. See [Keeper](notes/artefact-skills.md), [Sponge](notes/sponge.md)
and [Rattle](notes/rattle.md).

The Rust [Sponge](../crates/sponge/src/machine.rs) from #1280 now waits
for contact throughout flight. No timer starts in the hand or on launch.
The client and world validator use the same record parser. The burst
uses a processed F1 attack and the gas anomaly sound. The cloud retains
the 15-second duration and fire damage type of #1280. Rattle uses the
native arena with its original sound rules and separate grey materials.

`tools/check` passed the linked client checks for Keeper (`7692822c61eb`),
Sponge (`83745e7d390f`) and Rattle (`fd24c3249ac7`). They exercised gift
eligibility, early and late impacts, interrupted throws, waiting in hand
and in flight, a pending contact across load, and the listener and carrier
volumes. The pack checks read sponge@6 and rattle@5. Rebuilding sponge@6
from the cached v5 produced identical files, including its mono Vorbis audio.
The localization and content edit checks and the `sponge` and
`artefact-carry` crates passed. The validator passed 180 tests. Its Clippy
run stopped at the constant assertion in `hit_report.rs`. The client
passed 922 tests with five ignored and the 19 existing Clippy errors.

The linked client passed all 1,596 native deserialization guard cases.
The world round-trip test passed all 60 combinations of startup, resync
and player state. The late-join test passed with the input-list heap
fixture and the Rust arena data mapped. The server resync test also
failed on December 11 (match-server log `180cf2cc864b`), as did the
golden data test (survarium log `0ac5f2c56f1b`). Five other web tests
failed on sets, generated pages, weapon kits, bot settings and translations.

Implementation and emulation only. Before merge, play a local match,
listen to the burst, and check its recorded worlds in the corpus. No
release or revision change.

## 2026-12-13 — Synchronization design archive

Preserved [the design and original call map](notes/sync_core.md) from #452 at
`d50c8fcffe`, ten inferred names and missing calling convention notes for
`insert_impl`, `erase_impl` and `tick_events`. Existing names on main take
precedence. Compared the archived text and all 23 rows with the original
branch. `lookup.py` found every new entry. `tools/check executable-report-native`
passed on the archive branch (`b37aea2037e3`). T5 and T6 remain planned.
The pacing prototype stayed on #452. No game session or release.

## 2026-12-13 — One ragdoll voice per death across listeners

Patch 196 now selects a single recording using the match ID, place and life
start time. [Corpse shots](notes/corpse-shot-dark.md) keep the existing
notice, range and once-per-death rule. The five paths and weights match
`death-sound-021d@7` on disk, including the 12 Black Market entries out of
400. No networking or simulation change.

On top of `19cb2e35c7`, `tools/check ragdoll-native` passed (`5f23d850628c`).
With different callback orders and ragdoll positions the shooter, victim
and replay each requested the same scream, then the rare line on the next
life, once apiece despite repeated input. Unicorn intercepted playback.
`tools/check freeze-native` (`0f0fd251b767`) and `tools/check artefact-hunt-native`
(`0bef841bd53c`) passed. `tools/check patches-crate` (`46b7966d965a`) had
922 tests pass and five ignored. Clippy failed with the same 19 diagnostics
at the same locations as the earlier TAA build (`38f8191f01cb`).

Implemented and emulator-tested. No live match or release. The remaining
in-game check is to compare nearby players' audio and the logged take
number on the same death.

## 2026-12-13 — One draw for first-person scope reticles

A firing screenshot from the revision 94 balance client showed a doubled dot
with motion blur and antialiasing off. The experimental EXE suppressed all
early first-person forward draws. Patch 386 instead leaves just the reticle
materials to the late pass. The glass, the first-person emission call in
patch 385 and all world calls remain in place. [Draw order and material
keys](notes/renderer-026g.md#92-other-passes-one-line-each).

`tools/check first-person-occlusion` passed in Unicorn. The original and
patched forward loop selected the expected surfaces in all six calls for
eight material cases and four combinations of foreground flags. The
existing seven visibility cases passed too. The asset check found the
same dot material in ten collimators and the same grid and red centre
in nine magnified scopes in `weapon-modules@50`.

`tools/check patches-crate` reported 915 passed, five ignored and one
failure. `artefact_skills.rs:814` got 786250 instead of 820125, also seen
before this change in the December 12 check log `74a9deeb17ab`. Running
the skipped Clippy step separately with warnings denied reported existing
diagnostics, including the test module preceding TAA helpers. None pointed
to the new code. No in-game verification of this narrower change or release.

## 2026-12-12 — Five More Minutes, moving artwork

Local match 0x6d85b647 on level_08/day_4 reached play with the
every-third-headshot client and eleven bots. The owner saw the whole
skin blur on the moving poses. The original 4096² sheet exceeded the
largest texture pool. The revised packs use 2048², keep the diffuse
sample outside the moving regions and use it everywhere while the
sheet streams in. Built with `risingsun/dance.py`. The updated shader
has not been tried in game. No release.

## 2026-12-12 — Five More Minutes, every third headshot

The HUD now uses the existing cause icon’s low byte and the local
player’s spawn time. Each third confirmed headshot kill in a life
starts the dance. Death and match start clear progress and motion.
This affects presentation only. The local revision 94 preview is in
`private/five-more-minutes-bots`. No release.

`tools/check kill-feed-once` passed on its own after a concurrent
archive build failed. In `tools/check patches-crate weapon-bake-coordinates
kill-feed-once`, the four crab tests passed and the linked renderer
fixture saw the third and sixth headshots, stale and duplicate events,
bakes and death. The suites still hit the earlier skill timing failure
(915 passed, 1 failed, 5 ignored) and the separate camo fixture’s
unmapped read. Clippy reproduced the existing diagnostics. Live visual
confirmation of the third headshot remains open.

## 2026-12-12 — Five More Minutes

The [crab dance](notes/weapon-camo.md#the-crab-dance) uses the existing HUD
line and G-buffer callbacks. Only local presentation changes. The two Rust
timing tests pass. The linked client passed `kill-feed-once` and the renderer
fixture in `check_weapon_bake_coordinates_026g.py`. A synthetic local kill
selected both directions and expired. A repeat, a self kill, another player’s
kill, world draws and decal overrides left the expected texture in place.
DXVK created all 184 updated pixel programs. No match or release yet.

The rest of `weapon-bake-coordinates` stops in `check_weapon_camo_026g.py`
at an unmapped read. The same read, the artefact skill timing assertion,
the Clippy diagnostics and four web tests also fail on unmodified
`7f8921edb9`. The two Rust suites had 911 and 913 passes respectively
before and after this change, one failure each and five ignored each.

## 2026-12-09 — The oxygen tank has no quick key

Patch 254 now never counts the back slot in the inventory walk, so the tank has
no numbered key in any kit; patch 252 sends its press as bit 29 alone, from
"Use oxygen tank" and the respawn start. The lobby draws no tank among the quick
places; a saved key order naming the tank (code 7) reads that key as none.
"Use oxygen tank" defaults to Z. The hud keeps the tank in a cell of its own
after the six (cell 6, display only, its key label 57h's, Oxygen Rush blue).
Implemented. Unicorn `tank-place` (84 kits, the hud cell through the game's
loop, reset and match start, the cell's label), `tank-autostart`,
`item-hotkeys`, Ruffle `quick-slots` and `quick-slot-activity-hud` pass. Not
played, not released.

## 2026-12-06 — Match input timeline (patch 316)

Client report kind 7 logs a match's inputs for diagnostics
(`notes/match-input-timeline.md`): keys and mouse buttons pressed and let go
with match time, and a second at a time the mouse movement and the view turn,
sent in one-carrier pieces; the match server gathers a connection's pieces into
one line of `logs/timeline.log`. Implemented in the Rust arena, the shared
parser and the match server. Unit-tested (`patches` crate 812 passed,
`srp-validate`, the match server's `client_report`, the logger's routing).
Not played, not run on Windows, not released.

## 2026-12-04 — Optional oxygen quick slot

The native inventory walk gives occupied pockets and containers priority over
the tank. Ruffle exercised six items, five plus a container, a free sixth
pocket and a sparse kit. Unicorn checked all 28 pocket/container splits,
the hidden tank's dedicated input and respawn autostart, and one native
toggle per press. Tested in harnesses. No manual match or release.

## 2026-12-04 — Async lobby and per-item modifier draws

The lobby predicts supported equipment moves, purchases, sales, paid rerolls
and donor upgrades. Ordered server replies confirm the changes or restore the
authoritative inventory. Each item persists its draw cursor. Patch 283 passes
the actual modifier ID through the movie callbacks, including after an upgrade.

Local play exposed item 91 sending modifier zero after a donor upgrade. With
the corrected row writer, the native test carried modifier 1001 through both
callbacks. Replaying item 91 against the local game data produced offers 1024,
1062 and 1003, charged 200 silver and installed the selected 1062. Ruffle
exercised two rolls before acknowledgement. No player release.

## 2026-12-04 — Joining an ongoing Arms Race on v83

In live match `0x49693e6a`, two late arrivals entered from worlds at 11400 and
34000 ms. The next twelve reserved places timed out. All 722 recorded uploads
passed the server's world check. The first failed join received a world at
133400 ms with ladder gun 3 already in use.

Before the first world loads, the core has prepared kit players and an empty
active-place mask. Weapon cooking already uses the prepared kit in this state.
Animation registration now gets the same donor. Previously it asked only for
an active player, which made it exit before deserialize could set the mask.

The native network-load harness used the snapshot bodies from this recording
with prepared kit players, an empty active mask and stubbed weapon cooks.
The shipped exe reached deserialize at 34000 ms and exited before it at 133400
and 183150 ms. The corrected exe reached deserialize on all 15 late-join
snapshot offers, including the retry and the final world at 837100 ms.
The Arms Race native suite passed all 44 cases, including preparation with
an empty active-place mask followed by loading the held gun. A full multiplayer join on the
corrected client and a release are outstanding.

## 2026-12-04 — Arms Race promotion

Both local clients promoted place 0 at 39600 ms in match 0x70e4afcb. Both crashed in
the renderer after the SVU-A was installed at 40700 ms. Replaying the recording on the
playtest executable reproduced the failure. The corrected client registered all 15 guns'
animations (372 IDs for this ladder) and rendered the switch. The native regression separately
covers a body kill, a headshot, the next kill with the replacement, respawn and restoration
of an advanced gun and a pending switch. These are local results. No release has run.

## 2026-12-02 — Freeze Tag thaw after rollback

The two exact 300250 ms worlds from match `0x1c3e7172` differ only in place
5's movement speed and animation. The preceding upload shows a rescue 550 ms
from completion. The native snapshot restore resets the animation's clock
origin, whereas playing through the freeze leaves it at the last animation
tick. The thaw now shifts the clock and node timers together before play
resumes. [Capture and native paths](notes/freeze-tag.md#thaw-after-rollback-december-2-2026).

The headless `freeze-native` regression failed on the parent with clock and
event times `[50, 20, 19]` and `[3950, 3920, 3919]` for equivalent poses.
The patched executable produced `[4000, 3970, 3969]` on both paths and passed
the native Freeze Tag suite. Offscreen replays from two recorded worlds
confirmed the thaw at 300200. Rewinding across it reproduced both live speed
values bit for bit on the old build. The fixed build kept the majority speed
at all three rollback depths. The pending simulation boundary includes the thaw.

The replay converter now takes its offset from the server's clock-start note.
All six sampled recordings converted again with corrected offsets. Their
first-key-frame-only replay files matched the previous files byte for byte.
In this match the correction was 318 ms. The two compared clients acknowledged
the input 72 and 186 ms after its timestamp. At 231550 the divergent
client kept a previous aim input and acknowledged none of eight copies of
the new input before its rollback window closed. The dense-input splits in
other modes remain open.

The earlier rescue at 112100 also diverged under rollback in the old
client at the reported resync tick, 112200. The fixed client retained its
original speed. There is no pair of live worlds for a bit comparison there.
Player 10's later split at 302800 coincided with a second acknowledgment
gap over one second.

The final tree passed 90 of 97 selected repository checks, including the
six affected server/session crates, `freeze-native` and `world-drift`.
The seven existing failures were `world-check` (4134 refused, 175 unchecked),
`patches-crate` (Clippy in hold_keys.rs), `selftest`, `ffa-native`,
`quick-slot-activity`, `key-prompts` and `hold-keys`. Tested in native
regressions and offscreen recorded encounters. A fresh multiplayer
playtest and live release are outstanding.

## 2026-12-02 — Firestation tank resync on a replayed kit change

Match `0x81c232` resynced place 3 at 314650 and 670850 ms. The two
314650 ms uploads have CRCs `7d65b4b3` (owner) and `b7cfa199` (peer).
The [tank investigation](notes/tank-autostart.md#firestation-kit-rollback-2026-12-02)
records the same-tick comparisons and the native world reader’s path through
kit removal and reinitialization. Dumps and the local test executables are in
`private/resync-20261202-81c232/` in the main checkout.

Implemented full-kit tank deactivation and per-spawn carry initialization.
The native regression reproduces the owner’s tank on with 144950 ms of air
on the spawn tick and off after the shared press on the tagged rev80 build
(arena SHA256 `9f261849f988addcf56c653a4945d49cc6189128153cee818a9e4e469bfdc03f`).
The fixed build matches a fresh kit at spawn and has the tank on with 142000 ms
left after 60 ticks. The default `check_world_roundtrip_026g.py` fixtures
passed in 113 seconds. All ten match dumps passed the same round trip with
Firestation’s free-for-all rule context in 236 seconds. The private evidence
folder includes the fixture and log. The tank and modifier native checks and
742 patch crate tests passed (three ignored). Clippy reported the existing
`manual_is_multiple_of` diagnostic in `hold_keys.rs:96`. The standalone
weapon pickup HUD and carry fixtures failed at the same assertions or emulator
reads on the tagged build and the fixed build. The full
server corpus check returned 43408 passed, 4134 refused and 175 unchecked,
with a byte-identical report on a separate tree without this fix (SHA256
`579226ecd07eaed8df5d59edbfde4db877b15eda7e9860b050d7553e8cd7eef9`).
The client and host validators agreed on all 26106 worlds in `world-drift`
and their mutated copies (20 chunks).
Of 96 affected repository checks, 88 passed. Alongside `world-check` and
`patches-crate` above, six executable checks failed. Running `selftest`,
`ffa-native`, `freeze-native`, `quick-slot-activity`, `key-prompts` and
`hold-keys` on parent `a4274bb29` reproduced the same failures.
The changed simulation has a pending replay boundary.
The fixed build awaits a played match and release.

## 2026-12-01 — the body on its turn axis, the planted step removed

After revision 79 went live the owner and MASLENOK666 reported legs that do
not follow the body when strafing with a moving camera. The planted-foot
layer faded by the controller's velocity, which is the fall and slide
velocity alone (0 on walkable ground at any speed), so it held the boots of
every running player on the foot targets of his camera turns. It is removed: `standing_turn.rs` and `footwork.rs`
are gone, the legs turn with the body, and a snapshot's turn record carries
no foot transfer (the parser still reads revision 79's).

The body is drawn and hit 22 cm further forward, on the capsule's axis
(`observer_turn.rs`, `ON_AXIS`; measurements in
[the note](notes/standing-turn.md)). The draw step now runs inside the
ragdoll's bone hook, between the held artefact and the corpse capture, so a
ragdoll starts from the pose that was on screen.

- **Implemented, tested.** The patches crate's tests pass (722). Clippy
  stops only on `hold_keys.rs:96` (`manual_is_multiple_of`), as on main.
  `subtick-hits` passes. `check_world_roundtrip_026g.py`, run alone, passes
  (a revision 79 foot transfer is read and saved back without it);
  `ffa-native` stops before it in `check_late_join_026g.py`'s
  `native_preparation`, as in every run of 2026-12-01 on main.
  `check_ragdoll_026g.py`, `check_artefact_carry_026g.py` and
  `check_weapon_pickup_026g.py` fail here exactly as they fail on revision
  79's own tree (an unmapped read at mt_draw's 0x247716, another in
  artefact_carry's site, and a HUD expectation): not this change's.
- **Not played, not released.** The local build is
  `private/local-clients-turn-pivot` (`survarium_skhid.turn-pivot.exe`).
  To look at in the game: muzzle flashes and shells on other players'
  guns, name tags, the first frames of a death, bodies against walls.

## 2026-12-01 — owner standing-turn playtest

The owner watched the scripted second client in local Military Warehouses
match `1207c826` and accepted the visual result. The actor performed standing
turns, airborne strafing turns and crouched sidesteps. The recorded actor
state confirms crouch at 474750 ms and jump at 479750 ms. Jumping and
crouching keep the authored 0.26 poses with the shared turn rotation. The
planted-foot correction applies to grounded standing. Match simulation and
damage poses remain at 20 Hz. Extra collision sampling was only evaluated
offline.

The branch was also played after integrating main at `2631c26e4`.
Both clients in Military Warehouses match `33691ab9` reported SHA-256
`61e3adb0e27207f919346dc017ff7b21d480d1245f9333b2e81acfd21dfc9075`.
The server checker accepted all 9 uploaded worlds in that match and all 189
in the owner's match. The integrated executable loaded and saved all 12
local dumps with each of two fresh kit configurations and over earlier
worlds. Three player states carried a settling foot transfer.

## 2026-12-01 — continuous knee bend for mid-step reversals

The local 0.26 client transports each authored knee plane with the leg and
eases into full extension. A fixed-rig sweep evaluated all 721 integral
headings from −360° to +360° alone and with reversals at 50, 175, 250 and
450 ms. The worst knee displacement across adjacent 1 ms evaluations fell
from 6.79 to 1.85 cm. Both versions use the same timeline and player inputs.

- **Replayed.** The final angle sweep drew 1,640 poses with a median spacing
  of 12 ms (range 10–15 ms), alongside 389 damage poses 50 ms apart. At
  all 29 common times, six joint origins agreed to 0.001 mm. Two further
  replays confirmed the fix in the client. On 356° out-and-back turns,
  the largest knee displacement over 12 ms fell from 26.43 to 10.13 cm
  left and from 9.01 to 6.26 cm right. See the [angle and collision
  comparisons](notes/standing-turn.md).
- **Render cadence.** Repeating the final replay at a 45 FPS cap gave 875
  distinct draws (median 22 ms) versus 1,640 draws at the 120 FPS cap
  (median 12 ms). Both produced 389 damage poses at 50 ms intervals. Across
  the standing-angle trials, the two runs agreed to 0.001 mm at all 73
  common draw times and 353 common damage times, at both ankles, both knees,
  the hips and the head.
- **Checked.** The linked subtick-hit test passed (`dba15690c9c0`). All 708
  executed Rust tests passed (3 ignored), including the new near-extension
  and thigh-axis regression. Clippy still reports the existing
  `manual_is_multiple_of` diagnostic in `hold_keys.rs`. Local playable
  executable: `survarium_skhid.standingknee.exe`. No release.

- **Played.** Both clients used SHA-256
  `0652344437505e9b2007a8a279eecd522f6b05622db030fc7fe07f9dcba5f3d2`
  in local Military Warehouses match `123d54a6` for standing flicks,
  strafing, jumping, crouching and shots. The server checker accepted all 12
  recorded worlds. The final executable loaded and saved all 12 dumps on
  each of two fresh kit configurations and over preceding worlds. The dumps
  include recent yaw and a settling foot transfer.

- **Historical corpus.** The server checker accepted 43,093 of 47,227
  checked worlds. The 4,134 refusals and 20 unchecked cases match the
  earlier baseline. In a separate comparison the native and host validators
  agreed on all 25,636 sampled worlds and their mutated copies (20 chunks).
  The check runner reported that inputs changed during this run and left
  the pass uncached. The final match above was checked separately.

## 2026-12-01 — planted boots and hip weight transfer on the stock 0.26 rig

The native solver holds the feet during a quick glance, steps after a held
turn and pivots through large turns. At an interruption it retains each
boot's current yaw, height and horizontal pivot offset. A two-link solve
preserves the stock thigh and shin lengths. A bounded hip shift distributes
the large-turn motion between the pelvis and spine. All inputs are causal.
World save and load now preserve a foot transfer past the end of yaw history.

- **Replayed.** The instrumented weighted client drew 1,536 poses across 19.443 s
  (median 12 ms, range 8–18 ms). It evaluated 389 damage poses at exactly
  50 ms intervals.
  Both directions of 30°, 60°, 94°, 135°, 180° and 360°, twelve consecutive
  30° inputs and a 94° glance reversed after 250 ms exercised the same code.
  The six traced joint origins agreed to 0.001 mm at all 32 common draw and
  damage times. At intermediate draws, reconstructing joint origins using
  the two damage samples and measured head yaw differed by up to 4.59 cm at
  the head and 10.30 cm at an ankle on single-input spins. This is a joint
  position diagnostic. See the [solver comparison](notes/standing-turn.md).
- **Native and host checks.** The linked subtick bullet regression passed
  (`74997e13e1a6`), as did `cargo:srp-validate` (`4162c7884efc`) and
  707 client tests (3 ignored). Clippy reported the existing
  `manual_is_multiple_of` diagnostic in `hold_keys.rs`. The updated native
  round-trip fixture passed all extension combinations on the moving-pivot
  build. The weighted variant uses the same snapshot encoding.
- **Played.** The two-client local matches `4c86713e` and `5f46af67`
  exercised the original and moving-pivot variants. The server checker
  accepted all 18 recorded worlds. Two clients then played the weighted build
  (`survarium_skhid.standingweight.exe`) on Military Warehouses in match
  `40c05f7e`. Both ran the same executable hash. Turns, strafes, jumps and
  shots were exercised. All 13 recorded worlds passed. Of 22 player states
  in 12 dumps, two carried a foot transfer (0x55), one carried recent yaw
  (0x54) and 19 had settled. All 12 dumps also round-tripped in the final
  executable with fresh kits and resync, with every optional snapshot
  combination (283 s, native harness with the recorded FFA rule).
  The full historical server check still refused 4,134 worlds, with 20
  unchecked, the same totals as before this experiment. These builds are local.

## 2026-12-01 — standing-turn experiment and pose cadence

- **Native implementation.** On branch `experiment/standing-turn`, the local
  0.26 client gives the standing hips and upper body separate turn rotations.
  The lower spine can bring the stock head sphere toward a path reconstructed
  from signed input. The chest retains weapon facing. Draw, damage and carried
  items use the same correction function. This first build used the authored
  legs. The subsequent native footwork trial is recorded above.
- **Reference games.** Bodycam Steam build 26975234, plugin `ALS_AnimBP`,
  calls `RInterpTo` in `UpdateAimingValues`. `TurnInPlaceCheck` compares angle
  and aim yaw rate and maps the angle to a delay. `TurnInPlace` selects signed
  90° and 180° clips using normalized yaw. Its multiplayer rate is unverified.
  Dirty Bomb build 3461293 configures `IpDrv.TcpNetDriver.NetServerMaxTickRate`
  to 60. The two-handed male and female turns cover 90° in 19 samples over
  0.60 s, the heavy variants in 25 samples over 0.80 s. They all store 30
  intervals per second. The 100 Hz value belongs to the demo driver.
- **Offline comparison.** On the stock rifle stance, the original 360° quick
  return produced a 22.9 cm head discontinuity at the signed half-turn.
  Signed quarter-turns, adaptive quarter/half turns, delayed planted turns
  and continuous swivels give different foot paths. In the scripted family
  trial, linearly interpolating the head centre from 20/60 Hz samples differed
  from the 1 ms trajectory by up to 1.63/0.31 cm for 180° and 8.21/2.46 cm for
  the single-input 360°. Both tests reversed the input after 250 ms and sampled
  ten phases of each cadence. The bullet code uses signed-arc reconstruction.
  These numbers measure linear sampling error on the preview.
- **Instrumented native replay.** At 800×600 with a 120 FPS cap, the local
  experimental build produced 275 distinct draw timestamps in the measured
  3.35 s window, median spacing 12 ms. The damage skeleton had 67 timestamps
  at 50 ms intervals. The first 175 ms of the 94° turn contained 14 draw
  timestamps. The head advanced at 606°/s through the middle of the turn.
  The standing correction ran on both paths. At seven exact timestamp matches
  including movement the head centres matched. On the standing out-and-back,
  36 intermediate draw samples were held out. Reconstructing head position
  from neighbouring damage poses relative to the player, with measured head
  yaw, gave 0.55 cm maximum error. Holding the preceding pose gave 5.54 cm.
  This compares pose paths; the experiment did not measure a new two-client
  shot or a full roster under load.

- **Validation.** Native linked `subtick-hits` passed (5c17b1343077).
  Host tests passed (705, 3 ignored). Clippy still reports the previously
  recorded `manual_is_multiple_of` diagnostic in `hold_keys.rs`. Built
  the separately named `survarium_skhid.standingturn.exe` for local testing.
  The experiment has no release.

## 2026-12-01 — audio review after the Rudnya listening match

An 8v8 Rudnya game with 15 bots exercised the preview. Its trace selected two room tags absent from the map. The point-proxy constructor (0x5A7ED) now clears its cached room alongside HUD and cone construction. The trace reports selection before native distance and voice checks. The 14 edited clips keep body contacts on a visual-only channel and play retail audio independently. All seven imported layouts now copy the selected donor profile, including ambience class, path and fades. Profiles with the same echo and different ambience remain distinct. The earlier preview was played; the reviewed fixes are unreleased.

On the tree integrated with main at `a9af48a66`, the native footsteps, room-acoustics (including nested gun layers), attachment, startup-memory and compound-ray-stack checks passed. The native contact fixture counted sound and visual branches separately on coincident, duplicate and ordinary events. Content editing and mapdata checks passed. All 123 environment records on the seven imported layouts matched complete donor profiles, with 80 ambient references resolving in the pinned pack. The patch crate passed 722 tests (three ignored); its Clippy check still flags the divisibility expression in `hold_keys.rs:96`, unchanged from main.

## 2026-12-01 — room coverage and independent movement audio

Patch 269 now reads each converted recording's pan flag, queries the authored
ambience emitter class, and takes a quiet footstep's room at its physical source.
The content manifest covers 299 match projects on 30 layouts. Earlier Survarium
layouts use retail volumes fitted to their collision, including the −7.277 m
Mamayev offset. Seven S.T.A.L.K.E.R. layouts use their own geometry and the
nearest retail room mix. `room-acoustics@5` adds 66 ambience files. Every
file from @4 is present with the same bytes.

Patch 101 plays the 24-frame retail sprint cadence independently of the 18-frame
body pose. The 46 mapped native clips retain their original bone data and native
timing. Eight run and crouch clips change contacts, and six sprint clips drive the
new sound clock. The two shared left-strafe clips select the left foot at frame
13 for the rifle animation set and frame 14 for the pistol set. The retail
equipment handler leaves domain-2 rustles silent, so
run clothing still plays only through the donor mixes.

The local executable and its focused native fixtures exercised the subscription,
both sprint cadences, both strafe contacts, duplicate delivery, panning, layered
ambience and quiet steps across a room boundary. All 299 packaged room tables
matched their sources. The native parser accepted a mounted room table for each
of the 30 layouts, including the 234 meshes on Military. All 5,946 mounted
pack assets matched the pinned pack. The mounted clips preserved all 46 sets of
bone curves and all non-audio channels.

Local preview SHA-256 values are
`54afa390f40869fdb8fe441b8dbe2c258e1f65d4cfb2d6855dec9dccd9c4b751`
for the executable and
`94f7ac70250009a04f8c38bb1307a510ce83c67d8d11af67e34b9d92e6a69f5c`
for the quick content archive. In-match listening and release are pending.

## 2026-12-01 — retail footstep mix

The corrected local preview uses the final 0.69d material pairs and sound resources.
It replaces the experimental gain adjustment described below. All 240 footstep pairs,
including 16 silent ones, matched the donor when read back from the mounted preview.
The 630 previously adjusted 0.26g files matched their original bytes. The reachable
mixes cover 81 composites, 148 collections and 1,871 recordings. Gains and the nine
authored distance curves matched the retail data. The port bakes pitch into recordings
because the 0.26g client lacks the donor playback pitch setting.

Patch 101 suppresses duplicate first-pass contacts from the HUD and body clips.
Six footstep model tests passed. Unicorn ran two same-timestamp events per foot in
the original executable and local preview, producing two plays and one respectively.
The local client and content builds completed. In-match listening and release are pending.

## 2026-12-01 — room acoustics and observer footsteps

Patch 269 adds room-tag filtering for composite sounds, listener ambience and the
donor's cross-room stereo behavior. The room-aware firing pack covers both views
and the existing muzzle states. The room edit carries 64 environments across nine
layouts and their matching donor ports. Observer footsteps have +3 dB of dry gain.

All 19 room model tests passed. Unicorn exercised positional and HUD shots, room
changes, map unload, ambience requests, cross-room stereo and nested composite
selection in the local preview executable. The nested playback cases also ran against
retail 0.69d. The client read all nine authored zone tables, including the 146-mesh
Fort table. All 923 layers of the 200 packaged firing composites matched the donor
on resource, tag, enabled state, distance limits and timing. The combined content
build applied the room and footstep edit to 847 files with zero unexpected differences.
`tools/check room-acoustics` passed. In-match listening and release are pending.

## 2026-12-01 — Wine 11.23 WoW64 startup

Implemented the startup fix (now patch 267) in a local build from `a2ee4ed35`, test revision 78.
Client SHA-256 `6dd3d9234356fb012e4645303fe0a5357a33c493bed11bf9070db8caad1e55d8`.
The region filler probes the final 64 KiB of a candidate ending at 0xffff0000
and counts it only when the OS can reserve it. The shipping exe failed twice
at that boundary on this workstation. [Allocation note](notes/startup_memory.md)

Native-tested in fresh prefixes on an RTX 3060 Ti, DXVK 2.7.1, with
`-minimum_resources_memory_size=768` and no maximum. Wine 11.23 Staging
ran recorded match `m4424.sur` past simulation time 124508 ms. Wine 11.8
Staging reached the login screen. Each initialized 536870912 and 268435456
bytes for managed and unmanaged resources. Logs are in
`private/wine-startup-20261201/boundary-11.23-replay-5k_iognc` and
`boundary-11.8-menu-yixtbujv` under the same directory. A second 160-second launch on Wine 11.23
with upstream DXVK 3.1.1 reached a replay event at 146966 ms with the same
two pool sizes (`boundary-11.23-dxvk311-aqhe42zo`). Both replay runs ended
at the test timeout with the process alive.

The same executable subsequently played the five most recent finished
recordings retrieved from the live server on December 1. Each ran from
the beginning at normal speed on Wine 11.23 Staging WoW64 and upstream
DXVK 3.1.1 on the RTX 3060 Ti. The three 16-place and two 20-place
recordings cover two maps and 4,326,600 ms of playback. All five timelines
advanced to the end and automatically rewound. Four game logs also show
events at or beyond the recording's final timestamp. All five reported
512 MiB managed and 256 MiB unmanaged with no maximum set. There were
no client crashes or Vulkan device-loss errors. The per-match observations
and log directories are listed in
`private/wine-startup-20261201/server-sample/tested.tsv`.

The linked hook passed `tools/check startup-memory`. The client crate passed
700 tests (3 ignored). Clippy stopped on the existing modulo expression in
`hold_keys.rs:96`. The verification covers offline playback and startup.
Live play, the reported GTX 1650 / GE-DXVK renderer abort, and native
Windows remain unverified. Local build only.

After integration with `8625674cc`, client build `c5be76d44` reached network
client creation on Wine 11.23 Staging and DXVK 3.1.1 with the same 512 MiB
and 256 MiB pools. The client was still running when the 40-second check ended.
Logs are in `private/wine-startup-20261201/merged-11.23-menu-q40rn3w0`.
Both linked checks passed (`startup-memory` and `subtick-hits`). The combined
crate passed 703 tests with 3 ignored. Clippy still reported the existing
`hold_keys.rs:96` warning.

## 2026-12-01 — easing large observer turns after the two-client trial

In match `19ef827e` the observer still saw large flicks snap with the first
50 ms implementation. The revised trajectory keeps small corrections on that
path and eases larger accumulated turns for up to 175 ms. The snapshot now
retains 225 ms to cover the same pose at a bullet crossing.

- **Measured with stock 0.26 animations.** Replayed two signed 94° inputs sent
  to the observer 250 ms apart. At a 45 FPS cap the largest measured change
  in projected head heading was 60.2° over 32 ms before and 21.8° over 36 ms
  after. Interpolating each measured heading trace to compare equal 22.22 ms
  intervals gave peaks of 41.8° and 13.5°. On the recorded consecutive turns
  during a jump, the respective equal-interval peaks were 41.6° and 31.9°.
- **Compared with the 0.69 movement branch.** On the same jumping input, the
  50 ms build's peak of 50.7° in 27 ms became 34.6° in 24 ms. The revised
  render and damage head centres agreed within 0.008 mm at 142 measured
  timestamps. The five timestamps shared exactly with the previous build
  had bit-identical root position and horizontal facing.
- **Crossing accuracy.** The linked native convex-ray test hits the curved
  path of a 94° flick in the following step and misses its chord. In an
  independent check, 14 stock standing-turn frames held out between pairs
  of measured endpoints agreed within 0.01 mm at the head. Across 51
  holdouts including jumping and landing, p95 was 1.53 cm and the maximum
  4.94 cm, at landing. The latter is a reconstruction of animated body
  motion between samples. Full-roster cost and network corrections remain
  unmeasured.
- **Played and restored.** Two local stock clients exercised turns, jumping
  reversals, strafing and shots in match `043eedcb`. All 18 uploads and
  dumps passed the server checker. Ten dumps round-tripped natively on two
  fresh kit configurations and over preceding worlds. All optional-record
  combinations passed with a 224 ms old turn in the linked fixture.
- **Checks and release.** The final linked bullet regression passed
  (`19820be2ea5c`). Client unit tests passed (703, with 3 ignored). Clippy
  reports the existing `manual_is_multiple_of` warning in `hold_keys.rs`.
  These are local test builds.

## 2026-12-01 — first 50 ms third-person turn build and bullet crossing poses

- **Implemented on the 0.26g client.** The third-person skeleton and damage
  skeleton share a 50 ms turn. The bullet query interpolates each hit shape
  between two poses captured on the simulation thread. The world carries the
  recent turn history for resync. [Implementation and crossing rules](notes/subtick_bullet_hits.md#rapid-third-person-turns-and-animated-hit-shapes-patch-266).
- **Native-tested.** `tools/check subtick-hits` passed, including a planted
  target moving into and out of a shot, the arc of a signed turn, body-part
  identity and wall occlusion. The stock-fixture world round-trip passed all
  combinations of turn, sights and Spring on fresh clients and resync.
- **Played with stock clips.** Two local clients entered Military Warehouses
  match `2e0b483c` and exercised turns, reversals, crouches, jumps and shots.
  The server checker accepted all 8 recorded uploads and 10 local dumps. The
  34,550 ms dump contains a signed turn in place 1. The ten dumps round-tripped
  natively on two fresh kit configurations and over preceding worlds using
  the map's free-for-all respawn context.
- **Tested with the separate 0.69 movement branch** at `6e170e93e`. Two clients played the same input trial in match
  `1a34da89` with the combined client and server. On the
  same recorded jumping turn, original presentation moved the projected head
  92.9° over 22 ms. The combined build's largest sampled change was 50.7°
  over 27 ms. Across 138 matched draw and damage timestamps, the largest
  head-centre difference was 0.0067 mm. All 23 timestamps shared with the
  baseline had bit-identical root XYZ and horizontal facing. Between-sample
  hitbox reconstruction has separate error. Full-roster frame cost and
  replication under packet loss are open measurements.
- **Release status.** Local test builds only. The feature has its own pending
  simulation change and requires integration testing again if either PR moves.

## 2026-12-01 — donor firing sounds and both factory-silenced SR-3Ms

Both SR-3Ms now use the same factory-muzzle rule as the 9A-91, Vector, suppressed
MP7s and VSKs. The compiled loadout table retained all 79,077 previously accepted
combinations. The stock and premium inventory icons were rendered from their
respective whole models and read back from their individual lobby atlas cells.

All 103 weapon firing lists were compared with the donor game config. Running the
local client executable's item cook in Unicorn with the packaged configs selected
the expected shooter and observer sound events in 127 loadouts, including the eight
factory silencers with a sight, a replacement muzzle, and after clearing the slot.
Room-dependent playback, in-match listening and release are pending.

## 2026-12-01 — SR-3M variants and replacement muzzle effects

The standard SR-3M has its original shot mix and nine muzzle devices. The premium
uses the Val shot mix and smoke. The two suppressed MP7s and both VSK-94s now
switch shot mixes with the same item-cook hook as the 9A-91 and KRISS Vector.
Unicorn exercised 28 loadouts with the packaged weapon configs and local client
executable, reading the selected sound for both the shooter and observers.
The mounted content audit covered 103 weapon configs, 54 muzzle devices and
204 whole and bare model configurations. Live firing and release are pending.

## 2026-11-30 — factory muzzle shot sounds

Implemented in patch 161's attachment hooks. The item cook selects the first-person and observer
shot on its private, relocated loadout config before publication. `tools/check attachments`
exercised the native hook in Unicorn for the factory muzzle, an optic, a replacement device,
removal, an ordinary weapon and an incomplete sound pair. A second Unicorn run loaded the
edited weapon configs into the local test client. Both views selected the original mixes on
the stock 9A-91 and Vector, the SR-3M/SR-2M and MP7 mixes with a replacement muzzle, and
the Val mixes on both SR-3Ms. In-game listening and release are pending.

## 2026-11-30 — snapshot animation validation

The shared `world-frame` reader now skips fixed-width animation fields together
and reads the exponent when checking a float, consuming all 32 bits. Patch 87
and the match server both use this reader. The baseline was `3dcc065f2`.

- **Host-tested.** `tools/check cargo:world-frame` passed 21 tests and Clippy.
  Old and new parsers agreed on all 464,083 frames made from the current
  corpus's 27,299 uploads and 16 mutations of each. The comparison checks each
  player and section's byte extent, or the refusal's part, offset and reason.
- **Server corpus.** `tools/check world-check` failed. On identical game data
  and 134 recordings, the baseline and candidate returned byte-identical
  reports. Both checked 27,279 worlds, passed 23,179, refused 4,100 and could
  not check another 20. Report SHA-256
  `9e92520e8e20869c96cdbb0d0be31dff93eb77e91c1745af4643c8141c42f337`.
- **Native-tested.** `tools/check world-drift` passed all 16 Unicorn chunks,
  totalling 5,688 worlds and their mutations through patch 87. The host and
  i686 agreed on 102,384 load calls. The runner skipped caching the result
  because its inputs changed during the run.
- **Play and release.** These measurements cover the parser and the native
  load hooks. A played live match for this parser change and a release are
  unverified.

On 501 captured worlds the median i686 CPU time to frame a world fell from
6.256 to 3.466 µs. The full-check timings and workload are in
[the performance investigation](notes/performance-026g.md). The reproduction
drivers, raw timings, old and new corpus reports, and native check log are
under `private/perf-hotspots-2026-11-30/world-frame/` in the main checkout.

## 2026-11-30 — shared Spring movement during world restoration

Battle Stance and boots use the aimed movement formula again. On revision 76,
one captured split at 25.400 s was reproduced by observing a shared Spring on
a discarded frame. The movement comparison now belongs to the player snapshot.
See [the native replay evidence](notes/artefact-skills.md#shared-spring-movement-at-25400-ms).

- Implemented in the shared Spring tick and the player save/load hooks, with both
  world validators and the server motion reader understanding the optional sample.
- Native hook tests cover gaining, losing and keeping the bonus across resync,
  late join and 70 ticks of rollback, plus an omitted place, a changed kit, a
  respawn and same-address construction. A legacy snapshot restores an unsampled
  baseline and round-trips without acquiring an extension.
- Played on the rebuilt client against a protocol bot in local match
  `0x5a1b9c28` on map 132. The nine server dumps round-tripped on fresh clients
  and over previous worlds. Client and host validators agreed on all 162 checks
  over those dumps and mutations. The server checker also accepted the nine
  uploads using the actual match traffic. Its two-player roster came from the
  packet logs because the recorder's six-player retention threshold discarded
  the original recording. The dumps are in `private/world-corpus/dumps/aimed-movement-sync`.
- Replayed `0x22ae4ed7` on the rebuilt client. The new fields record the Spring
  gain on places 13 and 14. All original world bytes match the majority after
  accounting for the extra roster slot. The server validator accepted 987/987
  uploads across the three reported revision 76 matches with their release data.
- The full corpus reported 4,100 refusals across 27,034 checks. Its refusal
  counts by reason match the preceding build.
- Merge review caught a comparison that depended on the native floating-point
  mode. With DAZ and FTZ enabled, the previous executable missed the transition
  from a saved positive subnormal to zero. The reviewed decoder and tick compare
  the stored bits. The native regression passes with both MXCSR settings,
  including a negative subnormal and both representations of zero.

## 2026-11-29 — tap and hold key bindings (patch 258)

On `feat/tap-hold-binds` (stacked on `feat/quick-slot-keys`), a key's hold is a second binding:
`rust/patches/src/hold_keys.rs` with three new lohook sites (`hold_keys.key` 0x23FE37,
`hold_keys.frame` 0x241170, `options.key` 0x2015E3), two engine rows (`engine_action_push`
0x242580, `engine_dependent_actions` 0x240170) and the Bindings window's and the hud's movies. See
[quick slots](notes/quick-slots.md), "Tap and hold", and `notes/client_patch.md` 3.120. This
addition does not move a migration gate.

- Implemented: the key machine, the hold table in user.cfg, the window's calls, the hud's charge.
  `tools/test-build 75 <folder> exe` built the exe; `tools/checks/movie.sh` built `main_menu` and
  `hud`.
- Tested: `cargo test -p patches hold_keys` passed 13 tests on an earlier state of the module
  (before the press index, the charge's 32-bit arithmetic and the table's tap field changed). By the
  owner's word (2026-11-29, checks at the release) nothing was run after that: no Clippy, no
  `tools/check`, no Unicorn, no Ruffle. `check_hold_keys_026g.py` (the `hold-keys` row) is written
  and has never run; `check_hud_options_026g.py`'s expected `root.srp_keys` and console variables
  were edited for the new lines and `srp_hold_binds`, unrun too.
- Added the same day: the hold time is each player's (`HoldTime`, the Settings' "Key hold time"
  slider, `srp_hold_time` in user.cfg, 0.2 to 1.0 s in steps of 0.05 s); `HOLD_TIME_MS` is its
  default. The exe and `main_menu` built again. The unit tests and both Unicorn checks were edited
  for it and neither compiled nor run.
- Played: the owner tests the first build (before the slider) locally; no result recorded here.
  Released: no.
- Handoff for the release: run `patches-crate`, `hold-keys`, `hud-options`, `item-hotkeys`,
  `localization`, `keys-window`, `quick-slot-activity-hud` and `selftest`; a first failure of
  `hold-keys` may be the check's own harness. In a game: a hold set in the Bindings window, a tap
  and a hold of that key, Alt+Tab while it is held, the hud's fill, user.cfg after a restart.

## 2026-11-27 — local grass and character resource checks

The local integration combines `d39e185bb` (including input summaries from
PR #2737) with the file checker from `562b21616`. Patch 218 uses report
kind 4 alongside the input summary at kind 3. Its loaded, frame and close
callbacks run after the input callbacks. The server compares the archived
startup configuration, map vegetation, base and patch indexes, and a sample
of character appearance assets. See [file checks](notes/file-check.md).

`tools/test-build 74 private/resource-check exe server` built the paired
local client and server. The same worktree’s `srp-game-data build` produced
the reference from the stock archive and the 55 local patches pinned in
`release/patches.tsv`. All 55 hashes matched. `srp-check-game-data`
accepted the database.

| Local artifact | SHA-256 |
|---|---|
| `private/resource-check/survarium_skhid.exe` | `e93f2b38ea9f5acc0147e01e8b0d4757355e450e4a7d0c9842a38434277205c8` |
| `private/resource-check/srp` | `8de09f85802fc45b045c18fd01993930a49112ef67eeb4adb69b5f660edc1464` |
| `private/resource-check/server-game-data.db` | `5cb96b38501e4496890643a476955017715e13634d8cfe17a6d95abd82f60067` |

The i686 client reader matched all 7,698 reference entries (1,368 MB) in
121 bounded requests over real local archives. Four original character
filenames contain spaces. The shared parser accepts them and rejects
control characters. A separate request for `v011e_level_03/day_2` matched
all 382 answers, including the archive tables. The client regression
changes equal-length outfit bytes and empties the grass layer. The server
regression checks the player’s log line names both affected paths.

The reviewed pair above includes main through `7bcf5d2dd`. The Wine fixture
used all 2,549,452 bytes of the built executable’s Rust arena, verified
against its PE section. The load, dispatch, tick and close hooks used real
Win32 reads of the stock archive and all 55 patches. The test intercepted
the match transport and verified all 383 answers (382 reference entries and
one missing file), across 12 parts and 1,272 ticks. A duplicate request
produced one answer. Closing and loading again produced a fresh offer.
The fixture and its output are in `private/resource-check/native/`.

The match server, wire parser, archive crate, Rust patches and moderation
reader passed their focused tests. The reader also passed against the local
launcher's combined log format. The native executable-report and mouse
hooks passed. The game and host world validators agreed on all 6,739
sampled worlds and their mutations. The broader world-corpus check
reproduced the earlier 20,357 passes, 25,435 refusals and 3,700 unchecked.
Of the 95 selected repository checks, 88 passed. Alongside the corpus,
the existing failure cases were the bot map count (17 vs 25), lobby bonus
rolls, Vostok anomalies, the second-sight view, the stock breath-hit
fixture and the weather pack’s `srp_lamps` comparison.

A separate loopback run used the local revision 75 executable and the
quick-build content patch and reference database produced by the checks.
The game reached the sign-in screen under Wine. A full match and native
Windows testing remain unverified. From the checkout, read the local
launcher's log with `release/moderate resources --log-file <setup>/runtime/server.log`.
Local builds only.

## 2026-11-27 — match input summaries integrated on current main

On `32b1952f4`, the attachment view uses position 7 on `game.tick`.
The input summary takes position 8. `tools/check patches-crate` passed
601 client tests (2 ignored) and Clippy. `tools/check executable-report-native`,
`tools/check attachments`, `tools/check cargo:srp-validate` and
`tools/check cargo:match-server` passed.
The Wine fixture rebuilt against this tree's arena passed foreground and
background input, an unchanged minute, match close and a new match. Output
is in the worktree's `private/input-report-build/rebased/smoke.log`.
`tools/check cargo:srp` passed the log-routing test and reproduced the
existing bot-map row count failure (17 rows, expected 25). Standalone
`cargo clippy -p srp --all-targets -- -D warnings` passed. Native Windows
and a played match remain unverified.

## 2026-11-25 — local foreground input reports

On base `9c16410b7`, client-report kind 3 carries cumulative injected key-downs,
mouse button-downs and movements during a foreground match. The match server
logs each connection and moment once in `logs/input.log`. The existing module
report retains kind 2. This addition does not move a migration gate.

- Implemented locally in the Rust arena, shared parser and match server.
  `tools/test-build 73 private/input-report-build exe server` built the local
  test pair, with the final exe built by retrying the exe part. SHA-256 of
  the exe is `43373975f0dc55e5baee7f8e4230976114204fb6f4b8327f4db104f5c5257fe6`,
  and of the server `cb4573e4c61f9d9048f5752f8aa6ece481bb17a9395c38190286dce52bb10600`.
- `tools/check patches-crate` passed the i686 tests (536 passed, 2 ignored)
  and Clippy. Wire tests covered exact length, part/moment bounds and retry
  keys. The match-server bench sent duplicate and wrong-match reports over
  its transport and checked the recipient counts and match state.
- Isolated Wine/Xvfb fixture with this build's actual arena, two windows,
  real Win32 hooks and `SendInput`, a stub game connection and a controlled
  minute clock. First minute had 1 key-down, 1 button-down and 1 move.
  Background input produced no minute report. End had 2/1/1 and the next
  match ended at 0/0/0. The fixture’s 1,775,308 arena bytes matched the final exe's
  `.srpx` byte for byte. Fixture and output are under the local worktree's
  `private/input-report-build/smoke/`.
- Broad checks also hit failures for the lobby modification-roll table and
  the bot-match map count. Both failures are present at the unmodified base
  (check cache keys `cargo:survarium 8c5b68c76916` and `cargo:srp b8ee5a66087f`).
  The world corpus also gave the same totals as previous runs, with 25,683
  refusals among 49,450 checked and 42 worlds unchecked. No world or
  simulation format changed. Native `world-drift` agreed on all 6,739
  sampled worlds and their mutations. The 0.21 weather content check found
  the existing `v021d_level_05/evening_2` `srp_lamps` mismatch. The
  `breath-hit` fixture expects unchanged stock bytes through 0x31D970.
  The six differing bytes are the base's `technical.breath_vibration` hook
  at 0x31D95B. The Freeze Tag fixture also saw the base's death animation
  resource query in addition to its frozen-body effect, as in the earlier
  `freeze-native-78ae9ec774f6` check log.
- Handoff for in-game verification: use the paired local binaries with a
  test match and inspect `logs/input.log`. Native Windows and a played match
  are unverified. Nothing was released.

## 2026-11-04 — resync retry clock PR reviewed and merged

Reviewed PR #1157 against main `7f73a839e`; no blocking findings. Preserving
the assigned-clock bound across unanswered generations prevents repeated
100 ms safety-margin accumulation. Added regressions applying timing payloads
through the client clock/generation model in all six delivery orders, and
rejecting ordinary/joined sends with an existing bound and full reply history.
The proposed production behavior is unchanged by this review.

Integrated head `58873b55b` passes 572 match-server tests (19 existing ignored),
one doctest, targeted match-server Clippy with `-D warnings`, and the diff
whitespace check. Merged as `5cc8ed055` at 03:07:23 UTC. Evidence and limits:
`private/clock-retry-review-20261104/`. These are server/client-model tests;
no native client, played-match or live deployment claim. Merged, not deployed;
no migration gate or plan decision changes. #1156 remains separate.

## 2026-11-04 — battery-marker PR reviewed and merged

Opened and reviewed PR #1193 on the owner's request, isolated from the dirty
workspace onto current main `1bb06e094`. Applied only the carry-state change,
the permanent regression and three native-observation rows; retained main's
newer research-marker code. No blocking review findings. Merged as
`7f73a839ecb16a26f607934da2c5737a0d11cf29` at 02:43:49 UTC.

The exact PR movie passes all 17 Ruffle assertions; current-main baseline fails
only hidden drop/pickup. Movie SHA256:
`09e8e8a5fe4a6194e41ded756ab33fd2b16bbcfaf625094433e5bd67059d71a8`.
ShellCheck and whitespace checks pass. Full `release/build-content 46` passes
on the isolated checkout, including all 18,773 manifest files, a local patch
and server game data. The earlier workspace-only Serbian failure is absent.
Evidence: `private/kube-battery-20261103/pr-regression-{baseline,fixed}/`,
`pr-content-build.log`, and `pr-content-validation-46/`. Scratch number 46
does not reserve or release a revision. The generated content also includes
other changes already on main; it is not a battery-only deployment package.

Merged and tested; not played, uploaded or released. Kube's native trigger
remains unconfirmed. No migration gate or plan decision changes.

## 2026-11-04 — battery-marker UI fix integrated locally

On the owner's go, moved `modifier_visible` consumption in
`HUDIconLayer.set_player_icon_props` before the visibility/filter gates. Partial
carry-state updates now reach the marker even when hidden. The existing setter
only changes its battery child; it does not reveal the marker or whole HUD.
No executable, simulation, revision or release-manifest changes were needed.

Added `scripts/player-marker/check.sh` and `BatteryMarkerHarness.as`: 17 checks
against the source-built movie in CPU Ruffle/lavapipe. The baseline fails exactly
the hidden-drop and hidden-pickup assertions; all 15 controls pass. The fixed
movie passes all 17. ShellCheck and Bash syntax pass. Evidence:
`private/kube-battery-20261103/regression-{baseline,fixed}/ruffle.log`;
fixed movie SHA256
`21862deb5cc9789d8f36a65714d045173d7c3dd3e00171bc0e95f47b289a898e`.

`release/build-content 46 --out private/kube-battery-20261103/content-validation-46`
rebuilt `player_icons.swf` with that same hash, then failed in the unrelated
`serbian-1.json` edit on missing `st_srp_equipment029_*` translations. Full log:
`private/kube-battery-20261103/content-build.log`. No content patch was made;
46 was only a scratch validation argument, not a reserved or released revision.
Implemented and movie-tested; not played or released. The native reachability
limitation below remains: this fixes the reproduced Flash contract bug, without
establishing Kube's historical cause. No migration gate or plan decision changes.

## 2026-11-04 — battery-marker reachability correction and side-effect checks

The owner challenged the hidden-marker explanation and asked for an in-game
reproduction. Further native inspection shows that ordinary off-screen or dead
players return before the carry-modifier comparison: `player::render_name`
branches at 0x1F2B7C, and failed projection returns at 0x1F2C0C. Successful
projection sets visible at 0x1F2C25 before the comparison at 0x1F2D7E. Thus
looking away while a teammate drops a battery, then looking back, is **not a
verified repro**: the ordinary path can send the current modifier on return.
The earlier harness injects a combined `visible:false,modifier_visible:false`
update. Reachability of that combination in Kube's actual native execution
remains unproved; the candidate must not be described as his confirmed fix.

Expanded Ruffle checks (`private/kube-battery-20261103/MarkerCases.as`) reproduce
both stale-on after hide/clear and missing-on after hide/pickup. The candidate
fixes both. Ten control checks pass on baseline and candidate: ordinary pickup
and drop, reveal with current modifier, hidden player/enemy/object visibility,
and whole-HUD hiding. The real object renderer has neither textField nor
icon_box, so the candidate's additional setter call there is a no-op. Recreating
an existing marker id leaves the old child attached on both versions: a separate
UI lifecycle observation, not a demonstrated cause of Kube's moving marker.

`ManualBattery.as` and `repro.sh [baseline|candidate]` provide an interactive
UI-only repro, keys 1/2/3 and 4 to explicitly clear. The candidate is still
private, not applied, packaged, played or released. Next investigation must
establish a native event sequence or capture the actual Flash feed before
claiming an in-game repro. No migration gate or plan decision changes.

## 2026-11-03 — Kube battery marker investigation (no migration gate change)

The owner reported Erik seeing a battery above Kube despite empty hands, and
authorized packet inspection. Match `0x4a96f894`, revision 45, Erik place 8,
Kube place 12: the completed recording has 1,188,694 records, 418 reconstructed
worlds, no decoder errors and a closing dropped-record count of zero. Both
players' final server summaries report zero resyncs and zero unacknowledged
relays/roster changes. Erik's 16,066 and Kube's 15,919 comparable reported hash
ticks all match the majority. This does not establish absence of network loss.

The captured static profiles decode 16 times without errors; Kube has 21 items.
The observed version-8 player prefix and native inventory layout allow 388
Kube states to be walked (zero game/hit effects in these samples), with the
world tick and carried battery's owner/container cross-checked. At ticks
744750 through 789750, all 20 samples show no carried item. The recording
contains simulation state, not Erik's Flash calls or camera visibility.

The native marker feed emits changed properties and clears its dirty flags.
`HUDIconLayer.set_player_icon_props` ignores `modifier_visible` when the same
update has `visible:false`. A subsequent visible update omits the unchanged
modifier, retaining the old battery. Ruffle/lavapipe reproduces that sequence
with the current source's movie. An isolated candidate that applies the
modifier before the visibility gate clears it in the same harness.

Evidence and candidate diff: `private/kube-battery-20261103/`. The candidate
is private, compiled and harness-tested, not applied to production source,
packaged with build-content, played or released. The exact visibility sequence
on Erik's client is not captured, so this is a reproduced mechanism consistent
with the report, not a proven historical UI trace. Plan decisions are unchanged;
no migration gate advances. Next: integrate the candidate with a permanent
movie regression, run the affected movie/content checks, then release only on
the owner's go and verify in a game.

## 2026-11-03 — live match packet investigation (no migration gate change)

Follow-up: reviewed and merged bullet-bounds PR #1154 at `cf008376c` on
2026-11-03 21:13:54 UTC, integrating main through `5dff25a97`. The native
bounds regression, eight world fixtures in three load/save contexts, 22 replay
tests, session Clippy and arena checks pass. The default full-client self-test
finishes with two existing Medic static-check failures; direct native Medic
entry checks verify correct stack cleanup. An existing generated-comment
mismatch and unavailable Windows API checks remain documented. Repeated
embedded-server variants were stopped after the affected default build completed;
no full-matrix success is claimed. Exact evidence and limitations are in
`private/lag-20261103-3b1300f3/review-1154.txt`. Merged, not played or released;
no migration gate advances, plan decisions or live changes.

Investigated match `0x3b1300f3` for three players (A, B and C),
all reporting client revision 45. Final server summaries show 1, 56 and 55
forced resyncs respectively. The complete recording contains 1,069,007 records,
no parser errors and a closing dropped-record count of zero. This is recording
integrity evidence, not proof of zero network loss. At tick 256350, player B
and majority peers have byte-identical worlds except five missing bullets.
Player C repeatedly shares player B's nonmajority hash. Separate shared input
arrival delays also occurred; the packet evidence does not give all three
players one proven cause.

The existing, unshipped `3c5832486` bullet-bounds fix is the strongest candidate.
A native diagnostic classifies precisely the five missing bullets below the
reference map bounds, but uses revision 44 code and revision 43 map resources;
exact revision-45 equivalence and historical runtime bounds remain unverified.
This was operational analysis, with no new production implementation, fix play
test, release, restart or migration gate advancement. Plan decisions are unchanged.
Evidence, scripts, identities, limitations and next validation are retained in
`private/lag-20261103-3b1300f3/report.txt` at repository root (private/ignored).

## 2026-11-03 — T2 safe Rust native projection driver

The native projection loop, history/pool parsing, engine effects, confirmed-input
wrapper and before-send restore now execute in Rust. The C projection/runtime
files contain ABI forwards; the C disconnect/restore bridge is removed. This
completes the next ownership transfer, not the full migration or actual-game
gates. Nothing was played, released, committed or pushed.

### Implementation

- `vostok::native_projection::history` parses constructed input/received-vector
  bounds, history/membership and bounded pools through generated fields. It
  preserves the native absolute-time, grid, horizon, predecessor, duplicate,
  free-capacity and no-eviction guards. Thirty field rows describe the already
  exercised layout; no new engine function or calling convention was invented.
- `native_projection::move_world` is a safe handler. A scoped Baseline abandons
  itself on early return; a scoped Collection owns journal cleanup on exit. It
  drains installed keys in reverse order while the native world remains current,
  including peer-only cancellation. World retirement stops later engine reads/
  calls. Insertion, replay and removal use the existing generated engine bindings.
- Typed `NativePeers` retains the captured connection scope and shares existing
  Round requests/eligibility ownership. The driver calls the safe packet handler
  and typed networking APIs directly, without C callbacks or private byte buffers.
  The projection owner and journal from the preceding checkpoint remain sole
  owners; no second state machine or native history representation was added.
- Native confirmed-input arguments are copied once from a private nine-word ABI
  buffer. The original native call retains all flags, precise/off-grid times and
  return codes. Its `actual_time` output is copied only after native success and
  a surviving world scope, before eligibility callbacks. Before-send copies the
  native core identity before restore. The existing lifecycle forward orders Rust
  projection invalidation before Rust match lifecycle.
- Rust connect/disconnect now sequence restore and retirement directly. The
  pre-restore connection epoch is retained across callbacks, so a replacement
  connection survives old completion. Private plan/finish and owner-step exports
  remain compatibility/test interfaces; production no longer sequences through
  them. C contains no networking/projection state, field reads or effect loops.

### Validation

- The targeted Rust projection/pool run passes its then-existing 23 lifecycle,
  identity reuse, unmapping and peer-loss cases. The final full native run adds
  three direct comparisons with untouched native `change_input` for precise time
  and native flags, plus a before-send restore case. The final native lane passes
  **27 projection cases**, **45 connection, 51 socket, 32 round, 121 login and
  58 crypto cases**, plus peer lifecycle, actual native pool/replay/correction,
  history guards, stall and resync checks. Maximum observed emulator stack is
  **61,768 bytes** within **96 KiB**; this is the bound observed in these cases,
  not a universal game-stack proof.
- Native Clippy with `-D warnings`, formatting/layer checks, eight hook-generator
  tests and hook/engine generated-file checks pass. A lint caught a modulo form;
  the fixed code uses `is_multiple_of`. The layer check rejected a bitmask spelled
  like an address; expressing it as `!(1 << 31)` keeps the meaning explicit.
- Wine 11.8 Staging passes the same real UDP/CNG, input/quarantine, resync,
  eligibility/query release, DNS/receive/close/send callbacks and real OS thread
  gate cases. Restore-reentry now enters the actual Rust restore effect, with
  only engine replay substituted. Both explicit disconnect and outer reconnect
  retain the replacement connection. Wine does not execute native history pools.
- The native pool fixture now constructs actual Rust connection/round owners and
  substitutes only SDK clock availability and the engine player query. It uses
  a controlled wall-zero fallback and an Opening socket; Windows/Wine supplies
  the separate real-I/O evidence. The first full native run exposed an emulator
  fixture regression: installing this setup in default `hint()` changed the
  independent round tests' clock/probe baseline. Making it explicit as
  `hint(native=True)` preserves that baseline. No production code changed in
  response to this failure; no failing assertion was weakened.

### Reproduction

Ignored artifacts:
`private/rust-client-transition/20261103/native-projection-driver-v2/` and
`private/rust-client-transition/20261103/windows-projection-driver-v1/`.
Both capture **309 inputs**, over HEAD `8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1`.
Archive SHA256:

- Native v2: `80342726869bb12bc2925d1f935995e17a4f79cff8256d9db2c2a6497941acda`.
- Windows v1: `d87639d796900b8547d541676971ad3cef6057d219264203381606cc58174c74`.

`native-projection-driver-v2/windows-source-delta.json` records the two differing
emulator fixture files. Windows v1 predates only the explicit projection-fixture
setup fix; its production and Windows-fixture sources match the current/native-v2
inputs. Archive members and those mappings were verified. Failed native v1 is
retained for diagnosis, not acceptance. Concurrent medical changes include a
31st generated hook; the archive captures them, but these tests do not validate
that feature's behavior.

Arena **581,766 bytes**, base `0xa42d000`, SHA256
`b52dd31693bcb347c1022eb8602b44ed2dfa69754df836d1bece25f9050c453e`.
Rust code/data/state: `0x2938c` / `0x2c964` / `0x74`; C peer code: `0x685`,
no C state block. The lock is current. This work did not change a revision,
content manifest or simulation-change row.

### Next session

1. Audit the installed P2P path and actual-game matrix from the canonical plan.
   The source cutover has reached Rust-owned networking and temporary projection;
   do not substitute more helper rewrites for real integration evidence. Retain
   the native engine behind its scoped adapter. Use the isolated local-client
   launcher/capture tools, never a live release or the player's profile.
   Read-only preflight found the default local-client configuration points to
   existing `private/local-clients/rev38-game`, `prefix-template`, and
   `private/wine-keyboard/runtime/bin/wine`. Presence is not executable/resource
   identity or an inactive-prefix check. No local installation/profile was changed.
2. Continue the unblocked T3/T4 work: shared client-direction protocol envelopes
   and reliable match transport. `net-protocol` already contains ACK/framing/time/
   input primitives; inspect their current state and server transport consumers
   before introducing another codec/owner. T1 world-lifetime/storage contracts,
   T5–T8 and actual-game acceptance remain open. Native engine-internal arbitrary
   recursive world mutation is not proved by a current epoch or these fixtures.

## 2026-11-03 — T2 Rust projection state and removal journal

Transferred the temporary native projection's mutable state to Rust. The C
`native` global and `peer_prediction.state` arena block are gone. Rust owns the
pass phase, world-lifetime epoch and bounded reverse-removal journal. C still
parses native history/pool fields and sequences engine effects; that remaining
driver is the next port. T2 and the complete plan remain in progress. Nothing
was played, released, committed or pushed.

### Implementation

- `client-runtime::projection::Machine<W>` is native-independent and has one
  total transition function. Baseline, Collecting, Inserting, Rendering, Removing,
  Discarding, Projected and Restoring carry their phase-specific data. A separate
  private Journal owns at most **160** installed inputs awaiting removal. It
  rejects duplicate/capacity overflow before native insertion, records only
  accepted insertions, and retains a discard until its completion is acknowledged.
  Reverse cleanup completes before Projected can be published or restore begun.
- `vostok::native_projection` holds this non-Copy owner behind the existing
  Runtime/Owner gate. Generated exports copy opaque core identity, typed inputs
  and epoch tokens. No engine pointers or Rust mutation loans survive effects.
  Every phase is invalidated by the existing same-thread core lifetime hook.
  Only the native move/input entry can begin an idle scope; incidental queries
  and teardown cannot bind an uninitialized runtime.
- The C driver checks the captured epoch after baseline move, insertion,
  projected move, removal and restore. It stops before later memory access when
  reset/destruction owns cleanup. Old completions cannot clear a replacement
  owner at the same core address. An interrupted restore also stops an outer move
  or confirmed-input call from entering the retired core.
- Peer-only cancellation is different from native-world retirement: already
  inserted temporary nodes must be removed from the still-live history. The
  driver now drains Rust's journal before leaving this path, instead of returning
  early and leaving a speculative node in confirmed input lists.
- The first enum layout moved the entire journal between variants, increasing
  linked code to `0x3ab70`. Keeping the Journal as an independently owned object
  in place reduces final Rust code to `0x27c00`. Its meaning never changes:
  installed nodes awaiting removal, empty before collection/after cleanup.
  The supported ABI and tests are unchanged by this storage adjustment.

### Validation

- **32 client-runtime tests and two compile-fail doctests** pass on both host and
  i686, including four new projection cases for reverse order/restore sequencing,
  refused inserts/aborted collection, duplicates/capacity and retired-world
  identity reuse. Affected pure/native Rust Clippy with `-D warnings`, formatting,
  layer checks, eight hook-generator tests and generated-file checks pass.
- The targeted native projection run passes **23 cases**. These inject reset and
  destruction after baseline, real input insertion, projected move, real removal
  and restore; each either unmaps the old core/history or publishes a replacement
  owner using the same core identity. Old C continuations neither read unmapped
  memory nor complete transitions against the replacement. A peer-only loss
  after insertion removes the node without an extra projected move. Confirmed
  input handling stops when its preceding restore retires the world.
- Full native lane passes the **23 projection cases**, **45 connection, 51
  socket, 32 round, 121 login and 58 crypto cases**, plus peer lifecycle, native
  pool, confirmed-correction, history guards, stall and resync checks. Maximum
  observed emulator stack remains **61,768 bytes** within **96 KiB**; that is
  the maximum of these executed cases, not every possible game path.
- **Wine 11.8 Staging** passes real UDP/CNG and all prior connection/packet driver
  scenarios. A new actual Windows thread cannot observe an in-flight insertion,
  invalidate the main thread's owner or authorize effects. The main thread then
  completes journal removal and rejects an old restore completion after replacement.
  Wine's networking fixture substitutes native engine effects; the native pool
  suite separately exercises actual 0.26g insertion/removal. Neither is full game
  acceptance or a proof that native engine internals survive arbitrary recursive
  world operations. Callers must honor the scoped adapter's native entry contract.

### Reproduction

Ignored artifacts:
`private/rust-client-transition/20261103/native-projection-v1/` and
`private/rust-client-transition/20261103/windows-projection-v1/`.
Both contain the same **307-input archive**, SHA256
`a0f0b9f9cde1ce7a3250618b602863cb8155fa26f4ba4dd4fd1ab27972651063`,
over HEAD `8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1`. Current selected sources and
archive members match the reports' hashes. Concurrent medical sources are
included; networking checks do not validate their feature behavior.

Arena **573,574 bytes**, base `0xa42d000`, SHA256
`e93dc09035268b3ed3c5870418b9254299b7ec13c468f1461ecbea0f170d9dec`.
Rust code/data/state: `0x27c00` / `0x2c964` / `0x74`; C peer code: `0xf83`,
with no C state block. The arena lock is current. No revision/content/simulation
row was changed by this migration.

### Next session

1. Transfer `peer_prediction_native_026g.c`'s native field parsing and engine
   effects into typed `vostok` operations, and its projection loop into a safe
   Rust handler. Use generated fields/functions and this sole projection owner.
   Preserve native pools, exact insertion-result meanings (including rewrites),
   off-grid confirmed inputs and all current history guards. Do not replace the
   native engine with test models. Existing callback cases must execute through
   the new driver; extend effect coverage where the new boundary requires it.
2. Once native restore runs in Rust, remove the C disconnect/restore bridge while
   retaining its captured connection epoch. Keep the actual-game acceptance
   matrix and the remaining T1/T3/T4–T8 requirements open. General recursive
   native-world mutation is not authorized by a current epoch alone.

## 2026-11-03 — T2 typed connection effects and projection queries

Connect, lifecycle and projection-facing networking decisions now execute in
Rust through generated exports. C's runtime adapter consists of ABI forwards and
the short disconnect/restore bridge. This is another implemented slice of T2;
the separate native projection owner, real-game acceptance and the rest of the
canonical plan remain open. Nothing was played, released, committed or pushed.

### Implementation

- `vostok::peer_connection::Connect` selects the independent login owner, starts
  peer/socket scopes, publishes Opening before DNS and commits Opened only for
  the captured epoch. Typed login selection and socket construction share their
  implementation with the existing private byte exports. The port preserves
  opt-in behavior, low-word native port parsing and mailbox consumption before
  rejecting port zero. An occupied coordinator refuses a new connect.
- Disconnect planning copies only captured epoch8/optional restore core4. C
  invokes the remaining native `pp_restore`, then Rust finishes retirement only
  for that epoch. A restore callback can retire the old world and establish a
  replacement; neither finish nor the outer connect can replace that new scope.
- Typed lifecycle handles matching Binding/Running reset and destruction.
  Binding cancellation retires construction before Ready can read the world.
- Projection queries consume typed player/time/input values and share the
  existing Round and eligibility owner. Confirmation copies its private input
  before eligibility callbacks. Frame output is copied only after current-scope
  checks. Capture/frame/disconnect outputs may be uninitialized C stack storage;
  the adapter writes through raw pointers without creating Rust references to
  uninitialized values. Native pointers remain behind the existing effects.
- No engine function, hook site, protocol format or additional state owner was
  introduced. Generated export metadata, hooks and arena lock are updated.

### Validation

Native checks pass **45 connection boundary cases**, **51 socket, 32 round,
121 login and 58 crypto cases**, plus peer lifecycle and native pool/correction
scenarios. The added cases exercise capture/current/empty-frame output, client
selection and wrong-thread refusals with unmapped private pointers; Binding
cancellation now uses the actual lifecycle export. Maximum observed emulator
stack is **61,768 bytes** within **96 KiB**; this measures the executed cases,
not every production path. Wine 11.8 Staging passed with real UDP/CNG and the
established native engine-effect substitutes. Both new restore-replacement cases
pass: explicit disconnect and the initial disconnect inside connect preserve the
new connection, including its match identity and server endpoint. Existing
positive frame/confirmation, DNS cancellation, reset/destroy during Ready,
receive/close/send reentry and bounded driver scenarios pass through the new
Rust effects. Native Clippy (`-D warnings`), formatting/layer checks, eight hook
generator tests and current hook/engine generated-file checks pass.

### Reproduction

Ignored artifacts:
`private/rust-client-transition/20261103/native-connect-v1/` and
`private/rust-client-transition/20261103/windows-connect-v1/`.
Both capture the same **302 source inputs**, verified against archive members
and the current tree, over HEAD `8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1`.
Archive SHA256 values (archive metadata differs):

- Native: `19997cc7bbd4ce4c4c9a5b71037eaedf099bf4d1202bef4e0d8ee5e07f1c2892`.
- Windows: `bcf8cf0b96b4f15ae10652c61a8f1505adadf22cfee431e523b67a8eff5874ef`.

Arena **573,574 bytes**, base `0xa42d000`, SHA256
`aa2da9d8c97d9a1e1ce2b3f95b56c2cfcdad1544c6fee6a246cb633ba23726c7`.
Rust code/data/state: `0x26248` / `0x2c1a4` / `0x74`; C peer code/state:
`0xe2c` / `0x14`. No revision/content/simulation row was changed by this work.
Concurrent medical sources are in the archive; their feature behavior is not
validated by these networking checks.

### Next session

1. Port the native projection/restore owner in
   `client-patches/peer_prediction_native_026g.c`. Its current lifecycle hook
   clears only Projected: prove cancellation during insertion, projected move,
   reverse removal and restore before retiring it. Reuse the Rust connection,
   Round, Socket and native eligibility owners; do not create competing state.
2. Keep the captured disconnect epoch across native restore until that owner is
   ported; the new Wine callback cases must continue to pass after removing the
   C bridge. Do not infer full native world safety from those substitute effects.
3. Resume remaining T1/T3/T4–T8 gates and the actual game acceptance matrix from
   the canonical plan. T2 is still in progress; fixture success is not play.

## 2026-11-03 — T2 safe Rust packet driver

Moved pump and publication loops out of C. Generated `pp_rust_pump` and
`pp_rust_publish` now enter the safe `peer_connection` patch module; C's
`pp_pump`/`pp_publish` are forwarding functions. The preceding engine-effects
transfer was concrete progress; this turn installs the packet driver using those
effects. Native and Wine validation pass against one reproducible source/image.
The complete goal, T2 real-game acceptance and T1/T3–T8 remain open. Nothing was
played, released, committed or pushed by this work.

### Implementation

- The safe handler sends the optional hello, iterates admitted probe players,
  receives at most 32 datagrams, handles control replies and sends admitted
  publication tickets only to native-eligible players. It contains no unsafe
  code, raw addresses or serialized private-ABI buffers.
- `vostok::peer_connection::traffic` holds a copied captured connection scope.
  Each SDK/engine/crypto operation checks that scope afterward; old work cannot
  switch to a new match/socket. Hello is consumed once; per-player signing still
  uses the Round's one-attempt ticket. Failed nonblocking sends are not retried
  or treated as a reason to retire an otherwise current channel, preserving the
  prior behavior. Destruction during send stops the pump before receive.
- Typed round requests and typed socket send/receive share their implementation
  with the existing private byte entry. This keeps credential-loan failure,
  reentrant invalidation, deferred socket cleanup, malformed-source accounting
  and stale-output rejection in one place. The bounded socket datagram exposes
  only its admitted length and optional parsed endpoint.
- Native pump preparation and publication admission are shared typed operations;
  their existing private snapshot exports remain for compatibility/tests. No
  new state owner, wire format, engine function or hook site was introduced.
  C still sequences connect/disconnect/reset and provides projection bridge
  wrappers. Its separate native projection owner remains unported.

### Validation

- Native checks pass **33 connection/effect boundary cases**, **51 socket,
  32 round, 121 login and 58 crypto cases**, peer callback retirement and native
  pool/correction scenarios. Four new driver-entry refusals cover wrong world/
  wrong thread with unmapped native input. Maximum observed emulator stack is
  **61,768 bytes**, within **96 KiB**. This measures the executed native cases;
  it is not a universal game stack bound or a measurement of every Wine path.
- **Wine 11.8 Staging** runs the actual Rust driver with real UDP/CNG and the
  established engine-effect substitutes. A queue of 33 malformed datagrams
  causes exactly 32 receive calls in one pump; the next consumes the remaining
  packet and then observes would-block. A callback inside the hello send destroys
  the connection: the pump returns refusal, does no subsequent receive and closes
  the active socket once on return.
- All prior direct-input, endpoint/quarantine, resync, stale query/final-release,
  DNS, receive/reset, close/reconnect, inaccessible Ready world, inaccessible
  publication input and stale admission cases still pass through the Rust driver.
- Native Clippy with `-D warnings`, formatting/layer checks, eight hook-generator
  tests and current engine/hook generated-file checks pass. The first metadata
  attempt used a void export, which this generator rejects; the final publication
  entry uses its supported `u32` accepted/refused result, ignored by the legacy
  void C caller. No generator extension was needed. The accepted lanes below
  were run only after that correction and the arena rebuild.

### Reproduction

Ignored artifacts:
`private/rust-client-transition/20261103/native-traffic-v1/` and
`private/rust-client-transition/20261103/windows-traffic-v1/`.
Both contain the **same 300-input archive**, SHA256
`bb0d0ec6296f6ff6636c296868107657ee85a82ff75be48b1e9e9f75adc797a9`,
to overlay on HEAD `8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1`. Reports include
commands/tools/member hashes; current selected sources and archive members were
checked against those hashes. This includes the concurrent medical sources,
whose feature behavior is not validated by these networking tests.

Arena **573,574 bytes**, base `0xa42d000`, SHA256
`ece0067d053565c86a440509afcbbb4043da8ecde08aa5c1f9f4dd3dba0493cf`.
Rust code/data/state: `0x25938` / `0x2c1a4` / `0x74`; C peer code/state:
`0x1488` / `0x14`. The generated lock is current. No revision/content/simulation
row was changed by this migration work.

### Next session

1. Transfer the remaining C connection effect sequencing and projection-facing
   capture/current/status/frame/confirmation wrappers to typed Rust APIs. The
   disconnect path still calls the separate C `pp_restore`; preserve its captured
   epoch check after restore until the projection owner is migrated. Keep the
   existing shared Round/Socket/connection owners and safe packet driver.
2. Migrate the native projection/restore owner with lifetime tests for insertion,
   move, restoration and reverse input removal. The current C lifetime hook only
   clears its Projected state; do not assume that proves reentrant insertion or
   restoration safe. Treat copied identities as insufficient for native access.
3. Complete isolated full-game acceptance and the broader T1/T3–T8 work. There is
   no release or player-facing restart authorization in this plan.

## 2026-11-03 — T2 Rust runtime engine effects

Transferred pump state reads, player query/reference cleanup and native input
capture/admission from `peer_prediction_runtime_026g.c` into
`vostok/peer_connection/effects.rs`. The production arena builds and affected
native/Wine suites pass. The preceding turn made concrete Ready-construction
progress; this turn removes the remaining direct engine reads and player effects
from the C networking runtime. Its copied-buffer packet loops and the separate
C projection adapter still remain. No full game, release, commit or push occurred;
T2 and the full T1/T3–T8 migration remain open.

### Ownership and behavior

- Generated `pp_rust_pump_scope` checks the current thread/world, copies
  generation/resync/frozen values, performs required reset/Ready and returns
  captured peer/socket epochs only for a surviving, unfrozen Running scope.
  A canceled Ready cannot lead to a later frozen-field read. C's pump uses only
  those captured epochs and copied packets.
- Generated `pp_rust_available` checks peer status/current scope, invokes the
  generated native player binding, owns its returned intrusive reference in
  `PlayerLoan`, and drops it before the final epoch check. The count is decremented
  atomically and final release uses the engine-function library. No player pointer
  escapes. Replacement during query or release cannot prove stale eligibility.
- Generated `pp_rust_publication` copies all selected native input fields before
  calling the clock/provider, parses the player and captures time/value, then
  admits publication in the existing Round. It returns peer/socket epochs,
  wall time and the existing one-attempt ticket. The precise flag still uses only
  its native low byte. Rejected outputs remain untouched. C's send loop consumes
  the ticket and never rereads the native input.
- Typed peer status/publication helpers share the same underlying transition
  implementation with the existing byte entry. There is no second peer state
  owner. Six generated field rows reuse the prior C offsets; no new native
  function/ABI was discovered. The private ABI is in the runtime header.

### Validation and fixture boundaries

- The complete affected native suite passes **29 connection/boundary cases**,
  **51 socket, 32 round, 121 login and 58 crypto cases**, peer callback lifecycle
  and native pool/correction checks. Added effect-entry cases refuse wrong world,
  wrong thread and invalid player before accessing deliberately unmapped memory;
  private output remains untouched. Maximum observed stack: **71,080 bytes**
  within the fixture's **96 KiB** budget, not a universal game stack bound.
- **Wine 11.8 Staging** exercises the actual Rust effects with real UDP/CNG.
  The old query/final-release replacement scenarios now execute the Rust
  reference owner. It also verifies frozen-pump refusal, protects a publication
  input with `PAGE_NOACCESS` from the clock callback and verifies its copied wire
  packet, and destroys a connection during that clock with no admission output.
  Existing Ready, DNS, receive/reset and close/reconnect scenarios still pass.
- The Wine fixture substitutes engine effects at their generated calling
  boundary: direct thiscall query at its metadata address, and the arena C ABI
  release entry. It does not execute the real game's player query/destructor.
  The separate **55-function engine ABI** suite passes, as do eight generator
  tests, current generated-file checks, layer checks, formatting and affected
  pure/native Clippy with `-D warnings`.
- Two Wine setup attempts failed before behavior acceptance: the first assumed
  a direct thiscall had an arena symbol; the second correctly refused to overwrite
  an occupied native address. The final runtime fixture is linked at `0x100000`
  with a reserved PE buffer covering that query and the IAT before CRT allocation.
  It checks actual buffer bounds before installing a stub. Other Wine fixtures
  keep their earlier image base. Production binding/arena code was unchanged by
  those fixture fixes.

### Reproduction

Accepted reports under ignored `private/rust-client-transition/20261103/`:

| Directory | Source archive SHA256 (299 selected inputs) |
|---|---|
| `native-effects-v1` | `33abbffaab7baeea8c5cb9daab89728030a9e0cde57de38715b9612a10265cdd` |
| `windows-effects-v3` | `42132e0072c221b34243224ce422c8e99b3b18c323a1a99dbade7779d094577a` |

Overlay each archive on HEAD `8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1`.
Archive/member hashes were checked. The native run predates three Windows-only
fixture corrections (`check.py`'s Windows branch, `peer_windows.h` and the Wine
runtime test); all production/native-test sources still match it. The accepted
Wine archive matches every current selected source. `effects-current-mapping.json`
records this distinction. No native rerun was needed for Windows-only corrections.

Both lanes use arena **569,478 bytes**, base `0xa42d000`, SHA256
`8c4ec67fee0d5e2287fdd2f39b8c5739e9c7de178957a7c9150e6d15a5acbf50`.
Rust code/data/state: `0x24ccc` / `0x2c1a4` / `0x74`; C peer code/state:
`0x19d8` / `0x14`. The lock was regenerated. Concurrent medical code remains in
the combined image; these networking fixtures do not validate medical behavior.
No revision/content/simulation row was changed by this work.

### Next session

1. Transfer C's remaining packet orchestration and connection effect sequencing
   to typed Rust APIs, preserving captured epochs, receive budgets and admitted
   tickets. `peer_prediction_runtime_026g.c` now has no direct engine field read
   or engine-function call; its cross-component `pp_restore` dependency belongs
   to the separate projection adapter. Do not rebuild completed state owners.
2. Migrate `peer_prediction_native_026g.c`'s projection/restore owner and native
   input/event pools. Extend actual native tests for lifecycle changes during
   insertion, move, restore and removal before claiming replay lifetime safety.
   The effects tests above do not discharge those obligations.
3. Complete isolated real-game acceptance, then continue reliable transport,
   protocol/synchronization and timeline work (T1/T3–T7), followed by T8 login/
   lobby. No release or player-facing restart is authorized by the plan.

## 2026-11-03 — T2 Rust Ready construction and callback cancellation

Moved native Ready setup into `vostok::peer_connection::NativeReady`, exposed by
generated `pp_rust_ready`. C's `pp_ready` is now one forwarding call. This is
implemented and tested in the installed arena; no full-game play or release was
performed. The preceding turn was concrete progress (Rust connection ownership),
and this turn closes a construction-lifetime gap while retiring its C setup code.
The full migration remains active, including T1/T2 and T3–T8.

### Change and invariant

Previously Ready read the PVP pointer before RNG, then dereferenced it again
afterward. The connection did not expose a core identity until Running, so a
core destructor during RNG could not cancel construction. The new Binding state
carries the world identity during construction. Core lookup recognizes Binding;
ordinary running queries still refuse it. Reset/destruction in Binding cancels
the partial connection and socket, while an ordinary Running reset retains the
socket as before. No new native lifecycle hooks were added.

Rust reads PVP, local place, core, generation and resync once, before external
calls, through five generated fields in `fields_026g.tsv`. These are the existing
C offsets documented in `match.md` and exercised by the native fixtures, not new
function/ABI discoveries. It parses the local place into `PlayerId`, publishes
Binding, requests entropy and time, then checks the binding before constructing
the Round. No engine reference or later native read crosses the provider calls.
Failed entropy, teardown or replacement cannot publish stale Running state.
Ready must match both the bound world and captured connection epoch.

The private connection ABI adds command 8 (Bind) and snapshot phase 5 (Binding);
the runtime header documents them. The pure transition remains total. Native
Round replacement now has one typed helper shared by the existing byte entry and
Ready, checking that the replacement survives before returning its epoch.
Random/clock typed helpers reuse the existing platform implementations. This
preserves independent login, round and socket owners and their callback rules.

### Evidence

- Five pure connection tests pass on host and i686. The new test requires Bind
  before Ready, rejects repeated Bind/wrong-world reset, and proves teardown
  cancels construction. Existing invalid-event and stale-completion cases include
  Binding. Pure/native Clippy with `-D warnings`, formatting and layer checks pass.
- **22 installed native connection cases** pass, including Binding core lookup,
  reset/destruction cleanup and refusal to read an unmapped wrong/retired client.
  The actual generated Ready setup is exercised with real mapped objects by the
  Wine lane; unmapped-identity refusal alone is not setup evidence.
- The complete affected native run passes **51 socket, 32 round, 121 login and
  58 crypto cases**, peer lifecycle and native pool/correction checks. Observed
  maximum stack: **71,080 bytes** against the **96 KiB** fixture budget. This is
  executed-path evidence, not a bound for every game callback.
- **Wine 11.8 Staging** passes all existing UDP/CNG and lifecycle scenarios plus
  reset/destruction inside `BCryptGenRandom`: the callback marks the old PVP
  allocation `PAGE_NOACCESS`, and Ready returns without reading it or publishing
  Running. Pump subsequently refuses before touching it. RNG failure also
  retires the partial connection and closes its socket exactly once.
- Eight hook-generator tests pass; engine/hook generated-file checks are current.
  `link_026g.py --write` refreshed the lock. An initial compile used a nonexistent
  `PlayerId::from_raw`; it was corrected to the existing roster parser before
  acceptance. No failing attempt is counted as passing evidence.

Both accepted reports are under ignored
`private/rust-client-transition/20261103/{native-ready-v1,windows-ready-v1}/`.
They contain the commands, logs and **same 298-input source archive**, SHA256
`ec2630344e349cb60bf39700dcf3de771c4662e856299e78dbfb0794875a6540`, to overlay
on HEAD `8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1`. Selected sources remained
stable during both runs. The combined arena includes concurrent medical work;
these fixtures validate networking behavior, not the medical feature.

Tested arena: **569,478 bytes**, base `0xa42d000`, SHA256
`34431af2ab0f269d6c1d7eed945248d58238ceca941f3c072204bd10026cecd5`.
Rust code/data/state: `0x2431c` / `0x2c1a4` / `0x74`; C peer code/state:
`0x1be8` / `0x14`. No revision/content/simulation rows, commit, push or release
were made by this migration work. Earlier arena evidence remains historical.

### Next session

1. Keep the installed Ready/Binding construction path. Transfer the remaining
   native pump generation/resync/frozen reads, input-publication reads and owning
   player-query/release effects from `peer_prediction_runtime_026g.c` into scoped
   Rust operations. Preserve captured epochs across calls and release the player
   reference before checking whether callbacks replaced the match. The existing
   Wine fixture currently substitutes these engine calls in C; port its engine
   stubs to the actual Rust binding boundary when migrating those calls.
2. Transfer the separate `peer_prediction_native_026g.c` projection owner and
   input/event-pool adapter. Its insertion/move/removal/restore callback lifetime
   obligations remain open; Ready's no-access test does not prove them. Extend
   the actual native fixtures before claiming those operations safe.
3. Perform isolated local-game acceptance, then continue T1/T3–T8. No release or
   player-facing restart is authorized. Do not repeat completed peer/socket/
   connection/Ready ownership transfers or treat this checkpoint as the goal.

## 2026-11-03 — T2 installed Rust connection phase owner

Moved the remaining mutable connection phase, client/core identity and
generation/resync snapshot out of `peer_prediction_runtime_026g.c`. The installed
Rust owner and the C effect adapter pass native and real UDP/CNG Wine fixtures
against the same combined arena, including the concurrent medical additions.
These tests exercise networking, not medical behavior or a full game. T2 and
T1/T3–T8 remain open. No play, release, revision change, commit or push occurred.

### Ownership and boundary

- `client-runtime::connection::Machine<C, W>` has one total transition API and
  Off, Opening, Connecting, Resetting and Running variants. Only Running carries
  world identity, generation and resync. Client/world identities are generic
  copied values; the pure crate has no native references. Login, match and socket
  epochs are distinct types, including valid zero epochs.
- Generated `pp_rust_connection` calls `vostok::peer_connection`. It gates the
  runtime thread and parses private bounded messages once. Begin requires current
  peer/socket resources before binding the coordinator. Ready requires the
  expected Connecting identity and a current replacement peer epoch. Snapshot
  refusal leaves output untouched. The private ABI is documented in
  `peer_prediction_runtime_026g.h`; these are not network packet formats.
- Retirement sets Off before stopping the captured peer and closing the captured
  socket. Reset removes world identity before retiring peers, then completes into
  Connecting with a new Preparing peer epoch while retaining login/socket.
  Resource effects run outside the connection mutation loan. A pending match
  replacement during a provider callback can become Running; old callback output
  is discarded. Stale completions cannot revive or retire a newer connection.
- C now supplies bounded native snapshots and effects with no global connection
  state. Pump/publish retain the captured socket and match epochs across every
  callback. Eligibility query/release and disconnect restore are followed by
  checks against the captured match. `peer_prediction_native_026g.c` still owns
  projection and native input/event-pool interaction. Moving phase ownership
  does not prove arbitrary engine pointers or speculative replay lifetimes safe.

### Validation

- All four pure connection tests pass on host and i686: construction/reset,
  independent resource lifetimes, invalid-event matrix, failed reset and stale
  completion after cancellation/replacement. Affected pure/native Clippy with
  `-D warnings`, Rust formatting and layer checks pass.
- **20 new installed native connection cases** pass through the generated entry.
  They cover wrong thread/identity, stale transitions, repeated Begin, socket
  retention on reset, resource retirement and complete replacement during CNG.
  Client/world identity numbers deliberately point to unmapped memory; this
  boundary must never dereference them. This proves the identity-only boundary,
  not validity of C's engine reads.
- The same native run passes **51 socket, 32 round, 121 login and 58 crypto
  cases**, peer callback lifecycle and native pool/correction checks. Deepest
  observed stack is **70,936 bytes**, inside the fixture's **96 KiB** budget.
  The increase includes nested connection reset/Ready during signing. It is
  measured fixture coverage, not a universal native stack bound.
- **Wine 11.8 Staging** passes actual UDP/CNG setup, direct inputs, endpoint
  binding, quarantine, resync, stale query/release eligibility, DNS cancellation,
  reset/destruction during receive and replacement during socket close. No full
  game or native Windows run was performed.
- Eight hook-generator tests and the current **55-function engine ABI** check
  pass. `link_026g.py --write` refreshed the combined arena lock. A first C build
  rejected misleading indentation in snapshot decoding; it was corrected before
  these accepted runs. No new native function/ABI was discovered in this cut.

### Exact artifacts

Both accepted lanes ran in the shared tree with stable selected source hashes:
HEAD `8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1` plus **298 archived inputs**,
including untracked code. Overlay a source archive on that HEAD to reproduce it.
The reports under ignored `private/rust-client-transition/20261103/` contain
commands, tools, member hashes and logs:

| Directory | Source archive SHA256 |
|---|---|
| `native-connection-v1` | `46a7e5e60ed9b91dbfbef90a522a0c327d2efa4e7efc35ec4a4ccaabaa5aaf79` |
| `windows-connection-v1` | `5b4416f70a78b042cccbd38f8d17b883eb5e27482302407222d1f1783b3838eb` |

The tested arena is **565,382 bytes**, base `0xa42d000`, SHA256
`0e16a622daa2fb3be48f6e36547dae922c018506fdb42bc05addc690e22a1c50`.
Rust code/data/state: `0x236dc` / `0x2c1a4` / `0x74`; C peer code/state:
`0x1e8e` / `0x14`. The remaining C state is the projection adapter. Generated
entry placement comes from the lock, not hard-coded addresses. The older socket
snapshot remains historical evidence; do not copy its older generated files
over this combined tree. The standalone probe was not rerun: the new connection
owner is exercised by the installed native and Wine lanes instead.

### Next session

1. Preserve the installed connection machine; do not recreate connection state
   while porting engine access. Move C's native reads/effects into scoped
   `vostok` operations with construction, reset and teardown proofs. In particular,
   audit Ready's native reads around RNG/provider callbacks and world lifetime
   changes during construction; the opaque Rust identity alone is no lifetime
   proof. Keep login, round and socket epochs independent.
2. Transfer temporary projection/restore coordination and native pool adapters.
   Reuse the original native fixtures, extending them for lifecycle events
   during insertion, move, restore and removal. A straight syntax translation
   does not discharge the outstanding replay/lifetime obligations.
3. Complete isolated local-game join/play/resync/exit acceptance. No release or
   player-facing restart is authorized by this plan.
4. Continue reliable match transport, protocol/synchronization and timeline
   ownership under T1/T3–T7, then login/lobby under T8. This checkpoint completes
   one ownership transfer, not the complete migration goal.

## 2026-11-03 — T2 installed Rust socket resource owner

Moved optional-channel DNS, socket construction, nonblocking I/O and close
ownership into `vostok::peer_socket`, exposed by generated `pp_rust_socket`.
The implementation is in the shared tree. Its **isolated, reproducible networking
snapshot passes native, Wine and freestanding checks**; the later shared arena
also includes concurrent medical-skills work and does not inherit those binary
acceptance results. No real-game play, release, revision change, commit or push
was performed by this migration work. T2 and the complete plan remain open.

### What now belongs to Rust

- A `Runtime<Opening | Ready(Socket)>` owns an independent socket epoch. Match
  resets retain it; disconnect/destruction invalidates it immediately. An active
  socket/provider call retains its resource until return, then closes once.
  Recursive ordinary I/O refuses without borrowing the resource twice. A close
  callback can replace the owner; Begin checks its returned attachment is still
  current before exposing a token. No OS socket handle crosses the boundary.
- DNS results have a scoped `freeaddrinfo` owner; partial socket construction
  has a `closesocket` destructor, including ioctl failure and cancellation.
  Endpoint and receive outputs are copied only after the socket epoch survives
  the call. Zero is a valid socket handle and epoch; INVALID_SOCKET is decoded
  at the SDK boundary. Failed close is not retried against a possibly reused
  handle. Socket calls retain the existing IPv4/nonblocking/128-byte semantics.
- The adapter retains the process-long Winsock startup and system DLL reference,
  with sticky initialization failure as the old C adapter. SDK signatures are
  generated from `platform_026g.tsv`; the generator now permits ws2_32 and gives
  lowercase SDK exports legal Rust type names. `ADDRINFOA` layout and startup
  were checked against [Microsoft's structure definition](https://learn.microsoft.com/en-us/windows/win32/api/ws2def/ns-ws2def-addrinfoa)
  and [WSAStartup contract](https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-wsastartup).
  The hostname is a scoped, terminated native input; it is never retained and
  needs no libc `strlen`. The native caller must keep it alive through the call.
- Opt-in command-line parsing and GetTickCount are Rust platform operations.
  The `-peer_prediction` token's whitespace/suffix behavior is preserved. The
  crypto initialization cache was moved unchanged to `vostok/platform_cache.rs`
  and reused; it publishes immutable capabilities without waiting on callbacks.
  The freestanding probe includes that new dependency too.
- `peer_prediction_runtime_026g.c` no longer owns Winsock pointers or a DLL
  helper. It keeps native client/core phase, generation/resync and copied public
  configuration. Its new Opening variant publishes construction before DNS,
  so client teardown can cancel it. Connecting/Running carry a copied server
  configuration; reset during an active socket call therefore needs no second
  socket borrow. C sockets/control-crypto implementations remain test oracles;
  the production crypto bridge is now only forwarding functions.
- `Handle::is_current` distinguishes an authorized Ready/Executing/pending
  attachment from a revoked lease still awaiting retirement. The old
  `Owner::current()` identity alone was insufficient for that distinction.
  Socket and peer native epoch queries now use it. The new test covers immediate
  invalidation, pending replacement, rejected reentrant access and cancellation.

### Validation and exact scope

- **51 native socket cases** pass through the actual generated entry and Rust
  owner: opt-in parsing, SDK lookup/startup/DNS/create/ioctl failures, malformed
  addresses, zero handles, server/direct sends, bounded receives, wrong-thread
  calls, cancellation at construction stages, reentrant receive/replacement and
  a replacement from close itself. OS calls are controlled stdcall fixtures.
- The same run passes **32 round, 121 login and 58 control-crypto cases**, peer
  callback retirement and original native input/event pool and correction
  checks. Maximum observed stack remains **61,160 bytes**, within the fixture's
  **96 KiB** budget. This measures executed paths, not every possible game stack.
- **Wine 11.8 Staging** passes real UDP/CNG, peer routing/quarantine and login
  sequence continuity, stale player-query/final-release eligibility, DNS
  cancellation, match reset and destruction inside `recvfrom`, and reconnect
  from `closesocket`. The fixture tracks its actual Rust-created sockets and
  resolver lists; reset retains the socket, destruction closes once and the new
  connection survives the old destructor. This is not a full game or Windows run.
- **5,933 freestanding cases** pass after the cache extraction (including 704
  peer traces, 36 rendezvous cases and 548 controlled native-crypto cases).
  Probe size: **42,220 bytes**. The installed socket is exercised by the separate
  native/Wine lanes, not by that standalone probe.
- All **11 Owner tests** pass on host and i686. Affected pure/native Clippy with
  `-D warnings`, five crypto/cache tests, two mailbox tests, eight hook-generator
  tests, layer checks and the **52-function networking snapshot** engine ABI
  check pass. Shared-tree Clippy later reported an unrelated `collapsible_if`
  in the in-progress `vostok/medical.rs:188`; it was left to that work.

The first build exposed the unwanted `CStr::from_ptr` libc `strlen` dependency;
using a scoped native hostname contract removed it. The layer checker rejected
an opaque FIONBIO numeric literal; the final code expresses the SDK `_IOW`
components explicitly. `native-socket-v2` passed every execution case, but its
runner correctly rejected source stability after concurrent binding/re-kit
edits. The first Wine fixture expansion had a duplicate `client` field name;
that fixture was corrected before accepted runs. No passing claim rests on
those failed attempts.

### Reproduction and artifacts

To avoid building another session's half-written changes, a local clone at
`/tmp/skhid-socket-validation` was restored from HEAD
`8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1` plus the captured networking inputs,
then given the corrected Wine fixture and the probe's shared-cache import.
The three accepted lanes below ran there using the original repository's Nix
shell. Their reports contain exact commands/paths; overlay their source archives
on that HEAD in any separate checkout to reconstruct the tested source. The
archive is durable under `private/`; `/tmp` is only a convenience.

Under ignored `private/rust-client-transition/20261103/`:

| Artifact | Source archive SHA256 |
|---|---|
| `native-socket-v3` | `03cc62aed691ae3ec7cbd119a8b0a2350557fed4b1df995d02fc470466989503` |
| `windows-socket-v3` | `2081c12edf05f1e6c03f55ee0173220ad2f5d15e9a027286c13fa830940eb106` |
| `arena-socket-v3` | `572d23eb2583b196e0dd0b071a6b3124e306a58b221f5985c0efad26dfdadb63` |

Each archive contains **290 selected inputs**, including untracked code; archive
and member hashes were reverified against the immutable checkout. They are not
a complete game-data backup. The tested networking arena is **553,094 bytes**,
base `0xa42d000`, SHA256
`91d29de3fbf853b4e08ff2553e6697330e4d213f679bd2d6ec14ec7722ee706c`.
Rust code/data/state sizes are `0x20ab8`/`0x2c148`/`0x74`; C peer code/state are
`0x1cbe`/`0x54`. Entry locations are generated, never hand-maintained.

A subsequent shared-tree `engine_026g.py --write`, `hooks_026g.py --write --exe`
and `link_026g.py --write` succeeded with **55 engine functions and 30 hooks**,
including concurrent medical additions. That combined arena was **557,190 bytes**,
SHA256 `2ebdf1f524e49103ec65c737220342d0cf7390245b6a03905fe4c80107427462`.
This is build evidence only. Read the current lock next session: another owner
may update it again. Do not copy the tested snapshot's older generated files or
lock over shared medical work, or claim the isolated tests validate the combined
medical build. Socket/crypto/owner implementation files match the tested snapshot;
module registrations, generated bindings and unrelated medical inputs differ.
`socket-current-mapping.json` records 19 networking implementation/boundary/test
files verified byte-for-byte equal to that accepted snapshot; their focused
whitespace checks and the updated documentation checks pass.

### Next session

1. Preserve the installed Round and Socket owners; do not repeat either swap.
   Reconcile current generated files with all current sources and validate the
   combined build once concurrent medical work settles. Keep acceptance evidence
   tied to exact source/image hashes instead of repeatedly testing moving input.
2. Move the remaining C native connection/core phase adapter into Rust, with
   scoped engine reads and explicit construction/reset/destruction events. Retain
   distinct login, match and socket lifetimes and the already-proved callback
   rules; do not expose raw engine pointers in the pure runtime.
3. Port temporary native projection/restore coordination using the real
   input/event-pool and replay fixtures, then complete isolated local-game
   join/play/resync/exit acceptance. No release/restart is authorized here.
4. Continue the full T1/T3–T8 plan, including reliable match transport, protocol,
   synchronization, timeline ownership and later login/lobby replacement.

## 2026-11-03 — T2 installed Rust rendezvous owner

Replaced the installed C rendezvous state with `Round<LoginKey>` behind the
existing generated `pp_rust_peer` entry. This is production-arena code and
native/real-UDP fixture progress, **not full-game play or release**. T2 remains
open for socket ownership, native projection and playable acceptance. T1 and
T3–T8 remain open. No revision, content/simulation row, release, commit or push
was changed by this work; unrelated shared-tree edits were preserved.

### Ownership and boundary

- `vostok/peer_runtime.rs` now owns `Match::Preparing | Running { login, round }`.
  Preparing has no Bank. Ready replaces it with a complete Round and returns a
  new epoch; a complete replacement can also be queued while the previous round
  is inside a CNG callback. The previous epoch is invalid immediately; resource
  retirement waits for its active loan. There is exactly one live peer Bank per
  round, with the existing bounded pending-replacement owner semantics.
- `login::with_login` lends the persistent Login only to control operations and
  checks its captured epoch after provider callbacks. A failed loan/result
  invalidates the match scope too, discarding control mutations made with a
  replaced credential. Match reset continues the login request counter. Publish,
  Probe, Encode, Frame and Confirm need no credential loan. Recursive ordinary
  match access retires speculation instead of losing an already-native confirmed
  input while continuing the old view.
- C no longer stores endpoints, introduction expiry, hello/challenge, control
  replay/rate/receive budgets or publication admission. It retains socket/DLL
  setup, public connection metadata, native generation/core identity and player
  reference adapters. Each pump copies datagrams and source addresses into Round;
  malformed addresses still count against its receive limit. Returned sends
  carry a copied endpoint and bytes, never a Rust pointer or key.
- Publication and probes carry both match epoch and DispatchId. Encode uses the
  stored admitted input. C checks the current **Rust** epoch after crypto, socket
  calls and active-player query/release callbacks; cached C ownership alone is
  insufficient. The old raw INTRO and per-player RECEIVE injection commands are
  gone. ABI layouts/return values are documented in
  `peer_prediction_runtime_026g.h`; all caller buffers remain private and bounded.
- The native workspace permits `large_enum_variant` once with the same rationale
  as the pure workspace: fixed inline match storage with no allocator. It does
  not box or allocate match state. Generated NASM entries and hook addresses did
  not change their calling convention; their linked locations were refreshed.

### Verification

- `native-round-v2` passes the installed generated entry against the exact stock
  executable: **32 new combined round cases**, the existing **121 login** and
  **58 control-crypto** cases, peer callback retirement, actual native input/event
  pool insertion/removal, correction, quarantine, stall and resync checks.
  Peer setup now uses TLS publication/selection, Ready, BeginPump and a control
  introduction through the real Rust CNG adapter. The test supplies controlled
  AES plaintext; it does not pretend that this authenticates a real GCM packet.
- New native cases verify hello/challenge bytes, endpoint expiry, receive/control
  budgets, invalid introductions without replay advancement, cleanup failure,
  single-use/cross-kind/stale dispatch, complete Ready replacement during crypto,
  preserved login sequence and credential replacement/clear during hello/decrypt.
  Failed/stale output remains untouched. Observed maximum stack: **61,160 bytes**
  within the fixture's **96 KiB** budget; this is exercised-path evidence, not a
  proof of every possible native stack or callback chain.
- `windows-round-v2` runs the installed Rust arena with real UDP/CNG under
  **Wine 11.8 Staging**, retaining the C socket adapter and controlled native
  roster. It covers setup/challenge, direct input/source binding, quarantine,
  reset/resync, reconnect and fresh-credential request sequences, teardown, and
  new replacement during both active-player query and final-reference release.
  Each callback creates and introduces a peer into the new round before the old
  eligibility returns. No stale publication is sent; a fresh publication then
  succeeds with sequence zero. No intrusive-reference leak remains.
- The first Wine attempt (`windows-round-v1`) correctly tripped a fixture
  assertion: the simulated query reset overwrote an outstanding reference count.
  The fixture now creates a replacement owner only after final release and keeps
  the query's outstanding loan. Production code was unchanged by that fix.
- Native i686 workspace/all-targets Clippy with `-D warnings`, two mailbox unit
  tests, five crypto unit tests, generated engine/hook checks and layer checks
  pass. Focused whitespace checks pass. The whole dirty-tree diff check reports
  pre-existing trailing empty TSV columns in `engine_026g.tsv`, left intact.
  Pure Round/probe logic is unchanged; its previously passing host/i686
  comparisons and 5,933 standalone arena cases were not needlessly repeated.
- Rebuilt production arena: **548,998 bytes**, base `0xa42d000`, SHA256
  `e4930524207c6352130d041b513fd39edf20bc257c96e8aa3e4053c85a1cf56b`.
  Rust code `0xa462000`/`0x1ed60`, data `0xa481000`/`0x2c110`, state
  `0xa4ae000`/`0x48`; C peer code `0xa4af000`/`0x212e`, state
  `0xa4b2000`/`0xb8`. The old C peer state block was `0x318` bytes. Resolve
  entry addresses from the lock, never embed these diagnostic locations.

### Preserved evidence

Ignored `private/rust-client-transition/20261103/` contains logs, commands,
selected input hashes and source archives, including untracked implementation.

| Artifact | Source archive SHA256 |
|---|---|
| `native-round-v2` | `04c28b4d620becc9d86afebb7bcda1471372f9bc74a9fd892e083b71c1d57250` |
| `windows-round-v2` | 0298f581b7ba677fce2f89d5e72be8861d8fc281b469b867b48d07b079db9d53 |

Both final archives contain **284 inputs**. Archive and member hashes were
reverified. The native archive differs from current selected source only in the
subsequently corrected Wine C fixture; installed code and native tests are exact.
The Windows archive matches current selected source. These archives are not a
complete game-data checkout and do not make the whole dirty repository reproducible.

### Next session

1. Continue from this installed Round; do not rebuild a second owner or repeat
   the previously planned rendezvous swap. Keep frozen C oracles test-only.
2. Move socket ownership and connection lifecycle into a Rust platform owner.
   Establish one owner for DNS/socket startup, close-once and pending reset versus
   destruction. Preserve the opt-in flag, IPv4 binding, nonblocking I/O, low-u16
   port ABI and bounded pump. Keep engine reads/native references scoped; closing
   a socket or replacing a match must never retain stale core/player pointers.
3. The native temporary projection adapter is still C. Port it behind explicit
   engine access/lifetime contracts using the existing real input/event-pool and
   replay fixtures. Preserve confirmed input/history and snapshot semantics;
   investigate remaining ABI confidence gaps and add actual new findings to re-kit.
4. Validate concrete cuts with focused native/UDP checks and source artifacts,
   then perform real opt-in join/play/resync/exit acceptance on isolated local
   clients. No player-facing release or restart is authorized by this plan.

## 2026-11-03 — PvP latency and bullet-restore investigation

Independent diagnostic work; no migration owner or production behavior changed.
No release, live restart, revision change, simulation row, commit or push.

- Implemented `tests/latency_reconnect.rs` in match-server: 17 scripted clients,
  player 5 reconnects at 240/260 ms RTT, other clients at 40 ms, inputs every
  50 ms, 180 seconds after reconnect. A third case uses six ACK bits and slow
  ACKs. All three pass (27.86 seconds), with the expected one TDM first-load
  repair and no subsequent resyncs. The five existing `a_player_back_in` tests
  also pass. These use synthetic world simulation, not native bullet physics.
- `cargo clippy -p match-server --all-targets` under `nix develop ./srp-026g`
  passes without Rust/clippy warnings. No full pre-push suite was run.
- Retained October 31 PvP snapshots of match 0x21471ba4 show same-tick worlds
  differing only in the bullet manager. At 309650, p0 and p15 are byte-identical;
  p12 differs solely by three 68-byte bullet records and the count/length.
  These disagreements precede player 5's reconnect. Player 5 has four logged
  resyncs at stable ~243 ms RTT, but no retained wrong world for that interval.
- `check_bullet_restore_026g.py ORIGINAL` executes the stock constructor,
  serializer, ammo-index helpers and native range decision in Unicorn. With an
  unchanged serialized bullet, switching the owner's slot from A to B before
  restore changes the resolved ammo. Native range outcome: original=continue,
  same-slot restore=continue, changed-slot restore=retire. This is a synthetic
  native reproduction of an identity defect, not a replay of the incident.
- A private fixture round-trips 1,041 retained 68-byte bullet records through
  stock native restore/serialize with fixture resources; all match. Two poisoned
  buffers differ only at offsets 81–83, 89 and 8C–8F after construction. This
  does not test actual map collisions,
  the released patched executable, resource equivalence or multiplayer play.
- The nearby retained shooter states all name kit 0. A kit switch therefore
  is **not established** as the explanation for the observed missing bullets.
  Full packet recording and a converted replay were not found for this match.

Artifacts: ignored `private/diagnostics/<player>-20261103/`, including
`world-differences.jsonl`, `latency-reconnect-tests.log`, `latency-clippy.log`,
`native-bullet-kit-switch.log` and `native-bullet-synthetic.log`. Stock executable
identity is ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153.
Native field/ABI evidence is in snapshot_rules.md §8 and the re-kit.

Handoff: obtain a complete native PvP trace around the first differing bullet:
its emit, owner/weapon/ammo identity, restore, collision/range retirement reason,
and confirmed input sequence. Compare uninterrupted and restored simulation with
the same real resources and inputs. A future fix must preserve the original
weapon/ammo identity across restore and lifecycle changes; changing canonical
snapshots or simulation requires compatibility/replay handling. Do not suppress
bullet hashes or loosen input acceptance on the strength of these results.
Implemented diagnostics and native fixture tested; not fixed, played or released.

## 2026-11-03 — T2 independent match scope and admitted send batches

Implemented the ownership seam needed for the remaining rendezvous cutover:
`Round<K>` owns only match state and its one peer Bank; `Login<K>` owns the
persistent credential/request sequence. This is implementation and host/i686/
freestanding execution progress. **The production client still uses C for the
remaining rendezvous decisions.** No new native round boundary is installed yet.
The installed Rust peer/crypto/login cutovers remain intact. No revision,
content/simulation row, release, commit or push was changed.

### API and invariants

- Round construction takes session, match, server, local player, instance and
  wall time. Retirement drops its peer keys, endpoints, challenge/replay/rate
  state and pending sends, without touching Login. `RoundEvent` has no lifecycle
  variants: a reset retires this owner rather than sending an invalid lifecycle
  event to a running state. The existing Rendezvous lifecycle wrapper delegates
  to the same Round and remains the frozen-C comparison driver.
- BeginPump and Datagram carry an explicit temporary mutable Login loan. Frame,
  Confirm, Probe, Publish and Encode need no login loan. No loan or game pointer
  is stored in Round. Wrong-session control events are refused before consuming
  request numbers, control budgets or calling crypto. The native coordinator
  must additionally check the **credential epoch**, not just public session ID.
- Publish now stores the admitted input and returns an opaque DispatchId. Encode
  accepts that ticket and a player, not another caller-supplied input. A newer
  publication invalidates the previous ticket. Probe work likewise gets a ticket
  from its due BeginPump; the next BeginPump retires an unfinished probe batch.
- Each ticket permits at most one signing attempt per peer. An attempt is consumed
  before signing, so failure cannot create an unbounded retry loop or reset the
  peer sequence. Probe and publication tickets use one nonwrapping issuer, so they
  cannot be substituted for each other. Exhaustion refuses new send batches while
  the independent login hello counter continues normally. Legal C pump/publication
  ordering produces the same wire bytes; stale/duplicate internal dispatch is now
  refused explicitly.
- Tickets, including zero, are valid only within the captured **match epoch**.
  Different Round instances can issue equal numeric tickets. The native boundary
  must carry/check both scope epoch and ticket; a raw ticket is not authorization.
  Do not retain a native eligibility result across replacement and then look up
  whichever match happens to be current.

### Verification

- All **22 client-runtime tests and two compile-fail doctests** pass on host and
  i686. The eight rendezvous groups include stale/duplicate/cross-kind tickets,
  failed signing, counter exhaustion, wrong-login refusal, key retirement and
  match-only replacement during an active lease. Rejected effects still consume
  their login request number; replacement does not reuse it or destroy login.
- The frozen C/OpenSSL comparison remains **9,958 events / 1,198,251 bytes** on
  both targets. The peer comparison remains **302,009 / 51,494,739 bytes**.
  Affected host/i686 clippy and native workspace all-targets clippy pass with
  `-D warnings`.
- The freestanding rendezvous probe now uses the actual native Runtime<Round>
  thread gate/Owner with a separate Login. Its **36 cases** hash hello, challenge,
  probe and publication bytes; reject duplicate publication; replace a match while
  an old effect exists; reject that effect and continue the login sequence in the
  new match. Python supplies HMAC and explicit plaintext fixtures. This is not
  CNG authentication or the final native socket/engine callback adapter.
- All **5,933 arena cases** pass. The probe remains within the existing 64 KiB
  mapped stack, but that is not a production reentry stack measurement. Probe:
  **42,220 bytes**, SHA256
  `5f27627b7af76ef141c09fcaf8e4d577929b229516ad11cb09f113ed6ed6b9d6`.
  The first probe attempt used a publication time which wrapped to 9 ms, correctly
  violating C's initial 25 ms budget. The final fixture uses 50 ms elapsed and
  reports failed vector context. The production policy was not loosened.
- A fresh `link_026g.py --write` proved the production arena is **byte-for-byte
  unchanged**: 540,806 bytes, SHA256
  `ae7d11780a013defb79508119bd99f980e7c6a7d9683902e8b035aedf9b983ef`.
  Production C sources/fixtures are unchanged too. Their prior native/Wine
  acceptance evidence therefore remains applicable; those broad lanes were not
  repeated for unused pure-core/probe changes. No full-game play occurred.

Preserved under ignored `private/rust-client-transition/20261103/`:

| Artifact | Source archive SHA256 |
|---|---|
| `pure-round-scope-v1` | `7b24841c238147d63343a2309ba4eaee489227d17e0db000989a1210f1fb5c9b` |
| `arena-round-scope-v2` | `6bf9dda17f7a6a590f50df9993ee74104680be94d9b5d6a8cbc5e2c862ec94ee` |

Both preserve **282 inputs**, exact commands/logs and hashes; archive/member
hashes were reverified. The final arena archive matches selected current source.
The pure archive differs only in the subsequently corrected probe and Python
probe driver; pure implementation/test sources are identical. The failed arena
v1 is diagnostics. Prose is outside these source archives.

### Next session: production round cutover

1. Replace the peer-only native resource with one match resource containing the
   Round and its credential epoch. Keep the installed LOGIN/Mailbox owner. Add a
   private scoped Login borrowing function for control operations, with results
   checked against both credential and match handles. If login was replaced while
   a control operation ran, retire the old match too; do not retain its mutations
   merely because its own match handle was otherwise still current. Ordinary
   recursive match operations must retire speculation as the current peer helper
   does, so a recursive confirmation cannot be lost.
2. Preserve reentrant reset/replacement before readiness: the existing bounded
   Owner can queue a replacement but cannot mutably borrow that pending resource
   during the old callback. A viable boundary is Preparing (no Bank) at connect,
   then a complete Ready request with copied config/instance creating a replacement
   Running Round and returning its new epoch. Validate the old epoch before that
   replacement. Never leave both a prepared Bank and the Round's Bank alive.
   Bind/read the login only when the operation needs it; retaining the already
   selected credential epoch during readiness needs no secret copy.
3. Switch C's pump/control/endpoint/publication code to copied typed round events
   and send effects. Carry both match epoch and DispatchId through active-player
   query/release callbacks; pass the ticket to Encode afterward. Check current
   Rust scope, not only C's cached epoch. Retire the C hello, control replay/rate,
   endpoint and publication state, and obsolete raw INTRO/RECEIVE entry commands.
   Update the native fixtures to introduce peers through the actual control path
   instead of retaining a production test-only key-injection back door.
4. Extend actual generated-boundary native checks and real UDP/CNG Wine tests for
   reset/replacement, credential replacement, stale native eligibility, source
   routing, cleanup and stack depth. Refresh the production arena lock and record
   new hashes only after this swap. Socket ownership and native projection remain
   subsequent seams; T1/T3–T8 and playable acceptance are still outstanding.

## 2026-11-03 — T2 production credential and TLS mailbox cutover

The production arena now uses Rust for the TLS credential mailbox, persistent
login master key and nonwrapping request sequence. The C runtime no longer
stores any of those values. It retains only a public session ID and an opaque
login epoch in its connection, alongside the separate match/peer epoch. This is
an implemented and native/Wine-tested source/build cutover, **not played or
released**. Rendezvous decisions, endpoints, sockets and native projection still
belong to C; T2 and the overall migration remain incomplete.

This turn made progress, preserved unrelated working changes, and changed no
revision/content/simulation row, commit, push or release. The arena lock was
refreshed through link_026g.py --write.

### Ownership and boundary

- `vostok::login` owns a bounded, nonblocking Mailbox<Update>. TLS publication
  works without binding or accessing the game-thread runtime. Concurrent/busy
  publication is dropped; a busy consumer observes no update, matching C's
  try-lock policy. Acquire/release protects the cell, T: Send permits transfer,
  guards release on unwind, and values retired by replacement drop outside the
  lock. There is no exposed pointer or borrowed mailbox value.
- Connect consumes the mailbox into Runtime<Login<LoginKey>>. Malformed TLS
  replies publish Clear, consumed on the next Connect; an empty mailbox preserves
  login. A replacement resets request numbering, including an identical secret.
  A session mismatch refuses the connection but retains the selected credential,
  as the original C did. Reset/disconnect do not clear login or reset requests.
- `client-runtime::rendezvous::Login` is the same sequence owner used by the pure
  rendezvous implementation; its constructor/session/key/reservation API now also
  serves the native credential boundary. This does not instantiate a second
  rendezvous owner in production: only the separate native Login is active there.
- `crypto::LoginKey` owns erasing Secret storage without loading a DLL or
  initializing CNG on receipt/selection. HMAC initialization remains lazy and
  sticky on actual failure; RNG/AES keep their existing retry semantics. The
  shared provider acquisition was extracted from Key::from_secret, not duplicated.
  The key supports a typed ControlKey implementation using owned plaintext and
  Introduction::parse for the forthcoming pure rendezvous integration. That full
  typed control path is not yet installed/exercised as a native match owner.
- The generated `pp_rust_login` export has TLS, Select, Reserve, Sign and Open
  operations. Exact buffer layouts are in peer_prediction_runtime_026g.h. No
  master key crosses back to C. Sign publishes only a complete current tag; Open
  zeroes output on failure, including stale/wrong-thread calls. Authenticated
  plaintext stays in an erasing owner until the epoch check succeeds, then the
  temporary C adapter receives a copy and wipes it after introduction admission.
  Whole-process/historical-stack erasure is not claimed.
- Credential epochs and match epochs have separate lifetimes. Replacing or
  clearing login during a loader/provider callback immediately invalidates old
  crypto results; the old key remains alive until its borrow returns, then drops.
  Pending replacement uses the existing bounded Owner mechanism. Ordinary
  recursive access is refused without destroying the persistent credential.
  In particular, a recursive Select with no update cannot borrow the executing
  Login and refuses; it does not revive or reset its sequence.
- Epoch zero is valid. The return status determines whether an output epoch
  exists; callers must never interpret its numeric value as a sentinel. The first
  native test attempt caught an erroneous nonzero assumption in the fixture;
  production already used the proper status/token contract.

### Verification

- **121 native login cases** execute the production generated entry: malformed
  TLS lengths/signatures, cross-thread publication versus game-thread use,
  pending clears/replacements, session mismatches, persistent/reserved sequences,
  no premature CNG initialization, provider failures, and clear/replacement during
  both HMAC and decrypt callbacks. Stale tags/plaintext are withheld and subsequent
  replacement credentials work. These emulate OS calls, not AES authentication.
- Existing **58 control-crypto cases**, peer-owner callback/replacement checks,
  native input pools, corrections, quarantine and teardown pass. Largest observed
  stack depth remains **62,904 bytes**, below the existing 96 KiB check budget.
- Real CNG/UDP fixtures pass under isolated **Wine 11.8 Staging** with the actual
  linked Rust login entry. The runtime fixture now verifies signed hello request
  sequences 0 → 1 on explicit reset → 2 on resync → 3 on reconnect, then 0 after
  consuming a new credential. It also retains direct input, endpoint binding,
  quarantine, stale-intro rejection and inaccessible-core teardown checks.
  Legacy/Rust crypto fixtures pass the independent OpenSSL vector, 896 single-bit
  mutations, RFC HMAC and RNG smoke checks. Wine is not real-game/Windows-host
  acceptance, and the RNG smoke test is not an entropy proof.
- **Two native mailbox unit tests** cover busy reentry, unwind and 8 concurrent
  publishers/consumers transferring 8,000 owned values without duplicate drops.
  **Five crypto unit tests** pass. Native workspace all-targets clippy passes
  with -D warnings. The four rendezvous test groups pass on host and i686,
  including **9,958 events / 1,198,251 bytes** compared with frozen C/OpenSSL.
  Affected pure-crate clippy, generated engine/hooks checks and Rust layers pass.
- The isolated freestanding probe passes **5,933 cases**, including 36 rendezvous,
  704 peer and 548 HMAC-provider cases. Probe: **32,028 bytes**, SHA256
  `e4544318af3baace1f4d3128dfbfc065fbeb1e5a3b380146c0dfbe00d5e62c17`.
  This turn did not change the generator itself or rerun unrelated server suites.

Final production arena: **540,806 bytes** at `0x0a42d000`, SHA256
`ae7d11780a013defb79508119bd99f980e7c6a7d9683902e8b035aedf9b983ef`.
The original C mailbox/login state is absent; public connection metadata remains.
No new engine functions/addresses were identified, so no re-kit row was needed.

### Preserved evidence and next steps

All three final artifacts under ignored
`private/rust-client-transition/20261103/` passed and preserve **282 source
inputs**, exact commands, logs and hashes. Every source archive/member was
rehashed and matched the current selected source after the final run.

| Artifact | Source archive SHA256 |
|---|---|
| `native-login-owner-v3` | `8160876559e32f0b24d98cff88b688a327616adc707b6fe76d41dbaf53406b11` |
| `windows-login-owner-v3` | `dbe18171e8815fb0963b2249946c7d114ce12a7cdbc3ede51a10f286e2d52e0f` |
| `arena-login-owner-v3` | `85db797f34bd9fd2112ef3f8528ca8d2b2a0b344e4c4340b976ce290ef048781` |

Use check.py native/windows/arena with fresh output directories. Preserve v1 as
fixture diagnostics and v2 as intermediate evidence; v3 includes stale decrypt
output and real-socket sequence-continuity checks. Prose is outside the selected
source archive. Test artifacts and test-only secrets are not production login
credentials.

Next, install the remaining `client-runtime::rendezvous` transitions and retire
C's hello/control replay/rate/endpoint/publication state. Reuse the installed
mailbox/LoginKey/sequence owner: **do not reintroduce a second master key or
request counter**. The pure model currently owns Login and match state together;
its native integration needs deliberately coordinated persistent-login and
replaceable-match scopes. Either refactor that model into separately owned types
under one coordinator or implement a combined resource with separate scope
invalidation. Do not invalidate/drop login merely to rotate a match, and do not
keep two Banks. Handle callbacks and stale native eligibility/publication results
before applying effects. Keep the C socket/native projection seams until their
own transfer, then repeat actual production native/UDP checks. General T1 event
storage, T3 envelopes, T4–T8, real play and release gates remain outstanding.

## 2026-11-03 — T2 pure rendezvous owner and frozen control oracle

Implemented `client-runtime::rendezvous`, with one transition API and bounded
state. This is implementation and host/i686/freestanding execution progress.
**It is not installed in the production client yet.** The existing C rendezvous,
TLS mailbox and socket owners remain active. No production arena/lock, release,
revision/content/simulation row, commit or push was changed in this turn.
Unrelated work was preserved.

### Ownership and behavior

- Credentials and the nonwrapping per-login request sequence survive disconnect,
  reconnect and world reset. A consumed credential replacement resets the
  sequence; a consumed clear retires the key. An unchanged/busy mailbox must not
  replace login state. The platform mailbox itself is deliberately not duplicated
  in the pure core; `CredentialUpdate` is consumed by Connect only.
- Off/Connecting/Running are enum variants. A running state owns the instance,
  pending hello/challenge, intro replay number, endpoint timestamps, control
  credits, publication times and the existing twenty-slot Rust peer Bank. Reset
  retires all match state/peer keys together while retaining the login owner.
- SessionId, MatchId, WallTime, GameTime, PlayerId and IPv4 Endpoint keep distinct
  domains. Introduction::parse validates decrypted context and addressing before
  importing a peer key. ControlKey's native implementation must authenticate into
  erasing plaintext storage, call this parser with its supplied match/local
  context, and erase on all exits. Test providers are not production crypto.
- BeginPump caps receive work at 32 packets and server control work at two
  packets, with the original 32,000-credit/64-per-ms refill. Even malformed socket
  addresses consume receive slots (`source: None`). Malformed server control
  packets consume control credit. Hello uses the original one-second interval;
  failed signing still consumes its request number and replaces the cached hello.
- Server endpoint binding, challenge matching, intro instance/sequence checks,
  ten-second endpoint expiry, quarantine-preserving refresh and reverse-direction
  peer signing use the same owner. Public peer status includes endpoint expiry.
  Publication admission preserves the original 25 ms/grid/precise-input rules.
- Native effects occur outside the transition. The integration still must guard
  every effect with its captured runtime epoch, preserve active-player eligibility
  queries, and coordinate publication/Encode and periodic Probe dispatch. Those
  events currently expose the same individual operations as the existing native
  adapter; before installing, prove that reentry cannot apply an old eligibility
  result or issue duplicate/currently inadmissible work. Pure tests alone do not
  establish that lifecycle protocol.

### Baseline and verification

`crates/client-runtime/tests/rendezvous_baseline/` preserves the original C runtime
unchanged (SHA256 `40987495deda514ac31bb47eaba653e0112268c0ddf876a833a5d44283061b6c`),
its two headers and an oracle harness. See its README for exact hashes and scope.
The harness runs original TLS/connect/disconnect/pump/control code with OpenSSL
HMAC, controlled decrypt results and a peer admission stub. Ready/reset state is
constructed directly, avoiding the native pointer layout on a host process.
It is not a native hook, AES, real-socket, lock-contention or reentry test.

- **9,958 rendezvous events / 1,198,251 snapshot and output bytes** match frozen
  C/OpenSSL on both host and i686 Rust. Cases include every challenge bit,
  introduction header mutations, plaintext admission, provider failures, malformed
  TLS replies, mailbox timing, replay, endpoint refresh, work/credit exhaustion,
  wraparound, request exhaustion and reset/reconnect behavior.
- Four new Rust test groups also check owned-key retirement, expiry, source
  routing, quarantine/refresh, receive limits and publication rules. All **18
  client-runtime tests and two compile-fail doctests** pass on both targets.
  The unchanged peer oracle still matches **302,009 events / 51,494,739 bytes**.
- A new generated cdecl probe exercises the actual rendezvous owner in the
  freestanding i686 arena: **36 cases**, including hello/reply/probe wire bytes,
  rejected contexts, replay, reset, retained login sequence and clock wrap. Python
  supplies HMAC; its plaintext fixture explicitly does not authenticate AES.
  All **5,933 arena cases** pass (including 704 peer and 548 native HMAC cases).
  The probe fits the existing 64 KiB mapped stack; no production callback/reentry
  stack bound is claimed. Probe size **31,980 bytes**, SHA256
  `5f77e981c15c4fa147e92a9dd58908665c9a4b26c50e4a6d984737f02a2e388e`.
- Affected host/i686 clippy passes with `-D warnings`. Workspace clippy also
  passes (`cargo clippy --locked --workspace --all-targets -- -D warnings`).
  The workspace permits `large_enum_variant` once, with the reason: the native
  owner uses bounded inline storage without an allocator; separating tags from
  payloads would weaken lifecycle ownership. No new allocation was introduced.
- The first arena attempt exposed libc relocation from a test's derived
  whole-Effect equality. The probe now checks variant patterns and explicitly
  hashes emitted bytes; the actual owner links and executes without new runtime
  helpers. Formatting the entire probe crate also hits its existing path-imported
  test-module resolution problem, so the added probe file was rustfmt'd directly.

Preserved under ignored `private/rust-client-transition/20261103/`:

| Artifact | Source archive SHA256 |
|---|---|
| `pure-rendezvous-v1` | `d5c80bc52ecfbc4328a8b2854610006f5b484d8d934d4f8d6f715bd1d93a4486` |
| `arena-rendezvous-v2` | `8442b165be026c9346ad3ee3c995add3e92eea9e692a183d12c5a22da4674a26` |

Both archive **278 inputs**; archive and member hashes were rechecked. The final
arena archive matches current selected source. The pure archive differs only in
the subsequently fixed/formatted standalone probe file; the pure crate and test
sources are identical. Exact commands/logs are in result.json. README/work-log
prose is outside these selected-source archives. Keep the failed v1 arena result
as diagnostics, not acceptance evidence.

### Next session: install this owner

1. Read the new module and frozen-oracle README. Implement the persistent native
   credential owner and atomic TLS mailbox, including contention and retirement
   tests. Do not initialize the HMAC provider just to retain a login secret:
   current C accepts credentials before any crypto call, and actual initialization
   failure has sticky semantics. Reuse the existing erasing Secret/CNG owners;
   avoid creating another provider cache or serializing secrets for inspection.
2. Implement ControlKey through the existing CNG AES/HMAC code, keeping plaintext
   owned until Introduction::parse consumes its peer key. Add safe typed APIs
   inside vostok instead of calling generated raw C export shims from pure code.
3. Replace the native peer-only Bank resource with the combined rendezvous owner
   (no second Bank or overlapping C key/endpoint/sequence state). Preserve login
   across world-epoch replacement. One approach is an explicit persistent login
   resource with a separately invalidatable match scope, but its transitions and
   pending callbacks need a single coordinator; do not independently reset it
   through both old and new mechanisms. Keep the C socket/native projection
   adapters until their own transfer.
4. Install generated boundaries and remove the corresponding C state/logic,
   then extend native and real-UDP Wine checks to that actual production owner.
   Prove mailbox races, callback reset/replacement, stale results, eligibility,
   cleanup and stack use before claiming cutover. Refresh the arena lock only
   after production code changes. Real play and all later T1/T3–T8 gates remain.

## 2026-11-03 — T2 RNG, AES-GCM and rendezvous HMAC cutover

The production client now performs all P2P/rendezvous cryptography through Rust
and the OS CNG provider. `peer_prediction_crypto_026g.c` is excluded from both code
and state arena blocks and retained as a test reference. Its replacement C file
contains compatibility forwarding functions and the existing system-DLL helper
still used by Winsock. Credentials, rendezvous decisions, sockets and native
projection remain C-owned; T2 and the broader plan are **not complete**.

This turn made implementation/test progress and preserved the unrelated working
tree. No revision/content/simulation row, commit, push, release or player prefix
was changed. This build has not been played or released.

### Ownership and interfaces

- `platform_026g.tsv` adds generated SDK signatures for BCryptGenRandom,
  BCryptCloseAlgorithmProvider, BCryptSetProperty, BCryptGenerateSymmetricKey,
  BCryptDecrypt and BCryptDestroyKey. Existing OpenAlgorithmProvider is reused.
  These are OS exports, not invented game addresses or re-kit findings.
- `vostok::crypto::control` owns per-operation AES algorithms and symmetric keys.
  A key borrows its algorithm, preventing closure before key retirement. Explicit
  close consumes the owner; Drop handles early exits. Cleanup is attempted once
  per acquired resource, including failure, and errors reject plaintext. A
  reported cleanup failure does not prove the OS actually released its resource;
  the adapter does not retry a possibly consumed handle.
- Windows x86 authenticated-mode layout is explicit: 64-byte size, 8-byte
  alignment, the internal gap before cbData at offset 48, and initialized tail
  padding. The SDK's NULL/zero object storage asks CNG to own key storage, paired
  with DestroyKey ([SDK ownership](https://learn.microsoft.com/en-us/windows/win32/api/bcrypt/nf-bcrypt-bcryptgeneratesymmetrickey),
  [authenticated-mode structure](https://learn.microsoft.com/en-us/windows/win32/api/bcrypt/ns-bcrypt-bcrypt_authenticated_cipher_mode_info)).
  This matches the original C boundary; no AES or RNG algorithm is implemented here.
- HMAC, RNG and AES share one immutable process-owned bcrypt.dll loader reference.
  The generic initialization cache distinguishes Loading from Unavailable and
  has explicit sticky/retry policies. Failed DLL loads acquire no reference and
  RNG/AES may retry later, preserving C behavior. Actual HMAC initialization
  failure stays sticky. A loader callback cannot poison an otherwise-new HMAC
  cache merely by observing the dependency in Loading; it returns immediately.
  Missing AES exports do not disable functioning RNG/HMAC capabilities.
- `Secret<N>` erases live owned buffers, including 64-byte plaintext. The derived
  32-byte encryption key is explicitly erased at the exact address supplied to
  CNG before decryption. Moves/stack reuse can leave historical copies, as noted
  in the earlier key-owner entry; this is not an all-process erasure claim. The
  final native gate records zero stores to every byte of that CNG input buffer,
  rather than treating a later read of a retired/reused stack slot as proof.
- `peer_crypto.toml` declares generated `pp_rust_hmac`, `pp_rust_random` and
  `pp_rust_decrypt` entries; safe dispatch lives in `peer_crypto.rs`. Boundary
  calls snapshot the C-owned master key before any loader/provider callback.
  Borrowed messages and output storage have explicit synchronous/non-aliasing
  contracts. HMAC exposes only a complete tag; RNG clears partial output on
  failure; decryption clears the output on every failure and returns plaintext
  only after authentication, exact-length verification and successful cleanup.
  The previous C code did not clear output on every early setup error. These
  output guarantees affect rejected operations, not valid protocol bytes.
- Rust does not consume the C login credential in this transitional interface.
  It owns and erases its temporary snapshot. The existing C epoch guards still
  decide whether a cryptographic result belongs to the current match. Moving
  persistent credentials/rendezvous state into Rust remains the next transfer.

### Verification and limitations

- `check.py native` passes **58 new control-crypto cases** through the actual
  production generated entries: missing DLL/functions, failed/null algorithm or
  key creation, property/hash/decrypt errors, short plaintext, failed cleanup,
  no partial outputs, Windows stdcall/struct layout, exact derived-buffer erase
  writes, independent capabilities, retry policy and loader reentry. A C
  credential is also retired during a loader callback; the result still uses
  the key captured before it. Existing peer epoch/reentry, real native input
  pools, correction/quarantine, guards and teardown checks pass. Largest observed
  stack depth remains **62,904 bytes** for nested peer replacement. AES itself is
  deliberately stubbed in this lane; it is a boundary/ownership check.
- `check.py windows` loads the production arena into isolated Wine 11.8 Staging
  processes. Both the legacy C crypto fixture and its Rust-backed counterpart
  pass the independent OpenSSL AES-256-GCM vector, **896 single-bit packet
  mutations**, RFC4231 HMAC, and RNG smoke checks. The real-UDP fixture now links
  the C compatibility bridge, so its RNG, challenge HMAC, AES introductions and
  peer MACs all execute in Rust/CNG. Setup, direct input, endpoint binding,
  quarantine/refresh, reset/resync, teardown and credentials clearing pass.
  These are Wine tests, not Windows-host or full-match acceptance.
- **5 i686 native crypto unit tests** pass, including generic-cache concurrency,
  reentry, failure/retry publication, live-secret erasure and hash cleanup.
  Client workspace all-targets clippy passes with `-D warnings`. The commands are
  `cargo test --locked -p patches vostok::crypto::` and
  `cargo clippy --locked --workspace --all-targets -- -D warnings` under
  `nix develop`, with cwd `srp-026g/client-patches/rust`.
- The standalone arena probe passes **5,897 cases**, including the existing 704
  C/OpenSSL peer traces and 548 HMAC-provider adversarial/comparison cases. It
  imports the real crypto module via an explicit child-module path. Final probe:
  **20,924 bytes**, SHA256
  `4efceeb97cd5ca3080781602fe8e9a728522f15bf9077d59bdaac0a9132e5d7b`.
- Generated engine/hooks are current; layer checks and **8 generator tests**
  passed. The shared generator itself was not changed this turn. Relevant tracked
  diffs have no whitespace errors. Pure protocol/server/gameplay code was not
  changed and its broad suites were not rerun. Real play, native world-reentry
  safety and frame-cost acceptance remain outstanding.

Final arena: **536,710 bytes** at `0x0a42d000`, SHA256
`ec8c45062ac33d1beb57af6b95d65c6068fb62bb73fa254bc8f32ab52e02be38`.
`link_026g.py --write` refreshed the arena lock; exported addresses are read from
linked symbols. The retired C HMAC provider state is no longer linked.

### Preserved evidence

Under ignored `private/rust-client-transition/20261103/`, all three final runs
contain exact commands, logs, hashes and source archives with **268 inputs**.
Every archived member and the archives themselves were rehashed successfully;
the selected source contents still matched the working tree after these checks.
The Windows artifact also preserves the exact production arena and test EXEs.

| Artifact | Source archive SHA256 |
|---|---|
| `native-control-crypto-v4` | `141e4926218b26f4ea6910c663dfb90e9dc7bbe32a6342d0ec9af77310ec5127` |
| `windows-control-crypto-v4` | `093d3c7c9c1b799cef2087aa4bd95d8765871a3936f5f01ca0f57c5f62426322` |
| `arena-control-crypto-v4` | `f88a21f98b390f006d07ad74f8c3fb431aaadc0f8dd9ff4290b7582573c59965` |

Use the existing `scripts/rust-client-transition/check.py native|windows|arena`
commands with new output directories. The native stock EXE and MinGW/Wine paths
are recorded in each result.json. Early attempts remain diagnostics: the first
implementation needed stronger in-place derived-buffer erasure, the standalone
probe needed an explicit child-module path, and the loader dependency/retry
policies were tightened before these final runs. Do not use earlier artifacts
as the final build. Archives cover selected source, not the entire dirty tree or
installed game resources.

### Next session

1. Transfer the rendezvous owner, starting with a frozen C control-state oracle:
   credential mailbox consumption, per-login request sequence, hello/challenge,
   introduction sequence/instance checks, peer endpoint refresh/expiry, work
   budgets and world/generation rotation. The current C runtime plus archived
   real-UDP fixture are the behavioral baseline.
2. Give the persistent credential exactly one Rust owner across connection/world
   lifecycle changes; eliminate temporary C master-key snapshots when that owner
   moves. Reuse the Rust CNG implementation through a safe typed API, rather than
   creating another crypto cache/provider or invoking raw export shims from pure
   code. Keep received introduction plaintext owned until typed admission and
   erasure; no key/debug serialization accessor.
3. Transfer socket lifetime after the rendezvous state. Keep the temporary C
   native projection adapter until the T6 seam is proven. T1's general bounded
   event/storage work, T3 control envelopes, T4–T8 and opt-in playable acceptance
   still remain; neither this crypto cutover nor its passing tests completes them.


## 2026-11-03 — T2 production peer owner cutover

Rust now owns the peer keys, receive/replay/rate state, hints, quarantine and
outbound sequences in the production arena configuration. C no longer stores a
`pp_link`, duplicate send identity/key, or per-peer send counter. This is a tested
source/build cutover, **not a played or released build**, and T2 remains in
progress. The separate startup-memory work below was preserved. This work made
no revision/content/simulation-compatibility change, commit, push or release.

### Implementation and ownership

- `client-runtime::peer_bank::Bank` owns twenty bounded peer slots. The validated
  incoming identity selects its own slot. Refresh preserves quarantine, replay
  and outbound sequence; a changed identity replaces them. Reverse-direction
  encoding uses the same owned key. Reservations happen before hint admission
  and authentication, so failed encoding still consumes the sequence; the final
  u64 value is used once and never wraps. The old pure C machine is excluded from
  `peer_prediction.code` in `patch_026g.py`; it remains a test/reference source.
- `Owner::replace` immediately invalidates old work and keeps at most one pending
  replacement during an active callback. A newer replacement retires the previous
  pending resource. Return/unwind publishes the survivor; destruction can cancel
  it. Retired values are dropped outside the RefCell borrow, after reserving the
  next epoch. Old handles cannot cancel the replacement. This does not implement
  the general transport event queue or larger storage owner still needed by T1.
- `hooks_026g.py` accepts `[[export]]` with C prototype, typed vostok boundary and
  safe handler. It generates `arena_exports_026g.h`, the NASM cdecl entry and Rust
  shim; exports have no fictional original engine callee, site or patch number.
  Invalid signatures/collisions are rejected. Arguments currently occupy one
  stack dword each. Existing generated hook entries retain their contracts.
- `vostok::peer_runtime::Call` parses each private synchronous byte buffer into
  typed lifecycle or player operations. Only player operations carry PlayerId;
  start has no meaningless epoch/player fields. Runtime checks the actual OS
  thread before opening the owner. Every subsequent command carries its captured
  LE64 epoch. Outputs are copied only after the owner accepts the completed
  operation. No Rust layout, mutable peer reference or engine pointer escapes.
  `peer_prediction_runtime_026g.h` documents all command sizes/result codes.
- An ordinary recursive operation retires speculation rather than retaining
  hints after a recursively applied native confirmation. Lifecycle replacement
  can still finish after the old callback. Provider/key construction captures
  its owner handle before any loader callback. Old authentication may finish,
  but cannot publish a frame, packet, identity or result into the new owner.
- C retains endpoint eligibility, credentials, socket/rendezvous and temporary
  native projection. `pp_peer_*` functions exchange copied values and epochs.
  Existing connect/reset/destroy hooks construct/retire Rust state; no competing
  hook owner was added. Native correction captures the epoch before calling the
  original engine. Rendezvous hello signing now uses a local packet and checks
  the epoch before committing/sending; random failure cannot disconnect a
  reentrantly created replacement. The pump checks epoch changes across effects.
  These checks do not settle all native world-step/replay lifetime obligations.

### Verification

- `check.py native`: actual compiled Rust bank/CNG adapter/generated export with
  actual 0.26g input/event pools, timestamp/discard/dirty bookkeeping and C
  projection. Existing correction, quarantine, pool/history guards, long frame,
  same-time reset and destruction scenarios pass. New provider-callback cases
  cover wrong-thread calls, two replacements, stale teardown, pending
  cancellation and recursive confirmation. Retired encoding leaves its output
  untouched; provider handles close. OS crypto, socket/roster selection and
  physics are controlled boundaries in this lane.
- The old 32 KiB emulator stack was insufficient: introduction reached below
  that mapping. The fixture now has a bounded 128 KiB stack below entry and
  measures executed stack depth, failing at its 96 KiB test ceiling. The observed
  maximum is **62,904 bytes** including nested replacement; ordinary scenarios
  previously measured **37,236 bytes**. This is evidence about these compiled
  paths, not a universal game-thread stack bound or frame-cost measurement.
  Avoid copying this by-value design into substantially larger transport state
  without T1's explicit storage owner and measurements.
- `check.py windows`: **real nonblocking UDP and CNG under Wine 11.8 Staging**
  pass challenge/intro, direct packets, endpoint rejection, quarantine-preserving
  refresh, resync, destruction, credential clearing and intrusive-reference
  accounting. The fixture loads the lock-verified production arena and calls its
  Rust peer export. Its C socket/control adapter is compiled separately from the
  same sources; the old C codec acts only as the remote sender. The existing CNG
  tamper/HMAC/entropy fixture also passes. An isolated prefix is used; the loader
  reserves its own IAT storage and allocation-granularity-padded arena mapping.
  This is neither a Windows-host test nor a whole-game match.
- `check.py peer`: **14 tests plus 2 compile-fail doctests pass on host and
  i686**, including **302,009 events / 51,494,739 output bytes** matching the
  frozen C/OpenSSL oracle on each architecture. New bank tests cover reversed
  packets, failed-encode sequence consumption, refresh, quarantine, replacement,
  exhaustion and key retirement. Both targets' affected-crate all-targets clippy
  pass with `-D warnings`.
- `check.py arena`: **5,897 cases pass**, including 704 peer traces, 548 CNG
  failure/erasure/comparison cases and existing protocol/runtime contracts. The
  probe now includes initialized `.data` as well as `.bss`: the expanded owner
  enum's initial representation is not all-zero. Probe: **20,804 bytes**, SHA256
  `bb6d8768923ac858a3bae2bca26576193090b0b861d1626750edb5cebabc3a90`.
- Focused native Rust `cargo test --locked -p patches vostok::`: **20 pass**.
  Client workspace all-targets clippy passes with `-D warnings`. Generated engine
  and hook files are current; `hooks_026g.check_layers()` passes. Export generator
  tests pass. `selftest_026g.test_hook_kinds(original)` passes **24 entry-kind
  checks and 9 generator/equivalence tests**. Relevant tracked diffs have no
  whitespace errors. Full game/server suites and real play were not run.

The final arena is **532,614 bytes** at `0x0a42d000`, SHA256
`95434537ce18cb5c3ead70e5982d27c159f531a491453b6692afa0947743ace9`.
`link_026g.py --write` refreshed the lock. The later clippy correction produced
an identical arena, so passing native/Windows checks were not repeated for it.
The entry address comes from linked symbols, never a fixed address in source.

### Artifacts and exact commands

Under ignored `private/rust-client-transition/20261103/`, every lane below
contains commands, logs, selected-input hashes and a verified source archive
(263 inputs). Archive SHA256s:

| Artifact | Result | Source archive SHA256 |
|---|---|---|
| `native-peer-owner-v3` | passed | `425a701551727d8cea6a8ecb691904afd506d09f5a75d7740fd529ef6078a3bc` |
| `windows-peer-owner-v3` | passed; includes production `arena.bin` | `93fa07957f575ea7a636c537fb32dddc40f2c31af5f59686d074721892af4fb4` |
| `pure-peer-owner-v4` | passed | `936dd855538a14cb0f095df2b45561f4db0139b3daddadd1d325c97135a3eb07` |
| `arena-peer-owner-v5` | passed | `30773c263afae325b2e3be6acf16c8e7612d343e7bc279be585db11b9a9dcec0` |
| `final-peer-owner-source` | final source capture, validation references in JSON | `34be6e4dbde8928b17b5449eebc5d7c2b16507643a0b7816d6ca055b23d617f2` |

All archive members were rehashed and matched their manifests. The final capture
includes the generator's improved invalid-prototype diagnostic, which does not
change generated output. Earlier captures predate that diagnostic, the probe
`.data` fix and/or the byte-identical clippy change. AGENTS.md was also updated
concurrently outside this task; it was reread and preserved. Failed earlier lane
attempts remain diagnostic artifacts, not acceptance evidence.

Run lanes with `nix develop ./srp-026g --command python
srp-026g/scripts/rust-client-transition/check.py <lane> --out <new-directory>`.
Native uses `--stock ../srp/0.26g-original/Survarium/game/binaries/x86/survarium.exe`.
Windows compiler/runtime paths and exact arguments are in its result.json;
`--windows-libdir` is required for this installed MinGW runtime. Supplemental
commands/output are in `peer-owner-final-checks.log` and
`peer-owner-entry-checks.log`. The selected-source archive is not a backup of the
entire dirty tree, game resources or the owner's unrelated work.

### Next session

1. Continue T2 with the rendezvous owner. First capture the remaining C control
   lifecycle/bytes as an oracle: TLS credential mailbox consumption, login request
   sequences, hello/challenge, introduction replay, endpoint refresh/expiry,
   generation rotation and bounded work. Keep only one owner at each cutover.
2. Extend the generated OS boundary for RNG and AES-GCM with explicit secret,
   algorithm and per-operation handle ownership; preserve the real CNG vectors
   and failure behavior. The Rust HMAC owner is already production code. Do not
   introduce raw duplicate peer keys or a substitute cryptographic algorithm.
3. Transfer rendezvous/credential state and then socket lifetime into Rust;
   keep native projection behind copied/epoch-checked values until T6. Repeat
   the real-UDP/native scenarios for affected paths, including failed setup and
   teardown. Larger transport storage needs a deliberate bounded owner, not a
   larger Bank moved through every callback.
4. T2's opt-in playable acceptance, T1's native world/lifetime proofs, T3's control
   envelopes and T4–T8 remain unfinished. Native simulation/replay safety and
   frame cost are not established by these fixture passes. Preserve off-by-default
   behavior and release separately only through the owner's release workflow.


## 2026-11-03 — Startup arena allocation on older Wine

Separate from T1–T8: implemented Rust `startup_memory` (not yet merged; its patch number is
assigned when it lands) in the
existing arena, with generated bindings/hook entry and an exclusive retry
owner. After both native attempts fail, it decreases resource requests by
64 MiB per attempt down to the configured minimum. Success consumes the
owner; genuine exhaustion retains the native fatal check. No revision,
content or simulation-compatibility change, commit, push or release.

The reference source already has fragmentation-aware region selection.
Native Wine 9 testing identified the actual final failed-allocation check
at E9BA2. Removing that conditional alone would accept null arena pointers.
Function/ABI findings are in the re-kit; details in
[startup_memory.md](notes/startup_memory.md).

### Verification and limits

- Two i686 Rust budget tests and client `patches` all-targets clippy with
  `-D warnings` passed. The installed Rust/NASM hook passed
  `check_startup_memory_026g.py`: bounded retries, alignment, explicit floor,
  unchanged success, exhausted/invalid boundaries, descriptor identity,
  stack/nonvolatile/volatile/SSE preservation and the native fatal guard.
- Existing `check_memory_defaults_026g.py` and `check_engine_026g.py` passed.
  Focused self-tests `test_apply` and `test_hook_kinds` passed, including
  24 generated entry-kind checks and 7 generator/equivalence tests.
- The runtime probe executes the copied real client and native Win32
  allocator, stopping before video detection. Each run has an isolated Wine
  prefix and Xvfb display; no player prefix or server was used.

| Runtime | Prefix | Final executable result |
|---|---|---|
| Wine 9.0 (Nixpkgs classic 32/64-bit build) | win32 | Passed after smaller retry: managed 1,073,545,216 bytes, unmanaged 715,325,440 bytes |
| Wine 9.0 (same build) | win64 | Passed after smaller retry: managed 1,237,647,360 bytes, unmanaged 618,332,160 bytes |
| Wine 11.0 WoW64 | win64 | Passed on original first allocation; retry unused |
| Wine 11.8 Staging WoW64 | win64 | Passed on original first allocation; retry unused |

The pre-change Wine 9 win32 control failed at E9BA2 as reported. A second
control made from the final EXE by restoring **only** the five original bytes
at E9B96 also failed there. Thus the result is attributable to this hook,
despite unrelated concurrent work in the checkout. The probe checks both
arena addresses are non-null before reporting success. This is not testing
Ubuntu's packaged Wine binary, Windows, DXVK, login, map loading or gameplay.
The existing warning after a successful page-file fallback is unchanged.

Final full client SHA-256:
`034ad35d1405f7b0f594511e022381b75ad1a472f0f5f3f38c8804d65be21955`.
Arena: 516,230 bytes, SHA-256
`a2f22e8e268d3116cf1e354ee4a0eb62f505d1c91169f2bfe284fd549416840e`.
Runtime commands, source/probe hashes and logs are preserved under ignored
`private/startup-memory/20261103/`; `scripts/startup-memory/check.py` is the
reusable runner. Source fragments accompany the binary evidence, not a
claim that the entire shared dirty checkout has been archived.

### Handoff

Implemented, host/native tested and real Wine startup-allocation tested;
**not played or released**. Full pre-push checks were not run; there was no
push or PR. Before shipping, run the required complete suite and separately
test graphics/login/map loading with a suitable graphics stack. T1–T8
remain at their independent migration statuses below. No release is authorized.

## 2026-11-03 — T2 native CNG key owner

The previous turn made progress on the pure peer machine. This turn added its
production HMAC key implementation in vostok, generated SDK bindings, native
failure/erasure/comparison checks, and real CNG interoperability under Wine.
The live peer/socket/projection owners remain C. T2 is still in progress.

### Implementation and boundary decisions

`client-patches/rust/patches/src/vostok/crypto.rs` defines Key implementing the
pure peer MacKey contract. Key is neither Copy nor Clone and exposes no secret
serialization/debug access. Key::take consumes a writable 32-byte source and
erases it even on provider failure. The owned live bytes are erased on drop.
This does not claim that Rust moves, prior stack slots, OS memory or provider
internals contain no historical copies. A fixed-size comparison uses volatile
reads of every byte, then one equality decision; it cannot become early-exit
memcmp in the tested arena build.

One immutable CNG SHA256/HMAC algorithm and one owned bcrypt.dll loader reference
are process-owned. A New/Loading/Ready/Unavailable atomic publication state gives
one initializer exclusive ownership and acquire/release readers. Loading returns
unavailable immediately, including reentry, rather than spinning across loader
calls. Failure/unwind becomes sticky Unavailable. Key is Send through immutable
Provider: each operation creates its own hash, never sharing a mutable hash.
This module touches OS resources only, not an engine world or game-thread token.

Hash owns each successfully created nonnull CNG handle. Update failure drops it;
finish always closes it; destroy failure rejects output; explicit close cannot
also run Drop. Provider failures never expose partial tags. The SDK supports
provider-allocated hash objects for null storage/zero size on Windows 7+, paired
with DestroyHash ([CreateHash](https://learn.microsoft.com/en-us/windows/win32/api/bcrypt/nf-bcrypt-bcryptcreatehash)).
The cached algorithm follows the existing C provider lifetime; the new loader
always acquires its own reference, so it cannot borrow another caller's unloading
DLL. No new global allocator, crypto algorithm or unauthenticated fallback.

`platform_026g.tsv` records DLL/export/C prototype/Microsoft source for
GetSystemDirectoryW and the five HMAC CNG calls. engine_026g.py generates their
stdcall aliases and typed GetProcAddress resolvers in raw::platform. Signed int
maps to i32 for NTSTATUS. No SDK function receives an invented game VA/re-kit row;
the existing reviewed kernel32 IAT bindings are reused. Loading/ownership stay
in vostok. rust_patches.md documents this extension. RNG/AES intro decryption
remain C and still require a later responsibility transfer.

### Verification and artifacts

- Native i686: **4 crypto tests** pass (single-owner publication, eight-thread
  initialization race, loader reentry/failure/unwind, secret take/drop erasure,
  create/update/finish/destroy failures and exactly-once hash cleanup). Native
  workspace all-targets clippy passes with -D warnings; the first run requested
  NonNull::dangling in the test fixture and was fixed. Generated files are current
  and hooks_026g.check_layers passes.
- The actual adapter now runs in the freestanding arena probe. **548 new crypto
  cases** exercise generated stdcall resolution/cleanup, missing exports, bad
  directory lengths, provider errors/null handles, sticky initialization failure,
  retry after per-operation failure, no partial output, source and live-owner
  erasure, and every tag/key bit. All 256 one-bit key differences execute the
  same **683 instructions / 95 memory reads** as equality, with identical read
  addresses. This is structural evidence for this compiled comparison, not a
  universal CPU timing proof. OS crypto is stubbed with Python HMAC in this lane.
- Together with the peer/core/runtime checks, **5,897 arena cases** pass. Artifact
  `private/rust-client-transition/20261103/arena-cng-owner-v2/`: 257 source inputs,
  archive SHA256
  `84123d40ce5da673a4f46e193770f50dd5919c185efc567e7d1ea7e74f66daa3`.
- New `check.py crypto-windows` loads that exact linked Rust image into an isolated
  i686 Windows test process. Only the game's kernel32 import slots are supplied;
  the Rust adapter resolves real CNG. **1,539 cases pass under Wine 11.8 Staging**:
  RFC4231 HMAC, agreement with the existing C provider for lengths 0..512,
  tampered tags, key comparisons and source erasure. This is not a Windows-host
  run or a playable-game check. Artifact
  `private/rust-client-transition/20261103/windows-cng-owner-v2/`: 257 source inputs,
  archive SHA256
  `36ef5d368fb30466fa1c77427081e83b25ffecc07846aaf29e1a5c57bf9fe7b2`.
- Both successful artifacts contain the same **20,232-byte** probe, SHA256
  `438e0993be49cb5321d8b1bbcd9f5367b4cc4ae7b4d61974ec75c404d583e8ca`.
  Every archived source was read back and hash-verified. Only explanatory
  generator/doc comments changed after the final capture; generated bytes agree.

Failures retained: rustfmt traversing a path-included module looked for its test
child at the wrong path (format the probe with skip_children=true); initial arena
harness expected absolute IAT symbols in the linker's local symbol list (now
reads the engine manifest); initial Windows runner found the game's IAT address
already occupied by its process. The final runner reserves that range inside its
own fixed-base PE .bss and checks bounds before writing. It never frees or
replaces another allocation. Old failed artifact folders are not pass evidence.

Reproduce from the repository root (use new output directories):

```sh
nix develop ./srp-026g --command bash -c 'cd srp-026g/client-patches/rust && cargo test --locked -p patches vostok::crypto && cargo clippy --locked --workspace --all-targets -- -D warnings'
nix develop ./srp-026g --command python srp-026g/scripts/rust-client-transition/check.py arena --out /tmp/srp-cng-arena
nix develop ./srp-026g --command python srp-026g/scripts/rust-client-transition/check.py crypto-windows --out /tmp/srp-cng-windows --windows-cc /nix/store/0n49ig66cbwnq4n4298dj02j86c3d2s8-i686-w64-mingw32-gcc-wrapper-15.2.0/bin/i686-w64-mingw32-gcc --windows-libdir /nix/store/4j1sgd6l2h8yhkzx7943ylplyc7y2dny-mcfgthread-i686-w64-mingw32-2.3.2/lib
nix develop ./srp-026g --command python srp-026g/client-patches/link_026g.py --write
```

The production arena lock was regenerated and compared byte-for-byte with both
successful source archives: unchanged, 516,230 bytes, SHA256
`a2f22e8e268d3116cf1e354ee4a0eb62f505d1c91169f2bfe284fd549416840e`.
No gameplay hook constructs Key yet. No revision/simulation change, commit,
push, full pre-push suite, real play or release happened.

### Next session: transfer live peer ownership

1. Recheck status; preserve unrelated startup_memory and other dirty work. Use
   the native Key, not the peer/arena test providers. Do not keep adding isolated
   replacement primitives when the next dependency is the live ownership bridge.
2. Replace the embedded C pp_link and pp_peer pointer API together. C currently
   retains receive and send copies of the same peer key, checks receive.tag for
   probes/publish, and returns its address to projection/confirmation. Rust should
   own peer identity/replay/hints and outbound encoding; C may temporarily keep
   endpoint/socket/native-memory adaptation. Return bounded values through a
   generated arena entry, never expose/transmute Rust enum layout or retain a
   second mutable peer machine. RustEntry already supplies the cdecl stack shim;
   the declarative hook generator needs an arena export interface without a
   fictitious original engine callee.
3. Preserve control() semantics: same epoch/key refreshes endpoint/introduction
   age without resetting replay/quarantine/outbound sequence; only a new identity
   replaces it. The native bridge must erase transferred plaintext/key buffers.
   A reverse-direction encoder using the owned identity can avoid duplicate raw
   key storage. Preserve original pp_encode/probe bytes/provider failure behavior.
4. Tie construction/reset/destruction to the existing C lifecycle sites and the
   Runtime/Owner gate. Reentrant initialization/teardown must revoke stale work;
   do not install a competing hook. T1's bounded deferred lifecycle handling still
   needs implementation where a replacement arrives during an active callback.
5. After cutover, run the existing adversarial, real-socket, crypto and native-pool
   scenarios against Rust. RNG/AES/control/transport and T3–T8 remain open; HMAC
   evidence alone does not prove live projection, rollback or gameplay safety.

## 2026-11-03 — T2 bounded peer machine and C equivalence

The previous turn made progress on T1 ownership. This turn began T2 by porting
peer_prediction_026g.c into safe, allocation-free Rust and exercising the port
on host, i686 and the freestanding arena. T2 remains in progress: the live client
still uses the existing C peer machine, runtime and projection adapter.

### Implementation

`crates/client-runtime/src/peer.rs` owns Closed/Open/Quarantined state, identity,
replay sequence, rate credit and up to eight hints. Only transition mutates it;
frame expires and copies a bounded owned view together. Pair and Hint constructors
apply admission at the boundary. ConfirmedInput deliberately preserves arbitrary
server action bits so confirmation can contradict a speculative hint. New
GameTime wrapping_since/is_after helpers centralize nearby clock ordering.

MacKey is an owned provider contract, not a replacement crypto implementation.
Identity/Link are not Copy or Clone. Repeated introduction drops its incoming key,
quarantine retains only the identity, and replacement/reset/drop retire the old
key. Production integration must implement constant-time comparison, exact
HMAC-SHA256, provider failure and secret erasure in the native adapter. Test-only
keys do not establish that Windows contract. No unauthenticated fallback exists.

Preserved details include the stricter hint action mask 0x9bfff3ff, half-float
rotation bounds, exact 76-byte encoding, two HMAC calls for probe encoding,
header checks before rate charging, credit consumption on authenticated-path
rejection, monotonic u64 sequences without wrap, repeated-identity quarantine,
no live-hint eviction, off-grid times and unsigned game-clock wrap. An Ignored
or Rejected outcome can still update rate/probe/floor state exactly as C did.

`tests/peer_baseline/` freezes the original untracked C machine/header byte for
byte; README records their hashes. oracle.c supplies real OpenSSL HMAC and
serializes every relevant live state field, ignoring only dead union/array bytes.
Do not update the oracle to follow Rust. SHA2 is a test-only dependency; the
production core adds only the path dependency on net-protocol. Both Cargo locks
were refreshed. No native gameplay hook or raw engine function was added.

### Verification

- Host and i686: all 10 client-runtime tests and 2 compile-fail doctests passed.
  The differential test compares **302,009 events / 51,494,739 output bytes** on
  each target: outcomes, crypto call counts, identity, floor/rate/credit, sequence,
  ordered hints, and exact encodings. It includes every wire bit, truncation,
  authenticated malformed values, provider failures, replay, probes, quarantine,
  replacement, capacity, clock boundaries, 65,536 adversarial samples and mixed
  persistent traces. A separate test checks key retirement ownership.
- i686 net-protocol: all 14 tests and its doctest passed. Host/i686 targeted
  all-targets clippy passed with -D warnings. The first lint run found one manual
  is_multiple_of in a test; fixed. Native client runtime tests (3) and native
  workspace all-targets clippy also passed after the dependency change.
- `check.py peer` now archives and runs the host/i686 differential and lint gates.
  Use `private/rust-client-transition/20261103/peer-core/`: passed, 252 inputs,
  source archive SHA256
  `e91d06040dc668023c1b4c6bbb3fbfe36375ce4d3024352f06fbdce47c03b3d8`.
- The arena probe instantiates the actual peer machine through a generated cdecl
  entry and compares **704 traces** with the frozen C/OpenSSL oracle. Python
  supplies real HMAC at a test-only cdecl stub. It does not exercise Windows
  crypto, sockets or projection. Together with previous checks, **5,349 cases**
  pass, including caller stack/nonvolatile registers and ownership type checks.
- The initial arena build found a real portability problem: slice equality on
  the probe's twelve zero payload bytes emitted a libc bcmp / R_386_PLT32
  relocation. The bounded byte scan now matches C and links without that symbol.
  Keep the failed arena-peer-core artifact as evidence; use the final
  `private/rust-client-transition/20261103/arena-peer-core-v2/`: passed, 252 inputs,
  archive SHA256
  `038df13ea1d4e2c7eb12e6bd398f1cec189c1ff2f6c060658e051796b92321bc`.
  Probe size **18,704 bytes**, SHA256
  `16d78fcba43111b24cebd7fb382633e86ecef06853768b02298842e282147a72`.
  Every source in both final archives was read back and hash-verified.

Reproduce from the repository root:

```sh
nix develop ./srp-026g --command python srp-026g/scripts/rust-client-transition/check.py peer --out /tmp/srp-peer-check
nix develop ./srp-026g --command python srp-026g/scripts/rust-client-transition/check.py arena --out /tmp/srp-peer-arena
nix develop ./srp-026g --command python srp-026g/client-patches/link_026g.py --write
```

The production arena lock was regenerated and is identical to this turn's
pre-regeneration archive: 516,230 bytes, SHA256
`a2f22e8e268d3116cf1e354ee4a0eb62f505d1c91169f2bfe284fd549416840e`.
This differs from the prior turn's a438 hash: separate startup_memory work and
its generated bindings appeared in the shared tree between captures and are
included in these source archives. They were preserved, not claimed as this
port's changes. No revision/simulation change, commit, push, full pre-push run,
real play or release occurred in this turn.

### Next session

1. Recheck shared status and current plan. The original C machine remains in the
   production arena. T1 still needs real lifecycle hooks and bounded deferred
   events/storage; safe generic ownership alone does not prove world lifetime.
2. Implement the native secret owner/provider behind vostok using existing
   platform crypto, including failure, constant-time comparison and erasure.
   Test providers in peer/tests.rs and arena-probe/src/peer.rs are never production
   implementations. Keep raw crypto/FFI out of the pure machine.
3. Replace live C peer ownership through one generated bridge. The C runtime
   embeds pp_link at peer_prediction_runtime_026g.c:77, tests its tag at :328/:386,
   and returns its address from pp_peer (:360). The native projection calls
   pp_frame and pp_transition on that pointer. Replace these ownership/API uses
   together; do not transmute Rust state into the C union or keep competing
   mutable copies. Existing RustEntry supports generated cdecl exports, whereas
   hooks_026g.py callback hooks currently require an original engine callee.
   Determine the minimal generated arena-to-arena interface before live cutover.
4. Existing reset/destructor hooks already own the sites. Integrate their
   construction/reset/destruction and owning-thread policy without a second hook
   owner. Then run real Windows crypto/socket and native-pool checks against Rust.
   T2 completion requires those integration checks and opt-in playable behavior.
5. T3 control/static-info/snapshot decoding and T4–T8 remain open. No timeline,
   native move scheduler or world simulation ownership transferred in this turn.

## 2026-11-03 — T1 native thread gate and ownership contracts

The previous turn made progress on shared codecs and freestanding compilation.
This turn added the actual native thread gate over the non-copy owner, linked it
as a client dependency, and exercised its generated Windows import and callback
entry paths. T1 remains in progress: no gameplay hook constructs this owner yet.

### Implementation and review

`client-patches/rust/patches/src/vostok/runtime.rs` defines Runtime<T: Send>.
A verified initialization hook must bind explicitly. An incidental unbound
callback cannot claim the runtime. Every access checks the actual generated
GetCurrentThreadId binding before forming a reference to its Owner. Foreign
threads cannot access or rebind it. Same-thread reentry shares only Owner; its
existing transition machine rejects recursive mutation but accepts invalidation.
No lock spans external calls. Cleanup remains after the active callback returns.

An initial version allowed owner handles to escape a checked callback. Review
tightened this: callback lifetimes now prevent that escape, and entry/exit use
atomic acquire-RMW/release publication. This also synchronizes Rust state if the
OS reuses a terminated thread's ID. T: Send is deliberate: it permits safe Rust
resource handover/drop in that case, not native-world access. World references
and thread-sensitive engine destruction still require separate scoped effects.
Do not reuse the existing unconstrained Sync Lock or Copy-only GameCell.

`client-runtime::Owner::current` captures a handle for a new synchronous entry,
so state can persist between checked native callbacks. Delayed/reentrant work
must retain its original attachment identity, not reauthorize against a new
current owner. During revocation, current still names the old attachment but
run/effects reject it; after callback cleanup there is no current attachment.

The client Cargo manifest/lock now includes client-runtime. The native gate is
in vostok, where raw access belongs; pure owner code remains unsafe-forbidden.
No function/ABI discovery required a new re-kit row: the existing reviewed
engine_get_current_thread_id binding at IAT 0x870118 is used directly.

### Verification

- i686 client workspace: 3 new runtime tests passed. They cover explicit binding,
  actual host threads with distinct test identities, an eight-thread first-bind
  race, reentrant invalidation, exactly-once cleanup and stale replacements.
- i686 client-runtime: 8 owner tests and 2 compile-fail doctests passed, including
  the new current-epoch test. Both the client workspace and client-runtime passed
  all-targets clippy with `-D warnings`.
- The arena probe now includes the **actual** native gate, hook types, generated
  engine bindings and engine-function library. The GetCurrentThreadId provider is
  stubbed through its real IAT slot; this is not a Windows API implementation.
  Twenty-five new native lifecycle cases cover persistent resources across
  callbacks, wrong/unavailable IDs, reentrant invalidation, stale effects,
  replacement and failed-attachment cleanup. With the existing codec checks:
  **4,645 freestanding cases passed**. Caller stack/nonvolatile registers pass.
- The probe also compiles one valid use and rejects two invalid programs against
  the actual adapter: escaping an Owner reference and storing non-Send resources.
  The initial probe import put hook.rs outside crate::vostok and failed its
  restricted visibility; the probe hierarchy was corrected. No production
  visibility was relaxed to make the test pass.

Commands from the repository root:

```sh
nix develop ./srp-026g --command bash -c 'cd srp-026g/client-patches/rust && cargo test --locked -p patches vostok::runtime && cargo clippy --locked --workspace --all-targets -- -D warnings'
nix develop ./srp-026g --command bash -c 'cd srp-026g && cargo test --locked -p client-runtime --target i686-unknown-linux-gnu && cargo clippy --locked -p client-runtime --all-targets --target i686-unknown-linux-gnu -- -D warnings'
nix develop ./srp-026g --command python srp-026g/scripts/rust-client-transition/check.py arena --out private/rust-client-transition/20261103/arena-runtime-v3
nix develop ./srp-026g --command python srp-026g/client-patches/link_026g.py --write
```

Use `private/rust-client-transition/20261103/arena-runtime-v3/`: passed, 240
source inputs, archive SHA256
`97ace6ca1db775ee7db426aebb7bb57d6c86836583ee4b567195884311b6b683`.
Every archived source hash was read back and verified. Probe size **11,304 bytes**,
SHA256 `e5ebf102b33f21211048fabcd3406e049b6bb88aaa9d21eaffd7dd70b2c760d9`.
The v2 run passed the earlier interface; v3 is the final scoped interface proof.

The final arena lock was regenerated and compared with the archived pre-runtime
lock in server-input-codecs/source.tar.gz: **identical**, 516,230 bytes, arena
SHA256 `a43800aa9e62d03e2520b26303697f15635f6a908545b4ea00494d097c198b4c`.
The generic runtime is not instantiated by a gameplay hook yet and emits no live
arena bytes. This is intentional evidence of current scope, not a client cutover.
No revision/simulation change, commit, push, full pre-push suite, real play or
release occurred.

### Next session

1. Recheck status. T1 still needs bounded deferred events/storage and actual
   construction/reset/destructor integration; the generic gate does not establish
   native world-effect safety. Real wrong-thread teardown must never be silently
   ignored while an engine effect could still access the world.
2. Begin T2's bounded peer machine port against the archived C fixtures. The pure
   C machine is only about 220 lines in peer_prediction_026g.c, with 8 hints per
   peer and 20 peers; preserve HMAC authentication, rate limits, quarantine,
   timestamp wrap and action mask 0x9bfff3ff. Its runtime/native adapter remains C.
3. Determine the generated callback bridge needed to replace C entry points
   without adding hand-written engine bindings. Existing pp_core_reset_hook /
   pp_core_destroy_hook already precede native release and overlap those sites;
   do not install a second independent owner/hook at the same site. Retire each
   C responsibility as its Rust successor takes it.
4. Keep T3 control/static-info/snapshot decoding and T4–T8 open. The allocator-free
   probe is not evidence of real sockets, a game-thread hook, rollback or play.

## 2026-11-03 — T3 time/input codecs and freestanding execution

The previous turn made progress by extracting ACK/framing. This turn added the
time/input codecs, connected production server paths to them, implemented the
client's input-event decoder and executed the exercised codec paths as actual
freestanding i686 arena code. The transition remains active; no client socket,
native match machine or timeline owner has been replaced yet.

### Implementation and compatibility

- `net-protocol/src/time.rs`: GameTime, TickByte, validated TickOffset and
  grid/precise WireTime variants. `resolve_checked` rejects outside-u32 times;
  `resolve_wrapping` preserves native unsigned wrap explicitly. Signed half-range
  ambiguity resolves backwards. Server tick helpers now re-export this code.
- `net-protocol/src/input.rs`: DC/DD parsing and bounded encoding, raw half-float
  rotation/action values and the existing server rotation-admission predicate.
  E9–F5 decoding includes membership, single and columnar batch relays,
  move/discard, and profile events. Batch storage borrows validated columns and
  yields players in mask order without allocating. Input-event decoding requires
  a validated 1–20 roster; player IDs cannot be constructed from unchecked bytes.
- `survarium::v026g::match_msgs`: production DC/DD parsing, single-relay value
  encoding and rotation admission now consume the shared core. The public server
  WireTime/PlayerInput/message APIs are preserved. Raw rotations and all action
  bits remain unchanged, including bit 26 and bit 31; this does not fix the
  separate native quick-slot defect or change simulation/replay behavior.
- `survarium/tests/input_protocol.rs`: comparisons with the independent client
  model, plus the pre-extraction client-input contract and tick arithmetic.
  No production code imports the client model as its decoder.

The old server WireTime compatibility struct still permits invalid public `ms`
and its old `resolve` addition is unchanged. New typed callers cannot construct
invalid offsets and select checked/wrapping overflow behavior explicitly. The
zero-roster helper discrepancy is also preserved; input events are decoded only
after a valid roster exists. Remaining control/static-info/snapshot envelopes
still need shared decoding and bounded decompression/native effect contracts.

### Tests and limitations

Passed on host: 14 net-protocol tests + its compile-fail doctest, 115 existing
match protocol tests, 4 new input equivalence tests, and 33 match-server tests
selected by `input` (relay, late correction, admission, profile, resync and bots).
Host `cargo clippy --locked -p net-protocol -p survarium --all-targets -- -D warnings`
passed. The input test covers all 131,072 tick/offset combinations for DC/DD,
all binary16 patterns in the core, sparse/full batch columns and malformed event
fields. An initial test compile failed on an ambiguous integer type; corrected.

On i686, all 14 core tests and its doctest pass. Attempting the survarium model
integration test on i686 fails before tests in existing
`binary-config-parser/src/lib.rs:36`: its assertion requires BinaryValue alignment
8, but this target gives 4. This server/resource crate was not changed to make a
test pass; the new client core has no dependency on it. Do not claim the entire
survarium comparison ran on i686.

Commands run under `nix develop ./srp-026g --command`, with Cargo in `srp-026g`:

```sh
cargo test --locked -p net-protocol
cargo test --locked -p survarium --lib v026g::match_msgs
cargo test --locked -p survarium --test input_protocol
cargo test --locked -p net-protocol --target i686-unknown-linux-gnu
cargo test --locked -p survarium --test input_protocol --target i686-unknown-linux-gnu # fails as described
cargo clippy --locked -p net-protocol -p survarium --all-targets -- -D warnings
cargo test --locked -p match-server --lib input
```

`private/rust-client-transition/20261103/server-input-codecs/` records the
credential/TLS/rendezvous checks (4 tests), match protocol regressions (115) and
input-model comparison (4), all passed. Its source archive has 588 inputs, all
hashes read back and verified; SHA256
`d00e8d639a2cd3d4a740bee6b7f9802b9973c6df22bb964e8b24d7593baa8aa9`.
`match-input-integration.log` there records the additional 33 server tests.

### Freestanding arena proof

Added `scripts/rust-client-transition/check_arena.py` and `arena-probe/`.
The probe uses the actual link_026g.py compiler/sysroot/linker, the arena's real
`vostok::rt` memory routines and generated RUST_CDECL entries. It imports the
shared codec as a normal path dependency; no allocator or libc is linked. Only
the panic diagnostic logger is stubbed. The probe is never installed in an EXE.
No arena lock or client-patch source was changed.

Unicorn passed **4,620** cases: variable u128 ACK shifts and all tails, valid and
malformed datagrams, 252/253-message limits, individual and columnar inputs,
precise times and wrap at time zero. Calls deliberately start with a dword-aligned
game-style stack; generated entries restore the caller's stack and nonvolatile
registers. Linked probe size is **6,444 bytes**, SHA256
`e075ad534410537387655cd97078e31f4f00ffd053f6048c1c9d1c2f3a529375`.
No undefined compiler helper was required by the exercised paths. This is not
yet a test of Owner, real engine hooks, Windows sockets or world ABI operations.

```sh
nix develop ./srp-026g --command python srp-026g/scripts/rust-client-transition/check.py arena --out private/rust-client-transition/20261103/arena-codecs
```

`arena-codecs/result.json` is passed, with 238 source inputs; archive SHA256
`386b6d442a09a493f5782c7576d4609772e2dbd5d0362f65532d9ec2018df516`.
The runner now archives its sibling scripts/probe sources too. The first direct
probe attempt declared empty data/state blocks and the linker rejected them;
those declarations were removed. `arena-probe-v2` passed the earlier, narrower
ACK/framing probe; use `arena-codecs` for the expanded proof.

### Next session

1. Recheck status and preserve unrelated dirty work. No real game, release,
   commit, push or full pre-push suite has run.
2. Prioritize T1's actual native owning-thread/container adapter and lifecycle
   proofs before adding more pure libraries. `engine_get_current_thread_id`
   already has an engine-library binding (IAT 0x870118). `vostok::Thread` is only
   a non-Send hook-scope token, not a runtime thread-identity check. Existing
   `Lock<T>` has unrestricted Sync and a test thread ID of 1; do not reuse it as
   a resource owner. `GameCell` is Copy-only. Establish construction, reentry,
   invalidation and destruction, with tests using distinct real/test identities.
3. The arena linker already walks path dependencies recursively (`build_crate`);
   no hard-coded dependency list needs extending. When integrating real native
   modules, run their focused native checks and regenerate the arena lock.
4. T3 remains open for control messages and static-info/snapshot envelopes. T2
   P2P migration, T4 transport and T5–T8 ownership transfers remain unimplemented.

## 2026-11-03 — T3 ACK and datagram framing extracted

The previous session made progress: the baseline was reconstructed and the pure
owner and sequence/table core were introduced. This session moved the production
server ACK codec and datagram parser into allocator-free `net-protocol`. T3 remains
in progress; no native connection or client hook has changed ownership yet.

### Implementation

- `crates/net-protocol/src/ack.rs`: unchanged decoder semantics, bounded encoder
  with a validated `TailLen` and inline tail bytes. The sender cap remains 17;
  the reader accepts 18 and preserves the legacy reported count of 127.
- `crates/net-protocol/src/wire.rs`: both tables/directions, fixed/variable
  framing, multipart, low-level messages and patched E0 carriers. A caller owns
  `MessageBuffer`; only successful whole-datagram parsing exposes ACKs/messages.
  Descriptors hold offsets rather than receive-buffer references. Rust borrows
  prevent scratch reuse while a parsed view remains live. `Delivery` and
  `Fragment` enums replace combinations of class/optional sequence/part metadata.
  A following fragment's index is nonzero; only the first carries a count.
- `udp-transport::{ack,wire}` preserve their public allocating APIs, including
  error variants and payload offsets. Existing server call sites now use the
  shared production parser. The independent client model is unchanged.
- `table::player_inputs_len` uses checked size arithmetic: impossible caller
  mask/head sizes return None instead of overflowing. Supported packets retain
  their existing acceptance and bytes. No gameplay/replay computation changed.
- Added a bounded u16 length-prefix encoder for the client. The server's public
  `push_prefix(usize)` retains its historical casting behavior, including outside
  representable wire lengths; do not accidentally change that during extraction.

Preserved deliberately: FE is decoded but must never be dispatched through the
native jump table; zero first-fragment counts remain a reassembly concern;
variable-message minima are checked in the original order. MAX_DATAGRAM remains
a transport receive/send bound, not a new codec rejection. The codec still
supports larger buffers used by logs and extensions.

Measured `size_of` using the built rlibs and pinned Nix toolchain: MessageBuffer
is 4,032 bytes on i686 / 6,048 on x86-64; EncodedAcks is 24 / 32 bytes. The client
adapter must provide the storage deliberately. Neither crate is linked into the
freestanding arena yet; test binaries linking libc do not establish that proof.

### Verification and archived evidence

Host and i686 both passed 9 net-protocol unit tests, 84 udp-transport unit tests,
4 differential integration tests and 2 doctests. The core tests cover storage
reuse after failed parsing, full capacity, typed fragments, extreme size inputs
and tail bounds. The new compile-fail doctest prevents concurrent scratch reuse.
Host clippy for both crates/all targets passed with `-D warnings`.

The temporary test-only fixtures at `udp-transport/tests/protocol_baseline/`
preserve the pre-extraction ACK/parser implementation from
`8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1`. Compared with that revision: identical
after restoring the test import paths and ignoring formatting. The gate checks
9,216 ACK encodings, 19,712 ACK decodings, all 65,536 u16 prefixes and **249,252**
datagrams, comparing full compatibility values and exact rejection errors.
It covers every ID/fragment shape in both directions/tables, deterministic random
packets and mutations/truncations of valid shapes, including patched carriers.
Retire only these frozen implementation copies at T7; keep the independent model.

Commands from the repository root (inside Nix, working directory `srp-026g` for
Cargo):

```sh
nix develop ./srp-026g --command bash -c 'cd srp-026g && cargo test --locked -p net-protocol -p udp-transport'
nix develop ./srp-026g --command bash -c 'cd srp-026g && cargo test --locked -p net-protocol -p udp-transport --target i686-unknown-linux-gnu'
nix develop ./srp-026g --command bash -c 'cd srp-026g && cargo clippy --locked -p net-protocol -p udp-transport --all-targets -- -D warnings'
nix develop ./srp-026g --command python srp-026g/scripts/rust-client-transition/check.py transport --out private/rust-client-transition/20261103/transport-framing
nix develop ./srp-026g --command python srp-026g/scripts/rust-client-transition/check.py server --out private/rust-client-transition/20261103/server-framing
```

Both archived lanes passed. Transport now includes net-protocol tests as well as
the server facade. `transport-framing/` has 231 selected inputs; source archive
SHA256 `01d29f0cfea48583c729e20952b15e39ebee43a29e01a38dfdb43bae513fa74d`.
`server-framing/` has 584 inputs; source archive SHA256
`187055ad086fe433b3f066504d7a7d34fcd2944eb84d18348046192189f97435`.
The server lane passed the 4 existing credential/TLS/rendezvous tests; it is not
the entire server suite. Each lane records exact commands, logs and source hashes.
No full pre-push suite, client arena checks, game play, commit, push or release
occurred in this session. Revision and simulation-change files were not edited.

### Next session

1. Read current status and this entry. The transition remains active: T1 native
   integration, T2 P2P migration and T4–T8 are still open.
2. Continue T3 at `survarium/src/v026g/match_msgs.rs`: wire time and input codecs,
   then production server-to-client message decoding. Its `client_model` remains
   an independent test oracle, not a production implementation to import.
3. Preserve precise/off-grid time and rotation bytes. Investigate before unifying
   duplicate helpers: match_msgs::mask_bytes(0) returns 1, table::mask_bytes(0)
   returns 0. WireTime currently allows public invalid milliseconds and its
   resolve adds without checking u32 overflow near the end of time; define typed
   boundary behavior explicitly rather than silently changing valid traffic.
4. T1 still needs native owning-thread checks, deferred events and hook-lifetime
   proofs. Integrate the pure owner without the copy-only GameCell or unconstrained
   Sync lock. Prove freestanding linkage and runtime storage before client cutover.

## 2026-11-03 — T0 reconstruction verified, T1 and T3 started

The previous session made progress (durable plan, harness and client baseline).
This session captured the server baseline, established local game identities,
reconstructed the baseline EXE from the archive, added the first Rust runtime
ownership primitive and moved shared protocol logic into its own crate.

### Baseline evidence

`private/rust-client-transition/20261103/server/` contains 571 selected source
inputs, including untracked prediction code, logs and source.tar.gz. Archive
SHA256 `fbac4cfec07fbf1227e8b4982e7203e699ffb5a8fd56385dae0501d2cb796a6b`.
Its focused tests passed: session credentials (1), TLS negotiation (1), match
rendezvous (2). The runner refuses a test filter with zero matches.

Built `native-baseline.exe` from the current client source with the exact stock
EXE and `--server=127.0.0.1:1234`. Then extracted Git revision
`8a72cd9da52b1e4c03cc608a0ef3ce380085e8c1` into
`/tmp/rust-client-rebuild-20261103-v1`, overlaid server/source.tar.gz, verified all
571 input hashes and rebuilt independently. The two EXEs are byte-identical:
`8285ab3d0314a8a32b4d4303e72f328374cdb542062bd8df2ec39005a993afb4`.
`reconstruction.json` records the result. These EXEs were not installed or played.
They retain the source's revision 36; no release revision was reserved or changed.

`game-identities/inputs.json` identifies 30 actual mounted inputs (stock resources,
numbered patches and the selected test40b executable) from the local launcher game
directory. The selected existing EXE SHA256 is
`086cd35f33e15dbcdd9ce22a2cdb151f02e9d1a5df391bc5a2d8c736e56c6b5e`.
Its source provenance is unknown; use the newly built baseline for code comparisons.
The local launcher has several older per-account executable overrides: do not
assume its configured clients form a matched baseline.

Added `capture_game.py` to hash exactly the mounted numbered patch set and detect
changes during capture. Reflink capture was attempted but the filesystem refused
it; `game-inputs/inputs.json` records that failure. Identification succeeded
without duplicating the roughly 13 GiB installation. Resource paths/hashes are
recorded, not backed up or validated as release-manifest content. The existing
installation and stock EXE must remain available to repeat whole-game tests.

### Runtime ownership implementation

Added allocation-free, `no_std`, unsafe-forbidden `crates/client-runtime`.
`owner::Owner<T>` owns non-copy resources; handles bind to both owner and epoch.
All slot mutations pass through one total transition function. A callback leases
the resource without retaining a RefCell borrow across effects. Invalidation
revokes immediately and releases resources after an active callback returns.
Stale effect/callback results are discarded. Recursive mutation is rejected.
Delayed invalidation of an old handle cannot destroy a replacement. Epochs never
wrap; exhaustion refuses a new attachment. Unwinding retires the leased resource.

Seven lifecycle tests pass on host and i686: ownership/cleanup, reentrant reset,
recursive mutation, replacement/stale callbacks, exhaustion, panic cleanup and
reentrant destruction. Two compile-fail doctests pass on i686: the owner is not
Sync, and a callback cannot return its mutable resource borrow. Focused clippy
with `-D warnings` passes on both host and i686.

This is not yet installed in the client. The native adapter must establish the
owning thread, handle deferred ordinary events, and prove each engine effect.
Resource destructors may close owned resources, but must not dereference a world
already destroyed by invalidation. The owner does not make native calls safe.

### Shared protocol implementation

Added allocation-free, `no_std`, unsafe-forbidden `crates/net-protocol`.
Moved sequence windows/arithmetic and message tables from udp-transport, leaving
public compatibility re-exports there. Table Duration uses core instead of std;
tests import vec only under cfg(test). A source comparison against HEAD confirms
the moved logic/tests are otherwise identical. No packet or gameplay change.

All 89 original unit tests pass (5 in net-protocol, 84 in udp-transport), plus the
transport doctest. Net-protocol's five tests also pass on i686. Focused clippy
passes with `-D warnings`. The server baseline was rerun after extraction:
`server-shared-protocol/result.json` is passed. The client arena does not yet link
these crates; freestanding arena linkage still needs checking when they are used.

### Next session

1. Read current Git status and this entry. T0 source reconstruction is verified;
   it is not real-game acceptance. No full pre-push suite or release has run.
2. Continue T1 with the game-thread/native adapter and explicit bounded storage;
   do not use the existing copy-only GameCell or unconstrained Sync lock to host
   the new owner. Capture reentrant reset/destruction ordering at actual hooks.
3. T3 can continue independently: move ACK encode/decode into net-protocol using
   bounded output storage; preserve udp-transport's public allocating API through
   an adapter and keep its independent client model. Framing/input codecs follow.
4. T2's peer machine port can be developed against the saved C fixtures, but no
   client cutover until the owner/thread/native contracts pass. T4–T8 remain open.

Source archives now include the new runtime/protocol crates. Never infer goal
completion from these initial libraries; no native networking owner has yet been
replaced. Keep the full transition goal active.

## 2026-11-03 — T0 baseline work started

The owner approved the transition and implementation. Match runtime first,
compatibility first, P2P migrated early but opt-in. The older source reference is
`../vostok` (0.100b), confirmed by the owner. No deployment authorized.

### Baseline and findings

- Main checkout HEAD at investigation: `8a72cd9da` (not a complete baseline:
  many tracked edits and untracked P2P files are present).
- Reference source HEAD: `../vostok` `2abd75e36`;
  version catalog HEAD: `../vostok-versions` `c706bdb`.
- Stock 0.26g SHA256:
  `ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`.
  Available at `../srp/0.26g-original/Survarium/game/binaries/x86/survarium.exe`.
- 0.21d identities and local paths are in the version catalog and re-kit identity.
- ABI inputs for `atomic_tick` (0x2d1e20), history serialize/deserialize/hash
  (0x324be0/0x324d80/0x325150) are still inferred. Do not expose them as safe
  world operations without executable contract checks.
- Existing `GameCell<T: Copy>` is unsuitable for owning sockets/native allocations.
  A non-Send thread token alone does not establish callback thread identity or
  prevent reentrant mutable access. T1 must establish both at runtime boundaries.
- P2P uses native history/pools. Reset/destruction hooks precede release; same
  timestamps do not imply the same lifetime. The ordinary input path still has
  the quick-slot bit-26 defect described in peer_prediction.md.
- Snapshot representation is much larger than serialized snapshot bytes. Keep
  native state opaque initially; do not size history storage from the 32 KiB
  compressed-snapshot output bound.

### Ownership inventory

| Boundary | Current owner | Transfer |
|---|---|---|
| Login credential callback | native TLS + P2P synchronized mailbox | T2 mailbox, T8 login |
| Direct UDP socket, endpoint/epoch, crypto handles | peer_prediction_runtime/crypto C | T2 |
| Direct input validation/quarantine/hints | peer_prediction C | T2 |
| Temporary native nodes, projection/restore | peer_prediction_native C | adapter T2, retire T6 |
| Ordinary socket/ACK/retry/fragment queues | native udp_match_connection | T4 |
| Match callbacks, generations, ready/resync/send timers | native network_client | T5 |
| Local/received/profile inputs and membership history | native game_world_core | T6 |
| History allocation, world restore/tick/hash | native core/history objects | T1 proof; T6 scheduling only |
| Lobby data and Flash pushes | native lobby handlers | T8 |

P2P also wraps ordinary input calls and rendering/confirmed moves. Audit these
alongside the late-join ready/disconnect/destructor hooks, snapshot upload, replay,
hash cadence and existing Rust presentation hooks before installing replacements.
The authoritative current list is `PEER_PREDICTION_HOOKS` plus generated hook
manifests, not a copied list of addresses in this log.

### Checks

During planning, from the repository root:

```sh
nix develop ./srp-026g --command bash -c 'cd srp-026g && cargo test --locked -p udp-transport'
```

Result: 89 unit tests and one doctest passed. Sandbox execution initially could
not reach the Nix daemon; the authorized escalation succeeded. This does not
verify the current client arena, P2P or a live game.

### Handoff

T0 remains in progress: the standalone client baseline is now captured, but the
server P2P tests and whole-game/resource baseline still need capture. No Rust owner
has replaced native code yet. No full pre-push checks or release have occurred.

Implemented `scripts/rust-client-transition/check.py` and its README. Lanes:
host, native, windows and transport. Each new output directory stores command
arguments, logs, tool paths, relevant environment, exact selected input hashes
and `source.tar.gz`, including untracked client sources. Source drift invalidates
the result. A caller-supplied stock EXE must match the re-kit hash. Windows tests
use an isolated Wine prefix, not a player's prefix. The Nix shell now supplies
Python Unicorn 2.1.4 explicitly. Existing generated client code was not rewritten.

Persistent artifacts are under ignored `private/rust-client-transition/20261103/`:

| Directory | Result | Evidence |
|---|---|---|
| `host` | passed | 65,536 adversarial cases, ASan/UBSan; leak detection disabled under ptrace |
| `windows-v2` | passed | i686 CNG/OpenSSL interoperability and real UDP lifecycle fixtures under Wine 11.8 |
| `native` | invalidated | native assertions passed, but runner source changed during execution |
| `native-stable` | passed | actual native input pools, corrections, lifetime and ABI contracts; stable source inputs |

The host and Windows archives were read back: all 218 source hashes matched
their manifests. Archive SHA256s:

- host: `0c8fe238f71526e78fc72011aa4a4c36ef89e0e1d8980cbee3b407bffb26a443`
- windows-v2: `80a37c6832521fa8406c5f8728a0b5a4837ab168094a032190411c58b697806e`

Exact commands are in each result.json. For the Windows lane on this workstation,
the installed cross compiler needed an explicit `--windows-libdir` (LIBRARY_PATH
alone did not work): compiler
`/nix/store/0n49ig66cbwnq4n4298dj02j86c3d2s8-i686-w64-mingw32-gcc-wrapper-15.2.0/bin/i686-w64-mingw32-gcc`,
library directory
`/nix/store/4j1sgd6l2h8yhkzx7943ylplyc7y2dny-mcfgthread-i686-w64-mingw32-2.3.2/lib`.
Keep these store paths available or provision equivalent tools before rerunning.
Wine fixture success is not validation on Windows or in a full game.

Failures resolved during harness work: incorrect repository parent calculation;
missing Unicorn; LeakSanitizer's ptrace incompatibility; cross-linker thread-runtime
search path. The sanitizer workaround is explicit in result.json and the README.

Next: finish T0 by capturing the server-side prediction/session/login sources and
running their focused tests, and identify resources/replay inputs for mixed-client
acceptance. Do not treat these selected client archives as a complete backup of
the dirty repository. Then implement T1 lifetime ownership with tests for
reentrant reset/destruction before native effects. Keep this goal active.
