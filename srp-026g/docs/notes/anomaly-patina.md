# Patina

Nine local experiments for patch 900 in `demo/anomaly-patina`. Seven change how surfaces respond to
light or to their neighbours. Orbit and Chladni keep their transport and now respond to the same material
measurements. The earlier [Optics](anomaly-optics.md) branch still has Transit, Slice, Radon and Fresnel.

Start by aiming along a room, with open space about six metres ahead. Enter one name from the
[selector](anomaly-demos.md). The default radius is 8 m. Aim again and repeat the command to move an
automatic zone. A change of strength retains the site. Pin it with `srp_demo here 8` or
`srp_demo at x y z 8`. `srp_demo off` clears the placement and releases the active effect.
The server has no part in this. No changes to models, maps, material files or bakes are needed.

## Where the material comes from

The [selector](../../client-patches/rust/patches/src/demo_zone.rs) passes the visible layer’s normal,
linear paint and surface parameters to Shader Model 4 pixel programs in
[demo](../../shaders/sm_4_0/demo/). `matter.h` reads them at t10–12. They carry the Fresnel value,
smoothness, translucency and specular intensity. The material group at t13–14 is categorical.

* With the surface bake active, the existing G-buffer record identifies the triangle’s chart. At load
  time we remember the interval of charts per material surface. When a model is resolved, its authored
  material path classifies the charts. A byte per chart lives beside the bake, uploaded on demand to a
  4096-wide R8_UINT texture. The original occlusion records and files keep their formats.
* Without baked records, the same fourth G-buffer output and triangle window carry a group plus one
  directly. This path is active only if one of the nine effects needs it. Windows and the draw cache
  are discarded on a change of owner. If a necessary input is unavailable the shader uses a plain
  surface. A zero record on a populated target is different. The engine draws grass and deferred
  particles outside the model windows, so those two share a group.
* The [classifier](../../client-patches/rust/patches/src/vostok/baked_surface/materials.rs) matches
  complete words such as `bark`, `leaves` and `steel`. An unfamiliar asset stays generic. A person uses
  the existing mover records or skeleton test. This covers the outfit with the same tag as the body.
  A separate lighting pass identifies see-through panes independently of the object behind them.
  First-person depth and sky pixels are skipped.

