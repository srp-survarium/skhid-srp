# One resources.db: the base

The owner, 2026-12-07, for release 89: "push a compact script which would compact all resources for
all players into one resources.db, and we will reset patches for the future, since now they are very
big"; "old players don't need to redownload the whole thing; for them this is just a compacting
script; new players get a single resources.db"; "we also get a chance to compact repeats that we
have already".

Release 96 is the first base (the owner, 2026-12-12: "start preparing compaction patch 95, its goal
is to compact and remove all unused content and dedup, we also retire 0.69 map versions for now from
it"; 2026-12-13: it is release 96, nothing else in it, of everything up to patch_95). His rules for
it: a player of any earlier revision ends with one compact `resources.db` of everything up to 96; a new player downloads that one file, never the stock db and patches; old
patches are retired later, and a folder whose way needs a patch no longer offered downloads the base
whole; the numbers are not reset (the next patch is `patch_97`: "this incrementalism might solve some
problems in the future", over the earlier "reset patches"); with too little disk the player chooses
between freeing space and trying again, and deleting the old resources to download the base, each
with its size, never a half-made base, in every language the launcher has.

Where each part is: the compaction `client/updater/logic/src/compact.rs` (and `skhid-compact`, the
same code for the release PC); the updater's step `client/updater/exe/src/base.rs`, its file
`logic/src/base.rs`; the check `srp-game-data same` (`crates/resources-db`); the release
`release/build-base`, `release/upload-base`, `release/lib.sh` (`read_base_list`), the skill's "One
resources.db: the base"; the server `servers/web-server/src/patches.rs`. The player's view:
`client/updater/README.md`, "The base".

## What players have, and what the base is (measured on revision 87's files)

| | bytes | |
|---|---|---|
| the stock `resources.db` | 6,285,533,906 | 78,961 nodes, table 10.3 MB |
| 67 patches (12 to 87) | 21,859,069,541 | their tables 27.9 MB in all |
| **on a player's disk** | **28,144,603,447** | 68 archives mounted |
| the files the game sees | 20,399,984,544 | 270,135 paths |
| of them, the same bytes at several paths | 3,103,856,555 | 166,280 paths in 30,733 groups |
| **the base** | **17,331,619,829** | one archive, 134,588 stored files, table 35.5 MB |

So 10.8 GB (38 %) less on disk (files a later patch replaced, and bytes stored more than once), one
mount in the place of 68, and one table of 35.5 MB in the place of 68 tables of 38.2 MB. Revision 88's patch (1.57 GB) is not in these numbers: the base is made of
the list as it is when `release/build-base` runs.

The same bytes at several paths, by kind: textures 1,268 MiB, models 900 MiB, shaders 638 MiB,
sounds 86 MiB, animations 40 MiB, the rest 25 MiB. The largest groups:

| paths | each | saved | what |
|---|---|---|---|
| 326 | 349,649 | 108 MiB | `textures/character/human/camo/atlas/camo_atlas_*_nmap.dds` |
| 325 | 174,889 | 54 MiB | `.../camo_atlas_*_smap.dds` |
| 25 | 1,398,225 | 32 MiB | one flat normal map (`door_selo_nmap`, `drova_nmap`, ported props) |
| 5 | 5,592,529 | 21 MiB | `textures/ported/v010b/ported/cs/*/detail/detail_grnd_asphalt_bump_terrain.dds` |
| 2 | 22,369,665 | 21 MiB | `sky_day_ao.dds` of v010b and v011e |
| 32 | 519,588 | 15 MiB | `models/weapons/coverage/centered_fitn_*_g3sg1.skinned_model/render/g3a3_s/converted_model` |
| 46 | 310,500 | 13 MiB | `models/weapons/ak_12/ak_12*.skinned_model/render/ak_12_sg/converted_model` |
| 78 | 135,498 | 10 MiB | `models/weapons/akmn/akmn*.skinned_model/render/akmn1sg/converted_model` |
| 385 | 22,662 | 8 MiB | `models/weapons/attach/coverage/fitc_*.model/render/picatini_lastochka_s/converted_model` |

These are counted from the tables (size and CRC-32 of each file); `release/build-base` reads every
path back when it makes the real file.

## Stored once: what the game's reader does (0.26g, build 2777)

Files of one size and CRC-32 are written once, and each of their nodes names that offset. Whether
the reader takes that:

- **The retail archive does it already.** 2,099 offsets of the stock `resources.db` are named by
  several plain file nodes, 11,513 nodes in all (144 nodes under
  `shaders/sm_4_0/offscreen_particle_lighting.ps/` at offset 5,791,886,324, size 23,368), besides its
  19,512 hard links. Every game since 2015 reads them.
- **The read path takes a node's offset and size as they are.** `vostok::vfs::get_file_offs<1>`
  0x47160 returns the u64 at the node's class + 8; its seven callers are the read order (0x10BDC3,
  0x10BDD8), the device manager's write and read (0x10FBFA, 0x10FCA4), `read_sub_fat` (0x46E77) and
  the texture cook (0x3E1A26, 0x3E1E17). `device_manager::process_read_query` 0x10FC70 seeks with
  both dwords (`SetFilePointerEx`, 0x401D0) and reads the node's size in one `ReadFile` (0x404B0)
  into the query's own buffer. Nothing is keyed by an offset: 0.10b's sector cache is written and
  never read here (device manager +2088h), a loaded resource is kept by node (+28h) and by path. The
  read order's predicate 0x10BCC0 (and patch 33's) calls equal offsets equal.
