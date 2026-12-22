# The glass layer (#4569)

See-through glass as a second deferred layer: the frame is drawn and lit without it, then its texels
are drawn into the G-buffer on every row, the lighting stages run a second time over those pixels, and
the result is laid over the first frame by the glass's opacity. It replaces the one-layer stipple
(`use_olta`, renderer-026g.md 9.3) and the forward glass of #4409, #4437 and #4558, which are removed.

The rule it is built to (the owner, 2026-12-22): a pass has everything it needs to draw properly, or it
is not there. A glass texel gets what an opaque surface at its place gets, from the same stage code:
decals, the rain's wetness, AO, every probe, ambient light and lamp with its shadow, the sun with its
mask, the composition with its reflections, the fog. No pass guesses which rows are glass.

One sheet a pixel, the nearest (the owner, 2026-12-22: "make sure the picture is stable, then choose
yourself"). That is what `use_olta` ("one-layer transparency") always showed and what the art's
opacity is set for; see "Why one sheet".

Status, 2026-12-22: built on `feat/glass-layer` (exe patch 447, pack `glass-layer@1`). An earlier state
(the layer's run without the confinement and the nearest-sheet draws) loaded Vector Laboratory headless
and drew its floor glass. The state described here is linted, its unit tests and the pack's proofs pass,
and it has not run in a game. Not played, not timed.

## Why not the two earlier ways

- **The stipple** keeps the glass on odd rows and what is behind it on even rows. Half of each layer's
  rows are never drawn, and every pass that reads a pixel with its neighbours or by its depth mixes the
  two (9.3, "The rows in every other pass").
- **Forward glass** has real depth for the other passes but lacks inputs of its own: no AO, no
  reflections, no decals, no shadows of the lamps, no box, capsule, sphere or plane-spot lights, one
  probe a surface, another sun filter, no contact shadows, and no shadow cast (a forward material has
  no shadow effect: the caster test at 0x1751CF).

## Why one sheet

Counted by ray casting over the maps' placed models (sampled maxima, 2026-12-22):

- An ordinary window is two sheets: its pane is twin faces 2.4 cm apart and most window materials are
  two-sided. Vostok Radar Station has 6 on its worst ray (three panes), the lobby camp 12, the 0.10
  underground station 9; Vector Laboratory 41 along two racks of jars (four walls a jar).
- Every sheet lit means one more run of the lighting stages a sheet, with costs that do not shrink
  with its pixels (lamps near the glass draw their shadow maps again, full depth copies, the stages'
  walks): 41 runs cannot be played, and any cap is a limit real views exceed.
- Every release showed the nearest sheet only. Lighting both faces of a pane would make every window
  about twice as dense (opacity 0.5 becomes 0.75).

So the layer is the nearest see-through sheet at each pixel. A pane behind a pane is not drawn where the
nearer one covers it, as in every release.

## What a stage does when it is executed twice in a frame

Read from the exe and the patches, 2026-12-22. `renderer::execute_stages` (0x13BCA0) calls each stage as
`ecx = stage; call [vtable+4]` with no arguments and keeps nothing that stops a second call. Every
clear happens once a frame before slot 0 (`perform_surfaces_clearing` 0x13C660: targets 31, 34, 7, 57,
55, 56, the depth-stencil, then each stage's `clear_surfaces`); no stage clears what it accumulates.

| Stage | A second execute meets | The layer run |
| --- | --- | --- |
| 1 G-buffer | `render_models` 0x1773C0 draws any list and binds no target; target 9 is a copy of the hardware depth made after the geometry (0x177CD7); depth LESS_EQUAL, stencil REPLACE 81h, no bias in any rasterizer state (0x3E2DC0) | draws the glass list through it twice (see "The nearest sheet") and repeats the copy |
| 2 decals | material decals test stencil = 0x81, texture decals stencil != 0 (0x179888..0x1798D3); a whole copy of target 10 into 11; the blend adds a decal's alpha to the albedo's (0x1E365C, 0x1798F6) | with the stencil 0 off the glass they touch the glass alone; the opacity is covered, not added ("Decals on the glass") |
| 4 pre-rain | advances the rain's phase (stage+34h, +38h) and redraws its shadow map every execute | phase kept, map not redrawn |
| 5 AO | `prev_view` (static 0xA2B38F0) is rewritten at the end of every execute; history by copy (23, 25, 27, 30) on the temporal path; the half-size passes bind no depth-stencil; target 0 is read later by the particle resolve | its own `prev_view` and history; target 0 restored |
| 6 ambient, 7 lights | targets 31, 34, 7, 32, 33 are cleared only at frame start; every shadow map that is not a kept face is rendered again (one shared map a size: nothing of the first walk is left); light+2A8h (first draw) is cleared after the first walk (0x19351F); `apply_ssao` multiplies target 31 over the whole view | the five cleared; the maps redrawn for the lamps that reach glass; the byte cleared in the last walk |
| 9 sun mask | no state; its cuboids replaced the stencil by the cascade's 1, 2, 4, 8 wherever a surface is in front of their far faces, whatever it held (func ALWAYS, 0x1D1BE1) | func LESS, one byte (`SUN_MASK_DRAWN_ONLY`): a cuboid marks only where the stencil is above its number, so geometry (81h, 82h) and a farther cascade's mark as before, and nothing where it is 0 |
| 11 composition | no clear, no state; writes where stencil != 0; its reflection arm clears targets 35 and 37 whole and marks its pixels with func ALWAYS (`ssr_stencil_mask`) | the mark's program keeps to glass in the run (the albedo's alpha at slot 124), so the trace runs on glass alone |
| 12 fog, god rays | the fog blends where stencil != 0; the god rays' mask, rays and additive apply have no stencil | the fog on the glass; the frame's own rays applied (their mask and rays are not made again: a pane does not stop the sun) |
| 10 sky, 13 forward sky, 14 water | would put the sun and moon over geometry and the water twice | not run again: the first layer's. Slot 13's lenses are drawn in slot 15 now ("The draws after the layer") |

## The frame with glass in view

1. **The opaque frame.** Every one-layer G-buffer program has modes, chosen by a texel the patch binds
   at slot 125 (`glass-layer@1`; an unbound slot reads 0). Mode 0, the opaque pass: its see-through
   texels (opacity 0.025 to 0.975) are dropped on every row, its opaque texels are ordinary surfaces
   with albedo alpha 1. The materials are untouched: shadow casting is as it was. The patch notes each
   one-layer surface drawn (`glass_layer.surface` in `render_models`, reached for a material record
   with `use_olta`, +0Bh, alone), its bounding ball and where its box shows on the screen.
2. **The layer run**, after the water (`glass_layer.stage_done`, slot 14), only when a noted surface's
   box shows on the screen (`Pass` in `vostok/glass_layer.rs`; the steps are states of `Run`, which the
   hooks the draws and stages re-enter ask):
   - keep `generic0` (the region), the depth-stencil, targets 0 and 8, and the AO's history where its
     path is temporal; clear the stencil and the accumulators (31, 34, 7 and the AO's, the ambient's and
     the sun mask's own clears); make the albedo's alpha 1 over the region (`Run::Slate`): a decal the
     frame drew into the albedo leaves its own there, and it would pass for a pane's opacity;
   - the nearest sheet's see-through texels into the G-buffer, which still holds the first layer
     everywhere else, so the AO has real surroundings ("The nearest sheet"), and the depth into target
     9 as the stage copies it;
   - keep the albedo as the sheets left it (its alpha says which pixels are glass), then the decals on
     the glass (`Run::Decals`), slot 2's and the materials drawn into the albedo (0x1771A0);
   - execute slots 4, 5, 6, 7, 9, 11, 12;
   - through the resolve's effect, whose program is now the composite (`glass_composite.ps`): the
     glass's light times its opacity, and its opacity, into a target of the layer's own (RGBA16F),
     then that over the kept frame into `generic0`;
   - the depth-stencil back, target 9 made again from it, targets 0 and 8 and the history back.
3. **The frame's later draws** (slots 15 to 22: emission, forward surfaces, forward lighting, lit and
   unlit particles, rain, fog volumes) are drawn once, over the finished frame, with the pane's light
   and opacity and the nearest sheet's view depth bound: each fragment behind the pane is drawn as
   under it ("The draws after the layer"). Slot 19's own resolve is a plain copy of the frame into
   `generic1` for the distortion.
4. **Everything after** sees the first layer in the depth image and target 9: a real surface a pixel on
   every row. The next frame's hi-Z reads the first layer: glass hides nothing.

With no one-layer surface on the screen nothing runs, and nothing is allocated before the first run.

## The nearest sheet, the same at every distance

The depth buffer cannot be what chooses it. It is 24 bits with a 5 cm near plane: one step is
z² x 1.19e-6 m of view depth, whatever the field of view. Two sheets 1.8 mm apart (Vector Laboratory's
floor shards; three sheets within 8.5 mm) are one step apart at 39 m, and with the rounding of the
interpolated depth, itself a 32-bit float near 1, they are ordered reliably only to about 27 m. For the
2.4 cm of a pane's twin faces the figures are 142 m and about 100 m. (Seen at an angle the gap along the
ray is longer and the distances grow.) Past that, and at any distance for shards lying in one plane
(London's, #4547), the hardware's "nearest" is the rounding's choice, which changes with the temporal
AA's jitter from frame to frame and with every step of the eye.

So the run chooses by view depth in a 32-bit float, and by a fixed order where that cannot tell:

1. **The depth draw** (`Run::Nearest`). Every noted surface drawn with no depth buffer into an
   R32_FLOAT target of the layer's own under a MIN blend, each see-through fragment writing its view
   depth (`SV_Position.w`; mode texel 128). The target then holds the least view depth of the glass at
   each pixel. A float's step is 6e-8 of the value: 2.4 micrometres at 40 m, against the depth buffer's
   1.9 mm there.
2. **The layer's draw** (`Run::Sheets`; mode texel 255). The same surfaces into the G-buffer with depth
   function ALWAYS, depth and stencil written. The program keeps a see-through fragment only when its
   view depth is within `2.5e-4 m + 2^-20 of the distance` of the least (the nearest sheet's own plane)
   and its depth is not behind the opaque depth (read from the kept depth-stencil: the hardware's
   LESS_EQUAL, done in the program because the hardware test is off). Of the fragments kept at a pixel
   the last drawn stays, with its own depth.
3. **One order.** The surfaces are drawn sorted by their addresses, and a surface's triangles in its
   index order: the same in every frame while the models live.

Why it cannot flip:

- Two sheets farther apart than the margin: the nearer one is the least by thousands of float steps, at
  every distance a map has. No modelled gap is near the float's step except sheets in one plane.
- Two sheets within the margin (coplanar shards, the same quad modelled twice): both are kept, and the
  later in the fixed order stays, whatever their rounding. The order changes only when a model is made
  again (a fixture breaks), not from frame to frame.
- Sheets that cross: the changeover is the line where their gap equals the margin, a fixed place on the
  sheets (0.25 mm off the true crossing line over the tangent of their angle), not a band of noise.
- The pair that the margin itself would decide is one parallel a quarter of a millimetre apart over
  an area. The maps have next to none ("What the maps' glass has").

### What the maps' glass has

Read from the placed models' meshes, 2026-12-22 (every two one-layer triangles within 5 cm and 30
degrees of parallel, by the area where one covers the other; intact fixtures, the texture's alpha at a
few points a piece):

- **In one plane, or the same triangles twice** (gap 0 to 0.015 mm): common. Every one-layer surface of
  the five 0.10 maps is each quad with both windings (their fences, nets and wire: hundreds of square
  metres a map); Vector Laboratory has 20 m² of coplanar pieces (4 m² with both see-through: the
  window frames' glass and broken glass, the lab's panes) and 1.2 m² of identical triangles; the
  Chemical Plant's factory glass; London's floor shards, quads at bit-identical heights (2.2 m² of
  overlap, #4547's spot among them) with the next level 5.7 mm up. Vector's floor shards are four
  levels (0, 6.7, 7.6 and 8.5 mm; 1.8 mm between two of them) with 1.5 m² overlapping at the same
  height. These are what flickered: the depth of two coplanar triangles differs by rounding alone.
  The fixed order decides them now.
- **1 mm and more**: everything else that is see-through (the smallest: 1.8 mm on Vector's shards;
  the twin faces of panes 2.4 cm). The margin reaches 1 mm only at 790 m.
- **In between**, with both see-through: two places. Vector Laboratory, a glass tabletop's underside
  and a broken slab's, 0.18 mm apart over 0.03 m², seen from below: looking up at it the two are one
  plane, past about 44 degrees off the vertical the nearer is taken. The camp lobby, a brick window's
  glass crossing a water-glass sheet at 1 to 2 degrees. In both the changeover is a fixed line.
- A curved two-sided glass (a jar) has its two walls meet at the silhouette: a sliver thinner than a
  pixel where the later-drawn wall is taken.

The two draws go through the G-buffer pass's own `render_models` and material passes. The one state
each needs replaced (the blend for the first, the depth-stencil for the second) is put in at the one
place a pass's states reach the backend (`glass_layer.states`, 0x3D77A0: the backend is shown a copy of
the pass's states with that one swapped). Glass against the opaque surface behind it is still the depth
buffer's precision, as for every surface of the game.

## Decals on the glass

The albedo's alpha is the glass's opacity while the layer is lit. The game blends a decal's alpha into
it by ONE / ONE: a decal of alpha a on glass of opacity g made it g + a, past the 0.975 at which a texel
counts as solid, and the pane had a hole there. In the run every decal is drawn with the game's own blend
state and one thing in it changed, the alpha of the albedo's target (`decal_blend`; the state is made from
the game's descriptor, so the colour, the normal, the parameters and the write masks are the game's):

- a decal that covers (SRC_ALPHA / INV_SRC_ALPHA): a + (1 - a) x g. The glass is as solid as the decal;
- a decal that darkens or brightens (ZERO / SRC_COLOR, SRC_ALPHA / ONE): g. As see-through as it was.

Which pixels are glass is read from a copy of the albedo taken before the decals, never from the alpha
after them. The materials with `draw_to_gbuffer` (42 in the game and the packs: 34 multiply, 8 additive)
have no stencil test, so in the run they are drawn beside the glass too, into an albedo nothing reads
there any more.

## The second run is the same whatever is around the glass

The run is kept to the glass in three ways. Each leaves every value a glass pixel gets unchanged.

- **The stencil.** Cleared to 0, written 81h by the glass. The stages' own tests (decals = 81h,
  pre-rain, the AO's filter, the composition and the fog != 0, the light and probe masks above 80h)
  then draw at glass pixels alone.
- **The scissor.** Every rasterizer state the engine compiles has the scissor on
  (`state_descriptor::reset` 0x3E2E1D; no code writes that field after) and one place sets the
  rectangle (`backend::set_viewports` 0x11C185, with each viewport). In the run that rectangle is the
  part of the scene that can show a one-layer surface: the screen box of each noted surface's world
  box, 32 pixels around, on a grid of 4 (`Region`; scaled for the half- and quarter-size targets; a
  shadow map's viewport is left alone; the AO's own fill, which sets no viewport, gets it by two hooks).
  What has no stencil test is thereby kept to it: the AO's half-size passes, the pyramid of the
  smooth reflections, the god rays' apply, the copies of `generic0`.
  - Why no value depends on the rectangle. A glass pixel reads three kinds of things. Raw buffers
    (G-buffer, depth, shadow maps): not the run's to confine. Targets made from raw buffers alone
    (the half-size depth and position, the AO before its filter, the reflection's depth pyramid): a
    texel outside the rectangle still holds the opaque frame's value, and that is the value the run
    would make there, unless the texel's own kernel reaches glass. Such a texel matters only if a glass
    pixel reads it, and a glass pixel reads these targets within 5 pixels of itself (the Horizon AO's
    filter: 4x4 half-size texels; the stock upsample: 3x3; the temporal mask: 2 pixels): inside the
    32 pixels. Far reads (the reflection's march, the god rays) read the frame's own targets, which
    hold the first frame outside the rectangle in any case.
  - What the run clears whole (target 8, the AO's targets) it copies whole; the depth-stencil is copied
    whole (a depth-stencil cannot be copied in part).
- **The lamps.** In the run's walk of the lights a lamp is left out when a ball around everything the
  lights' stage draws of it touches no noted surface's bounding ball (`Volume::reach`,
  `glass_layer.light` at 0x193504). A light draws inside its volume only (its mask and its volume
  geometry), so a pixel outside gets nothing from it, and a glass pixel is inside its surface's ball.
  The balls are generous where the exe was not read to the end: a point's or sphere's is the corner of
  the cube its six shadow faces make (range x sqrt 3), a spot's assumes its side is at most
  max(1, tan) x range (an upper bound of the tangent), and the capsule and the plane spot are never
  left out. Skipping passes the first-draw byte's logic (continue at 0x193514), and all a light's
  per-frame state is touched inside `render_light`.

## Against the temporal resolve

Today the resolve (TAA, T2x) is in the post-process, after the layer. The layer is drawn with the
frame's jitter, like every surface, so its edges resolve as geometry's do. The resolve reprojects a
glass pixel by the depth and motion of what is behind the pane (the first layer is back in the depth
image by then), on every row alike: at rest and when the eye only turns, pane and room move together
and the pixel is stable; when the eye moves sideways, the pane's own detail (its dirt, a highlight) is
looked up where the room behind it was, and the history clamp softens it for those frames. No row
pattern can come of it. With the motion-data lane's order (#4532: the resolve before the layer) the
layer is one unjittered sample a pixel laid over the resolved frame: nothing of the jitter or the
history reaches it. The run then takes that lane's unjittered depth and projection (agreed on #4569).

That order is designed and not built. When it is, the resolve is inside slot 15 (0x1ABD7D), so what comes
before it in this patch has to follow it: the water, then this run (one call, `glass_layer.stage_done`
today), then the lenses, which `LENSES_AFTER_WATER` puts at slot 15's start, ahead of the resolve.

## The draws after the layer

Slots 15 to 22 draw over the finished frame, once. A draw turns the frame D into A x D + B (A the
destination factor, B the source term). Had it been drawn under a pane of light C (times its opacity)
and transmittance T, the frame would be T x (A x D + B) + C; the pane is already in the frame, so over
it the draw must add B' = T x B + (1 - A) x C in place of B. In the colour o a program writes (alpha a):

| Blend | In the frame's later draws | Behind the pane |
| --- | --- | --- |
| off, or SRC_ALPHA / INV_SRC_ALPHA | forward surfaces and particles by alpha, rain, fog volumes, the lit particles' accumulator | o' = T x o + C |
| any / ONE (and ONE / ONE REV_SUBTRACT) | additive surfaces and particles, forward lighting, emission | o' = T x o |
| ONE / INV_SRC_ALPHA | none read (the particle resolve, whose programs are not changed) | o' = T x o + a x C |
| ZERO / SRC_COLOR (multiply) | none (below) | cannot be written as a source term |

- The one surface that multiplied the lit frame (`decal_spot_multiply_s` of the Fort's `base_a` and its
  0.21 port) darkens the wall's albedo now, as the game's 34 other multiply decals do
  (`dirt-spot-albedo-1.json`, its `draw_to_gbuffer`). It is in the frame before the pane is laid. Lit by
  the wall's lights it is the same darkening; what it no longer darkens is the wall's highlights and fog.
- The scope lenses (the seven `forward_default_view_angle_dependent` materials) were drawn before the
  water (slot 13). They are drawn at the start of slot 15 (`LENSES_AFTER_WATER`, one byte at 0x1ABB02):
  one in front of a pane is over it, one behind it is drawn as under it. A lens is thereby drawn over
  the water too, and is not in the copy of the frame the water bends.
- The pack's forward and particle programs do this per fragment (`glass-layer@1`): a
  fragment is behind the pane when its view depth is past the nearest sheet's by more than the same
  margin as above (so the glass's own emission and a sticker in its plane are in front), and the
  pane's light and opacity are read at its pixel (slots 123, 124; the half-size lit particles read the
  full-size texel of theirs).
- The exe tells each program its draw's blend: the class of the blend state of every pass that reaches
  the backend while the layer is laid, as a texel at slot 122 (`glass_layer.states`; `Class::of`).
  A blend not in the table gets none, and its fragments are drawn as they are.
- The first person's draws find no pane: their viewport's depth range ends before the world's begins
  (`foreground_begin` 0x13E083), and the textures are unbound while such a viewport is set.
- A particle that straddles the pane is cut where its own depth passes the pane's: the part behind is
  drawn as under the pane, the part in front as it is, pixel by pixel. As it moves through the pane the
  cut sweeps across it: nothing pops.
- With no glass in the frame nothing is bound and every program writes what it wrote before, bit for
  bit (a select, not arithmetic).

## What it gives up

- **A pane behind a pane** is not drawn where the nearer one covers it (see "Why one sheet").
- **Heat haze behind a pane** bends the pane's light with the room's. Slot 3 adds up offsets with no
  depth and slot 19 moves the finished frame by them. In front of the pane it is right. What a right one
  needs, and the frame does not have:
  - the room with everything drawn behind the pane, as a picture apart from the pane and from what is
    drawn before it. It cannot be got back from the finished frame: the pane covers it by up to 0.975,
    and what is drawn in front covers both. So slots 15 to 21 have to be drawn in two parts, split at
    the pane's depth: what is behind onto the room, the haze of that part applied, the pane laid, then
    the rest;
  - the offsets in two targets by the same split, each applied to its own picture.

  Not known: whether slots 15 to 21 can be executed twice (target 57 is cleared once a frame, the rain
  and the particles keep state that was not read), and what the second pass of every particle and forward
  light costs. Nothing is drawn in its place.
- **The half-size lit particles at a pane's edge** (slot 16's accumulator, target 57). Each half-size
  texel reads the pane at one full-size texel, and their upsample weighs by the room's depth, which
  knows no pane: the edge is off by up to a half-size texel, on those particles alone. What a right one
  needs: two accumulators, what is behind the pane and what is before it (a second output in the 14,112
  half-size programs), each brought to full size, and the pane applied between them there by its own
  full-size opacity and light: `A_f x (T x B_b + (1 - A_b) x C) + B_f` with (B, A) the light and the
  transmittance of the part behind (b) and before (f). The accumulator's resolve would read both and the pane.
  Open in it: a half-size texel on the edge has fragments that are behind the pane for some of its four
  pixels and not for others, so the split itself needs a rule for the edge, and none was found that is
  exact.
- **The god rays on glass** are the frame's, once, as on any surface; a pixel of sky has them twice
  (the sky stage's and the fog stage's), so a pane before the sky has between one and two by its
  opacity.

**Glass under water** would be laid over the water, which is in the kept frame. No map has it: of the
292 projects only levels 01, 03, 04, 05, 06 and 07 (and their 0.11 and 0.21 versions) have both, and in
the first five the lowest glass is above the highest water (the closest: 0.9 m). Level 07 has glass
lower down elsewhere in the map; where its glass is over or beside the water it is 5.2 m above it. Read
from the placed models, 2026-12-22. A map that puts glass in water needs the water split as the haze.

## Video memory

Kept only after the first frame with one-layer glass on the screen, at the scene's size: the kept frame
(4 bytes a pixel), the kept depth-stencil (4), the nearest's view depth (4), the glass's light and
opacity (8), the albedo before the decals (4), targets 0 and 8 (2.5): 26.5 bytes a pixel, 93 MiB at
2560x1440. Where the AO's path is
temporal, two sets of its four history targets (8 bytes each). The rest of the G-buffer is not copied: no
stage
after the water reads the first layer's normal, albedo or parameters. Patch 433's two layer targets
(16 bytes a pixel) went with the forward glass. With the motion-data lane's order the unjittered depth
is that lane's and is read, not copied.

## Open

- Not run in a game since the nearest-sheet draws, the confinement and the later draws' binding were
  written; not timed. The repeatable check (the floor shards from 2 to 20 m in small steps: no pixel of
  the glass may change between frames of one pose beyond the picture's noise, against the same poses on
  the release's exe) waits for the machine. It measures change, not which sheet a pixel shows; that
  needs an id in the G-buffer (the baked-occlusion lane's, #4567).
- The gaps above are from meshes of intact fixtures; broken states and loose shards were not read
  (a shard is each triangle with its reversed copy: gap 0).
- The AO's history: with the installed programs the temporal filter never takes it (its mask's second
  channel is read from a one-channel target, 0x163734), so the two sets are copied for nothing; they
  stay because `ssao-filter@7`, not installed, would read it.
