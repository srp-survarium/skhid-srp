# Older replays play with their own revision's game (0.26g)

**Status: design, 2026-12-04; step 1 being built (below). Nothing of it released.**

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

- **Recommended:** the release ZIP itself, as published: each release uploads its ZIP to the same
  file hosts as its patch (Drive, Dropbox, the patches server: `release/upload-patch`'s path) under
  a revision name, and the updater takes the three files out of it (it already reads ZIPs). Trust:
  the ZIP's sha256 and size, built into the updater at the release (as `SKHID_BUILTIN_PATCHES` is)
  from the revision table and a new `release/revisions.tsv` (`<revision> <sha256> <size> <urls>`).
  A player's updater is always the newest, and a replay needing an old exe is older than it, so a
  built-in list covers every case; no new server route, no signing beyond the updater's own.
  Alternative: a per-revision package of the three files only (smaller, but a new artefact to make
  and record).
- **What exists:** ZIPs 72-84 on the live host now (older release folders were cleaned); every
  release from here on keeps its own by uploading it. Revisions before 72 would need rebuilding
  from their tags (`release/build-zip --ref <tag> --revision <n>`); not tried, and no recording
  of theirs is left (below), so not needed.

## 2. Which patches, and the folder on the player's machine

- The updater makes `game\revisions\<n>\`, a game folder of its own: `binaries\x86\` with the three
  files of revision n's ZIP, the renderer DLLs the install's `binaries\x86` has (DXVK's, not
  revision-bound), `resources\` copied (0.5 MB), and `resources.db` and exactly the patches revision
  n's exe requires, each a **hard link** to the install's (same volume, no copy, no admin). Every
  linked patch is the one the updater checked in place (`patches::ready`); the set comes from the
  exe's bitmap, never from "every patch <= n".
- A volume that refuses hard links (FAT32/exFAT): a clear message, no copy (20 GB). Under Wine the
  links are the Linux file system's.
- Kept: the newest three revision folders (links cost nothing; the three files 17 MB); older ones
  deleted after a replay starts. Alternative: delete each after its replay ends.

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

## Order of work

1. The updater plays a marked replay with revision n's ZIP it finds in `game\revisions\` (handed by
   hand), checked against the revision table: folder, links, fence, start and wait. Proof: the
   rev82 replay with the rev82 release's ZIP, headless.
2. The download of the ZIP (`release/revisions.tsv`, built in at the release; the release uploads
   its ZIP).
3. The server converts at the match's end and stops refusing by age; the lobby and the site follow.
