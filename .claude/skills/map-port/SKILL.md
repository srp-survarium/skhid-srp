---
name: map-port
description: Port a map from another Survarium build (0.69d, 0.46c2, 0.27d, 0.21d, 0.11) into 0.26g for Skhid as a content pack - the resource-porter manifest and build, the pack and its row in release/content.tsv, map ids and modes, the client's memory limits, the conversion pitfalls met on Rudnya (v0.69) with their fixes, and the check against the donor build with the reference rig. Use when asked to port, rebuild, fix or check a ported map, or a mode of one.
---

# Porting a map into 0.26g

Rudnya (v0.69) is the worked example: maps 204/216/217/218, pack `rudnya-069d@7`,
resource-porter `ports/survarium-069d-rudnya-to-026g.json`. The longer notes:

- resource-porter `docs/survarium-069d-to-026.md`: every conversion choice, with numbers;
- `srp-026g/docs/notes/rudnya-069d.md`: the map's ids, modes, names and what was checked;
- `srp-026g/docs/notes/modes_maps.md`: the maps table.

## One branch for maps and lighting

Build the 0.69d map packs (rudnya-069d, vostok-069d, school-069d,
cologne-069d and water-069d) and three-maps-021-lighting from the
resource-porter default branch, `v0.10b`.

- Merge fixes into `v0.10b` first. Rebuild every affected pack from that branch
  so all maps share the same conversion rules.
- Build the 0.69d maps in `release/content.tsv` order (Rudnya, Vostok, School, Cologne), each with
  the packs built before it as `--shared-pack <pack folder>` (resource-porter #126): a texture an
  earlier pack ships with the same bytes and options is drawn from it, not copied, and the
  bundle's `shared-packs.json` lists the packs it then `requires` (put them in pack.json's
  `requires`; from-bundle does not) and records as `shares <id>@<v> <earlier id>@<v>` rows of
  `release/pack-sources.tsv`. A rebuild of an earlier map means rebuilding the later ones against
  it: the `pack-sources` check fails while a later pack's row names an earlier version than the
  one listed.
- Before a pack ships, rebuild it from the tip of `v0.10b` and compare it with the listed version.
  Trace each differing file to the commit that changed the rule.
- A new or bumped pack row records the commit it was built from in `release/pack-sources.tsv`
  (`built <id>@<v> <full sha>`) in the same skhid PR; the `pack-sources` check
  (`tools/check pack-sources`) fails unless that commit is on the pipeline's branch. Versions
  listed before 2026-11-29 are `pending` there.

## The pipeline

1. **The manifest** (resource-porter `ports/<donor>-<map>-to-026g.json`): `map` (ids,
   donor and template projects, spawn folder, `probes`, `modes`, `native_objects`,
   `environment` overrides, `published_patches`), `material_templates` (a native 0.26
   material per category), `native_materials`, `game_material_names`, `material_clusters`,
   `lod1_shares_lod0`, `namespace`. No `lod_distances`, `terrain_simplify` or
   `decimate_terrain` for a 0.69d map (see the pitfalls).
2. **The build** (donor volumes as a `.split` list, the stock db, published patches that
   templates come from; checked by sha256; for a 0.69d map, from a `v0.10b` checkout):
   ```sh
   vostok-port build-survarium-069d-map --manifest ports/survarium-069d-rudnya-to-026g.json \
     --donor-db donor-069d.split --target-db <stock 0.26g resources.db> \
     --published-patch ~/.cache/skhid-release/patches/resources.db.patch_30 --output work/<bundle>
   ```
   It writes `<bundle>/overlay`, `scene-summary.json` (counts, native and donor models) and
   `port-manifest.json`, whose `compatibility_notes` say what was converted, dropped or
   left out and why. Read them after every build.
3. **The pack:** `vostok-port pack from-bundle --base-db <stock db> --bundle <bundle>
   --output <packs>/<id>-<version> --id <id> --version <n>` (resource-porter-compose's
   binary); keep `.description`/`.notes` in its `pack.json`. Then, after its last file:
   `python3 -I release/pack_manifest.py seal <packs>/<id>-<version>`, which lists every file's
   sha256 in `pack.json`. vostok-port refuses that field: give it the folder
   `release/pack_manifest.py porter-view <pack> <new folder>` makes.
4. **The manifest row:** `pack <id>@<version> <sha256 of pack.json> <description>` in
   `release/content.tsv`. A changed pack for a release gets a new version.
