# Room acoustics in 0.26g

Patch 269 selects room-specific recordings for shots and footsteps and plays the
listener's room ambience. The content manifest assigns zones to all 299 mounted
match projects across 30 layouts. The four lobby projects use their own audio.

## Which zone decides (0.69d's rule)

- **A placed (3D) sound: the room at its source.** Another player's shot in a classroom rings like a
  classroom wherever the listener is. 0.69d: the event player 0x200232AE0 gives a third-person
  instance the room at the event's position (0x200232EAD).
- **A hud (2D) sound: the listener's room** (own first-person shots, 0.69d 0x200232D03). In 0.26g the
  proxy's sound type 3 (hud) says which.
- **The listener's room:** the local player's feet while he is in the match and alive; otherwise
  (dead, the death camera, spectating, a replay without a living local player) the listener's
  position, the camera. 0.69d: the controlled player's cached room (player+23AAAh) if alive
  (+74Ch), else the ray from game_world+98h, the listener (0x20023737B..0x2002374B2). Updated every
  frame (0.69d: every tick). 0.69d refreshes a player's cached room only when he moves by input;
  ours is computed each frame (the same where he stands).
- **The bed: the listener's room**, always.

## How a point's zone is found

- **A ray straight up, 100 m** (0x20023AF50, direction (0, 100, 0)). The nearest mesh surface it
  meets names the zone. Faces are two-sided (the triangle test takes |det|, 0x20059FC32): from
  inside a box it meets the ceiling, from below it meets the floor, so a point under a zone (the
  ground floor below an upper room) is in that zone too. A point above or beside every mesh is
  outdoors.
- **Nested or overlapping zones:** no priority, no smallest-zone rule; the surface closest above
  wins; a tie goes to the later mesh (0.69d keeps `t <= best`).
- **Outdoors:** 0.69d's built-in first environment, named `default`, no bed (0x2001F84FD). Most
  maps have one large outdoor zone of their own (`cp_outdoor`, `rudnya_outdoor`, ...), which is
  a room like the others.
- **A map with no zones at all** (ours only: every 0.69d map has an outdoor zone): every point,
  and the listener, is in `rudnya_outdoor`. One rule for every such map, no table of maps. In
  `default` a 0.69d gun plays its own short layers alone (0.4 s, no tail, silent from about 25 m),
  which no 0.69d map sounds like; `rudnya_outdoor` is the one outdoor room whose near tail ends
  where its distant layers begin (21 m). A zoned map is not touched by this: a point outside its
  zones stays `default`, as in 0.69d.
- **Meshes:** 0.69d's `sound_environment_geometry` primitives: boxes, cylinders (along their own
  y) and spheres, placed and turned (0.69d triangulates them; we test the exact shapes).
- **Scripted environments** (`is_scripted`) are skipped: 0.69d ignores them until a script
  activates them, which no tdm map does.

## Which sounds take the room

- **The composite filter** (0.69d's `composite_sound::play` 0x200635F70): an item with a
  `sound_environment <name>` tag plays only when the sound's room has that name, byte for byte
  (tags cut at 31 bytes, as 0.69d keeps them); an untagged item plays everywhere. No fallback: a
  room no item names plays the untagged items alone.
- **In 0.26g:** the composite cook (0x60860) keeps each item's tag as a room number in the item's
  padding byte (+15h, which the game copies and never reads); emit (0x63D60) skips an item of
  another room as it skips a disabled one.
- **Nested composites** (0.69d's guns: a gun's composite holds a room root, whose tagged items are
  composites again in the third view): every composite is cooked by that cook and played by that
  emit, with the proxy of the sound, so a tag counts at every depth, on an item that is a
  composite as on one that is a collection. Checked against 0.69d's own play
  (`check_composite_nesting_026g.py`). No depth limit.
- Gun mixes come from `gun-sounds-069d@3`. The conversion keeps the original tagged
  and untagged layers for both views, with the original muzzle-dependent event selection.
- `room-acoustics@5` supplies retail footstep recordings, distance curves and room
  ambience. The material edit selects each donor pair by foot and surface name for
  both views of ordinary movement, sprint and crouch. The two metal gratings take
  thin metal through their donor base material. Silent pairs stay silent. Each
  composite retains its surface, clothing and room layers, including the surfaces
  where the donor uses no echo. Crouch uses the donor's crouch mixes.
- Footstep levels come from each sample's donor gain and distance preset. The
  roughly 19 dB sprint difference on ordinary ground at eight metres is a result
  of that mix. The native foot guard plays each foot contact once. A step sounds
  where its boot comes down in the clip ("Movement contacts" below). Retail
  keeps the domain-2 clothing triggers silent (0x2002B52B4). The sound comes
  from the footstep composites, so those triggers are omitted in the port.
  Converted samples use their own retail `pan_3d` flag. This includes seven observer
  foliage recordings that play in 2D even when emitted by a placed sound.
- Quiet-step boots preserve the reduced audible range. The point proxy records the
  physical foot's room and cross-room mono setting before moving the emitter for
  attenuation. Stepping on either side of a doorway uses that side's acoustics.
- Ambience uses the retail emitter class. Rudnya requests the original collections
  and Cologne requests its bird composite with both randomized layers. Each room
  keeps its own fade times.

## Movement contacts

The 0.26g client steps on 46 locomotion loops, all third-person `ak` clips but the
pistol's own sprint (`tt33`): 24 runs, 16 crouch walks, 6 sprints. Both views
animate them; the first-person and observer material pairs still pick their own
retail mixes. Each step is the clip's native `player_sound_events` contact (domain
0 the left foot, 1 the right); the game's own handler plays its sound, decal and
particles together.

