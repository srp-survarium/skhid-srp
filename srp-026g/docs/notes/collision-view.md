# Collision view (0.26g)

The owner, 2026-11-16: "can we add a command to console which would show bbs of different invisible
collisions and collisions in general in the game?", "different groups with different colors,
right?". After playing the first build (boxes): "i am not sure showing bbs like that is correct,
since this doesn't give people idea on what is collision and where": draw the collision itself.
2026-11-17, after playing revision 63: "can we make variation which fills in collision? so it is
easier to find holes", and "just slightly bigger buffers for all meshes".
2026-11-28: "start work so that collision fill only works in private lobbies" (in public matches the
fill showed anyone the collision), then the line view too: the whole command only in private rooms'
matches and replays.
2026-12-06: "add two more collision commands, one for players and another one for artefact spawns
and artefacts".

## The command

- **`collision`** in the console (`~`) turns on the nearby level and map points and prints the options.

  ```text
  collision: on, all (level, damage zones, spawns, research, batteries)
    collision walk    - what stops walking (green + white)
    collision shot    - what stops bullets and the camera (magenta + white)
    collision solid   - what stops both (white)
    collision anomaly - anomaly damage zones (red, dim when off)
    collision spawns  - player spawns and clearance (blue, orange, cyan)
    collision research - capture points and volumes (violet)
    collision batteries - possible battery drops (gold)
    collision players - players' bodies: movement capsule (cyan), hit shapes (yellow)
    collision artefacts - artefact places (yellow with an artefact, dim when empty)
    ... fill          - after any of these (or alone): surfaces filled, to find holes
    collision         - again to turn off
  ```

  `collision` again turns it off (`collision: off`).
- **`collision walk`** shows what stops walking: the walk and solid groups. **`collision shot`**
  what stops bullets and the camera: shot and solid. **`collision solid`** the solid group alone.
  **`collision anomaly`** the anomalies' damage zones alone.
  **`collision spawns`**, **`collision research`** and **`collision batteries`** show one kind of
  fixed location across the whole map. Walls still hide markers behind them.
  **`collision players`** the players' bodies alone, **`collision artefacts`** the artefact places
  alone ("Players and artefact places", below): `collision` by itself shows neither.
  **`fill`** after any of them (`collision fill`, `collision walk fill`, ...) shows the same with
  the surfaces filled (`collision: on, walk (green + white), filled`).
  Typing what is shown turns the view off; anything else of these switches to it. Anything else
  prints `collision: collision [walk | shot | solid | anomaly | spawns | research | batteries | players | artefacts] [fill]` and the
  options, and changes nothing.
- **Only in a private room's match or a replay** ("Where it works", below). Elsewhere it prints
  `collision: only in private rooms and replays` and turns nothing on.
- The lines are those of the camera's player's physics world, around the camera, in a match, a
  replay or while spectating, where it works. In the lobby it draws nothing.
- Never saved: a new game starts with it off.

## Where it works

- **The whole view, lines and fill alike** (every filter: walk, shot, solid, anomaly, players,
  artefacts; the owner, 2026-11-28, after the fill: the line view must not work everywhere either).
  The players' bodies and the artefact places are what gives the most away in a public match (where
  the enemies are, where an artefact waits): were the level's groups ever opened to public matches,
  these two stay behind the rule (`Shown::allows`, the one place that decides).
- **A private room's match**: a room with a PIN (`rooms.md`), with bots or without. **Any replay**,
  of whatever match, since a replay is not live. **Nowhere else**: an open room's match (Play's), a
  clan match, Player vs Bots, a match of an older server, or before the game has had any match.
