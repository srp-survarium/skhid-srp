# Anomaly optics

Six client-side experiments in the [anomaly selector](anomaly-demos.md). Each uses one spherical zone.
Try them on Vector Laboratory by day. Open space shows the geometry best. Low ceilings and a corridor
with windows make the transport easier to read.

| Console command | What to try | Underlying measurement |
|---|---|---|
| `srp_demo orbit` | Stand near a pale wall and look back at the wake. | A light deficit and an excitation field |
| `srp_demo transit` | Watch two surfaces at different angles to the flash. | Path length from source to observer |
| `srp_demo chladni` | Wait two seconds and enter `srp_demo chladni 2`. | Driven pressure, phase and dust density |
| `srp_demo slice` | Circle the crystal in the yard. Step through a face. | A 3D section of a rotating 24-cell |
| `srp_demo radon` | Turn past a bright window and hold still. | Line integrals from different instants |
| `srp_demo fresnel` | Line up two doorways and move sideways. | Complex amplitude at two wavelengths |

`srp_demo next` reaches these after `field`. Pick one directly at any time. With no explicit placement,
the centre is 0.75 radii ahead along the level look direction, 6 m at the default 8 m radius. A steep
look places it above or below you. Repeating the same command moves an automatic zone. Changing just
the strength retains the site. Pin it with `srp_demo here 8` or `srp_demo at x y z 8`.
`srp_demo off` clears the placement and releases the active resources.

## Where each calculation happens

[The selector](../../client-patches/rust/patches/src/demo_zone.rs) owns one active effect. Its existing
render-thread interface provides the scene’s depth, normals, light, finished colour and the zone buffer.
Programs live in [shaders/sm_4_0/demo](../../shaders/sm_4_0/demo/) and their owners in
[demo_zone](../../client-patches/rust/patches/src/demo_zone/). All work uses Shader Model 4 pixel draws.
There are no hardware ray queries, compute dispatches, CPU readbacks or per-map assets for these six.

Orbit, Transit and Chladni use the same zero-output shadow lamp as `dark`. It stays at the zone centre.
The engine rasterizes six depth faces. `probe.h` converts face depth to radial distance. Aim the centre
into air. A missing face is closed. A new location waits a frame for the lamp, so old depth cannot
briefly illuminate the wrong room. The visible volume is star-shaped about the probe. It cannot
represent a second room behind an opaque corner. A narrow or moving occluder can escape this approximation.

These three edit linear light on opaque geometry and on the glass lighting pass. The air contributions
of Orbit and Transit run once after those surfaces. Slice, Radon and Fresnel use the finished picture
before the interface and preserve first-person depth and alpha. Their view of smoke, glass and other
objects without their own depth is limited by the nearest recorded depth. Screen-space sampling cannot
recover a hidden background.

## Orbit

