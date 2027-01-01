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

In players' hands since revision 116. What it costs, and what decides that it runs, is below (2026-12-31, #5145).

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
| 1 G-buffer | `render_models` 0x1773C0 draws any list and binds no target; target 9 is a copy of the hardware depth made after the geometry (0x177CD7); depth LESS_EQUAL, stencil REPLACE 81h, no bias in any rasterizer state (0x3E2DC0) | draws the glass list through it twice (see "The nearest sheet") into a depth-stencil of its own; target 9 gets the glass's view depth at its pixels and the frame's back after |
| 2 decals | material decals test stencil = 0x81, texture decals stencil != 0 (0x179888..0x1798D3); a whole copy of target 10 into 11; the blend adds a decal's alpha to the albedo's (0x1E365C, 0x1798F6) | with the stencil 0 off the glass they touch the glass alone; the opacity is covered, not added ("Decals on the glass") |
| 4 pre-rain | advances the rain's phase (stage+34h, +38h) and redraws its shadow map every execute | phase kept, map not redrawn |
| 5 AO | `prev_view` (static 0xA2B38F0) is rewritten at the end of every execute; history by copy (23, 25, 27, 30) on the temporal path; the half-size passes bind no depth-stencil; target 0 is declared by no later program | nothing kept: the filter never takes its history ("Open"), and target 0 has no later reader |
| 6 ambient, 7 lights | targets 31, 34, 7, 32, 33 are cleared only at frame start; every shadow map that is not a kept face is rendered again (one shared map a size, `render_to_hw_shadowmap` 0x190980: nothing of the first walk is left); light+2A8h (first draw) is cleared after the first walk (0x19351F); `apply_ssao` multiplies target 31 over the whole view | the five cleared at the glass; the maps kept from the first walk ("A lamp's shadow maps"); the byte cleared in the last walk |
| 9 sun mask | no state; its cuboids replaced the stencil by the cascade's 1, 2, 4, 8 wherever a surface is in front of their far faces, whatever it held (func ALWAYS, 0x1D1BE1) | func LESS, one byte (`SUN_MASK_DRAWN_ONLY`): a cuboid marks only where the stencil is above its number, so geometry (81h, 82h) and a farther cascade's mark as before, and nothing where it is 0 |
| 11 composition | no clear, no state; writes where stencil != 0; its reflection arm clears targets 35 and 37 whole and marks its pixels with func ALWAYS (`ssr_stencil_mask`) | the mark's program keeps to glass in the run (the albedo's alpha at slot 124), so the trace runs on glass alone |
| 12 fog, god rays | the fog blends where stencil != 0; the god rays' mask, rays and additive apply have no stencil | the fog on the glass; the frame's own rays applied (their mask and rays are not made again: a pane does not stop the sun) |
| 10 sky, 13 forward sky, 14 water | would put the sun and moon over geometry and the water twice | not run again: the first layer's. Slot 13's lenses are drawn in slot 15 now ("The draws after the layer") |

## The frame with glass in view

1. **The opaque frame.** Every one-layer G-buffer program has modes, chosen by a texel the patch binds
   at slot 125 (`glass-layer@2`; an unbound slot reads 0). Mode 0, the opaque pass: its see-through
   texels (opacity 0.025 to 0.975) are dropped on every row, its opaque texels are ordinary surfaces
   with albedo alpha 1. The materials are untouched: shadow casting is as it was. The patch notes each
   one-layer surface drawn (`glass_layer.surface` in `render_models`, reached for a material record
   with `use_olta`, +0Bh, alone), its bounding ball and where its box shows on the screen.