5. **The content:** `release/build <revision> --out <dir>` from the skhid worktree
   with the packs folder named: `release.env` sets `SKHID_PACKS_DIR` itself, so wrap it,
   ```sh
   # release-modes.env
   . <main checkout>/private/release/release.env
   SKHID_PACKS_DIR=/mnt/hdd/Projects/rudnya-069d/packs-modes   # <id>-<version> -> the pack
   ```
   and run `SKHID_RELEASE_ENV=<that file> release/build 39 --out <dir>`.
   Its `content/` holds `resources.db.patch_<rev>` and `server-game-data.db`: the coordinator or
   the owner swaps it into a local game; never assemble one by hand.
   A later fix of the pack's files only (its tables and configs as they were): `tools/test-patch
   <setup> <packs>/<id>-<version>` packs what differs into the setup in a minute.
6. **Ids** (check stock, every published patch, every pack and parked branches):
   - `maps_dict` id (204; the server reads maps from the game data, not from code);
   - level, `match_making_params.map_id` (14): names, room tiles and play counts key on it;
   - loading-screen id (30) and `st_level_<n>_name` in its configs (`ui`): the lobby names and
     draws the map by them (its table `Maps`, made of the game data at the build), nothing in
     code; a new loading picture is a bitmap of `flash/lobby_menu` and its row in
     `tables/survarium/rooms/LoadingPictures.tsv`;
   - the minimap: the HUD picks picture and frame by the project's `project_name` alone
     (`flash/hud` `survarium.controls.Minimap`: `MAP_CLASSES`, `_minimapProps`). A port that
     keeps the donor's name (`level_05`) shows native's picture: compare the donor's hud.swf
     with native's, and where the picture or the frame differs give the projects their own
     name and the donor's bitmap and frame (v0.21 Vostok, Fort, Mamayev: `v021d-minimaps-1`);
   - batteries: `spawned_item/position` is the spawner's position plus 0.12 m along its up
     (the model's origin over its base). A donor without `spawned_item` (0.21d) has the
     battery at the spawner: written as it is, it lies in the floor (`v021d-battery-lift-1`).
     `cargo run -p mapdata --example check_places` gives every place's height over the
     map's own collision;
   - clashes: `feat/stalker-maps` claims levels 14-19 and loading ids 30-35 too; the second
     to land renumbers. Duga's local package used 205.
7. **Modes** are map ids of their own (216 Protective device, 217 with charging stations,
   218 Research), each `map.modes[]`: the ported scene plus what native Rudnya's project of
   that mode has over its TDM project (props by model and position, client objects by
   `full_name`), native's server objects (spawns, chargers, containers, stations) and its
   options. Positions come from 0.26 ("we know positions from 0.26 version"); each is
   checked against the donor's walker mesh, and what does not fit is in `drop`,
   `drop_objects` or `moves` with its `why`. `map.native_objects` copies native objects
   into every mode (the swamp anomaly and its artefact spawners).
8. **Also for a release:** the site's top-down render (`release/build-site` stops
   without it), bots (`.mapdata`), localization rows in every language.

## Limits

- The exe is 32-bit, large-address-aware; its arenas reserve about 1835 MiB. Map loading
  ran out of the 376 MiB multithreaded arena before `-mt_allocator=768`;
  the "ai" arena story is `client_patch.md` §3.34.
- Static render geometry is the hard budget: the vertex pool holds 88 MB; beyond it the
  client logs "No enough memory in vertices pool" and draws holes. Native maps load
  43-48 MiB; Rudnya (v0.69) is 35.6 MiB (TDM), 40.9 MiB (charging stations).
- Measure every build: `python3 -I <rig>/geometry.py <bundle>
  projects/<ns>_<level>/<day>/client_project` (overlay files first, then the stock db);
  resource-porter `examples/geometry_bytes` reads one db.
- Textures: Rudnya keeps every imported texture at full size: 0.69d's never exceed what
  0.26g's stock maps use for the same kind (2048; terrain normal and gloss maps 1024). Duga
  capped at 1024. `reuse_native_textures` draws 0.26g's own file where 0.69d kept the same
  image (it re-encoded most of what it kept from 0.26): 238 of Rudnya's 463, 345 MiB.

## Pitfalls met on Rudnya, and their fixes

- **LODs.** Authored LOD2 simplification cut up to 94% of a surface (the tractor
  station's windows) and 30 m type-0 switching showed it early: no `lod_distances`, models
  keep the donor's switching and merge only with models alike; `lod1_shares_lod0`.
- **Terrain blend overlays (`*_vc`).** Their vertex alpha gates the alpha test, so they
  stay full density; simplified base tiles under them (`terrain_simplify`,
  `decimate_terrain`) left overlay vertices up to 2 m off: dark seams and holes in
  trenches. Keep the whole terrain unsimplified (1 075 vertices > 25 cm off -> 94).
- **Light, exposure and materials are converted by rule, never tuned by place** (owner,
  2026-11-20: "our converter is pretty bad and I think we were patching the map screen by
  screen"). No gain by area, no raised probes, no edit list that names a spot: a view that
  differs from the donor is a rule to find (the donor's shader or exe against 0.26g's),
  fixed for the whole map. What the rules are (resource-porter `lighting.rs`, `tone.rs`,
  `surface.rs`, its `docs/survarium-069d-to-026.md`):
  - probes: the donor's own volumes, cubes and SH with their `multiplier` and full
    rotation, the largest also as the map-wide sphere;
  - ambient lights: 0.26g's own ambient lights (an intensity above 1 adds light; the colour
    is packed with red in the low byte), with the donor's falloff fitted and its facing term
    (cutoff, power) carried exactly in `attenuation_power` for the lighting pack's programs;
    a box keeps 0.69d's own falloff, side width and `gradient_attenuation` (the light from a
    door falling off into the room), and a cylinder is drawn as one in the box around it,
    both carried the same way (lighting @14): drawn as plain boxes, Rudnya's floor and loft
    lights were uniform bright rectangles and its tower darkeners black squares;
  - exposure, grading and tone curve: the donor's, as an exposure profile of the lighting
    pack (`three-maps-021-lighting`, its `exposure_profiles` row with the numbers the
    build's "tone:" note prints; the scene's `mie_fog_base_height` is the marker) and the
    scene's own colour grading texture. A new 0.69d map needs its row in that pack's
    manifest (on `v0.10b`) and a new version of that pack in the same skhid PR;
  - materials: gloss by the two builds' GGX alpha, Fresnel 0.04, a metalness map as the
    surface's own diffuse and Fresnel maps made texel by texel (never the metalness map as
    0.26g's Fresnel map: a dark pipe mirrored the sky); a constant metalness above 0.1 with no
    map is a metal surface too, its maps made with that value (Vostok's barbed wire, 0.7);
    every category's template must draw
    a gloss map (`use_troughness`) where the donor binds a smoothness map: without one the
    donor's unused constant was drawn (Rudnya's rusty roofs "greasy" at gloss 0.62; the build
    now stops on such a template);
  - vertex blends: the donor's own strength, falloff, second-layer tile and mask scale and
    rotation (both builds draw the same weight formula for the same technique and tiled-mask
    switch: the manifest names a template per switch the category's own lacks,
    `<category>_technique<n>[_tiled_mask]`; on the category's template a linear blend drew
    the second layer all over: the sheds' rust roofs); a blend 0.69d cuts by its second
    layer's alpha needs the blended-cut gbuffer programs (0.26g's own read the base's alpha
    only: the lath under Rudnya's wallpaper drew black);
  - scene objects both builds have (sound emitters, a particle 0.26g ships): the donor's.
- **Vertex-blend and vertex-colour materials.** Tell a vertex-blend material before an
  alpha-tested one (the blended opaque layer closes the cut-outs: house_6's wall was gone)
  and keep `two_sided` on vertex-colour categories (`vertex_colour_two_sided`,
  `vertex_blend_two_sided`, `vertex_blend_alpha_test[_two_sided]` templates).
- **Native models** are reused only when collision is identical and render bounds agree
  within 5 cm (`native_equivalent`); a reused one takes the donor's placement.
- **What 0.26 cannot draw** (parallax, detail maps, the donor's height fog and sky): left
  out with a note, never faked per spot; where it matters, the donor's own technique is
  fitted in as a shader program behind the scene's marker (the lighting pack), proven by a
  headless load first. The pond's `volume_fog` is the same program in both builds and
  needs no change.
- **A new map comes finished** (`release/content.tsv`'s header): released edit lists do not reach it. Its pack or a
  list of its own gives it the Keeper's pool (`scripts/artefact-keeper/make_edit.py`), water steps, room acoustics,
  modes and whatever the other maps got from theirs.
- **A pack version that changes a project's object count** breaks the edit lists that
  append to it by count: `artefact-keeper-1.json` carries `expected_counts` for the four
  `v069d_level_01` projects (and FFA's `day_8` is a copy of `day_4` made by an edit list).
  `release/build` stops with "expected indexed table of N"; move the counts in the same PR.
- **`mie_fog_base_height` stays an integer** (`release/build`'s type check): a marker is a
  whole number.

## Checking against the donor

- **The rig** (`<rig>`: its tools, kept outside the repository with the map's work; a
  Python with pillow and numpy, `python3 -I`):
  - `ref069.py batch POSES --map <key> --out DIR`: 0.69d itself, the project loaded as the
    login scene (`--level level_01/day_tdm`, `level_01/day_br` for the battery modes);
  - `ref026.py start|shot|stop --runtime DIR`: the port, in a runtime of its own;
  - `compare.py --dirs REF PORT -o OUT`: side-by-sides with mae, ssim, luma, sharpness.
- **The final check is the sweep** (owner, 2026-10-31): about 100+ generated locations,
  flagged by region, not a handful of chosen views.
  - `sweep_poses.py --work <bundle> --content <content dir>` writes
    `<rig>/../poses-sweep.json`: interiors from the probe and light volumes,
    roofs, the fog, the horizon (the backdrop), terrain overlay edges, every mode object,
    spawns; cameras inside geometry or buried are skipped (`geoq` ray-casts the collision).
  - The port's shots: `srp-026g/scripts/capture/capture.py` (exe patch 176, `capture.md`:
    straight into the map from a replay with nobody in it, no server or input; at most 64
    poses a run). The camera-hook rigs refuse an exe with patch 176 ("apply_camera bytes
    differ"). Vostok (v0.69)'s run of it over the kept poses: `vostok-069d.md`.
  - `sweep.py run --build <name> --content <content dir> [--fresh]`, then
    `<rig>/../report-<name>/index.html`, worst first, with black / dark /
    hole / cast / gap flags on an 8 x 6 tile grid. `sweep.py compare --build <name>` redoes
    the report from the shots taken.
  - **0.69d reference shots are taken once and kept.** Each lands in
    `ref-sweep/ref-<project>/` and is filed in `sweep-ref/<project>/<pose key>.png` as it
    is shot; a later run only shoots poses it has no shot for. Only the port is re-shot
    each iteration: `--fresh` drops the port's shots alone. Never delete or re-take the
    reference shots.
  - **Rudnya's reference is closed** (owner, 2026-10-31): 0.69d never starts again for
    it. The check is `<rig>/../poses-kept.json`, 112 poses: the 47 of
    `poses-rudnya.json` (`shots/`), the 37 fix poses (`shots-fixes/`), the 24 battery-mode
    poses cached from `level_01/day_br`, each with its kept shot as `ref`, and 7 with none
    (the Research units, spawns). Run it port-only:
    `sweep.py run --no-ref --poses ../poses-kept.json --build <name> --content <dir> --fresh`;
    the poses with no 0.69d shot get `port_only.py <port shots> ../poses-kept.json`
    (near-black tiles, sky where a wall or the ground should be). A spot the kept poses
    miss is checked from the port alone.
  - Fix what it flags at its cause, rebuild, rerun, until nothing serious is flagged.

## The machine

- No capture while the owner's game runs: wait for
  `! pgrep -f '[s]urvarium_skhid.*\.exe'` (the bracket keeps the loop from matching
  itself; a plain `pgrep -f survarium_skhid` never ends). The rig waits by itself and stops
  a session the moment the owner starts a game; after such a stop it starts again only
  after 10 minutes with no game ("waiting for 10 quiet minutes": test games come in
  bursts, and each one killed a session that takes minutes to load). When the coordinator says no captures,
  start none at all.
- At least 2.5 GB of VRAM free (`nvidia-smi --query-gpu=memory.free --format=csv`).
- Never touch `private/rudnya-preview` or `private/rudnya-local`: the owner's test setup.
  The coordinator swaps builds in.
- Headless only: Xorg with the dummy driver at 60 Hz plus openbox (Xvfb's 0 Hz crashes
  DXVK), unset `WAYLAND_DISPLAY`; nothing opens on the owner's display.
- No whole-disk `find`, no `git stash`, no `pkill -f` with a pattern your own shell matches.
- Commit with `git -c core.fileMode=false commit` on `/mnt/hdd` worktrees, no AI trailer.