[Chenciner and Montgomery](https://ftp.gwdg.de/pub/misc/EMIS/journals/Annals/152_3/chencine.pdf) describe three equal masses sharing one figure eight.
Start from [Heggie, Fig. 1](https://www.ita.uni-heidelberg.de/research/klessen/people/klessen/lectures/2009-A/CompPhys/heggie2000.pdf#page=2) and integrate the Newtonian accelerations using
velocity Verlet with 24,576 steps per period. Seven position and tangent knots cover a quarter.
`orbit.rs` reflects them by symmetry, interpolates with cubic Hermite polynomials and evaluates
the three positions at offsets of one third of the 8.4 s visual period. The plane stays fixed as you walk.

* **Transport.** `orbit_feed.ps` injects one scalar band per body. The depth cube bounds the free cells.
  A thin layer from the current depth image catches some moving blockers. `orbit_step.ps` redistributes
  each band at 48 Hz. The six axial neighbours count twice, the twelve face diagonals once.
  The update is `source + open × 0.963 × weighted_sum / 24`. This is a reduced, isotropic version of
  [Geist et al., Eqs. 3–6](https://people.computing.clemson.edu/~geist/recent_papers/e_version_111.pdf#page=3). Direction does not persist and some energy is absorbed each step.
* **Wake.** The fourth channel stores excitation. With constant drive E during a tick and loss k = 1.24,
  solve `dc/dt = E(1−c) − kc` exactly by decaying towards `E/(E+k)` with factor `exp(−(E+k)/48)`.
  [Nalbach et al., Eqs. 1–3](https://discovery.ucl.ac.uk/id/eprint/1542080/7/Nalbach_Practical_Capture_Reproduction.pdf#page=3) motivate the saturation. Here lost light drives the state.
  A wall continues emitting after the core departs. A bounded disk term from
  [Yuksel, Eq. 7](https://www.cemyuksel.com/research/pointlightattenuation/pointlightattenuation.pdf#page=2) shapes the loss near each core.
  These sources intentionally remove real light. In [antiradiance](https://www-sop.inria.fr/reves/Basilic/2007/DSDD07/ImplicitVisibilityAndAntiradiance.pdf#page=3) the negative quantity
  instead cancels light propagated through occluders by a visibility approximation.
* **Cores.** `orbit_air.ps` analytically integrates a quartic density over the visible part of each chord.
  The secondary pattern comes from diffraction around three-, five- and seven-lobed opaque stops.
  `orbit_spot.ps` evaluates [Barnett’s nonsingular boundary integral](https://arxiv.org/pdf/2010.05978#page=18), Eq. 22,
  with 224 midpoint samples. Subtract the complex aperture field from unity before taking its squared
  magnitude (Babinet, Eq. 3). Compute one symmetry sector per stop once, in RGB. The result is a static
  angular pattern on each moving body. The stops are artistic and their diffraction scale is fixed.

## Transit

The time coordinate is the excess path over an unobstructed direct flash. In zone radii, for source
S, wall X and eye E, use `|S−X| + |X−E| − |S−E|`. For a bounce insert an intermediate point P and
replace the first leg by `|S−P| + |P−X|`. This keeps the distance from the wall to the eye in the timing.
[Velten et al.](https://graphics.unizar.es/papers/velten_sig13.pdf#page=4) illustrate the difference between the recorded and unwarped event.
One visual pulse spans 2.64 radii at 0.63 radii/s, about 4.19 s. Violet lines mark five previous shutter
positions. Orange is the secondary term. The pulse is deliberately slowed for observation.

`transit_sources.ps` places 32 stable directions on a Fibonacci sphere. From the cube it obtains the
first hit, estimates the normal from the shorter tangents across neighbouring samples, and rejects
discontinuities. The idea comes from [reflective shadow maps](https://users.soe.ucsc.edu/~pang/160/s13/proposal/mijallen/proposal/media/p203-dachsbacher.pdf).
We estimate the returning weight geometrically. No measured reflectance map or second visibility test is
available on the segment from P to X, so a return can leak across an intervening object. Surface shading
uses bounded emitting disks and a temporal kernel inspired by [Jarabo et al., Eq. 7](https://graphics.unizar.es/papers/Jarabo_siga14.pdf#page=4).

Constant sum of distances defines an ellipsoid, as in
[Pediredla et al.](https://imaging.cs.cmu.edu/ellipsoidal_connections/assets/Renderer_AuthorCopy.pdf) and [Wu et al., §3.3](https://cseweb.ucsd.edu/~ravir/dtgr_final.pdf#page=3).
Along a unit view direction d, let r be the source distance, a its projection on d, and b the excess length.
Squaring `|S−E−td| + t = r+b` gives `t = b(2r+b) / (2(r+b−a))`.
`transit_air.ps` evaluates the two limits of the shutter, clips to the sphere and scene depth, and
samples once near the midpoint. This avoids marching through the volume.

## Chladni

`chladni_room.ps` defines two offset drivers, reflective walls and a lossy outer shell. Inspired by
[Webb and Bilbao, Eq. 8](https://www.pure.ed.ac.uk/ws/files/12456157/Computer_Room_Acoustics_Using_3D_FDTD.pdf#page=3), the pressure stencil in `chladni_step.ps` is

```text
laplacian = sum(connected neighbours) − number_connected × p
p_next    = (2p + 0.30 × laplacian + drive − (1−damping) × p_previous) / (1+damping)
```

The square of the Courant number is 0.30, below the 3D rectilinear limit of 1/3.
The driver sweeps slowly over 1,152 ticks. Its centre frequency is
`0.459 + 0.081 × clamp(strength−1, −1, 1)` radians per tick. The step rate is 96 Hz.
The clock lives in an unused corner texel. Changing strength retunes the same room and leaves its history in place.

Two pressure samples and the known phase advance yield an estimate of amplitude squared. For a sinusoid
the orthogonal component is `(p_previous − p cos ω)/sin ω`. This distinguishes an instantaneous zero
from persistent silence. Low-pass the component in phase with the driver for the visible nodal lines.
Exchange powder across each open face, faster out of loud cells and down the amplitude gradient,
following the drift and diffusion in [Arango and Reyes, Eq. 1.1](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/B834E2C39426B19BA7D9257772D94CB1/S0013091515000139a.pdf/stochastic_models_for_chladni_figures.pdf#page=2).
Each exchange has an equal opposite sign in its neighbour and a cell can give up at most 92% per tick.

The visible gold line follows a signed zero crossing. Deposits follow the slower density. The model
extends the plate metaphor to a driven room. It simulates neither elastic bending of the floor nor audio.
Density is conserved in a fixed room. Newly opened cells are seeded, and a closing boundary can remove dust.

Both room effects use `lattice.rs` to alternate two independent state targets and a feed. The 40³
grid is a 1600 × 40 texture of horizontal Z slices. Volumes advance once per opaque frame and the glass
pass sees the result. A stall costs at most four ticks. A backwards clock, a gap of at least half a
second, or a relocated zone clears the history. At low frame rates this trades simulation speed for bounded work.

## Slice

Select a 3D section of the [24-cell](https://mathworld.wolfram.com/24-Cell.html), defined by the 24 inequalities
`±qᵢ ±qⱼ ≤ 1` for the six coordinate pairs. The sum of the two largest absolute coordinates is at
most one. A point starts in a plane at `w = 0.61 sin(0.49 t)`. Rotate in XY, ZW, XW and YZ, so even
a motionless viewer sees a changing solid. The scale is 0.36 zone radii.

`slice.ps` transforms the eye and view direction into this frame and clips the visible line against
twelve pairs of parallel planes. A separate mesh is unnecessary. The active inequality supplies a
face normal, and the gap between the second and third absolute components measures edge proximity.
Cyan is the entrance, amber the exit or a contact with scene geometry. Separation of the endpoints
controls the thickness tint and a bounded, depth-checked RGB offset.

[D’Zmura et al., Fig. 4](https://sites.socsci.uci.edu/~mdzmura/pubs/DZmuraColantoniSeyranian2000Visualization.pdf#page=3) and [Cavallo, §3.1](https://arxiv.org/pdf/2103.14627#page=3)
explain the geometric distinction between a section and projection. The clipping is geometric.
Refraction of an already-rendered image is an approximation.

## Radon

1. **Acquire.** A rolling 512 × 64 parallel-beam detector measures luminance relative to a neutral
   pedestal and red minus blue. `radon_scan.ps` integrates 512 positions per line, clipped to
   the depth mask. A half-turn takes `1.45 × clamp(strength, 0.2, 3)` seconds. Time, angle
   and the camera can disagree. Only new directions replace rows in the persistent histories.
2. **Check the measurements.** [Lesaint, Theorem 8 and Fig. 14](https://cami-labex.fr/wp-content/uploads/sites/5/2018/07/JeromeLesaint-compressed.pdf#page=45) and
   [Clackdoyle et al., §II.A](https://www.creatis.insa-lyon.fr/~srit/biblio/clackdoyle2016.pdf) give the Helgason–Ludwig conditions.
   Integrating a still picture along every parallel line and then summing the lines must give the
   same total at every angle. Their first moment must be `u cos θ + v sin θ`.
   `radon_moments.ps` integrates both before filtering. The uniform half-circle makes the two
   columns orthogonal with squared norm 32. `radon_consistency.ps` fits the constant and sinusoid
   in one pass over the rows and computes both RMS residuals in a second pass. This is a one-pixel draw.
3. **Choose bandwidth.** `radon_filter.ps` applies the exact unit-pitch discrete ramp from
   [Kak and Slaney, Eq. 61](https://engineering.purdue.edu/~malcolm/pct/CTI_Ch03.pdf#page=24). The centre is 1/4, odd offsets give
   `−1/(πk)²` and every other tap is zero. Retain the sharp result. With just 64 angles
   there is considerable angular aliasing. [Faridani, §5](https://sites.science.oregonstate.edu/~faridani/preprints/AFsampct.pdf#page=12) explains the sampling
   constraint and [Fessler, §4.3.9](https://web.eecs.umich.edu/~fessler/book/c-tomo-prop.pdf#page=13) describes apodizing the ramp.
   Our window blends this sharp filter with its convolution by the normalized 12th row of
   Pascal’s triangle, with frequency response `cos(πf)^12`. The sharp fraction increases
   from 0.16 to 1 as `length(rms0, 2.5 × rms1)` crosses 0.00034 to 0.00185.
   `radon_window.ps` writes every angle using the new bandwidth, reusing the raw lines target.
4. **Backproject.** `radon_back.ps` samples the detector at each projected coordinate with
   linear interpolation and multiplies the sum by π/64. A copper-to-blue contribution marks age.
   `radon.ps` puts the result back through the visible depth mask. The reconstruction is at most
   256 pixels high. It stays softer than an ordinary image even after a complete sweep.

Only the first two moments are checked. Some motion preserves both. Exposure, particles and foreground
occlusion can trigger a response with the camera still. The measurement tests consistency, without
using a view-speed heuristic. Movement within a zone retains old directions. Relocation, resize or a
time jump longer than a sweep replaces all directions together.

## Fresnel

`fresnel_plate.ps` makes a virtual plate from the visible chord and luminance. Two complex fields
occupy RG and BA. Outside the zone both are the plane wave 1 + 0i. The X and Y passes apply the
separable factors of `exp(iπ(x²+y²)/(λz))`, with λz of 95.04 and 72 work texels squared.
Each factor has 49 taps, tapered at the ends. Divide by the complex tap sum so a uniform wave
survives unchanged. Squaring between axes would destroy destructive interference.

[Scandolo et al., Eq. 4 and §4.5](https://cg.skku.edu/pub/papers/2018-scandolo-egsr-qft-crc.pdf#page=3) give the near-field model. We use a
dense local stencil over a dynamic image. For each wavelength form intensities `|U|²` and
`|U − 1 + 0.75i|²`. The latter shifts the background by a quarter-turn, borrowing the reference
principle in [Ji et al., Fig. 2](https://creol.ucf.edu/kik/wp-content/uploads/sites/86/2025/10/2022-ji-ncomm.pdf#page=2). Combine them in false colour.
Finite support, a single depth layer, display-space luminance and invented optical distances
make this a visual instrument with no calibrated physical scale.

## Resources and verification

| Effect | Additional persistent textures while selected | Main work |
|---|---|---|
| Orbit | Three 40³ RGBA16F grids and a 256 × 192 RGBA16F table | 18 neighbours per active cell, bounded chord integrals, one initial table draw |
| Transit | 32 × 2 RGBA16F | Up to 32 wall contributions per visible receiver, two air crossings |
| Chladni | Two 40³ RGBA32F grids and a 40³ RG16F room | Six exchanges per cell per tick |
| Slice | None | One analytic clipping draw |
| Radon | 512 × 64 RG32F and RG16F, 64 × 1 RG32F, 1 × 1 RG16F and one RGBA16F image | New projections and ramp rows, 64 reads per reconstructed pixel |
| Fresnel | Two RGBA16F images at most 360 pixels high | Two 49-tap complex passes |

These counts exclude the common picture copy and engine shadow maps. The executable contains its
compiled shader bytes. The local branch raises the executable arena limit by 64 KiB to fit them.
Use `srp-026g/shaders/demo.sh build` after source changes and `srp-026g/shaders/demo.sh check`
to compare the bytecode. The relevant project checks are `tools/check demo-zone` and
`tools/check patches-crate`.

The combined client was exercised with a fixed-camera replay of Vector Laboratory by day, including
a camera cut during a scan, a live retune and switching off. In a separate Direct3D shader test,
half-precision powder had lost about a tenth of its mass after 330 ticks. With 32-bit state the mean
density remained 1.000000 at 2,400 ticks in the same fixed room. No live match or frame-rate
benchmark was run.