2. **The layer run**, after the water (`glass_layer.stage_done`, slot 14), only when the frame can show glass
   ("What decides that a run happens"; `Pass` in `vostok/glass_layer.rs`; the steps are states of `Run`, which
   the hooks the draws and stages re-enter ask):
   - a depth-stencil of the run's own in the frame's place (the backend's base one, which every stage
     binds), cleared to the far plane and stencil 0, as the frame's is where the sky is: nothing of the frame's is
     copied or changed. Clear the accumulators (31, 34, 7); on a 0.11 weather's map keep the light (31) first;
   - the nearest sheet's see-through texels into the G-buffer, which still holds the first layer
     everywhere else, so the AO has real surroundings ("The nearest sheet"), and their stencil, 81h;
   - from here on every fill of the run's own is kept to the glass's pixels by that stencil: `generic0` kept there,
     the nearest sheet's view depth put into target 9, and what the ambient's and the sun mask's stages gather in (32,
     33, 8) as their own clears leave it. Those clears, whole, were 44 µs of the GPU, more than the glass's G-buffer. The
     AO's targets need none: its stage writes every pixel of the glass again;
   - the decals on the glass (`Run::Decals`), slot 2's and the materials drawn into the albedo (0x1771A0);
   - execute slots 4, 5, 6, 7, 9, 11, 12;
   - through the resolve's effect, whose program is now the layer's fills (`glass_composite.ps`): the
     glass's light times its opacity, and its opacity, into a target of the layer's own (RGBA16F);
   - at the glass's pixels `generic0` as it was kept; the kept light back; and target 9 the frame's again, worked out from
     the frame's depth-stencil by a fill of the layer's own (`OPAQUE`), at the pixel it writes. The engine's
     `copy_depth_rt.ps` samples where the vertices of the G-buffer stage's own fill say (0x176940): drawn with the system
     renderer's fill it put the depth of other places there, and the next frame's hi-Z, which reads target 9, left out
     surfaces in full view (a pane of a door among them) with nothing else in the picture to show it;
   - what is behind the panes of all the frame draws after the water, then the lit glass over it.
3. **The frame's later draws** (slots 15 to 21) are then the frame's own, over the laid glass, of what
   is before the panes ("The draws after the layer"). Slot 19's own resolve is a plain copy of the
   frame into `generic1` for the distortion.
4. **Everything after** sees the first layer in the depth image and target 9: a real surface a pixel on
   every row. The next frame's hi-Z reads the first layer: glass hides nothing.

With no one-layer surface in the view nothing runs, and nothing is allocated before the first.

## What decides that a run happens

The run lights the scene a second time, and most frames with a one-layer surface in the view show none of its
see-through texels: they are behind walls. Measured over 30 places a map (2026-12-31, rays over the placed models):
London v0.32 has a one-layer surface's box in 30 views and a see-through pixel in 1 (its tower is 104 surfaces with no
see-through texel and one 159 m tall with panes behind its shell), the Chemical Plant v0.11 21 and 0, School v0.21
24 and 4, Vector Laboratory 30 and 24, on 0 to 6 % of the screen but in one.

So the GPU is asked where glass shows (**the look**, `Looks`, `glass_layer/look.rs`):

1. every sheet's see-through texels drawn for their view depth over the whole screen, hidden or not (`nearest`);
2. fills of small targets (`glass_composite.ps`): the **grid**, a texel for 8x8 pixels, has the farthest and nearest
   opaque view depth, the largest jump of 1/depth between two pixels side by side, and the least view depth of the
   glass, below 0 where a pixel shows it; two coarser grids; the **marks**, with the slices of view depth their glass is in
   (48, each 2^(1/5) times as deep as the one before); and the **cells**, for 16x16 marks (128 pixels a side) the marked
   ones' rectangle and slices;
3. a copy the CPU reads when the GPU is done (`Map`, no wait), two or three frames later.

