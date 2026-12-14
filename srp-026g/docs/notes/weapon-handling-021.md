# 0.21d's first-person weapon handling (pack weapon-handling-021)

Weapon View offers **0.21 animations**. It starts off. The content source is
`$SKHID_PACKS_DIR/weapon-handling-021-4` from `scripts/weapon-handling/make_pack.py 021`.
`weapon-handling-1.json` checks the 152 distinct alternate clips against the final body clips.

## What 0.21d has (measured on its resources.db)

- The same two family sets as 0.26g (`rifles.user_animations`, `pistols_new.user_animations`; every
  live gun uses one), the same 70 bones in the same order, the same clip format.
- **A first-person clip for every `_hud` entry**: `ak/player/{stand,crouch}/1st_view/...`, the
  pistols' sprints and jumps `tt33/player/stand/1st_view/...` (the pistols' other entries are the
  rifles' clips with the pistol's hands clip added). In them the head does not bob and the body above
  the hips stands still while the legs run; the gun moves before it.
- **Three clips a direction** (move, fire, look: index 3d + r) against 0.26g's six (move, fire,
  look, camera look, reload look, grenade look: 6d + r). Lengths are 0.26g's but for the sprints
  (22 frames against 18): runs 24, crouched runs 30, jumps 24, landings 12.
- **Its rig differs in one parent**: `Weapon` hangs from `RightClavicle` (0.26g: `Root`). Donor poses
  are computed on 0.21d's own skeleton. Its rifle stance holds the gun with the hands on `Weapon`
  where 0.26g's do (to 0.1 mm), and its pistol stance (the rifles' with
  `tt33/player/stand/1st_view/on_site/hands_only/idle` added the way 0.26g adds one) puts both hands on
  0.21d's TT-33 contacts to 0.03 mm.
