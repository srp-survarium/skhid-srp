# The glass layer (#4569)

See-through glass as a second deferred layer: the frame is drawn and lit without it, then its texels
are drawn into the G-buffer on every row, the lighting stages run a second time over those pixels, and
the result is laid over the first frame by the glass's opacity. It replaces the one-layer stipple
(`use_olta`, renderer-026g.md 9.3) and the forward glass of #4409, #4437 and #4558.

The rule it is built to (the owner, 2026-12-22): a pass has everything it needs to draw properly, or it
is not there. A glass texel gets what an opaque surface at its place gets, from the same stage code:
decals, the rain's wetness, AO, every probe, ambient light and lamp with its shadow, the sun with its
mask, the composition with its reflections, the fog. No pass guesses which rows are glass.

Status, 2026-12-22: the opaque frame's split (pack `glass-layer@1`), the layer run (exe patch 447,
`rust/patches/src/glass_layer.rs` and `vostok/glass_layer.rs`) and the composite are built; one headless
load of Vector Laboratory drew its floor glass without a crash. Not built: the two parts under "What the
run alone does not cover", and the removal of the forward glass and of the stipple's rules in other
passes. Not played, not measured.

## Why not the two earlier ways

- **The stipple** keeps the glass on odd rows and what is behind it on even rows. Half of each layer's
  rows are never drawn, and every pass that reads a pixel with its neighbours or by its depth mixes the
  two (9.3, "The rows in every other pass").
- **Forward glass** has real depth for the other passes but lacks inputs of its own: no AO, no
  reflections, no decals, no shadows of the lamps, no box, capsule, sphere or plane-spot lights, one
  probe a surface unless patch 445 feeds the list, another sun filter, no contact shadows, and no
  shadow cast (a forward material has no shadow effect: the caster test at 0x1751CF).

## What a stage does when it is executed twice in a frame

Read from the exe and the patches, 2026-12-22. `renderer::execute_stages` (0x13BCA0) calls each stage as
`ecx = stage; call [vtable+4]` with no arguments and keeps nothing that stops a second call. Every
clear happens once a frame before slot 0 (`perform_surfaces_clearing` 0x13C660: targets 31, 34, 7, 57,
55, 56, the depth-stencil, then each stage's `clear_surfaces`); no stage clears what it accumulates.

| Stage | A second execute meets | The layer run |
| --- | --- | --- |
| 1 G-buffer | `render_models` 0x1773C0 draws any list and binds no target; target 9 is a copy of the hardware depth made after the geometry (0x177CD7); geometry writes stencil 0x81 (grass 0x82) | draws the glass list through it and repeats the copy |
| 2 decals | material decals test stencil = 0x81, texture decals stencil != 0 (0x179888..0x1798D3); neither marks a pixel as done | with the stencil 0 off the glass they touch the glass alone |
| 4 pre-rain | advances the rain's phase (stage+34h, +38h) and redraws its shadow map every execute | phase kept, map not redrawn |
| 5 AO | `prev_view` (static 0xA2B38F0) is rewritten at the end of every execute; history by copy (23, 25, 27, 30); the half-size passes bind no depth-stencil; target 0 is read later by the particle resolve | its own `prev_view` and history; target 0 restored |
| 6 ambient, 7 lights | targets 31, 34, 7, 32, 33 are cleared only at frame start; every shadow map that is not a kept face is rendered again; light+2A8h (first draw) is cleared after the first walk (0x19351F) | the five cleared; the maps redrawn (the cost); the byte cleared in the last run |
| 9 sun mask | no state; its cuboids replaced the stencil by the cascade's 1, 2, 4, 8 wherever a surface is in front of their far faces, whatever it held (func ALWAYS, 0x1D1BE1) | func LESS, one byte (`SUN_MASK_DRAWN_ONLY`): a cuboid marks only where the stencil is above its number, so geometry (81h, 82h) and a farther cascade's mark as before, and nothing where it is 0 |
| 11 composition | no clear, no state; writes where stencil != 0; its reflection arm overwrites the low stencil nibble; smooth reflections' latch wants slot 6's mask first | slot 6 precedes it in the run, the latch repeats |
| 12 fog, god rays | the fog blends; the rays add over the whole screen | both on the layer's own frame, read at glass pixels only |
| 10 sky, 13 forward sky, 14 water | would put the sun and moon over geometry and the water twice | not run again: the first layer's |

The composition's reflection arm marks its pixels with func ALWAYS too (`ssr_stencil_mask`, 0x1D2FD9):
in the layer run it traces again for every reflective pixel of the view and adds into `generic0` there.
That costs time and changes no pixel of the result (the composite takes the kept frame off the glass, and
the trace itself read `generic0` before the add); confining it is left for when it is measured.

A scissor cannot keep a stage to a region: every fill and every shadow map sets the rectangle with its
viewport (`backend::set_viewports` 0x11C080). The stencil can: with the stencil cleared to 0 and the
glass texels writing 0x81, the stages' own tests (decals = 0x81, pre-rain and the AO's filter != 0, the
light and probe masks above 0x80) draw at glass pixels alone.

