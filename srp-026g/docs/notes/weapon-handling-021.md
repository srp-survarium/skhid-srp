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

## The second set for 0.21 players: what the exe reads

The design for #3874 (the owner, 2026-12-14: the body, the eye and the camera follow the set; the
sprint takes 0.21d's 22-frame cycle; it ships in the final release). A player's `AnimationSet`
(`V026`, `V021`) comes from his kit's modifier block 37 in the static info. For a `V021` player the
simulation runs the second set (`rifles_021`, `pistols_021`, the PKP's): its durations, events,
root motion, its `Item` as his eye and shot origin, its sprint. A `V026` player stays revision 96's,
slot for slot: pairs, ids at a match's load, clips, timings, waits, picture.

Read in the exe (objdump of the identity's exe, 2026-12-14), not run: no Unicorn experiment, no
game. The bots and srp-validate were read in the repository.

### Where a set is chosen: one field, one writer, one hook

- **A held thing's set is one pointer.** A weapon's controller (`weapon_controller_core`, made in
  the weapon's own memory at +620h by its cook, 0x30AAD4, kept at +278h) holds the selector at +8
  (0x2FAB70), the hit selector at +60h (0x330360) and the holder at +1F8h. The set (the
  `weapon_user_animations_container`) is the controller's +48h, which is the selector's +40h.
  The selector's constructor zeroes it (0x2FAB8F); after that `set_user_animation_resource`
  (0x2DF050) is its only writer: at the weapon's cook (0x30B021, in 0x30AF20) and the battery's
  (0x2FA46C). It also hands the set to the hit selector (0x3303B0: the set at its +C0h, its
  `stand_hit` pairs made again at +14h by 0x3300E0).
- **Every getter takes the set it is handed.** The getters get the set, not the player, and
  every caller passes that one field:

  | getter (its `animations_pair` call) | callers | the set it is handed |
  |---|---|---|
  | `sprint_clip_pair` 0x2DEFA0 (0x2DF026) | sprint 0x3365F0, 0x336912; `jump_clip_index` 0x33770F, 0x337726, 0x33773D; run-up 0x34267A, 0x342B5F; start 0x343010, 0x34360C; landing 0x343CAC; calculator 0x344590 | `[[state+18h]+40h]` |
  | | `on_sprint_animation_ended` 0x2E25E2 | `[[weapon+278h]+48h]` (0x2E25CD): the same field |
  | `jump_clip_pair` 0x336AC0 (0x336B46) | 0x341131, 0x341261, 0x34150E, 0x34183F, 0x341DD7, 0x341EE0, 0x3420F7, 0x342351, 0x342FB6, 0x3435B5, 0x3439F9, 0x343FFC, 0x3442B7 | `[[state+18h]+40h]` |
  | stand movement 0x335990 (0x335A2D) | 0x335A82, 0x335D7B, 0x335F46, 0x3362E4; calculator 0x344503 | `[[state+18h]+40h]` |
  | crouch movement 0x337750 (0x3377ED) | 0x337882, 0x337B7B, 0x337D46, 0x3380E4 | `[[state+18h]+40h]` |
  | `hit_clip_pair` 0x3300E0 (0x330166) | the hit selector's install 0x330433; `transition_helper::deserialize` 0x33065B | the hit selector's +C0h |
  | `get_death_animations` 0x338280 (0x338303) | the dead state 0x338330, 0x3384E0, 0x338540 | `[[state+18h]+40h]` |
  | `register_animations` 0x3388A0 (0x3388DC, 0x338911) | `weapon_core::register_animations` 0x2DF720 | `[[weapon+278h]+48h]` (0x2DF729) |

  The player is reachable from every caller (the selector's +44h, a state's player), but no
  caller needs him: the set it is handed is the choice. `animations_pair` (0x296F60) gets two
  handles and nothing else. Its other callers make no set's pairs: the lobby's and the weapon
  preview's states, empty hands, the id resolver, the recoil clips and the weapon states' hands
  lexemes (0x296DE3, 0x2ADE54, 0x299A08, 0x2D7C09, 0x2DED3C, 0x31EA68, 0x31ED75).
- **The holder is known at one call before any of them.** `weapon_controller_core::set_user`
  (0x2FEE50, the player at ESP+4) writes +1F8h and the selector's player. The battery's
  `victory_item_core::set_user` (0x300B00) jumps to the same slot. base_player calls the held
  thing's `set_user` (vtable +10h) and then its `activate` (+18h) on every path: the switch
  (`tick_active_object` 0x2D7706), the spawn (`base_player::initialize` 0x2DAE28), the player's
  own start (`player::initialize` 0x1F25C5), and a world load whose held thing changed
  (`base_player::deserialize` 0x2DB67B). In the world load, the profile comes before (0x2DB4D5) and
  the inventory after (0x2DB7D8): the selector's and the hit selector's states
  (`weapon_controller_core::deserialize` 0x2FF9BE, 0x2FF9C8), then the tree (0x2DB7EE). A thing's
  holder changes only through `set_user`. A picked gun is a copy cooked from its donor's recipe
  and held by the picker (`weapon_pickup.md`).
- **The hook** is at 0x2FEE50, after +1F8h is written. It takes `AnimationSet::of(player)` and the
  set the thing's pair of sets names for that choice. When that set is not the installed one, it
  calls the game's installer 0x2DF050 (an `engine_026g.tsv` row). Every getter, wait and
  registration then follows from the field.
  - A `V026` player's gun was cooked with its 0.26 set: no call, revision 96's bytes.
  - A gun once held by a `V021` player and then held by a `V026` player (a re-used drop copy) gets
    its 0.26 set back at the switch.
  - The player is reached as `vostok::srp_modifiers::of` reaches him: profile +6B8h, the current
    kit +115h, block 37.
  - A holder with no match profile (the lobby's character) is a state of its own, `0.26`, not a
    default for a missing value.
- **Not elsewhere.**
  - Not in `animations_pair` or the getters: they do not see the player.
  - Not at the cook: a gun is cooked before its holder is known, and a pick-up changes the holder.
  - Not at `activate`: `set_user` comes before every `activate` and before every load of the
    selector's states.

### Both sets cooked, and how a set names its sibling

- A set is cooked once per file and shared by every gun that names it.
  - The gun's cook reads its config's `user_animations` (`load_config_parameters` 0x30AE0B) and
    queries class 7Ah.
  - The set's cook queries its config (0x2CEEF0, class 1Fh), then reads its keys in the config's
    callback 0x2CEFF0: the two death lists first, then `stand_hud` at 0x2CF11A, 54 handles, ... to
    `stand_hit` at 0x2CF2A8. It queries their clips (0x2CF31F) with the callback 0x2CF370. That
    callback allocates the container (`weapon_user_animations_container`, 0xA28 bytes plus 4 for
    each entry of the two death lists) and fills it.
- **The sibling is data:**
  - The 0.26 set's own config names its 0.21 set (a key, for example
    `srp_animation_set_021 = "gameplay/items/weapons/common/rifles_021.user_animations"`). The
    set's cook queries it with its clips, as one more class 7Ah request.
  - Its callback hands the pair of containers to one owner in the patch (`AnimationSets`: a
    `V026` member and a `V021` member, found from either). The installer and the registration
    read only that owner.
  - A 0.21 set names no sibling.
  - A set with no key has one set for every holder: the battery carrier's
    (`gameplay/victory_items/default.user_animations`), until it is given one.
  - Nothing in code names a set.
- **The PKP.** On main its `user_animations` is `pkp_021.user_animations`: #3823's copy of the
  rifles set, with the pack's sprints in `sprint_hud`. On revision 96 it is `rifles`. A set names
  one sibling, so the PKP needs a 0.26 set of its own again: a copy of revision 96's `rifles`.
  That copy uses the same clip resources, so it has the same pairs and ids. It names the PKP's 0.21
  set (`rifles_021` with the PKP's three sprints).
- Every game cooks both sets of every gun it cooks, from the same files. The order of cooks does
  not matter. What must be the same everywhere is the registry's numbering (next part).

### The registry: both sets on every game, ids of a V026 player

- **Today.**
  - `register_animation` (0x2EF130) inserts a pair into a map keyed by its two resources; a pair
    met again is the same entry.
  - The load registers each kit player's slot 7 and 10 items in roster order. 0x2CBF9B goes to
    the late-join cave's `register_animations`: 0x2D8100, then `lj_native_animations`
    (`append_animations_026g.h`). That code sorts each kit player's new pairs by `less` (0x2EF060:
    the two clips' names) and numbers them on from the registry's end.
  - A late joiner's install does the same for his kits. `~game_world` empties the registry.
  - A gun registers `[[weapon+278h]+48h]`: its 290 slots and its death lists (0x3388AB). After
    that come its states' own clips (0x2DF739).
- **Every pair any holder may ask for is registered, on every game, at the same points.** A gun's
  holder may be anyone (pick-ups), and a choice does not decide what is registered, so both sets
  of every registered gun are registered.
  - The 0.21 set is shared by its class, like the 0.26 set. Its distinct pairs (the converted
    slots) are added once a match.
  - An unconverted slot's pair is the 0.26 set's own entry.
- **Ids of a V026 player: they move.** An id is a pair's rank by names inside its kit player's
  batch, numbered on from the batch before. A gun's 0.21 pairs (and a 0.21 set's gun-stock hits)
  are registered in the batch of the first kit whose gun names them (#3879: at
  `user_animations::register_animations` 0x3388A0, both sets of a pair), so they sort among that
  kit's 0.26 pairs and every id after them moves, once a live set names a sibling.
  - Keeping revision 96's ids would take the 0.21 sets numbered after the load's last kit. That
    breaks a late join: the joiner's own game loads the match as one load (every kit in roster
    order, then the siblings), while the games that installed him have a sibling batch between
    the load's kits and his. Only per-kit batches are numbered alike by both, which is today's
    rule. So "ids where possible" is not possible here.
  - The ids stay one per pair and the same on every game. Replays recorded before are refused by
    the `next` row (`simulation_changes.tsv`), which the feature extends.
- **The world format's limits** (`saved_mixing_tree.md`; world-frame `lib.rs` 612-617):
  - A clip's id is 10 bits: at most 1024 ids in a match.
  - Its interval is 1 bit: no clip of a pair may have more than two intervals.
  - Seen today: 221 to 545 ids. The old pack took the three sets' 141 pairs to 250.
  - **The worst match, counted** (distinct pairs, from revision 95's server data, which is revision
    96's content, and `animation-set-021-1`'s sets; a one-off count, not a check):
    - every live gun (79) gives 1032 entries, 1048 with batteries (two sets of 144 pairs, each gun
      18 to 25 own pairs, 888 state pairs in all, batteries 16);
    - the 0.21 siblings add 214: rifles_021 105 slots and 1 punch pair, pistols_021 105, the PKP's
      3. That makes 1246, or 1262 with batteries.
  - **The registry's pool** of 800h entries (registry+20h, the take 0x2EF8D0) has room for all of
    it: 786 free at the most.
  - **The 10-bit id does not.** On revision 96 it takes 74 distinct guns in one match (72 with
    batteries) to pass 1024; with the siblings, 48 (47). A full 20-place match has 120 gun slots.
    What the tree serializer (0x396180) writes past 10 bits is not read.
  - Fixes to decide:
    - widen the saved id: the exe's tree writer and reader, srp-validate's world-frame skip, and
      a `next` row;
    - fewer sibling pairs: pistols_021 sharing rifles_021's clips where 0.21d's pistols did;
    - an id past 1023 stopping the game with its name rather than written short.
- **The choice itself is in no world:** it is in the static info. Worlds hold only ids, which
  srp-validate does not bound.

### The trees, the resolvers, the draw and the hit model: nothing to hook

- `n_ary_tree_converter::create_tree` (0x3997F3) plays a lexeme pair's first clip.
- A restored tree resolves an id to the pair's first clip (`base_player::animation_resolver`
  0x2D7C50, at 0x2D7C68).
- A living player who is not looked through is drawn with the pair's second clip
  (`first_third_person_animations_resolver` 0x1F2640 picks `game_world::animation_resolver`
  0x1F18B0, at 0x1F18C5, for `player::mt_draw` 0x2474A0).
- The hit model's bones always come from the second clip (`recompute_damage_collision_bones`
  0x2DA5B0, at 0x2DA6D4).

