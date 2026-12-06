# The shared cache of built bot maps

A bot map is built once per real change, by whoever needs it first (a developer's PC, the release PC), and every other
machine fetches it. Today each machine and each release starts cold: a full build of the 16 offered maps is about 8 h.

Code: `crates/map-cache` (library and the `srp-map-cache` tool); `srp-build-maps` reads through it.

## 1. Where it lives

A folder on the 0.26g host (`/srv/srp-map-cache`), reached over ssh. The host has the room (about 35 GB free of 75 GB),
every developer who deploys can already reach it, and it costs nothing more.

| Option | Other developers | Cost | Verdict |
|---|---|---|---|
| A folder on the 0.26g host, over ssh | anyone the host lets in over ssh | none | **chosen** |
| S3-compatible object store (Cloudflare R2) | anywhere, per-person read keys | 10 GB-month free, then $0.015/GB-month | kept in the code as an option (`s3:`), not used |
| Shared folder (SMB, Syncthing) | same LAN only | none | a backend (`dir:`, `share:`) for a PC's own cache |

The host runs the live game (two cores, 3.9 GB of RAM), so the store is a guest there:

- Every remote command runs under `nice -n 19 ionice -c3`: the idle CPU and disk classes, so a match never waits for it.
  This covers reads, stores, listings, deletes and gc.
- The folder is kept to about 10 GB: `gc`'s default budget.
- A store is refused when it would leave the disk with under 15 GB free, or the folder over 12 GB. These floors catch a
  missed gc.
- Only built grids and sight trees (`built/`) and releases' files and lists (`release/`) are kept. Each PC's memo stays on
  that PC, and tactics are never shared.

The client is the system's OpenSSH (`ssh`), not a Rust SSH stack:
- The user's own config and agent supply the key, user name, port and host key. Nothing secret is in the repository, the
  environment or a log.
- `BatchMode=yes`: ssh never asks; a missing key or an unknown host key is an error.
- A 20 s connect limit, and keep-alives that end a dead connection in about a minute. A host out of reach (ssh's own
  failure: no connection, a refused key) is not called again in that run: every later call fails at once, so a build
  without the host loses one connect timeout and builds what it would have fetched.

`srp-map-cache probe` is the first check of a new folder:
- ssh reaches the folder;
- a name is stored once and refused the second time;
- the object reads back the same;
- a delete removes it.

First run against the 0.26g host's folder (2026-12-05 23:10Z): stored, refused the same name with other bytes (`Taken`),
read back the first bytes, deleted; no files left afterwards.

The unit tests run the same scripts against a stand-in ssh that runs them in a test folder with a local `sh`. Stand-in
`nice` and `ionice` refuse any class but the idle ones.

## 2. What is stored

Paths in the store (the same under a local folder):

```text
built/grid-<key>.bin                            a built grid, as srp-build-maps names it
built/sight-<key>-<sight_src>.bin               a built sight tree (sight-<key>.bin in srp-build-maps' folder), and the
                                                16-digit name of its sight builder's source digest (SRC_SIGHT)
built/<name>.sha256                             its claim: sha256, size, and who made it how (below)
release/<sha256>.bin + .sha256                  a release's built file (tactics too) by its bytes, as bot-data.tsv lists it
release/lists/<yyyymmddThhmmssZ>-<sha16>.tsv    a release's bot-data.tsv, stored with its files; newest last by name
uses/<yyyy-mm-dd>/<writer>-<stamp>.tsv          what a build fetched or stored (for eviction)
```

Any other path (tactics under `built/`, the bench's files, memo segments) is refused before it is stored or read.

- A build fetches before it builds and uploads after: `srp-build-maps` fetches the grids and sight trees of the maps it
  was asked for, builds only the missing ones, then uploads what it built.
- What a name says of the code that made it decides what is shared:
  - A grid's key holds the grid builder's source digest (`SRC_GRID`), so a grid is fetched by its name.
  - A sight tree's key holds only `SIGHT_ALGO`, which an edit of the builder may leave as it was. So the store keeps it
    under its key and its builder's source (`SRC_SIGHT`). A build fetches only its own sight builder's trees; one made
    after an edit of the sight builder builds them once, stores them under its own names beside the old ones, and the
    next build of that binary fetches them. The old ones go by eviction.
  - Tactics' keys hold `TACTICS_ALGO` and the grid's key, but no digest of the tactics code. They are always built
    (seconds a map), and reach the store only inside a release (`release/`).
  
  When the keys hold everything each build reads, and a check guards the `*_ALGO` numbers (the keys-without-code work),
  these rules can go.
- Nothing is ever overwritten:
  - On the host, a store writes `.part-<pid>`, checks the size and sha256 the client sent with it, makes it read-only and
    hard-links it to the final name. `ln` fails if the name exists, so a file cut short or changed on the way is never
    stored.
  - A local folder does the same with a hard link.
  - The S3 option uses `If-None-Match: *`.
  - A writer that finds a name taken compares the stored claim with its own. Equal is a hit. Different is reported as a
    conflict (two builds of one key that differ: a key that misses an input, or a builder that is not deterministic), and
    its file is not stored.

## 3. Trust

What a reader checks before a file leaves the cache:

1. The bytes' sha256 and size match the claim (`.sha256` beside the file).
2. A built file's header: the magic of its kind, `built::VERSION`, and the key its name says.
3. A release file's bytes have the sha256 its name says. A release list has the sha256 its name says, and its rows parse.

Then the consumer's own read runs as without a cache. The map store reads the grid back index by index and recomputes its
digest, and `srp-build-maps` reads every map back in a second store (a restart). A damaged or truncated object is refused:
the next tier is read, or the file is built. A refused copy in this machine's own folder is dropped there, so the next
tier's copy takes its place. A refused copy on the host is left for `srp-map-cache check` to name.

What those checks cannot see is a well-formed file built by a wrong builder under the right key: the key is the build's
inputs, not its output. So:

- **Who may write.** Only trusted builders (the release PC, the bench PC) upload, with `SRP_MAP_CACHE_PUSH=on`; without
  it nothing is uploaded at all. A machine that cannot write to the host's folder fills only its own local folder.
  When more than one login writes the folder, they share its group: the folder is group-owned with mode 2775 (new
  folders inherit the group), and a store makes its folders group-writable (`umask 002`). Stored files are read-only to
  all; any writer can delete them (gc), no one can change them.
- **What may be written.** `srp-build-maps` stores only what it built and read back (its restart check). Each claim
  records how it was made, the builder's `SRC_GRID` and `SRC_SIGHT`, the writer and the time. `made` is `full` when
  every grid job ran: no grid job memo (`SRP_GRID_MEMO`), `write-only`, or `verify=1` (every hit run again and compared),
  written `full (grid memo <mode>)` for the last two. It is `grid memo <mode>` when the memo's results were taken
  unchecked (`use`, or `verify=` below 1). By design those are the full build's bytes, but a wrong one would be a
  well-formed grid under the right key, which no reader's check catches. So such grids stay in the builder's own folder,
  and reach the shared store only with `SRP_MAP_CACHE_PUSH_MEMO=on` as well (the build prints `stored here only` for
  each). Sight trees are never built with the memo.
- **Detection.**
  - A conflict (section 2) is a `CONFLICT` line in the build's log, naming both claims.
  - `srp-map-cache check` fetches and checks every entry of a tier (claims, headers, bytes).
  - The release still records each file's sha256 in `release/bot-data.tsv`, and the deploy fetch checks against that list,
    not only against the cache's claims.

## 4. Size and eviction

| What | Size |
|---|---|
| one release's 48 built files | 1.1 GB (grids 383 MB, sight trees 658 MB, tactics 98 MB: rev 85) |
| the same release's grids and sight trees under `built/` | 1.0 GB |
| two releases, both ways, and their lists | about 4.3 GB |

The folder's budget is 10 GB (`gc --budget-gb`), which leaves room for the work between two releases.

What `gc` keeps:
1. The files of the 2 newest releases' lists in the store (`--keep-releases`; `--keep-release <bot-data.tsv>` adds a
   list), and the lists themselves. A release's files are its `release/<sha256>.bin`, its grids' `built/grid-<key>.bin`,
   and of its sight trees' `built/sight-<key>-*.bin` those whose claim has the list's sha256 (any sight builder's copy of
   those bytes). A list released again (`put-release` of bot data that did not change) is stored again under the new
   time, so it stays among the newest; a list stored twice counts as one release. A sight tree claim that cannot be read
   (the host failed, or its text is no claim) stops gc before it plans anything: it could be a kept release's.
2. Then by newest use, while the budget holds. Optionally, only what was used within `--max-age-days`.

The first unit over the budget goes, and every unit used before it: nothing older outlives something newer.

Only the cache's own objects are units: the paths of section 2 and their claims, and sight trees an older cache stored
without their builder's source (`built/sight-<key>.bin`: never fetched or stored again, never kept by a release, so they
go by age and budget). Anything else in the folder (the probe's empty folder, a file someone put there) is never
deleted.

"Use" is the time an object was stored, plus the `uses/` lists that writers' runs store (every file a run fetched or
stored). A read on the host records nothing there: the reader may not own the file, and stored files are read-only. A
local folder's fetch also touches its copy. A machine that does not upload (no `SRP_MAP_CACHE_PUSH`) leaves no use list
on the host, so its reads do not keep files there.

