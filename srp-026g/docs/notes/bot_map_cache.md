# The shared cache of built bot maps

A bot map is built once per real change, by whoever needs it first (a developer's PC, the release PC, a bench), and every
other machine fetches it. Today each machine and each release starts cold: a full build of the 16 offered maps is about
8 h, and the grids' job memo (`mapdata::grid::memo`) only helps on the PC that holds it.

Code: `crates/map-cache` (library and the `srp-map-cache` tool); `srp-build-maps` and the bench's grid cache
(`bots/tests/grid_cache.rs`) read through it.

## 1. Where it lives

| Option | Other developers | Cost | Verdict |
|---|---|---|---|
| S3-compatible object store (Cloudflare R2) | anywhere, per-person read keys | 10 GB-month, 1 M writes and 10 M reads a month free; then $0.015/GB-month, $4.50 per million writes, $0.36 per million reads; no egress fee | **chosen** |
| Small HTTP service on the live hosts | anywhere | none extra | no: 1 core, under 1 GB RAM and a small disk serve the players; 2 GB a memo version does not fit, and uploads compete with matches |
| Shared folder (SMB, Syncthing) | same LAN, or a sync daemon per PC | none | no as the shared tier: other developers are not on this LAN. Kept as a backend (`dir:`), for a PC's own cache and for a network folder |

R2 because the domain's DNS is already on Cloudflare and egress is free (a developer fetching 1.1 GB of release files and
2 GB of memo is the main traffic). Any S3-compatible store (Backblaze B2, MinIO, AWS S3) works with the same backend; only
the endpoint changes. Making the bucket and its keys needs the project's Cloudflare account: not done yet.

The client speaks to it through `curl` (`--aws-sigv4`), not a Rust HTTP stack: no TLS or signing crates in the workspace,
and the keys go to curl on its standard input, never on a command line or in a log. The unit tests run the real curl (8.5.0
on this PC) against a store in the test that checks every request's SigV4 signature, `If-None-Match` and payload sha256.
curl runs with `-q` (no `~/.curlrc`), a 20 s connect limit and a 1 kB/s-for-60 s stall limit: a store out of reach is a
miss, not a run that waits. `srp-map-cache probe` is a new bucket's first check: the keys sign, a name is stored once and
refused the second time (so the store keeps `If-None-Match`), it reads back and deletes.

## 2. What is stored

Paths in the store (the same under a local folder and in the bucket):

```text
built/<grid|sight>-<key>.bin                 a built file, as srp-build-maps writes it
built/<name>.sha256                          its claim: sha256, size, and who made it how (below)
bench/<bench file name>                      the bench's files (bench-grid-<src>-<key>.bin, bench-grid-memo-..., bench-sight-...)
bench/<name>.sha256
memo/<world>/<site>.c<sha256 32 hex>.seg     a memo segment, named by its bytes; <world> = short(World::memo_global)
release/<sha256>.bin + .sha256               a release's built file (tactics too) by its bytes, as bot-data.tsv lists it
uses/<yyyy-mm-dd>/<writer>-<stamp>.tsv       what a build fetched or stored (for eviction)
```

- A build fetches before it builds and uploads after: `srp-build-maps` fetches the grids and sight trees of the maps it
  was asked for, builds only the missing ones, then uploads what it built.
