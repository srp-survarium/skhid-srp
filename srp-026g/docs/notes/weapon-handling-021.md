# 0.21d's first-person weapon handling (pack weapon-handling-021)

The owner, 2026-12-11: "I also want you to have some feature which would allow players to run with
weapon animations from 0.21", then "sure let's try it at least". This is its first half: 0.21d's
first-person handling as a content pack, `weapon-handling-021@1`, made by the same tool as
`weapon-handling-069` (`scripts/weapon-handling/make_pack.py 021`, the retarget in `handling.py`,
`docs/notes/weapon-handling-069.md`) and kept by the same check (`weapon-handling-1.json`). Built and
drawn offline; not played, not in the manifest: two packs cannot both set the sets' `_hud` entries,
so until players can pick a style (an exe change, below) `release/content.tsv` lists the 0.69 pack
only. The pack folder is `$SKHID_PACKS_DIR/weapon-handling-021-1`.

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
groups name one clip for both. 149 clips (rifles 85, pistols 64) under
`animations/single/weapons/srp_handling_021/{rifles,pistols}/`, 149 set entries.

Each group is matched on its own still clip in both builds (`stand`: `on_site_idle`, `aimed_stand`:
`aimed_on_site_idle`, `crouch`: `crouch/.../on_site_idle`, `aimed_crouch`: its aimed one); the
pistols' groups with the hands clips each build adds there (0.26g one for all; 0.21d's TT-33 its
`aimed_idle` in the aimed groups, `wpn_tt_33`'s `idle.user_animations`). At rest the gun is where
0.26g holds it in every group (every gun's hands clip, the hip-fire line and the aim stay right).

## What the made clips do (make_pack's table, the largest of each kind)

| kind (rifles; pistols alike) | clips | arm reach | chest short | fit | 0.21d's gun from its stance |
|---|---|---|---|---|---|
| runs | 16 | 0.66 (pistols 0.91) | 17 mm | 2.5 deg | 34 mm, 12 deg |
| aimed runs | 16 | 0.62 (0.90) | 17 mm | 2.3 deg | 1 mm, 0.6 deg |
| crouched runs | 16 | 0.68 (0.91) | 0 | 0.1 deg | 33 mm, 12 deg |
| crouched aimed runs | 16 | 0.63 (0.91) | 0 | 0.1 deg | 1 mm, 0.8 deg |
| sprints (rifles) | 3 | 0.86 | 38 mm | 2.6 deg | 150 mm, 72 deg |
| on-site jumps, landings (rifles) | 18 | 0.61 | 0 | 3.2 deg | 25 mm, 7 deg |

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

## Not done, and why

- **The looks** (role 2 and 0.26g's three more): additive clips scrubbed by the pitch
  (`mouse-pitch.md`); 0.21d's run looks are its still look plus the root motion (equal deltas). 0.26g's
  stay: they are the camera's pitch layer.
- **The sprint jumps**: 0.26g's sprint-jump bodies lean so far that the spine falls 12 to 26 cm short
  of 0.21d's chest, and the solved spine turns up to 16 degrees between two samples.
- **The pistols' sprints and jumps**: their own clips (`tt33/...`) hold the pistol without the hands
  clip in both builds (0.26g's sprint has the right hand 2 cm from the TT-33's contact with it left
  out, 10 to 31 cm off with it added; the engine does not add it there), and 0.21d's hold it 13 cm from
  where its hands clip puts the hands. A match needs a stance of their own hold. The same measure says
  the 0.69 pack's pistol sprints, made with the hands clip added, are drawn without it.
- **0.21d's place of the gun**: in the camera's view 0.21d holds a rifle 3.7 cm further forward and
  turned 7 degrees, a pistol 4.7 cm higher, 12.9 cm nearer and turned 16 degrees. Previewed
  (`preview.py --place`), not in the pack: the owner decides.
- **The still eye**: 0.21d's head does not bob, 0.26g's `Item` does and is where a shot starts.

## For the player's switch (read in the exe, not built)

- `base_player::animation_resolver` 0x2D7C50 and `game_world::animation_resolver` 0x1F18B0 both index
  the world's pair table (`[world+E044h]`, a pointer a pair id) and take the pair's +0 (first-person)
  and +4 (body) clip. `first_third_person_animations_resolver` 0x1F2640 returns the second for a
  player who is not looked through and an empty delegate (the player's own evaluation) for the one
  who is: the own view is drawn from the clips the tick runs on.
- So a style picked per player cannot simply change the `_hud` entries a client loads: every client
  ticks every player on them, and whatever a tick reads of the arms or the gun (where a thrown or
  dropped thing starts; `simulation_changes.tsv`'s weapon-handling-069 row) would differ between
  clients. The safe shape: the tick stays on one clip (+0), the pair takes a third (+8, the style's)
  loaded from groups of their own (`stand_hud_021`, ...), and for the looked-through player 0x1F2640
  returns a resolver of +8 when the setting picks a style. The made clips keep `Item` and every other
  bone but the handling ones, so the drawn hands stay under the ticked eye. Both packs could then be
  listed at once, writing their own groups instead of `_hud`; `clips_follow` would read those groups.