With the 0.21 set installed, on every game:
- A `V021` player's tick runs on the 0.21 first-person clips.
- His body is drawn and hit as the 0.21d body clips.
- A spectator who looks through him sees his first-person clips.

#3865's draw hooks (0x247684, 0x3B1985) are not needed for him.

### Waits, events and timings

- **The waits are right by construction.** Each of these compares the event's clip with the
  first clip of the pair its step keeps:
  - `short_jump_start_state::on_animation_end` 0x341780 (0x34178A);
  - the short landing 0x3422A0 (0x3422AE);
  - the run-up 0x342A50 (0x342A5A);
  - the sprint jump's start 0x343470 and landing 0x3441E0;
  - the sprint end 0x2E25C0 (0x2E25ED).

  That pair now comes from the same installed set as the tree's lexemes, so the clip waited for
  is the clip played. On 2026-12-13 the tree and the waits were on different clips, and the
  player hung in the air.
- **What the 0.21 first-person clips must carry**, because the waits read them (content):
  - The `jump` knot on the on-site take-off clip, and on the landing at frame 1. Only the on-site
    clips carry it today (`sprint_state.md`).
  - `anim_intervals`: two intervals a loop, which are the steps of the time-sync group (+4Ch = 0).
    The run-up waits for the sprint interval's end.
  - The footstep channels.
  - The same slot layout: 290 slots, and death lists of the same lengths. A dead player's
    `animation_index` is below the set's count.
