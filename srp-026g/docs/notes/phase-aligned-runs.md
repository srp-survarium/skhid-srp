# Phase-aligned movement loops

The owner, 2026-12-01, of other players' bodies: "legs should follow the momentum properly", "there are
frames when bodyparts jump". Both of his references author every direction of a gait in step: Dirty Bomb's
six-way runs have the left foot down at phase 0 in every direction, and Bodycam's ALS cycles share one sync
group by foot markers. 0.26g's rifle loops do not, so a change of direction blends a clip whose right foot is
down with one whose left foot is (`phase-aligned-runs-1.json` fixes the loops, `content_edit.py`
`rotate_clip` is the tool).

## How 0.26g blends movement

- One movement clip a direction of the input (8 directions, each with an aimed and a fire copy whose legs are
  byte for byte the plain one's), changed with a 0.3 s linear crossfade (`VOSTOK_ANIMATION_TRANSITION_TIME`).
- The moving clips share time-sync group 0, by the intervals of their `anim_intervals` event channel
  (0.10b `create_animation_intervals`): a new clip takes the old one's interval and its time in it, scaled by
  the intervals' lengths. Idle is not synced: a start begins the moving clip at its first interval.
- A living player moves by the blended root motion (`set_physics_controller_walk_vector` 0x2D9060: the tree's
  object transform less his feet, capped by a global speed), so travel, legs and hit shapes come from the
  same blend.

The forward run and its diagonals put the right foot down at 0.01-0.36 of the loop and the left at 0.47-0.86;
the strafes put the left foot down at 0.70-1.20 (left) and -0.19-0.25 (right): in a forward-strafe switch
the two clips stand on opposite feet. The backward runs, sprints and crouched backward walks are off by other
amounts (measured from the clips' own curves: foot or toe within 2 cm of its lowest).

## The change

Each loop starts later by a whole number of frames, so that its intervals fall on the forward run's gait:

| loops (each with its aimed and fire copies) | frames later | of |
|---|---|---|
| run left | 19 | 24 |
| run right | 6 | 24 |
| run backward and its two diagonals | 15 | 24 |
| sprint and its two diagonals, `ak` and `tt33` | 16 | 18 |
| crouch backward and its two diagonals | 13 | 30 |

Found by search (offline, `animation-research-20261201/search_intervals.py`, `search_starts.py`): per
family, the offset with the least ground glide of the feet over its transitions with the forward run and the
other families, a start from idle counted three times (a start begins the moving clip at its first interval,
so the offset is also the start's pose). The forward runs and their diagonals, the crouched forward walks and
the strafes' crouched copies are as they were. The sprints are rotated from revision 78's clips (#3038:
native `player_sound_events` right 1, left 10, the `tt33` 9), which is what main ships.

Build order: `release/content.tsv` applies `movement-sounds-069d.json` and then `phase-aligned-runs-1.json`,
each over what the one before made. `movement_sound_track` checks every clip's native track against the
base and, for the sprints, leaves it as it is; `rotate_clip` then moves the bones under it and keeps the
track's frames (below): the sprints' track comes out byte for byte the same, frames and feet.

`rotate_clip`: every bone track is split at the new start (de Casteljau on the clips' Bezier form, any other
spline turned into it first) and its two halves swapped; `object_movement`'s translation is re-based so that
the travel over a loop is the same (checked: each 1/480 loop's root step equals the old clip's at the old
time to 1e-9 m, travel to 1e-15 m, every other bone to 2.4e-7, but the diagonal sprints' `Item` translation,
whose stock loop does not close: its 0.8 to 1.6 cm jump at the old loop end is now spread over the frame after
the old start). `anim_intervals` stays where it is: that is what moves the sync.

**The event knots stay at the frames the clip had them.** `base_player::tick_animations` ticks the tree to
each next subscribed event, and in a blend the synchronised clips' time runs on from each split, so a knot's
frame is part of how a player moves (room-acoustics.md). Carried with the bones, the knots landed elsewhere,
and the headless replays of match `13f437b4` showed a one-tick step backwards (about 25 cm) in a blend: on
diagonal-to-strafe changes with the strafes' knots at 7 and 16 to 19 of 24 (11 and 6 a match), on run-to-
sprint with the sprint's at 3, 12 and 4, 10, 16 of 18, and a one-tick stall 10 ticks into a sprint with them
at 2, 11 and 2, 10, 11; with the knots at their own frames none of these. So each channel keeps its frames,
and each knot (its domain: which foot) goes to the nearest of them in loop order: every contact stays on its
own foot, its time the clip's old one. Where a foot's contact is now relative to its boot coming down
changes with the rotation (by up to half a step); the code that times steps from the boots
(room-acoustics.md, "Where the boots come down") must take its offsets from these clips.

## Proof

Offline (`animation-research-20261201/sim_intervals.py`, `final-compare-offline.tsv`: the native blend with
interval sync, root motion and per-bone blending; ground glide = the distance the feet travel while down,
both feet, over 0.5 s from the switch, median of 24 phases):

| transition | stock | aligned |
|---|---:|---:|
| strafe left -> right | 80 | 51 |
| strafe right -> left | 93 | 60 |
| forward -> strafe left / right | 123 / 83 | 76 / 64 |
| strafe right -> forward | 117 | 46 |
| forward -> backward | 144 | 31 |
| backward -> forward | 85 | 22 |
| diagonal FL -> strafe left | 146 | 91 |
| diagonal FR -> strafe right | 93 | 53 |
| sprint -> run | 48 | 21 |
| run -> sprint | 47 | 37 |
| crouch forward -> backward | 121 | 80 |
| start strafe left / right | 110 / 62 | 63 / 61 |
| **worse:** strafe left -> forward | 80 | 88 |
| **worse:** strafe left -> diagonal FL | 105 | 115 |
| **worse:** start backward | 62 | 79 |

The starts are the price of the offset: a family's best offset for its transitions puts its first interval
where a start from idle slides more (the backward runs: 15 frames 434 cm over their transitions and 79 for a
start, 17 frames 506 and 58, stock 668 and 62). The left strafe's two are its offset's too (its search
counted them); no offset of the left strafe gains its other transitions without them.

Over 26 transitions the medians sum 2614 cm stock, 1831 aligned (-29 %). Steady loops are unchanged (the same
poses, later). The largest move of a foot relative to the hips in one 60 Hz draw stays 8-12 cm (16 crouched).

Headless replays of the owner's match `13f437b4` (main as merged with #3038, its six sprint clips revision
78's, and the move_log diagnostic of `investigate/move-hitch` logging every place's feet at every
`base_player::tick`; 141 s, 16 places, each run twice; `animation-research-20261201/replay/`):

- **Travel is main's.** Steady speeds per direction equal main's (forward 3.487 both, sprint 5.013 / 4.998,
  left 2.131 / 2.139, right 2.453 both, backward 2.759 both m/s; the small differences are runs into walls
  after the paths part). Through every kind of change of direction, sprint and crouch the median speed at
  each 50 ms step for 0.6 s equals main's within 0.1 m/s, but the diagonal sprint turns (3 of each, 0.4
  to 0.5 m/s at one step; `speeds-newmain-vs-aligned.tsv`): the blend's travel does not depend on the phase.
- **No stall, step back or jump of its own.** Per run, a stall (a step under 0.05 m/s between steps over
  1 m/s), a step back (over 5 cm against both neighbours) and a jump (1.5 m/s off both neighbours' mean, the
  input unchanged), without the replay's resyncs (a 50 ms step in which two or more places snap: every ~10 s
  and around deaths, as in main's runs): main 3 / 0 / 107 and 3 / 0 / 105, aligned 3 / 0 / 117 and
  3 / 0 / 113 (the one step back the first aligned run keeps is a 10 m respawn its filter missed, which the
  second drops). No step back after a sprint press in any of the four. The 6 to 12 more jumps come after
  the paths part, at the replay's resyncs, or are main's own (a step up, a wall) with the speed a few
  hundredths either side of the threshold (main's own two runs differ by 2).
- **Valid how far.** The aligned runs part from main from 26 s (place 4) to 60 s as each player's path
  changes with the rotated clips: the side-by-side speeds are taken before 50.6 s, the anomaly counts over
  the whole match. Each configuration is the same tick for tick on its second run.

## What it changes

What a match computes: travel within a blend by centimetres (the paths part), the events' order against the
bones, the hit shapes during a blend (`simulation_changes.tsv`, `next`). Step sounds keep their frames; which
foot a frame names follows the bones.
