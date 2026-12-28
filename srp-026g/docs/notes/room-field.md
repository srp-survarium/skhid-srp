# A field that spreads through rooms (#5078, patch 900)

One of the anomaly demos (`anomaly-demos.md`): for one's own machine, never released. A source stands in a room of Vector
Laboratory. Its field fills the room, goes around corners and through open doors, gets weaker on the way, and does not
come through a wall. It is drawn as a thin glow in the air and on surfaces, and its strength where one stands is a number
at the left edge.

```
srp_demo field                 the field, its door open
srp_demo field shut            the door in the room's north wall shut for the field; `open` opens it. Two seconds each way
srp_demo field [open|shut] 3   three times as strong (0.05 to 10)
srp_demo off
```

The source: 28.5 22.1 -18.7, a ball of 1 m, in the room with the two pressure chambers. The zone of the other demos has no
part in it.

## Making the file

```sh
cargo run --release -p room-field -- --game <game folder> --out <folder>     # <folder>/demo_field/level_07, 3 minutes
srp-game-data pack --dir <folder> --out resources.db.patch_<n>
```

The file is made from the game's content: it is mounted as a content patch and never committed. Without it the command says
that the map has no field. One file serves a level: Vector Laboratory's 18 projects have the same walls there in every
weather, and between modes only some props differ (at most 2,989 of 867,254 cut ways).

## How it is worked out (`crates/room-field`)

- **The rule.** What spreads like heat and is lost on its way, `L² ∇²u = u` with `L` = 10 m, is 1 in the source, and nothing
  passes a wall. Solved on cells of 0.25 m by conjugate gradients, once with the door open and once with it shut.
- **The walls** are the map's collision for bullets (`mapdata`, which `collision_world.md` holds to the game's own). Window
  frames with no pane are open there, and they are in the game: their glass lies on the floors.
- **Walls thinner than a cell.** A wall is not asked of a cell but of the way from its middle to the next cell's. A cell that
  straddles a thin wall belongs to the side its middle is on, and every way to the other side meets the wall. A slot under
  10 cm between two pieces of a wall counts as shut.
- **Reading it between cells** is the other half: a texture's own filter would mix the two sides of every thin wall. So the
  file has, beside each strength, the places where the three ways to the next cells meet a wall, and the program
  (`shaders/sm_4_0/demo/field.h`) reads the eight cells around a place one by one: it mixes two only where the way between
  them is open, and takes the one on its own side elsewhere. A surface is read 6 cm and 30 cm out from it, the more of the two.

## Whether it leaks