- **The jump.** The take-off is the clip's `jump` knot (0x3434A0, `base_player::jump` 0x2D7920).
  Stamina is spent there too. The air lasts until the take-off clip ends. On 0.26g the knot is at
  frame 6 of 24: 200 ms, 12 air steps, landing step 16. 0.21d's jumps and landings have 0.26g's
  lengths (24, 12). If its knot is at another frame, a `V021` jump leaves earlier or later and
  stays in the air longer or shorter. The content reports the frame. The bots' jump model and
  the acceptance test assume 6.
- **The sprint jump's run-up.**
  - `jump_logic_state_prepare::initialize` 0x3425C7 calls 0x3375A0. That builds the calculator
    0x344440 over the installed set's first clips: stand and aimed stand slots 6, 7, 12, 13, 48,
    49 (0x344503), and sprints 0, 2, 4 (0x344590).
  - `dump_state` 0x344640 finds the tree's clip among them (0x34466D). A is the interval's length
    less the time in it; B is the node's time scale (+234h). The scale is (A / 0.04 + B) / 2.
  - With a 22-frame sprint in two intervals of 11 frames:

    | | A up to | time scale up to | run-up up to |
    |---|---|---|---|
    | 0.21d's sprint | 0.367 s | 5.04 | 73 ms |
    | 0.26g's sprint | 0.300 s | 4.20 | 71 ms |

    Both use B = 5 / 5.5 = 0.909. Both run-ups stay under 80 ms. The game test's formula holds.
    srp-validate's `Prepare.time_scale` is only finite.
  - Unless the sprint jumps (`jump_hud[36..59]`) are converted, a `V021` sprint jump is the 0.21
    sprint's run-up, then 0.26g's jump. Each step is consistent with its own pair; the picture
    changes body between the two.
