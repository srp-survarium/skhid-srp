---
name: skhid-release
description: Prepare, test, resume or ship a Skhid Survarium 0.26g release with release/release.sh. Covers player downloads, game content, server code, maintenance, verification, rollback and the release record.
---

# Making a Skhid 0.26g release

## Private values

Every host, address and local path is a setting. Their format is
`release.env.example` next to this file; the filled-in copy is
`private/release/release.env` in the main checkout (never published). The
scripts load it themselves (`SKHID_RELEASE_ENV=<file>` names another); if
it's missing, ask the owner. Any PC can run a release: what is particular
to it is in its own `release.env`.

The hosts, by role: the **jump host** (`$SKHID_JUMP`: it holds the live
host's key, runs the patches servers, asks the admin page, holds the
release lock and the copies of srp.db), the **live host** (`$SKHID_LIVE`,
the srp26 compose project in `$SKHID_LIVE_DIR`, the site `$SKHID_SITE`),
the **test environment** (`$SKHID_TEST` in `$SKHID_TEST_DIR`, compose
project `srptest`, its site `$SKHID_TEST_SITE`, its own patches server
`$SKHID_TEST_PATCHES_*`; today it lives on the jump host itself). Never print
a `.env`; read a single setting with `grep -nE '^(NAME)=' .env`. One release
at a time per target: `release.sh` and `deploy` take a lock on the jump
host and refuse while another run holds it.

## What a developer needs to release

Either developer releases from his own machine (the owner, 2026-12-20). He
needs three things:
- a checkout of this repo;
- his own `release.env`, filled in from the owner's settings (above);
- an ssh key that logs him in to the jump host as root.

Everything else is reached through the jump host. Nothing is copied by hand.

**The hop.** The jump host (`$SKHID_JUMP`, `root@<host>`) is the one host a
release logs in to directly. From there the scripts reach the live host
(`$SKHID_LIVE`, with the key the jump host holds) and the patches server,
and they take the release lock there. A developer's machine never needs the
live host's key.

**The keys, on the jump host.** They are root only: folders 700, files 600.
`/root/skhid-release/README.txt` beside them says what each one is and
gives the rules. Whoever has root there may use them, and no one copies
them anywhere else.
- `/root/skhid-release/dropbox.env` holds the Dropbox account
  (`SKHID_DROPBOX_APP_KEY`, `SKHID_DROPBOX_APP_SECRET`,
  `SKHID_DROPBOX_REFRESH_TOKEN`). New patches go to that account, and so do
  the pinned content packs. The scripts take the account from `release.env`
  when it is there. On a machine without it, they read this file over ssh at
  that moment, into their own environment only, never into a file (lib.sh
  `dropbox_account`).
- `/root/skhid-signing/torrent-signing.pem` and `torrent-signing-test.pem`
  are the torrents' signing keys. Their public halves are
  `release/signing.pub` and `release/signing-test.pub`. The local copy sits
  beside `release.env` with mode 600. When it is missing, `release.sh`'s
  preflight copies it from here and says so. Never make a new key with
  `make-signing-key`: players' games trust only the committed public key.

**The pinned content packs.** A pack's folder
(`$SKHID_PACKS_DIR/<id>-<version>`) is private and exists only on the
machine that built it. `release/packs` keeps every pinned version on the
Dropbox account: one tar a pin in `/packs`, with no link.
- A PR that pins a pack version runs `release/packs push`.
- A build that lacks a pack (no folder, or one with another pack.json) runs
  the `release/packs pull <id>@<version>` that its message ends with.
- `release/packs status` lists the pinned packs that are not both here and on
  Dropbox.
- `release.sh` runs `release/packs push` after `upload-patch`. A failure
  there is a note, never a stop.

## When the owner says "make a release"

