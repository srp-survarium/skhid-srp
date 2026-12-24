# The missions' maps

A mission plays a map project of its own, as Free for All does, so no other mode's map changes with it. The
first is Rudnya by day.

| | |
|---|---|
| Map | 800 in `maps_dict`; the missions' ids start there, past every mode's |
| Config | `gameplay/game_modes/mission/level_01_day.options`: Team Deathmatch's (mode 4) with `mode/srp_mission` = true, 9999 tickets, 3600 s and `wait_player_percent` 0 |
| Project | `level_01/day_mission`, a copy of Batteries' day (`level_01/day_2`) |
| Edit list | `content-edit/mission-rudnya-1.json`, made by `scripts/mission-maps/make_rudnya.py` |
| Bots' files | the project's own row in `bot-projects.tsv`, its files in `release/bot-data.tsv` |

`srp_mission` tells the servers that only missions are played on the map. The tickets and the time are there
because the mode's own rule stays underneath: a mission ends by its verdict, never by running out of either.
That rule also keeps everybody waiting until a share of the match's places has entered, 16 of 20 with the mode's 0.8.
Most of a mission's places are bodies that come in later or never, so here the first one who enters is enough.

## What differs from Batteries

- **Gone:** the battery search (containers, their use shapes, the batteries' places), the two bases'
  protection, and team 0's respawn points but four. The containers' boxes stay as scenery.
- **The start:** those four points stand in the culture centre's south yard, facing south.
- **Team 1's respawn points stay,** in the depot's back rooms and on its upper floor.
- **The way up to the depot's upper floor:** two stairs of three boxes each, taken from Team Deathmatch's
  project. Batteries has a drop down at both places and no way up, for a player or for a bot.
- **The two ammo crates** stand in the depot's south back room and in the church's side room. Their zones are
  team 2's, which serves both teams (`ffa.md`, "Resupply").
- **A campfire** burns in the depot's yard. It is Training Camp's: bonfire, flame, sound, light, and a zone of
  0.8 m that burns the legs of whoever stands in it.

## Changing it

Change the numbers at the top of `make_rudnya.py`, run it over the files the rows above the list leave, then
build the map's files anew: whatever stands or moves in a project gives its walk grid another key.

```
python3 -I srp-026g/scripts/mission-maps/make_rudnya.py --live <folder>
mapdata-dump --db <resources.db> --patch <...> --project level_01/day_mission --out <mapdata>
srp-build-maps <mapdata> <built> level_01/day_mission
```

A crate or a prop must leave every respawn point free: a body appears there whatever stands on it.