`srp-map-cache gc` prints the plan; `--delete` carries it out. It deletes in one remote `rm` per 200 files (files before
their claims), under `nice` and `ionice` like every other call. Run it after `put-release`.

## 5. Integration

On each PC, an ssh config entry for the store, with that PC's own login for the host:

```text
Host srp-map-cache
    HostName <the 0.26g host>
    ControlMaster auto
    ControlPath ~/.ssh/cm-%r@%h-%p
    ControlPersist 60
```

`ControlMaster` reuses one connection for the calls of a run (about 100 for 32 files).

Settings (environment, read by `srp-build-maps` and `srp-map-cache`):

```text
SRP_MAP_CACHE=on                                 ~/.cache/srp-map-cache, then ssh:srp-map-cache:/srv/srp-map-cache
                                                 (needs HOME; without it the run stops with an error)
SRP_MAP_CACHE=dir:<folder>,ssh:<host>:<folder>   the same, spelled out (also share:<folder>, s3:<endpoint>/<bucket>);
                                                 an ssh folder is absolute and below /
SRP_MAP_CACHE_PUSH=on                            upload too (writers only): on or 1; off, 0 or unset reads only;
                                                 any other value stops the run with an error
SRP_MAP_CACHE_PUSH_MEMO=on                       upload grids of unchecked grid memo results too (section 3): on or
                                                 1; off by default; needs SRP_MAP_CACHE_PUSH=on, else an error
SRP_MAP_CACHE_WRITER=<name in claims and use lists>   (default: the host name)
SRP_MAP_CACHE_SSH=<ssh program>                  (default: ssh)
SRP_MAP_CACHE_S3_KEYS=<file>                     s3: tiers only: a file holding <key id>:<secret> (handed to curl on
                                                 its standard input); unset, the bucket is read anonymously
SRP_MAP_CACHE_S3_REGION=<region>                 s3: tiers only: the signing region (default auto, as R2 wants)
SRP_MAP_CACHE_CURL=<curl program>                s3: tiers only: a curl with --aws-sigv4 (default: curl)
```

