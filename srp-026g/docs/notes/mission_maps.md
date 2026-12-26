# The missions' maps

A mission plays the same project as a mode of the engine does, with a part of its own composed into it
([Parts](#parts)), so no other mode's map changes with it and no map is copied. The first is Rudnya by day.

| | |
|---|---|
| Map | 800 in `maps_dict`; the missions' ids start there, past every mode's |
| Config | `gameplay/game_modes/mission/level_01_day.options`: Team Deathmatch's with `mode/mode` 200 and its names, `mode/rules` 93, 91, 482, 94 with one battery, 3600 s and `wait_player_percent` 0 |
| Project | `level_01/day_2`, Batteries' day, with its part `srp_parts/mission` |
| Edit list | `content-edit/mission-rudnya-1.json`, made by `scripts/mission-maps/make_rudnya.py` |
| Bots' files | those of `level_01/day_2-mission`: its row in `bot-projects.tsv`, its files in `release/bot-data.tsv` |

A mission is a mode of its own, number 200 (`srp_validate::mode::MISSION`). Its map can be played and is offered nowhere: no
pool, vote, list of the bots' maps, board or wiki page has it (`MapMode::is_offered`). Of the engine's rules it
has the time, the respawn and the kills (93, 91, 94) and the batteries' (482) with one battery, which is what a
mission has carried. It does not have Team Deathmatch's 90: there are no tickets, and it ends by the verdict of its
own rule (`crates/mission-rule`), never by its time running out.
The time's rule keeps everybody waiting until a share of the match's places has entered, 16 of 20 with the modes'
0.8. Most of a mission's places are bodies that come in later or never, so here the first one who enters is enough.

## What differs from Batteries

- **Gone:** the battery search (containers, their use shapes, the batteries' places), the two bases'
  protection, and team 0's respawn points but four. The containers' boxes stay as scenery.
- **The start:** those four points stand in the culture centre's south yard, facing south.
- **Team 1's respawn points stay,** in the depot's back rooms and on its upper floor.
- **The way up to the depot's upper floor:** two stairs of three boxes each, taken from Team Deathmatch's
  project. Batteries has a drop down at both places and no way up, for a player or for a bot.
- **The two ammo crates** stand in the depot's south back room and in the church's side room, and **a third**, a
  copy of one of them, at the middle camp by the fire. Their zones are team 2's, which serves both teams (`ffa.md`,
  "Resupply").
- **A campfire** is laid in the depot's yard, not lit: the logs of Training Camp's bonfire without their glow. A
  mission lights it and puts it out (`client_patch.md`, 3.173): a flame and a crackle, which hurt nobody, and Training
  Camp's light of that fire, a hearth of `srp_lamps`, drawn only while the fire burns.
- **Three steel boxes to sit on by the fire,** 0.39 m high, where the yard is level: two in a row 2.5 m west of it and
  one on the mound 2.3 m south-east of it. They stop bodies and bullets.
- **The courier's room,** over the depot's north end, is shut by a wall of plywood under the beam that crosses it, with
  one doorway of 1.10 by 2.31 m. Its door is London's pale one made dirty, with a texture, a material and two models of
  its own (pack `courier-door`, `scripts/courier-door/make_pack.py`), so London's stays as it is. **The leaf is solid
  where it stands:** the map holds it once in each pose, from shut in its frame to open into the room, and the
  mission's rule says which of them answers and turns the leaf there (exe patch 622,
  `client-patches/rust/patches/src/mission_doors.rs`).
- **The church's porch** is shut by two old wooden leaves, open into the church at the start. The church's model has
  one leaf of its own there, standing open into the porch; the mission has the church without it (pack `church-door`,
  `scripts/church-door/make_pack.py`, a model of its own, so no other map changes), and two leaves cut from that leaf to
  the crooked wooden frame. Each is hinged on its side, they meet in the middle, and they turn as one door
  ([the doors' bodies](door_body.md)). The doorway's measures are in `church.py`.
- **Each leaf has a handle** on both faces (`scripts/door-handle/handle.py`, used by both door packs): an old iron
  bracket in the game's rusty metal, part of the leaf's own model, so it turns with it. Its bar, 2 cm thick, stands
  upright 0.12 m from the free edge as the door's row measures it, 9 cm from the leaf's middle plane, from 0.89 to
  1.05 m above the floor. A man's motions that draw a leaf are made for that place. It is low on purpose: a higher
  bar stands in the forearm of a man who pushes a shut leaf. It is drawn only: the leaf's solid box is unchanged.
- **Five lanterns,** on the hall's workbench, behind the courier's wall, on the ground beside the way into the yard,
  on a box by the wreck at the players' start and on the hall's table: the Chemical Plant's lit kerosene lantern,
  whole, with its row in `srp_lamps`, so a bullet breaks its glass and puts out its flame ([breakable lamps](breakable_lamps.md)). The flame is the lantern's light. A mission can
  switch one off and on again (`client_patch.md`, 3.173); its glass is then the unlit one (pack `mission-lantern`,
  `scripts/mission-lantern/make_pack.py`).

- **A wooden table** (1.34 by 0.53 m, 0.79 m high) stands in the north end of the depot's hall, inside the doorway
  that looks towards the church, its long side across it: where a mission's scene gives the squad its night vision.
- **The wreck by the players' start is without its sitting skeleton,** and a steel box stands beside it for the
  lantern of the meeting there (`outside.py`).
- **The middle camp,** where the road passes between the houses: a metal barrel for its one fire, a log, a concrete
  block, a crate under the bandits' note and one under their field radio, and a loading cart that half hides the radio
  (`outside.py`). A second hearth of `srp_lamps` lights the barrel's fire, and the radio has its solid body as the
  other two sets have.
- **The night's sky.** The environment names the moon's disc and the stars of the stock game, and a cloud layer of
  its own, `sky/night_clouds` (pack `night-sky`, `scripts/night-sky/make_pack.py`, made from noise), in the place of
  the day's, so every other map keeps its sky. A mission's light ([client patches](client_patch.md), 3.181) colours it.
  A cloud texture is laid out as the game's are, nine mip levels and one byte more.

## Changing it

Change the numbers at the top of `make_rudnya.py`, in `depot.py` for the wall, the seats, the table and the lanterns,
in `outside.py` for the start and the middle camp, or in `church.py` for the church's leaves (pack `church-door` is
cut to the same numbers), run it over the files the rows above the list leave, then build the map's files anew: whatever stands or moves in a project gives its walk grid another key.

```
python3 -I srp-026g/scripts/mission-maps/make_rudnya.py --live <folder>
mapdata-dump --db <resources.db> --patch <...> --project level_01/day_2-mission --out <mapdata>
srp-build-maps <mapdata> <built> level_01/day_2-mission
```

A breakable names its visual in the project by its index. The part's lanterns count from the day's visuals that
stay. Where a visual of the day leaves before one that a lamp of the day names (the skeleton by the start does), the
part drops all the day's from there on and adds them again in their order, a new visual in the place of each that
left, so every named one keeps its index (`in_their_places`); the generator stops if a named one leaves, or if too
few new visuals are there to fill the places.

A crate or a prop must leave every respawn point free: a body appears there whatever stands on it.

## Parts

A project can hold parts, under its root key `srp_parts`. Only a match that switches a part on builds it into the
map; every other reader looks the project's lists up by name and never sees it.

```
srp_parts/<part> = { add:  { <the project's own paths> },   -- lists go at the lists' ends, new keys join the tables
                     drop: { <a list's path>: [matchers] } } -- an item goes when it has every value of a matcher
```

A mission's match switches on the part `mission`. The rule is the crate `map-part`, and both sides use it, so both
build one map:

- the game (patch 623) moves the loaded config's root to a composed one before `create_game_objects` reads it, and
  moves it back when that project is destroyed;
- the server calls the composed map `<project>-mission` (`level_01/day_2-mission`): the name of its bots' row and
  map data. `mapdata-dump` composes the same when it is asked for that name, and the server's game data keeps each
  project's parts.

## The map's lights for the guards

A mission map is dumped with a `mapdata-dump` that writes `level_01_day_2-mission.glows` beside the map's file, and
that file goes with it into the bots' data: without it no lantern and no fire lights anybody for the guards at night. It
must name the five lanterns and the two hearths (the yard's fire and the middle camp's barrel).
