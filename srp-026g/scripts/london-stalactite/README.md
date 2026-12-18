# The Gherkin garage

The two London ports share the basement below the tower. The edit runs after
the mode copies. It changes the garage, both approaches and one lift shaft.
Outdoor weather, sky and exposure are unchanged. The earlier tube lights and
barrel fires are out. Only game devices retain their status lights.

[The water line](DESIGN.md) describes the old survivor base, its quarantine
and the stone that formed after everyone died. It includes a guide to all
thirteen vehicles, the six people, the two lift doors with visible changes
and the books and caves behind the design.

## Play

Look for translucent edges around a gap in the stone. The native search
object appears when an artifact is present. Aim at it and hold Use for
six seconds. A line of sight to the volume matters, especially over a bonnet.
These are the search volume centres in world coordinates, in metres.
The last column estimates the shortest walk from either ramp mouth to the
specified search stance. It includes the detour around physical cover.

| Container | Artifact | Host | X | Y | Z | Walk |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 3 | Sponge | Resting figure on the west bank | −23.329 | 1.158 | 10.672 | 1.7 m |
| 1 | Sponge | West elbow, fluted column | −14.940 | 1.520 | 5.580 | 14.4 m |
| 2 | Sponge | East car bonnet, beside the oxygen cylinder | 13.427 | 1.662 | −7.972 | 15.7 m |
| 4 | Onyx | East pillar, broken curtain | 12.150 | 1.520 | 1.980 | 19.0 m |
| 6 | Onyx | Ribs of the sleeper in the ward | −4.620 | 1.094 | −12.218 | 33.7 m |
| 5 | Onyx | South car boot, along the bank | −8.347 | 1.695 | −15.647 | 35.9 m |

The three brightest pendants mark the high-dose centres. The crossing
is at (5.70, −8.80), pillar at (10.75, 1.00) and elbow at (−16.00, 4.30).
The respective outer radii are 3.55, 2.85 and 3.35 metres.

The first core keeps the two original School radiation zones and their
hit curves, with a 1.05 m inner radius at each of the three centres.
The second owns the aisles and the field covering the whole basement.
Boxes in the same zone overlap without multiplying the dose. The cellar
volumes extend from Y 0.35 to 3.65, under the street. Only the background
zone applies a radiation screen effect. It uses a local copy of the School
warning with the original Geiger track and much less grain, colour grading
and blur. Overlapping doses must never start multiple copies of the filter.

Before protection the background adds 0.8 percentage points of infection
per second. The aisles add another 2.2 points, with the original School
curves on top around the deposits. The ramps, Free for All starts, central
objective and the six bodies are in the weaker field. No pocket is safe.

The same background zone owns a separate cylinder at the cracked west
lift on the second floor. Its centre sits 60 cm out from the slit, with
an 82 cm radius and a height of 2.20 m. A five-second pause here costs
four points of infection before protection. The Geiger track plays here
too. There is no connecting volume through the street or the other stops.

Each core can place one artifact at a time in one of its three pockets,
with five of each kind available per match. The Sponge clock starts at
70 seconds and the Onyx clock at 150. Each repeats at 160 second intervals.
The engine varies each delay by up to 30 seconds. A search takes 6 seconds
and has an 80 second cooldown. The existing containerless Keeper pool
is separate. The game and server must both understand an unarmed Sponge
in a search container. Use the executable and server from this tree.

## Authoring

* `garage.py` gives the shared coordinate frame. `field.py` defines the
  radiation and the native search volumes. `reliquary.py` keeps each volume,
  its tested approach, its supporting surface and the sculpted opening together.