- What a name says of the code that made it decides what is shared. A grid's key holds the grid builder's source digest
  (`SRC_GRID`): fetched by its name. A sight tree's key holds only `SIGHT_ALGO`, which an edit of the builder may leave as
  it was: a sight tree is taken only from a claim made by this binary's sight builder (`sight_src` = `SRC_SIGHT`).
  Tactics' keys hold `TACTICS_ALGO` and the grid's key but no digest of the tactics code: they are always built (seconds a
  map) and never stored. When the keys hold what each build reads and a check guards the `*_ALGO` numbers (the
  keys-without-code work), these two rules can go. The bench does the same per file, and per world for the
  memo segments (all of a world's segments in, the new ones out).
- Nothing is ever overwritten. A local folder writes to a temporary name and hard-links it to the final one (the link
  fails if the name exists). The bucket is written with `If-None-Match: *` (a second writer gets 412). A writer that
  finds a name taken compares the stored claim with its own: equal is a hit, different is reported as a conflict (two
  builds of one key that differ: a key that misses an input, or a builder that is not deterministic) and its file is
  not stored.
- Memo segments are immutable already (a build adds a segment, never edits one); the cache names them by a digest of
  their bytes, so the same segment from two machines is one object, and the memo's loader reads them as it reads its
  own (`<site>.*.seg`).

## 3. Trust

What a reader checks before a file leaves the cache:

1. the bytes' sha256 and size are the claim's (`.sha256` beside it; a memo segment's name is its digest);
2. a built file's header: the magic of its kind, `built::VERSION`, and the key its name says;
3. a memo segment's frame: magic, version, every record, the end mark's count and digest (`Digest128`, as the memo
   checks it).

Then the consumer's own read runs as without a cache: the map store reads the grid back index by index and recomputes its
digest; `srp-build-maps` reads every map back in a second store (a restart); the memo's `verify=<share>` mode re-runs a
share of the hits. A damaged or truncated object is refused: the next tier is read, or the file is built. A refused copy
in this machine's own folder is dropped there, so the next tier's copy takes its place.

What those checks cannot see: a well-formed file built by a wrong builder under the right key (the key is the build's
inputs, not its output). So:

- **Who may write.** Two kinds of keys. Read keys for every developer (an R2 token limited to "object read" on the bucket,
  one per person, revocable). Write keys only for trusted builders: the release PC and the bench PC. A developer without a
  write key fills only their own local folder. `SRP_MAP_CACHE_PUSH=on` is needed to upload at all.
- **What may be written.** `srp-build-maps` stores only what it built in full and read back (its restart check). The
  bench stores what it builds under `bench/` by the bench folder's own names: a grid that read the memo keeps its name
  (`bench-grid-memo-`), so it is never taken for a full build. Each claim records `made=` (`full`, `full (memo
  write-only)`, `memo-use`, `memo-verify=<n>/1000000`), the builder's `SRC_GRID`/`SRC_SIGHT`, the tool, the writer and
  the time.
- **Detection.** A conflict (section 2) is a `CONFLICT` line in the build's log, naming both claims. `srp-map-cache check`
  fetches and checks every entry of a tier (claims, headers, segment frames). A build with `SRP_MAP_CACHE` unset gives
  each file's bytes to compare with a claim. The release still records each file's sha256 in `release/bot-data.tsv`, and
  the deploy fetch checks against that list, not only against the cache's claims.

## 4. Size and eviction

| What | Size |
|---|---|
| one release's 48 built files | 1.1 GB (grids 383 MB, sight trees 658 MB, tactics 98 MB: rev 85) |
| the memo of one code version | about 2 GB (the 16 maps) |
| this PC's bench folder | 49 GB, of which memo 14 GB in 147 worlds (2026-12-05) |

Keep: the files any of the last 3 releases' `bot-data.tsv` lists (`--keep-release`, both `built/<name>` and
`release/<sha256>.bin`), then by newest use, everything used in the last 30 days while it fits a budget (default 40 GB,
under $1 a month at R2's price, which is $0.015/GB-month). The first unit too old or over the budget goes, and every unit
used before it: nothing older outlives something newer. "Use" comes from the `uses/`
lists every build writes (writers only; readers' fetches are of what writers made, so a release or bench that still
needs a file keeps it in use). A memo world is dropped as a whole (its segments are one memo). `srp-map-cache gc` prints
the plan; `--delete` carries it out (a maintainer's key with delete rights). A local folder is evicted the same
way by its files' times (a fetch touches the file).

## 5. Integration

Settings (environment, read by `srp-build-maps`, the bench and `srp-map-cache`):

```text
SRP_MAP_CACHE=dir:/home/pc/map-cache,s3:https://<account>.r2.cloudflarestorage.com/<bucket>
SRP_MAP_CACHE_S3_KEYS=<file holding "<key id>:<secret>">   (never printed)
SRP_MAP_CACHE_PUSH=on                                      (writers only)
SRP_MAP_CACHE_WRITER=<name in claims and use lists>        (default: the host name)
```

Tiers are read in order; a hit in a later tier is copied into the earlier ones (a PC's folder fills from the bucket).

- **srp-build-maps `<maps> <built>`:** with `SRP_MAP_CACHE` set, after the empty-folder check it computes the 48 names
  (as `--files`), fetches what the cache has into `<built>`, builds the rest, reads all back (restart check), then uploads
  what it built. A release whose maps did not change builds nothing.
- **srp-build-maps memo:** when the release build gets its memo (#3241), its memo folders are pulled from and pushed to
  `memo/<world>/` the same way as the bench's (`MapCache::pull_memo`, `push_memo`).
- **The bench:** `grid_cache::world` fetches a missing `bench-*` file under its key's lock before it builds, and stores
  it after its build; with the memo on, it pulls the world's segments before the build and pushes the new ones after. The
  bench folder (`SRP_BENCH_GRID_CACHE`) is already the machine's own copy, so a bench's `SRP_MAP_CACHE` names only the
  shared tier.
- **Manual deploy:** after `release/build-bot-maps`, the release PC runs `srp-map-cache put-release release/bot-data.tsv
  <bot-data folder>`: every `mapdata/built/` file the list names, stored by its bytes (`release/<sha256>.bin`), tactics
  included. Whoever deploys runs `srp-map-cache fetch-release release/bot-data.tsv <folder>`: every file into
  `<folder>/mapdata/built/`, each taken only with the list's sha256 and size; it fails naming what is missing. The
  committed list is what is trusted; no game data or `.mapdata` files are needed.