[Wang et al.](https://graphics.cs.yale.edu/sites/default/files/leaf2005.pdf#page=3) separate reflected from transmitted light on a blade.
We use its painted transmission to weight backlighting. A grazing half vector brightens clothing with
the sine-power distribution of [Estevez and Kulla](https://fpsunflower.github.io/ckulla/data/s2017_pbs_imageworks_sheen.pdf#page=1). Timber borrows the cone of
subsurface reflection of [Marschner et al.](https://www.cs.cornell.edu/~srm/publications/SG05-wood.pdf#page=5). Image derivatives lift an albedo contour to
a tangent on the triangle. It approximates the fibre axis. Flat paint and discontinuous depth suppress
this estimate. There are no measured indices or fibre scans of the game assets.

## A surface around the light

[Patina](../../client-patches/rust/patches/src/demo_zone/patina.rs) uses the engine’s unlit shadow
lamp. Rasterisation gives six depth faces. `skin.ps` resamples the first intersection in each direction
onto a 384 × 384 square using the signed octahedral map of [Cigolle et al.](https://jcgt.org/published/0003/02/01/paper-lowres.pdf#page=13). A cell stores distance
in zone radii, material, diffuse response and available light. To fill in the last three, project the
hit into the current camera and compare its expected view depth against the actual one. The last
observation can survive a turn. A moved surface, a person or a new placement loses the old observation.
An unseen surface starts with a neutral response.

Neighbour steps across an outer edge turn through 180°. Across a corner they turn twice. `skin.h`
checks proximity using the mean of the two radii, so a link conducts the same way at either end.
The lookup back into the image tests all four taps separately against the receiver depth. Thin
geometry may lie in front of the opaque hit. A solid surface behind it may not receive the field.

The coordinates are angular. Growth is faster in metres at larger distances, and the same cell covers
more ground on a grazing wall. A second room hidden behind the first surface has no cell. Narrow
gaps, motion and silhouettes can leave holes or leaks. Aim the centre into air. The shadow maps are
256 texels per face. These seven use no ray queries or ray marching.

## Wick

Use `srp_demo wick` between windows and plaster. A wave reaches a frame, divides and wets the sill.
`wick_step.ps` integrates a [Barkley excitable medium](https://arxiv.org/pdf/0902.3891#page=1) at 96 ticks per second. Diffusion uses
a nine-point stencil with axial weight 4 and diagonal weight 1. Each bond uses the smaller permeability
of its two materials. The reaction has a fast activation, a recovery that raises the next threshold
and a third slow stain. A partly inhibited site can launch an open wave with curling ends. Live tissue
provides extra sites. The rim darkens the substrate and deposits a warm mark behind it.

## Etch

Use `srp_demo etch` on crates or a steel window surround. A conducting channel clamps potential to
zero. A free site relaxes once per tick, with a supply that recharges faster away from active tips.
It can attach to a neighbour according to the sixth power of its potential, local conductance,
direction and available space. This parallel, finite-step adaptation of [Laplacian growth](https://faculty.cc.gatech.edu/~turk/bio_sim/articles/laplacian_growth.pdf#page=4) allows several tips to grow in one tick.

The tree in `etch_step.ps` keeps a parent direction, path length and age. Each terminal sends pulses
back to its ancestors one link per tick. Junctions sum the returning current up to a finite capacity.
The fractional part of the parent code stores this signal in the same half float. `etch.ps`
reconstructs the line from two jittered endpoints, puts more light and width into conducting junctions
and leaves a cooler trace. [Kim and Lin](https://www.cs.jhu.edu/~misha/ReadingSeminar/Papers/Kim04.pdf#page=4) separate main and side channels by a tree
traversal. Our returning pulses use local exchanges. The response and timescale are artistic.

Both Wick and Etch return light to nearby surfaces. `hotspots.ps` and `hotspots_reduce.ps`
integrate projected flux with the octahedral solid angle and reduce the field to at most 144 effective
sources. `spill.ps` gathers them at 128 × 128. Each has finite angular extent, following the motivation
of [virtual spherical lights](https://www.miloshasan.net/VirtualSphericalLights/SIGAsia09VSL.pdf#page=3). One depth test at the midpoint rejects some blocked connections.
Thin walls can leak. The gather has two spectral groups and a short range.

## Pollen

Place `srp_demo pollen` between an opening and a wall. Seven angular samples through a slowly tilting
aperture measure light on the other side of the probe. An opening exposes the wall, a body can cut
the image and a leaf can become a weaker source. The local second moment reveals the edges of the
stencil. A slow exposure and a material stain lag the fresh image. The opposite room can change the
appearance of the visible one.

[Jung et al.](https://jo.dreggn.org/home/2018_fluorescence.pdf#page=3) factor a diffuse fluorescent response into excitation and emission. Pollen absorbs
one band and re-emits into others. The pump is inferred from visible light. On living surfaces the
initial emission peak and the blue-green veins against red tissue follow [Lichtenthaler, Fig. 6 and pp. 3–4](https://www.jkip.kit.edu/molbio/download/492%20Lichtenthaler%20HK.%2C%20Fluorescence%20Imaging%2C%20Photosynthetica%2059%20%28SI%29%2C%204-20%2C%202021.%20Phs_002674_fin-0002.pdf#page=6). Pigment contrast, transmission and the visible texture supply an estimate of
the ribs. The shorter red band is reabsorbed more readily, as in [FluorMODgui, Figs. 6–7](https://www.yorku.ca/jrmiller/Papers/06Zarco_CG_flurmod_gui.pdf#page=10). The far red is mapped to a visible wine colour. The response is exaggerated and accelerated.
A thin surface over open sky can measure its opposite side directly but lacks a history of its own.
The edge of the zone can appear as an opening.

## Strain

Find a row of intact panes and enter `srp_demo strain`. `strain_loads.ps` searches for a support in
each of 24 patches of solid angle. Project softened directional stresses onto a local tangent frame.
Sum the pairs `(σxx − σyy, 2τxy)` before taking their length. Hydrostatic pressure disappears and two
loads can cancel each other.

A second field comes from the actual shape of the material in view. `strain_sheet.ps` averages
coverage over 4 × 4 pixels. Separable [Gaussian derivatives](https://people.csail.mit.edu/billf/papers/steerpaper91FreemanAdelson.pdf#page=4) give the Hessian of this potential.
The discrete second moment is subtracted so that a constant patch creates no stress. Use the
[Airy stress function](https://thinkshell.fr/wp-content/uploads/2019/10/AAG2020_04_Chiang.pdf#page=3) without body forces, `(Fyy, Fxx, −Fxy)`, and rotate the deviator by
twice the angle into the tangent frame. It adds to the forces from the room. A hole in a window
changes the calculation at the surrounding glass.

The principal gap sets the optical path difference. A [polariscope](https://www.michael-bussler.de/media/2013/09/bussler2015photoelasticity.pdf#page=4) produces the
sine-squared interference law with three finite spectral bands and a rotating analyser. On a
transparent pane we know the normal and depth only while the glass layer is being lit. Save an
RGBA8 filter then, apply it in `strain_filter.ps` after the layer has composited both reflection and
transmission, before the draws in front of it. The game’s own premultiplied glass target masks out
holes. Dilution near normal incidence and greater contrast near the Brewster angle borrow from the
[visibility of tempering stress](https://gpd.fi/wp-content/uploads/2022/12/GPD2021_Steffen_Dix-Research-Development-The-relation-between-measurement-and-visibility-of-anisotropy-effects-in-tempered-glass.-A-case-study..pdf#page=3). The imposed loads and scalar potential make a visual
stress field. No structural result follows from it. The edge contribution is view dependent.

## Dew

`srp_demo dew` makes water collect against gravity. A turning force sends a film over matched
neighbours. Every bond returns exactly what it removes before rounding, overflow and local sources
and sinks. The film and the water held in pores change the diffuse response, coverage and drop size.
The glory is strongest when the directions from the drop to the eye and to the light coincide.

* [Wiscombe](https://web.gps.caltech.edu/~vijay/Papers/Aerosol/MieAlgorithmPaper.pdf#page=1) supplies the recurrence for the optical solution of isolated water spheres.
  [dew_table.py](../../shaders/sm_4_0/demo/dew_table.py) uses a downward logarithmic derivative, a
  series of complex partial waves and the two polarisation amplitudes. Each of 16 rows integrates
  seven nearby radii and 81 wavelengths between 380 and 780 nm with cross-section weighting. It uses
  [IAPWS dispersion](https://iapws.org/documents/release/Rindex.download#page=3) and the [analytic colour matching functions](https://jcgt.org/published/0002/02/01/paper.pdf#page=4). The generator verifies
  integrated energy, extinction, the Rayleigh limit and a known refractive index. Run it with Python
  and NumPy, passing an output path, and compare the bytes with `demo_zone/dew.rgba`.
* The 320 columns concentrate samples near both ends of the scattering angle. RGB stores log
  radiance and A stores a signed polarisation fraction. [Laven](https://www.philiplaven.com/Publications/AO-42-03-p436.pdf#page=6) explains the size dependence.
  A substrate masks much of the forward peak. The shader adds a canopy opposition peak and
  approximates the probability of at least one glint by a [binomial count](https://arxiv.org/pdf/2306.05051#page=3). Two world
  scales and tetrahedral interpolation reduce popping. Real droplets flatten against their substrate,
  and game lighting has no polarisation measurement.

## Grain and Rill

`structure.ps` measures local changes of paint, normals and depth over 2 × 2 pixels. Smooth the
[structure tensor](https://www.kyprianidis.com/p/pg2009/jkyprian-pg2009.pdf#page=4) with a depth-aware kernel before extracting a line. Store the negative
double-angle vector `−(E − G, 2F)/(E + G + ε)`. Its length gives the confidence. Reversing the
gradient at a ridge preserves the line. This measurement is repeated for the glass layer.

* `srp_demo grain` uses that axis to orient three neighbouring rectangular cuts. `grain.ps` sums
  their complex amplitudes before squaring, adapting [Werner et al., Eqs. 21–23](https://arxiv.org/pdf/1705.06086#page=7). Finite
  widths, offsets and depths select different bands as the light turns. There are two wavelengths
  per displayed channel. The microscopic profiles are invented and follow the real macroscopic grain.
* `srp_demo rill` follows the line both ways through noise fixed in world coordinates. A phase-shifted
  Hann window animates the [line integral convolution](https://cgl.ethz.ch/teaching/scivis_common/Literature/CabralLeedom93.pdf#page=5). A direction reversal makes the weighting
  symmetric. Foreground depth terminates the path. Fibres and garment folds carry stronger streaks
  than plain walls. Small contours can disappear at half resolution and the measured line depends
  on the view.

## Orbit and Chladni

The [earlier notes](anomaly-optics.md) describe their pressure and transport grids. The new
`orbit.ps` weighs the wake by the receiving material, with a warmer trunk, transmitted light on
leaves and a weak response on clothing. `chladni.ps` lets dust catch in porous timber and replaces
powder on glass with coloured retardation. Retune in place with `srp_demo chladni 2`.

## Cost and verification

All seven use two RGBA16F surface maps totalling 2.25 MiB. The four evolving effects use another pair
of the same size. Wick and Etch run at 96 Hz, Pollen at 36 and Dew at 48. A slow frame executes at
most four steps. Sources use the accumulated tick count. A discontinuous clock resets the history.
The glass pass never advances the simulation twice. Wick and Etch also allocate three small light
textures. Grain and Rill need two half-resolution RGBA16F images. Strain needs two quarter-resolution
images, a 24 × 2 table and, for panes, a full-sized RGBA8 filter. Different opaque and glass
resolutions can require a second pair of temporary images. These sizes exclude the common copy of
the light, the engine’s depth cube and the material records.

For these nine alone, a fixed-camera capture burst advances the demo’s local clock by its requested
sample interval. File compression and disk time cannot advance the wave. It changes neither match
time nor ordinary rendering. Use the existing capture script’s static poses with zero walk, turn
and strafe. A 32 Hz burst fits three updates at 96 Hz.

The executable carries the bytecode. This local branch increases the Optics layout limit from
`0x5d0000` to `0x5f0000`. Use `srp-026g/shaders/demo.sh build` after changing the programs and
`srp-026g/shaders/demo.sh check` to compare them. Focused checks are `tools/check patches-crate`,
`tools/check demo-zone` and `tools/check ao-contact`. The latter two use the project’s offline
test harness. There is no benchmark or live-match claim here.
