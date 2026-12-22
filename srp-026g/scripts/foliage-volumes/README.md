# foliage-volumes

`foliage_volumes.py` makes `bot-leaves.bin`: for each project the bots' maps are made of, how much the leaves of the plants the
map draws stop of a line. The bots' sight and the bullets know the bullet mesh only, so a bot sees through leaves and a player
does not (`servers/match-server/src/v026g/bots/leaves.rs` reads the file and tells how much of a man is hidden).

```
cargo build -p resources-db --bin srp-game-data
python -I scripts/foliage-volumes/foliage_volumes.py target/debug/srp-game-data <game folder> bot-leaves.bin
```

It needs numpy (`leaf_cells.py`; `--check` and the grass do not) and takes about 2 minutes for all projects. The game folder is
read as the game mounts it (its `resources.db`, its patches over it); a `resources.db` alone works too. With no project named,
the file lists the first column of `crates/session/src/v026g/bot-projects.tsv`. A map with no plants is listed as empty; one
that is not listed is not offered against bots (the server says so as it starts).

```
python -I scripts/foliage-volumes/foliage_volumes.py --into <the file so far> target/debug/srp-game-data <game folder> bot-leaves.bin <project>...
python -I scripts/foliage-volumes/foliage_volumes.py --check bot-leaves.bin
python -I scripts/foliage-volumes/foliage_volumes.py --grass --check bot-grass.json
```

`--into` adds projects to an earlier file and leaves its entries as they are (`--grass --into` too); the output may be that
file itself. `--check` fails unless every project of `bot-projects.tsv` is listed (the grass: every level of theirs), and
says the command that adds the missing ones. The release runs it on its own files (`release/lib.sh`,
`bot_data_names_every_map`); `tools/check` runs the script's own tests only, as the files are private and not in the repository.

```
python -I scripts/foliage-volumes/foliage_volumes.py --check bot-leaves.bin target/debug/srp-game-data <game folder>
```

says besides whether the file has the plants of that game's data, and names the projects that have others (2 minutes; status 1).
Run it before a release whose content touches a map or a plant.

Put the file in the mapdata folder (`SRP_MAPDATA_DIR`) with the other private data; `SRP_BOT_LEAVES` names another
file, empty or `off` reads none.

## What is in it

Cells of 0.5 m over the whole map, trees' crowns too. A cell holds the area of leaf in it that is not see-through (the leaves are
cards with a picture; its alpha is taken as the client draws it at 30 m), by the cell's volume and halved, since a card turned
any way shows half its area on average. Through the cells a line crosses, `exp(-sum of density x metres)` of it gets through. A
card's points come from a fixed sequence, not from chance: the same plant always gives the same cells, and maps that differ by a
few plants differ only there. Projects whose plants stand alike share one map in the file.

What counts: the LOD0 surfaces with an alpha test whose material is `flora` or `grass`, or whose picture is a flora one (moss, too:
without it the file misses most of what hides a man on Cologne); of a bush no bullet meets, its wood as well. The hedges of
Vector Laboratory and Tarakanovsky Fort that are a wall to a bullet (`flora/vine/bush_*`) count a quarter: their collision mesh is
the cards the leaves are on, so a line it lets by mostly goes beside the leaves (`WALL_SHARE`, measured). What does not:

- bark, stumps and planks of the maps ported from S.T.A.L.K.E.R. (`WOOD`), which draw their trees as part of the level and stand
  in its collision. A foliage picture on neither list stops the script by its name;
- wind, the coarser models of the client's low settings, and the second set of leaves some plants have.

## Grass: `bot-grass.json`

`--grass` makes the second file, the grass the map draws (the `vegetation` layers of `client_project`, each a `.veg` file of
instance positions) and a human cannot see a crouched body through; the bots' sight (the bullet mesh) does
(`servers/match-server/src/v026g/bots/grass.rs` reads it):

```
python -I scripts/foliage-volumes/foliage_volumes.py --grass target/debug/srp-game-data <game folder> bot-grass.json
```

Per level (the `.veg` files have no weather in their path; the script stops if two projects of a level differ), the 1 m
cells that hold grass: `[x, z, ground_y, height_cm, clumps]`, from layers whose models stand 0.6 m or taller (a lower grass
hides nobody): the mean ground height of the cell's instances, the mean height of the tallest layer in it (the model's LOD0
height times the layer's scale) and the number of instances. The model, yaw and scale of each blade are the client's own random
draws, so the file holds a mean, not each blade. A level without such grass is listed as empty: the bots of a level left
out see through its grass (the server logs an error and plays on). Stock 0.26g: Rudnya 14,606 cells, School 12,364, Vostok Radar Station 13,689,
Chemical Plant 10,369, Tarakanovsky Fort 3,669, Mamayev Kurgan 12,249, Vector Laboratory 1,618, Cologne 2,930 (1.4 MB).
Put it in the mapdata folder; `SRP_BOT_GRASS` names another file, empty or `off` reads none. It is asked with the leaves
(`Leaves::hidden`).
