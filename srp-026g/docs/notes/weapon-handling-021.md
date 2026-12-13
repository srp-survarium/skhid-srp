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

The two slots already held identical resources for every converted entry. The pack generator
checks that fact before it replaces the HUD path. Each pair keeps the original clip at +4 and
the alternate at +0. The pack is shared by all clients. No selection is sent over the network.

- New trees and restored trees take separate paths. In a new tree the converter at
  0x399410 looks up the ID with both resources at 0x3997B0, then copies the first clip
  directly. At 0x3997F3 we substitute the original just before the engine retains it.
  For a restored tree, the player resolver at 0x2D7C68 reads the original at +4.
  Both paths check the first clip's directory, `animations/single/weapons/srp_handling_021/`,
  and leave unrelated pairs alone. The footstep callback recognizes the family by the
  original forward sprint (+8F8h), since the HUD path (+468h) now names the alternate.
- The [end of a sprint](sprint_state.md) must match the body clip that the tree evaluated.
  In a local match both mouse buttons reached the server but the sprint wait stayed set
  long after the character stopped. At 0x2E25ED the end callback now compares the event
  with the original clip for converted pairs in both views. The normal fade and checks
  for the correct direction and state still apply.
- At the start of a world tick the game thread snapshots the preference for draw workers.
  With the setting enabled, `mt_draw` at 0x247684 passes a distinct empty resolver by
  reference for living players whose view already used the empty resolver. The normal
  body resolver and the collision model are unchanged.
- At 0x3B1985 the bone computer has both the resolver and the animation interval. Only
  that distinct resolver can select an alternate. Its interval must have a numbered
  registry, an in-range ID and a converted pair whose original matches the current
  resource. The engine retains the selected clip at 0x3B19AA. Every other interval keeps
  its own clip.
- During the second map load the lobby can still draw after the new match has numbered
  its registry. In the local crash the lobby item idle had a live resource, ID 0xFFFF
  and a registry of 196 entries. The old first-person callback discarded that resource
  and indexed by ID, crashing at 0x1F18C8. Replaying the draw from the dump in Unicorn
  reproduced the fault and verified that the fixed draw retains the idle.
- The additional pairs can split formerly shared IDs. Their representation in a world stays
  the same, but the ID assigned to an animation can change. The release must advance the
  minimum replay revision even for players who leave the checkbox off.

## Checks

- `tools/check weapon-view-menu localization` exercises the translated controls, layout and
  pending settings in Ruffle, and checks the dictionaries.
- `tools/check hud-options footsteps` runs the client code in Unicorn with a registered pair
  and independent resources for both slots. It checks the tick, both draw choices, reference
  counts, new and restored trees, the lobby idle during a second map load, invalid and stale
  IDs, an absent name, registry reset, all three sprint end callbacks and footstep timing.
- The final content edit compares the duration, events, bone names and unchanged tracks of
  all 152 alternate clips against their movement slots after earlier edits.
- In a local match, compare forward and sideways movement, crouched movement, sprint and
  landing with the setting off and on. Check the PKP arm through each sprint and the
  transition to idle. Confirm both mouse actions work after the normal fade. Check
  third person, return to the lobby, then load a second map without restarting the
  client. The offline measurements above do not establish how the live blend looks.
