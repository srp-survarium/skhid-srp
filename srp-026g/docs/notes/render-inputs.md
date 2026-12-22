# Render features: what each needs and where it gets it

The rule: a render feature has complete, real inputs for every pixel it handles, or it is not
offered. There is no second behaviour for pixels where its data is missing: no guess, no fallback to
something else.

This note lists every feature that today reads something the picture does not hold: what it reads,
what that input lacks, what goes wrong on screen, and which work supplies the missing input. Numbers
are pull requests and issues of this repository.

## Offered, being adapted

### Temporal anti-aliasing and reconstruction ← #4532

The accumulating TAA (patch 347, live since revision 91), SMAA T2x (#4527, draft #4561; issue
#4525) and the 67 % and 85 % render scales (#4407, #4449, #4465, #4513, #4540; issues #4293,
#4448, #4464, #4512).

- **What they read.** Samples of earlier frames, moved to the current pixel by the camera's motion
  and by the object motion target (`accumulate_motion_vectors`, renderer-026g.md 10.1).
- **What the input does not hold.** The motion target holds vectors for skinned surfaces, for models
  the scene moved and for the first person. Grass has none: the wind moves it in the vertex program
  only. Particles have none.
- **What goes wrong.** Where a thing moves without a vector, history is taken from the wrong place:
  trails and ghosting behind smoke and other effects, flicker and smear on grass in the wind.
- **What supplies it.** #4532: a true motion vector for every pixel (everything that moves, particles
  and the first person included) and a current resolve on top of it.

### One-layer glass ← #4569

The glass rules in the ambient occlusion (#4486, #4501) and the floor-glass line (#4528).

- **What they read.** One-layer glass (`use_olta`) as the G-buffer holds it: drawn on odd screen rows
  only, with what is behind it on the even rows.
- **What the input does not hold.** Half of each layer's rows are never drawn. Which rows are glass is
  known; what the dropped rows held is known to no pass. Every pass that reads a pixel with its
  neighbours (the resolve `olta_blend`, the occlusion, the temporal passes, motion blur, depth of
  field) rebuilds or guesses them.
- **What goes wrong.** Fine horizontal lines on panes and glass bricks; floor glass darker past a line
  at a fixed distance from the eye, a line that moves with the player.
- **What supplies it.** #4569: every one-layer glass drawn forward over a complete opaque frame, as
  already done for the v0.11 glass bricks and the stock glass tile. Then the stipple and the rules
  that guess around it go.

### Horizon AO ← #4567

An optional occlusion for the High and Ultra levels (patch 240's extra techniques, pack
`horizon-ao`): #4397 with #4452, #4454, #4486, #4501, #4509, #4514, #4529 and #4471; issues
#4291, #4473, #4508, #4521.

- **What it reads.** The depth target: for each pixel a horizon search out to the map's occlusion
  radius (0.6 to 1.25 m), for the occlusion and for the bent-normal direction.
- **What the input does not hold.** The depth target holds one surface per pixel, the nearest. What
  is off screen, behind a nearer object, behind the first-person weapon, or under one-layer glass is
  not in it, and at that reach the search needs exactly those surfaces.
- **What goes wrong.** Corner shade that fades or cuts off on a line as the corner leaves the
  screen, slides as the camera moves, and appears or vanishes with what is nearer.
- **What supplies it.** #4567 (draft #4571): the large-scale occlusion baked per map from the
  geometry, read by the pixel's world position. The screen-space occlusion keeps contact scale only.

### Smooth reflections ← shape-corrected probes (#4546), adaptation open

An optional reflection for Lighting High (#4406 with #4456, #4457, #4459, #4461, #4481; issue
#4292): a trace through a depth pyramid of the current frame.

- **What it reads.** The current frame's colour and depth.
- **What the input does not hold.** Anything off screen or hidden behind something nearer. Where a ray
  leaves the screen or hits nothing, the surface keeps the probe's reflection.
- **What goes wrong.** Reflections that appear and disappear at the screen's edges and with what is
  nearer. The probe they hand over to shows a sky at infinity under sphere probes and smart boxes,
  so the hand-over jumps.
- **What supplies it.** A reflection source that exists off screen. #4546 makes the probes reflect the
  room where it is. No issue yet covers adapting the option itself to that source.
- **Separate.** #4405 (issue #4404) fixes the game's own High reflections: it rejects rays that miss,
  leave the frame or run out of steps instead of showing a false hit. It is not part of this option.

### Sun contact shadows ← #4535

An optional short shadow toward the sun in the sun's shadow mask (#4362; issue #4290).

- **What it reads.** The full-resolution depth: a march of up to 25 cm toward the sun from each
  pixel.
- **What the input does not hold.** Blockers off screen, and any blocker's thickness: depth holds the
  front surface only, so the march assumes one.
- **What goes wrong.** A contact that depends on what the screen shows: it can come and go at the
  screen's edges and behind thin things.
- **What supplies it.** #4535: sharper sun shadow maps near the player (larger cascade maps, a tighter
  first cascade), so the sun's own shadow covers the short range.

## Taken out or not offered

These read inputs that do not exist in this engine, or guessed where the data was missing. They are
out of release/next; the drafts that were never merged are not offered.

- **AO edge history** (#4530). Kept shade from earlier frames near the view's edge. Earlier frames do
  not hold what was never on screen, and its resolve read a constant its pass never gets (it shares
  another program's `$Globals`), so history ran over the whole view (#4568).
- **Particle resolve** (#4422). One split of unlit particles around the single lit composite, for the
  whole view; lit and unlit effects that alternate in depth cannot be ordered by one split. Its case
  (#4327) is covered by #4425, which lights the grenade clouds; the proper order is #4570
  (compositing lit particles in runs, in depth order).
- **Continuing the AO past the view** (#4556). Continued the surfaces the edge shows into the part
  beyond the frame. Played: walls near the edge changed shade as the camera moved, corners were not
  fixed.
- **Continuing the AO behind nearer things** (#4566). Counted samples hidden behind a nearer wall as
  unknown. Never merged.
- **Glass-layer rules in the AO** (#4560). Inferred glass and floor rows from depth steps. Never
  merged; #4569 removes the need.
- **Box-probe parallax as a floor-glass fix** (#4537). At the reported spots the picture was the same
  with and without it, and it changed reflections on many maps. The floor-glass line stays open
  (#4528).