- **The sprint.**
  - The cycle is 22 frames, 0.81 s at 5 / 5.5 (0.26g's: 0.66 s).
  - The first shot after a sprint still waits for the sprint clip to leave the tree: the 0.3 s
    fade (0x921804), with no clip length in it.
  - The sprint and the run share a time-sync group. The rate blend of a sprint start follows the
    ratio of the two clips (walk_blend.md's 1.2121 from 18 frames against 24), so it changes for
    a `V021` player.
  - Stamina drains while the sprint state is current (`player_stamina::tick` 0x329790), by time:
    the set does not change it.
- **The gun-stock hit.**
  - `weapon_and_hands_expression` 0x310B10 adds `kick` over the movement clip (layer +54h 1). In
    a sprint, `kick_sprint` is a pose on mask 3's bones, mixed with the sprint clip by weight.
  - While the hit lasts, the sprint state holds (0x336A90). The hit's end is the melee clip's
    (`melee_time`), the same for both sets.
  - Over the 0.21 first-person clips the mix needs pack 4's spine: the shortest arc,
    `handling.swing`. The new clips must be made so.
  - In the third person the body's kick sits over the 0.21d body. Not measured.
- **Footsteps.**
  - `vostok/footstep.rs` `rifle_contacts` tells the class by the set's body sprint name
    (`.../ak/player/stand/3rd_view/sprint/sprint`). It uses the class to pick the left strafe's
    contact channel, 3 for rifles and 4 for pistols, on 0.26g's shared left-strafe clip.
  - A 0.21 set's body sprint is another clip, so `rifle_contacts` would read it as a pistol set.
  - The 0.21 first-person clips should carry their contacts on channels 5 to 8, at their own
    feet, and no 3 or 4 markers. Then that test is never reached for them and stays as it is for
    the 0.26 sets.
  - Their knots also time the tick's mid-frame bakes (`phase-aligned-runs.md`), as they do now.

### The eye and the camera

- **What follows by itself.**
  - `computed_head_transform` 0x2DA4B0 writes player+44Ch every step: the tree's `Item` bone
    (first clips plus their additive layers) times the transform.
  - The first person's view uses it in modes 0 and 4 (`update_camera` 0x1F3480, 0x1F356E,
    0x1F35A5). The shot copies it as origin and direction (`instant_fire` 0x2E23A0, 0x2E2440).
  - The use ray, the head clearance (patch 158), the aim lock (`calculate_aim_alignment`
    0x244D40) and the death camera also start from it.

  With 0.21d's eye in the 0.21 clips' `Item`, a `V021` player's eye follows on every game:
  - 1585 mm standing, 953 mm crouched;
  - the still eye of 0.21d's runs, and the crouch's 0.3 s blend from one height to the other;
  - the shot's origin;
  - the sight picture at full aim, because the gun is locked to `Item`.
- **What does not.**
  - The look layers stay 0.26g's: the camera's additive pitch clips, scrubbed by
    `look_time_factor_calculator` 0x2FBF90. So the pitch's angle map (60 degrees a unit up, 67.5
    down) and how the eye moves with the pitch are 0.26g's, around 0.21d's eye.
  - `update_camera`'s other modes put the view 1.4 m (0xA2DC68) up the body's +41Ch axis from
    +40Ch (0x1F35B0..0x1F363F), from no clip. That is the same for both sets.
  - The capsule is the controller's: radius 0.38, half heights 0.52 / 0.17, so 1.8 m and 1.1 m.
    0.21d's eye stands inside it: 1.585 standing, 0.953 crouched, its run's head 67 mm further
    forward within the 0.38 m radius.
  - Toxic Smoke's face is a constant 1.6 m (`technical-skills` `smoke.rs`).