`make_step_timing.py` (`boot_contacts`) finds where each boot comes down from the
clip's own curves with its root motion. On a tenth-of-a-frame grid, the stretch
where both the foot's ankle and toe bones are within 1 cm of their lowest heights
in the loop, the longest one, is the boot on the ground; its first moment is the
contact. `movement-sounds-069d.json` moves the native contacts there in place,
the bones and the other channels byte for byte:

| loops | frames | left | right | before |
|---|---|---|---|---|
| run forward, its diagonals, aimed and fire (9) | 24 | 13.7 | 1.5 | 14, 2: kept (0.3 and 0.5 after) |
| run backward and its diagonals, aimed and fire (9) | 24 | 15.8 to 15.9 | 5.3 to 5.4 | 14, 2 |
| run left, aimed and fire (3) | 24 | 22.6 | 10.3 | 14 (13 aimed), 2; rev79 13 rifle / 14 pistol, 2 |
| run right, aimed and fire (3) | 24 | 20.2 | 6.2 | 14, 2 |
| sprint, `ak` and `tt33`, and diagonals (6) | 18 | 8.5 (8.6 `sprint_left`) | 17.9 | 10 (9 pistol), 1; rev79 a 24-frame clock |
| crouch forward, its diagonals, aimed (6) | 30 | 15.6 (14.8 right) | 29.8 (0.3 left, 29.4 right) | 2, 17: feet swapped |
| crouch backward, its diagonals, aimed (6) | 30 | 18.2 (16.3 left, 16.8 right) | 4.3 (4.1 left, 29.9 right) | 2, 17 or 17, 2 |
| crouch left, aimed (2) | 30 | 17.8 | 6.0 | 2, 17 or 17, 2 |
| crouch right, aimed (2) | 30 | not told | 13.3 | 2, 17 (aimed: rev79's retail 2, 17): kept |

A loop whose contacts are each their foot's and at most a frame after it comes
down keeps them (the forward runs). The crouch right loops' left foot is the one
the curves do not tell: its toe scuffs the ground at frame 22 in the swing lower
than it stands (1.0 to 1.3 cm above that) from frame 0 to 9, so its stretches are
short and many (the longest 2.2 frames, the next 1.3). Those two loops keep what
they played: left 2, right 17, `crouch/right` its own contacts, `aimed_right`
rev79's retail ones (its own had the feet swapped), on its native channel.

A contact at the loop's end goes at 17.9 or 29.9 rather than 0: a knot at 18 is not
possible and one at 0 is skipped where the loop wraps (0.10b
`n_ary_tree_animation_event_iterator`: a knot at an interval's start fires only
when the animation starts). Rev79 (#3019) played retail 0.69d's audio contacts on
a separate channel (`srp_movement_audio`) beside the native ones moved to
`srp_body_contacts`, with a 24-frame clock for the sprint that put three sound
cycles on four strides and restarted at every sprint; channel, clock and the
patch's hooks are gone.

Moving or removing a knot of a channel the player subscribes changes what a
match computes (`simulation_changes.tsv`). The animation tree ticks to each such
event (0.10b `n_ary_tree::tick`) and sets the clip's time there, and the pose
feeds the simulation. A replay of a recorded v79 match with the same exe and
clips whose sprint and strafe event knots alone differed (the bones byte for
byte) put a player 7.4 m off within 615 ticks; repacked identical clips, and a
changed exe alone, 0.

A blend between clips plays the outgoing and the incoming one together for 0.3 s
and each reports its own contacts at its own phase. Two of one foot less than
250 ms apart are one contact (`footsteps.rs`, the first heard). A replay of a
recorded v79 match through a build that played the sprint's native contacts and
dropped only a contact at the same time (the step log) had a same-foot pair 4 to
123 ms apart after 13 of its 42 leaves of a sprint, and 15 more (2 to 240 ms)
in run, walk and crouch states.

## A sound from another room (`force_mono`)

- **The rule (0.69d):** a placed sound whose room's environment says `force_mono`, heard from
  another room, plays a **stereo** sample's left channel alone, to both speakers at the gains its
  two channels would have had (3D: max(0.25, left gain) and max(0.25, right gain)). The right
  channel is dropped: not a downmix. A mono sample is not touched. 0.69d: the proxy's flag
  0x20062A380, the mixer's matrix [m0, 0, m3, 0] at 0x20062B93B.
- **Another room** is another environment **or another geometry of the same one**: 0.69d compares
  both words of a room's id (the environment's index and the geometry's among its
  `primitive_geometries`: a zone triangle's user data, 0x20023B5F6). A shot in one house of
  `rudnya_houses` is mono in the house next door; from one mesh to another of the same geometry it
  is not.
- **Taken once**, as the sound starts, from the room at its source and the listener's room at that
  moment; a tail keeps it while the listener walks in or out (0.69d sets it as it makes the
  proxy; ours at the proxy's first emit, a looped proxy's repeats keep it).
- **Never:** a hud sound (its room is the listener's), a sound from no zone (0.69d's `default` has
  the flag off, 0x2001F852F), a map with no zones.
- **Which rooms:** in 0.69d's data 46 of the nine maps' 64 environments, all indoor (no outdoor
  one has it, nine indoor ones do not); 33 of the 46 have several geometries.
- **In 0.26g:** the flag is a byte of the proxy (+8Ch, its tail padding), written at
  `sound_scene.emit` (0x5D000, emit_sound_propagators_impl) for every proxy before it has a
  propagator; `sound_scene.voice_matrix` (0x5C6C2, notify_listener2, where a voice's matrix is
  ready) rewrites the stereo sample's matrix. The single-sound cook reads the donor's
  panning flag at 0x6144E before the native mixer selects the 2D or 3D matrix at 0x5C35D.

## The bed

- **Enter:** the room's `ambient_sound` loops, 2D, fading in over its `fade_in` (0.69d enter
  0x20029FF80).
- **Leave:** the old room's bed fades out over the old room's `fade_out` (0.69d leave 0x2002A0140),
  in the same frame: a crossfade.
- **The same sound in both rooms:** it plays on, no restart, no fade.
- **Back in before it is silent:** it fades back in from where it is.
- **Fades:** linear, stepped on the sound thread (0.69d's curve NOT VERIFIED). Volume: the sample's
  `volume_k`; the Game slider scales it as every game sound.
- **Mono:** the bed plays as recorded (a hud sound: `force_mono`, below, never touches one).
- **Slots:** four beds at most at once (one fading in, three fading out); a fifth takes a fading one.
- **Map unload:** every bed stops at once (0.69d's destructor releases the instance, no fade).

## Data

- **Zones:** a top-level table `srp_sound_environments` of each map's client project (the edit
  list, every weather and mode of the map), read once at `project.insert`:
  `version` 1; `environments.<name>`: `room`, optional `ambient_sound` and its emitter class (256 single,
  257 composite, 258 collection, absent defaults to single), with
  `fade_in`, `fade_out` (ms); `meshes.<name>`: `kind` (1 box, 2 cylinder, 0 sphere, 0.69d's),
  `x y z` (centre), `r00`..`r22` (rows: local = R (world - centre)), `hx hy hz` (half sizes;
  cylinder radius, half height; sphere radius). At most 32 environments and 256 meshes a map.
  Data that does not parse is logged and the map is unzoned.
- **`force_mono`:** `environments.<name>.force_mono`, 0.69d's key of the same name: a boolean (or
  an integer, not 0), absent is off (as 0.69d's reader, 0x20029FC31). Each mesh of such an
  environment then names its geometry: `meshes.<name>.geometry`, an integer, the same for the
  meshes of one 0.69d `sound_environment_geometry` object and different between two of one
  environment (its index among the environment's `primitive_geometries`; only equality is used).
  A `force_mono` environment with a mesh that names none is refused (logged, the map unzoned);
  without the flag `geometry` is optional. The edit list carries both keys from the donor geometry.
- **Room names:** a session keeps 252 names beside `default` and `rudnya_outdoor` (every tag of
  every composite loaded and the zones' names, once each; 0.69d's data has 19), each cut at 31
  bytes. An item of a name past them never plays (logged once).
- **Maps with zones:** the nine present in both builds (Rudnya, School, Radar, Chemical Plant, Fort,
  Mamayev, Vector, Cologne, London) and the four 0.69d ports, from 0.69d's `day_tdm` projects
  (0.69d's other modes and weathers share them). All nine are at 0.69d's coordinates (the most
  common offset of matched models is 0 on each).
- Ten earlier Survarium layouts add 102 projects. The generator aligns identically
  placed and oriented collision models against retail. All share retail's origin
  except v0.21 Mamayev, whose vertical offset is −7.277 m (321 landmark votes).
  Each indoor primitive must have floor and cover at three of five sample points
  within its oriented footprint. This adapts the mapped rooms to earlier buildings.
- Seven S.T.A.L.K.E.R. ports add 14 projects. The five Clear Sky MP archives and
  the two community MP archives lack `level.snd_env`. Their room assignments are
  authored for this port. The generator matches original CFORM faces to mounted
  collision and uses the original material and sector of each face. On a two-metre
  grid it finds standing space under architectural ceilings, groups connected cells
  within each sector and storey, and fits existing retail indoor mixes by their
  physical dimensions. Each selection retains its donor ambience, fades and mono setting,
  including silent rooms. Open ground uses the Rudnya outdoor mix and its ambience collection. Doorways
  and sloped ceilings have the precision of that grid.
- To regenerate, export the mounted collision for each earlier layout's `day_4`
  with `mapdata-acoustics --db <stock> --patch <layer> ... --out <dir> <project> ...`.
  Run `scripts/room-acoustics/make_layout_edits.py --help` for the project, archive
  inventory and CFORM inputs. It compares architecture across mode/weather files,
  checks runtime limits and refuses an uncovered match project.

## Diagnostics

- `srp_patches.log` says each zoned map's counts (environments, meshes) as it loads, and a map's
  data it refuses and why.
- `SKHID_ROOM_LOG=on` (read as a zoned map loads; off by default): each room the listener enters
  (and whether its bed is asked), and once a room a map, its first composite item selected by the room filter, before native distance and voice checks.

## Replays, spectating, the death camera

- Presentation only: no simulation change, no lockstep state, no `simulation_changes.tsv` row.
  Replays play the same; their sounds take the rooms by the same rules (the listener's room: the
  camera's when no living local player).

## Packaging

The client hook, both sound packs and the map and movement edits ship together. Clients without the room filter would
play all tagged layers at once. The retail map and material edits come from
`scripts/room-acoustics/make_edits.py`. The two companion generators in that
folder produce the adapted layouts and movement tracks.

## 0.69d addresses (retail x64, base 0x200000000)

- Controller: level+3A8h (vtable 0x2009752D0, constructor 0x2001F8470), its built-in `default`.
- Tree build after level load 0x20023B2A0 (a triangle's user data: environment index << 16 |
  geometry index, 0x20023B4D4..0x20023B608); lookup 0x20023AF50 (callback 0x20023AED0), its room
  record 38 bytes: the name (32), the id (the two words), `force_mono`.
- A proxy's room and `force_mono`: 0x20062A380, and inline after 17 of the 21 calls of the
  proxy's constructor 0x20062A110 (the event player 0x200232EAD, the weapon 0x2002BD092, ...),
  which leaves both empty. The mixer 0x20062B530, its `force_mono` matrix 0x20062B92B.
- Listener room: world tick 0x200236FF0's tail, stored at level+6C0h; enter 0x20029FF80, leave
  0x2002A0140; a player's room 0x200230400 (+23AAAh).
- Composite reader (tag at item+1Ah) 0x2006329EF; play 0x200635F70.
- Environment config 0x20029FBE0 (`environment_name`, `force_mono`, fades, `ambient_sound`).
