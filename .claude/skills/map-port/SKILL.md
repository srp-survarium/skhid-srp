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

## One branch for the 0.69d maps

Every 0.69d map pack (rudnya-069d, vostok-069d, school-069d, cologne-069d, and water-069d) is
built **only from resource-porter `port/069d`**, the lighting pack three-maps-021-lighting only
from **`port/069d-lighting`** (owner, 2026-11-29: fixes kept going missing when each map was
built from its own branch of a stack).

- A fix to a 0.69d rule is a resource-porter PR **into `port/069d`** (or `port/069d-lighting`),
  never into a map's own branch (`feat/rudnya-069d`, `port/vostok-v069`, `port/school-v069`,
  `port/cologne-v069` are history now). After it merges, the maps it changes are rebuilt from
  `port/069d`: every map gets the rule, none is left on an older one.
- Build the 0.69d maps in `release/content.tsv` order (Rudnya, Vostok, School, Cologne), each with
  the packs built before it as `--shared-pack <pack folder>` (resource-porter #126): a texture an
  earlier pack ships with the same bytes and options is drawn from it, not copied, and the
  bundle's `shared-packs.json` lists the packs it then `requires` (put them in pack.json's
  `requires`; from-bundle does not) and records as `shares <id>@<v> <earlier id>@<v>` rows of
  `release/pack-sources.tsv`. A rebuild of an earlier map means rebuilding the later ones against
  it: the `pack-sources` check fails while a later pack's row names an earlier version than the
  one listed.
- Before a pack ships, rebuild it from `port/069d`'s tip and diff it against the listed version:
  every differing file is explained by a rule (a commit), as the 2026-11-29 one-pipeline
  comparison did.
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
   templates come from; checked by sha256; for a 0.69d map, from a `port/069d` checkout):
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
   binary); keep `.description`/`.notes` in its `pack.json`.
4. **The manifest row:** `pack <id>@<version> <sha256 of pack.json> <description>` in
   `release/content.tsv`. `pack.json` lists paths, not contents: a rebuild with the same
   file list keeps its sha, so a changed pack for a release gets a new version.
5. **The content:** `release/build-content <revision> --slow --out <dir>` from the skhid worktree
   with the packs folder named: `release.env` sets `SKHID_PACKS_DIR` itself, so wrap it,
   ```sh
   # release-modes.env
   . <main checkout>/private/release/release.env
   SKHID_PACKS_DIR=/mnt/hdd/Projects/rudnya-069d/packs-modes   # <id>-<version> -> the pack
   ```
   and run `SKHID_RELEASE_ENV=<that file> release/build-content 39 --slow --out <content dir>`.
   The folder holds `resources.db.patch_<rev>` and `server-game-data.db`: the coordinator or
   the owner swaps it into a local game; never assemble one by hand.
   A later fix of the pack's files only (its tables and configs as they were): `tools/test-patch
   <setup> <packs>/<id>-<version>` packs what differs into the setup in a minute.
6. **Ids** (check stock, every published patch, every pack and parked branches):
   - `maps_dict` id (204; the server reads maps from the game data, not from code);
   - level, `match_making_params.map_id` (14): names, room tiles and play counts key on it;
   - loading-screen id (30), `st_level_<n>_name`, `st_srp_map_*`, the lobby tile and
     loading picture (`flash/lobby_menu`), the minimap;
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
    manifest (on `port/069d-lighting`) and a new version of that pack in the same skhid PR;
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
- **A pack version that changes a project's object count** breaks the edit lists that
  append to it by count: `artefact-keeper-1.json` carries `expected_counts` for the four
  `v069d_level_01` projects (and FFA's `day_8` is a copy of `day_4` made by an edit list).
  `build-content` stops with "expected indexed table of N"; move the counts in the same PR.
- **`mie_fog_base_height` stays an integer** (`build-content`'s type check): a marker is a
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
  - **A donor map is shot once** (owner, 2026-11-16), whatever the build (0.11, 0.21d,
    0.31a2, 0.46c2, 0.69d): its reference shots are kept for good and every later sweep,
    by any worker, reuses them. Only the port is re-shot each iteration.
    - One shared store on the root disk:
      `~/Projects/survarium/donor-refs/<build>/<project>/<pose key>.png`, plus the pose
      file they were shot from. A rig reads it before it starts the donor and shoots only
      poses with no shot there; it never keeps a private copy.
    - A pose is the same pose when its position, direction and field of view are; keep
      a map's pose keys stable across builds of the port, so the store keeps matching.
    - `--fresh` drops the port's shots alone. Never delete or re-take reference shots;
      a wrong one is replaced only on the owner's word.
    - The port goes pose by pose (owner, 2026-11-17: "just get a single shot, compare it,
      fix, iterate until that single shot is done, then go to the next one"). Keep one port
      session running (`ref026.py start`) and for each pose in turn: shoot it, compare it
      with its reference, and when it is flagged, fix the cause, rebuild, restart the
      session if the fix needs it, and shoot that pose again until it is clean. Only then
      the next pose. No batch re-runs; a pose already clean is not shot again unless a
      later fix can change it.
    - Rudnya's 0.69d shots (`ref-sweep/ref-<project>/`, `sweep-ref/<project>/`) predate
      the store and stay where they are.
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

## Local recordings

Every port capture match must record worlds into the main checkout's
`private/world-corpus/local/<map-config>/`: set `SRP_RECORD_DIR` to that folder
and `SRP_RECORD_MIN_PLAYERS=1` on the server process, not only in the shell that
starts the rig. Confirm a recording was written. After the local match, run
`tools/check world-check` with the candidate's composed game data and the whole
corpus; record any historical refusals separately from the new map's worlds.
A screenshot sweep without a recording does not satisfy the map's world check.

## The machine

- Unless the owner explicitly allows captures alongside their game, wait until `~/.cache/skhid-owner-game.sh`
  prints nothing. It matches a game exe's argv[0] only. Never match whole command lines
  (`pgrep -f '...survarium_skhid.*\.exe'`): other sweeps' `flock` and `--exe` arguments
  and local srp servers match too, and the queue waits forever (2026-11-16: a sweep held
  the GPU lock six hours on its own and its neighbours' command lines).
- Up to three captures at once on the machine (owner, 2026-11-17: "we have enough GPU for
  both at the same time"): every capture session runs under `~/.cache/skhid-gpu-slot.sh`,
  which holds one of three slot locks while at least 2.5 GB of VRAM is free.
- Captures are silent (owner, 2026-11-17): start each capture client with
  `. ~/.cache/skhid-capture-env.sh` (Wine without its audio drivers);
  the final client environment must retain disabled Wine audio drivers and
  `ALSOFT_DRIVERS=null` and the capture-only `ALSA_CONFIG_PATH` null-device config
  (Wine can still open ALSA directly despite the driver/OpenAL settings). Set capture
  game volumes to zero too. Do not overwrite these settings
  in the launcher. Verify the running capture has no audible PipeWire stream; ALSA
  nodes can keep the process id on their `client.id` object, not on the node itself.
  `~/.cache/skhid-mute-captures.sh` also mutes any capture stream it finds. By default the rig waits by itself and stops
  a session the moment the owner starts a game; an explicit owner allowance for concurrent captures overrides that guard; after such a stop it starts again only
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
