# 0.69d's first-person weapon handling (pack weapon-handling-069)

The owner, 2026-12-07: "port (not movement) but weapon handling animations from 0.69: the idle one when
the game starts, the ones when running with a weapon". Content only: pack `weapon-handling-069@2`
(`scripts/weapon-handling-069/make_pack.py`), its check `weapon-handling-069-1.json`, no exe patch.
Built and drawn offline; not played.

## What the two builds have

A gun's `user_animations` set (`gameplay/items/weapons/common/rifles.user_animations`,
`pistols_new.user_animations`) names, per state (`stand`, `aimed_stand`, `crouch`, `aimed_crouch`: nine
directions of six clips; `sprint`: three of two; `jump`), a body clip and, in the group of the same
name with `_hud`, a first-person clip.

- **0.26g has no first-person clips.** Every `_hud` entry names the body clip of its slot
  (`weapons/ak/player/stand/3rd_view/...`, the pistols' sprints `weapons/tt33/...`), rifles and pistols
  alike. In the first view the eye (`Item`) and the gun (`Weapon`), both children of `Root`, bob with
  the running body; the standing idle (`on_site/on_site_idle`, 36 frames) does not move at all.
- **0.69d0 has a first-person clip for every slot** (`weapons/base/player/1st_view/{stand,run,crouch,
  jump}/[pistol/]...`). In them the body above the hips stands still under the eye, the legs run, and
  only the gun and the arms move:
  - the standing idle is `stand/on_site_idle_long`, 200 frames (6.7 s): the gun drifts 12 mm and turns
    3.9 degrees with the breath (the pistol 17 mm, 4.3 degrees), the hands on it. This is the idle a
    player sees from the first frame of a match. The clip under a shot or an aimed gun is the still
    `stand/on_site_idle`;
  - a run (`run/<direction>`, with a `_fire` copy played while firing) sways the gun about its grip
    (forward: 3.4 degrees, 4 mm);
  - a sprint (`run/sprint_forward[_left|_right]`) lowers the gun 11 cm and swings it 10 cm across the
    view, the pistol goes down to the right hip, the left hand free.
- **The rig is the same** (the 70 bones in the same order and hierarchy, the same bone lengths), and
  the rifles' stance is the same pose (the gun 2 mm and 0.8 degrees from 0.26g's in the view, the hands
  on the same places of it). 0.69d's pistols have a stance of their own (the gun 22 cm further out);
  0.26g's stand on the rifles' stance with each pistol's own hands clip added.
- 0.69d's body (third-person) clips of these states are other animations altogether (another walk,
  another carry) on a stance 0.26g's guns were not made for: not ported, see "Not done".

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
- 0.69d's data says the same: its first-person clips carry the root motion, `anim_intervals` and the
  step events; its body clips have the root motion alone.

So a first-person clip that differs from its body clip in length, root motion, events or the eye would
move a player otherwise than he is drawn. 0.26g never had such a pair but two hands clips of the Uzi.

## The port

Each made clip is **0.26g's own body clip of its slot, byte for byte, but for the tracks of the handling
bones** (`handling.py`): the spine above the hips (`Spin`, `Spin_1`, `Chest`), the clavicles, the arms,
the fingers, the roll bones (their turns) and the gun (`Weapon`, its place and turn). Its length,
events, root motion, eye, hips, legs, neck and head are 0.26g's, as every edit list leaves them
(`movement-sounds-069d.json`, `phase-aligned-runs-1.json`). The handling bones are put where 0.69d's
first-person clip of the slot has them **in the view**, each as a move from 0.69d's stance on 0.26g's:

- the chest: 0.69d's place under the eye. 0.26g's hips sway and lean with the run, so the spine is
  bent from them toward that place (two-bone IK, nothing stretched); where the hips lean too far it
  falls short (the table's "chest short");
- the gun: 0.69d's move from its stance about the grip (the right hand's place on the gun, the same
  point of a gun in both builds wherever each hangs it from `Weapon`), on 0.26g's stance: at rest the
  gun is exactly where 0.26g holds it today (the hip-fire line, the aim clips and every gun's own hands
  clip are untouched);