An answer is about the look's eye and is used from another. A turn changes nothing of what hides what; a step does. So
the marks are made for four steps (4 mm, 6 cm, 20 cm, 60 cm): a texel's glass is marked for a step when a pixel shows it,
or when the step could uncover it. A step T moves what is at view depth zo by at most T sqrt(1 + s²) / (zo - T) of tangent
(s the place's own), so glass stays covered when all of the opaque picture that near is before it, none of it off the
screen, and no jump of depth there opens to a pixel: what is behind an edge is not in the picture, and is not guessed.
The first person covers nothing for longer than its frame.

**What moves** (`glass_layer/moving.rs`) hides glass in one frame and not in the next. The game tells the render thread of
every change of a model of its scene: it moves it (`engine::world::update_model` 0x1184C0), poses its bones (0x15A590),
takes it out (0x118540). So there are two rules, and both only add to where glass can show:

- what has changed in the last frames (a person, always; a door that turns; a crate that rolls) hides nothing in a look: the
  look is told each one's place on the screen and its depths, and glass behind one is marked;
- what stood still in the look and moves or goes after it leaves its place: glass in the part of the screen its box was in
  can show from that very frame on, until the next answer.

The frame that uses it (`look::shown`, when its G-buffer is drawn) takes the marks of the shortest step its eye is
within, joins the cells into at most eight rectangles (`Few`: panes far apart stay apart), and has each as the rays from
the look's eye through it, between its glass's least depth and its greatest, seen from its own eye. What the look was not
asked adds to them: a surface it did not draw, or that has moved since, its whole box; of one that was partly off the look's
screen, the part of this screen that was. With no answer (the first frames, a step over 60 cm, an answer older than 16 frames)
they are the boxes. A part's view depths are worked out again for this frame's view: a turn alone makes the 10 m of a pane in
the middle 7 m at the side of the screen. So a pane that comes round a corner, in from the screen's edge or into the world, or from behind a thing
that goes, is in the first frame that shows it. Where nothing is left there is no run. The run's scissor is the one rectangle
around the parts; what is drawn on a volume, and the sheets themselves, go by the parts and by the boxes of the world the
glass is in, a cell's slice of depth each. At 60 m a slice is 12 m deep, and the lights around a far pane are in it with it;
cut to the boxes of the sheets that show they are hardly smaller (3 to 19 % on London, 2027-01-01), whose sheets are walls of panes.

**Another look** is asked when a new answer could tell more than the one in use: something it was not asked is on the screen,
the eye's step shows more than standing still would, the next frames would leave the longest step, or the answer is 8 frames
old; at most every other frame.

What is left late: glass wholly behind leaves or grass that the wind moves (no event tells of them) shows with the next
answer, at most 11 frames later; and a surface the hi-Z left out of the G-buffer (renderer-026g.md 5.7) is not there before
the hi-Z has it back, as every opaque surface. Counted in a debug build that looks every second frame and compares the glass
a pixel showed with what that frame's run was for (2027-01-01): a bot match on level_01 seen by one of its players, 7,680
answers, none late; 90 walks, strafes and turns on London and Vector, straight through walls too, 13,056 answers, 12 late. Two
were just after a cut of the camera, ten a few cells or a line of glass beside a window's frame that a step opens by less than
a pixel; the picture there is off by at most 3 pixels from one that lights all of the glass.

## What it costs

An RTX 3060 Ti at 2560x1440, the owner's settings of that day (Baked DO, no anti-aliasing, culling Accurate), a match without
players, 2027-01-01. The GPU's milliseconds of the glass stage (the run, the look spread over its frames and the draws behind
the panes), a frame, before (revision 118) and with the look (`glass-layer@3`); and of the whole frame, with the same frame
without any glass layer beside it:

| Place | Glass before | Glass now | Frame before | Frame now | Frame without |
| --- | --- | --- | --- | --- | --- |
| London v0.32, floor | 2.60 | 0.69 | 9.12 | 7.09 | 6.37 |
| London v0.32, room | 2.16 | 0.55 | 8.47 | 6.98 | 6.50 |
| London v0.32, stairs, haze on both sides of the panes | 2.54 | 0.88 | 9.05 | 7.09 | 6.29 |
| Vector Laboratory, open | 2.00 | 0.66 | 8.42 | 7.24 | 6.55 |
| Vector Laboratory, inside | 2.00 | 0.83 | 8.63 | 7.55 | 6.77 |
| Vector Laboratory, hall | 2.15 | 1.10 | 8.70 | 7.72 | 6.56 |
| A few panes (London, by the lift) | | 0.36 | | 5.86 | 5.59 |
| Two panes (Vector, a corridor) | | 0.22 | | | |
| One-layer surfaces in the view, no glass to see | 1.66 to 2.07 | 0.03 | | | |