- **The server says it**: the lobby knows a room's PIN when it makes the match
  (`MatchKind::PrivateRoom`, `MatchKind::WithBots(BotsFrom::Room(Entry::Pin))`), and the match server writes it into the
  match's options as srp's block's entry 8 (one byte, 1: `static_info::SRPX_PRIVATE_ROOM`;
  `static_info.md`), for its first players and for every late joiner. A game reads it where it reads
  the options (`static_info.options_read`). A replay's options (`replay.options_read`) allow the
  view whatever they say. The options last read decide until the next are read, as for Blackout's
  and Free for All's entries. Every patch steps over a tag it does not know, so an older game
  ignores the entry. An older server sends none, so the view is refused.
  The live permission read is shared with [`demorecord`](client_patch.md#3158-free-flight-in-a-pin-room-patch-420-2026-12-20).
  A cut block or a duplicate or malformed PIN-room entry grants neither command.
- **Spectating** a live match (a dead player's camera on another player, a spectator) is that
  match: the view only if it is a private room's.
- **Elsewhere** `collision` with any filter prints `collision: only in private rooms and replays`
  and turns nothing on (no room is made for it). A wrong argument still prints the usage; turning a
  view off works anywhere.
- **A view carried** into a match that does not allow it (turned on in a private room's match or a
  replay, then a public match) draws nothing there and reads nothing. The console says once
  `collision: only in private rooms and replays: nothing drawn in this match`. It comes back by
  itself, with its legend, in the next match that allows it. Typing what is shown still turns it
  off there; another filter is refused. In the lobby the last match read decides: `collision` typed
  there after a public match is refused.
- **The gate is the client's.** The game draws the view, so a changed exe could draw it anywhere.
  The server decides which matches are private, and the released exe draws only in those.

## What is drawn

- **The collision geometry itself, as lines**, where the game collides with it:
  - a mesh (walker meshes, hittable meshes, most of a map): the edges of its triangles near the
    camera; an edge a triangle shares with the one drawn just before it (a strip's) is drawn once,
    other shared edges twice, on top of themselves;
  - a box: its twelve edges, turned as the object is;
  - a sphere: three circles; a cylinder: its two rims and four sides; a capsule: its rims, four sides
    and its caps' half circles (12 segments a circle);
  - a compound (a model's primitives, with or without a mesh): each part where it sits.
- **Filled** (with `fill`): a mesh's triangles and every primitive's surface (a box's six faces; a
  sphere, cylinder or capsule in 12 steps a turn, a cap in 3 a quarter circle) are filled too, under
  their lines, in the group's colour, translucent (alpha 77 of 255, about 30 %), brighter the more a
  surface faces up or down (full colour on a floor or a ceiling, 40 % on a wall), so a gap between
  two pieces shows as a hole in the colour. Both faces of a triangle are filled (it is seen from
  either side). A hit target's fill is lifted toward the eye with its lines. A player's movement
  capsule stays an outline: filled, it would hide the hit targets inside it (a fill writes depth).
- **Level geometry** uses the filter group (`cgroup`) of each static object in `collision_objects`.

  | name | colour | what it stops | what it is |
  |---|---|---|---|
  | walk (`cgroup` 2) | green | walkers only (bullets and the camera pass) | walker meshes, invisible walls and map boundaries, walkable lids (level_02's ceiling at 48 m) |
  | shot (8) | magenta | bullets and the camera only (walkers pass) | the hittable meshes, camera walls, foliage |
  | solid (0Ah) | white | walkers, bullets and the camera | solid props |

- **Anomaly damage zones** (the owner: "can we draw anomaly damage zones too?"): each damage zone
  near the camera (as below), its real shapes (spheres, boxes, cylinders, capsules) where
  they stand: **red while it damages** (its anomaly has it on), **dim red while it is off**. A zone
  going on or off is read again at once.
- **Near the camera** means within 20 m of where the eye was when the lines were read (a mesh's
  triangles, and each box, sphere, capsule or cylinder whose bounds come that near). The room is
  **262144 vertices** (4 MiB): a line takes two, a filled triangle three, so it holds **131072
  lines**, or fewer with the fill (the lines fill it from its start, the triangles from its end,
  and it is full where they meet). Where that does not fit, the read takes 10 m, then 5 m; where
  even 5 m does not fit, the buffer keeps what it read first. Damage zones and fixed
  locations come before level meshes. The next read starts at the radius that fitted, one larger when it used under a
  quarter of the room. A filled mesh takes about 1.5 times the room of its lines (a triangle's three
  corners beside its two or three edges' six), so the fill reaches less far where the room is tight.
- **Read when needed, drawn every frame**: the lines are read again when the view is turned on or
  its filter changes, when the eye has moved more than 0.5 m since the last read, and in another
  match's world; between reads every frame draws the same lines (a read is finished before it is
  shown, so a frame never shows half of one). Nothing is read or drawn while no match's world is
  shown (the lobby, loading); a view turned on there starts, with its legend, in the next match.
- **What to expect** (the edges of the maps' collision triangles around every spawn, three a
  triangle, counted on the local map data of level_01, 07 and 09, 2026-11-16; medians, so a little
  less with the strips' shared edges; filled, 1.5 times the room):

  | shown | lines within 20 m | within 10 m | the view | the view filled |
  |---|---|---|---|---|
  | all | 142 000 to 239 000 | 52 000 to 71 000 | 10 m | 10 m |
  | walk (walk + solid) | 49 000 to 72 000 | 18 000 to 22 000 | 20 m | 20 m |
  | shot (shot + solid) | 97 000 to 206 000 | 35 000 to 56 000 | 20 m (10 m where over 131 000) | 10 m |
  | solid | 3 900 to 29 000 | 1 300 to 7 500 | 20 m | 20 m |

- **Behind walls hidden, on walls shown**: the lines are depth-tested, drawn with the game's own
  debug lines, so what stands in front of a surface hides its lines; each end is drawn 1 cm or 0.5 %
  of its distance nearer the eye where it was read, the more, so a line lying on a visible surface
  is drawn over it, not half into it. A filled corner is drawn half as much nearer: over the
  surface, under its lines. The fill is the game's own translucent debug triangles, depth-tested
  and writing depth, drawn before the lines: a filled surface hides the fill and lines behind it
  (the scene, drawn before, shows through).
- **Never drawn by `collision` alone or a level filter**: a player's bodies (the hit model, group
  40h, and the character controller, 824h), and anything that moves (a battery 0A18h, a grenade
  818h). Those views show nothing the map does not.

## Fixed locations

Plain `collision` includes the following groups near the eye. Ask for one by name to find
distant points from `demorecord` or a replay camera. The console count covers the whole
map in either view. Each group uses the current mode's rules and can be empty.

| Command | What to look for |
|---|---|
| `collision spawns` | Arrows point the way players face. Blue is team 0, orange team 1, cyan the shared group. The upright line starts at the feet. |
| `collision research fill` | Violet diamonds mark the Research units. The filled shapes show the parts of each capture volume. |
| `collision batteries` | Gold diamonds mark possible battery drops. In timed matches a flag marks each charging station. Dim flags and drops belong to inactive stations. |

- **Spawns.** The team checks include spheres for the configured distances and any
  linked collision shapes. Ally checks are dim and enemy checks bright. A point with
  neither still gets an arrow. The wire cylinder on team 0 and 1 shows the extra body
  clearance from patch 414, 1 m across from the axis and 2 m up and down from the feet.
  It stays an outline with `fill`. `spawn`, `respawn` and `respawns` also work.
- **Research.** The rule can combine several oriented boxes, spheres or cylinders in
  one capture point. The count is of points. Each part uses its own centre and axes.
  The player capsule can touch a volume before the player's feet cross its edge.
- **Batteries.** The count includes every possible drop, even after pickup and even if
  the match chose a different spot. The diamond's stem ends at the item position.
  For inactive stations the project supplies the authored item position or, if absent,
  the spawner's position. Station flags do not add to the count. `battery` also works.

Diamonds and flags mark positions only. They have no effect on movement or interaction.

## Players and artefact places

Asked for by name, each alone, drawn as everything else (lines, depth-tested, within 20 m, `fill`
for the boxes' faces), and **read again every frame**, so they follow what moves.

- **`collision players`**: every player and bot in the camera's player's physics world, both of
  its bodies there (`collision_world.md`, section 3):

  | colour | what | what meets it |
  |---|---|---|
  | cyan | the character controller's capsule (radius 0.38 m, 1.8 m tall), upright at his place | his walking: the shape his steps sweep through the level's walk and solid groups |
  | yellow | the hit model's 19 hit targets (capsules on the limbs, boxes on the trunk, hands and face, a sphere on the head, a cylinder on the neck), each on its bone | bullets' rays |

  - **The hit targets are drawn 8 cm nearer the eye** than they are: they lie under the model's
    surface, where the depth test would hide all but their corners. So they show over the clothes
    (and look about 3 % larger at 3 m, less farther off); a backpack or a wall still hides them.
  - **Not drawn: the hit model's bound**, a sphere of 1 m about the body's middle (0.9 m up) that
    the game adds to the compound after the targets (it keeps the body's box in the broadphase
    large enough for every pose). No shot hits it.
  - **The camera's own player in the first person is not drawn** (his lines would be all around
    the eye): neither body of the player whose capsule's box the eye is in. From outside (a
    replay's third person, the warm-up's orbit camera) he is drawn as anyone.
  - **While a player moves, his lines and his drawn model stand apart** by a frame or two of his
    movement (up to about 0.3 m at a sprint): the lines are the bodies as the game's thread has
    them when the camera is updated, the model what the render thread is drawing. Standing still,
    or with a replay paused, they are on each other (seen 2026-12-06).
  - A dead player has no body in the world (a corpse is the ragdoll's, not Bullet's): nothing.
  - Not drawn: the short capsule two **enemies** are kept apart by (their feet, 0.76 m; the
    physics world's tick makes it for the test and keeps none), and teams (both drawn alike).
- **`collision artefacts`**: the anomalies' artefact containers, the places an artefact spawns at
  and is taken from. An artefact has no body of its own in 0.26g: the use key's ray meets the
  container's shapes, so these are the pick-up shapes, coloured by what the place holds:

  | colour | the place |
  |---|---|
  | yellow | holds an artefact a use takes |
  | orange | holds one still appearing (its spawn time runs; no use takes it yet) |
  | dim yellow | empty |

  - On Vector Laboratory each of the eleven places is one sphere of 0.59 m, and the artefact's
    model stands in its middle (the only map looked at).
  - Only containers their anomaly has in the world: an anomaly that spawns no artefacts keeps its
    containers out of it, and nothing is drawn for them.
  - Not drawn: Artifact Hunt's own artefact, its spawners and the bases (the mode's own objects,
    not containers), and an artefact a player carries.
- **The legend**: `collision: players' bodies within 20 m, read every frame:` and `collision:
  players (cyan + yellow) 16 in the world: movement capsules cyan, hit shapes yellow` (the count
  the controllers'); `collision: artefact places within 20 m, read every frame:` and `collision:
  artefacts (yellow) 9 in the world: artefact places: yellow with an artefact, orange while it
  appears, dim when empty`.
- **Cost while on**: a walk of the world's objects (750 to 2500) or of the anomalies' containers
  every frame, and the two rooms' swap.
- **Seen in a game** (2026-12-06, headless, the branch's exe on the live content, a replay of a
  live Vector Laboratory match): the players' capsules and hit targets on the followed player and
  the others, in the first person without his own; the eleven artefact places dim at the match's
  start, bright yellow with an artefact later, its model in the sphere. Not seen: a place while
  its artefact appears (orange), a private room's match (the rule is the command's, unchanged).

## The legend

- The first frame after it is turned on, the console gets the head
  `collision: level and map points within 20 m (less where that is over 131072 lines):` and a
  line for each group shown, for example `collision: walk (green) 541 in the world: stops walkers
  only`, the count of objects over the whole map. The lines go to `srp_patches.<date>.log` too.

## Cost

- Off: one lock and one compare a frame on the game's thread and on the render thread.
- The two rooms (the lines shown and the next read's), 4 MiB each (and 192 KiB of indices),
  are taken from Windows the first time the view is turned on (pages of its own, not an engine arena) and kept until the game closes. If Windows has
  no room, the console says `collision: no room for its lines, still off`.
- A read (on a start, a filter's change, 0.5 m of movement): a walk of the world's objects (750 to
  2500) and, for each mesh near the camera, one query of its BVH a radius tried (at most three).
  A named fixed group skips the level scan and uses a single pass at any distance.
- Every frame while on: at most eight draw calls of lines (32768 vertices each) and, filled, of
  triangles (32766 vertices each; the game draws each twice, filled and as its own wireframe).

## Not done

- No lines of moving batteries, grenades, traps or dropped guns. No merging of
  shared edges. The players' and the artefacts' views are not
  shown together with the level's.
- Nothing in the lobby's own world.

## How

- Exe patch 156 (`client-patches/rust/patches/src/collision_view.rs`, `client_patch.md`
  section 3.112, `check_collision_view_026g.py`, the `collision-view` check). Nothing a match
  computes changes.
