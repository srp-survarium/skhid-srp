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
| run right | 7 | 24 |
| run backward and its two diagonals | 13 | 24 |
| sprint and its two diagonals, `ak` and `tt33` | 16 | 18 |
| crouch backward and its two diagonals | 13 | 30 |

Found by search (offline, `animation-research-20261201/search_intervals.py`): per family, the offset with the
least ground glide of the feet over its transitions with the forward run, the other families and a start
from idle, under the engine's interval sync. The forward runs and their diagonals, the crouched forward walks
and the strafes' crouched copies are as they were.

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
| strafe left -> right | 80 | 55 |
| strafe right -> left | 93 | 61 |
| forward -> strafe left / right | 123 / 83 | 76 / 63 |
| strafe right -> forward | 117 | 48 |
| forward -> backward | 144 | 38 |
| backward -> forward | 85 | 46 |
| diagonal FL -> strafe left | 146 | 91 |
| diagonal FR -> strafe right | 93 | 52 |
| sprint -> run | 48 | 21 |
| run -> sprint | 47 | 37 |
| crouch forward -> backward | 121 | 80 |
| start strafe left | 110 | 63 |
| **worse:** strafe left -> forward | 80 | 88 |
| **worse:** strafe left -> diagonal FL | 105 | 115 |
| **worse:** start strafe right | 62 | 69 |
| **worse:** start backward | 62 | 105 |

Over 26 transitions the medians sum 2614 cm stock, 1906 aligned (-27 %). Steady loops are unchanged (the same
poses, later). The largest move of a foot relative to the hips in one 60 Hz draw stays 8-12 cm (16 crouched).

Headless replays of the owner's match `13f437b4` (the move_log exe of `investigate/move-hitch`, every
place's feet at every `base_player::tick`, 141 s, 16 places; `animation-research-20261201/replay/`):

- **Travel is main's.** Steady speeds per direction equal main's (forward 3.487, sprint 5.014 / 5.030, left
  2.144 / 2.124, right 2.492, backward 2.759 / 2.738 m/s; the small differences are runs into walls after
  the paths part). Through every kind of change of direction, sprint and crouch the median speed at each
  50 ms step for 0.6 s equals main's to 0.01-0.1 m/s (`speeds-main-vs-aligned.tsv`): the blend's travel does
  not depend on the phase.
- **No new stall, step back or jump.** Per run, a stall (a step under 0.05 m/s between steps over 1 m/s), a
  step back (over 5 cm against both neighbours) and a jump (1.5 m/s off both neighbours' mean, the input
  unchanged), without the replay's resync moments (where four or more places snap at once): main 4 / 46 /
  185, main again 2 / 43 / 177, aligned 3 / 45 / 183, every kind of change within 2 of main's counts. The
  aligned run's one stall main has not is a step up a bump (its height rising 10 cm a tick, then the
  still tick). Main's own 27 steps back 2-5 ticks after a sprint press (rev79's sprint knots) are there in
  both.
- **Valid how far.** Main's runs part from each other at 50.6 s (a resync the replay lays differently);
  the aligned run parts from main from 26 s (place 4) to 60 s as each player's path changes with the
  rotated clips: the side-by-side speeds are taken before 50.6 s, the anomaly counts over the whole match.
  The aligned run is the same tick for tick on a second run.

## What it changes

What a match computes: travel within a blend by centimetres (the paths part), the events' order against the
bones, the hit shapes during a blend (`simulation_changes.tsv`, `next`). Step sounds keep their frames; which
foot a frame names follows the bones.