Two runs of one build differ by up to 0.3 ms of the frame in the G-buffer alone, which the layer does not touch: the glass
columns are the ones to compare by.

The render thread's milliseconds between the stages, where the run is, and all it does in a frame; the three one after the
other on a quiet machine:

| Place | Glass before | Glass now | All before | All now | All without |
| --- | --- | --- | --- | --- | --- |
| London v0.32, floor | 3.68 | 0.51 | 12.90 | 6.72 | 6.96 |
| London v0.32, room | 1.55 | 0.47 | 6.23 | 6.14 | 5.11 |
| London v0.32, stairs, haze on both sides of the panes | 2.80 | 1.17 | 9.31 | 8.90 | 6.29 |
| Vector Laboratory, open | 0.81 | 0.55 | 5.04 | 4.83 | 4.05 |
| Vector Laboratory, inside | 0.77 | 0.37 | 4.93 | 4.44 | 3.97 |
| Vector Laboratory, hall | 0.82 | 0.48 | 4.26 | 4.25 | 3.41 |
| A few panes (London, by the lift) | 1.02 | 0.30 | 5.14 | 3.17 | 3.19 |
| Two panes (Vector, a corridor) | 0.18 | 0.15 | 2.65 | 2.69 | 2.30 |
| One-layer surfaces in the view, no glass to see | 0.20 | 0.04 | 1.90 | 1.81 | 1.51 |

What is left on London's floor, in microseconds of the GPU: the draws after the water behind the panes 92, the sheets 82 and
the nearest 74, ambient lights 63, light masks 57, reflections 55, copies 54, its fills 53, probes 28, the sun 21, the AO 20, the
fog 14. In Vector's hall the copies are 123: twelve shadow maps out and back. Lighting from the kept map in place of copying it
back would halve that; the lights' stage takes its maps from a table of its own (+2Ch), so it needs a texture of the engine's
there. Haze on both sides of a pane costs about 0.3 ms of the render thread while it is in the view: its emitters are drawn for
each side, and the particles at the panes' pixels once more.

The part of a recording that is read has to begin after its view does: these views rest 4.5 s, and the last 3 s are read. A
recording that samples every second or fourth frame can meet a look in too many of its frames or in none: sample every third.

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

1. **The depth draw** (`Run::Nearest`). The noted surfaces that can show, drawn before the frame's depth-stencil
   (tested, not written; in a frame with a look all of them, without it: what is nearest is the same) into an
   R32_FLOAT target of the layer's own under a MIN blend, each see-through fragment writing its view
   depth (`SV_Position.w`; mode texel 128). The target then holds the least view depth of the glass at
   each pixel. A float's step is 6e-8 of the value: 2.4 micrometres at 40 m, against the depth buffer's
   1.9 mm there.