- **The CRC is checked on every whole read** (0x10FCEE: the engine's CRC-32 of the buffer against the
  node's, else "Resources archive is corrupted"), so each node at one offset must carry the right
  size and CRC: files of one size and CRC do.
- **The mount reads no file field.** `archive_mounter::mount_archive_to_parent` 0x43100 takes the
  table's size from the header, reads the table and 256 signature bytes (0x432A7), and turns its
  offsets into pointers (`recursive_fixup_node` 0x49520); no sort, no overlap or size check, no look
  at the archive's size. Offsets are 64-bit throughout, so 17 GB is as 6.3 GB.
- **The table** is one block of the "resources (unmanaged) allocator" arena (0xA800B4, 256 MiB;
  0x431B2), held for the run. The base's is 35.5 MB where the 68 tables were 38.2 MB.
- **One handle for a `.db`.** `windows_hdd_file_system::open` 0x40000 keeps the handle of the first
  path ending in `.db` and gives it for any such path: the base must be `resources.db`, the only
  `.db` the game opens.

Not established: the device's consumer thread in 0.26g (one thread in 0.10b); peak use of the
unmanaged arena in a match with the 35.5 MB table (95 MiB of 256 in the lobby today).

The rows are in `tools/re-kit/v026g` (`inferred.tsv`, `abi.tsv`, `abi_inputs.tsv`, `vtables.tsv`).

## How a folder gets it

| a folder | what the updater does | downloaded |
|---|---|---|
| the release before (stock db, every patch) | makes the base here | nothing for it |
| skipped a few releases (stock db, lacks only kept patches: the newest 6 at 96) | downloads the patches it lacks, makes the base | those patches |
| lacks a retired patch (older than the kept ones) | downloads the base | the base |
| new (no db) | downloads the base | the base alone: with a base the ZIP brings the original exe and splash image, the rest of what the 2.9 GB game archive gave (`make_client_026g.py --base`), and the updater and `Skhid-without-updater.bat` then find the game there |
| stock db, no patches; a db that is neither | downloads the base | the base |
| a patch of the base missing and retired (its row in `base.tsv` has `-` for addresses) | downloads the base | the base |
| the base already | nothing | nothing |

Made or downloaded, the bytes go to `game\.skhid-base.<sha256>.part`, are read back and hashed, and
only the recorded SHA-256 is renamed over `resources.db`. Then the patch step deletes the patches the
base replaced, lowest first, and fetches the list's.

- **The disk:** the base's size and 1 GB free beside what is there (18.4 GB), then 28.1 GB go.
  With less, the player is asked (the owner, 2026-12-07): free the space and try again, or
  continue: the old db and patches are deleted first and the base downloaded (17.3 GB, which
  always fits once a player of the release before deletes 28.1 GB; with fewer patches it may
  not, and then only "free X GB" is offered). Nothing is deleted without that choice
  (`client/updater/README.md`, "The disk").
- **The time:** each archive read once from its start to its end (the base keeps its files in that
  order: stock's first, then each patch's), the part written forwards, read back once: three passes
  of 17.3 GB. 10 minutes at 100 MB/s; two or three on an SSD.
- **A stop, a failure, a power cut:** before the rename nothing of the folder has changed; after it
  the db is the base. Any end of the old patches' row over the base shows the base's files (for a
  path a later patch has, the last patch is in what is left; else the base has it), and they are
  deleted from the lowest number up.
- **A game started by hand on the old files:** the release's exe requires the patches over the base
  (patch 49), which a folder gets only after its db is the base: "Cannot open resources.db.patch_<n>
  ... run the Skhid launcher again".
- **A program that does not know the base** (an old `Skhid-without-updater.bat`, never replaced):
  srp gives a list that goes over a base only to `GET /patches?base=<n>`, so it gets no list and
  starts nothing, where it would have laid the new patches over the stock db.

## The same bytes

One writer, one independent reader. `compact.rs` decides the archive from the sources' tables alone
(the header, the table in name order as `resources-db`'s writer lays it, the files' bytes in the
order they are read) and has no input but the archives. The release runs it, then `srp-game-data
same` (another reader, another crate) compares the result with the archives path by path and byte by
byte, and that file's SHA-256 is recorded. A player's updater runs the same code on its own archives
and takes the result only with that SHA-256. Storing by size and CRC-32 could merge two different
files that agree in both (expected 0.008 such pairs among revision 87's 270,135 files): the release's
check would find the path that reads back wrong and stop, and no folder is given that SHA-256.

`compact.rs` must go on writing those bytes while folders on the old files exist: a newer updater
that writes others makes them download the base instead (the SHA-256 decides, nothing breaks).

## What the base leaves out

`release/content.tsv`'s `drop` rows (a path, or a folder with its `/`): files that should no longer be
live. `release/build-base` gives them to `skhid-compact --leave-out` and to `srp-game-data same
--leave-out`, records them as the base's `leave-out` rows, and the ZIP's `updater_skhid.base` (form
2) carries them, so a player's updater makes the same file of the same archives. Each rule must cover
a path of the archives when the base is made. `build-content` neither compares nor packs what a drop
covers; over a base, the base's own rules say what players no longer have (a file made there is new
to them, so taking a rule out again brings the files back in the next patch).

Release 96 drops the 0.69 map versions (Rudnya, School, Vostok Radar Station and Cologne v0.69: their
projects, models, textures, material instances and Rudnya's water collision; 20,688 files, 1.42 GB of
the base). Their configs and `maps_dict` rows stay, so history still names them; the server finds no
project and offers none (`MapMode::is_playable`). Measured on revision 94's files: the stock db and
74 patches, 30.96 GB; a base of them, 17.60 GB with every drop row (19.15 GB without them). At
release 96 every patch the base is made of but the newest 6 (90 to 95; `upload-base --keep-patches`,
the owner, 2026-12-13: "leave past 5-6 patches there, so people who didn't update for a bit didn't
have to redownload everything") is retired: `base.tsv` names it with `-` for its URLs,
`release/retire-patches` deletes it on the patches server and Dropbox after the swap and puts the base
there in its room. A folder that lacks only kept patches downloads them and makes the base; one that
lacks a retired one downloads the base.

Not dropped, measured: what earlier pack versions left (build-content's "left", 33,613 files, 962 MB at
their paths; 18,020 of them named by no live file, but they are the same bytes as their new versions:
24 MB of the base), and textures no other file names (92 MB, the engine's own textures loaded by name).

## The numbers after it

Nothing is renumbered. The base of revision n holds the patches up to n (`build-base --revision`:
the release's own when it ships no patch, as 96); the next release's patch
is `resources.db.patch_<n+1>`, mounted over the base as before (the exe mounts `resources.db`, then
each `patch_<m>` there, m from 1 to 255). `SRP_MIN_PATCH_REVISION` and the exe's revision byte are
the release's, as at every release. The exe's required patches are the list's: those over the base.
The exe itself is unchanged.

## Not in this change

- **The base by torrent.** The revision's torrent has it as `game/resources.db` and shares it; an
  updater fetches it from its addresses or makes it, not from peers.
- **More mirrors of the base without a release.** Its addresses are those of `release/base.tsv`,
  in the ZIP; srp's `mirrors.tsv` adds to patches and the game's archive only.
- **A base over a base** (`release/build-base` refuses): `build-content` reads players' files as
  the patches over the stock db.

## Animations and misspelled names (measured, not changed)

`animations/` is 113 MiB of the 19 GiB. Its byte-identical files are 42.7 MiB (0.22 % of all), 64
of the 67 clip groups under `animations/single/weapons/srp_reload/` (`content_edit.py`'s
`retime_reload` writes one clip per stance and variant): the base stores them once without a change
of any name. Clips equal but for the exporter's padding (4 unread bytes of each 8-byte pointer
slot: the load fix-up 0x3B4EA0 writes the low dword and reads none of them) would give 0.65 MiB
more; clips with the same curves and other events (the four `idle_wpn_loby_6`, `idle_wpn_lobby_5`
and `idle_wpn_loby_5`) 1.06 MiB, and the format has no way to share curves (a clip is one image, its
events inside it). Neither is worth a change of game data.

`loby` for `lobby`: 18 clips (`idle_wpn_loby*` of ak, mp153, ppsh, rem870, tt33, pkp_pecheneg),
named by 782 path strings in 103 weapon configs and two `.user_animations` includes, by no string
of the exe; `ak/.../idle_wpn_lobby_5` exists beside `idle_wpn_loby_5` with other hand events, and
packs carry the old paths in whole configs (`weapon-variants-2` has 16). A rename is a content PR of
its own: an edit list over those configs, the packs' configs, and the old names left out of the base
(above). The search for references did not finish (models, particles, materials, sounds and the
Flash movies were not read), so no name is renamed here. `salellite_rotate` has one reference found
(`animations/viewer_scenes/satellite_rotate.avs`); `pick_lighting_luminace` is a string of the exe
and stays; the misspelled art folders (`spectordr`, `chemikal`, `midle`, ...) are named by hundreds
of cooked project and model files and stay.
