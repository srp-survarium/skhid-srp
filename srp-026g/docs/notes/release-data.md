# What a release is made of

How a release is made and shipped is the `skhid-release` skill (`.claude/skills/skhid-release/SKILL.md`); each
command of `release/` says what it does with `--help`. This is what stands behind them.

## How the game gets its content

- The game mounts the stock `game/resources.db`, then every
  `game/resources.db.patch_<n>` that exists, n = 1…255 ascending (gaps are
  normal). A later patch overrides files of earlier ones and adds new files;
  a patch can't delete. `n` is the **revision** the patch was released in.
- The updater asks the game server for `GET /patches`
  (`{"patch_12": {"sha256": "…", "urls": ["…", "…"]}, …}`), downloads the
  missing ones from the first URL that gives each, checks every patch's
  sha256, deletes local patches not in the list, and keeps PLAY off until
  all match. It hashes a patch file only when it changed (its size, time
  or file ID), the list changed for it, or its last hash is a week old;
  `updater_skhid.exe check` hashes them all (the repair).
- Updater 0.3.0 reads `urls`; 0.2.0 reads only `url`. The release that
  ships 0.3.0 ships the ZIP and the server (which lists `urls`) together:
  a 0.2.0 asks for the overlay first, installs 0.3.0, and leaves the patch
  step to it (the launcher restarts it at once); it never reads the new
  list. A rollback past it puts 0.2.0 back the same way (0.2.0 cannot
  read the list 0.3.0 kept beside it, so a start without the server keeps
  PLAY off until 0.2.0 has run once with it).
- The **patches server** is plain file storage: `$SKHID_PATCHES_URL`
  (files in `$SKHID_PATCHES_DIR` on `$SKHID_PATCHES_SSH`). Patch files there
  are never deleted or changed.