- **No constant height in the exe has to follow the set.** The bots' models do (below).

### Speed from root motion (for the owner: a balance question, not decided)

The body moves by the blended root of the first clips (`set_physics_controller_walk_vector`
0x2D9060). A gait plays at `desired / default` of its class: the player's config, not the set's
(`load_movement_speed` 0x2F0B00, `movement_speed` 0x2DBB50). The sum is capped at 3.5 F, or 5.0 F
sprinting (`max_speed` 0x2DC010). So a `V021` gait moves at its 0.21 clip's root speed × desired
/ default, capped.

- 0.26g's sprint is 5.4545 m/s × 5 / 5.5 = 4.96.
- A 0.21 sprint of root speed R moves at min(0.909 R, 5.0).

0.21d's root speeds are not measured here; the content reports them per gait. Three ways:
1. 0.21d's own speeds. Where they are faster than 0.26g's, the caps bite.
2. 0.26g's speeds with 0.21d's legs. Each set states its gaits' root speeds (its `default`s), and
   `movement_speed` reads the held set's. The clips play at desired over their own root: the
   cadence changes, and the feet stay planted.
3. The content scales the 0.21 roots to 0.26g's speeds. The feet slide.

### The weapon's own layers over the 0.21 stance

- **Which layers.** The weapon states' clips are the gun's own, not the set's (the hands
  lexemes, 0x31E960, 0x31ECF0). They are laid over whatever stance clip plays: either a pose on the
  bones of their mask, mixed by weight, or added (`kick`).