Unset, nothing is read or written and no server is contacted: a build runs as before. A malformed setting (an unknown
tier, a bad `SRP_MAP_CACHE_PUSH` or `SRP_MAP_CACHE_PUSH_MEMO`, `on` without `HOME`) stops the run before anything is
built.

Tiers are read in order. A hit in a later tier is copied into the earlier ones, so a PC's folder fills from the host.

- **srp-build-maps `<maps> <built>`:** with `SRP_MAP_CACHE` set:
  1. After the empty-folder check, it computes the 48 names (as `--files`).
  2. It fetches the grids and sight trees the cache has into `<built>`.
  3. It builds the rest and reads all of them back (the restart check).
  4. It uploads the grids and sight trees it built.
  
  A release whose maps did not change builds only tactics.
- **Manual deploy:** after `release/build-bot-maps`, the release PC runs
  `srp-map-cache put-release release/bot-data.tsv <bot-data folder>`. This stores every `mapdata/built/` file the list
  names by its bytes (`release/<sha256>.bin`, tactics included), then the list itself. Whoever deploys runs
  `srp-map-cache fetch-release release/bot-data.tsv <folder>`. This puts every file into `<folder>/mapdata/built/`, each
  taken only with the list's sha256 and size, and fails naming what is missing. The committed list is what is trusted; no
  game data or `.mapdata` files are needed.
- **First setup on the host** (the host's operator, once):
  1. Create the folder with `built/`, `release/lists/` and `uses/`, writable for the writers' login; for more than one
     writing login, group-owned by their group with mode 2775 (section 3).
  2. From a writer, run `SRP_MAP_CACHE=ssh SRP_MAP_CACHE_PUSH=on srp-map-cache probe`. Its store makes an empty
     `probe/` folder, which stays.