* `make_pack.py` builds near and distant calcite meshes. The six small
  artifact pockets retain their near shape at every distance. `vault.py`
  and `canopy.py` form the ceiling. `thresholds.py` fits the two broken ramps.
  `relief.py` follows a separate elevation survey for each exposed slab.
  The light at each opening comes from a wet joint in the hanging fins.
  `drapery.py` uses the supports measured in `colonies.py` and `walls.py`.
  `escarpment.py` carries a broken waterline from the east bank to the
  amber pocket. Pale chalk and dark sinter meet on a single measured
  crest. `skirt.py` follows the sand into the striped kerb below it.
  `terraces.py` fits the floor to surveys from both maps. `sediment.py`
  supplies water marks and grit. `grit.py` separates the buried sand
  islands from the outdoor terrain. `pavement.py` builds the worn asphalt,
  cracked limewash and rippled silt. `waterlines.py` lays down the receding
  tide. `grounding.py` follows the contact patches of the supplies and
  bones. Overlapping projections have distinct draw priorities.
  `rill.py` carries a smaller flow out from under the closed leaves.
  The wet openings in the rim use the same light cycle as the shaft.
  `rail.py` carries the leak over the north duct to three pools in
  `shore.py`. `basins.py` breaks the low waterline into four runs on asphalt.
  `strand.py` follows the survey behind the ward car, pairing a dry
  crest with its broken wet face. `wash.py` uses the parking model's
  sand triangles to fit the retreating edges on the other banks.
  In `calthemites.py` the fine straws follow the exposed flanges or
  the slab above the ward. Their collars extend inside the host.
  `membrane.py` generates the stone, relief and luminous inclusions. A
  separate linear mask distinguishes the dry rind from the wet interior.
  `sparite.py` supplies the closer polished faces, with its own colour,
  normal, emission and roughness maps. `Surface.stone_uv` measures the
  fluted circumference and mean slant from one course to the next.
  A typical tile on a large face is 70 cm wide.
  The generator divides the biggest surfaces before the
  [renderer](../../docs/notes/renderer-026g.md#22-vertex-layouts) runs
  out of stack space. It keeps the original packed vertex attributes.
  The distance switch is at 19 m. Unused trailing levels are empty as on
  the stock kitchen props. The contact meshes have independent sampling.
  `boxwork.py` fits thin fins and crystalline sprays to ceiling fractures.
  `capillaries.py` shapes the delicate, opposed growths at the hot spots.
* `boards.py` cuts the individual planks and braces of the cargo cases.
  `cargo.py` models their mineral crust and the tide lines in the catch pans.
  `wrecks.py` traces the actual tilted panels of each wreck. `patina.py`
  gives the garage cars chipped enamel under the original paint. `survivors.py`
  supplies the equipment, bedding and stencils. `burials.py`, `remains.py`
  and `fossil.py` place, repose and encrust the bodies. `supplies.py`
  adds the radio log, cotton, loose fittings and intake sheet to the
  corresponding models. The same small atlas holds the water inside
  the kettle. `tea.py` builds two kitchen variants for this car alone.
* `temper.py` binds the garage surfaces and splits the ductwork.
  `soakage.py` ages the soffit and the painted stripes. It removes the
  second, coplanar road surface at the middle detail level.
  `downpipe.py` gives the broken pipe and collapsed drum steel shot
  surfaces and the drum a low walking hull. The 189 exposed bars at the
  two broken entrances share the pipe's oxide texture. Each bar samples
  a different section across its sides and cut ends. `salts.py` and
  `calthemites.py` pick out the lightest leaks in the slab.
* `rock.py` adds solid stone to the two existing parking meshes in each
  London port. The game places both at world origin. The individual
  render models keep their own local origins and have no collision flag.
  The shot mesh carries concrete. The player mesh follows the large
  contours, inset on the sides of the piers and raised a few centimetres
  at the ceiling. Loose fringes, the low rims on the asphalt and the
  light inside the seams add no steps. The artifact sockets stay open.
* `lift.py` parts the upstairs metal leaves, cuts the carpet under them
  and lines the shaft. `well.py` opens the matching pair in the garage
  and cuts both skins of the intervening slab at both detail levels.
  The stone curves down into the lower opening. `lift_collision.py` and
  `well.py` build shot surfaces from both pairs of leaves, the near-detail
  stone, the existing shot slab and its new concrete edge. Grenades can
  pass through. The separate walking collision stays closed at both ends.
  `threshold_iron.py` isolates the four leaves for local paint damage.
  `field.py` locates the small radiation leak using the upper door frame.
* `blackout.py` corrects the missing western probe in rain and evening
  scenes and disables human light sources. `chiaroscuro.py` and `bloom.py` place shadows and
  reflected light. `spectrum.py` gives each type of deposit a colour and
  pulse period. `rays.py` fits native light volumes to the openings.
  `atmosphere.py` builds condensation, low mist, drips, the moving glint
  and spatial sound. `radio.py` synthesises the short interference sound.
  To regenerate the included Ogg and RMS files use `python3 -I radio.py`
  in this directory with ffmpeg 8.1.2 and libvorbis.
* `make_edits.py` appends the visuals and native objects after the mode
  copies so existing object indices stay stable. Each batch allocates its
  array once to stay within the client's project size limit. Model settings
  belong to the pack. The lift copies the weather's own garage probe into
  the dark space between floors, ending just below the upstairs carpet.

Set `stock` to an extraction of the files in `stock-paths` from the stock
0.26g resources plus the files in `london-paths` from the original London
archive `resources.db.patch_14`. The two sets have distinct paths.
Set `packs` to the content pack directory containing
`school-069d-13`, `london-v032-4` and `london-v042-7`. From the checkout root you can
reproduce the source pack and edit in a scratch directory.

```sh
src=srp-026g/scripts/london-stalactite
out=$(mktemp -d)
python3 "$src/make_pack.py" --stock "$stock" --packs "$packs" --out "$out/london-stalactite-1"
python3 "$src/make_edits.py" --stock "$stock" --packs "$packs" --out "$out/edit.json"
cmp "$out/edit.json" srp-026g/scripts/content-edit/london-stalactite-1.json
tools/check london-stalactite
```

The check compares the generated pack and edit with the sources, applies
the edit to all 29 London projects, then
checks mesh bounds, materials, particles, native object types, the six
container links, extinguished fires, lighting, spawn clearances and shots
into the lift. A contact check at each coated support looks for new stone
in both parking meshes. The lift rays distinguish door steel, lining and carpet.
Every projected material must have a decals stage. A forward-only
material in the same folder can crash the renderer on map load.

### Geometry budget

The renderer loads every detail level into its fixed geometry pools.
On rainy map 326 the original three-level cavern triggered 581 vertex
and 313 index allocations outside the pools. The fallback still draws
the surfaces. See [the renderer notes](../../docs/notes/client_patch.md)
section 3.88 for the allocation path.

The content check counts every surface of the 107 private formations once,
including split batches, before any sharing. It allows at most 25 MiB
of the 88 MiB vertex pool and 7.5 MiB of the 20 MiB index pool for them.
The rest of the map and the players have separate costs.

| Calcite meshes | Vertices | Triangles | Vertex MiB | Index MiB |
|---|---:|---:|---:|---:|
| Before the map 326 report | 1,539,653 | 2,167,525 | 41.11 | 12.40 |
| Two distances and fixed pockets | 901,209 | 1,278,723 | 24.06 | 7.32 |
| Broken east wall and ceiling clusters | 919,601 | 1,307,302 | 24.56 | 7.48 |
| Openings, painted piers and stranded chalk | 910,538 | 1,294,675 | 24.31 | 7.41 |

These are exported buffer sizes. A match log records actual pool fallback
for its particular weather, loadouts and roster. Check for both
`No enough memory in vertices pool` and `No enough memory in indices pool`.

## Walkthrough

For an interactive review on the owner's desktop, use the
[local client settings](../local-clients/README.md) with `"resolution": "2560x1440"`,
`"fullscreen": true` and no virtual desktop. Map 423 is the London
v0.32 Freeze Tag room used for views 118–122.

`poses.json` contains 64 camera positions for the headless replay tool
`scripts/capture/capture.py`. A separate `detail-poses.json` holds 24 more
views at 2560×1440. `joints-poses.json` adds 28 angles for the openings,
roof contacts, perimeter, north wreck, both fractured ramps, north duct,
west sand, east retaining wall and ward.
`floor-motion.json` repeats five stationary
views and traverses the three areas most prone to flicker at 1600×900.
Use the same positions on map 163 (London
v0.32) and 503 (London v0.42) with a local build and its matching game
data. Maps 295 and 298 show the rain and evening lighting on v0.42.

| Views | What to check |
| --- | --- |
| 01–16 | Continuous vault from each entrance, open lanes and three luminous pendants |
| 17–24 | Both sandbanks, the two mineral openings, dark corners and storage |
| 25–30 | Individual poses, rib drips, bed and contact with the floor |
| 31–34 | Crest and breach at each ramp, including the streaks on top |
| 35–36 | Car searches seen from low angles |
| 37–41 | Lift arrival, gap between the leaves, view down the shaft and adjacent closed lift |
| 42–47 | Six interaction sightlines at player eye height |
| 48–51 | Loudhailer, inventory carton, kettle and drinking water inside cars |
| 52–55 | West boot and rear door, artifact in the ribs, approach through the broken deck, ceiling at number 35 |
| 56–61 | Reconstructed firing angles at the lift, looking down and straight through the gap |
| 62–64 | Reverse angle at the buried tube, two close views of the hanging threads |
| 65–68 | Receding water levels and the growth under each major deposit |
| 69–76 | Seven case stacks from the aisle and from behind, with lids and fracture edges |
| 77–80 | Lift sill, east bonnet pocket, sand at the west car and the gap between the lifts |
| 87, 90 | Both basement studies, looking past the crushed drum and along the paired ducts |
| 94–99 | Drum, split pipe, ceiling edge, bay numbers, ductwork and the extinguished barrel |
| 101–106 | East breach and roof, west pillar, upper landing, corner and high sand |
| 107–108 | Paired floor views across the south bank and central pools |
| 109–115 | The same shaft from the garage, landing, sill and space behind the doors |
| 116–117 | The overturned car past the two north cases and from the foot of the bank |
| 118–122 | The radio log, dressing, closed lift, kettle and west soffit from the five day_4 views on map 423 |
| 123–125 | West ramp ceiling, north sand below the duct, east ramp looking straight into the pleats on map 503 |
| 126 | West sand on rainy map 326, looking across both edges of the moss projection |
| 127 | Broken ledges, overhead teeth, sand and striped kerb at the east wall on map 203 |
| 128 | The ward, pillar and southern bank from the respirator door on map 181 |

Views 52–61 approximate a recorded route. In a live game on the upper
landing, stand about 1.7 m from the broken pair at X −4.17, Z −0.83.
Fire at the left leaf, through the centre and at the right leaf. The
middle impact belongs on the back of the well, almost 2 m behind the
others. Step up to the threshold, aim down between the two shelves and
check that the removed floor no longer intercepts the shot.

The garage end is the split respirator stencil beside the seated figure.
Aim between the two leaves from the landing, a little left of centre
to allow for the throwing hand. The standing trial position is X −4.46,
Y 14.06, Z 0.37. Pitch down about 55–60 degrees along the shaft and
tap the grenade key. The fuse starts on the press. A throw that clips
the outer lip can stay upstairs.

Use a live match to check exposure, death, respawn and artifacts. Enter
from the east, pause at the sandbags, walk past the car into the aisle and
then head for the pillar. The dose should rise twice. The noise effect
must remain a single layer. Check this again after a basement respawn,
especially on the approach to the elbow from the radio by the crates.
On the second floor approach the open west lift from the closed pair.
Listen for the counter at the gap and for it to clear back in the corridor.
Leave enough time for two artifacts to appear, then check a six-second
search. The replay cameras alone cannot verify these interactions.
