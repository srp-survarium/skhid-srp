# Older replays play with their own revision's game (0.26g)

**Status: design, 2026-12-04, updated 2026-12-05; steps 1 and 2 built (below). Nothing of it released.**

The owner, 2026-12-04, on #3218 (a kept rev82 replay refused instead of crashing a rev83 game):
"we should somehow allow running older replays ... we can store previous exes on each host and they
know by revision which patches to load and website shouldn't refuse downloading older versions".
So a replay recorded by an older revision **plays**, with that revision's exe on that revision's
content; refusing stays only as the net where no such exe can be had. This note answers how, from
what the code, the releases and the hosts have today (read 2026-12-04).

## 0. Facts this rests on

- **A replay says who recorded it** (#3218): the version chunk's first string, which every game's
  reader skips, is `skhid revisions <from>-<to>` (the recording's games, the server's own figures),
  `skhid no players` (a map alone), or empty (every file made before #3218). `replay_sur.md` §9.
- **An exe knows its own patches exactly.** Every released exe since patch 49 carries the bitmap of
  the `resources.db.patch_<n>` it requires, right after its "Cannot open resources.db.patch_%u"
  text (`patch_026g.py` `required_patches_of`), and mounts every `patch_1.._255` file in its game
  folder. Read from the released exes: rev82's requires 12, 14, 17, 19-47, 49-51, 53-65, 67-69,
  71-77, 79-82; rev84's the same and 83, 84. So "which patches a revision loads" is read from its
  exe, and its folder must hold exactly those (a newer patch there would be mounted too).
- **Patches never change and never leave.** Every `resources.db.patch_<n>` has one sha256 in
  `release/patches.tsv` at every release tag, and no patch has ever left the list (rev54-84). So the
  installed patches hold every older revision's set, byte for byte.
- **The released ZIPs are kept and recorded.** The revision table (`client-patches/README.md`) has
  each release ZIP's size and sha256 from revision 17 on (65 was never released). The live host keeps
  the last twelve or so release folders, each with its ZIP and its `server-game-data.db` (48 MB);
  the rev82 ZIP fetched from there has the recorded sha256, and its exe the recorded one. A replay
  run needs three files of a ZIP: `survarium_skhid.exe`, `bugtrap.dll` (its crash reporter) and
  `skhid_voice.dll` (exe patch 66's ABI); 17.3 MB of the ZIP's 19.7 MB.
- **Recordings are short-lived.** The live host keeps recordings by size (about 4.9 GB, 1000 files):
  on 2026-12-04 the oldest was three days old (rev79). The replays made of them (`.sur`, about 1 MB)
  are kept by `SRP_REPLAY_MAX_MB` (1000) and made only when someone asks.
- **Conversion reads the game data**: chunk 4 is the mode's `.options` of the server's game data,
  and the late joiners' kit objects are counted with its dictionary. An old recording converted
  with today's data gets today's mode config, which its own exe did not play.
- **An old exe shares the player's user data** (`Documents\Survarium`): `user.cfg`, which the game
  writes back, and the baked textures, which patch 70 deletes whole when the game data a bake reads
  differs from its stamp. An older exe on older content would wipe the current game's bakes.

## 1. Where the old exes come from

The owner, 2026-12-05: "usually zips are available at the moment of the install, no need to go for
server for them"; "they can be searched as resources in their own folder per version".

- **One place a revision: `game\revisions\<n>\`.** Its `binaries\x86` holds that revision's three
  files; the updater looks there first for the revision a replay needs, and uses each file only when
  its sha256 is the one `release/revisions.tsv` records (columns: the ZIP's sha256 and size, then
  the exe's, `bugtrap.dll`'s and `skhid_voice.dll`'s sha256, then the ZIP's addresses). Nothing
  depends on how the files came there:
  1. **Kept at the update** (first): when the updater installs a release, the outgoing revision's
     three files are already on the disk; it copies them into their revision's folder first, checked
     against the table (a local build matches no row and is not kept). So a replay of any revision
     this player had installed plays with no download.
  2. **A release ZIP in the folder** (`game\revisions\<n>\Survarium-0.26g-srp-files.zip`, put there
     by hand): checked by its own sha256, its three files taken out (each checked), the ZIP deleted.
  3. **Downloaded** (the fallback): the ZIP from its row's addresses, for a revision the player never
     had (a new player, one who skipped releases, one updating from before this existed: nothing is
     kept for revisions older than his first update with it). It ends in the same folder.
- **What exists:** the table has revisions 72-84, each ZIP's and file's sha256 read from the ZIPs the
  live host keeps (they match the revision table). Revisions before 72 have no row: their ZIPs are
  kept nowhere, and no recording of theirs is left (section 4).
- **Hosting the fallback (not built: the hosts are written only on the owner's word):** each
  release uploads its ZIP to the patches' file hosts (Drive, Dropbox, the patches server:
  `release/upload-patch`'s path) and writes the addresses into its row; ZIPs 72-84 are uploaded
  once. Until then the download has no address and a revision never installed is refused with
  "its files are not here and could not be downloaded".
- **Disk:** the three files are 17.3 MB a revision (6.1 MB deflated, 4.6 MB xz). The folders are
  marked compressed (NTFS; Windows decompresses on read, so the game runs them as they are), which
  should land in between. Releases came about 1.2 a day (rev54 on 2026-11-09 to rev84 on
  2026-12-04): a year uncapped would be about 440 revisions, 7.6 GB raw. So the newest **30**
  revisions' folders are kept (about 0.5 GB raw, less compressed, about a month of releases); an
  older one is deleted, and a replay of it downloads its ZIP again. Alternative: cap by age, as the
  server's kept replays are.

## 2. Which patches, and the folder on the player's machine

- At each replay of an older revision the updater links, beside its three files: the renderer DLLs
  the install's `binaries\x86` has (DXVK's, not revision-bound), `resources\`, and `resources.db` and
  exactly the patches revision n's exe requires, each a **hard link** to the install's (same volume,
  no copy, no admin). Every linked patch is the one the updater checked in place (`patches::ready`);
  the set comes from the exe's bitmap, never from "every patch <= n". A link already there is kept.
- A required patch not installed (section 8) is found before anything is linked: refused, said so.
- A volume that refuses hard links (FAT32/exFAT): a clear message, no copy (20 GB). Under Wine the
  links are the Linux file system's.

## 3. A recording of two revisions, and files without a mark

- `from` != `to` happens only when a release kept the older game allowed. Revision `to` plays it
  when no change of what a match computes lies in (from, to] (`simulation_changes.tsv`), else no
  single exe plays it as it was: refused, said so.
- A file without a mark (made before #3218): refused with "download it again from the match's
  history"; the server makes it anew, marked, while its recording is kept. Alternative: ask the
  server for the match's revision by the match id in chunk 1 (a new route, for files three days old
  at most).

## 4. The server and the site

- **Convert at the match's end and keep** (recommended): the server that ran the match has that
  revision's game data and converter, so the replay is exact; 2-3 s at nice 19 a match. The kept
  `.sur` (1 MB) outlives the recording (5 MB); `SRP_REPLAY_MAX_MB` sets how far back (5000 MB is
  about two weeks at today's rate). The owner's 2026-10-15 rule ("converted on the first ask only")
  is reversed by this. Alternative: convert on ask with the recording's revision's
  `server-game-data.db` from the release folders (the converter then takes game data as an argument
  instead of the process's global; 48 MB a revision on disk).
- The lobby's History and the site's Download stop refusing by age: any kept replay is `ready`; the
  updater decides which game plays it. `incompatible` stays for a recording with no known revision.
- How far back, honestly: today rev79 (the oldest recording kept); from the release that converts at
  the end, as far as the replay cap reaches; never before rev72 without rebuilt ZIPs.

## 5. The player's path

- History's Watch replay or the site's Download, then the replay plays, as now. The updater reads the
  mark; when its own game plays it, nothing changes; else it fetches revision n's ZIP once (20 MB,
  a few seconds, logged; no window), makes the folder and starts that exe.
- A `.sur` opened from disk goes through the updater (its file association): the same path.
- Refused only where nothing can play it: a newer recording ("update the game"), an unmarked file,
  no ZIP for its revision, links refused. A message box in the game's language, as the updater's
  others.

## 6. What stays of #3218

- The mark (server), and `prune` making old unmarked replays anew.
- The game's own refusal (patch 141) for a replay its revision does not play: reached only when the
  exe is started by hand on such a file; never a crash. Its "older" text points to the launcher.
- The rule in `simulation_changes.tsv`'s header (a removed or renumbered row an older recording
  names adds the row): it is what tells the updater that a newer game cannot play that recording.

## 7. Safety

- The old exe is one we released, verified by its ZIP's sha256 before a byte of it runs, started
  only with `-match_replay=<file>` (a replay has no network client: no server is reached).
- Its effects on the player's data are fenced by the updater, which waits for it: `user.cfg` is
  put back as it was, and the baked textures folder is moved aside before and back after (the old
  exe bakes into an empty folder, deleted after); a stranded move is put back at the updater's next
  start.
- Its own bugs (crashes fixed later) end only that replay's window.

## 8. A floor: replays a release stops playing on purpose

The owner, 2026-12-05: "this system should still allow to not load old replays in cases we make
resource compaction for example". Playing old replays is not a promise the project can never break.

- **One value:** a row `floor<TAB><n><TAB><why>` in `release/revisions.tsv` (one at most), committed
  by the release that sets it. A replay with a game older than n is refused by everything that
  decides, with the same rule:
  - the updater (built in): "Replays recorded before game version n are no longer played; only
    version m's own release (026g-rev<m>) plays it", in the game's languages;
  - the server and the site (step 3): History and Download say the replay is too old instead of
    offering it;
  - the game's own refusal (#3218) plays only its own revisions' replays, which a floor never cuts:
    it needs no change.
- **The facts without a floor:** a patch an older exe requires that is no longer installed gives
  "a file it needs (resources.db.patch_<k>) is no longer among the game's files", found before a
  link is made: never a half-made folder or a crash. A revision with no row: "its files are no
  longer available".
- **A release that compacts the patches** (folds them into a new base or fewer patches) must, in the
  same release: set the floor to its own revision (or the oldest whose patches it keeps); delete the
  revision folders below it on players' machines (the updater's prune takes every folder below the
  floor); delete the server's kept replays below it; and remove the rows below it from the table
  only if their ZIPs are taken off the hosts too.

## Order of work

1. The updater plays a marked replay with revision n's game from its folder (step 1, #3231; proof: the
   rev82 replay with the rev82 release's ZIP, headless).
2. The folder filled first by the update itself, then a ZIP put there, then the download (step 2); the
   floor; the release writing its row.
3. The server and the site (waiting for the owner's pick in section 4).