2. **The layer's draw** (`Run::Sheets`; mode texel 255). The same surfaces into the G-buffer with depth
   function ALWAYS, depth and stencil written. The program keeps a see-through fragment only when its
   view depth is within `2.5e-4 m + 2^-20 of the distance` of the least (the nearest sheet's own plane)
   and its depth is not behind the opaque depth (read from the frame's depth-stencil: the hardware's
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

Which pixels are glass is told by the stencil the sheets wrote, never by the alpha after the decals. The materials with `draw_to_gbuffer` (42 in the game and the packs: 34 multiply, 8 additive)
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
  part of the scene that can show glass, 32 pixels around, on a grid of 4 (`Region`; scaled for the half- and
  quarter-size targets; a shadow map's viewport is left alone; the AO's own fill, which sets no viewport, gets it by
  two hooks). What has no stencil test is thereby kept to it: the AO's half-size passes, the pyramid of the
  smooth reflections, the god rays' apply.
  - Why no value depends on the rectangle. A glass pixel reads three kinds of things. Raw buffers
    (G-buffer, depth, shadow maps): not the run's to confine. Targets made from raw buffers alone
    (the half-size depth and position, the AO before its filter, the reflection's depth pyramid): a
    texel outside the rectangle still holds the opaque frame's value, and that is the value the run
    would make there, unless the texel's own kernel reaches glass. Such a texel matters only if a glass
    pixel reads it, and a glass pixel reads these targets within 5 pixels of itself (the
    stock upsample: 3x3 half-size texels; the temporal mask: 2 pixels): inside the
    32 pixels. Far reads (the reflection's march, the god rays) read the frame's own targets, which
    hold the first frame outside the rectangle in any case.
  - Nothing after the run reads target 8 or the AO's, which it leaves with the glass's.
- **The test a pass lacks.** A pass of the run's lighting whose depth-stencil state tests nothing (the occlusion's
  apply, the reflection mask) is shown the glass's (`tests_nothing`, `Replaced::Glass`): nothing reads what it wrote
  beside the glass.
- **What is drawn on a volume.** The run needs a lamp, a probe, an ambient light, a decal or a surface drawn into the
  albedo only where it can be on the glass: in one of the rooms the parts show from their nearest glass on (`Sight`, five
  half-spaces each), and touching the box of a surface that can show. The probes, ambient lights, decals and those surfaces are walked from
  lists of the scene view, which hold for the run only those (`Narrowed`; whole again, in their order, after); the draws
  before the panes and the room's picture, which are kept to the region, take the forward surfaces and the emitters so
  too, from the eye on. A lamp is left out in the walk itself (`Lamp::reach`, `glass_layer.light` at 0x193504), by a ball
  around everything the lights' stage draws of it. A light draws inside its volume only (its mask and its volume
  geometry), so a pixel outside gets nothing from it.
  The balls are generous where the exe was not read to the end: a point's or sphere's is the corner of
  the cube its six shadow faces make (range x sqrt 3), but a point's whose light falls off by a power of 2 or more ends at
  its range, where a millionth of its light is left (`point_light_accumulator.ps`; London's shadow lamps: 2.1); a spot's assumes its side is at most
  max(1, tan) x range (an upper bound of the tangent), and the capsule and the plane spot are never
  left out. Skipping passes the first-draw byte's logic (continue at 0x193514), and all a light's
  per-frame state is touched inside `render_light`.
- **What another covers.** The probes are drawn in order, each over the ones before by its weight, which is 1 all through
  a box probe's inner box and a round one's inner ball (`environment_probe_lighting.ps`). Where one holds a box of the glass
  whole, nothing of the probes before it is left there, so they are left out for that box (`Seen::covered`). Not with
  `smart_attenuation`, whose weight goes by the normal too, and not a probe without a diffuse part.

### A lamp's shadow maps

The lights' stage draws each lamp's map (a point's six faces, one at a time) into one shared target a size, and lights with
it before the next. So the run had to draw them all again: on London's floor 428 µs of the GPU a frame. Now a map
that lights glass is copied out as the frame draws it (`glass_layer.lamp_map_drawn` 0x190F95, or `_empty` 0x190CDB where there
was nothing to draw) and copied back in the run in place of the draw (`glass_layer.lamp_map` 0x190980), at most 48 a frame; one
more is drawn. What the function leaves for the lighting is two things, and both are kept: the map in the shared target, and
the matrix into it in the stage (+19Ch, which the lighting gives the shader at 0x193F68). With the map alone the glass is lit
through the matrix of whichever lamp came last: the flasks of Vector Laboratory lost the light on them, and nothing else in the
picture showed it. A lamp with static shadows goes the same way: it draws into maps of its own, but the lighting binds the
shared one of their size (0x193FAA..0x193FE1). A point's faces that look past all of the glass are neither kept nor drawn
(`glass_layer.lamp_face` 0x19383D).

## Against the temporal resolve

The frame's opaque part is resolved at the start of slot 13 (patch 451, 0x1AB912), before the sky, the
water, this run, the lenses and everything else. The layer is one unjittered sample a pixel laid over the
resolved frame: nothing of the jitter or the history reaches it, and it reads the depth, position and
motion drawn again without the jitter. The post-process has no resolve after it.

What was drawn with the jitter and is read after the resolve (read from the exe and the installed
programs, 2026-12-22):

| Drawn with the jitter | Read after the resolve by | Now |
| --- | --- | --- |
| depth-stencil, 9 (view depth), 18 (motion) | the run, every later draw | drawn again without it before the resolve (the map's static surfaces by their effects' depth-only technique, renderer-026g.md 10.1) |
| 16, 17 the haze's offsets (slot 3) | 19 the haze's apply | drawn again without it; with glass in view the split draws them itself |
| 31 the light | the water's foam, the 0.11 weathers' rain | resolved by the picture's rule, in its draw, and put back: where the eye's ray meets the water's box before the opaque surface, for the rain everywhere (a frame that draws neither: not made) |
| 15 the parameters' y, the gloss | the water's sun highlight | the same draw, the same rule |
| 0 half-size depth, 8 the sun's mask, 20 to 30 the AO, 4 and 5 the god rays | nothing: the AO, slots 8 to 12, are before it; the particles' half-size depth (58) is made in slot 16 from 9; the post-process clears 4 and 5 before it binds them | - |
| 35, 36, 37, 7, 56 the smooth reflections | the run, at a glass pixel's own texel; the resolve pass's other texels are cleared and weigh 0 | - |

The run clears 31 for the glass's own light and puts the frame's back where a 0.11 weather's rain reads
it (4 bytes a pixel, those maps only).

Emission is drawn before the resolve, by surface: an opaque emitter before a pane is nearer than the
pane, which then fails against the opaque depth; an alpha-tested one emits at its opaque texels alone.
Of the 6,735 materials 125 emit: 105 opaque, 18 alpha-tested and 2 one-layer glass
(`props/light/lamp_lights_glass_light` and its 0.21 port; no model names either). Those two are left out
of the early pass and drawn by slot 15's own call, split at the pane as every draw after the water.

## The draws after the layer

Slots 15 to 21 draw everything after the water: forward surfaces, emission, forward lights, lit and
unlit particles, rain, the heat haze, fog volumes. A pane is in the middle of it, so with glass in view
they are drawn in two parts, split at the pane of each pixel, with the pane laid between them
(`Part` in `glass_layer.rs`):

| Part | What | Before a pane | Behind it | No pane at the pixel |
| --- | --- | --- | --- | --- |
| `RoomDraws` | 15, 16, 17, 18, then 3 (the haze's offsets) | | drawn | drawn |
| `RoomPicture` | the lit particles at full size, then 19, 20, 21, in the region | | drawn | |
| the pane | (C, opacity) blended ONE / INV_SRC_ALPHA over `generic0` | | | |
| `OverDraws` | the frame's 15, 16, 17, 18, in the region | drawn | | |
| `OverPicture` | 3, then the frame's 19, 20, 21 | drawn | | drawn |

- Each program tests its own fragment, first thing: behind is a view depth past the nearest sheet's by
  more than the margin of "The nearest sheet" (so the glass's own emission and a sticker in its plane
  are before it). The part's rule is a texel at slot 122, the pane's depth at 123, its opacity at 124.
  A fragment the part does not keep is discarded; the rest of the program is untouched, so a draw's
  blend does not matter (a multiply is as right as an addition) and nothing is told of it.
- With no glass in the frame nothing is bound (`rule.w` reads 0) and every program writes what it wrote.
- A pixel without a pane has the stock order: 15 to 18, the haze, 20, 21, each once.
- **The first person** is before every pane. Its viewport's depth range ends before the world's begins
  (`foreground_begin` 0x13E083); while one is set the rule for "behind" is the one for "before".
- **The scope lenses** were drawn before the water (slot 13). They are drawn at the start of slot 15
  (`LENSES_AFTER_WATER`, one byte at 0x1ABB02) and are split as the rest. A lens is thereby drawn over
  the water too, and is not in the copy of the frame the water bends.
- `decal_spot_multiply_s` (the Fort's `base_a` and its 0.21 port) darkens the wall's albedo now, as the
  game's 34 other multiply decals do (`dirt-spot-albedo-1.json`, its `draw_to_gbuffer`). It was made for
  the lit frame, so its factor is read as UNORM (`dirt-spot-factor`): renderer-026g.md 9.1.
- A particle that straddles the pane is cut where its own depth passes the pane's, pixel by pixel.

### The stages after the water, twice

Read from the exe, 2026-12-22. Every one can be executed again in a frame.

| Stage | What it keeps from one execute to the next | A second execute |
| --- | --- | --- |
| 3 distortion 0x17B4F0 | nothing; it clears targets 16 and 17 itself (0x17B784), but only when the view has a distortion surface or a particle emitter: else it returns at 0x17B5B7 and they hold the last ones drawn (nothing else in the exe clears them) | replaces the offsets; the patch clears both first. Its materials write stencil 80h where they pass, again at the same pixels |
| 15 forward 0x1AB900 | nothing: the view's list is copied and sorted on the stack | the same draws |
| 16 lights 0x193360 (+225h set) | forward lights: nothing (0x192D10). The lit particles (`accumulate_particle_lighting` 0x1961B0) are added to target 57, which is cleared once a frame, before slot 0, to 0, 0, 0, 1 (the stage's `clear_surfaces` 0x192A30), and not when it executes | would add them twice: every execute after the first gets a target of the patch's at place 57, cleared to the same value |
| 17 rain 0x1ADB00 | nothing: its random numbers start from a constant in its own frame (0x1ADC77) | the same drops |
| 18, 20 particles 0x14C220 | an emitter's LOD at +18Ch is worked out once, when it is -1 (0x1647E8); the vertex and index rings go on (DISCARD at their end, 0x3D7640, 0x3D7730) | the same draws. Slot 20 marks its pixels with stencil 77h; no pixel is marked in the first part, and the two resolves do the same at a pane's |
| 19 distortion's apply 0x1AE3B0 | nothing: generic0 is copied to generic1 at its start | bends what is then in generic0 |
| 21 fog volumes 0x1AEB50 | nothing | would fog twice: each execute draws its side of the pane |
| 22 first person 0x1AF360 | executes 15 and 16 through +8 | not executed again |

### The heat haze

Its offsets are drawn by the same split. Those behind the panes (and those beside them) bend the room
before the pane is there, at the pane's pixels; the pane is laid; those before the panes bend the frame
with it, and pixels without a pane are bent then too, as ever. So nothing behind a pane moves its light,
and nothing behind it is bent by what is before it but through the pane.

The offsets are drawn again only where that needs it. The patch notes what the frame's own stage draws and where that is to
the glass (`Haze`): all of it before the panes, or beside them, and the frame's offsets are right as they are; all behind,
and they bend the room and are then cleared at the glass; some on each side, or one that is among the panes, and each part
is drawn. With no haze in the view its passes are left out.

An offset beside a pane's edge can end on the pane. The apply then asks that texel which side its own
haze is on: before its pane, or no pane, the frame is read; behind it, the room without the pane, kept
before it was bent (`apply_distortion.ps`, `SRP_GLASS_LAYER`). `s_accumulator` is a point sampler, so
the choice is one texel's. A haze that is not at that texel leaves it as the pack `distortion-behind` does.

### The lit particles

Half-size texels cannot hold a pane's edge: one covers four pixels, of which some have the pane and
others do not, or a pane of another depth, and its one sum was made with one answer. Two accumulators
(behind and before) have the same fault, in both. So no half-size texel is used at a pane's pixel.

- At half size, all the lit particles, once, as ever. Only pixels without a pane read it.
- At full size, into a target of the patch's in place 57, what is behind the pane, then (cleared) what
  is before it. A pane's pixel takes its own texel of that, unfiltered. The programs are the same: they
  find a scene pixel from a half-size position by doubling it, so at full size they read half of
  theirs (the rule's second texel says which size is drawn).
- `resolve_particles_mask2.ps` marks no pane's pixel, and both resolves give a pane's pixel its full-size
  texel, whichever of them the stencil sends it to.

Seen through a pane, or before one, a lit particle therefore has full-size detail, and beside it half
that. It is the same light, sampled at the pixel; whether the difference shows is for the eye.

## What it gives up

- **A pane behind a pane** is not drawn where the nearer one covers it (see "Why one sheet").
- **Two hazes in one pixel** are one offset, as in the game (the distortion's target adds them). On one
  side of a pane that is stock; a haze on each side is two offsets now, and beside a pane's edge, where
  there is no pane to part them, one again.
- **A haze between two panes that are at different distances side by side**: an offset that ends on the
  other pane shows the room behind it without it, where the haze is behind it there.
- **The god rays on the sky** are the frame's, not the glass's. `stage_atmosphere` ends with them
  (0x1A5520) and is in the frame twice, slot 10 (the sky) and slot 12 (the fog), and their apply adds
  them to every pixel. So a pixel of sky S has 2G, and every surface G: slot 11 wrote over the first.
  The pane is laid exactly over that: with P its light and T what it lets through,
  `T x (S + 2G) + (1 - T) x (P + G) = T x S + (1 - T) x P + G x (1 + T)`. It is what a pane before a
  brighter sky has: from the sky's own two at T = 1 to a surface's one at T = 0, without a step at either
  end. No rule for the glass can make it one of the two without a seam, at its edge or at the frame
  behind it. The one way to have one amount everywhere is to add the rays once, after the sky and the
  surfaces: skip the apply in slot 10. That changes every sky the players have, with or without glass
  (it loses one G near the sun), so it is the owner's to choose and is not done here.

**Glass under water** would be laid over the water, which is in the kept frame. No map has it: of the
292 projects only levels 01, 03, 04, 05, 06 and 07 (and their 0.11 and 0.21 versions) have both, and in
the first five the lowest glass is above the highest water (the closest: 0.9 m). Level 07 has glass
lower down elsewhere in the map; where its glass is over or beside the water it is 5.2 m above it. Read
from the placed models, 2026-12-22. A map that puts glass in water needs the water split as the haze.

## Video memory

Kept only after the first frame with one-layer glass in the view, at the scene's size, in bytes a pixel:
the room (4), the run's own depth-stencil (4), the lit particles at full size (8), the mask of the haze behind the
panes (1): 17, or 60 MiB at 2560x1440. The nearest's view depth (4) and the glass's light (8) are the resolve's own
scratch targets (`Scratch`, `render_size.rs`: one owner a frame at a time, freed with the last holder); without
anti-aliasing the run makes them. A 0.11 weather's map keeps the light too (4). The look's targets are 2 MiB. Not kept:
the half-size depth, the sun's mask and the AO's targets and histories, which nothing after the water reads. A lamp's kept
shadow map is a texture of that map's size, made when a lamp first lights glass and kept: 4 MiB for the largest (1024 texels a side), 8 of them on London's floor, 192 MiB
if 48 lamp faces of that size ever light glass at once.

## Open

- The repeatable check (the floor shards from 2 to 20 m in small steps: no pixel of
  the glass may change between frames of one pose beyond the picture's noise, against the same poses on
  the release's exe) waits for the machine. It measures change, not which sheet a pixel shows; that
  needs an id in the G-buffer (the baked-occlusion lane's, #4567).
- The gaps above are from meshes of intact fixtures; broken states and loose shards were not read
  (a shard is each triangle with its reversed copy: gap 0).
- The AO's history is not kept: the temporal filter (`ssao_filter_upsample_temporal.ps`) takes it only where
  its mask's y is over 0, and target 22 is one channel (R8, 0x163734), so it never does, at any level or on
  the 0.11 maps; the baked path has no history. A pack that made it work (`ssao-filter@7`, not
  installed) would need the run to put the frame's back.

## What the layer does not draw, and says so

Each is a red console line, once a run of the game, and nothing is drawn in its place (`vostok::console::Fault`):

- a decal with a blend other than the three of `Decal::of`: it is not drawn on the glass;
- a one-layer material on a first-person model, or a surface past the 512th of a frame: its see-through parts;
- the render device refusing the layer's targets: the frame goes on as one without panes.
