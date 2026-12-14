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
  of that mix. The native foot guard plays each foot contact once. The movement
  animation edit uses the audible retail foot contacts by gait and direction. Retail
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

The 0.26g client uses 46 tagged locomotion clips. The comparison in
`scripts/room-acoustics/make_step_timing.py` uses the retail base player's
first-person audio tracks for the corresponding gait, direction and weapon family.
The 0.26g rig shares its contact track between the two listening perspectives.
First-person and observer material pairs still select their respective retail mixes.

Eight run and crouch clips change the sounding foot or contact frame. The rifle
and pistol tables share the 0.26g left and left-fire run clips. Their right foot
sounds at frame 2. A separate channel selects the left contact at frame 13 for
the native rifle animation family or frame 14 for the pistol family. An unknown
animation family retains the original frame 14. A 0.21 set is its 0.26 set's
family (patch 391's table; weapon-handling-021.md, "A 0.21 player's steps").

The six sprint clips (`ak` and `tt33`, forward and the two diagonals) are as
revision 78 had them: their native `player_sound_events`, right 1, left 10 (9 for
the pistol) of 18 frames, through the game's own step path (sound, decal,
particles). Rev79 (#3019) had moved those contacts to `srp_body_contacts` and put
three `srp_movement_audio` markers (2/8/14, pistol 1/7/13) beside them for a
24-frame retail sound clock: three sound cycles on four strides, off the feet,
restarted at every sprint, and it moved the players (below).

Where the boots are down, from the clips' own curves with their root motion (the
first moment, on a tenth-of-a-frame grid, at which a foot's ankle and toe bones
are both within 1 cm of their lowest heights in the loop): left 8.5 (8.6 on
`sprint_left`), right 17.9, in all six (their legs are the same). The ankle is
within 1 cm at about 8.1 and 16; the foot stops sliding at 9 and 18
(`anim_intervals` marks 9 and 0). So the stock contacts are 0.5 to 1.5 frames
(17 to 50 ms at 30 frames a second) after the boot is down.

The sprint clips' knots are part of how a player moves. Replays of the owner's
match `13f437b4` (2026-12-01, headless, the same recorded inputs; every place's
feet logged at each `base_player::tick`; identical run to run):

- rev79's sprint clips (main's exe, to 200 s, 16 places): 50 single ticks in which
  a player is thrown 2 to 27.7 cm (median 24.8) against his travel, 50 to 250 ms
  after a sprint press or on the tick of a release (38 of 214 presses, 12 of 195
  releases; every bot and the owner), stops after presses, and the owner's 4 s
  stand while tapping sprint. With revision 78's sprint clips, none; with only the
  run-left clips put back, all still there. An exe that subscribes no movement
  channel moves the players exactly as main's with rev79's clips: the throwbacks
  come from the sprint clips having no native knot, not from the subscription.
  This exe with revision 78's sprint clips (what `movement-sounds-069d.json` now
  makes): every place's every tick to 201 s as main's exe with them, no throwback.
- other knots in the sprint clips, against revision 78's (the same exe):

| sprint knots (left, right) | after a sprint press |
|---|---|
| 10 / 9 and 1, native (revision 78), also as rustles (domain 2) | the reference: no throwback |
| none subscribed (rev79's clips) | 1.6 cm off at 21.2 s, a throwback at 23.6 s |
| 8.5 and 1, or 2 and 9.5, native | within a centimetre of revision 78's |
| 8.5 or 8 and 17, native | one tick 26 cm backwards, then off by up to 3.2 m |
| 8.5 and 17.9 (also 10 and 17.9, also as rustles, also on `srp_movement_audio` under main's exe) | 5 ticks standing still (250 ms), each press |

So the step handler has no part in it (rustles do the same), any knot change
moves the player a little, and a loop with no knot near an interval's start, or
one within about a frame of the loop's end, stops him or throws him back inside
the 0.3 s run-to-sprint blend. How: a living player's move is the root motion of
his animation tree over the step (`0x2D9060`: the tree's object transform less his
place, to the controller, `0x356B00`); `base_player::tick_animations` (0x2D8EE0)
ticks the tree to each next event (0x392300, the first event iterator's time) and
ticks the stamina at each such split; in a blend the tree integrates the
synchronised clips' time in 10 ms steps from each split (0.10b
`update_synchronization_group_using_integration`, the time clamped to the
interval's length) and dates the next event on a 10 ms grid
(`n_ary_tree_time_in_ms_calculator`), and the loop's end rebases the root motion.
Which line turns a knot at 17.9 into exactly five still ticks is not traced. The
earlier 7.4 m from a knot-only change (Codex, 2026-12-01) had a sprint knot at 9,
on an interval boundary. A movement loop's subscribed knots stay where the base
has them; a step that should sound elsewhere is the code's job.

Where the boots come down (the rule above), against the knots that sound now:
backward runs left 15.8 to 15.9, right 5.3 to 5.4 of 24 (now 14 and 2: 1.9 and 3.4
frames early); run left left 22.6, right 10.3 (now 14 or 13, 2); run right left 20.2,
right 6.2 (now 14, 2); crouch forward and its diagonals left 14.8 to 15.6, right
29.4 to 0.3 of 30 (now 2 and 17: the feet swapped, 1.4 to 2.2 frames late); crouch
backward left 16.3 to 18.2, right 4.1 to 29.9; crouch left 17.8, 6.0; crouch right's
left foot is not told by the curves. Forward runs (13.7 and 1.5) sound at 14 and 2.
Putting those steps there without moving a knot is the code's job: a step from a
clip's own event, delayed by its measured offset (scaled by the clip's playback
rate), the foot taken from the measurement; a contact before its event (the
sprint's, the crouch's) can only sound at the event. Not done.

A blend between clips plays the outgoing and the incoming one together for 0.3 s
and each reports its own contacts at its own phase. Two of one foot less than
250 ms apart are one contact (`footsteps.rs`, the first heard). A replay of a
recorded v79 match through a build that played the sprint's native contacts and
dropped only a contact at the same time (the step log) had a same-foot pair 4 to
123 ms apart after 13 of its 42 leaves of a sprint, and 15 more (2 to 240 ms)
in run, walk and crouch states.

The eight edited run and crouch clips keep their original left and right visual
contacts on `srp_body_contacts`. A native contact from that channel selects the ground and
plays its decal and particles. The retail-timed audio contact uses the same ground
lookup and plays only its sound. Each stream has its own duplicate guard.

The held item registers the companion channels beside its normal sound
subscription and unregisters them on deactivation. The native
foot handler receives the contact and still selects ground, view and equipment.
Changing the audio channel touches neither the damage bones nor serialized state, but
the times of its knots are part of what a match computes (above).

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