- **Its camera is the `Head` bone**, not `Item` (0.21d's `Item` stays at the root). Read in 0.21d's
  exe (its pdb names it): `base_player::computed_head_transform` 0x1D57E4 takes bone "Head" and
  `vostok::animation::calculated_head_matrix` 0x24CC39 turns it by create_rotation((0, pi/2, 0)) and
  create_rotation((0, 0, pi/2)) and lifts it 10 cm along its own up axis. Measured: in the
  first-person stance that camera's axes are the model's to 1e-4 (level, looking down +z, as
  0.26g's `Item`), 158.5 cm up. So both builds face +z; the half turn between them is only between
  0.21d's `Item` (= `Root`, a half turn about Y) and 0.26g's `Item`. `handling.head_camera` is that
  camera; the retarget reads every donor place in its axes (`Rig.eye`).

## How 0.21d's clips map

| 0.26g slot | 0.26g's body clip (stays) | 0.21d first-person clip |
|---|---|---|
| `stand_hud[6d]`, d = 1..8 | `ak/.../stand/3rd_view/run/<dir>` | `stand/1st_view/run/<dir>` |
| `stand_hud[6d+1]` (firing) | `ak/.../run/<dir>_fire` | `stand/1st_view/run/hands_only/fire_<dir>` |
| `aimed_stand_hud[6d]`, `[6d+1]` | `ak/.../run/aimed_<dir>` (both) | `run/aimed_<dir>`, `run/hands_only/aimed_fire_<dir>` |
| `crouch_hud[6d]`, `[6d+1]` | `ak/.../crouch/3rd_view/<dir>` (both) | `crouch/1st_view/<dir>`, `crouch/1st_view/hands_only/fire_<dir>` |
| `aimed_crouch_hud[6d]`, `[6d+1]` | `crouch/3rd_view/aimed_<dir>` (both) | `crouch/1st_view/aimed_<dir>`, `.../hands_only/aimed_fire_<dir>` |
| `sprint_hud[0,2,4]` (rifles) | `ak/.../sprint/sprint[_right|_left]` | `stand/1st_view/sprint/sprint[_right|_left]` |
| `jump_hud[4d]`, `[4d+2]` (rifles) | `ak/.../jump/on_site[_<dir>]`, `..._landing` | `stand/1st_view/jump/on_site[_<dir>]`, `on_site_landing[_<dir>]` |

0.21d's fire clips are `hands_only` but whole poses: their body is the move clip's to 0 mm, their
hands within 1.6 cm of it. 0.26g's forward run's fire clip is its move clip (measured equal), as its aimed and crouched
groups name one clip for both. 149 shared clips (rifles 85, pistols 64) under
`animations/single/weapons/srp_handling_021/{rifles,pistols}/`, 149 set entries.

Each group is matched on its own still clip in both builds (`stand`: `on_site_idle`, `aimed_stand`:
`aimed_on_site_idle`, `crouch`: `crouch/.../on_site_idle`, `aimed_crouch`: its aimed one); the
pistols' groups with the hands clips each build adds there (0.26g one for all; 0.21d's TT-33 its
`aimed_idle` in the aimed groups, `wpn_tt_33`'s `idle.user_animations`). At rest the gun is where
0.26g holds it in every group (every gun's hands clip, the hip-fire line and the aim stay right).

The generator aligns the donor's loop with the 0.26g foot cycle. A jump or landing
plays once. Pack 2 samples the donor's final pose at the end of each of those 18 clips.
Pack 1 wrapped that sample to frame zero, introducing a turn of about 7 degrees.

## What the made clips do (make_pack's table, the largest of each kind)

| kind (rifles; pistols alike) | clips | arm reach | chest short | fit | 0.21d's gun from its stance |
|---|---|---|---|---|---|
| runs | 16 | 0.66 (pistols 0.91) | 17 mm | 2.5 deg | 34 mm, 12 deg |
| aimed runs | 16 | 0.62 (0.90) | 17 mm | 2.3 deg | 1 mm, 0.6 deg |
| crouched runs | 16 | 0.68 (0.91) | 0 | 0.1 deg | 33 mm, 12 deg |
| crouched aimed runs | 16 | 0.63 (0.91) | 0 | 0.1 deg | 1 mm, 0.8 deg |
| sprints (rifles) | 3 | 0.86 | 38 mm | 2.6 deg | 150 mm, 72 deg |
| on-site jumps, landings (rifles) | 18 | 0.61 | 0 | 0.22 deg | 25 mm, 7 deg |

0.21d's aimed runs hold the gun still in the view, and so do 0.26g's (the previews: under 0.3 mm
in 0.26g, under 1 mm made): the aimed clips change only the arms and chest out of sight, nothing
seen. The idles and their fire clips (direction 0) move the gun under 1 mm in 0.21d: not made.

What the previews measure on the AK-74N (`preview.py`'s `metrics.tsv`, the gun's muzzle end over
the clip, mm right, up, forward; the port follows 0.21d within a few mm on the rifles):

| clip | 0.26g now | 0.21d | port |
|---|---|---|---|
| run forward | 8, 18, 1 | 32, 33, 7 | 32, 33, 7 |
| run left | 15, 20, 1 | 5, 9, 4 | 4, 9, 5 |
| run backward | 16, 21, 2 | 32, 34, 6 | 32, 33, 7 |
| crouched forward | 11, 25, 2 | 25, 41, 5 | 25, 40, 4 |
| sprint | 173, 109, 59 | 279, 53, 215 | 253, 56, 244 |
| jump forward | 229, 168, 47 | 17, 148, 8 | 12, 148, 11 |

The pistols' runs follow 0.21d less closely (the TT-33's forward run: 0.21d 32, 35, 7; port 20, 25,
8): 0.21d's pistol grip is elsewhere on the gun than 0.26g's, so its turns about the grip move the
muzzle less.

### Comparison with the original 0.21d files

For pack 2, the comparison sampled all 149 packed splines every quarter frame, including
the last frame of each jump and landing. Each rig used its own camera and additive hands
clip. Loops were aligned by foot phase. For each of the 15,354 sample pairs, the comparison
measured the transform of the grip relative to its own stance in each build. The largest
differences were 3.50 mm and 0.251° (rounded up). All 18 jump and landing endpoints
matched to within 0.001 mm and 0.001°.

This measures motion relative to the resting pose. The two builds still frame that pose
differently. For example, during a forward run the AK-74N reference point above moved
31.7 mm across and 33.4 mm vertically in 0.21d, compared with 31.7 and 33.5 mm in the port.
The corresponding TT-33 values were 31.9 and 34.8 mm versus 20.1 and 24.9 mm. A sprint
cycle still takes 18 frames in the port and 22 in the original.

### PKP sprint in pack 3

The PKP already adds its own hands clip to the common rifle pose. In the shared sprint
that rotated the left wrist back toward the shoulder. The existing additive turns
`LeftHand` by 97° and `LeftForeArm_Roll` by 93°. Pack 3 solves the three sprints with
that clip present and subtracts it from the result so the game adds it only once. The
original 149 clips are byte-for-byte identical to pack 2.

`weapon-handling-pkp-1.json` copies the finished rifle set, redirects the PKP's
`user_animations` to the copy and replaces only `sprint_hud[0,2,4]` with the clips under
`srp_handling_021/pkp/`. All body entries, the rest of the HUD entries and the other
items' sets stay unchanged. The final check counts distinct clip pairs across the sets.

In the offline pose, sample every quarter frame of the packed curves with the game's
PKP hands added. Measure the left wrist relative to the model against the same wrist
in its resting pose. The largest displacement and rotation over each cycle were

| Sprint | Pack 2 | Pack 3 |
|---|---|---|
| Forward | 165.69 mm, 59.71° | 1.42 mm, 0.28° |
| Right | 158.38 mm, 55.21° | 1.39 mm, 0.27° |
| Left | 161.34 mm, 57.32° | 2.29 mm, 0.27° |

The PKP's stance-relative movement matched the 0.21d reference within 1.29 mm and
0.251° across the 216 samples. This is a comparison of the authored curves before
the game's live blend and hand adjustments. To inspect them, run `preview.py` with
`--guns pkp --clips sprint.0,sprint.2,sprint.4`.

### The spine in pack 4, and the gun-stock hit

The owner, 2026-12-13, with the option on: "hitting with buttstock is broken", "broken bones",
"elbow looks to the left" (his picture: the hit out of a sprint, the right forearm coming up the
middle of the screen).

- **0.21d has no gun-stock hit.** None of its 24 weapon configs has a `melee` state, no file of its
  resources is a kick, a punch or a melee clip or sound, and its exe does not read `melee_time`.
  The first held build with one is 0.23h (`ak/.../1st_view/on_site/hands_only/punch_add`, an added
  clip of 30 frames, its hit at frame 10). So with the option on the hit is 0.26g's own clips, mixed
  with the 0.21 movement clip under them.
- **How 0.26g plays it** (`weapon_core_melee_state::weapon_and_hands_expression` 0x310B10): on site
  and in a run `kick`, added over the movement clip (the lexeme's layer +54h is 1); in a sprint
  `kick_sprint`, a pose of its own on the bones of mask 3 (layer 0), mixed with the movement clip by
  weight, bone by bone (`computed_local_bone_transform` 0x3B2050). Its weight comes in over 0.1 s
  (`weapon_core::state_transition_time` 0x2E1050), the clip plays in `melee_time` (0.2 s), and the
  movement comes back over 0.3 s.
- **What was wrong.** Packs 1 to 3 solved the spine as they solve an arm: two bones bent in a
  plane, each rolled with that plane. A spine is nearly straight, so the plane turns freely about
  it, and reaching for 0.21d's chest from 0.26g's leaning hips stretches it out: no plane at all.
  The roll came out of rounding. In the sprints `Spin` stood half a turn about its own length from
  the body clip's and `Chest` half a turn back (178 and 161 degrees from the stance; in the runs 57
  and 57). Alone such a clip draws right. Mixed with a 0.26g clip each bone goes its own way round:
  in the hit out of a sprint the mix took a hand up to 1.0 m from the gun and the drawn right elbow
  45 cm from 0.26g's, to the left.
- **Pack 4** turns the spine's bones by the shortest arc onto the solved places
  (`handling.swing`): their roll is the donor's, as the chain starts. `Spin` and `Chest` are 48
  and 40 degrees from 0.26g's sprint at most (0.21d's chest stands upright where 0.26g's leans),
  31 and 12 in the runs. The 152 clips are made again; the arms and the gun in the view are pack
  3's (the chest's place and turn are solved as before, and the arms hang from it).
- **Checked** with `melee.py` (the hit over 0.26g's clips and over each pack's, the arms bent onto
  the gun as the game's hand IK bends them; `private/renders/handling-021-buttstock/`):

  | the hit | 0.26g | pack 3 | pack 4 |
  |---|---|---|---|
  | out of a sprint: the mix leaves the gun by | 93 to 107 mm | 870 to 1000 mm | 110 to 214 mm |
  | out of a sprint: the right elbow from 0.26g's | | 432 to 452 mm | 179 to 207 mm |
  | in a run: the mix leaves the gun by | 74 to 80 mm | 73 to 75 mm | 76 to 80 mm |
  | in a run: the right elbow from 0.26g's | | 68 to 94 mm | 47 to 77 mm |

  Pack 4's rest out of a sprint is the two sprint poses themselves, which the mix passes through
  as it comes in and goes out (0.21d carries the gun across the chest, 0.26g at the hip). Standing
  still the three are one picture: the idles are not converted.
- `preview.py` drew the AK-74N and the PKP back to front: their item clips stand on `Weapon` as
  they are, the other guns' half a turn about Y. It now hangs each gun where its contact bones
  meet its stance's hands (`Scene.hung`; the owner's picture shows the AK's stock ahead in the hit).

## Not done, and why

- **The looks** (role 2 and 0.26g's three more): additive clips scrubbed by the pitch
  (`mouse-pitch.md`); 0.21d's run looks are its still look plus the root motion (equal deltas). 0.26g's
  stay: they are the camera's pitch layer.
- **The sprint jumps** (`jump_hud[36..59]`, 0.21d's `jump/sprint/forward_*`: the jumps and their
  `landing_and_run`, 24 and 12 frames in both builds): 0.26g's sprint-jump bodies lean so far that
  the spine falls 12 to 26 cm short of 0.21d's chest. With pack 4's spine the six clips from the
  right leg fit (0.1 to 0.4 degrees, an arm's reach 0.77 at most); the six from the left leg do not
  yet (5 to 16 degrees between two samples). Their states compare clips at 0x343470 and 0x3441E0,
  so a converted pair there also needs the body clip's event, as the ordinary jumps' (#3865).
- **The pistols' sprints and jumps**: their own clips (`tt33/...`) hold the pistol without the hands
  clip in both builds (0.26g's sprint has the right hand 2 cm from the TT-33's contact with it left
  out, 10 to 31 cm off with it added; the engine does not add it there), and 0.21d's hold it 13 cm from
  where its hands clip puts the hands.
- **0.21d's place of the gun**: in the camera's view 0.21d holds a rifle 3.7 cm further forward and
  turned 7 degrees, a pistol 4.7 cm higher, 12.9 cm nearer and turned 16 degrees. Previewed
  (`preview.py --place`), not in the pack: the owner decides.
- **The still eye**: 0.21d's head does not bob, 0.26g's `Item` does and is where a shot starts.

## How 0.26g plays a pair (read in the exe)

- A set is two blocks of clip handles, the first-person one at +108h and the body one at +598h (stand,
  aimed_stand, crouch, aimed_crouch 54 each, sprint 6, jump 60, stand_hit 8, the death list), loaded
  `_hud` first (0x2CF11A..0x2CF293). A state makes a pair of the two clips of a slot
  (`animations_pair` 0x296F60: first the first-person clip, second the body clip; the sprint's
  0x2DEFA0) and registers it (`animation-ids.md`); a player's animation tree holds the pair's id.
- The player's own animation player resolves an id to the pair's **first** clip
  (`base_player::animation_resolver` 0x2D7C50, bound by `set_resolvers` 0x2D7DB0): the tick of every
  player, on every game, runs on the first-person clips. Their root motion moves him
  (`phase-aligned-runs.md`), their events time his steps and the tree's ticks, their `Item` bone is
  his eye (`computed_head_transform` 0x2DA4B0).
- `player::mt_draw` (0x2474A0) draws a player who is not looked through with the pair's **second**
  clip (`first_third_person_animations_resolver` 0x1F2640 picks `game_world::animation_resolver`
  0x1F18B0), and `recompute_damage_collision_bones` (0x2DA5B0, at 0x2DA6D4) always sets the hit
  model's bones from the second: other players are drawn and hit by the body clips.

## Selecting a view

In **Settings → Gameplay → Weapon view**, check **0.21 animations** and press **Apply**.
The console variable `srp_handling_021` is saved in `user.cfg`. Default settings clears it.
The static sight preview has no movement. Run in a match to see the change.

The two slots of every converted entry held one clip, and the body slot still does: the
pack changes only the first-person (`_hud`) slot. The pack is shared by all clients. No
selection is sent over the network.

**The simulation never sees a clip of the pack.** Every pair of a set is made by
`animations_pair` (0x296F60): the five getters of the states (0x2DEFA0, 0x336AC0, 0x335A2D,
0x3377ED, 0x330166) and `register_animation` (0x2EF1A6) for the registry. At its start
(`animations.pair`) a first clip under `animations/single/weapons/srp_handling_021/` is
replaced by the pair's body clip. So a converted slot's pair is the body clip twice, as on
revision 96: the states' pairs, the registry's entries and their ids (numbered by the two
clips' names, the comparator 0x2EF060), the trees' intervals, the clips' events and every
wait on them are the game's own, with the option off or on. The first-person block has no
other reader found: the indexed reads of its tables are in those five getters, and the
registration walks it at 0x3388AB.

Two earlier ways changed a match and are gone. Pairs of (0.21 clip, body clip) with the
tree, the restored tree and the sprint wait each turned to the body clip (0x3997F3,
0x2D7C68, 0x2E25ED): a jump's steps still waited for the 0.21 clip, which the tree never
plays, so in the local match of 2026-12-13 a jump off the ground stayed in its start step
(the player hung in the air 20 s, `m_jump_animation_ended` clear, until he died) and a
sprint jump stayed in its run-up with the sprint wait set (40 s and 84 s, no shot). And
with those waits turned too (0x34178A, 0x3422AE, 0x342A5A), a sprint jump's run-up was
still mistimed, because the game also reads a pair's first clip where no wait is:

- The run-up's time scale is made when the step starts (`jump_logic_state_prepare::initialize`
  0x3425C7 calls 0x3375A0, the result kept at +28h and saved in the world). 0x3375A0 builds a
  `fwd_animation_interval_end_time_calculator` (0x344440) and runs it over the player's tree
  (`dump_animation_states` 0x2D78B0). Its list is the **first** clips of 15 pairs: the stand and
  the aimed stand slots 6, 7, 12, 13, 48, 49 (the forward, forward-right and forward-left runs
  and their fire slots, by 0x335990, read at 0x34451D) and the sprints 0, 2, 4 (by 0x2DEFA0,
  read at 0x3445AA).
- `dump_state` (0x344640) looks for the clip the tree's node plays among them (0x34466D). Found,
  it takes A, the seconds left of that clip's interval, and B, a float of the node (+234h); the run-up's
  time scale is (A / C + B) / 2, C `jump_prepare_interval_length` (0.040 in `startup.cfg`), so the
  run-up lasts 2AC / (A + BC), under 80 ms.
- With the pack's clips first in those pairs the tree's body clip was never among them: A stayed 0
  and B 1, the time scale a constant 0.5 (the 0.5 of every saved run-up of that match), and the
  run-up played what was left of the sprint's interval at half speed, up to 0.6 s (an interval is 9
  frames).

The pairs also were not revision 96's in what a world holds: the aimed and the crouched runs
name one body clip for moving and for firing, one pair and one id there, two with the pack (24
such in each set), and a rifle's and a pistol's run were one pair, two with the pack. 141 pairs
of the three sets (rifles, pistols, the PKP's copy) became 250, and the ids of all of them moved.

The picture is chosen at the draw alone:

- At the start of a world tick the game thread snapshots the preference for draw workers.
  With the setting enabled, `mt_draw` at 0x247684 passes a distinct empty resolver by
  reference for a living player whose view already used the empty resolver and who holds
  a gun, and keeps that gun's clip set (`[[weapon+278h]+48h]`) for this draw. The normal
  body resolver and the collision model are unchanged.
- At 0x3B1985 the bone computer has both the resolver and the animation interval. Only
  that distinct resolver can select a clip of the pack: the first-person clip of the
  first slot of the kept set whose body clip is the interval's. The engine retains the
  selected clip at 0x3B19AA. Every other interval keeps its own clip, the lobby's idle
  too (it is no slot's body clip; the registry is not read).
- A body clip two slots name (a run and its fire slot) is drawn as the first slot's: the
  pack's 48 fire clips of the aimed and crouched runs (hands within 1.6 cm of the run's)
  are not drawn.

## Checks

- `tools/check weapon-view-menu localization` exercises the translated controls, layout and
  pending settings in Ruffle, and checks the dictionaries.
- `tools/check hud-options footsteps` runs the client code in Unicorn with a gun's clip set
  whose slots hold independent resources. It checks the pair `animations_pair` makes (the
  body clip twice for a clip of the pack, by its name with and without `resources/`, any
  other pair as the game's, the reference counts), a jump's pair from `jump_clip_pair` on that
  set and the jump's step ending on the body clip's event (on the original exe with the same
  set it does not), the view selection (a dead player, no
  gun), the drawn clip by the set, the lobby idle during a second map load and footstep timing.
- The final content edit compares the duration, events, bone names and unchanged tracks of
  all 152 alternate clips against their movement slots after earlier edits.
- **The acceptance test in a game**, with a rifle, the option off and then on. Sprint and jump: the
  saved worlds' `Prepare.time_scale` (srp-validate's `JumpStep::Prepare`) is (1 + A / 0.04) / 2 of
  the sprint's interval left at the press (A up to 0.3 s), another value each jump, never a
  constant 0.5. Jump on the spot and from a run: the landing step comes 16 steps (800 ms) after
  the jump's clip starts, the take-off at its frame 6 and twelve steps in the air (`jump_arc.rs`,
  `AIR_STEPS`). A shot follows each landing.
- In a local match, compare forward and sideways movement, crouched movement, sprint and
  landing with the setting off and on. Jump on the spot, while running each way and out
  of a sprint, and shoot after each landing. Check the PKP arm through each sprint and the
  transition to idle. Confirm both mouse actions work after the normal fade. Check
  third person, return to the lobby, then load a second map without restarting the
  client. The offline measurements above do not establish how the live blend looks.

## The choice: one animation set a player, chosen in the lobby

The owner, 2026-12-13/14: the animations for 0.21 "selected in lobby before the match", affecting
the hitboxes, per player (issue #3874). This part is the value alone: who plays which set, and how
every game learns it. No game reads it yet, so nothing a match computes changes.

- **The account's.** `AnimationSet { V026, V021 }` (`crates/srp-modifier-kinds`, one definition for
  srp's servers, srp-validate and the exe's arena), `Account::animations`, 0.26g's until the
  player chooses: kept in `g26_animation_sets` (schema 36, a row only for 0.21d's), so
  `srp_offline`'s copy of the account (`persist::offline::account_copy`) carries it.
- **The lobby.** The kit panel's box "0.21 animations" right of the boots, in their row
  (`survarium/animations/AnimationSetBox`, its hint in every dictionary), on srp's wire
  (`lobby.md` §2.16.10): asked at each sign-in, a click shown at once, refused in a match or on the
  way to one (that match was made with the set the player had).
- **The match.** The lobby puts the account's set into the place's `MatchProfile::animations`
  (`play::match_profile`); a server's bot is 0.26g's. On the wire it is in each of the player's
  kits' modifier 37, beside the kit's whole armour set's srp lines (`KitSrp`): a 0.26 player's kit
  holds the lines' value as before (its bytes are revision 96's), a 0.21 player's -1 less it, every
  value an exact integer of an `f32` (`set-bonuses.md`). The reader takes it back out of the kits
  into the profile (`static_info::kit_animations`) and refuses kits of two sets or a modifier 37
  that is none of srp's; srp-validate's options check does the same (`messages::kit`).
- **Every game, a late joiner, a resync, a replay.** The kit's block is the static info's, which
  every game of the match has from its start, a late joiner in its own options and the games in
  in its proposal's profile, a game that comes back in its options again, a recording in its
  chunk 1; a resync loads a world into a game that keeps its options. So the set of a player is
  one value from before his first tick to the match's end, in every game alike.
- **In the game**, patch 229's getter (`srp_modifiers::with_set`) parses modifier 37 as a `KitSrp`
  and adds its lines, so a 0.21 player's whole set gives its bonus as a 0.26 player's does
  (`tools/check srp-modifiers` holds it, both builds). The exe stage reads the set from the same
  block: the player's profile (+6B8h), his current kit (+115h), modifier 37.

Checked: `srp-modifier-kinds` (the packing, every set and line back), `survarium` (the profile's
bytes, a 0.26 player's unchanged, kits of two sets refused), `srp-validate`'s options check,
`session` (the row, a reopen and the offline copy), `lobby-server` (the state, a choice, a refusal
in a match, the match's profile and its static info), `match-server` (a late joiner's set in its
proposal and its own options, and again when its game comes back), `srp-modifiers` (Unicorn) and
the patches crate's tests, `animation-set` (Ruffle: the box).

## The second set (pack animation-set-021)

For a player who plays 0.21d's set (#3874; the owner, 2026-12-14: 0.21d's eye and camera, its
22-frame sprint, in the final release). `make_pack.py set021` makes the pack
`animation-set-021@1`: both clips of every pair 0.21d has a clip for, and three new sets that no
config names yet, `gameplay/items/weapons/common/rifles_021`, `pistols_021` and `rifles_021_pkp`
`.user_animations`. Each is revision 96's set file with those slots' two entries replaced: the same
layout and counts. Nothing live reads the pack; which set a live set's player gets is the exe's
stage.

### Coverage, slot by slot

| 0.26g slot | 0.21d's pair (first view, body) | per set |
|---|---|---|
| `stand`, `aimed_stand`, `crouch`, `aimed_crouch` `[6d + r]`, d = 0..8, r = 0, 1 (move, fire; d = 0 the idle and its fire clip) | `[3d + r]` | 72 |
| `sprint[0, 2, 4]` | the same (22 frames) | 3 |
| `jump[4d]`, `jump[4d + 2]`, d = 0..8 (on-site jumps, landings) | the same | 18 |
| `jump[36 + 4k]`, `jump[38 + 4k]`, k = 0..5 (sprint jumps, landings into a run) | `[36 + 6k]`, `[40 + 6k]` | 12 |
| `srp_melee_hit`, `srp_melee_sprint_hit` (new keys, each a first-view and body pair) | 0.23h's punch | 1 pair |

Rifles: `ak/player/...`; pistols: the rifles' clips in the four groups, `tt33/player/...` for the
sprints and jumps (0.26g's pistols take the AK's on-site jumps; 0.21d's its own). 105 pairs a set,
360 clips: 71 body and 105 first-person clips a family, the PKP's 3 sprints of each kind, the punch.
They stay 0.26g's:

- **the looks** (`6d + 2..5`, the odd sprint and jump entries): additive layers the pitch scrubs;
  0.26g's camera pitch is one of them (`mouse-pitch.md`), 0.21d's looks turn its head instead;
- **0.21d's landing into a stop** out of a sprint jump (`38 + 6k`): 0.26g has no slot for it;
- **the hit reactions** (`stand_hit`, additive), **the deaths** (0.26g two entries, 0.21d one; a
  corpse is not hit) and **the lobby's** `preview`.

### How a clip is made (handling.Own)

Each clip is 0.21d's own: its bytes, length, events, root motion and every bone, on 0.26g's rig.
Two tracks change: `Item`, 0.21d's camera (`head_camera`: 1585 mm standing, 953 crouched, against
0.26g's 1483 and 1037), in the body clip too (both clips of a 0.26g pair carry the eye); and
`Weapon`, under `Root` where 0.26g's stance holds the gun in 0.21d's right hand (the rifles are held
alike in both builds, to 0.1 mm; 0.21d's TT-33 model hangs 20 cm further along `Weapon`, and its
first-person pistol sprints and jumps leave `Weapon` 11 to 13 cm from the hand). Over a group a
hands clip is added in (0.21d's TT-33 per group, 0.26g's one TT-33 clip), every bone either clip
turns is 0.21d's with its own added, less 0.26g's: with 0.26g's added the TT-33 holder is drawn as
0.21d drew him (its TT-33 turns the legs, and the head when aimed). The PKP's three sprints are
made with its hands clip subtracted (pack 3's way), so its added clip gives 0.21d's arms.

### The guns' hands clips over it, and why the arms are 0.21d's

0.26g adds each gun's hands clip over the movement (its grip on that gun), and its reload, draw,
kick and grenade clips: turns of the arm bones, authored over 0.26g's stance arms. 0.21d's arms
are not 0.26g's (in the standing still clip 0.21d carries the rifle 15 cm lower; forearms 46
degrees apart on `Weapon`), so those turns put the hands elsewhere than on the gun.
`compare_set.py`'s last table: each clip added over the made clip against over 0.26g's own of the
slot, the hand's distance (mm, left / right, the largest over the clip):

| added | body: still, run | aimed, crouched | first view |
|---|---|---|---|
| AKMSU hands | 42 / 0, 32 / 0 | 28 / 0, 14 / 0 | 71 to 82 / 0 |
| REM 870 hands | 132 / 47, 103 / 74 | 106 / 33, 69 / 20 | 150 to 171 / 44 to 48 |
| PKP hands | 143 / 125, 129 / 120 | 72 / 66, 38 / 41 | 219 to 234 / 130 to 159 |
| AK reload | 155 / 252, 120 / 252 | 92 / 170, 60 / 113 | 147 to 188 / 363 to 402 |
| AK draw | 427 / 455, 404 / 459 | 220 / 243, 171 / 130 | 636 to 748 / 294 to 400 |
| TT-33 hands | 16 / 0, 43 / 31 | 16 / 0, 17 / 8 | 281 to 289 / 67 to 92 |
| Magnum hands | 34 / 41, 34 / 8 | 33 / 24, 36 / 20 | 303 to 329 / 46 to 78 |
| TT-33 reload | 53 / 7, 155 / 38 | 99 / 12, 69 / 17 | 359 to 396 / 67 to 93 |

The game's hand IK draws the hands on the gun whatever the clips (`hand_to_weapon_ik_solver`,
third view too: its locators 4..7): each gun's hands clip aims both at the gun's idle locators from
its frame 0, a reload at the contact bones from its frame 7 or so (the events `left_hand_ik`,
`right_hand_ik`). What is left is the arms bent onto it from those places (the elbows, a forearm's
roll), and the hit model, which has no IK: a hand hit where the turns put it.

The other way, tried and dropped: the arms and the gun hung from 0.21d's chest as 0.26g's stance
hangs them, moved as 0.21d moves them (pack 4's way in the chest's frame). The guns' clips fit then,
but the body is 0.26g's: the rifle at the shoulder in every standing clip (0.21d's hands 59 to 241
mm away), its sprint's 72-degree carry turned the stock into the face; in the first view 0.21d's
camera stands 10 cm higher over the chest than 0.26g's eye, so the gun dropped out of the view.

### 0.23h's punch (`handling.Layer`)

0.21d has no melee; 0.23h's movement clips are 0.21d's files and its 25 guns all name one AK punch
(`states.melee`, state 318: `user_animations[0]` the first view's, `[1]` the body's; nothing for a
sprint). `ak/player/stand/{1st,3rd}_view/on_site/hands_only/punch_add`: an added clip of 30
frames, its own speed. The first view's has the events `shoot` at frame 10 (the hit) and the right
hand's `right_hand_ik` and `right_hand_corrector` off at 0 and back at 29; the body's has none.
Made as the donor's own added clip (every track but `Weapon`'s and `Item`'s, which are the donor's
gun and camera over its stance less the stance's): over the set's still clip it draws 0.23h's
punch. Both keys name the pair (`srp_melee_hit`, `srp_melee_sprint_hit`), in every set. The timing
(its own, the hit at 0.33 s, or 0.26g's 0.2 s) is the owner's; nothing is resampled.

### Checked (`compare_set.py`, the packed bytes)

The hit model's 19 targets (`base_character_full.skinned_model/hit_targets`, on 16 bones) of every
made body clip against 0.21d's own, every quarter frame, with each build's TT-33 clip added on the
pistols: 0.0 mm everywhere but the pistols' crouched aimed runs' legs, 23 mm at one sample (0.0
mean; a stanced leg's fit). The eye of every first-person clip against 0.21d's camera: under 0.01
mm and 0.001 degrees. All 352 movement clips have 0.21d's length and events (`clip_follows`
refuses anything else); the tracks follow the motion between two samples within 0.6 degrees but
`Weapon`'s in two crouched backward-left runs (2.6). The two clips of every pair are one length.

### What the simulation of a 0.21 player gets

- **Lengths**: 0.26g's but the sprints, 22 frames (0.26g 18), in both builds' clips of a pair.
- **Root motion** (the first clip's): runs 3.5 m/s forward, 3.2 backward, 2.25 sideways (0.26g
  2.244), the sprints 5.455 m/s, as 0.26g's; the sprint jumps 4.72 m forward (0.21d's body clip
  4.40), their landings 1.82 m; the on-site jumps move the first clip (2.67 m forward, the diagonals as
  far) where 0.21d's body clips stand still.
- **Events** the exe stage must follow (the first clip's):
  the on-site jump's `jump` at frame 7 (0.26g 6), the sprint jumps' at 3 (0.26g 6); 0.21d's fire
  clips of the runs carry `anim_intervals` only (no steps); its crouched runs step at 1 and 16
  (0.26g 2 and 17); 0.21d's clips have `player_sound_events` where revision 96's have
  `srp_body_contacts` and `srp_movement_audio` (the aimed and crouched aimed runs, the left runs);
  the pistols' sprints `anim_intervals` [0, 11] in the first view, [0, 12] in the body. The other
  directional on-site jumps have no events in either build.
