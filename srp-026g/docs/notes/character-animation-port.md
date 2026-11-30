# 0.69d character movement in 0.26g

## Plan and acceptance

1. Trace player input through stance, direction, animation root motion and the collision capsule in both games.
2. Port the paired first-person and world movement clips and their authored playback speeds from the retail player resource.
3. Implement touchdown selection and post-jump transitions. Exercise the native selector, save/load and speed lookup with the linked executable.
4. Play the movement scenarios in two 0.26g clients and compare the recorded controller positions, postures and landing choices.

## Original jump reach and complete landings (pack version 6)

The capsule follows the animation's `object_movement` bone. Version 5
imported the donor's displacement and shorter clock along with its poses.
A short jump could also finish its landing on the donor's first-frame
`jump` event. Walking speed alone could not correct either change.

Version 6 takes the nine motion channels and the takeoff event from the
original short and sprint takeoffs for the selected direction and support
foot. Short landings also use the original motion channels. The donor's
body poses play over the original 24-frame takeoff and 12-frame recovery
at 30 fps. The directed sprint landings retain their donor ground motion.
Different original takeoffs that share a donor pose get separate resources.
The three selectors still cover 392 donor clips through 1,236 assignments,
now backed by 410 cooked clips.

For the version 6 bank, the short landing subscribes to the same built-in
clip-end notification as the native short takeoff. Activation and restore
register the listener. It accepts an enabled notification from the selected
clip and unregisters on completion or interruption. Earlier banks still
use their authored event and domain. The linked test exercises both paths.

Two clients played Military Warehouses with original jump data (match
`1e59208b`, 1,063 accepted worlds) and with pack 6 (match `59e31ea9`,
1,363 accepted worlds). The local diagnostic server requested samples every
50 ms. The two original standing jumps reached 0.991 m. All four corrected
standing jumps took 800 ms to enter recovery, reached 0.988–0.991 m, and
returned to idle after 400 ms of recovery. The moving short landings
returned to run after 350–450 ms in the sampled worlds. Both players also
performed straight and diagonal sprint jumps. Distances on a particular
ledge depend on its approach and collision geometry.

The native playback check passed for 258,300 channels, 806,960 joint poses
and 141,120 joint blends. It compares all selected takeoff roots directly
with the original data and compares the body with retail at equal phase.
The maximum joint-position error was 0.00180 mm. The private fixture
`playback-v6.tar.gz` includes the retail, original and mounted inputs
(SHA-256 `299bd7e61e75c2609d628d014478f05922c0342f631b167d7439e2d85d84a9d7`).
The local play executable SHA-256 was
`5838242ec4e8e6c44680c70212c4711ee6f8110465a029cb4ec253a4395fc5e1`.
Pack 6 is unreleased.

## Movement on the map

Retail executable SHA-256 is `1e1ae04dc981fc4f5734c56559fb0f2e0e74c787bcc53ebbfdc233f440d65448`.
Its `gameplay/players/default.player` SHA-256 is `a135e799ad63b77e47c762cca3e446a329a9f3f2b2f442ae7945f1e6da644903`.
Retail 0x2003341b0 loads five nine-cell grids and divides desired and minimum
by the authored speed. The direction lookup at 0x200333f50 feeds 0x20030bc10.
The 0.26g controller uses its native 13 speed groups at 0x2f0980. Pack
versions 4 and 5 write only the authored clip speeds in `movement_speed.default`.
The native cook divides the mounted 0.26g desired and minimum values by these
speeds to set animation playback. The later character.tsv edit owns the gameplay
targets and leaves those 13 clip calibration fields to the pack. The donor's forward and diagonal nominal
speeds agree in every group, including sprint (4.09). Equipment, aimed
movement and stamina then use the normal 0.26g path.

| 0.26g target before equipment (m/s) | Forward and forward diagonals | Sideways | Back and back diagonals |
|---|---:|---:|---:|
| Walk | 3.71 | 2.65 | 3.18 |
| Aimed walk | 3.18 | 2.12 | 2.65 |
| Crouch | 2.65 | 2.12 | 2.12 |
| Aimed crouch | 2.12 | 1.59 | 1.59 |
| Sprint | 5.30 | — | — |