- **What changes under them.** Over a `V021` stance they sit on 0.21d's chest, which stands
  upright where 0.26g's leans. In the first-person clips, `Spin` and `Chest` are up to 31 and 12
  degrees from 0.26g's in the runs, and 48 and 40 in the sprints (pack 4). The bodies' chests are
  54 to 152 mm apart on average (#3874's table).
- **The hand IK.** In the draw's bone pass the hand IK (`process_hands_ik` 0x2959D0) bends the
  arms onto the gun. How far it makes up for a moved chest is not measured. Whether it runs for a
  body drawn by its second clip is not read.

| layer | in the first person | in the third person (the 0.21d body) |
|---|---|---|
| draw, holster, reload, tube reload, chamber, the gun's fire state | a pose on the arms, hung from the 0.21 chest | the 0.26g pose on the 0.21d chest |
| recoil (`select_recoil_clips` 0x2DEC90, one clip twice) | the gun's kick; the view's climb is the pitch | as drawn today |
| grenade: pull, hold, throw | a pose on the arms. Where the grenade leaves the hand is not read | the 0.26g pose on the 0.21d chest |
| melee: `kick`, `kick_sprint` | above: needs pack 4's spine rule | not measured |
| aim in and out | the set's aimed slots, then the lock to `Item`: the sights are the same | the 0.21d aimed body clips |
| breath | the gun's `breath_vibration_calculator` (+288h), a sway made in code while aimed: the same for both sets | - |

The content measures each layer over the 0.21 bodies, first and third person, as #3867 did with
`melee.py`, and converts those that leave the gun. 0.21d's own clips can do that for its 24 guns
only. This is not done yet; it is one of the issue's risks.

### The draw-time substitution of #3865 and the Weapon view option

A `V021` player's own view draws his own simulation's first-person clips. The lobby's choice is
the one source of truth, so the option goes. What it removes:
- **Code.**
  - `srp_handling_021`, `HANDLING`, `SHOW_021`, `on_world_tick`, `on_pair`, `on_own_view` and
    `on_draw_interval` in `weapon_view_options.rs`, and their hooks (`animations.pair`,
    `animations.own_view`, `animations.draw_interval`; `weapon_view.world_tick` stays for
    `attachments`).
  - In `vostok/animation_id.rs`, everything but patch 95's diagnostic: `pair`, `select_view`,
    `draw_interval`, `drawn_only`, `DIRECT_VIEW`, `VIEWED`, `SLOTS`.
  - Their rows in `sites_026g.tsv` and `fields_026g.tsv`.
- **Texts and the menu.** `st_srp_handling_021_option` in every dictionary, the checkbox in the
  main menu movie (`SrpWeaponView.as`, the hud-options harness), and their parts of
  `check_weapon_view_options_026g.py`, `check_hud_options_026g.py` and `check_footsteps_026g.py`.
- **Content.**
  - The pack `weapon-handling-021@4` and the edit lists `weapon-handling-pkp-1.json` and
    `weapon-handling-1.json` were never released (revision 96's `content.tsv` has none of them).
  - Their clips have 0.26g's root, events and eye (`clips_follow`), which is not what the 0.21
    set's first-person clips are. So their rows leave `release/content.tsv` in the content
    stage's PR. The 0.26 sets' `_hud` entries are revision 96's again.
  - The generator's hands, spine and phase work carries over into the new clips.
- **When.** `animations.pair` must stay until the 0.26 sets no longer hold a pack clip. Without
  it, a `V026` player would simulate the pack's clips. So it goes in the same PR as that content
  change.

### The bots

Read in `servers/match-server/src/v026g/bots/`. Bots stay `V026`: the server writes `V026` into
their kits. Their own movement, eye, jump, trap and throw models, their walk grid's jump links
and the bench baseline all assume 0.26g's clips. For a `V021` target they need:

- **The choice per place.**
  - `game/driven.rs` (388-401 at the start, 1277-1304 at a kit change) reads every place's profile
    from the static info, and block 37 through `kit_set_lines` (685-698).
  - From there an `AnimationSet` goes into `PlaceState`, and on to `PlaceView` (`view.rs`
    1009-1037, 197-199), as quiet steps do.
- **The hit shapes.**
  - `aimpoint.rs` aims at `hitboxes-026g-idle.tsv`: stand and crouch rows only. The head is 1.5535
    / 1.0969 m, the chest 1.2203 / 0.7670, the belly 0.9277 / 0.4744.
  - It needs rows of the 0.21d body's idles. Moving poses (sprint head 89 mm lower, crouched run
    113 mm) are missing for 0.26g too.
  - The chest constants: `view.rs` 1.3 and × 0.6 crouched, `think.rs` 1.2 / 0.72, `friends.rs`
    0.25 to 1.75 / 0.15 to 1.15.
- **The eye.** An enemy's eye for "can he see this spot" is `still_eye` 1.46 (`flank.rs`,
  `threat.rs`, `tactics.rs`, `reflex.rs` and others). For a `V021` target it is about 0.10 m
  higher standing and 0.08 m lower crouched.
