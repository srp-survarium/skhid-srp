# foliage-volumes

`foliage_volumes.py` makes `bot-foliage.json`: for each project the bots' maps are made of, a box round every bush the map
draws and gives no collision object that a bullet meets. The bots' sight and the bullets know the bullet mesh only, so a bot
sees through such a bush and a player does not (`servers/match-server/src/v026g/bots/foliage.rs` reads the file).

```
cargo build -p resources-db --bin srp-game-data
python -I scripts/foliage-volumes/foliage_volumes.py target/debug/srp-game-data <game folder> bot-foliage.json
```

The game folder is read as the game mounts it (its `resources.db`, its patches over it); a `resources.db` alone works too.
With no project named, the file lists the first column of `crates/session/src/v026g/bot-projects.tsv`. A map with no bushes
is listed as empty: a project left out is one whose bots see through its bushes (the server logs an error and plays on).

```
python -I scripts/foliage-volumes/foliage_volumes.py --into <the file so far> target/debug/srp-game-data <game folder> bot-foliage.json <project>...
python -I scripts/foliage-volumes/foliage_volumes.py --check bot-foliage.json
python -I scripts/foliage-volumes/foliage_volumes.py --grass --check bot-grass.json
```

`--into` adds projects to an earlier file and leaves its entries as they are (`--grass --into` too); the output may be that
file itself. `--check` fails unless every project of `bot-projects.tsv` is listed (the grass: every level of theirs), and
says the command that adds the missing ones. The release runs it on its own files (`release/lib.sh`,
`bot_data_names_every_map`); `tools/check` runs the script's own tests only, as the files are private and not in the repository.

Put the file in the mapdata folder (`SRP_MAPDATA_DIR`) with the other private data; `SRP_BOT_FOLIAGE` names another
file, empty or `off` reads none.

What it counts (the stock 0.26g `resources.db`, day_2 of each level; the other weather variants share the placements
but for a few): Rudnya 168 bushes, School 91, Vostok Radar Station 0, Chemical Plant 5, Tarakanovsky Fort 174,
Mamayev Kurgan 195, Vector Laboratory 198, Cologne 0. A bush that has a collision object (`bush_wide` and others of
Vector Laboratory and Tarakanovsky Fort, `grey_kruch`) is in the sight tree already and left out.

The maps ported from S.T.A.L.K.E.R. draw their leaves as part of the level and have one collision object for all their bushes
(`srp/<level>_bushes`, met by a foot step and by no bullet: `docs/notes/stalker-maps.md`, "Bushes rustle"). Where it has a
leaf, the drawn leaves of each 1 m square up to 2 m over the lowest make one box: Training Camp 972, Experimental Pool 1,498.

A box is the bounds of the model's `hq_collision` hull (its simplified mesh), or of its LOD0 render mesh where it has
none (`bush_thin`, `grey_kust`), through the placement's scale and rotation. A box holds more than the leaves do: a
line through its corner is counted as inside though it may pass between branches.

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
Put it in the mapdata folder; `SRP_BOT_GRASS` names another file, empty or `off` reads none; `sense.grass_notice` (0: off)
turns the effect on.