Both builds specify capsule width 0.76, standing height 1.8 and crouched
height 1.1. Their stance helpers preserve the feet position when resizing
(0.26g 0x7f1a0, retail 0x2005f6fb0). Skhid's existing controller step
continues to process the input event substeps used by the 0.26g match clock.

0.26g allows a 50° slope while moving and 40° at rest. The linked check
runs both original initializers and checks the jump contact boundary.

## First-person and world movement

Pack version 5 composes the rifle, pistol and carried-item selectors over the
mounted resources. It assigns 1,236 selector entries to 392 distinct retail clips.
The converter checks all 70 ordered bone names, expands event descriptors
from 12 to 16 bytes, relocates their tracks and checks paired durations.
Moving base, directional look, crouch, aimed movement, sprint and jump use
the paired HUD and world clips. The moving-fire base carries its gait cycle.

## Sprint landing

Retail get_jump_animation_index (0x200406390) samples movement again for a
sprint landing, without its takeoff-speed threshold. It retains the takeoff
direction, picks stop/run/sprint from current input, and uses the following
index for the look. The three six-entry blocks are forward, left, right.
Initialize (0x20041ad80) saves the choice, and 0x20041a330 builds the main
expression with that saved index.

The movement pack uses the existing 60 registered jump pairs. The two takeoffs
in each eight-entry sprint block keep their original positions. All landing
and takeoff looks in that direction must name the same donor clip in the
respective view. The converter checks that before assigning the stop, run
and sprint bases to offsets 2, 6 and 7 and the shared landing look to offset 1.
Both support feet share the original generic landing pose. Offset 3 holds it
in each direction, with a distinct resource-name prefix for compatibility
with older banks. All 78 retail jump entries are represented in the 60 pairs.
0.26g loads both views, registers the pairs, and owns their normal lifetimes.

The linked client samples movement when the native landing activates at
0x34417a. It uses the player’s sprint permission under the same input
conditions as takeoff. The landing’s byte at +24h (initialized to ff by
0x336c9e) is unused by its native interval callback. It carries the choice
through the existing writer 0x344210 and reader 0x344250. The typed world
reader decodes that byte specifically for sprint landings. Ordinary native
selectors keep ff. Both pose and look retrieval and the restored callback
pair use the saved choice. The linked Unicorn check exercises the four hook
sites, both feet, all three directions, sprint permission and the native
selector fallback.

The earlier landing-only test build's local resource patch has SHA-256
`4d416accfca2eb98bfce92122efecf752113cdc04f7dafb930064d5d811290d6`.
The regular server recorded 113 valid uploads in match `2fb48d3e`.
To sample the seven-frame landings, a diagnostic server requested uploads
every 150 ms in match `3b36e4da`. Both clients used the same branch executable,
game data and resources as the regular match. The local server change is
confined to the recording setup.

| Upload time (ms) | Reporting player | Character | Sprint takeoff | Saved landing |
|---:|---:|---:|---|---|
| 36550 | 0 | 0 | forward | sprint |
| 40350 | 0 | 0 | forward | run |
| 44300 | 0 | 0 | forward | stop |
| 100150 | 0 | 1 | forward | stop |
| 105050 | 0 | 1 | forward-left | stop |
| 109500 | 0 | 1 | forward-right | stop |
| 128700 | 0 | 1 | forward | sprint |

The recordings keep the interval callback flags as well as the choice. On
the first sprint landing the finished flag was clear at 36550 ms and set by
36850 ms. The branch server's world reader checked all 1,286 uploads from the
finished diagnostic match and all 1,644 uploads across the four test recordings.

## Moving out of a sprint landing