First, in a fresh worktree of `origin/main`: **`release/precheck`** (minutes;
any time of the day too). It runs at once the checks that stopped release
82 near its end: `build-content` (the quick content build, from the steps'
cache), `selftest` (the exe patches' self-test) and `bot-map-keys` (no change
of the bot maps' builders ships under the old file names); fix what it finds by a PR before the
long builds. The release's full checks are `tools/check --base
026g-rev<live>` (four at once, the longest first: about half an hour, most
of it `world-drift`).

Then ask, in this order:

1. **Does it include new content?** Content is whatever `release/content.tsv`
   (the manifest: base patches, Flash movies, content packs, edit lists; its
   header says how) makes that players do not have yet. Find out, and make
   the patch, with **`release/build-content <revision> --full`** (the release's
   revision, below; from a fresh worktree of `origin/main`, never `git
   stash`). **A release always builds with `--full`**: only it checks that
   players' files with the new patch over them are exactly what the manifest
   makes, and only it makes the item tables the release's record commits.
   With `--slow` instead of `--full` it is a quick build for local tests: the
   same patch and server data, those two left out, `QUICK-BUILD` in its folder, and
   `release.sh --resources` and `upload-patch` refuse it. It builds every movie of `srp-026g/flash` from source (the lobby
   by `build_lobby_026g.py`; seconds each; `private/actionscript/tools.json`),
   composes the packs (`vostok-port`, `$SKHID_PACKS_DIR`), applies the edit
   lists in order from the base, compares each file with the stock db and
   every listed patch, and prints each file, why it is made (which row) and
   whether players have it so already. Only the files that differ go into
   `<out>/resources.db.patch_<revision>`, with `server-game-data.db` built of
   the list and it and checked. Then, from the same patches, the item tables
   (`srp-item-tables` on the new server data) into `<out>/item-tables/`: the
   tree's `srp-026g/docs/data/equipment.tsv` and `weapons.tsv` rewritten only
   where an item changed, each change printed `item: column old -> new` (the
   release's record commits them; build-content never writes a checkout's).
   With `--site`, also the site's pages in `--tree` (`release/build-site
   --with` the new patch: the calculator, the maps, the wiki's icons;
   `built-from.tsv` names the list and it), for a preview with
   `SRP_GAME_DATA=<out>/server-game-data.db` (`scripts/wiki/README.md`): use
   a worktree or leave them out of a PR (release.sh rebuilds them). A live
   file the manifest does not make stops it (what made it?), nothing is
   written; one an earlier version of a pack row added, byte for byte
   (`$SKHID_PACKS_DIR/<id>-<n>`), is listed as `left`, not packed. "nothing to ship" means no
   `--resources`. **Show the owner the file list**; ship only movies the owner
   checked. Never put a patch folder together by
   hand (`release/build-patch` is the step build-content runs). A merged PR
   with a new edit list or pack that has no manifest row stops build-content:
   the PR adds the row.
2. **Any server-code change?** `release.sh` compares main's `srp-026g`
   build inputs with the target's tree and builds the image when they
   differ; the owner may know better (`--server-code yes|no`).
3. **Did a bot-data file change** (a newly benched map, routes table or
   foliage)? Its row in `release/bot-data.tsv` is changed or added by the PR
   that benched it (`release/bot-data add`, below); the release ships what the
   list says from `$SKHID_BOT_DATA` and stops when the owner's folder does not
   have it. `release/bot-data check` says so before the dry run.
   Before a server-code release, refresh the VPN and hosting ranges the
   admin pages mark addresses with: `srp-026g/servers/web-server/networks/build`
   (downloads iptoasn.com's public table and DB-IP's country table; no player
   address is sent), and commit `networks/ranges.tsv` on the release branch
   if it changed. The countries are not committed: `release.sh` fetches
   DB-IP's table in its preflight, into the image's source (a problem there
   when it cannot), and the image build stays offline.
4. **Does a merged PR need a one-off change of the accounts?** Such a change
   is a script, not srp's start: the PR that needs it adds the script,
   and its header says the release it belongs to. Before launch,
   run its dry run on the newest copy of srp.db
   (`/srv/skhid-backups/srp-db` on the jump host, copied to the local machine)
   and **show the owner its numbers**. At the release, right after the swap
   and once the checks have passed, srp's start copy of srp.db is made. Then
   `docker compose stop srp26`, run the script as root as
   `python3 <script> --apply <srp.db>` on the data volume's srp.db (it
   copies the file to `backups/` first), and `docker compose start srp26`.
   That is a second short stop: the owner's go covers it only when it was
   asked for with the go. A script run again adds nothing. The host has
   `/usr/bin/python3` with its `sqlite3` module, but no `sqlite3` command.
   Such a script writes nothing that reads or rebuilds the 0.21d nickname
   index (no `VACUUM`, no `integrity_check`, no `accounts.name`): its
   collation is srp's own.

**The revision is the release's own.** Every release has a new patch
revision, content or not: it is how the server refuses games without the
new files. It is the live exe's + 1 (`--test`: the test exe's + 1), which
`release.sh` reads from the target's ZIP and passes to the build
(`build-zip --revision <n>`, `make_client_026g.py`/`patch_026g.py
--revision=<n>`: the revision byte alone; nothing is edited first).
`--revision <n>` names another, above the live exe's (a number once
released is never used again: after a rollback the preflight says which).
After a live release went out, the release itself records it (step 7):
`REVISION = <n>` in `patch_026g.py`, the row of the revision table in
`srp-026g/client-patches/README.md`, a changelog entry to word, the list,
and the tag `026g-rev<n>`. So `REVISION` on main is always the last
release's, and **a feature PR never changes `REVISION` or the revision
table**, even when it changes the exe; a server rule for its game asks for
the next release's revision, `REVISION + 1`. There is no bump PR. From
revision 12 on the exe expects the menus of `resources.db.patch_12`: a
release of revision 12 or later is refused unless patch_12 is offered (in
the list, or the `--resources` file).

**The exe requires its release's patches** (patch 49,
`srp-026g/docs/notes/required-patches.md`). `build-zip` builds the exe with
`--required-patches=` every patch of the list `release.sh` gives it
(`--patches`: the list after `upload-patch` added the new one); a game
started without one of them stops at once: "Cannot open
resources.db.patch_<n> (error 2). Please run the Skhid launcher again."
`release.sh` and `deploy` refuse a ZIP whose exe requires other patches
than the server data offers. So a patch removed from the list is no longer
required by the next release's exe, and every patch a release offers must
be downloadable by every player. New releases use the patches server without
Google Drive (owner, 2026-11-17). A Drive mirror is optional: add or configure
one only when the owner requests it. Do not delay a release or ask for a Drive
exception merely because no Drive uploader is configured. Keep existing
committed mirror URLs unless the owner asks to remove them.

**Dropbox** (owner, 2026-11-22: the patches server is cut by providers in
Russia, Dropbox is the address for those players). With the account in
`release.env` (`SKHID_DROPBOX_APP_KEY`, `SKHID_DROPBOX_APP_SECRET`,
`SKHID_DROPBOX_REFRESH_TOKEN`, made once with `release/dropbox-upload
--login`), or read from the jump host ("What a developer needs to release"), `upload-patch` also puts a new patch on Dropbox. It cannot be
forgotten: without the account `release.sh --resources` stops in its
preflight and `upload-patch` publishes nothing (`SKHID_DROPBOX=off` in
`release.env` releases without, on purpose: only on the owner's word).
The step is `release/dropbox-upload`: the upload, its public link, a whole download
back against the sha256; then that address is written before the patches
server's in the patch's row. The owner's order of a file's addresses:
Google Drive's, Dropbox's, the patches server's, archive.org's (then the
torrent). The address must be the
`https://dl.dropboxusercontent.com/scl/fi/<id>/<name>?rlkey=<key>&dl=1`
form, which the tool prints: the `www.dropbox.com` form of the same link
redirects to an address ending in `#`, which the updater refuses. Dropbox
Plus allows 1 TB of downloads a day; past it every link is paused for a
day, and the other addresses serve. `release/dropbox-upload <file>...` by
itself uploads any file (the game's archive, a bootstrap file) and prints
its address for `release/add-mirror`.

**Replays, and a change of what a match computes.** A game is given a
replay only when every game of its recording was of the oldest replayable
revision or later: the last row of
`srp-026g/crates/session/src/v026g/simulation_changes.tsv` (a recording of
older games plays out otherwise; one with no revision kept, from before
2026-10-15, is refused too). The player sees the movie's "This replay was
recorded by a game version that yours cannot play." and a message box in
the game's language naming the revisions and the release tag to watch it
with. A PR that changes what a match computes (an exe patch of the
game's rules, a kit or a respawn the game computes otherwise, ...) cannot
know its revision: it adds the row `next<TAB><what, the PR>` at the end of
that list. The release that ships it is that revision without anyone
typing it: its server takes `next` for its `SRP_MIN_PATCH_REVISION` (the
release's own, set at the swap), and its record writes the number in place
of `next`. The preflight says which (`replays: this release changes what a
match computes (…)` or `replays: no change … is marked`), refuses `next`
with `--server-code no` (and `--server-code no` when the running server was
built with `next`: made anew with this release's revision, it would take
that for it), and notes when the exe's patches changed since the
last tag with nothing marked: check what those patches change. If a change
alters a match, have the row added by a PR before releasing.

The test environment's revision is its own exe's + 1, which can be another
number than live's next: a patch tried there is named for the test's
(a copy of the file under that name), then for live's.

For a live release, reuse a completed `build-content <revision> --full`
from the release inputs. On a handoff, check the build log, patch hash and
last completed release step before restarting work. The owner's usual live
run goes straight to the release script, which runs its own preflight:

```sh
release/release.sh --no-selftest --end-bot-and-private-matches [--resources <path>/resources.db.patch_<rev>]
```

Use `--dry-run` for a requested rehearsal and `--test` for a test-server
release. Report any known failures from an earlier run. Starting the real run
is the owner's go for that release. Before launch, raise an issue only when
the owner needs to make a decision about the release. Keep routine replay
cutoffs, revision numbers, file hashes and expected ZIP changes in the log.
If a check stops the run, report what failed, whether players were affected and
what must change for a retry.
Maintenance gives normal matches time to finish. Bot matches and private PIN rooms still running
at the swap end without results. The script verifies the swap and rolls back
on a failed check.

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
after it ships it by itself (no option of `release.sh` or `build-content`):

```sh
release/build-base [--revision <n>] --out <new folder>   # reads only: makes and checks it
release/upload-base <that folder>                        # publishes it, writes the lists
```

Every patch carries only what players lack (the owner, 2026-12-12: "so they
don't fight"): `build-content` packs only files whose bytes players do not
have at their path (an overwrite, as a new lobby movie, ships whole), the
archive writer stores each content once, and `srp-game-data fresh` refuses a
patch that breaks either (build-content runs it on every patch, release.sh's
preflight again on `--resources`). Over a base, players' files are the base
and the patches over it.

With a base the ZIP brings the original exe and splash image: a new player
downloads the base alone, never the 2.9 GB game archive.

What the base leaves out: the `drop` rows of `release/content.tsv` (a path or
a folder/, e.g. a retired map's files). `build-base` passes them to
`skhid-compact` and `srp-game-data same` and records them as `base.tsv`'s
`leave-out` rows; the ZIP's `updater_skhid.base` carries them; each must
cover a path of the archives. `build-content` neither compares nor packs
what a drop covers.

Release 96 (the owner, 2026-12-13) is the first, with nothing else in it:
its base is everything up to patch_95 (`build-base --revision 96`, after 95
is out and patch_95 is in the list), the next patch is `patch_97`, and every
old patch is retired at it. The run:
  1. `build-base --revision 96 --out <hdd folder>` (reads only);
  2. `upload-base --dropbox-only <folder>`: the base on Dropbox alone (the
     patches server has no room beside the old patches), `base.tsv` written
     with every patch retired (`-`), `patches.tsv` emptied; commit by a PR;
  3. on the owner's go, `release.sh` (no `--resources`): the swap, the record,
     then step 9, `retire-patches`: the old patches deleted on the patches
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
  base deletes the retired ones after its swap (release.sh step 9,
  `retire-patches`). A player who lacks only kept patches downloads them
  and makes the base; one who lacks a retired one downloads the base. This
  PC keeps them all in its patch cache: build-content and build-site read
  them (the retired ones can no longer be downloaded).
- The next release then goes as any: `build-content <revision> --full`
  reads players' files as before (the patches in the base and the offered
  ones over the stock db, which show what the base shows) and checks its
  patch over the base itself; `build-server-db` builds the data of the base
  (`db resources.db.base_<n>` in its provenance, so srp answers `/patches`
  only to `?base=<n>`); `build-zip` puts `updater_skhid.base` and the
  base's row for `Skhid-without-updater.bat` into the ZIP; `build-torrent`
  takes the base as `game/resources.db`; the preflight checks the base's
  URLs and that the ZIP and the data name the same base.
- **That release brings a patch** (`--resources`) unless the base is of its
  own revision (`--revision`, as 96): its exe requires the patches over the
  base, and a folder whose db is not the base yet has none of them (the
  updater fetches them only over the base). That is what stops a game
  started by hand on the old files. A base of the release's own revision
  holds nothing those files lack, so it needs none (and takes none). The
  preflight says so.
- A patch of the base retired later: its row in `base.tsv` gets `-` for its
  URLs (the next ZIP then names it without addresses); an updater that
  lacks it downloads the base whole.
- This PC keeps the stock db and the patches of `base.tsv` in the patch
  cache: `build-content` and `build-site` read them; once retired they are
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
`release/upload-patch` (and `release.sh --resources`) adds the row when it
publishes: **commit the list with the release's record**. A row's patch is
never changed (a published patch is never replaced; a fix is the next
revision); only its URLs may be. The preflight checks every row against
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

The checks of every URL (release.sh's preflight, build-server-db for the
mirrors, add-mirror) download it whole once (streamed into its sha256,
nothing kept; stopped only by a stall: under 10 KB/s for 2 minutes) and keep the result per (URL,
sha256) in `~/.cache/skhid-release/patch-urls.checked` (`$XDG_CACHE_HOME`
if set): later runs ask such a URL for its first bytes only (200 or 206,
not a web page, the row's size when the answer gives the whole file's
size, the archive's `little-endian` header, or a 7z archive's start). A mirror whose file was
replaced since by one of the same size is not seen so (the updater's
sha256 check still refuses it, and moves on to the next URL). Delete a
line, or the file, to have a URL downloaded whole again. Within one
release the URLs are asked once: the URLs release.sh's preflight checked
are written to its work folder (`urls-checked`), and step 2's
build-server-db (`--urls-checked`) asks none of them again, only the new
patch's; and those `upload-patch` and `dropbox-upload` just downloaded whole
to check them are in the cache already, so build-server-db asks them for
their first bytes (and `upload-patch` puts the patch it downloaded back into
the patch cache: no step downloads the new patch again). The preflight asks
8 rows at a time, beside the patches server's read of every listed file's
sha256.

## The bots' data files: release/bot-data.tsv

The bots read private data from the data volume's `mapdata/` folder: the
maps (`<project>.mapdata`, game data), the routes humans took
(`bot-routes.json`, play 17, Cut, Crossfire) and, with #544, the foliage
(`bot-foliage.json`). They were copied by hand, so what live had was nobody's
record: on 2026-10-26 live had **no routes table at all**, while every bench
had one. `release/bot-data.tsv` now lists what was benched (the ledger's F2,
F3, F7): one row a file, its path under the volume, sha256 and size, and the
file's name in the owner's folder when it is called otherwise there. The files
stay out of git; **`$SKHID_BOT_DATA`** (release.env) is a folder laid out as the
volume (`mapdata/level_01_day_2.mapdata`, ...; the owner's private folder
with its `mapdata/` and `bot-routes/` works as it is).

`release.sh` checks the folder against the list in the preflight (**a missing
or different file, or `SKHID_BOT_DATA` unset, is a problem: the release stops
before maintenance**), compares each file with the volume's own (a read), prints
what differs in the plan, stages those in the release folder before maintenance
(sha256 checked there) and, at the swap, with srp26 stopped, copies
them into the volume (the owner and mode of `srp.db`; an atomic rename; the old
ones kept in the folder as `old-bot-data/`, `bot-data.log` says `replaced` or
`created`). A failed check rolls them back with the rest (`rollback.sh`: the
old files copied back, the created ones removed). `--no-bot-data` leaves all
of it out, said loudly.

```sh
release/bot-data check [<folder>]                  # each file as listed (default $SKHID_BOT_DATA)
release/bot-data add <folder> mapdata/x.mapdata    # a new benched file: a row (commit the list)
release/bot-data add <folder> mapdata/bot-routes.json=bot-routes/routes-3d.json
release/bot-data add --replace <folder> <path>...  # a newly benched file with other bytes
release/bot-data list
```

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
outside it, its start line and release.sh's step 2 say `WARNING ... fastest bot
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

A new data file (the foliage) is one row; whoever lands its behaviour adds it
with the PR that benched it. **The maps' built grids, sight trees and tactics**
(`mapdata/built/`, srp's cache, keyed by this checkout's grid, sight and tactics
rules and the map file) ship as rows of the list: `release/build-bot-maps` builds
every offered map with `srp-build-maps` (a full build: 1-3 h a map on a 32-core
PC; with the grids' job memo, below, only what changed) and lists its files;
commit the list. The preflight asks `srp-build-maps --files` for each offered map's three
file names and **stops the release** when the list lacks one: the server builds
nothing at load (`SRP_BOT_MAPS_BUILD_AT_LOAD` unset), so a map without its files
has no Player vs Bots from the swap (revision 84 went out with `--no-bot-data`
and a moved key: none of the 16 maps was offered). `--no-bot-data` stops too
when a map would lose its files, unless `--pvb-off-ok`.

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
  The preflight runs this check and stops on a missing name.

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

## release/release.sh

```
release/release.sh [--resources <resources.db.patch_<rev>>] [--test]
                   [--revision <n>] [--server-code auto|yes|no]
                   [--minutes <n> | --no-maintenance]
                   [--now | --end-bot-and-private-matches]
                   [--match-wait <minutes>] [--label <word>] [--ref <branch>]
                   [--no-bot-data] [--no-selftest]
                   [--dry-run]
```

**No world check at the release** (the owner, 2026-11-27). The release does
not run the new server's world check (`srp-world-check`) over the live host's
newest recordings any more: those are today's games' worlds, checked against
the new validator, and never what the new exe will send; and old, irrelevant
recordings blocked a release (rev74). Worlds are checked at the PR:
`tools/check`'s `world-check` and `world-drift` run over the private corpus
(live recordings and local test matches), and a PR that changes what games
write needs a local test match before it is merged (AGENTS.md, "The world
format and its check"). The intended replacement is a **release smoke
match**, not built yet: a headless local match against bots with the
release's own exe and server, every world it uploads checked. `--worlds
<folder>` is still taken, for old command lines, and ignored with a WARNING
in the preflight.

`--no-selftest` skips the exe patches' self-test in steps 1–2. Omit it
when the owner requests the full release self-test.
It is said as a WARNING in the preflight, the plan, the step-2 output and the
summary, and written in the tag's message and the record's commit ("Shipped
WITHOUT the exe patches' self-test"), so it stays visible which release went
without it.

After the preflight it **prepares and stages everything before maintenance**,
which players don't see (a patch no list offers yet, the release folder,
the server's image, built on this machine and loaded on the host, which
compiles nothing: its one core keeps the running matches); then it plans maintenance, to start **30 seconds after the
last running match ends**, so Play locks and no new match starts, and at
its end (or as soon as no match has run for 30 s), swaps it all in at once (the downtime is the
restart). Players wait only for the matches that run, never for a build.

The order, as it runs:

1. **Preflight**, nothing players see. It says exactly what's missing: ssh
   to the jump host, through it to the live host, the patches server; the
   release lock free; nix; `$SKHID_GAME` with the original launcher (its
   sha256); `$SKHID_STOCK_DB` with the stock sha256 (cached by size and
   time); free disk here and there;
   srp-game-data builds; the release's revision `<n>` (the target exe's + 1,
   or `--revision <n>` above it; not below main's `REVISION`); live: main's
   `REVISION` (the last release's) is the live exe's or above and below
   `<n>` (below the live exe's: the last record's PR is not merged; `<n>` or
   above: that revision went out before and was rolled back), the tag
   `026g-rev<n>` and the branch `release/record-rev<n>` are not on origin,
   git has a user here (`user.name`, `user.email`: the tag and the commit
   are made as that user), and `gh` is signed in; the
   admin page answers the jump host (not with `--no-maintenance` or `--now`); no
   maintenance planned already; no
   release folder left unfinished; `download/` on the file system of the
   target's folder; srp26's container and its image ID, which must be what
   `srp-026g:latest` names (else a restart would run an image no release made); the list's
   rows on the patches server, and every URL of every row giving the file
   (as the updater fetches it, not a web page, the size and sha256; whole
   the first time, then from the cache above); patch_12 offered from
   revision 12 on; with
   `--resources`: the name is `resources.db.patch_<n>` (the release's revision),
   srp-game-data reads it over the stock db, it is neither published nor
   listed yet. Live: the website's pages made from the game data (the
   Maps tab, the calculator): when main's `built-from.tsv` names other
   patches than the list (and the `--resources` file) or other `leave-out`
   rules than the base (a retired map), it rebuilds both
   with `release/build-site` in a worktree of the commit, **in the
   background from the start of the preflight** (right after the fetch,
   beside every other check and step 2's uploads and builds; log `site.log`
   in the work folder; 9 to 13 min; the
   same commit, list and patch again: seconds, from build-site's cache,
   `~/.cache/skhid-release/site/`, each file's sha256 checked; the dry run
   builds them too, so the real run after it takes them from there; the
   patches cached in `~/.cache/skhid-release/patches/`, FFDec 26.0.0
   downloaded there, dbgrab built there from the commit's `tools/re-kit` (its copy
   kept by the tree hash of `tools/re-kit/common/dbgrab`: built again only when that changes) with the
   unpacker checked out as `tools/vostok-resources-db` in the main checkout,
   or `$SKHID_DBGRAB`). Nobody rebuilds them by hand before a release.
   It is watched between steps and during the ZIP build. Its result
   is one line when it ends, and a failed rebuild stops the run when it is
   seen (in step 2: like any failure there), always before maintenance; a
   stop for anything else kills it. The server's source carries the
   rebuilt pages, so the server code is built (`--server-code no` is
   refused then, by the dry run too), and its image waits for them. Last, which server-code
   files differ, which settings
   main's compose file newly passes that the target's `.env` sets (names
   only: their values take effect at the recreate), and whether main
   changes what a match computes (a `next` row of `simulation_changes.tsv`,
   above: then the image must be built; with none, a note when the exe's
   patches changed since the last tag). No world check (above).

   **The exe patches' self-test** starts in the preflight, as soon as the
   commit to build is known (`origin/main`, fetched), in the background, in
   a worktree of that commit of its own (`$work/selftest-src`):
   `srp-026g/client-patches/selftest_026g.py`, its Linux part, on
   `$SKHID_GAME`'s `survarium.exe`, in the commit's dev shell with nixpkgs'
   Python unicorn, its builds on every core, about 5 min, ~0.4 GB; log
   `selftest.log` in the run's work folder. The script watches it between
   steps and during the ZIP build. A failed check stops the run (in the
   preflight: nothing done; after the lock: like any failure of step 2,
   below), so a stale check is seen minutes in, not after the ZIP, the
   image and the staging. The dry run runs it too and waits for its result
   at the end of step 2 (a failure is one of its problems). The patch's fix
   is a PR, then a new run; `--no-selftest`: none, see above. It is the
   release's check of the exe's general rules (no byte changed undeclared,
   no relocation or branch into a rewritten byte, every hooked function's
   ABI, every branch target known), and the `selftest` check of
   `tools/check` (`tools/checks/selftest.sh`, the same `run_selftest`) runs
   it for a PR that changes its inputs, so a PR that breaks it fails there.
2. **The lock, then everything prepared and staged**, nothing players
   see, the independent parts at the same time: `upload-patch` (with
   `--resources`; the patches server and Dropbox at once; it adds the row;
   no server offers the patch before the swap), then `build-server-db` (of
   the list, with that row, in the background) beside `build-zip` (of the
   commit checked in step 1) and `build-torrent` (the
   torrent of the whole game folder, `skhid-rev<n>.torrent`, signed with the
   release's key, `private/release/torrent-signing.pem`, and put into the ZIP
   as `game/torrent/skhid.torrent`: `srp-026g/docs/notes/torrent-downloads.md`;
   no key, or one that is not the commit's `release/signing.pub`'s pair: the
   preflight stops; the owner makes it once with `release/make-signing-key`
   and commits `release/signing.pub`; `--test` signs with the test
   environment's own pair, `torrent-signing-test.pem` and
   `release/signing-test.pub`, `make-signing-key --test`, so a test torrent is
   never a player's; a revision srp came up on once, then rolled back,
   must build the same ZIP again or it stops: `--revision` the next). The
   checks of `deploy`
   on both files; then the **release folder** on the target (below) with
   both files staged in it (sha256 checked there, `chmod 644`) and
   `changed.txt`. With server code: the image built **here** from main's
   source (with the rebuilt pages) by rootless podman from nixpkgs
   (`build_image` in `lib.sh`, about 2 min; it needs this machine's
   `/etc/subuid` range), uploaded as `image.tar.zst` (~40 MB) with the
   source's `src.tar`, sha256 checked there; the running image tagged
   `srp-026g:before-rev<rev>-<stamp>` by its ID, then `docker load` makes
   the new one `srp-026g:latest` (the running container is not touched).
   Then the self-test's result, waited for when it still runs (`waiting for
   the exe patches' self-test`): passed, and an exe whose arena (`.srpx`) is
   the one the self-test linked (its `arena sha256` line against
   build-zip's `exe.sha256`; the record keeps that hash beside the exe's),
   else a stop.
   **What runs at once, and where it is joined.** The server image needs
   the lock and the finished pages. While the ZIP builds, the release takes
   each result as it arrives, so the image can start as soon as the pages
   pass. Without a page rebuild it starts when the lock is taken.
   `build-server-db` runs alongside `build-zip` and then `build-torrent`.
   All three must finish before the checks of `deploy`. The server data,
   ZIP and bot data upload together. As soon as the image is ready,
   `src.tar` and `image.tar.zst` join them. Each upload needs a matching
   SHA-256 on the host before `docker tag` and `docker load`. The script
   waits for any remaining self-test and page jobs before maintenance.
   Each background part's output is a log of
   its own in the work folder (`site.log`, `selftest.log`, `image.log`,
   `server_data.log`, `build-zip.log`, `up_*.log`). The ZIP also prints live
   progress. Each completed job gets a summary in the main log.
   The local builds run at nice 10. Any failure stops the release before
   maintenance. Cleanup stops each running job and waits for its processes
   to exit before putting anything back. The staged files are removed, the
   image tag is restored and the new patch's row is removed from the list.
   No maintenance has been planned. The file stays on the patches
   server, unlisted: a run with the same `--resources` takes it as it is
   (no second upload), one with other bytes replaces it (never listed,
   never offered).

   **The first release with server code after #1395 proves the image path**
   (owner, 2026-11-06: merged untested on a server, "we will test during
   release"). Until one has, no server has ever loaded an image built here.
   In that release, check the staging log for
   `Loaded image: srp-026g:latest`; on the live host
   `docker image inspect -f '{{.Id}} {{.Created}}' srp-026g:latest` is a new
   ID, created minutes ago, and `srp-026g:before-rev<rev>-<stamp>` names
   the running one; after the swap, srp26 runs the new ID (the release's own
   checks) and logs its game data line. Write the outcome into the release
   record. If the build here or the load fails, the release stops before
   maintenance with nothing players feel: report it to the owner; building on the host
   instead (`docker compose build srp26` over the folder's `src.tar`, unpacked) only on the
   owner's word.
3. **Staging complete.** The log records the revision, hashes and ZIP entries. The script proceeds directly to the selected release mode.
4. **The maintenance, after staging**: a POST to the admin page
   (`tab=maint`, `minutes`) from the jump host, whose address must be in
   the target's `SRP_ADMIN_IPS` (behind Caddy with
   `SRP_WEB_TRUST_PROXY=on`). The admin path and token are read from the
   target's `.env` into variables and handed to curl as its config on
   stdin: never printed, in no command line. It checks the countdown on the
   launcher page and prints the planned time. The minutes (the admin page
   takes whole minutes, 1 to 10080):
   - `ceil((last_match_ends_in + 30) / 60)`, at least 1, where
     `last_match_ends_in` is what `/api/stats` says: the seconds until the
     last running match ends at the latest (its time left; a match still
     loading counts its whole wait, countdown and 15 min), 0 when none
     runs. A match ending in 5 min (300 s, or 299): 6; none: 1.
   - An srp from before that field (revision 15 and older): 1 with
     `"matches":0`; else the most "Time left" (`≤ <m> min`) of the launcher
     page's matches + 1 (30 s, rounded up), when the page gives one for
     every running match (≤ 9 min: 10); else a whole match and 30 s, 16.
     The log says which.
   - `--minutes <n>`: `<n>`, planned at the same point (after staging).
   - `--end-bot-and-private-matches`: the same over the normal matches alone,
     `last_normal_match_ends_in` for `last_match_ends_in` (below).
   - `--no-maintenance` or `--now`: nothing is planned (below).
5. **The swap, at the planned time at the latest**: while it waits for it, it reads
   `/api/stats` every quarter of a minute, and once `"matches":0` has held 30 s (the
   plan's margin) while Play is locked (the countdown's last 30 min), it goes on at once
   ("no match has run for 30 s: swapping now, N min before the planned time"): the plan
   counts a match's whole time limit, and matches often end sooner (by their rules, or
   their players leaving). Else, at the planned time, once the launcher page says the
   server is down and `/api/stats` says `"matches":0` (it waits up to `--match-wait`,
   default `$SKHID_MATCH_WAIT_MINUTES`, else 15, more), the script notes srp's newest backup of srp.db, stops srp26,
   keeps the old files in the folder, puts the folder's rollback in, puts the server
   data **and the ZIP** in place (hard links renamed over the old files:
   atomic; the ZIP goes in while srp26 is stopped, never after its start:
   see below), sets
   `SRP_MIN_PATCH_REVISION=<rev>` (that line only; it must be at least the
   highest patch, or srp refuses to start) and
   `SRP_RELEASED_EXE_SHA256=<the sha256 of the ZIP's game exe>` (that line
   only: the match server reads it at its start and asks no game that
   reports this exe for its file, so the first players of a release do not
   each upload the exe the release just gave them; any other exe the
   server has not stored is collected as before) and runs
   `docker compose up -d --no-deps --force-recreate srp26` (after any
   `.env` change the container is made anew, never just restarted).
6. **Checks**: the container running, healthy, not restarting; the
   log's `game data:` line; `/patches` and `/game` the list's (with any
   rows of `mirrors.tsv` among each file's URLs);
   `/api/client-files` names the new ZIP and (an srp that says it)
   `min-revision <rev>`; and it prints what srp's log says of the
   release's exe (`Executables: the release's own is sha256 …`; an srp
   from before the setting says nothing, which is said and fails
   nothing). Then srp.db: at its start srp copies it with `VACUUM INTO` to
   `backups/srp-<unix>.db` before it opens it, so that copy is the state
   just before the release; it is copied (`docker exec ... cat`) into the
   folder and, from live, to the jump host (`$SKHID_BACKUP_DIR`, default
   `/srv/skhid-backups/srp-db`: folder 700, files 600, a line in
   `SHA256SUMS` there), its sha256 compared on both ends.
   Live only, after the record (step 7; it is `release.sh`'s step 8; never `--test`),
   `release/publish-dht <the torrent>` puts the
   torrent's signed item on the public DHT (BEP 46: the newest release, for
   updaters that cannot reach the site; `skhid.dht`, signed by
   `build-torrent` with the torrent; the release's own libtorrent,
   `nix build ./srp-026g#skhid-dht`). A failure is a warning, not a stop:
   every updater that shares puts the same item again; run it again by hand.

   **Why the ZIP goes in before the start.** The site is srp26: it answers
   nothing while srp26 is stopped, and from the start on it serves the
   new `/patches`, the new `min-revision` and (read from the file each
   time) whatever ZIP is in `download/`. A ZIP put in after the start (as
   before 2026-10-21) left a gap of the checks and the srp.db copy in which
   a launcher found the old ZIP current, downloaded the new patch and
   enabled PLAY: the old exe was then refused at its sign-in with the
   game's "You're using an outdated version of the game." The updater now
   also keeps PLAY off for an exe under `min-revision` and, while the
   launcher stays open, asks the site every 10 s and starts the launcher
   anew when it offers another ZIP or revision (`client/updater/README.md`,
   "PLAY and the server's revision"). Put a ZIP by hand only with srp26
   stopped, or together with its restart.
7. **The record, live only, once it all went out** (never after a stop or
   a rollback: those leave no commit and no tag; `--test` makes neither):
   - an annotated tag `026g-rev<n>` on the commit that was built (main as
     the preflight fetched it; its `REVISION` is still the one before, and
     `--revision=<n>` makes the exe again), its message the UTC time, the
     ZIP's, the server data's and the exe's sha256, pushed;
   - the commit `Release revision <n>` on that same commit, as the git
     user: `REVISION = <n>`, the revision table's row (after the highest
     one: the UTC time, the tag, the commit, the exe's sha256 without and
     with the server, the ZIP's size and sha256, the server data's, the
     content patch, and what it shipped: the merged PRs since the tag
     before, the record PRs left out), a `CHANGELOG-SKHID-026G.md` entry
     under the rule, `TODO` for the owner to word, with those PRs, and
     `release/patches.tsv` as the server offers it (the row
     `upload-patch` added), the Maps tab, the calculator and the skills when
     step 1 rebuilt them (so main's pages match its list, as the web-server
     test wants), the item tables (`srp-026g/docs/data/`) of the server data
     it shipped where an item changed (the first 50 changes in the commit's
     message, the PR's body; none: no table in the record; step 2 already
     ran the tool on that data, so a failure stops before the swap, and one
     in the record leaves the tables out with the step by hand), and `<n>` in place of a `next` row of
     `simulation_changes.tsv` (said in the commit); pushed as
     `release/record-rev<n>`, a PR opened
     (`gh pr create`) and merged as a merge commit (`gh pr merge --merge`).
   A step gh or git cannot do is said at the end, loudly (`RELEASED, BUT
   THE RECORD IS NOT COMPLETE`), with what to do, and the run ends with 1:
   players have the release. The usual one: a rule of the repository (a
   review required) lets the token open the PR but not merge it; the PR
   stays open, and the next release's preflight refuses until it is
   merged (a merge commit).

   Why the release records itself after the fact, from the built commit,
   and not a bump commit made first and built: what is built is exactly
   main as reviewed, no commit nobody reviewed; a release that stops or is
   rolled back leaves nothing to undo on main; and the tag names a commit
   that is on main. The cost: the tagged commit's `REVISION` is the one
   before, so the tag's message says the `--revision` it was built with.

A **failed check** (srp refusing to start, `/patches` wrong, no backup of
srp.db, the ZIP not handed out) prints srp's last log lines and the lines
where it says why — `srp: the game's files: <data> lacks what srp's code
names`, `srp: SRP_MIN_PATCH_REVISION is …`, `srp: cannot load the 0.26g
accounts: … lacks …` — and runs the folder's rollback at once, then checks
srp26 is up and `/patches` is as before.

A **stop after the lock and before the swap** (a failure or Ctrl-C,
during the build too) cancels the maintenance when it was planned (only
after staging), removes the staged files (the folder stays, state
`stopped`, with its release.log) and puts the image tag back: the server
is as it was. A published patch: after staging it stays with its row
(the next run goes without `--resources`); during staging its row goes
and the file stays on the patches server, unlisted (no player is offered
it): the next run with the same `--resources` takes it without uploading it
again, one with other bytes replaces it (never listed, never offered). A stop in the swap before anything moved starts srp26
again as it was.

Every wait (for the planned time or for
`"matches":0`) answers Ctrl-C within a second or two: its sleeps are
`sleep & wait`, which a trap interrupts.

### A quick release: --no-maintenance

When the owner doesn't want a countdown (a small fix, few players on),
`--no-maintenance` skips it: no maintenance is planned and the admin page is
never asked (the preflight doesn't check it, nor `SRP_ADMIN_*` and
`SRP_WEB_TRUST_PROXY`). After staging, it waits for `"matches":0` on `$TARGET_SITE/api/stats`
(`--match-wait`, default 120 min here; past it, a clean stop: nothing
swapped, the staged files removed, state `stopped`). Right
before it stops srp26 it checks `/api/stats` once more: a match begun meanwhile
is waited for (within the same limit), and the stop follows a
`"matches":0` by one ssh. The swap, the checks and the rollback are the same.

What players see: those in a running match lose nothing (the swap waits for
`matches:0`); those in the lobby get a ~30 s "server sync" while srp26 is
made anew and reconnect by themselves; the launcher shows no countdown.
The progress lines show the time since staging instead of the time to
the planned end. `--minutes` and `--no-maintenance` are refused together.

### Right now: --now

`--now` means now: **no maintenance is planned and no notice given**.
After staging it swaps at once, **matches running
or not**: they end without results. Right before it stops srp26 it says
how many matches run (`--now: <n> match(es) running: the stop ends them
now, WITHOUT RESULTS`), and its last lines say how many it ended; both are
in the folder's release.log. The script
rolls back automatically if the new srp fails its checks. `--now --no-maintenance` is the same thing (accepted, with a
note); `--now --minutes` is refused; `--match-wait` is ignored. Use it only
when the owner asks for it: every player in a match loses that match.

### Normal matches only: --end-bot-and-private-matches

Between the default and `--now` (the owner, 2026-11-22: "only stops bot
matches and private ones", "but normal ones are fine"): the release waits
for the **normal matches** alone, those neither against bots (Player vs Bots,
a PIN room made with bots) nor of a private room (a PIN). One long bot or
private match no longer holds everyone. Everything else is the default: after
staging the maintenance is planned 30 s after the last normal match ends
(`last_normal_match_ends_in`; or `--minutes`), Play locks, and the swap comes
once `"normal_matches":0` (sooner once that held 30 s while Play is locked;
`--match-wait` after the planned time), whatever bot and private matches
still run. Right before it stops srp26 it says how many matches run and of
which kinds (`--end-bot-and-private-matches: <n> match(es) running (<b>
against bots or of private rooms, 0 normal): the stop ends them now, WITHOUT
RESULTS`); its last lines and the folder's release.log keep the numbers.
With `--no-maintenance` it waits for `"normal_matches":0` from the end of staging
instead. `--now` with it is refused.

The target's srp must say the normal matches apart: `/api/stats` gives
`normal_matches` and `last_normal_match_ends_in` from the server change that
added them on. A target without them is a preflight problem (the release
stops before the lock), never a silent wait for every match or for none:
release it without the option, or with `--now`. So the option works from the
release after the one that ships that server change. Omit it when the
owner wants bot and private matches to finish too.

### The release folder

Every release keeps a folder on its target:
`$TARGET_DIR/release-rev<rev>-<UTC YYYYMMDD-HHMM>[-<label>]/` (live:
`$SKHID_LIVE_DIR`, test: `$SKHID_TEST_DIR`). It holds:

| File | What |
|---|---|
| `state` | `staging`, `swapping`, `released`, `stopped`, `rolled-back` or `rollback-refused` |
| `release.log` | what the run printed (no secret is ever printed) |
| `Survarium-0.26g-srp-files.zip`, `server-game-data.db` | the new files, staged here; the swap hard-links them into `download/` |
| `new.sha`, `old.sha` | sha256sum of the new files, and of `download/`'s before |
| `old-Survarium-0.26g-srp-files.zip`, `old-server-game-data.db` | `download/`'s files before the swap (hard links) |
| `srp-<unix>.db`, `srp-db.name` | srp.db as it was before the release (srp's own start backup) |
| `image.old`, `image.new`, `min.old` | the image IDs before and after, `SRP_MIN_PATCH_REVISION` before |
| `released-exe.old` | the `SRP_RELEASED_EXE_SHA256` line of `.env` before (empty: there was none) |
| `changed.txt` | the server source files that changed, the ZIP's changed entries |
| `src.tar`, `old-src.tgz` | with server code: main's source, the tree's files it replaced |
| `rollback.sh`, `rollback.env` | the rollback (`release/host-rollback.sh`) and what it puts back |

A folder left in `staging` or `swapping` (a run that died) blocks the next
preflight: look at its `release.log`, finish or roll it back, then write
`stopped` in its `state`.

### What to watch

- The preflight: every line `ok`.
- The background parts' starts (`... started in the background`: the
  self-test and the site's pages in the preflight; the image, the server
  data and the uploads in step 2); each one's result comes when it ends,
  whatever step runs then (`ok       the exe patches' self-test (4:51): all
  checks passed`, `ok       the Maps tab and the calculator: rebuilt ...`,
  or the stop); `2. waiting for ...` when a step needs one still running.
- During staging: the builds and the staging (`2. ...`), the self-test's
  result last (`the exe patches' self-test: all checks passed`, after its
  arena check), then `3. staging complete`.
- After staging: the plan's line at once, with its minutes and where they
  come from (`/api/stats`, the launcher page, or a whole match), and the
  launcher countdown (none with `--no-maintenance` or `--now`); then `5.
  waiting for the planned time` and the swap.
- The ZIP's entries against the current ZIP (build-zip's list, shown again
  before maintenance and in `changed.txt`): `survarium_skhid.exe`,
  `updater_skhid.exe` and `bugtrap.dll` always differ (the revision: the
  exe's byte, the other two's version resource, built with
  `SKHID_REVISION=<n>`; players get the new updater at their next launcher
  start); anything else must be explained by a merged change. If the release scope is uncertain, review the candidate ZIP with `release/build-zip` before launching the real run. Tell the owner which file is unexplained and which change would be deferred.
- After the swap: the checks, the srp.db copy on both ends; then a game
  updates, downloads the patches, signs in; an old game is refused. Ask
  before starting any game window (Wine: unset `WAYLAND_DISPLAY`, run the
  exe directly).

## Rollback

```sh
release/rollback [--test]                                # the release folders and their state
release/rollback [--test] [--keep-db] release-rev<rev>-<stamp>[-<label>]
```

It runs the folder's `rollback.sh <folder>` on the target (by hand there:
`sh <folder>/rollback.sh <folder> [--keep-db]`, as root): the ZIP and the
server data from before (renamed into place), `SRP_MIN_PATCH_REVISION`
and `SRP_RELEASED_EXE_SHA256` back (or their lines removed), the server
source back, the image that ran
before tagged `srp-026g:latest`, and srp.db as it was before the release
(the folder's copy; or, when the run did not get to keep one, srp's own
backup in the volume made by the new start; none at all means the new srp
never opened srp.db, and it is kept as it is). Every change to srp.db since
the release is lost; `--keep-db` keeps today's srp.db, only when the
release changed no schema and no player got an item of its new patch. It
makes srp26 anew and waits for it.

When srp refuses the old files (the accounts name items the old data
lacks), the rollback stops srp26 instead of letting it loop, says **roll
forward with a fixed patch** (the next revision), and prints the command
that puts the release back from its folder. The updater deletes local
patches the server's list no longer has; published patches stay on the
patches server.

## The test environment

`--test` does everything the live release does, against the test
environment: `$SKHID_TEST` in `$SKHID_TEST_DIR` (compose project
`srptest`, `$SKHID_TEST_COMPOSE` to change it), its site and game server
(`build-zip --test` makes a ZIP for them, compared with the test site's),
its own patches server and list (`$SKHID_TEST_PATCHES_SSH/_DIR/_URL`,
`release/patches-test.tsv`; the scripts refuse settings that are the
production folder or URL), its own release folders and lock. The admin
page there allows the jump host. srp.db is not copied to the jump host for
it (it is there). The host also has `/opt/srp-test/redeploy` (a branch on
it, built and recreated) and `/opt/srp-test/teardown`; read
`/opt/srp-test/README-test.txt` there.

## The steps it runs

Each is a script of its own (`--help`; it asks y/N before every write and
shows the command, unless release.sh, already given the go-ahead, runs it):

| Script | Does | Writes |
|---|---|---|
| `release/build-content <rev> --full [--out <folder>] [--tree] [--site] [--manifest] [--no-cache]` (local tests: `--slow` instead of `--full`, or `--slow --delta-from <earlier folder>`; a test of a few changed files is `tools/test-patch`'s, a minute) | the next content patch of `release/content.tsv`: what differs from players' files (the stock db, the listed patches), each file with why; `server-game-data.db` with it; then, from the same patches, the item tables (srp-item-tables; only changes, each said) and, with `--site`, the site's pages (build-site) | a local folder (with `item-tables/`), the patch cache, the steps' cache (`~/.cache/skhid-release/build-content`: a step whose inputs are the same bytes (an edit list: its own bytes, its tool's and the files it reads; the type check: each file's bytes; the server data: its archives; the header lists each key) is taken from it, the same files; delete it any time; `--no-cache` runs every step; with `--slow` instead of `--full`, a quick build for local tests: no check of players' files with the patch, no item tables, `QUICK-BUILD` in the folder, which `release.sh`/`upload-patch` refuse: a release always passes `--full`; `--delta-from <folder>`, a local test's micro-patch mounted over that earlier build's: only the files the game would see otherwise, the server data only when a file the server reads is in it: the quick way to test a small edit; the packs draw into the movies' graphics and the code goes in after, so a lobby code edit composes no pack again); with `--site`, `--tree`'s site pages |
| `release/build-patch <folder> <rev> [--out <file>]` | packs a folder into `resources.db.patch_<rev>` (read back and compared) | a local file | (build-content's step; never by hand)
| `release/upload-patch [--test] [--dry-run] <file>` | publishes one patch: `.tmp`, sha256 there, `chmod 644`, `mv -n`, GET must be 200 with the sha256, then its row in the list; never replaces one | the patches server, the list |
| `release/add-mirror [--test] [--first \| --at <n>] [--dry-run] <file> <url>`, `--remove <file> <url>` | another URL of a listed patch or the game's archive, at once: downloaded as the updater does, not a web page, the row's size and sha256, then a row of srp's `mirrors.tsv` (above); a bootstrap file's URL goes into its row of `release/bootstrap.tsv` instead, and the script is made again | the target's `mirrors.tsv` (a bootstrap file: the checkout), the URL cache |
| `release/build-server-db [--test] [--out <file>]` | `server-game-data.db` from the stock db and the list's patches (local cache checked by size and SHA-256; missing or invalid files downloaded; every primary URL and mirror checked whole once, then by its first bytes; `--urls-checked <file>`: not those release.sh's preflight checked), `srp-game-data build --patch "<file>=<urls>"` | a local file, the patch cache |
| `release/build-site --tree <checkout> [--with <patch>]` | the Maps tab, the calculator and the skills from the stock db and the list's patches (cached, each sha256 checked), FFDec 26.0.0, dbgrab; each `built-from.tsv` must name exactly those; the pages of a clean checkout's commit kept by their inputs (`~/.cache/skhid-release/site/`, the last 4): the same inputs again take them from there; release.sh runs it in the background from the start of its preflight (the dry run too), by hand it is a local preview (`--tree .`) | the checkout's `servers/web-server/{maps,damage,skills,wiki}/`, the cache |
| `release/precheck` | `tools/check build-content selftest bot-map-keys`, at once: what stopped releases near their end, in minutes | the checks' cache |
| `release/build-bot-maps [--test] [<bot-data folder>]` | every offered map's grid, sight tree and tactics by `srp-build-maps` with the server data the release ships, through the grids' job memo ("Rebuilding the bots' maps"), read back by a second store; then the list's `mapdata/built/` rows | `<folder>/mapdata/built` (an earlier one moved aside), `release/bot-data.tsv`, the memo's folder |
| `release/build-zip [--test] [--ref <commit>] [--revision <n>] [--patches <list>] [--work <dir>]` | the players' ZIP from a fresh worktree of origin/main (never this checkout, never `git stash`): `--server`, `--site`, `--revision` (default: the site's exe's + 1; above it), `--required-patches` (every patch of the offered-patch list, or `--patches`'; release.sh passes its list with the new patch: the exe stops at its start without one, patch 49), no resources.db regions; the exe without a server too, both sha256 in `<work>/exe.sha256`; entries against the site's ZIP | a worktree, the ZIP |
| `release/build-torrent --zip <zip> --out <file> --zip-out <zip> --revision <n> [--public-key] [--test] [--patches <list>]` | the signed torrent of the whole game folder (`srp-026g/docs/notes/torrent-downloads.md`): the original game's files (`$SKHID_GAME`, `$SKHID_STOCK_DB`, each by its pinned sha256), the ZIP's files over them, the list's patches (the patch cache); and the ZIP with it in; prints its info hashes; the same inputs, the same bytes | local files, the patch cache |
| `release/build-bootstrap [--dry-run] <players' ZIP>` | once for an updater version: the bootstrap's three files (the updater, its `skhid_torrent.dll`, 7zr.exe) published on the patches server at `bootstrap/<sha256>/<name>`, their rows in `release/bootstrap.tsv`, `release/bootstrap.torrent` and `srp-026g/servers/web-server/bootstrap/Skhid-get.bat` (`srp-026g/docs/notes/torrent-downloads.md`, "Bootstrap"); more URLs: `release/add-mirror <name> <url>`, which makes the script again | the patches server, the checkout |
| `release/publish-dht [--dry-run] [--seconds <n>] <torrent>` | the release's BEP 46 item of a signed torrent on the DHT (its `skhid.dht`, checked with openssl against `release/signing.pub` or `signing-test.pub`), by `skhid-dht` (`srp-026g#skhid-dht`); release.sh runs it after a live release's record (never for `--test`) | the public DHT |
| `release/make-signing-key [--test]` | once, by the owner: the torrents' Ed25519 key beside `release.env` (mode 600) and `release/signing.pub` to commit (`--test`: the test environment's, `torrent-signing-test.pem` and `release/signing-test.pub`); never replaces one | private/release/, the checkout |
| `release/deploy --zip --server-data --revision [--label] [--dry-run]` | the swap on its own (a ZIP from it has no torrent unless it was release.sh's), in a window planned by hand: the release folder, the checks, the rollback on failure | the live host |
| `release/rollback [--test] [--keep-db] [<folder>]` | a release folder's rollback | the target |
| `release/setup-patches-server [--test] [--check]` | once: the patches folder and Caddy's site block for it (validate and reload; either failing puts the backup back) | the jump host's Caddy |

`release/test.sh` runs them all, release.sh and the rollback included,
against stand-ins on this machine (`nix shell nixpkgs#python3
nixpkgs#shellcheck -c release/test.sh`); it sends nothing anywhere.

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

## Record

The release makes it (step 7): the tag, and the merged commit `Release
revision <n>`. What is left to the owner: the changelog entry's wording
(its `TODO` heading and lines: players' words, "update required"), in a
PR of its own. If the run ended with `THE RECORD IS NOT COMPLETE`, do
what it says (merge the open PR as a merge commit; push the tag) before
the next release. The release folder has the hashes in `new.sha` too.

The token `gh` uses on the release PC must be allowed to push branches and
tags and to open and merge PRs (`repo`, or a fine-grained token with
Contents and Pull requests: read and write); a branch rule that requires a
review keeps the record's PR open until someone merges it.