- **The reckoning of a human's body.**
  - `kin.rs` `Kinematics` and `body.rs` `JumpArc` / `FlownJump` model the 0.26 speeds, the
    18-frame sprint's start (`mapdata` `motion.rs` 288-319) and the jump's frames (`flights.rs`,
    `jump_arc.rs`).
  - For a `V021` target they need its speeds (above) and its take-off frame.

The bot gate of AGENTS.md applies (the A/B bench and the CPU check).

### srp-validate

No change is needed.
- The world-frame parser skips every clip id (10 bits) and interval (1 bit) without a bound. Its
  `animation_validate` bounds tables, picks and floats, not ids.
- `Prepare.time_scale` is checked only as finite.
- The sprint wait is a slot of a 6-slot block: {0, 2, 4, 6}.
- The weapon states' current-clip bytes are handles of the gun's own states.
- A dead player's `animation_index` is bounded at the load by exe patch 115.

All of these are slots of the same layout in both sets. The choice is not in a world. What holds
on the game's side: at most 1024 ids, at most two intervals a clip, the same slot layout. AGENTS.md
asks for worlds from a local match with both kinds of player, through `world-check` and
`world-drift`.

### A late joiner, a resync, a replay's seek

The set must be known at `set_user`, and it is.
- A late joiner's profile is decoded before his kit players are registered
  (`late_join_install_026g.c` 56-74).