- The **game server** runs on `server-game-data.db`: the files it reads,
  built by `srp-game-data build` from the stock `resources.db` plus the
  list's patches with their URLs, on the release PC (the live host never
  stores the stock db). It serves `/patches` from what that file records,
  so it can only advertise the patches it runs on; it refuses to start when
  `SRP_MIN_PATCH_REVISION` is below its highest patch, or when srp.db or
  its code name what the data lacks. Every map, its modes, respawn points,
  battery containers and names come from that file (format 4: the gameplay
  files, each project's `server_objects` and the client objects a world saves,
  the texts of the game's twelve languages); srp and the file
  go out together (a format the image does not read stops its start, and
  the rollback puts back both).
- Login, lobby, match and web are one process (container `srp26-srp26-1`):
  a restart ends every match and drops every lobby link; games reconnect by
  themselves. A planned maintenance lives in its memory: a restart ends it.

## One resources.db: the base (release/base.tsv)

Players' games mount the stock `resources.db` and every patch of the list
over it; by revision 87 that was 67 patches and 28.1 GB for 17.3 GB of files
the game sees. A **base** is one archive of exactly those files (for each
path the last patch's file, files of the same bytes stored once), which the
games of the next release mount as their `resources.db`; the list starts
anew over it. Nothing else changes: the patch of revision n is still
`resources.db.patch_<n>`, the exe requires the listed patches, the server
data is built of what players mount. Players of the release before download
nothing for it: their updater makes the base of the files in their folder
and takes it only with the recorded sha256; a new player downloads it
(`client/updater/README.md`, "The base").

It is made between two releases, in two commands and a PR; the release
after it ships it by itself:

```sh
release/build-base [--revision <n>] --out <new folder>   # reads only: makes and checks it
release/upload-base <that folder>                        # publishes it, writes the lists
```

Every patch carries only what players lack (the owner, 2026-12-12: "so they
don't fight"): `release/build` packs only files whose bytes players do not
have at their path (an overwrite, as a new lobby movie, ships whole), the
archive writer stores each content once, and `srp-game-data fresh` refuses a
patch that breaks either (release/build runs it on every patch). Over a base, players' files are the base
and the patches over it.

With a base the ZIP brings the original exe and splash image: a new player
downloads the base alone, never the 2.9 GB game archive.

What the base leaves out: the `drop` rows of `release/content.tsv` (a path or
a folder/, e.g. a retired map's files). `build-base` passes them to
`skhid-compact` and `srp-game-data same` and records them as `base.tsv`'s
`leave-out` rows; the ZIP's `updater_skhid.base` carries them; each must
cover a path of the archives. `release/build` never packs what a drop
covers.

Release 96 (the owner, 2026-12-13) is the first, with nothing else in it:
its base is everything up to patch_95 (`build-base --revision 96`, after 95
is out and patch_95 is in the list), the next patch is `patch_97`, and every
old patch is retired at it. The run:
  1. `build-base --revision 96 --out <hdd folder>` (reads only);
  2. `upload-base --dropbox-only <folder>`: the base on Dropbox alone (the
     patches server has no room beside the old patches), `base.tsv` written
     with every patch retired (`-`), `patches.tsv` emptied; commit by a PR;
  3. on the owner's go, the release (no patch in its folder): the swap, the record,
     then `retire-patches`: the old patches deleted on the patches
     server and Dropbox, the base put on the patches server in their room.

- `build-base` makes `<folder>/resources.db.base_<n>` (n the list's highest
  revision) of the stock db and the list's patches with `skhid-compact`,
  the players' updater's own compaction built for this PC, then
  `srp-game-data same` reads it back with the repo's other reader against
  those archives: every path, the same bytes, no other path, the same empty
  folders, no byte that is no file's. Anything else stops it. It needs the
  base's size free in the folder (17.6 GB: put it on /mnt/hdd) and
  reads about 60 GB. Run it with nothing else heavy.
- `upload-base` uploads it to the patches server (and Dropbox), asks the
  URL for it whole, then writes `release/base.tsv` (the base's row; the
  stock db's; the list's rows, which are what it is made of) and takes every
  row out of `release/patches.tsv`. **Commit both by a PR.** The patches the
  base is made of are retired in `base.tsv` (`-` for their URLs) but for the
  newest ones (`upload-base --keep-patches`, 6 by default; the owner,
  2026-12-13: "leave past 5-6 patches there, so people who didn't update for
  a bit didn't have to redownload everything"); the release that ships the
  base deletes the retired ones after its record (`retire-patches`). A player who lacks only kept patches downloads them
  and makes the base; one who lacks a retired one downloads the base. This
  PC keeps them all in its patch cache: build-base and build-site read
  them (the retired ones can no longer be downloaded).
- The next release then goes as any: `release/build <revision>` starts from
  the base and the offered patches; `build-server-db` builds the data of the base
  (`db resources.db.base_<n>` in its provenance, so srp answers `/patches`
  only to `?base=<n>`); `build-zip` puts `updater_skhid.base` and the
  base's row for `Skhid-without-updater.bat` into the ZIP; `build-torrent`
  takes the base as `game/resources.db`; `release/publish` checks the base's
  URLs and that the ZIP and the data name the same base.
- **That release brings a patch** unless the base is of its
  own revision (`--revision`, as 96): its exe requires the patches over the
  base, and a folder whose db is not the base yet has none of them (the
  updater fetches them only over the base). That is what stops a game
  started by hand on the old files. A base of the release's own revision
  holds nothing those files lack, so it needs none.
- A patch of the base retired later: its row in `base.tsv` gets `-` for its
  URLs (the next ZIP then names it without addresses); an updater that
  lacks it downloads the base whole.
- This PC keeps the stock db and the patches of `base.tsv` in the patch
  cache: `build-base` and `build-site` read them; once retired they are
  nowhere else (keep ~/.cache/skhid-release/patches).
- A rollback of that release hands the old ZIP and data out again: a game
  already on the base then downloads the old patches over it (they show the
  same files over the base as over the stock db), 22 GB for whoever updated
  in between. Roll forward instead when players have updated.
- A base over a base is not built (`build-base` says so).

## What is offered: release/patches.tsv

The files players get are an explicit, committed list:
`release/patches.tsv` (live) and `release/patches-test.tsv` (test), one
`<name> <sha256> <size> <urls>` row per file, tabs between, the patches in
revision order. `<urls>` is the file's URLs, one space apart, in the order
the players' updater tries them. New rows use the patches server's URL
(`$SKHID_PATCHES_URL/<name>`: every patch row has it, the release downloads
and builds from it). Existing rows retain their mirror order; add new
mirrors only when requested. There are 1 to 8 URLs, none twice. The server data is built of exactly those rows and `/patches` offers
exactly those (with the mirrors of `mirrors.tsv`, below); a file on the
patches server that is not listed is offered to no one.
The release's record (`release/publish`) adds the row of its patch. A row's patch is
never changed (a published patch is never replaced; a fix is the next
revision); only its URLs may be. `release/publish` checks every row against
the patches server (size, sha256) and every URL of it (below): the
patches server's must give it; another that does not is a WARNING (players
move on to the next URL), a problem only when no URL of the file gives it.

**The game's archive** is a row too, of `release/game.tsv` (the same form,
for the live and the test environment alike): `survarium-026g.7z`, the pinned
build-2777 archive (2906544103 bytes, the sha256 of
`client/updater/logic/src/game.rs`; never changed), its URLs in priority
order, any host first (the patches server's, archive.org's, Google
Drive's). The server data names it (`srp-game-data build --game "<row>"`),
srp offers it at `/game` (not in `/patches`: Skhid-without-updater.bat takes
every member there for a patch), and `release/build-zip` builds the list's
`/patches` and `/game` into the updater (`SKHID_BUILTIN_PATCHES`,
`SKHID_BUILTIN_GAME`) and writes its rows into Skhid-without-updater.bat
(`make_client_026g.py --downloads`): both use them when the server cannot
be reached (a provider that blocks skhid.link). Its URLs are checked by their
first bytes only at a release (200 or 206, not a web page, the size, a 7z
archive's start): `release/add-mirror` downloads a new one whole.

**Mirrors, at once.** `release/add-mirror [--test] [--first | --at <n>]
<file> <url>` (`<file>`: `resources.db.patch_<n>` or `survarium-026g.7z`)
downloads the file from `<url>` as the updater does (up to 5 redirects,
http and https only), checks it is not a web page and has the row's size
and sha256, and, under the release lock and after a y/N, puts the row
`<file> <url> [<n>]` into srp's `mirrors.tsv` in its data volume (the live
host through the jump host; `--test` the test environment): srp reads it
again when it changes and adds its rows to the release's URLs of the file,
in their order, each after the URLs so far or as the n-th (`--first`, `--at
<n>`: the place among all the file's URLs, the release's too; use the requested
priority for a new mirror, with 8 URLs a file in all). A bad row (a file the release has not, a URL the
updater would refuse, past 8) is logged by srp and skipped; it never breaks
`/patches`. `release/add-mirror --remove <file> <url>` takes a row out.
To build a URL into the next release too (the updater's and the .bat's own
addresses), add it to the file's row of the list in a PR. For **Google
Drive**, share the file with "anyone with the link" and add
`https://drive.usercontent.google.com/download?id=<id>&export=download&confirm=t`
(the id of the link `.../file/d/<id>/view`): the `drive.google.com/uc`
form answers a large file with a "cannot scan for viruses" HTML page, which
the updater and the scripts refuse; a Drive file also has a daily download
quota, past which it answers a "Quota exceeded" page (2026-11-01: every new
player's game download), which the updater logs and moves on from. The
updater tries the URLs in order and moves on at any failure (a timeout, no
connection, another status, a web page, too slow, cut short, another
sha256), each a line of its log; PLAY stays off only when every URL
failed. The game's archive is gone on from at the next URL (`Range`); a
patch is fetched again whole.

The checks of every URL (`release/publish`, build-server-db,
add-mirror) download it whole once (streamed into its sha256,
nothing kept; stopped only by a stall: under 10 KB/s for 2 minutes) and keep the result per (URL,
sha256) in `~/.cache/skhid-release/patch-urls.checked` (`$XDG_CACHE_HOME`
if set): later runs ask such a URL for its first bytes only (200 or 206,
not a web page, the row's size when the answer gives the whole file's
size, the archive's `little-endian` header, or a 7z archive's start). A mirror whose file was
replaced since by one of the same size is not seen so (the updater's
sha256 check still refuses it, and moves on to the next URL). Delete a
line, or the file, to have a URL downloaded whole again.

A new patch's Dropbox address exists only after its upload, and the folder is
built before. So the server data and the updater of its own release know the
patches server's address alone; srp gives players the Dropbox one, first, from
a row of `mirrors.tsv` that the swap writes, and the record writes it into
`release/patches.tsv`, from where the next release has it built in and takes
the row out. Until then an updater that cannot reach our site at all has only
the patches server's address of that one patch (and the torrent).

## The bots' data files: release/bot-data.tsv

The bots read private data from the data volume's `mapdata/` folder: the
maps (`<project>.mapdata`, game data), the routes humans took
(`bot-routes.json`, play 17, Cut, Crossfire), the leaves (`bot-leaves.bin`) and
the grass (`bot-grass.json`). They were copied by hand, so what live had was nobody's
record: on 2026-10-26 live had **no routes table at all**, while every bench
had one. `release/bot-data.tsv` now lists what was benched (the ledger's F2,
F3, F7): one row a file, its path under the volume, sha256 and size, and the
file's name in the owner's folder when it is called otherwise there. The files
stay out of git; **`$SKHID_BOT_DATA`** (release.env) is a folder laid out as the
volume (`mapdata/level_01_day_2.mapdata`, ...; the owner's private folder
with its `mapdata/` and `bot-routes/` works as it is).

`release/build-server` puts the files that are new in the list since the last
release into the release's folder, from `$SKHID_BOT_DATA`, and says which it
lacks. `release/publish` compares the list with the volume's own files (a read),
names before the go each map that would lack its files, stages what the volume
lacks and, at the swap, with srp26 stopped, copies
them into the volume (the owner and mode of `srp.db`; an atomic rename; the old
ones kept in the folder as `old-bot-data/`, `bot-data.log` says `replaced` or
`created`). A failed check rolls them back with the rest (`rollback.sh`: the
old files copied back, the created ones removed). A file the volume has
already, put there by hand, is not needed on the machine that builds.

```sh
release/bot-data check [<folder>]                  # each file as listed (default $SKHID_BOT_DATA)
release/bot-data add <folder> mapdata/x.mapdata    # a new benched file: a row (commit the list)
release/bot-data add <folder> mapdata/bot-routes.json=bot-routes/routes-3d.json
release/bot-data add --replace <folder> <path>...  # a newly benched file with other bytes
release/bot-data list
```

`check` and `add` also refuse a `bot-leaves.bin` or `bot-grass.json` that
leaves out a map the bots play on, and name the command that adds it.

**The built maps: when a rebuild is needed, what is kept.** A built file is
named by its key, and the server reads no other name:

- the grid's: the grid rules' `*_ALGO` numbers (not the builder's source: the
  `bot-map-keys` check fails when `SRC_GRID`, its digest, moves with no
  `*_ALGO` bump, against `srp-026g/crates/mapdata/built-keys.tsv`), what the grid
  reads of the map file (`MapData::grid_inputs_digest`: the shapes, not the
  zones, anomalies, artefact cores or armor), the spawns, the server tuning's
  grid body, and a **fixed** fastest bot (`GRID_FASTEST_LEVEL` 1.11,
  `bots/tuning/grid.rs`);
- the sight tree's: `SIGHT_ALGO`, the map's bullet triangles and armor;
- the tactics': `TACTICS_ALGO`, the map file, the grid key, the hazard defaults.

**No key reads the server data**, so a content patch moves none (revision 84's
did, when the grids flew the data's fastest kit). `srp-build-maps` still checks
that kit (`bot_skills::fastest_bot_movement_level`) against the band 1.00-1.20:
outside it, its start line and `release/build-server` say `WARNING ... fastest bot
movement level ... OUTSIDE the band`. The files stay right; the grids' fastest
flight then stands for a speed no bot has, and a new constant is a full rebuild,
a decision of its own. `SRC_GRID`'s outside part (what the guard compares, and
the bench cache's names) is the pinned toolchain (the `rust-bin` line of
`srp-026g/flake.nix`), the workspace's `[workspace.package]` and `[profile*]`
sections, the `--cfg` flags, and the `Cargo.lock` entries of the crates a
reached item names (for the grid: none): a lock-file or dev-shell change moves
no digest.

`release/build-bot-maps` starts from the previous build's grids: each grid name
this build asks for that `$SKHID_BOT_DATA/mapdata/built` holds is taken (a hard
link, as `SRP_BUILD_MAPS_REUSE`; set it empty to build every file), read back
and checked by its digest like any built file; only the missing grids are
built, and a grid that does not read back is built again with a WARNING. The
sight trees and tactics are built every time: their keys hold only
`SIGHT_ALGO`/`TACTICS_ALGO` for their own code, not a digest of it, and they
take seconds a map. So a tactics-only, sight-only or zone/anomaly/armor-only
change builds no grid (minutes in all), one map's new shapes that map's grid,
and a grid rule's `*_ALGO` or the grid body the 16 grids (hours); a code change
that bumps no `*_ALGO` (re-recorded) renames nothing. Names no
offered map asks for are not taken and leave the list; the old folder is moved
aside (`mapdata/built.<UTC stamp>`), never deleted. Its log ends with `reuse:
<n> grid file(s) taken and read back, <n> built (...), <n> refused and built
again`.

**Routes caveat:** on `main`, srp reads a routes table only when `SRP_BOT_ROUTES`
names one (`driven.rs`); there is no default file and it takes format 1 only,
while `routes-3d.json` is format 2. So `mapdata/bot-routes.json` is put in the
volume by the release but is **not read** until `feat/bots-tiers-combined` lands
(its `DEFAULT_FILE` `<MAPDATA>/bot-routes.json`, formats 1 and 2). The 16
`.mapdata` files take effect at once.

A new data file is one row; whoever lands its behaviour adds it
with the PR that benched it. **The maps' built grids, sight trees and tactics**
(`mapdata/built/`, srp's cache, keyed by this checkout's grid, sight and tactics
rules and the map file) ship as rows of the list: `release/build-bot-maps` builds
every offered map with `srp-build-maps` (a full build: 1-3 h a map on a 32-core
PC; with the grids' job memo, below, only what changed) and lists its files;
commit the list. The server builds
nothing at load (`SRP_BOT_MAPS_BUILD_AT_LOAD` unset), so a map without its files
has no Player vs Bots from the swap (revision 84 went out with a moved key: none
of the 16 maps was offered). `release/build-server` writes down the three names
each offered map needs (`srp-build-maps --files`), and `release/publish` looks
for them on the live server and names each map that would lack one, first thing
under "know before you say yes".

### Rebuilding the bots' maps (release/build-bot-maps)

**Is a rebuild needed?** Only when a map's keys moved. A built file is named by
its key; the key holds the builders' `*_ALGO` numbers (not their source: the
`bot-map-keys` check fails a builder change that bumps none), the map file, the server tuning's
grid switches and the bot body, which flies a fixed fastest bot level
(`GRID_FASTEST_LEVEL`, 1.11: no key reads the server data, so a content patch
moves none). Two ways to see it before the long builds:

- `tools/check bot-map-keys` (in `release/precheck`): this tree's digests
  against the live release's tag; it fails when they moved while
  `release/bot-data.tsv` still lists that release's files.
- The names themselves, with the server data the release ships:
  `SRP_GAME_DATA=<server-game-data.db> srp-build-maps --files
  $SKHID_BOT_DATA/mapdata level_01/day_2 ...` prints each map's grid, sight and
  tactics file names (and, on stderr, the fastest level and the walk cap the
  grids fly); a name not among the list's `mapdata/built/` rows needs a build.

**The grids' job memo makes a rebuild incremental.** The flying passes of a
grid's build, its memo sites (`rim.line`, `rim.aimed`, `gap.flown`, `gap.clip`,
each with a `.fast` twin for the fastest kit, `walk.gait`, `walk.link`,
`walk.bridge` for the walk check's bridges, `press.scan` and `press.fast` for
the narrow jumps, the risers, the walk gait's presses and the rim jumps'
re-anchored crouched take-offs, `window.leads`;
`srp-026g/crates/mapdata/src/grid/memo.rs`),
keep each job's result on disk under a key of all the job reads: the site's own
source digest, the map's play area, seeds and spawns, the controller's settings,
the body fields the site's code names (`mapdata-srchash`'s `SITE_BODY`), the
site's context, the item, and the item's window: the grid's floors and the
world's faces and parts in the job's box. A job whose world queries leave its box
is not stored; it runs in every build (`escaped` in the memo's table). A rebuild
takes the results whose keys did not move and runs the rest; the files are the
full build's, byte for byte. `release/build-bot-maps` does this by itself:

- The memo's folder is `$SKHID_GRID_MEMO_DIR`, else
  `~/.cache/skhid-release/grid-memo`, outside the checkout, kept from release
  to release. Nothing removes it; it grows by what each build runs (the
  bench's memo for 16 maps is about 14 GB). A folder for each world's global
  inputs is in it.
- Its mode: `write-only` when the folder is empty (every job runs and is
  stored: as long as a full build), else `verify=0.02` (the stored results
  taken, 2 % of them run again and compared). `SRP_GRID_MEMO=off|use|
  verify=<0..1>|write-only` overrides it. The script says which, and each map
  prints `<map> memo: H of N jobs taken, M run, V run again and equal, E
  errors (<folder>)` and a line a site.
- **The first build on a machine is a full build**: the memo is local. To
  start warm, copy another machine's folder into it (the bench's
  `<grid cache>/memo/<world>/` folders are laid out the same: same body and
  map, same world folder name). Another developer's PC starts cold.
- **What moves every job of a map** (the rebuild is then a full one, memo or
  not): the play area, seeds or spawns; the controller's settings; a body
  field every site names (the radius, the step, the heights). **What moves
  few:** the fastest walk cap alone (a new `GRID_FASTEST_LEVEL`) runs again
  only the jobs that read it (the `.fast` sites,
  `walk.gait`); a grid switch only the sites whose code names it; a grid rule
  change only the sites whose source it reaches; a prop reshaped in place only
  the jobs whose box holds it. A prop added, removed or moved can also move
  some far windows' keys (the faces' tree splits at the median, and the order a
  window offers its faces in is in its key). The passes outside the memo sites
  run in every build. Measured on level_08/day_4 (4 cores, a busy PC,
  2026-12-05): a full build 3,634 s; after a fastest-cap-only change through
  the memo (`verify=0.02`) 695 s, after one grid switch flipped 547 s,
  each one's files byte-identical to its full build's.
- **`use` or `verify=0.02`: the owner's choice per release** (the default
  stays `verify=0.02`; `SRP_GRID_MEMO=use` before `release/build-bot-maps`
  skips the sample). The 2 % sample is about 85 s of a map's memo build:
  level_08/day_4, nothing changed but the escaped jobs, 4 cores (builder
  profile, 2026-12-06): `verify=0.02` 645 s, of which 55,955 sampled jobs
  run again beside the 44,180 escaped ones; with `use` the sample is not
  run. Over 16 maps that is roughly 20-25 min on 4 cores (an estimate from
  that one map). What the sample buys: a stored result whose key misses
  one of its job's inputs is found only by running the job again
  (`VERIFY FAILED at site ...` stops the map); with `use` such a result
  ships as it is. The sample is not a fresh draw: it is the jobs whose key
  `% 1,000,000` falls under the share (`Memo::run`), the same jobs every
  build of the same keys, so builds that repeat it do not widen it. What
  the identity runs prove (a memo build equal to the full build, byte for
  byte, on the maps run) is limited to what changed between the build that
  filled the memo and the build through it: the fastest walk cap in those
  runs. That a key holds everything else a job reads (a prop moved, a floor
  or a link edited) rests on the design: each job's window in its key and
  every query of its world out of the window marked as escaped (run by
  every build); the tests check it on small worlds. Choose `use` when the
  memo's keys have not changed since such a proof, the release changes
  nothing else the jobs read, and time matters; keep `verify=0.02` after a
  change to the memo or its sites, or to the maps.
- **Several maps at a time:** `SRP_BUILD_MAPS_JOBS=<n>` (unset or 1: one map
  after another) builds `n` maps at a time, the largest map files first, their
  job threads sharing `SRP_BUILD_MAPS_THREADS` places (unset: the threads the
  process may run on). The files are the same, byte for byte. Memory: 3 maps at
  a time peaked at 1.9-2.0 GB on 4 threads (about 0.7 GB a map). That figure is
  for 4 threads: every worker thread keeps caches of its own, and a build
  starts as many workers as `SRP_BUILD_MAPS_THREADS`, so a map's memory grows
  with the thread count. Before picking `n` on a host, build with the thread
  count it will use and read the peak (`/usr/bin/time -v`, "Maximum resident
  set size"). Time limit: a map's wall time stretches up to `n` times while
  `SRP_BUILD_MAPS_LIMIT_S` stays one map's limit (default 3 h): set it with
  `n` over 1 (`release/build-bot-maps` warns when it is unset).
- **Verify:** the read-back of every built file by a second store stays (step
  3 of the script); a `VERIFY FAILED at site ...` panic fails the map (a key
  that misses an input): build again with `SRP_GRID_MEMO=off` and report it.
  `SRP_GRID_MEMO=verify=1` runs every hit again (a full build's time) as a
  deep check. The test `a_prebuild_through_the_grid_memo_writes_the_full_builds_files`
  (`match-server`, `bots::maps`) shows a memo-`use` pre-build's files equal to
  a memo-off one's, byte for byte.