## The frame with glass in view

1. **The opaque frame.** Every one-layer G-buffer program has two modes, chosen by a texture the patch
   binds at slot 125 (`glass-layer@1`; an unbound slot reads 0). Mode 0, the opaque pass: its
   see-through texels (opacity 0.025 to 0.975) are dropped on every row, its opaque texels are ordinary
   surfaces with albedo alpha 1. The materials are untouched: shadow casting is as it was.
2. **The layer run**, after the water (`glass_layer.stage_done`, slot 14), only when the G-buffer pass
   drew a one-layer surface (`glass_layer.surface` in `render_models`, reached for a material record
   with `use_olta`, +0Bh, alone): keep `generic0`; save what later stages of the first layer still
   read (the depth-stencil, target 9, targets 0 and 8, and the AO's history where its path is
   temporal); clear the stencil, the accumulators (31, 34, 7 and the AO's, the ambient's and the sun
   mask's own clears); draw the noted surfaces through `render_models` with the mode texture at slot
   125 into the G-buffer, which still holds the first layer everywhere else, so the AO has real
   surroundings, and copy the depth into target 9 as the stage does; execute slots 2, 4, 5, 6, 7, 9,
   11, 12; lay `generic0` over the kept frame by the opacity in albedo alpha, through the resolve's
   effect, whose program is now the composite (`shaders/sm_4_0/glass_composite.ps`; the kept frame at
   slot 125) into `generic1` and back; restore. Slot 19's own resolve is a plain copy of the frame
   into `generic1` for the distortion (`glass_layer.resolve`).
3. **Everything after** (forward, particles, post) sees the first layer in the depth image and target 9:
   a real surface a pixel on every row. The glass's own depth and opacity stay in the layer's targets
   for the per-pixel class (#4579). The next frame's hi-Z reads the first layer: glass hides nothing.

With no one-layer surface in the list nothing runs and nothing is allocated.

## What the run alone does not cover

- **Other see-through things against the glass.** A particle behind a pane belongs under it, one in
  front over it. Exact: slots 13 to 21 drawn in two parts at a glass pixel, split by a per-fragment test
  against the pane's view depth. Until that exists they are drawn once, after the pane, against the
  room's depth: right in front of a pane, undimmed behind one.
- **More than one sheet a pixel.** The run shades the nearest see-through sheet; one behind it gets
  nothing where it is covered (as the stipple: one layer). Exact: K runs, front to back, accumulated.
  K is each map's proven worst case.

The layer is not finished, and does not ship, before both.

## Video memory

Kept only while a map with one-layer glass is loaded, made at the first frame with glass in view:
the kept frame (4 bytes a scene pixel), the saved depth-stencil (4), target 9 (4), targets 0 and 8 (3):
15 bytes a pixel, 55 MiB at 2560x1440, 86 MiB at 125 %. The G-buffer is not copied: no stage after
the water reads normal, albedo or parameters of the first layer. The AO's history has a second set
(about 7 bytes) only where the AO's path is temporal. With the temporal resolve moved before the layers
(#4532) the unjittered depth and position are that lane's targets and are read, not copied: 7 bytes.
Patch 433's two layer targets (16 bytes a pixel) go with the forward glass.