- Every place's profile is in the match's options.
- `base_player::deserialize` loads the profile (0x2DB4D5) before `set_user` (0x2DB67B), and
  before the selector's states and the tree.
- A resync or a seek that keeps the held thing does not call `set_user`. That thing's installed
  set is its holder's from the switch that gave it to him.
- Both sets are registered at the load and at each late join, so a replay (a load) and a rollback
  (a load) see the same ids.

The choice must be the same in every kit of a profile, because the exe reads the current kit's,
and it must not change during a match. That is the choice stage's to keep.

### Build order of the exe stage

Each step leaves a `V026` player at revision 96, and each is tested in Unicorn the way
`check_weapon_view_options_026g.py`, `hud-options` and `footsteps` test today: made-up sets whose
slots hold distinct handles, made-up players and profiles, the original exe beside the patched one.

1. **Both sets cooked and registered** (#3879).
   - The set's cook queries the sibling its config names (and a 0.21 set its gun-stock hits), and
     one owner, `Sets`, keeps them with the set.
   - Every registration of a set registers its pair's other set and the hits in the same batch.
   - Its sentence goes into the `next` row.
   - Checks: a set in no pair registers the original's pairs, in order; a set of a pair both
     sets' and the hits; the references taken and given back.
2. **The set follows its holder.**
   - The installer at 0x2FEE50 reads `AnimationSet` (the choice stage's parse).
   - The `next` row gets its sentence.
   - Checks:
     - for a `V021` holder, each of the five getters, the calculator 0x3375A0 / 0x344640, every
       wait above (the jump steps' `on_animation_end`, the landing's `jump` knot, the run-up's
       interval end, the sprint end 0x2E25C0) and the death and hit pairs give and accept the
       second set's clips;
     - for a `V026` holder they give and accept revision 96's, and memory equals the original
       exe's after `set_user`, with no call to 0x2DF050;
     - a gun handed from a `V021` holder to a `V026` holder gets its 0.26 set back;
     - a world load in which the held thing changes installs before the states load;
     - footsteps: the 0.21 clips' contacts on channels 5 to 8 and the 0.26 sets' family test.
3. **The option and #3865's substitution go**, in one PR with the content change that gives the
   0.26 sets revision 96's `_hud` entries.
   - Checks: `hud-options` without the option, and `weapon-view-menu`.
4. **The world and the bots**, the issue's stages 4 and 5. A local match with both kinds of
   player gives worlds for `world-check` and `world-drift`. The bots' target model comes with its
   gate.

### What this asks of the other two stages

- **The choice.**
  - The same value in all three kits of a profile.
  - Constant through a match.
  - `V026` for bots.
  - Nothing in the exe needs it before `set_user`, and the profile is there at every
    `set_user`.
- **The content.**
  - Each 0.26 set's config names its 0.21 set.
  - The 0.26 sets are revision 96's again.
  - The PKP gets a 0.26 set of its own that names its 0.21 set.
  - The 0.21 sets keep the slot layout and the death lists' lengths. Their clips have at most two
    intervals each, and carry the `jump` knots, the loops' intervals and contacts on channels 5
    to 8.
  - The new first-person clips follow pack 4's spine rule.
  - The content reports each gait's root speed and the take-off frame. With the weapon layers
    measured, those are the owner's balance questions.
- **Not covered by any set's sibling yet.** The battery carrier's set, the sprint jumps and the
  pistols' sprints and jumps. Each runs 0.26g's clips for a `V021` player, eye included, until
  the content names a sibling or converts the slot.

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