`room-field` reads the field as the program does (`Volume::read`, the same steps) at a chance place in every cell beside a
wall, at least 3 cm off every face, and compares with the cells that see the place. Of 317,205 places in the air, 20 have
over 0.005 more than their own side. The worst, 0.118 over 0.507, is inside a cage in the source's own room; the others,
up to 0.038, lie beside something small that stands in the way (a door's leaf, a window sill, a skirting) and have the
strength of the same room a few centimetres on. None has the next room's through a wall. Its tests put a sheet of no
thickness at nine places within its cells: nothing at all behind it.

## Against random walks

The paper's way needs no grid (Monte Carlo Geometry Processing, 2020; walls that give back, 2023): the strength at a place
is the chance that a random walk from there comes to the source before it is lost. `--walks <n>` asks that of the same
walls, with no cell in it (`walk.rs`). 6,400 walks each, with two standard errors:

| place, at eye height | open | walks | shut | walks |
|---|---|---|---|---|
| at the source | 1.000 | 1.000 ± 0.000 | 1.000 | 1.000 ± 0.000 |
| the same room, 3 m on | 0.594 | 0.592 ± 0.012 | 0.638 | 0.638 ± 0.012 |
| the same room, by the north door | 0.249 | 0.245 ± 0.011 | 0.396 | 0.404 ± 0.012 |
| in the north door | 0.209 | 0.224 ± 0.010 | 0.401 | 0.396 ± 0.012 |
| through it, 2 m on | 0.105 | 0.113 ± 0.008 | 0.002 | 0.002 ± 0.001 |
| the long room, 8 m on | 0.039 | 0.039 ± 0.005 | 0.002 | 0.002 ± 0.001 |
| around the corner, in the corridor | 0.016 | 0.019 ± 0.003 | 0.003 | 0.003 ± 0.002 |
| the corridor's far end | 0.008 | 0.008 ± 0.002 | 0.003 | 0.002 ± 0.001 |
| around two corners, in the office | 0.012 | 0.013 ± 0.003 | 0.005 | 0.005 ± 0.002 |
| **Behind the north wall, 3.4 m from the source** | 0.033 | 0.037 ± 0.005 | 0.006 | 0.005 ± 0.002 |
| the same room, by the west door | 0.380 | 0.382 ± 0.012 | 0.386 | 0.387 ± 0.012 |
| through the west door | 0.136 | 0.142 ± 0.009 | 0.137 | 0.144 ± 0.009 |
| **Behind the west wall, 4.8 m from the source** | 0.046 | 0.054 ± 0.006 | 0.044 | 0.051 ± 0.005 |
| the same room, by the east door | 0.141 | 0.147 ± 0.009 | 0.163 | 0.168 ± 0.009 |
| the glass corridor, 4 m on | 0.048 | 0.041 ± 0.005 | 0.054 | 0.046 ± 0.005 |
| Outside, behind the east wall | 0.007 | 0.008 ± 0.002 | 0.008 | 0.009 ± 0.002 |
| On the roof, over the source | 0.001 | 0.001 ± 0.001 | 0.001 | 0.001 ± 0.001 |

(The roof's 0.0008 is the solution's; the file drops what is under 0.001.) The two are nowhere more than 0.015 apart.
Behind the west wall the walks have a little more, and there the cells are the reason: with cells of 0.18 m the grid has
0.053 and 0.051. For this demo the grid is the better way: it gives every place at once, in a minute for each state, where
these walks took a minute or two for each place and state. The walks need no memory for the building, and a wall is to
them as thin as it is, so they would suit a few places of a large map, or a check like this one. They are not safe by
themselves: a walk that comes nearer to a wall than a number is rounded there goes on behind it, and the first version of
these let a few in a thousand through a closed ceiling. `no_walk_goes_through_a_sheet` holds that, at a place as far from
the origin as a map's rooms.

Behind the north wall it is not 0: the field comes there the long way, by the doors and the broken windows. With the north
door shut it is a fifth of that.

## In the game

- `demo_zone.rs`: `Demo::Field` with its door; the file is asked for on the game's thread once the field is picked
  (`on_tick`, `on_loaded`), and again in another map. `vostok/demo_field.rs`: the two volumes, sent 4 MiB a frame.
- `shaders/sm_4_0/demo/field.ps`: 28 steps along the line of sight, the surface, the door's bars, the number. The glow covers
  at most 30 %, and what is behind it keeps over three quarters of its contrast, so that nobody should be hidden in it.
- The file is 2.4 MB, the volumes 29 MB of video memory while the field is on (231 x 91 x 174 cells, two states of 4 bytes).

Seen in headless pictures by day at 1280x720 and 2560x1440, at eleven places inside and outside the room: where a picture
stood at a place of the walk (eight times) the number was `room-field`'s to its three digits. Not seen: people in it,
other weathers.

## Limits

- One source at one place of one map, and one door with two states. A real door would need a field for each state of every
  door near it, or a solution anew when one moves.
- Between its two states the field is mixed, it does not flow: a real one would come in through the door first.
- It is drawn over the finished picture: it lights nothing, and glass, smoke and sights in front of a wall get the wall's glow.
- Where a thing's collision is larger than what is drawn (a cupboard's side), a narrow strip of wall can stay without its tint.
- What it costs a frame was not measured.