The 0.26g selector constructor at 0x2fab70 registers seven native postures.
The extension appends run-after-jump and sprint-after-jump as ordinals 7 and 8.
The states own separate transition lists with native predicates. The saved
landing, current input and forward takeoff determine the destination. The
retail predicates are 0x20041af90 and 0x20041afb0. Both bases start at interval
zero. Post-sprint uses instant time and weight interpolators. The shared world
reader accepts both postures and reads their ordinary native payload.

The linked constructor check verifies the nine ordinals, disjoint transition
lists, all three takeoff directions and primary blend parameters. Match `41918844` captured the three touchdown choices. A later instrumented
match found that the game also binds a player preview posture (RTTI vtable
0xa0b4fc) after construction. Identifying the ported states by their list
positions makes both transitions work with that extra posture present.

In match `075699f2` both clients logged playback of both states. The observer
uploaded sprint-after-jump at 24,150 ms and run-after-jump at 28,050 ms.
Across the recording, 19 player states contained sprint-after-jump and 12
contained run-after-jump, reported from both local and observer simulations.
The shared world reader accepted all 1,496 uploads from that match.

## Playback verification and two-client match (pack version 5)

The pack includes the 12 generic first-person and world landing assets missing
from version 4. Retail selects a directed landing for every legal input at
touchdown. The generic fallback still resolves for both feet, including after
restore. An ordinary short jump followed by a sprint request enters run before
sprint, matching the retail state graph. Safe Rust in `character_landing.rs`
chooses the landing and jump exit. The native engine samples curves and mixes
poses. Movement keeps the mounted 0.26g targets and slope handling.

`tools/check character-playback` runs the real retail and patched executable
routines on a readback from the local client's mounted resources. The same
comparison ran directly on the local play executable. It checks all three
mounted selector families, in first person and world view. It rebuilds each
clip with the current converter and compares its bytes with the readback.
The two views of every selected pair have matching durations.

| Comparison | Coverage and result |
|---|---|
| Clip data | 1,236 entries, 392 clips, 70 ordered bones, 258 event descriptors. The relocated track and event payloads match. |
| Native curves | 246,960 channels, 59,151 distinct tracks, 637,630 cubic spans. Maximum absolute difference bound across a span was 0.000002677 in that channel's units. |
| Reconstructed poses at equal phase | 10,576 authored frames, 740,320 joint poses. Maximum joint-position difference was 0.00180 mm, foot/toe difference 0.00102 mm, and per-frame foot/toe displacement difference 0.00062 mm. |
| Actual rotation mixers | 606 movement clip pairs at three weights across all 70 joints. Across 127,260 joint blends the largest quaternion component difference was 0.000000537, allowing equivalent quaternion signs. |
| Sprint touchdown | 4,608 native lookups, each checked in both views and all three families. The comparison covered direction bits, allowed and denied sprint, three takeoff directions, both feet, main pose, look and restore. All 18 directed retail entries were reached. A separate forced default exercised the generic fallback. |

The private fixture at `private/controller-animation-069d/playback-v5.tar.gz`
contains the retail executable, donor selectors, clips and skeleton, and the
corresponding files extracted through the local game's actual mount order.
Its SHA-256 is `edaa841f892aa723ffea090bbea539269e5abbc2a3c2c5b562f5e1258e5997c2`.
For a different pack version, extract the donor and mounted trees including
both rigs, and supply them with the two executables and porter to
`srp-026g/scripts/character-animation-069/verify_playback.py`.

Two clients ran pack 5 on Military Warehouses in match `067d9104`. After
both joined, each repeated walks in all eight directions while standing,
aiming, crouching and crouch-aiming, three sprint directions and four jump
and touchdown input sequences. The server's world reader accepted all 77
uploads. Both observer streams captured the other character jumping, and
reported walking, crouched movement and sprinting during the trials. The
local executable SHA-256 was
`d5f85b4ae1e2ba5119de8a786463a5673908c8320a843eda7cda44d46a19cc6b`
and the overlay SHA-256 was
`1c8a18ebe53bf5a93bd23a207a0b529f5f155c075977424170162658cb5f0940`.
All 26 desired and minimum speeds in the mounted player config matched the
original Skhid values. The numerical comparisons measure clip fidelity at
equal phase. Actual time on screen also depends on controller speed and
blend scheduling. The recording samples worlds at regular server intervals.