- the hands: their places on the gun as 0.69d moves them from its stance, the arms bent onto them from
  the shoulders (two-bone IK, the elbow where 0.69d's is); the clavicles, fingers and roll bones take
  0.69d's local turns from its stance;
- a hand 0.69d takes off the gun (a pistol's left hand in a sprint, up to 69 cm from its hold) is the
  body's there, not the gun's: within 4 cm of its stance hold it is placed on the gun, from 15 cm on
  where 0.69d has it in the view (from its stance's place there, on 0.26g's), between them both. On
  the gun the pistols' sprints asked the left arm for 1.06 to 1.09 of its length (@1, never
  released); now 0.89 to 0.92. No rifle clip and no other pistol clip takes a hand off the gun: their
  bytes are @1's;
- time: 0.69d's loop is laid on 0.26g's by the feet (both builds' first-person legs run): the turn of
  the donor's loop under which its foot cycle is most like the body clip's (`phase_shift`), so the gun
  sways with 0.26g's steps whatever the lists above did to the loop (the left strafe starts 19 frames
  later, the sprints are 18 frames against 0.69d's 24);
- the standing idle is 0.26g's still stance made 200 frames long (its two time-sync intervals 100 each;
  idle is not synced with the movement loops) with 0.69d's breathing on it;
- the pistols: 0.26g's pistol pose is the rifles' stance with the pistol's hands clip added (a bone's
  turn after the base's, places added; with it the TT-33's hands lie on its two contact bones to
  0.01 mm), so the pistols' clips are matched with the TT-33's hands clip added and stored less it.

Not changed: the eye. 0.69d's first-person clips hold it still (no head bob); 0.26g's bobs with the
body (3 cm up and down and 4 cm sideways in a run, 8 cm in a sprint) and is where a shot starts. The
gun now moves before that bobbing eye as 0.69d's does before its still one.

| 0.26g slot (rifles and pistols) | body clip (stays) | 0.69d first-person clip |
|---|---|---|
| `stand_hud[0]` | `ak/.../on_site/on_site_idle` | `stand/[pistol/]on_site_idle_long` |
| `stand_hud[6d]`, d = 1..8 | `ak/.../run/<direction>` | `run/[pistol/]<direction>` |
| `stand_hud[6d+1]` (firing) | `ak/.../run/<direction>_fire` | `run/[pistol/]<direction>_fire` |
| `sprint_hud[0,2,4]` | `ak/.../sprint/sprint[_right|_left]` (pistols `tt33/...`) | `run/[pistol/]sprint_forward[_right|_left]` |

40 clips under `animations/single/weapons/srp_handling_069/{rifles,pistols}/`, 40 set entries. The
still clips under a shot, a reload, a grenade and an aimed gun (`stand_hud[1]`, the looks, the whole
`aimed_stand_hud`), the crouch, the jumps and the carried things' set stay 0.26g's.

## Kept right by the build

`weapon-handling-069-1.json` (`clips_follow`, the last edit list) reads every set's `_hud` entry under
`srp_handling_069/` and its body entry on every content build and stops unless the first is the second
but for the handling bones (a made clip of another length: the body clip at that length). A list that
later rotates a run, moves a step event or retimes a sprint therefore cannot leave the tick on the old
clip: the pack is built again from the new clips (a new version) and the build passes.

## Not done

- **Third person.** 0.69d's body clips are a different walk and carry on a stance of their own
  (`3rd_view/stand/on_site_idle_long`; 0.26g's guns' hands clips are made on 0.26g's). Bringing its
  arms onto 0.26g's legs is possible with the same tool (the chest as the frame instead of the eye),
  but those clips set the hit shapes: a change of what a match computes, to be judged in the game.
- **The still eye** of 0.69d's first view (above): a change of where shots start.
- Crouched and aimed movement, the jumps and landings (0.69d has first-person clips for all of them;
  the landings need #2967's selector).
- #2967 (open, conflicting since 2026-12-01) replaces whole clips in both views, 0.69d's movement with
  them, and needs its exe patch; this pack takes none of it and they do not combine: a slot's `_hud`
  entry can name one clip.