## Local test with 0.26g speed targets (pack version 4)

The 764-file patch composed over the 57 mounted production patches has SHA-256
`6a1e8f96eb0f8724b4dc54f5c67e16f70cf5c9db2cb8d4b163e0d2c6ad55b84d`.
The mounted and revised player configs have the same 144 leaf keys. Nine
values differ, all authored clip speeds. The 13 desired and 13 minimum
speeds match exactly. Applying the release's subsequent character table to
the composed resource produced zero edits. The converter, linked movement
bonuses and linked landing checks passed.

Two clients running executable SHA-256
`4a25f393853785a5db66be53140db6f441ef094935cab12a6b17f80b5c78a708`
played Military Warehouses in match `4dff10a2`. The input trials included
walking, crouching, aiming, straight and diagonal sprints and sprint jumps.
All 14 uploaded worlds passed the matching reader. This recording uses the
regular upload interval, which is too sparse for a per-gait speed comparison.

## Earlier local controller build (pack version 3)

The local patch was composed over the stock database and 57 published patches.
It contains 764 changed files, including the player profile and three selectors.
The patch SHA-256 is `3271eb630e9c256446dc7b232b272fe71dc1c400511ab3fa2d7df4ee1fe682c8`.

Two clients played the movement build on Military Warehouses in match
`7776f114`. Each player walked forward, back, sideways and diagonally,
crouch-walked, moved while aiming, sprinted forward and diagonally, and
jumped from a sprint. The table uses horizontal displacement divided by
game time over 0.90–1.00 s in each key hold. The recording contains worlds
from both clients. Terrain, the kit and the animation cycle affect these
measurements.

| Movement | Player 0 (m/s) | Player 1 (m/s) |
|---|---:|---:|
| Forward | 3.62 | 3.62 |
| Forward diagonal | 3.21 | 3.30 |
| Back | 2.03 | 2.04 |
| Crouched forward | 2.91 | 2.92 |
| Crouched back | 1.26 | 1.27 |
| Aimed back | 2.15 | 2.15 |
| Forward sprint | 5.16 | 5.01 |
| Diagonal sprint | 4.62 | 4.62 |

For example, player 0's controller moved 4.90 m over 950 ms of forward
sprint and 4.39 m over 950 ms of diagonal sprint. The observer reported
2.77 m over 950 ms of that player's forward crouch. The source recording
is `private/world-corpus/local/character-animation-test/rec026g_20261130-034848_7776f114.srprec`.

The uninstrumented build also ran with the regular server. Match `351e03c8`
contributed 9 checked uploads. After integrating main's shared Spring and
aimed-movement changes, both clients repeated the movement trials in match
`421705ba`. All 20 of its uploads passed the matching reader. Across the eleven
recordings in the isolated test setup, 9,652 of 9,652 uploads passed.
The linked native serialization check also restores states 7 and 8 from the
ordinals produced by the native writer. The repository's separate world
save/load round-trip check passed on the combined tree.

## Earlier validation on the combined tree (pack version 3)

94 of the 102 selected repository checks passed. The 0.26 game reader and
the host reader agreed on all 15,095 sampled worlds and their mutated copies.
The complete corpus had 36,686 checked uploads, with 4,100 historical
refusals and another 20 unchecked. All 2,141 refusal descriptions and their
counts matched the pre-branch baseline. All eleven controller test recordings
passed in full.

The other seven failing checks also failed on unmodified main at
`12385050f`: `ffa-native`, `hold-keys`, `key-prompts`, `patches-crate`,
`quick-slot-activity`, `vostok-anomalies` and `weapon-grips`. The client Rust
test run itself passed all 704 enabled tests. Its Clippy stage flagged the
existing modulo expression in `hold_keys.rs:96`.
