# Skhid updater (Rust, Win32)

`updater_skhid.exe`: the program the patched 0.26g launcher
(`srp-026g/client-patches/launcher`) starts in the place of the game's own
`survarium_updater.exe`. It keeps the few Skhid files of a player's game
(the patched exe, the certificate, the crash reporter, the start scripts,
the launcher and itself) the same as the ZIP the server's page offers, and
the game folder's `resources.db.patch_<n>` files, which the game mounts
over its own `resources.db`, the ones the server lists ("Patches" below).
New content reaches the players in those patches alone. The game's
`resources.db` is the original's (unpacked only into a folder without the
game), or, from the release that names one, the base: one archive of the
original db and the patches up to a revision, which the updater makes in the
player's folder of the files there, or downloads into a new one ("The base"
below). It never changes bytes inside a `resources.db` (an earlier updater
did: "What earlier updaters left" below).

An ordinary 32-bit Windows program of about 800 KB, like `../bugtrap`: Rust's
standard library and Microsoft's C runtime, linked in (`+crt-static`, as
`cl /MT`; no runtime DLL beside it), the game's icon, a version resource
(Skhid, "Skhid updater", the release revision) and its `asInvoker` manifest.
Windows 10 and later. It imports `kernel32.dll`, `user32.dll` (its message
box), `winhttp.dll`, `ole32.dll` (Network List
Manager's connectivity test, "The player's boxes"), `ws2_32.dll` (the route's
probes, "The route"), `rstrtmgr.dll` (Restart Manager: the programs that
hold a patch file, "Patches"), and `ntdll.dll` and
`api-ms-win-core-synch-l1-2-0.dll` (the standard library's). Its BitTorrent is
libtorrent, in `skhid_torrent.dll` beside it (Windows 10 and later), loaded
only when torrent is on ("BitTorrent" below).

## What it does, and does not

- Asks for Skhid updates at the host in `updater_skhid.url` beside it, else the one it
  was built with (`SKHID_UPDATE_URL`, default `https://skhid.link`). HTTPS
  through Windows' own WinHTTP (its TLS, its certificate store, the system's
  proxy settings); plain HTTP only for `127.0.0.1` and `localhost`. No
  redirect of the update server is followed (a patch file's are, up to 5:
  "Patches"), no cookie kept.
- `GET /api/client-files` → `skhid-client-files 1`, `sha256 <hex>`,
  `size <bytes>`, `min-revision <n>` (the least game revision the login
  server lets in; an srp from before it does not say it); `GET /download`
  → the ZIP. Both are routes of `srp-026g/servers/web-server`.
- Installs only what passes every check, all files or none, and can replace
  the running launcher and itself. The steps, and what a player sees when
  one fails: `srp-026g/client-patches/launcher/README.md` ("How an update
  works", "When something goes wrong").
- If the original `survarium.exe` or `resources.db` is missing, downloads
  the original game from the Google Drive mirror, checks a compiled-in
  SHA-256 and installs the missing original files before the Skhid overlay.
  A new player can unpack the overlay into an empty folder and start
  `Skhid.bat`. No Google login, browser confirmation or administrator
  prompt is needed. Allow about 10 GB of free disk space. The game is
  unpacked with `7zr.exe`, a file of the Skhid archive beside the updater
  (`extractor/`): nothing that is run is downloaded on its own.
- After the Skhid files, at every start: what the updaters of before the
  patches left beside this one (their record of `resources.db`, its journal,
  copies and blobs) is deleted, best effort ("What earlier updaters left"
  below).
- Before PLAY, the drive of the game folder needs 5 GB free
  (`logic/src/disk.rs`; patch 70 keeps up to 3 GB of baked textures in
  `game\user`).
  With less, PLAY stays off and a box in the game's language says so; Retry
  asks again, Cancel leaves PLAY off until the next start.
- Then, at every start, the patch step: `GET /patches`, the server's list
  of resources.db's patches, each with its SHA-256 and the addresses of its
  file (1 to 8, tried in order: mirrors; plain HTTP or HTTPS, any host);
  every patch file is checked (hashed only when it changed since its last
  hash: the quick check), a patch file the list has
  not is deleted, a listed patch that is missing or damaged is downloaded
  from the first address that gives it. Required: PLAY stays off until
  every listed patch is in place ("Patches" below).
- Keeps PLAY off for a game the server would refuse: a game exe that says
  an older revision than the server's `min-revision`. While the launcher
  stays open after the update it asks the server again every 10 s, turns
  PLAY off while a server that answered stops answering, and starts the
  launcher anew (whose updater updates) when the server offers another ZIP
  or revision ("PLAY and the server's revision" below).
- Never takes a Skhid file it cannot read for one it installed ("A file
  that cannot be read" below): blocked by Windows Security, or held by
  another program, the update stops with PLAY off and a box that says what
  to do, with Retry; else the file is repaired, or the failure names it.
- Writes `updater_skhid.state` (what is installed)
  and its log (what it did; no account name, no password; it does hold
  the game folder's path) beside itself, a file of its own each run (see
  "The log" below). `updater_skhid.lock`
  prevents simultaneous installs in the same folder. The patch step writes
  its own files beside it too (listed under "Patches").
- With the launcher's "Allow torrent" on (off until the player turns it
  on), asks the DHT for the release's signed newest revision while it asks
  the site; when the site does not answer, updates from the revision's
  signed torrent (the Skhid files, the original game's files, missing
  patches) without waiting for it; and shares
  every file of it the folder has while the launcher is open, on a port
  it picks once and keeps ("BitTorrent" below); off, none of it. The DHT, no
  PEX, UPnP or uTP, no service, no crash upload, no administrator rights (its manifest says `asInvoker`;
  without one Windows takes a program named "updater" for an installer and
  asks for elevation).

## The log

Each run of the updater writes its own file in the game's `logs` folder
(`game\logs`, beside `game\torrent`; made when missing),
`updater_skhid.<start>.log`, `<start>` the run's start in local time
(`updater_skhid.2026-11-15_14-03-07.log`), with `_2` .. `_99` past the
highest a run of the same second made (`logic/src/run_log.rs`,
`exe/src/log.rs`). A run's file is made new (never another run's, never cut)
and grows to 16 MiB at most; a last line says when the rest of a run is not
written. Before it is made, the least recently written runs' files (by their
last write, not their names: a clock set back) are deleted while 100 or
more, or 500 MiB or more, are there, so at most 100 remain; the files of
this run's second are never deleted, and one Windows refuses is passed
over. Only names of
exactly that form count; the `updater_skhid.log` of the updaters before is
not read, written or deleted. A box that names the log gives that run's
file; a text written in advance says "the newest
`game\logs\updater_skhid.<date>.log`". The crash reporter
(`client/bugtrap`) takes the recent ones.

Before its file is made, every run deletes the logs the updaters and games
before kept beside the updater (their history is not kept): the stamped
`updater_skhid.<stamp>.log` and `srp_patches.<stamp>.log`, the unstamped
`updater_skhid.log`, `srp_patches.log` and `srp_patches.old.log` (written no
more), and the seeding runs of `updater_skhid.seed-logs\` (the folder removed
once empty). A file a program holds is skipped. The engine's old logs in
its user folder the game deletes itself (`srp-026g/docs/notes/run-logs.md`).
The updater does nothing else with `game\logs`: it
is no file of the ZIP or of a torrent, never hashed, checked or deleted as
one.

## How it is started

| Command line | Who | What |
|---|---|---|
| `"<exe>" "update" "\\.\pipe\vostok_updater_pipe-<product>" ...` (also `full_update`) | the launcher | The update, reported over the launcher's pipe in the messages of the original updater (`logic/src/pipe.rs`). It stays until the launcher says stop or goes away, asking the server every 10 s meanwhile ("PLAY and the server's revision") |
| `"<exe>" "copy" "<pipe>" ...` | the unpatched launcher | Answers "copy done" at once: nothing needs copying |
| `updater_skhid.exe check` | a person, a script | The update without a launcher, every patch file hashed whole whatever the quick check's record says: the repair, when a patch file may be damaged in a way the quick check does not see (bytes changed in place with the size and the time kept, as no program does by chance). When the ZIP replaces the updater itself, the new one is run at once (`check`, `quiet` as given) to do the patch step, and its exit code is this one's. An error is a message box |
| `updater_skhid.exe check quiet` | a script | No box either. Exit code 0: done or nothing to do; 1: failed (the reason is in the log) |
| `updater_skhid.exe check ... torrent` / `direct` | `Skhid-get.bat` (`check torrent`), the tests (`direct`) | `check` takes torrent as the word says, else as the launcher keeps its "Allow torrent": user.cfg's `enable_torrent_seeding on` (`game\user\user.cfg`, as the language), taken only once the launcher's one-time reset is done (`launcher_skhid.torrent_reset` beside user.cfg, launcher patch 15); else off |
| `updater_skhid.exe ready` (`quiet`: no box) | `play_skhid.bat`, `play_skhid.sh` before they start the game | Reads only: no lock, no server, nothing written but the log. Exit code 1 (and a box that says to start the launcher) when the last patch step did not end `ready` (a new overlay since, too), or the patch files are not now what its list says (one missing, damaged, or one more; told by the quick check's record alone, no file read: one that changed is the launcher's to hash, under its bar); else 0 |
| `updater_skhid.exe play [<game options>]` (`quiet`: no box; `wait`: stays until the game ends, exit code 1 when it ended with an error) | the launcher's PLAY and the play scripts (`wait quiet`), in a download with `updater_skhid.relay` | Starts the game on the player's route ("The route" below): the relay, unprobed; direct, probed; Automatic: the server itself when it answers, else the relay (`srp-026g/deploy/relay/README.md`). A round of a route answers when its login TCP, lobby UDP and match UDP each echo 64 KiB each way within 5 s (`route/src/lib.rs` `PROBE_BYTES`, `ROUND`; "The check" below): some providers cut a flow to foreign hosting after its first tens of KB. A route that does not answer is told apart in a box with Retry (no internet, the server offline, the relay down); blocked here while the relay answers, the launcher's row turns to auto and Retry goes through the relay (`quiet`: at once); a server that restarts is probed every 5 s while its box counts the seconds, and the game starts by itself once it answers. With `-server=` or `-match_replay=` among the options, or no `updater_skhid.relay`, the game is started as given. Exit code 1 when the route does not answer or the patches are not ready |
| `updater_skhid.exe offline [<game options>]` | the launcher's OFFLINE (its patch 19), with PLAY's game options | Bot matches against `srp_offline.exe` on this computer ("Offline" below). No download, no lock. Exit code 1 when it could not be played |
| `updater_skhid.exe replay <id> <token> <sha256> <size>` | the patched game (patch revision 14) | "Watch replay": fetches one replay and starts a second game that plays it (below). A problem is a message box |
| `updater_skhid.exe replay <id> <token> <sha256> <size> quiet` | the tests | The same with no window at all: the problem is in the log and the exit code (1) |
| `updater_skhid.exe range <token>` | the patched game, with the lobby's range link | The shooting range: fetches the range's setup, starts the local host `srp_offline.exe range` and tells the site its port ("The shooting range" below). Never a window or a box, no lock; exit code 1 when it did not start (the reason is in the log and in the site's `failed` call) |
| `"<exe>" seed \\.\pipe\skhid_seed-<pid>` | the patched game, started by the launcher with "Allow torrent" on: from its login screen on, matches too | Shares the folder's revision torrent until the game closes its pipe (the game's end); answers the game's stats switch. No window, no box, no lock, nothing fetched or installed; its own run logs, in `game\logs\seed\` ("BitTorrent" below). Anything after `seed` but the game's pipe: exit code 1 |

Exit codes: 0, 1 (failed), 2 (the launcher's pipe could not be opened), 3
(an internal error; logged).

It must be in the game's `game\binaries\x86` folder. From anywhere else it
says so and does nothing.

## Layout

| Folder | What |
|---|---|
| `logic/` | Everything that needs no Windows, as a library whose one dependency is Ed25519 (`ed25519-compact`, the torrent's signature): SHA-256, DEFLATE and CRC-32, bencoding, the torrent (its files), its signature, the release's DHT item (`newest.rs`), the record of what was checked (`shared.rs`), the upload cap, the ZIP reader and its name rules, the text formats (the server's answer, the installed state, the list of resources.db's patches, the quick check's record) and what the patch step decides, the launcher's pipe messages, command-line splitting, the server address and a patch's. `cargo test` there runs on any host |
| `exe/` | The program: WinHTTP, files, the pipe, the install with its undo, the texts a player sees. Built for `i686-pc-windows-msvc` with `rust-lld` and Microsoft's C runtime, as `../bugtrap`; `res/` holds its icon and version resource; `src/libtorrent.rs` is the one caller of the DLL |
| `route/` | `relay-client`: the route's probes (login TCP, lobby and match UDP), in rounds by `logic`'s `route::Check` ("The route" below) |
| `extractor/` | `7zr.exe`, the extractor the updater runs, with where it is from and its licence |
| `torrent-dll/` | `skhid_torrent.dll`: libtorrent-rasterbar 2.0.12 behind a small C API (`skt.h`, `skt.cpp`), and `skhid-dht`, the same API on Linux for the release (`release/publish-dht`); `default.nix`, built by `srp-026g/flake.nix` (`skhid-torrent-dll`, `skhid-dht`) |
| `tests/` | `test_updater.py`: the real exe against a web server on 127.0.0.1, with the test in the launcher's place on a real named pipe (Windows only). `test_db_patches.py`: the patch step and what earlier updaters left, Windows or Wine. `test_play_gate.py`: PLAY against the server's revision and the watch while the launcher stays open, Windows or Wine. `test_game_download.py`: the original game's download. `test_unreadable.py`: a Skhid file that cannot be read, Windows or Wine. `test_run_logs.py`: the run logs in `game\logs`, the old ones beside the updater deleted, Windows or Wine. `test_torrent.py`: BitTorrent (the updater with its DLL) against a local tracker, a local DHT and libtorrent peers, Windows or Wine; `test_seed.py`: the game's sharing. `fake_exe/`: a stand-in for the game and the launcher that writes down how it was started; it also holds a file as the game or an antivirus does, and is the launcher's end of its pipe, for the tests under Wine |

## PLAY and the server's revision

The login server lets a game in when its exe says a patch revision of
`SRP_MIN_PATCH_REVISION` or more (byte 7 of the sign-in's version field:
`srp-026g/client-patches/patch_026g.py`, `REVISION_SITE`), and answers any
other with the game's own "You're using an outdated version of the game."
Nothing else is compared: not the patches, not the ZIP. So an updater that
enables PLAY must know the exe it installed is one the server lets in
(`exe/src/gate.rs`).

**The revision gate.** `/api/client-files` says `min-revision <n>`, the
server's setting. After the overlay the updater reads the revision the
installed `survarium_skhid.exe` says (`logic/src/revision.rs`: the PE's
sections give the file offset of 0x380862, where the patched exe has
`C6 44 24 27 <revision> 90` and the original `8A 0D 9E AE 9D 00`, revision
0). A lower revision than `n` keeps PLAY off ("Error", and "The server lets
in game revision n and up; this game is revision r, and the update to it is
not offered yet (the server is being updated). ..."), before the patch step. That is a server whose ZIP is older than its setting: a
release half put in place. An exe whose site is neither (another program, a
build whose site moved) or that cannot be read is logged and let through:
the login server still decides. A server that says no `min-revision` (srp
before it) is not checked. A run the site did not answer, with torrent on,
takes the newest revision the release signed (its DHT item, "The update
check" under "BitTorrent") as that number: an exe that says an older one
keeps PLAY off ("Game revision R is out; ... could not be downloaded").

**The watch.** After its last message to the launcher (PLAY on, or off with
the gate's words) the updater stays, as the launcher wants, and asks
`/api/client-files` every 10 s until the launcher closes (PLAY starts the
game and closes it):

| The server | The updater |
|---|---|
| answers as it did for this run (the same ZIP and `min-revision`) | nothing |
| offers another ZIP or another `min-revision` | starts the launcher anew (state 15, the pipe closed, the launcher's mutex waited for, `launcher_skhid.exe -product_name=<product>` started: as after a new launcher), whose updater updates. A launcher with one of the updater's boxes open closes only once it is dismissed; the new one is never started while the old one holds its mutex (a second launcher would say "already running" and end, and the first then close: none left), and after an hour of waiting the updater ends without starting one |
| answered at the start, then misses two answers in a row (no connection, a status but 503) | state 22: the launcher says "Server maintenance..." and turns PLAY (and Enter) off (`srp-026g/docs/notes/launcher.md` 5.4) |
| answers again after that | starts the launcher anew |
| did not answer at the start (PLAY with what was checked, "No update check: ...") | PLAY stays on while it does not answer; once it does, the launcher starts anew when its ZIP is not the one installed or it says a `min-revision` |
| was not waited for: the DHT named the newest signed revision first | the same, but only a `min-revision` newer than the game exe's starts the launcher anew (its ZIP over a torrent's waits for a start the site answers first) |
| answers 503 (busy, or reading a new ZIP) | no news |

So a launcher left open over a release turns PLAY off while the server is
down and updates once it is back, instead of starting the old exe into the
"outdated version" refusal.

**Why.** On 2026-10-21 players met that refusal after an update that
enabled PLAY. The release put the new ZIP in place only after the server's
restart and its checks (and the copy of srp.db to the jump host): in that
time the server listed the new patch and let in only the new revision while
it still offered the old ZIP. A launcher started then found the old ZIP
current, downloaded the new patch, and enabled PLAY for the old exe. The
release now puts the ZIP in place while srp26 is stopped
(`release/lib.sh`, `swap_server`); the gate makes such a server loud and the
watch repairs an open launcher by itself. `tests/test_play_gate.py` plays
the half release (with and without `min-revision`), the ZIP coming while
the launcher is open, the server going away and coming back, an offline
start, a launcher with a box open (never a second launcher beside it), the
original exe, an exe the updater does not know, and `check` replacing the
updater.

## A file that cannot be read

Each Skhid file the state says is installed is hashed at every start. One
that Windows does not let the updater read is never "up to date"
(`logic/src/file_error.rs`, `look` in `exe/src/main.rs`); the log names it
and Windows' error code (`<name>: cannot be read: <words> (error <n>)`):

| Windows says | The updater |
|---|---|
| 2, 3: not found | downloads the archive and puts the file in place (as before) |
| 225 `ERROR_VIRUS_INFECTED`, 226 `ERROR_VIRUS_DELETED`: Windows Security blocked it | stops: nothing downloaded (the write would be blocked too), PLAY off, its own box (below) |
| 32, 33: another program holds it from everyone | read again, six times 200 ms apart; still held: stops, PLAY off, its own box |
| anything else (5, access denied; a disk error) | a repair: the archive downloaded and installed again; when that fails, the install's error names the file and Windows' words ("Cannot replace x86\survarium_skhid.exe: Access is denied (error 5). ..."), PLAY off |

225 or 226 at the install's write, rename or a folder's making, and at a
patch file's write, rename, delete or read back, is the same stop. So is a
file the updater has just written that is gone, or denied to it (5), when
it reads it back, or gone the moment it was put in place
(`file_error::Stop::after_write`): an antivirus took it. A program file
(`.exe`, `.dll`) the state says is installed and that is gone at the start
is put back by the repair, and then the same box (with OK) says the
antivirus may remove it again.

The stop's box is the updater's own (`MessageBoxW`, Windows' Retry and
Cancel buttons), in the game's language (as "Watch replay"'s, below),
the launcher's line saying "Error" meanwhile. For Windows Security it is
the box of "The player's boxes" below:

```text
Game files removed by antivirus: survarium_skhid.exe
Windows Security or another antivirus took it for a threat (a false positive). PLAY stays off until it is let through.
Run Skhid-defender-setup.cmd (beside Skhid.bat); with another antivirus, exclude this folder: E:\Survarium_SkhidSRP_0_26\game\binaries\x86
Log: E:\Survarium_SkhidSRP_0_26\game\logs\updater_skhid.2026-11-15_14-03-07.log
```

```text
survarium_skhid.exe is in use by another program. Close the game, then try again. PLAY stays off until then.
```

Retry runs the update again from the start; Cancel leaves PLAY off (exit
code 1). `check quiet` shows no box: the log has `STOPPED: <file> is
blocked by Windows Security` (or `held by another program`), and the exit
code is 1. A file the player may edit (`.bat`, `.sh`, `.txt`, `.url`) that
cannot be read, is blocked or is held is left alone (logged), as one the
player changed is: the game does not need it. The words do not name the
buttons: they are in Windows' language, which may not be the launcher's.

**Why.** On 2026-10-21 Windows Security did not let a player's updater
write revision 27's `survarium_skhid.exe` (error 225), then, once it was in
place, read it (225 again). The updater took a file it could not read for
one that was the same, said "up to date" and turned PLAY on, and the
launcher crashed at PLAY a minute later.

## The route

In a download with a relay (`updater_skhid.relay`), the player's route is
one of three (`logic/src/route.rs`, `exe/src/route.rs`, the one owner):

- **Automatic**: PLAY checks the server's own login and lobby/match ports
  and starts the game there when they answer, and through the relay only
  when the direct route fails its check ("The check" below). The update's
  own check decides the update's route the same way, once a run.
- **Relay**: PLAY starts the game through the relay, unprobed; HTTPS goes
  through the relay only.
- **Direct**: never the relay. PLAY probes (a direct route that does not
  answer is told why).

A run has one route (`Shown::route`): the pick, or in Automatic what the
check found (neither answered: direct), as if the player had picked it.
Every HTTPS request of the run to the site goes by it (`SiteRoute`, which
the HTTP layer takes with every request): through the relay's CONNECT
service (port 8080 of the relay, to the site's own address alone; TLS still
checks the site's name) or straight, never the other way after a failure.
In Automatic the first request to the site waits for the check (a few
seconds; up to some 15 s when the direct route is blocked). Hosts that are
not the site (Google Drive, Dropbox, archive.org, the patches server) are
asked straight, in their lists' order. A replay opened from a link decides
its route the same way when it has to download (`route::decide`).

**Why one route.** Until 2026-12, Automatic asked the site directly and went
through the relay only when a request failed before its answer. A player
whose provider cuts flows to the server after some 15-20 KB (2026-12-05,
Windows region Russia) got every answer's headers directly; the 19.7 MB
ZIP's body then stalled until WinHTTP's 30 s timeout (error 12002), four
tries, while the same run's check had found the direct route blocked and
the relay answering.

Found blocked (the direct route does not answer, the relay does:
"Blocked on this network"), the choice moves to Automatic by itself,
saved: the launcher's row reads "Relay: auto (on)" from then on, as the
message says, and the player's to change.

It is kept in `game\user\launcher_skhid.route` (one word:
`automatic`, `relay`, `direct`; beside user.cfg). The updater never makes
`game\user` (the launcher and the game make it, copying the player's settings
from `Documents\survarium` once): without it, nothing is saved and the log
says so. Before
the player has chosen, the updater decides once by the Windows region
(`GetUserGeoID(GEOCLASS_NATION)`, not the language: Russian speakers
elsewhere are not blocked): Russia (203) Automatic, any other Direct, and
saves it at once, so that from then on it is the player's. Under Wine the
region is the prefix's (`HKCU\Control Panel\International\Geo`), the United
States unless set: Direct.

The launcher shows it in its "Relay" row (launcher patch 16): "Relay: auto",
"on" or "off", and in auto what the probe picked, "auto (on)" or "auto
(off)"; three states in words, not a tick box, which has two. The updater
sends `0A <view>` at its start (Automatic: "probing", then what the probe
found, in a thread of its own); a click on the row's gear opens a menu of
the three, and on its pick (`22`, `23`, `24`: auto, on, off) the updater
saves the choice, says the new view and runs the update again by it. One
function, `route::Shown::on`, takes what the row shows and what happened (a
pick, a probe's end, a block found) to what it shows next, the choice to
save and whether to probe.

**The check** (`logic/src/route.rs` `Check`, the one rule; the probes in
`route/src/lib.rs`). Through the relay the game's ping is higher (about 60 ms
measured on 2026-11-20), and the route holds for the whole game, so the
relay is taken only when the direct route really fails. A round is the three
probes together (login TCP, lobby UDP, match UDP), each carrying 64 KiB each
way (`PROBE_BYTES`: a provider that cuts a flow after its first tens of KB
fails it), 5 s at most (`ROUND`: some 200 KB each way, 1.6 s at 1 Mbit/s,
with time to send again what was lost; a UDP probe's missing datagrams are
sent again every 0.5 s); the direct route's next round starts no sooner than
5 s after the one before, so its rounds are spread over the seconds.

- Any round whose three probes all answer: direct, at once (the usual case:
  one round, as long as the answers take).
- Nothing of the direct route answers: 3 rounds (15 s), then the relay.
- A probe of it answered in a round where another was lost or cut (the
  login TCP, say, and a UDP probe not): packets lost on the way, or a block
  of a part, and more rounds tell which: 5 rounds (25 s), then the relay. A
  block that passes TCP and drops or cuts UDP still ends at the relay.
- The last game played direct: one more round (4, or 6).
- The relay has one round: it answers whole, or neither route does.

At most 6 rounds of the direct route and the relay's one: 35 s. The
server's name is asked of DNS once for a check: a slow answer is waited for
by the next round, not asked anew.

The route PLAY starts a game by after a check is kept beside the choice, in
`game\user\launcher_skhid.route_played` (one word: `direct` or
`relay`; written when it changes; not written for the relay chosen, which
is not checked). It is the next check's evidence (the one more round after
`direct`), never a shortcut past it.

The log has every check, of PLAY and of the launcher's row (`route:`), with
each round and each probe that failed:

```
play: route check (last game direct): direct in 1 round: (1) answered -> Direct(203.0.113.5:8010)
play: route check (last game direct): direct in 4 rounds: (1) login TCP TimedOut, lobby UDP TimedOut, match UDP TimedOut; (2) ...; (4) ...; relay: answered -> Relay(203.0.113.8:8010)
play: route check (last game none): direct in 2 rounds: (1) login TCP ok, lobby UDP TimedOut, match UDP ok; (2) answered -> Direct(203.0.113.5:8010)
```

A box that waits for a server that restarts asks one round every few
seconds; the check runs when it goes on.

A request through the relay is one of a WinHTTP session opened with the
relay's CONNECT service as its proxy (`WINHTTP_ACCESS_TYPE_NAMED_PROXY`),
not a request with the proxy as its option (`WINHTTP_OPTION_PROXY`): Wine 11
takes that option and ignores it, so under Wine every such request went
directly (seen 2026-11-20: with the relay chosen and the direct way closed,
no CONNECT reached the relay). Through a proxy Wine also asks with the whole
address in the request line (`GET https://skhid.link:443/api/...`), inside
the tunnel too; Caddy takes it and asks srp for the path alone
(`tools/check relay-site`).
Without `updater_skhid.relay` nothing is sent and the box stays hidden.

## A game left running

Before the launcher's PLAY starts the game (`play` without `wait` or
`-match_replay=`), it closes every `survarium_skhid.exe` an earlier start of
this folder left running: a process of this Windows session whose image is
this folder's game exe, the whole path compared whatever the letters' case
(`logic/src/leftover.rs`, `exe/src/leftover.rs`). Its visible windows get
WM_CLOSE (the game quits; the crash box, BugTrap's dialog inside the game's
process, closes and lets it end); what still runs 3 s later is terminated
and waited for up to 5 s. The log names each one and how it ended
(`play: earlier game, process <id>: Closed(WhenAsked)`, `Closed(Terminated)`
or `Failed(...)`). A game of another folder, the play scripts' games and
other programs are never touched. One that cannot be closed (refused by
Windows, or still running after it was terminated) is a box in the
launcher's language with Retry and Cancel, and the game is not started.

**Why.** On 2026-11-23 a player on revision 72 could not aim in matches
while the menu and the keyboard worked, until he restarted the computer: an
earlier game that never ended held the mouse (DirectInput, exclusive, which
the game takes in a match), so the new one got none.

## The player's boxes

The problems players meet most each have a box of the updater's own
(`logic/src/problem.rs`), whose first line is a title the site's "If
something goes wrong" (the home page) quotes, so that a player matches the
box to its line. The title begins with fixed words for the problem and goes
on with what failed: the file, the host, how. Then what happened, one line
of what to run (a file beside `Skhid.bat`), and the log's path. In the
game's language (English, Russian, Ukrainian, German, Polish); the box's
caption is `Skhid: <the fixed words>` in English always.

| Title begins | When | What to run |
|---|---|---|
| `Game files removed by antivirus: <file>` | Windows Security's 225/226 on a Skhid file; a file just written that is gone or denied when read back, or gone once in place; a program file gone at the start (put back, OK box) | `Skhid-defender-setup.cmd` (or exclude the folder named); for a patch of resources.db, in `game`, which the script does not exclude: Windows Security > Protection history > Allow on device, and that folder as an exclusion |
| `Download failed: <file>, <damaged / cut short / a web page instead of the file / refused (HTTP n) / no secure connection / not usable>[ at every address]` | every address of a patch, of the game's archive (`survarium-026g.7z`) or of the Skhid files (`<host>/download`) failed, one of them with an answer (the first that answered says how). An address that broke off while its file came answered: cut short, never "no connection". No secure connection (TLS, a certificate: also the update server, as `<host>`) | `Skhid.bat` again; for no secure connection, this PC's date, time and time zone, and no program intercepting HTTPS |
| `No internet connection: ...`, `The server is offline: ...`, `The server is restarting: ...`, `Blocked on this network: ...`, `The relay does not answer: ...`, `No connection: ...`, each `<host> did not answer (<how>)` or `no address of <file> answered (<how>)` (or `<host>: the game server does not answer` for a 502, 503 or 504 of the site's proxy) | nothing answered before its answer's headers (WinHTTP's 12007 name not found, 12029 connection refused, 12002 timed out, 12030 connection cut off: `logic/src/network.rs`), or the site said the game server behind it is down; then told apart by what answers now (`logic/src/diagnosis.rs`, below) | what helps, and only that: nothing to run for no internet, a server offline or restarting; the launcher's "Relay" row for blocked here or the relay down; `Skhid-network-setup.cmd` for no connection |

Nothing answered: the updater asks the server's site (`/api/stats`, 5 s at
most each step) directly and, with a relay, through it (its CONNECT service),
and, only when neither answers, whether this PC is online: not when
Windows says it is not (Network List Manager's `GetConnectivity`, the
network icon's own test), nor when the site's name is not found by DNS;
where Windows cannot say, as Wine may not, the name alone tells. One
function, `diagnosis::diagnose`, takes the player's route (the one the
update went by; direct without a relay) and what answered each way. With
Automatic either way does, so a relay that answers now is no failure (the
update is tried again) and the row is never told to change:

| Directly | Through the relay | Told |
|---|---|---|
| the site, its proxy saying the game server is down (502, 503, 504) | anything | The server is restarting: back in a minute. Waited for, below |
| nothing | the site | Blocked on this network: "Relay" is now on auto (the row turns itself, "The route"); Retry goes through the relay |
| nothing | nothing; PC online | The server is offline: try again later |
| nothing | nothing (or no relay); PC offline | No internet connection: check your network |
| nothing | no relay; PC online | No connection: a firewall may block the game (`Skhid-network-setup.cmd`) |
| the site (the relay was the route) | nothing | The relay does not answer: set "Relay" to auto or off |

PLAY's probe (the game's login and lobby/match ports) goes through the same
function, a site that answers but game ports that do not counting as "the
site only": blocked when the relay's ports answer, else no connection.

A server that restarts (a release stops it for a minute; its site's proxy
answers 502 meanwhile) is waited for, and the wait is the player's to end:

- the launcher's updater: no box. "Server maintenance..." (PLAY off), and
  the launcher's line reads "The server is restarting. Next try in 5 s.",
  counting (message `13 <seconds>` each second, launcher patch 16; `13 00`
  ends the count). Every 5 s the site is asked (`/api/stats`); once it
  answers the update runs again and PLAY comes on. Closing the launcher
  ends it.
- PLAY, and the updater by hand: the box, with Retry and Cancel, and a last
  line "Next try in 5 s." that counts. Every 5 s the route is probed (by
  hand: the site asked), and once it answers the box presses its own Retry:
  the game starts (the update runs). Cancel ends it. `quiet`: no wait,
  exit code 1.

Nothing says when the server will be back: the site's proxy answers a bare
502, and the server's own announcement (the admin page's maintenance) is
the minutes until it stops, shown in the game.

```text
Blocked on this network: skhid.link did not answer (timed out)
Your provider blocks the server, but the relay answers: "Relay" is now on auto (at the launcher's bottom left). Try again.
Log: E:\Survarium_SkhidSRP_0_26\game\logs\updater_skhid.2026-11-15_14-03-07.log
```

The box is shown when the run ends in an error, or in PLAY without an
update check, after the usual tries, with Retry and Cancel, as a stop
above. Retry runs the update again from the start; Cancel ends the run as
it came out (an error with PLAY off, or PLAY with what is installed), and
the launcher is not told the English words again: the log has them ("No
update check: skhid.link didn't answer. It may be restarting or offline, or
a firewall or this network may block it. ...", "every address failed: ...",
what answered each way and the diagnosis). `check quiet` shows no box and
asks nothing more.

**Why.** On 2026-10-25 players whose provider blocks the server saw
"skhid.link did not answer in time. Check the internet connection and try
again.", in English under a Russian launcher, and found the way out (the
three programs in their VPN's split tunnelling) on Discord. On 2026-11-02
the owner asked for a box per problem of the site's list, clear enough for
a player to match. On 2026-11-20 the owner: the VPN advice was given while
the server was down, the right only sometimes; the boxes now tell the
server down, restarting, no internet and a block apart, and a block's way out
is the relay.

## Offline

OFFLINE starts `updater_skhid.exe offline` with PLAY's options and an optional final launcher
pipe name (launcher patches 19 and 23). The launcher stays open during startup. The updater
runs the state machine in `logic/src/offline.rs` through `exe/src/offline.rs`.

1. Refuses what PLAY refuses, with PLAY's box (`patches::ready`: the folder's files not those the
   last update checked), a relay file that cannot be read included; and, in the game's language, a
   folder without `srp_offline.exe`. Closes a game of this folder left running, as PLAY does. Never
   downloads, never takes the install lock. With the bots' files
   missing, changed on the server or not to be played ("The bots' data") nothing starts: the click is
   saved, and the launcher, whose updater runs again once this one ends, downloads them. Without an
   answer of the server the files that still play are played, else a box; a box also with too little
   free space (the download and the 5 GB the game needs).
2. The real server: the route PLAY would take, without its check (a download with
   `updater_skhid.relay`: the relay when chosen, or when PLAY last went through it on Automatic, else
   direct), else the `-server=` of PLAY's options. None known (a build with its server built in and no
   relay): no sync, and `serve` without `--real` signs in locally only.
3. `srp_offline.exe sync --real <it>` (no window), until it ends, however; then `srp_offline.exe serve
   [--real <it>]`, its standard input and output pipes the updater holds, until it says `ready` on its
   output (once it listens; a second OFFLINE's waits there for the first one's hold of the data). The updater
   sends the phase and elapsed seconds over the pipe for the launcher's download line. Closing
   the launcher cancels startup.
4. Start the game in `game\binaries\x86` with PLAY's options, replacing its server with
   `-server=127.0.0.1:47234`. Set `SKHID_OFFLINE=1` only for the game. Once the process starts,
   tell the launcher to close. When the game ends, close the server's input so it saves and stops.
5. A server that ends before it listens, while the game plays, or with an error when asked to stop:
   a box (its exit code, its log `game\logs\srp_offline.<date>.log`), exit code 1.

PLAY (`updater_skhid.exe play`, a relay download): just before the game starts,
`srp_offline.exe sync --real <the address the game gets>` in the background, no window, never waited
for: the offline bot rewards reach the account. `srp_offline.exe` serialises its runs itself.

Checked: `logic/src/offline.rs`'s tests (the command, the game's options, the real server by the
route, every transition); `tests/check_offline.py` under Wine (stand-ins for srp_offline.exe and the
game: sync, serve, the game, the server stopped; no real server; a relay download, and a relay file
PLAY refuses; a server that cannot start; a folder PLAY refuses; none there).

### The bots' data

Player vs Bots offline needs the bots' map files, `game\offline\mapdata\` (5.7 GB, 261 files on
2026-12-23: the maps' `.mapdata`, the built grids, sight and tactics, the routes;
`srp-026g/docs/notes/offline-mode.md`, "The bots' data"). Nothing of them is downloaded,
hashed or deleted without a click on the launcher's button (the owner, 2026-12-23), for a new version of
them neither: each run asks for the list alone (27 KB). `updater_skhid.botdownload` beside the updater
keeps what is left (`logic/src/bot_data.rs`, `Left`):

| State | From | The updater |
|---|---|---|
| nothing | every listed file in place, or no list seen yet | nothing |
| `seen <left>` | the list has files the ledger (below) lacks, or has in another version: their bytes | nothing; the button asks |
| `clicked <total> <left>` | the button clicked for them | downloads those files, in later runs too, until all are in place |

The launcher's button is told what it is (message `0D`, `bot_data::button`):

| The button | When |
|---|---|
| "DOWNLOAD OFFLINE" | something is left to download, for everyone; its tooltip says how much |
| "... OFFLINE", "42 % OFFLINE" | clicked: waiting, then the per cent of that download |
| "OFFLINE" | nothing left; or the server does not answer and the files in place still play |

Whether files play with the installed game is the offline server's own word: `srp_offline check`
(`srp::offline::plays_bots`) runs the check its lobby offers the maps by (each `.mapdata` read, the keys
of its built files worked out, those files and the map's leaves looked for) up to the first map that
passes, 0; none: 1. That is about a second, and up to half a minute when no map passes. The updater asks
after the update, and once for each server and state of the files (`updater_skhid.botcheck`). Files that
do not play show the download without a connection too; a click then says that files have to be
downloaded, and the download starts by itself once the server answers.

A download does not start with less free space than it and the 5 GB the game needs. Files the list no
longer has are deleted at the end of a clicked download, so that one broken off leaves the old files
playable; a list that only drops files asks for no click. To stop a download that was clicked, delete
`updater_skhid.botdownload`.

A clicked download brings the folder in line with the server's list (`exe/src/bot_data.rs`, the
rules in `logic/src/bot_data.rs`), after it said "The latest version of the game is installed", in
the pauses of the server's watch (`gate.rs`): it never keeps PLAY off, and the watch goes on meanwhile.

- `GET /bot-data`: lines `<path> <sha256> <size>`. A 404: the server offers none, nothing is done. A
  list that cannot be read changes nothing. Paths are checked before any is joined to the folder.
- `mapdata\bot-data.txt` is the ledger of the files in place, in the list's form: a file's line is
  added once it landed checked, and taken out before it is replaced or deleted, or once the file is
  found not to be the listed one. `srp_offline` reads it, and never writes a path it names.
- A listed file is hashed only when it changed since the updater put it there (size, last-write time,
  file ID: the record `updater_skhid.botdata` beside the updater); missing or not the listed file:
  `GET /bot-data/<path>` into `<file>.skhid-new`, from where an earlier download stopped (`Range`),
  checked by its SHA-256 and moved into place. A 503 (the server's downloads are taken): again in
  15 s. A file that fails 4 times, or a disk error, ends the step for this run.
- A file of the ledger that the list no longer has is deleted; no other file of the folder is
  touched (`srp_offline` keeps its own there).
- The launcher's bar shows the download (states 9 and its progress, "(2/40)"), PLAY on (launcher patch
  20); a click on PLAY closes the launcher, which stops it, and the next start goes on. Not while
  "Server maintenance..." holds PLAY off.

Checked: `logic/src/bot_data.rs`'s tests (paths, the list, the record, what is done with a file,
what is left, the button); `tests/check_offline.py` (OFFLINE with files missing, changed or not to be
played, with and without a server);
`tests/test_bot_data.py` under Wine (nothing downloaded before a click, a
changed file alone after it, the button without a server; downloaded after "latest" with PLAY on; nothing read again at the
next start; a file gone from the list deleted, a changed one downloaded, another file of the folder
kept; a damaged file the ledger named downloaded again, a partial one resumed, a ledger file no longer
listed deleted; no list).

## Watch replay

The lobby's History offers a replay of a match the player played. The
server sends the game a link `replay <id> <token> <sha256> <size>`; the
patched game (`srp-026g/client-patches`, patch 29, revision 14) starts
`updater_skhid.exe` beside itself with that link as its arguments and does
nothing else with it. The updater (`exe/src/replay.rs`, the rules in
`logic/src/replay.rs`):

1. Takes `replay` only as that exact word, then exactly four arguments:
   8, 32 and 64 lower-case hex digits and 1 to 10 digits, the size 1 byte to
   64 MiB (an optional fifth word `quiet` is the tests' no-window mode).
   Anything else: "This replay link is not valid", nothing fetched.
2. Holds its own lock, `updater_skhid.replay.lock`: an update and a replay
   download never wait for each other; a second replay at the same time is
   told "A replay is already being downloaded".
3. Needs `survarium_skhid.exe` beside it (what PLAY starts).
4. Asks its configured site (`updater_skhid.url`, the same rules as an
   update: HTTPS, plain HTTP for this computer alone, no redirect followed,
   no cookie) for `GET /replays/<token>`, into
   `<game>\replays\srp_<id>.sur.part` (a file of exactly the link's size at
   most), reads it back from the disk, checks its size and SHA-256, and
   renames it to `srp_<id>.sur`. A file of that name with the right size and
   checksum is used again without a request. A connection that fails or
   breaks off is tried three times; a status is not (404 and 410: "expired
   or already used"; 429 and 503: busy; any other, a 3xx too: "error <n>").
5. Keeps the ten newest `srp_<8 hex>.sur` of that folder (the new one
   always among them) and deletes the others and any other id's `.part`;
   no other name there is touched.
6. Makes the check of `updater_skhid.exe ready` (read only, the one
   `play_skhid.bat` and `play_skhid.sh` make): while the last patch step did
   not end `ready` (a new overlay since, too), or the patch files are not
   now what its list says, the game is not started. The player is told that
   Skhid has not finished updating `game\resources.db.patch_*`, to start `Skhid.bat`
   (the launcher) and then ask for the replay again; the log has the
   `ready: NOT READY: ...` line and `replay: FAILED (NotReady)`, the exit
   code is 1. The replay stays in the folder, checked, for the next ask.
7. Starts the game as the launcher's PLAY does, from `game\binaries\x86`:
   `"<x86>\survarium_skhid.exe"
   -match_replay="<the file>"`, no
   `-localization=`: the game plays it in its own language (the one chosen
   in its Settings, game patch 79). The game reads its command line as ANSI
   text and a value in quotes as one value, spaces and all (read in the exe:
   `srp-026g/docs/notes/client_patch.md` section 3.27). The path is given as
   it is when the ANSI code page holds every character of it and it is at
   most 259 bytes; else its short (8.3) form when that does; else the player
   is told to move the game to a folder with Latin letters.

Every problem is a message box in the game's language (the `localization`
line of `game\user\user.cfg`, which the game's Settings and the
launcher's menu write, read only; English for a language the messages are
not written in, or without one) and a line `replay: FAILED (<problem>): <text>`
in the run's log. The log names the token by its first 6 hex digits
only. No progress is shown while the replay downloads (at most 64 MiB).

The one call of the message box in the replay's code is `notify` in
`exe/src/replay.rs`, behind `if !quiet`, and the replay returns from `run`
before any of `main.rs`'s own calls of it: with `quiet` no window is made
(`tests/test_replay.py`, `QuietSource`, reads the source to keep it so).

## The shooting range

The lobby's "Go to shooting range" makes the server send the game the link
`range <token>` (32 lower-case hex digits); the patched game (patch 29's
second link shape) starts `updater_skhid.exe range <token>` beside itself.
The updater (`exe/src/range.rs`, its machine and rules in
`logic/src/range.rs`):

1. Takes `range` only as that exact word, then exactly one argument of 32
   lower-case hex digits; anything else is logged and nothing is done.
2. Asks its configured site, with the replay download's rules and the run's
   route, for `GET /range/<token>`: 200 with 1 to 65 536 bytes, the range's
   setup. The site answers a token once, so a GET is tried again only when
   it never left this computer (no connection, no TLS).
3. Writes it to `<game>\offline\range-<token>.setup`.
4. Starts `<game>\binaries\x86\srp_offline.exe range --setup <that file>
   --game <game>` from `binaries\x86`, with no window (`CREATE_NO_WINDOW`),
   its input and errors nothing, its output a pipe of which one line is read:
   exactly `ready <port>` (1 to 65535, `\n` or `\r\n` after it), within
   180 s (the first start after an update makes the server's game data,
   minutes on a hard disk; the lobby waits 200 s, so it hears of a late host
   from here). The host takes the archives' SHA-256 from this updater's
   records of them ("The quick check" below, and the base's) by the same
   rule; the records' format and rule are read there too
   (`srp-026g/servers/srp/src/offline/checked.rs`): change both together.
5. Tells the site `GET /range/<token>/ready?port=<port>` (200), and exits.
   The host runs on: it is in no job object of the updater's, and nothing of
   the updater's ends it.
6. On a failure it tells the site `GET /range/<token>/failed?code=<n>`, best
   effort: 1 no `srp_offline.exe`, 2 it did not say `ready` (it ended, its
   first line was something else, or it said nothing in 180 s), 3 anything
   else (the setup not fetched or not written, the host not started, the
   site not taking the port). A host whose first line was something else, or
   whose port the site did not take, is ended. One that said nothing in time
   is left to finish the game data it makes, for the next try: its `ready`
   then finds no reader and it exits. A setup file the host did not take is
   deleted.

Never a window or a message box, on any path: no install lock, no launcher,
no game restart. The log has each step (`range: ...`) and names the token
by its first 6 hex digits only. The host must write nothing on its output
after the `ready` line: once the updater exits no one reads it.

## BitTorrent

`srp-026g/docs/notes/torrent-downloads.md` is the spec; `exe/src/torrent.rs`
(the session's one owner: the launcher's settings, the port, the cap, what
the session does, one job at a time, and its events) and
`exe/src/libtorrent.rs` (the DLL's one owner: every raw call, the events
parsed once) the code.

**The engine** is libtorrent-rasterbar 2.0.12 in `skhid_torrent.dll` beside
the updater (`torrent-dll/`: `skt.h`/`skt.cpp`, a C API of some fifteen
functions, every exception caught, results copied into the caller's
buffers; `default.nix`, built by `srp-026g/flake.nix` as
`skhid-torrent-dll`: mingw-w64 for 32-bit Windows 10 and later, static,
Boost headers only, Windows' own hashing (CNG), no OpenSSL; about 2.4 MB;
`build.sh` puts it beside the exe, `client/check-reproducible.sh` builds it
again and compares). The updater loads it at run time from its own folder
(`LoadLibraryExW`, that folder and the system's only); no DLL, one that does
not load (Windows 7 and 8: the DLL needs 10) or one without a function the
updater asks for: torrent stays off, logged, HTTPS as without it. The
session: TCP on IPv4 (all addresses; a test build 127.0.0.1), the DHT on,
no LSD, UPnP, NAT-PMP, uTP or PEX, the extensions `smart_ban` and
`ut_metadata` alone, libtorrent's own connection limits, a busy port busy
(not another one instead), every tracker of the list asked.

**Its files** are in `game\torrent\` (`Layout::torrent_dir`): the ZIP's
torrents and bootstrap copies, and the updater's own (below); the DLL stays
beside the updater. The names an earlier build kept beside the updater
(`updater_skhid.port`, `.torrent.checked`, `.torrent.revision`,
`.found.torrent`, `.torrent-none\`, `.bootstrap\`) are deleted when the
session's owner is made (`Torrents::new`); the ZIP's old copies go with the
install, as any file the new archive has not.

**The launcher's settings.** The update's 4th argument is `torrent` when the
launcher's "Allow torrent" (the box on its main screen, kept in user.cfg as
`enable_torrent_seeding`, launcher patch 15) is on, else `direct` (off until
the player ticks it); the 13th a port (`""`: none, the Skhid launcher has no
port setting; one an older launcher saved still wins), kept while torrent is
off. With no port named, the updater listens on the one it keeps in
`game\torrent\port`: picked free the first time, the same at
every start after (peers that knew it find it again), another one, kept
from then on, when another program holds it. While the updater
runs, the launcher's `1A` turns it on or off and runs the update again
(`main.rs` `Run::Again`, as the original updater's `restart_downloading`):
whatever the pass was doing (a download, the box of a failure, the watch),
it stops, and the pass runs from the start in the same process, with its
states, PLAY or the error, and the watch. What was checked stays (the
torrent's parts; the archive's bytes, which HTTPS goes on from); a
patch's HTTPS part goes, as on any stop. Off stops the engine at once (the
session freed): sharing ends. A tick that does not change it (on twice, or
a DLL that does not load) does nothing. `21` sets the port (answered `15` once listened on, `14` busy; not
kept; the Skhid launcher sends none), `1E` an
upload limit, which may only lower the cap (below; the 0.26g launcher sends
none). The port is
listened on (all addresses) from the start (a port asked while torrent is
off: once it is on), and let go before another updater runs (the new one
after a self-update, the launcher started anew); Windows' firewall may ask
the player once (not after `Skhid-network-setup.cmd`, which lets the updater in).

**The torrent** is trusted by its Ed25519 signature alone: the release's
public key (`release/signing.pub`, read by `exe/build.rs`; a test build
takes `SKHID_TEST_PUBLIC_KEY`) is built in (`logic/src/signed.rs`,
`exe/src/signed.rs`), and a torrent is taken only when its signature
verifies and its revision is not lower than the highest taken before
(`game\torrent\revision`), than the installed
game exe's, nor than this updater's own (`SKHID_REVISION` of its build).
Today it comes as `game\torrent\skhid.torrent`, a file of the players'
ZIP, or as `game\torrent\found.torrent`, the newest one the DHT named
(below); the highest revision of them is the run's. Missing, unsigned,
another key's, older: no torrent, HTTPS as before. Where it comes from and
why it is trusted is one function (`torrent::trusted`). It is kept and passed
on as its `info`, `piece layers` and `skhid` only (`logic/src/torrent.rs`
`canonical`): the rest is outside the signature; libtorrent is given it so,
with the updater's trackers in place of the torrent's (its web seeds
dropped), and checks every piece against its hashes.

**What it fetches**, when the launcher allows it and the site did not
answer the run's update check (it answered: HTTPS, as with torrent off, and
the folder is shared all the same): the original game's files
that are missing (in the place of the 7z from the mirrors), each finished file also against
its build-2777 pin (`logic/src/game.rs` `FILES`) before it is put in place;
and the listed patches that are missing or damaged, each against the list's
SHA-256 before it is renamed into place. A part (`<file>.skhid-torrent` for
the game, `.skhid-part` for a patch) is libtorrent's file of it (each file of
the session's torrent has its own path: a part, a place, or for the files it
neither fetches nor shares a name in `game\torrent\none\`, where
nothing is, so nothing is read of them); it is checked piece by piece when a
run finds it ("checking", state 08), so a game download goes on at the next
start; a part longer than its file is cut to its size, and a finished one is
installed only at the torrent's size. No peer within 20 s, no piece for
60 s, torrent turned off, the signature or the pin wrong: the HTTPS download
as without torrent. PLAY never waits on a peer. Progress, the stall rule and
the end count only pieces that passed their hash (a peer can send blocks
that fail it).

**What it shares**: every file of the torrent the folder has at the
torrent's size, however it came (by torrent, by HTTPS, from the ZIP), from
the end of the update until the launcher closes (`gate::watch`), read only
(libtorrent never writes a file it shares). Its pieces are checked when it
is added, not again before each upload. So the first players of a revision,
who get it by HTTPS, seed it. What was checked is not hashed again
(`logic/src/shared.rs`): each file libtorrent found whole is written into
`game\torrent\checked` by its `pieces root` (BEP 52: the hash of its bytes,
the same in every torrent that holds the file) with what Windows says of it
(size, last-write time, file ID, as the patches' quick check). A file still
so, at a later start or under the next revision's torrent, is given to
libtorrent as had (no read): a release costs the hashing of what it changed
(its patch, the programs it replaced), not of the folder. A record of
before, which knew a file by its torrent's info hash, is none (every
revision's torrent hashed the whole folder again): one last whole check.
Libtorrent hashes a torrent from the first piece of the first file it has
not to the end (a have-list that stops says the check stopped there), files
had or not, so the two kinds are never in one torrent together
(`libtorrent::Role`, one an add): the files the record does not vouch for
are hashed first, alone (the others are in `none\`, passed over); then the
torrent is added again with all that are whole, each only if it is still
the file that was found so (`torrent::Swarm`). Nothing of the torrent is
shared during that check. A check of some files changes only their lines; a
line whose file is gone goes. A check is followed by the torrent's status,
not an alert (one can be dropped): one that ends in a read error, or makes
no progress for 60 s, is a failed check (HTTPS, or only what the record had
is shared).

**Peers** come from the updater's own trackers (the release's list,
`exe/src/torrent.rs` `TRACKERS`; a test build `SKHID_TEST_TRACKERS`), never a
torrent's, and from the DHT (`dht.libtorrent.org`, `router.bittorrent.com`,
`router.utorrent.com`, `dht.transmissionbt.com` its way in; a test build
`SKHID_TEST_DHT`). A piece that fails its hash: the peer that sent it all,
or the one `smart_ban` finds lied, is banned for the updater's run (every
session of it starts from those bans). "No peer within 20 s" counts the
peers connected.

**The bootstrap** (`Skhid-get.bat`'s torrent of the updater, its DLL and
7zr.exe at one version, the spec's "Bootstrap"): `game\torrent\skhid-bootstrap.torrent`,
a file of the ZIP, taken as the ZIP installed it (its SHA-256 in
`updater_skhid.state`). While the file in its place is the bootstrap's (every
piece checked by libtorrent), each is copied into `game\torrent\bootstrap\`,
and shared from there while the updater shares, after it has replaced
itself too; a copy is shared only while every piece of it checks (else it
is copied again). The release's ZIP brings there the pinned files that are
not the live ones (the updater changes at every release); the overlay's
restart rule counts only the programs in `game/binaries/x86/`.

**The update check** (`main.rs` `check`; the spec's "The update check"):
with torrent on, the site's `/api/client-files` (each try on a thread of its
own, `Asking`) and the DHT (`torrent::discover`, below) at once. The site's
answer wins whenever it comes first: the run is then the site's, by HTTPS.
When the DHT names revision R first, the site is not waited for if the game
exe says R or later and its files are whole (up to date), or the run's
torrent is R (installed from it, below); else its answer is waited for after
all. Who answered is one value, `gate::Seen` (`Site`, or `Unasked` with the
newest revision the release signed, if one was named): the patch step's
source, PLAY's least revision (the site's `min-revision`, else the signed
revision) and the watch's rules follow from it. Torrent off: the site alone.

**Without our site** (a bare bootstrap folder, a blocked network after a
release): when the update server is not asked, and the run's torrent is newer than what is installed, or
nothing is, every file of it but the original game's and the patches (the
Skhid files: the updater, its DLL and the launcher too) comes from it, each
checked piece by piece, one already whole kept, installed as an archive's files are
(all or none, Windows Security's refusal or a file gone after it was put in
place a stop, the files of the archive before that this one has not
removed); `updater_skhid.state` then names the torrent's v2 info hash as the
archive, so the server's archive is installed over it once it answers (and
the parts a cut-short download left go then).
The original game follows (by torrent, its pins). The patches: the torrent's
are the list (each in place, checked against the torrent, fetched by it when
missing or damaged, its SHA-256 from the record or the checked file), kept with the
addresses the kept list had for the same file, else none (`"urls": []`: the
torrent alone gives it, until the server's list names it again); `ready`
then holds. No peer gives them: the list built in, as without torrent.

**The newest release** (`logic/src/newest.rs`; the spec's "The newest
release"): the release's signed BEP 46 item on the DHT, under the release's
key, salt `skhid-newest 1`, its sequence number the revision, its value the
facts of the torrent's signature (v2 info hash, revision, signature); its
BEP 44 signature is the torrent's `skhid.dht`. While it shares, the updater
puts it again as it is (at once, then every 30 minutes). The update check
asks the DHT for it for 20 s, or until the site answered (again every 5 s;
a higher one waited for 3 s after one came), takes it only when its
signature verifies with the built-in key and its revision is not lower
than the folder's (the game's, the highest taken, the updater's own) and,
when it is newer than the run's torrent, fetches that
torrent's `info` from its swarm (a torrent of its v2 info hash alone,
libtorrent's `ut_metadata`, 60 s at most), checks it is the item's, and
keeps the signed torrent made of the two (`info` and `skhid`) as
`game\torrent\found.torrent`.

**The upload cap** (`logic/src/upload.rs`): all the sharing of a run, every
torrent and the DHT, within 1 MiB a second (1,048,576 bytes; "1 MB/s"): the
session's upload limit, every peer in one class (by default libtorrent
limits no peer of the local network); the launcher's `1E` may lower it,
never raise it (`0` or none: the cap). The same in the launcher's updater
and in `seed`.

**Sharing from the game** (`exe/src/seed.rs`, `logic/src/seed.rs`; the spec's
"Sharing from the game"): the patched game, while its own
`enable_torrent_seeding` ("Allow torrent", user.cfg's line) is on, makes the pipe
`\\.\pipe\skhid_seed-<its process id>` on its login screen (kept through the lobby and matches)
and starts `updater_skhid.exe seed <that pipe>` beside itself, with no
window. The updater opens the pipe and reads "Allow torrent" as the
launcher's updater does (`win::launcher_torrent_allowed`: user.cfg's line
`on`, after the launcher's reset); not on, it closes the pipe and ends at
once (a game started without the launcher, in a folder it never reset,
still has the original game's default `on`). Then it shares the folder's
torrent as the launcher's updater does while it watches (`torrent::share_while`, its one
call into the engine: the trusted torrent's files the folder has, the
bootstrap's, the DHT item; nothing fetched), on the port the updaters keep
(`game\torrent\port`; a free one, then kept, when none is), and ends when the pipe closes: the game ending, or the setting turned off. It runs beside a game being played, so at the lowest priority Windows gives (`win::lowest_cpu_priority`, `lowest_disk_priority`): the idle class for every thread, libtorrent's hashing one too, and "very low" for the process's disk reads (`NtSetInformationProcess`, `ProcessIoPriority`: what Windows' background mode sets, without that mode's 32 MiB working set); its log says whether both took. Wine keeps the class and lowers a thread only where the user may raise it again (`RLIMIT_NICE`; not by default), and has no disk priority: there the game is spared by what is not hashed. The pipe says nothing of a match (the game's two messages below), so nothing waits for one to end. It takes no lock and shows no box; its run logs go in `game\logs\seed\` (a seed runs at every game start: beside the others it would push them out). A port that
is held (another updater shares on it, or is closing) is tried for 10 s,
then the run ends, logged. On the pipe (the launcher's framing) the game
says its upload limit (`1E`: ignored, the cap holds) and its stats switch
(`22`, `FF` on, `00` off: the console's `lobby_torrent_stats`). The game
reads every message as its stats' tick whatever its id, so the updater
sends only ticks, a second apart, and only while the switch is on: `18`,
`FF`, then three u32: bytes a second sent since the last tick, the cap,
the peers connected (16 bytes with the length).

## Original game download and verification

`logic/src/game.rs` pins the original build-2777 archive at 2,906,544,103
bytes and SHA-256
`7435558eeb17098fc9337c4ba9470402cae4c9be974ef5d9bc544f19b122a028`.
The complete Drive download was checked against archive.org's independently
published SHA-1 `bb30b71fab155b3435917690fd2be87984546163` before pinning it.

**Its addresses** (`exe/src/game.rs`): `GET <server>/game`, srp's
`{"sha256": "<64 hex>", "size": <bytes>, "urls": [...]}` (`patches::parse_game`:
a patch list's entry with its size; 1 to 8 addresses, each one a patch may
have), taken only when its size and SHA-256 are the pinned ones. When the
server cannot be reached, offers none (an srp before `/game`: 404) or offers
another archive, the addresses built into the updater at release time are
used (`SKHID_BUILTIN_GAME`, the `/game` of the row of `release/game.tsv`,
which `release/build-zip` passes to the build; a build
without it has none, and says so). A server that answers always wins. srp's
`/game` is the release's addresses (that row) with the rows of its
`mirrors.tsv` added (see "Mirrors" below).

**The download** is that of a patch's file (`http::get_file_into`, the same code), with the
rules of "Mirrors" below: redirects followed, a web page refused. The
addresses are tried in their order, each once a run; any failure moves on to
the next, and a slow one is left for the fastest (see "The fastest address"
below). The bytes on disk (`game\.skhid-game.7z`) are the same file at
every address, so the next address goes on from them: `Range: bytes=<n>-`;
a `206` from byte n is appended, a `206` of another range is a failure, a
`200` (a server that gives no part) is the whole file again from byte 0. A
file of the whole size that is not the pinned one is deleted and fetched
anew; one that broke off stays for the next start, which goes on from it.
The whole file is checked by its size and SHA-256; a mismatch deletes it and
fails that address. One line of the run's log a try, a failure and the
success (`download::line`; `Skhid-without-updater.bat` writes the same
lines to `skhid-download.log`):

```text
skhid-game  try      2.28.121.133: address 1 of 3, http://2.28.121.133:8090/survarium-026g.7z, from byte 0
skhid-game  failed   2.28.121.133: receive timeout (nothing received for 30 s) (1048576 bytes received)
skhid-game  try      archive.org: address 2 of 3, https://archive.org/download/..., from byte 1048576
skhid-game  ok       archive.org: 2906544103 bytes, SHA-256 verified
```

The reasons (`text::reason`): `connect timeout`, `receive timeout` (no
answer within 30 s, or nothing received for 30 s: WinHTTP's 10 s name
lookup, 10 s connect, 30 s send and receive), `host not found (DNS)`,
`unreachable`, `connection reset`, `HTTP <status>`, `web page "<its
title>", not the file` (the `<title>` of its first 8 KB, any host's: Google
Drive's "Quota exceeded" page among them), `cut short at byte <n> of
<size>`, `larger than the file`, `wrong SHA-256`, `more than 5 redirects`.
When every address failed the player is told each one's host and reason,
then where to send the log (`text::reported`, as the crash reporter words
it: `Send the newest game\logs\updater_skhid.<date>.log to #bugreports in Discord
(tag: install): discord.gg/QUmJg3gBhg`; the reason is cut to leave it room
in the launcher's 255 characters, the log has the whole). So does every
other failure the run ends on.

Downloads use a 64 KiB buffer, including in the 32-bit updater. The complete
file is flushed, read back and hashed before extraction.

The extractor is the official standalone `7zr.exe` of 7-Zip 26.04, unchanged
(`extractor/`, with where it is from and its licence). It is not downloaded:
`make_client_026g.py` puts it into the Skhid archive as
`game/binaries/x86/7zr.exe`, beside the updater, and refuses another file
than the pinned one. The updater checks it against its compiled-in size and
SHA-256 before anything is downloaded, and runs no other file. The archive
and the extractor stay locked against writes and deletion until the
extractor exits. There is no verification bypass. (7-Zip's own address for
the file has no version in it: its bytes change with every 7-Zip release,
which is why it is not fetched from there.)

When the game is missing and `7zr.exe` is missing too, or is not that file
(deleted, damaged, an archive only half unpacked), the Skhid files are
installed first: the server's archive brings the extractor, and the game
follows in the same run (after the restart, when the launcher or the updater
was replaced). If the extractor is still not right after that, the updater
says so and downloads nothing.

Only five game files are extracted into a fresh staging folder: the original
exe, resources database, crash DLL, certificate and splash image. The
extracted exe must also match its known SHA-256. Only after successful
extraction and checking are missing files moved into place; existing files
are preserved, and a failed move rolls back files added by that attempt.
The normal verified Skhid overlay then replaces the original certificate
and crash DLL when needed. Existing complete games skip this bootstrap.

HTML confirmation pages, quota pages, interrupted transfers and hash
mismatches fail closed, each at its address. A completed verified archive is
kept if extraction fails and is rehashed before retrying; a part is kept and
gone on from. The archive is deleted after successful installation.

What an attempt that was cut short leaves behind (the PC switched off, the
updater killed while the extractor ran) is removed at the next start, under
the installation lock: every `.skhid-extract-*` folder in the game folder
(up to 6.3 GB each; only the five game files and their folders are deleted,
so a folder with anything else in it is left and named in the log), and,
once the game is there, a `.skhid-game.7z` that is still beside it. The
extractor runs in a Windows job that ends with the updater, so an updater
that is killed takes it along and it does not write on by itself. The
room asked for is the room still needed: an archive that is already
downloaded is not counted again.

What the extractor prints (its messages, its errors and its percentage,
`-bsp1`, as UTF-8) goes to `updater_skhid.7zr.txt` beside the updater while
it runs. Meanwhile the updater reads the last percentage there for the
launcher's bar ("Extracting file Survarium 0.26g", over the five files'
bytes). When it has ended, whatever its exit number, the updater copies
those lines into the run's log, each after `7zr:` (a line its
percentage rewrote with `\r` or `\b` as its last text only), and deletes
the file: a failed extraction then says in the log which file could not
be written and why, not "exit 2" alone. A file left by a killed updater is copied and deleted
at the next start. When the file cannot be made, the extractor runs all the
same.

To add an address, `release/add-mirror survarium-026g.7z <url>`: srp offers
it at once (`mirrors.tsv`), no release or rebuild. Addresses change only
where the bytes come from, never the trusted hash.

`tests/test_game_download.py` runs the actual exe on Windows or Wine against
a local HTTP server, covering every address failing (each reason in the
log), a download that broke off going on at the next address (`Range`, a
`206`, a `200` from byte 0), a part of another range, redirects, a server
without `/game` or with another archive, preservation of existing files, an
extractor that is missing or changed, and what a cut-short attempt left. With `SKHID_TEST_GAME_ARCHIVE` pointing to the pinned archive, it also
downloads, verifies and extracts the full game with the extractor of
`extractor/`, then installs the Skhid overlay. It does not contact Drive or
archive.org.

## What earlier updaters left

Updaters 0.1.x (the players' ZIPs of 2026-10-14 to 2026-10-16, before the
patches) wrote three Flash movies of `game/resources.db` in place, from a
plan in their ZIP (`updater_skhid.resources`): the settings menu's, the
lobby's and the login screen's (`main_menu`, `lobby_menu`, `login_menu`),
the same size as the stock ones. They kept a record of each region in
`updater_skhid.resources.state` beside the updater, a journal of the one
being written in `updater_skhid.resources.journal`, a copy of its stock
bytes in `updater_skhid.backup\` and the blobs they fetched
(`/resources/<sha256>`) in `updater_skhid.cache\`. The updaters from 0.2.0
(2026-10-16) until this change put the stock bytes back once, from the
copy or from the server, and then deleted all of it.

This updater changes no byte of an installed `resources.db`. After the
overlay, under the installation lock (`exe/src/old_restore.rs`), it
deletes those files and folders where they are still there, and
`updater_skhid.resources.status` (of a plan that grew the db; never in a
players' ZIP), logging each one; one Windows does not delete now (open) is
tried at the next start. Nothing there fails the update, and with nothing
left the step is a look for six names.

A region an earlier updater left changed, or cut short by a write that was
never finished, stays as it is. The game never reads it: those three movies
are in `resources.db.patch_12` (a listed patch, so PLAY stays off until it
is in place) and the game takes a file from the last patch that has it,
over the db. A player who wants the stock db back replaces
`game/resources.db` with the original's.

## The base

By revision 87 a game mounted the original 6.3 GB `resources.db` and 67
patches over it, 28.1 GB in all; the files it sees of them, each stored
once, are 17.3 GB (the rest: files a later patch replaced, and the same
bytes at several paths). A release may name a **base**
(`release/base.tsv`, made by `release/build-base`): one archive that holds
what the db and the patches up to a revision show together, each file once.
The game then mounts that one file as its `resources.db`, and the server's
list of patches starts anew over it. Its ZIP brings
`updater_skhid.base` beside the updater, which says what the base is (its
revision, SHA-256, size and addresses) and what it is made of (the size of
the original db, the patches with their SHA-256, sizes and addresses, and
what it leaves out of them: the `drop` rows of `release/content.tsv` when it
was made, a path or a folder each, such as a retired map's files);
`logic/src/base.rs` has the form. Without that file nothing here runs: the
original db with its patches, as before (a local build).
With a base the ZIP also brings the original `survarium.exe` and splash
image (`make_client_026g.py --base`): a new folder then has the game
(`game::present`) and never fetches the 2.9 GB game archive, whose
`resources.db` the base replaces; it downloads the base alone.

**The step** (`exe/src/base.rs`), under the installation lock, before the
patch step, which runs only when it ended with the base in place:

1. `game\resources.db` is the base already: nothing to do. It is told by the
   record of its hash (`updater_skhid.base.checked`: its size, time and file
   ID as when it was hashed, as the patches' quick check),
   else, when it has the base's size, hashed.
2. `game\.skhid-base.<sha256>.part` is the whole base (a run before made it
   and could not put it in place): step 5.
3. The db has the original's size, and the patches the base is made of that
   are missing here are less to download than the base, none of them retired
   (its row has no address: the release no longer offers it): those patches are
   completed as the patch step completes a list (each checked by the quick
   check or hashed, a missing or damaged one downloaded from its addresses;
   no patch file deleted, the kept list and the status untouched), and **the
   base is made here** of the db and them (`logic/src/compact.rs`): for each
   path the file of the last archive that has one, none the base leaves out,
   files of one size and CRC-32 stored once, written to the part from its
   first byte to its last.
   The launcher shows "Extracting file resources.db" with its bar. A player
   of the release before downloads nothing for it; one who skipped releases
   downloads the patches skipped.
4. Else (a new folder: no db; a db that is neither; a patch it is made of
   that is not here and no longer offered; archives that do not
   make an archive of the base's size, a file of them that cannot be read,
   bytes that are not their checksum): **the base is downloaded** into the
   part from its addresses, as the game's archive is (`game::fetch_whole`:
   each address in turn, a slow one left for the fastest, a part gone on
   from with `Range`).
5. The part is flushed, read back and hashed. Only the base's SHA-256 is
   taken: the part is renamed over `resources.db` (one rename: the db is the
   old file or the new one), after `resources.db` was opened by the updater
   alone (a running game holds it: "The game is running ..."). Its record is
   kept. A part of another SHA-256 is deleted, and what step 3 made is then
   downloaded (step 4).

The patches the base replaced are deleted by the patch step that follows,
as any patch file the server's list has not: the lowest number first
(`patches::extra`), so what is left of them over the base at any moment is
the end of their row, which shows the base's own files. And over a base the
list is asked as `GET /patches?base=<revision>`: srp gives a list that goes
over a base only to who names that base, so a program from before it (an
old `Skhid-without-updater.bat`) gets no list instead of patches for a db
it does not have.

**Nothing is lost by a stop.** Until the rename, the db and every patch
file are as they were: a run that is stopped, fails, or loses power starts
again from the same files (a part that making left is made anew; a part a
download left is gone on from). After it, the db is the base, and the
patch step deletes what it replaced. The exe of that release requires the
patches over the base (patch 49), which a folder gets only after its db is
the base: a game started by hand before that stops at its start, "Cannot
open resources.db.patch_<n> ... run the Skhid launcher again".

**The disk.** Making the base needs its size, the patches still to
download and 1 GB free beside the files that are there (17.3 GB and more
for the base of revision 87's files); downloading it, its size less what its
part holds, and 1 GB (`base::room`). After it the original db and the old
patches are gone: 10.8 GB less than before in that example. With too little,
before anything is fetched or made, the player is asked in a box of the
updater's own, in the game's language (each of the launcher's twelve), with
the drive and the numbers:

- when deleting the old resources (`resources.db` and every patch in the
  folder) makes room for the download: "free X GB on drive D: and try
  again, or continue: the old resources (Z GB) are deleted and Y GB
  downloaded instead" (Windows' Cancel, Try Again, Continue). A player of
  the release before always has that room once they go (28.1 GB of old
  files for a 17.3 GB base); one who skipped releases or whose deletion
  broke off may not;
- else "free X GB on drive D:, then try again" (Retry, Cancel).

Try Again looks at the drive again. Continue deletes the db first (not
while a game holds it), then the patches lowest first, and downloads the
base; the game has no resources until that download is done, and a
download broken off goes on at the next start (the db is missing: the
base is downloaded, from the part's bytes). Cancel: PLAY off, nothing
deleted. Nothing is deleted without Continue; `check quiet` asks nothing
and stops with the words.

**The time.** The archives are read once each, from their start to their
end (the base keeps its files in that order), the part is written forwards,
then read back for its hash: about three passes of the base's size. On a
disk of 100 MB/s that is about 10 minutes for 17.3 GB; on an SSD two or
three.

**The same bytes.** `release/build-base` runs this same code
(`skhid-compact`, `logic/src/bin/`) over the same archives, checks the
result file by file with the other reader of this repo (`srp-game-data
same`: every path, the same bytes, no other path, no byte that is no
file's), and records its SHA-256. A player's updater takes its own result
only with that SHA-256, so what a folder ends with is that checked file,
made here or downloaded. Files stored once: the table's size and CRC-32
name them, which could merge two different files of one size and CRC-32;
the release's check reads every path back and refuses such a base, so its
SHA-256 is never offered.

`updater_skhid.exe ready` (and PLAY, and a replay) refuse until
`resources.db` is the base: by its record, else hashed. `updater_skhid.exe
check` hashes it whatever the record says.

Not by torrent: the base comes from its addresses or is made here. A
revision's torrent has it as `game/resources.db` and shares it.

## Patches

The game (client patch revision 12, patch 27 of
`srp-026g/client-patches/README.md`) mounts the retail `game/resources.db`
and then every `game/resources.db.patch_<n>` there, n = 1 to 255 in order,
a missing number skipped; a later patch's file wins. n is the patch
revision that brought the patch. The updater keeps those files the ones the
server lists (`logic/src/patches.rs`, `exe/src/patches.rs`).

**The list.** `GET <server>/patches` (over a base, `GET
<server>/patches?base=<its revision>`: "The base"), from the server the updater asks for
everything else (`updater_skhid.url`, else the built-in
`SKHID_UPDATE_URL`; so HTTPS in production). srp writes it so:

```json
{"patch_12": {"sha256": "<64 hex>", "urls": ["http://203.0.113.5/patch_12",
     "https://drive.usercontent.google.com/download?id=<id>&export=download&confirm=t"]},
 "patch_17": {"sha256": "<64 hex>", "urls": ["https://files.example/db/patch_17"]}}
```

A JSON object and nothing else: every key `patch_<n>` with n from 1 to 255
and no leading zero (the game's own rule), no key twice; every value an
object of exactly two members, `sha256` (64 hex characters, either case)
and the file's addresses: `urls`, an array of 1 to 8 strings, none twice,
or `url`, one string (the form of updater 0.2.0, still read: an old list,
the list it kept beside it), never both. An address is `http://` or
`https://`, a host name or a bare IPv4 address, an optional port, and a
path; no credentials, no fragment, no space, no `"` or `\`, no other
scheme; at most 1024 bytes (`url::patch`, which srp-game-data's
`server::is_url` mirrors, both tested with
`logic/tests/data/patch_urls.txt`). No escape in any string, no other
member, no other value. At most 4 MB. `{}` is a list: no patch (every
patch file is deleted). Anything else is refused whole, with nothing
changed. 404 is "no list", not "no patch".

Updater 0.2.0 reads the `url` form only; it never meets the `urls` one. The
release that brings 0.3.0 ships its ZIP and an srp that writes `urls`
together, and an updater asks for the ZIP before the list: 0.2.0 finds a
new `updater_skhid.exe` in it, installs it, and leaves the rest of the
update to it ("the rest of the update is done by the new one": the
launcher restarts, which starts the new updater at once; by hand, `check`
runs the new updater at once). Until then `ready` refuses (a new overlay). Tested
end to end (`test_db_patches.py`, with `SKHID_TEST_OLD_UPDATER`).

**The files.** `GET <address>` of each entry, on whatever host the list
names: a plain file server is enough. Plain HTTP is taken there, to any
host, as it is not for the update server: the file is checked against the
list's SHA-256, and the list came from the update server over HTTPS.

- **Mirrors.** The addresses are tried in their order, each once a round,
  two rounds a run: srp's list gives the release's (`release/patches.tsv`,
  Google Drive's first) with the rows of srp's `mirrors.tsv` added (after
  them, or at a row's place), which `release/add-mirror` writes and srp
  reads again when it changes. Any failure moves on to the
  next address: no
  connection or a broken one, another status than 200, a web page
  (`Content-Type: text/html`: a sign-in page, Google Drive's "cannot scan
  this file for viruses" or "Quota exceeded" page; its title is in the
  log), a body shorter than its
  Content-Length, another SHA-256, too many redirects or one to an address
  a list may not name. Each try is a line of the log too (`... (try 1 of
  2): asking`). The second round tries again only the addresses that failed on the
  network (no connection, cut short, a 5xx): another file or a web page
  would be the same 3 s later. The log names each address and its failure
  (`patches: resources.db.patch_<n>: address 2 of 3, <address> (try 1 of
  2): <why>`); PLAY stays off only when every address failed. Not enough
  disk, a file that cannot be written here: no other address would do
  better, the run ends.
- **The fastest address.** A slow address is never a failure: it is left
  for a faster one, which goes on from the bytes on disk, so nothing
  measured is thrown away (`download::Mirrors`, the one rule of the
  patches and the game's archive; one connection at a time). The address
  in use is measured over each 30 s; under 1 MiB/s with more than 2
  minutes of the file still to go at that speed (more than 120 MiB at
  1 MiB/s, 12 MiB at 100 KiB/s), a round starts: every other open address
  is sampled for 20 s in turn, each once a round, and the download goes on
  at the fastest measured (the one in use among them). That choice is kept
  until it breaks off, or falls under half the speed it was chosen at
  over a minute; no round starts sooner than 5 minutes after the last. An
  address that failed outright this run (a status, a web page, another
  range, another SHA-256) is not sampled again; one that failed on the
  network not in the same pass. When every address is slow, the fastest
  is waited for, as one address is. One line of the log a decision:

  ```text
  patches: resources.db.patch_69: dl.dropboxusercontent.com (address 1): 512 KB/s over 30 s, 3511 MB to go: goes on at 2.28.121.133 (address 2) from byte 15728640, to sample it
  patches: resources.db.patch_69: measured dl.dropboxusercontent.com 512 KB/s, 2.28.121.133 3072 KB/s: goes on at 2.28.121.133 (address 2) from byte 78643200
  ```

  (the game's archive: `skhid-game  speed    <host>: ...`). The launcher's
  bar keeps its bytes across a move, and its speed is that
  of the address in use (the one before for its first 2 s, below "The
  launcher's bar").
- **Redirects** are followed, up to 5 a download (the 6th is a failure),
  WinHTTP's own following being off: each `Location` (absolute, `//host`,
  `/path`, `?query` or relative) is resolved against the address it came
  from and taken only if it is one a list may name (`url::redirect`, then
  `url::patch`: http or https, no credentials, no fragment, ...). From
  HTTPS down to plain HTTP is taken, as plain HTTP is in a list: the
  SHA-256 decides. The log names each hop.
- **Google Drive.** Share the file with "anyone with the link" and list
  `https://drive.usercontent.google.com/download?id=<id>&export=download&confirm=t`
  (`<id>` of the link `https://drive.google.com/file/d/<id>/view`): that
  form gives the file itself, whatever its size, without a cookie or a
  sign-in. The `https://drive.google.com/uc?export=download&id=<id>` form
  redirects to it, and for a large file answers a "cannot scan for viruses"
  web page instead: that address fails and the next is tried. A Drive
  file has a daily download quota; past it, a "Quota exceeded" page, the
  same. `release/add-mirror` checks an address before srp offers it.
- **A download that broke off goes on from its bytes**, as the game's
  archive does (`http::get_file_into`, the one code of both; a patch is
  gigabytes now: `patch_69` is 3.7 GB, and one Dropbox answer ends after an
  hour, so a link under 1 MB/s never got it in one go). Every address of a
  patch serves the same file (the list's SHA-256), so the bytes on disk
  are gone on from at the next address, in the second round and at the
  next start, also after a stop (the launcher's, a route change, the pipe
  closing) and a new updater: `Range: bytes=<n>-`. A `206` from byte n is
  appended; a `206` of another range is a failure of that address; a `200`
  (a server that gives no part) is the whole file again from byte 0; a
  `416` (no byte n: the part is at least the file) has the part hashed
  when the answer's size is the part's (it may be whole), else deleted,
  and the second round asks that address from byte 0. The whole file is
  hashed: another SHA-256 deletes the part (and when that try went on from
  bytes kept, which may be what was wrong, the second round asks the
  address again from byte 0, once). The part is
  `game\.skhid-patch_<n>.<sha256>.part` (`Patch::part_name`): no
  `resources.db.patch_*`, so neither the game nor the folder check takes it
  for a patch, and the SHA-256 in its name ties its bytes to the one file:
  a part of another file for the same number, of a patch the list has
  not, of one already in place, or a name that is no part's is deleted at
  the step (not with the list built in, which only adds). Each try's line
  says the byte it goes on from (`... (try 1 of 2): asking, from byte
  2833252352`); the launcher's bar starts from the bytes on disk, and its
  speed counts from there.
- **The server not reached.** When the list cannot be fetched and the
  folder is not as the list kept says, the list built into the updater at
  release time is used (`SKHID_BUILTIN_PATCHES`, the `/patches` of
  `release/patches.tsv`, which `release/build-zip` passes to the build):
  a provider that blocks the server need not block the patches'
  addresses. A list of no patch is none. It only adds: a listed patch
  missing or damaged is fetched, no other patch file is deleted (the game
  exe may be newer than the updater and need it), and neither the list
  kept nor the status is written (it is not the server's list).
- The Content-Length, when the server sends one, is checked against the
  disk first (what is still to come of it, past the bytes kept), and a
  body shorter than it is an error.

**The quick check.** A patch file is not read at every start. After it is
downloaded or hashed whole, `updater_skhid.patches.checked` beside the
updater records its SHA-256 with what Windows says of it
(`GetFileInformationByHandle`: its size, last-write time, and file ID: the
volume's serial number and the 64-bit file index), read before and after
the hash (a file written to meanwhile is not recorded), and when it was
hashed (`logic/src/checked.rs`):

```text
skhid-patches-checked 1
file resources.db.patch_12 <sha256> <size> <last write> <volume> <index> <hashed at>
end
```

At a later start a listed patch whose file has the same size, time and ID,
and whose recorded SHA-256 is the list's, counts as checked without a
read. Anything else is hashed: another size, time or ID (written to,
copied back, replaced, restored by hand), another SHA-256 in the list for
it, no record or one that cannot be read (wholly: a record without its
`end` line is none), a file system that gives no file index. A file is hashed once a run at most: a download is hashed once (read
back) and known in its place by its file ID after the rename, which keeps
it. The launcher's run and a start without the server take the quick
check; `updater_skhid.exe check` hashes every file (the repair). `ready` and
PLAY hash nothing: they go by the record, and refuse a file it does not
vouch for (without a file index, a file is taken as the last run left it).
The record holds no more than the list's
patches; a delete or a damaged file drops its entry.

**The weekly read** (`exe/src/recheck.rs`). A file hashed 7 days ago (or
"after" now: a clock set back) is read again, the base's `resources.db`
too, while the launcher stays open after the update: on a thread of its
own, PLAY on meanwhile, the server still watched. As recorded: its record
is kept anew. Not: its record is dropped and the launcher starts anew,
whose updater hashes the file and repairs it. PLAY closes the launcher and
ends the read; a file not read to its end stays due. No start, `ready` or
PLAY waits for it: until 2026-12-26 they did (up to 22 GB, the launcher
saying only "Checking game version..."), and players who closed the
launcher over it began again from the first byte each time.

What the quick check does not see, until the weekly read or `check`:
bytes changed with the size and the time kept. A program that writes
leaves another time; but a copy put over the file that keeps the source's
time (Explorer's "Replace", `cp -p`, a backup restored) can keep the
file's ID too (the file is overwritten in place, not made anew), and then
another file of the same size and the same time is taken unread. On Linux (Wine) the ID is the
inode, which ext4 gives again to a file made after a delete: there a
delete, a new file of the same size and the old time set on it (`touch
-r`) is not seen either. Neither happens by chance with a patch's bytes;
`check` is the repair.

**A run**, after the overlay (also when nothing new was installed; under
the installation lock):

1. The list is fetched (three tries, 3 s apart; the launcher's stop is
   heard meanwhile) and read.
2. Every listed patch's file is checked once: by the quick check's record,
   else hashed (`check`: every one hashed). The launcher shows "Checking
   downloaded files N%" (state 8) and its bar over the bytes hashed.
3. When anything is to change (a file to delete or to download, or a list
   other than the one kept): `updater_skhid.patches.status` says
   `blocked checking` and the list is kept beside the updater as
   `updater_skhid.patches` (one line, the same form), before the folder is
   touched.
4. Every `game\resources.db.patch_*` that is not a listed patch is deleted:
   one the list no longer has (a rollback), a name the game does not take
   (`_014`, `_0`, `_300`), a torrent's or an older updater's download left
   over (`.skhid-part`). So is every part (`.skhid-patch_*`) that no
   patch to download has (above).
5. A damaged listed patch is deleted. A missing or damaged one is
   downloaded from its addresses in turn (above) into its part,
   `.skhid-patch_<n>.<sha256>.part` beside its place, going on from the
   bytes it holds (the disk must have what is still to come, by the
   Content-Length, plus 64 MB free, else nothing more is fetched), flushed,
   read back and hashed, and renamed to its name only when it has the
   list's SHA-256. When every address failed, the run ends; the part
   stays for the next start (one of no byte is deleted). The launcher's
   line says which of them it is at, "(5/69)" after what is left (message
   `0B`, launcher patch 17; taken back when the downloads end). What is
   left and the bar are of every patch still to come when
   their sizes are known ("The launcher's bar", below), else of the file.
6. The folder is checked against the list as `ready` checks it: no other
   patch file, the downloaded files as they were hashed (by their file ID
   in place; hashed again there if the rename did not keep it), the
   others as step 2 found them (nothing touched them since). Then the
   status says `ready`, and the record of the hashes is written.

**No long work unseen.** The launcher hides its bar in every state but 8
("Checking downloaded files N%"), 9 (downloading) and 16 (installing), so
those are no `state` constants but `pipe::Work`: `Session::progress` takes
the work it reports and says its state itself, and `Session::hash` reads a
large file only that way. The tests' stand-in launcher fails a test in which
a progress report comes under any other state. The log of a run the launcher
ended says what it ended: `the launcher asks to stop (CheckingFiles: 41%,
... bytes)`.

**The launcher's bar.** The launcher's downloading line is "... left",
`total - done` of the progress message `01`, at its left, and the
message's speed at its right while it has one: none once a download's
bytes are all in (launcher patch 22; `srp-026g/docs/notes/launcher.md`
5.4, updater state 9; the message's own seconds left are shown only while
it installs, "Extracting file ..."). So for what is left to be that of
every patch, the bar is over them all (`logic/src/progress.rs`, `Step`): done is the
bytes of the patches already in place this run, of the one downloading,
and what the later ones' parts hold; total is all their sizes. It goes on
from one patch to the next without a jump or a return to 0; "(5/69)"
says which file it is at. That needs every size, which the list does
not give (an entry of exactly `sha256` and `urls`: the updaters
installed refuse any other member, and PLAY would stay off for them).
So, when two patches or more are to be downloaded (and only then), the
updater asks for them apart, once and briefly (5 s a step):

```json
{"patch_14": {"sha256": "<64 hex>", "size": 848021018}, "patch_17": {"sha256": "<64 hex>", "size": 76740663}}
```

`GET <server>/patch-sizes` (`patches::parse_sizes`: the list's keys,
each value exactly `sha256` and `size`, a number of bytes above 0, at
most 64 KB). A size counts only for the file of its number and SHA-256.
No answer, another status, another form: the sizes built into the updater
at release time (`SKHID_BUILTIN_PATCH_SIZES`, the `/patch-sizes` of
`release/patches.tsv`, which `release/build-zip` passes to the build;
also those of a run with the list built in). A patch to download whose
size neither gives leaves the bar each file's, as before; a patch the
torrent gave counts for nothing. The log says which (`patches: the
launcher's bar is over the 5 downloads, <n> bytes in all`, or `patches:
the size of resources.db.patch_<n> is not known: the launcher's bar is
each file's`). Updaters before this one never ask; servers before it
answer 404, and the bar is each file's.

The speed is measured anew for each request (each patch, each address,
each try) from its first report, and until it has run 2 s the speed
measured of the one before is shown (`progress::Meter`): the speed
does not vanish or jump at each patch's start. Another kind of progress
(checking, the game's archive, an install) measures from nothing.

Before each delete and each rename, `resources.db` is opened by the updater
alone and closed again: the game keeps the db open while it runs (not its
patches), so that is how a running game is told. A file that another
program holds a moment (an antivirus scanning the new file) is tried again,
six times 200 ms apart, for a delete, a create and a rename; so is the db's
open. "The game is running" is said only when the db itself stays held.
A patch file still held after that: the log and the player's box name the
programs that hold it when Windows' Restart Manager can tell
(`game\resources.db.patch_16 is open in qBittorrent`). A read-only file is
deleted or replaced as any other, its flag cleared first: a folder copied
from an archive or a read-only disk keeps the flag, and Windows refuses the
delete of such a file, and a rename over it, with access denied
(`file_error::clear_read_only`; every file the updater deletes or replaces
is its own).

The status is written only by a run that got a list it can use: a run that
cannot fetch the list, gets one it cannot read, or is stopped before the
folder is to change leaves it as it was; a run stopped after says `blocked
stopped`. A new overlay (any file installed) makes it `blocked overlay
changed` before anything else: the new files may need other patches, so
only a patch step with the server's list makes it `ready` again. When the
updater or the launcher was replaced, the patch step is the new updater's,
which the launcher starts at once.

When the update server could not be asked this run (the overlay's offline
case), or its list could not be fetched (the network, a status but 404),
nothing is fetched: the game may be played when the last run ended
`ready` and the folder is still what the kept list says (every file
checked, by the quick check); else PLAY stays off. A first start with the server down therefore
keeps PLAY off, and so does a start without the server after a new overlay.

What keeps PLAY off ("Error" in the launcher's line, the reason in its box,
`check quiet` exits 1, the log has `patches: BLOCKED: <why>. The player is
told: <words>`, and `updater_skhid.patches.status` says `blocked <why>` when
the folder was to change), each told with "PLAY stays off until this is
done." after it:

| Found | The player is told |
|---|---|
| The list cannot be fetched (network, a status but 404), and the folder was not checked in place before | "The list of the game's patches could not be fetched. <the network error>" |
| `/patches` answers 404 | "<host> offers no list of the game's patches. Tell the server's operator." |
| The list is not one (above; a Wi-Fi sign-in page too) | "The list of the game's patches from <host> cannot be used (<what>). Tell the server's operator." |
| A file of one address cannot be downloaded (network, a status, a web page, too many redirects, cut short) | "game\resources.db.patch_<n> could not be downloaded. <the network error>" |
| A file of one address has another SHA-256 | "<host> sent game\resources.db.patch_<n> with another checksum than its list says. Tell the server's operator." |
| None of a patch's addresses (two or more) gave its file | "game\resources.db.patch_<n> could not be downloaded from any of its <k> addresses (each is in updater_skhid.<date>.log). The first: <its failure>" |
| Not enough disk | "Not enough free disk space to update the game's files in <folder>: N MB needed, M MB free. ..." (N: what is still to come of the file and 64 MB) |
| resources.db is held (the game runs) and a patch file is to change | "The game is running, so Skhid could not update the game's patches ... Close the game, then start the launcher again." |
| A patch file stays held by another program | "Another program holds game\resources.db.patch_<n>, so Skhid could not update the game's patches. An antivirus may be scanning it: wait a minute, then start the launcher again." |
| The server could not be asked and the patches were not checked in place | "The game's patches could not be checked: <why the server could not be asked>" |
| Anything else (a file that cannot be written or deleted, the ZIP bringing a `resources.db.patch_*` anywhere) | "Skhid could not finish updating the game's patches ...; the reason is in the newest game\logs\updater_skhid.<date>.log. ..." |

The next start tries again. A file that is never half written in place:
what the game mounts is a checked file or nothing.

`ready` (play_skhid.bat, play_skhid.sh, PLAY) checks the same as the offline
case (the status `ready`, the folder against the kept list), by the record
alone, and refuses otherwise: also before the launcher has ever run the step, and
after a new overlay until the step has run with the server's list.

## Build and test

Use the dev shell of `srp-026g/flake.nix` (`nix develop ./srp-026g`): the
nightly Rust of the game workspaces with `llvm-rc` and Microsoft's
C runtime and import libraries for 32-bit x86 (`SKHID_MSVC_LIB`, as
`../bugtrap/README.md` "Build" says). No Windows or Visual Studio installation
is needed. The locked dependencies of `exe/` are Microsoft's `windows-sys`
and `windows-link`, and `logic/`'s `ed25519-compact`.

```sh
./build.sh                                   # exe/target/i686-pc-windows-msvc/release/updater_skhid.exe
SKHID_UPDATE_URL=https://test.example ./build.sh   # another default server
SKHID_REVISION=27 ./build.sh                 # as release/build-zip builds revision 27
(cd logic && cargo test)
python tests/test_updater.py                 # Windows
python tests/test_db_patches.py              # Windows or Wine (resources.db's patches, what earlier updaters left)
python tests/test_play_gate.py               # Windows or Wine (PLAY and the server's revision, the watch)
python tests/test_replay.py                  # Windows; the replay, in its no-window mode only
python tests/test_game_download.py           # Windows or Wine
python tests/test_unreadable.py              # Windows or Wine (a Skhid file that cannot be read)
python tests/test_run_logs.py                # Windows or Wine (game\logs; the old logs deleted)
SKHID_TEST_PUBLIC_KEY=$(python tests/test_torrent.py --key) \
    SKHID_TEST_TRACKERS="$(python tests/test_torrent.py --trackers)" \
    SKHID_TEST_DHT=$(python tests/test_torrent.py --dht) ./build.sh   # the tests' key, trackers and DHT
SKHID_DHT_TOOL=$(nix build --out-link exe/target/skhid-dht --print-out-paths ../../srp-026g#skhid-dht)/bin/skhid-dht \
    python tests/test_torrent.py             # Windows or Wine; Python with libtorrent and cryptography
python tests/test_seed.py                    # the same build and Python: the game's sharing (`seed`)
SKHID_TEST_BUNDLE=<a players' zip> python tests/test_updater.py
```

The exe's resources (`exe/res/updater_skhid.rc`, `exe/build.rs`,
`../windows_build.rs`): the icon `exe/res/skhid.ico`, the game's own (the
original Survarium launcher's and `survarium.exe`'s, its 32-bit images of 16
to 256 pixels, PNG-compressed: 45 KB); the version information, CompanyName
and ProductName `Skhid`, FileDescription `Skhid updater`, FileVersion
`<revision>.0.0.0`, ProductVersion `revision <revision>` (`SKHID_REVISION`,
the release's patch revision; unset, a local build: `0.0.0.0`, `local
build`), LegalCopyright, InternalName `updater_skhid`, OriginalFilename
`updater_skhid.exe`; and the manifest `rust-lld` writes (`asInvoker`). As the
revision is in the exe, every release ships a new `updater_skhid.exe`, and
players' updaters replace themselves once at their next launcher start.

The build is reproducible: the same source, toolchain, `SKHID_UPDATE_URL` and
`SKHID_REVISION` give the same exe, byte for byte, in any folder:
- `exe/.cargo/config.toml` gives `rust-lld` `/Brepro` (the PE stamp is a hash
  of the content, not the time) and `/DEBUG:NONE` (no PDB, which would record
  the build folder), and Cargo `trim-paths` (no build, home or toolchain
  folder in the panic locations), as `../bugtrap`;
- `exe`, `logic` and `route` are one Cargo workspace (`Cargo.toml` here, one
  `Cargo.lock`). Cargo names a path dependency outside the workspace by its
  absolute path, and that name reaches the exe's symbols and their order. The
  exe still builds to `exe/target/` (`target-dir` in `exe/.cargo/config.toml`);
  `cargo test` in `logic` builds to `target/` here.

`../check-reproducible.sh` builds the updater and BugTrap twice, in two
folders, and compares.

`make_client_026g.py` puts the built exe into the players' ZIP and writes
`updater_skhid.url` for the server the ZIP is made for.

Run on 2026-10-13 (Windows 11): the 28 unit tests and the 18 end-to-end
scenarios pass; the real launcher drove it through an install, a repair, a
replacement of the launcher itself and a start with the server down. Not
run under Wine yet.

Run on 2026-10-14 (Windows 11), with the resource step: the 39 unit tests
and the 30 end-to-end scenarios pass (one skipped without
`SKHID_TEST_BUNDLE`, as before), 12 of them the resource step's (a
4 MB stand-in for `resources.db`, a plan made by `make_client_026g.py`'s
own functions, and one region of the lobby movie's size). Not run yet: the
real launcher, a real `resources.db`, Wine.

Run on 2026-10-15 (Linux, Wine 11.8 staging, `check quiet`), with tails
(since removed with the in-place plans): the 44 unit tests, and the 15 scenarios of `test_resource_tail.py` (a 4 MB
stand-in db grown by 1 MB: a fresh install, found done after, a db grown
already without a record, the plan dropped, a new release replacing the
tail and the table, a tail or a table or the lobby the site lacks or spoils,
a db of another size, an append cut short, a table without its tail, plans
that cannot be read, a plan without a tail staying best effort; `ready`, and
the players' `play_skhid.bat` run by Wine's cmd with a stand-in game,
refusing to start it until the db is in place).
`test_updater.py`'s two changed scenarios (a newer format; a running game
with a required plan) are not run yet: they need Windows.

Run on 2026-10-16 (Linux, Wine 11.8 staging, `check quiet`), with the
patch step: the 64 unit tests; the 16 scenarios of
`test_db_patches.py` (a fresh install of patches 1, 14, 17 and 255 and the
next start downloading nothing; an empty list; the files on a second
server; one missing; one damaged here; patch files the list has not,
names the game does not take and a download left over deleted, and a
rollback; a server file that is wrong, twice; a damaged file the server
spoils too; nine lists that cannot be read, changing nothing; no
`/patches`; a list that cannot be fetched; a file server that cannot be
reached; the server down before and after a checked run; not enough disk,
by a Content-Length past the free space; the ZIP bringing a patch file;
`ready` and play_skhid.bat run by Wine's cmd refusing until the patches are
checked, and again with a patch file added); `test_resource_tail.py` (15)
and `test_game_download.py` (16, four skipped as before) again, with their
servers now listing no patch. `test_updater.py`'s two changed scenarios (a
first start with the server down, a server without client files: PLAY
stays off now) and a game that holds a patch file are not run: they need
Windows. play_skhid.sh is not run with Wine (it calls the same `ready`).

Run on 2026-10-16 (Linux, Wine 11.8 staging), after the review of the
patch step: the 55 unit tests; the 32 scenarios of `test_db_patches.py`
(26 of the patch step: those of the run before, and a new overlay that is
not played with the patches checked for the old one, also without the
server; a moment's 500 of `/patches` after a checked run, which keeps it
`ready`, and a Wi-Fi sign-in page in the place of the list, which does not
touch the status; a redirect not followed; a file cut short; the launcher's
stop in a download and in the pause before the list is asked again (the
stand-in on the pipe); "checking" with its bar; each file hashed once a
run; a running game that holds resources.db; an antivirus that holds the
new file a moment before its rename, and a patch file another program keeps
holding; a patch file anywhere in the ZIP. Six of the restore: from the
copies kept, from the server with one blob spoilt, a running game, a write
cut short, the server down, a db of another build);
`test_game_download.py` (16, four skipped as before); and
`srp-026g/client-patches`' `test_release_overlay.py` and
`test_linux_launcher.py` (40, one skipped). `test_updater.py` is not run:
it needs Windows; its tests of the in-place plans are gone with them, and
one checks the restart after a new updater with a patch listed.
Run on 2026-10-16 (Windows 11), "Watch replay" on top of the patch step
(`main` decacfa): the 63 unit tests of `logic/` and the 14 tests of
`tests/test_replay.py` pass (every updater started with `quiet`; the game a
stand-in), among them a replay refused while the patch step did not end
`ready` (a blocked status, none at all, a list that cannot be read) and
while a listed patch is missing, damaged or one more is there, and played
once the folder is the list. `tests/test_updater.py`, `tests/test_db_patches.py`
and `tests/test_game_download.py` were not run on Windows (they start the
updater, or `play_skhid.bat` its `ready`, without `quiet`, which can show a
box); the update's code is unchanged but for the command line being read
once more for the replay's word.

Run on 2026-10-16 (Linux, Wine 11.8 staging), 0.3.0 (mirrors, redirects,
the quick check): the 66 unit tests; the 48 scenarios of
`test_db_patches.py` (42 of the patch step: those before, with a wrong
file now tried once and a redirect now followed; the first address down,
a web page, a file of another checksum, each moving on to the next
address; every address failing, the network one tried twice and the others
once; five redirects followed across two servers and six refused, a
redirect to an address a list may not name; the quick check: a launcher's
run and `ready` reading no patch file, bytes changed in place with the size
and time kept going unseen until `check`, a touched file and a copy put
back hashed again, a hash 6 days old standing and one 8 days old or in the
future done again, a record lost or spoilt, a new checksum in the list, a
download known in place by its file ID, the server down; a list of the
earlier form, and the one 0.2.0 kept read offline and by `ready`; and,
with `SKHID_TEST_OLD_UPDATER`, 0.2.0 (built from main before this change)
installing 0.3.0 without asking for `/patches`, then 0.3.0, as the launcher
starts it, doing the patches of a `urls` list through a redirect. Six of
the restore, as before); `test_game_download.py` (16, four skipped as
before); `srp-026g/client-patches`' `test_release_overlay.py` and
`test_linux_launcher.py` (40, one skipped). `test_updater.py` is not run:
it needs Windows. The quick check's file ID is Wine's (the file's inode);
on Windows it is NTFS's.

The build of that commit with the replay watcher of #134 (`SKHID_UPDATE_URL`
unset), by `../check-reproducible.sh` the same in two folders:
`updater_skhid.exe` 204,288 bytes, SHA-256
`13c0095632d9d305afc0bed7b7972043ae57ed68e7320654a7da84111d5fed4c`;
`BugTrap.dll` unchanged,
`e8e190edd04b600bf146925e21597dc3b06ca5778aef61991634974b781acc6d`.

Run on 2026-10-21 (Linux, Wine, headless), the build with the standard
library, the C runtime, the icon and the version resource: the 74 unit tests;
`test_db_patches.py` (48, one skipped: `SKHID_TEST_OLD_UPDATER`) and
`test_game_download.py` (16, four skipped as before); `srp-026g/client-patches`'
`test_release_overlay.py` and `test_linux_launcher.py` (41, one skipped); and, by hand, the
updater of `main` before this change (the `no_std` one players have) taking a
ZIP with this one: it replaced itself, and this one, started as the launcher
starts it, did the patches and said `up to date`. `test_updater.py` and
`test_replay.py` are not run: they need Windows. `../check-reproducible.sh`:
the same in two folders, a local build (`SKHID_REVISION` unset)
`updater_skhid.exe` 384,000 bytes, SHA-256
`c9069bafff22ca5ac68b3e930a47bfbbfcd1afe406d728c484d8b608d0f9549f`,
`BugTrap.dll` 214,528 bytes,
`926290f043e71b9b624baa96cd6ddfbb83b4a770cea4b4f1569f34b804effea7`; with
`SKHID_REVISION=27`, `04821712070e2989a9cf6d854020515e45afd8843aa892acc3b10a40d0b65226`
and `5296c55fa24fd7abdd806fb449d1e703d7b0eed23351be8e4f3d1af0786758a6`.

Run on 2026-10-21 (Linux, Wine, the stand-in launcher), with the revision
gate and the watch: the 79 unit tests (the revision site read from a made
PE and, with `SKHID_TEST_GAME_EXE`, from released exes of revisions 26 and
27; `min-revision` read); the 9 scenarios of `test_play_gate.py` (one with
a stand-in launcher that holds its mutex and a modal box); the 48 of
`test_db_patches.py` (one skipped as before; the one of a new overlay now
has `check` run the new updater at once) and the 16 of
`test_game_download.py` (four skipped as before). `test_updater.py` is not
run: it needs Windows. Not seen: "Server maintenance..." in the real
launcher's window.

Run on 2026-10-23 (Linux, Wine, headless), with "A file that cannot be
read": the unit tests of `logic/` (82; the error codes sorted, what the
overlay does with each, the stop's words in the five languages);
`test_unreadable.py` (2: a game exe another program holds from everyone
stops the update with PLAY off and nothing downloaded, and is up to date
once let go; a game exe Wine will not read (access denied) is downloaded
again for a repair, and as Wine will not rename it either, the failure
names it and PLAY stays off); `test_db_patches.py` (48, one skipped as
before), `test_play_gate.py` (9) and `test_game_download.py` (16, four
skipped as before). Not run on Windows: Windows Security's errors 225 and
226 cannot be made by a test, and the box was not seen.

Run on 2026-11-16 (Linux, Wine 11.8, headless), with libtorrent in
`skhid_torrent.dll`: the 130 unit tests of `logic/`; `test_torrent.py` (20,
built with the tests' key, trackers and DHT; Python's libtorrent 2.0.12 as
the other peers, `skhid-dht` for the release's item): a patch by torrent and
the folder then shared, a second start sharing without hashing again, no
peer then HTTPS, a peer lying about one piece banned (that piece never counted, HTTPS after), a newer release from the DHT, an item
of another key or an older revision refused, the updater putting the item, the
bootstrap shared from kept copies, a bare folder installed from the DHT
without the site, a tick running the update again (during an HTTPS
download, then by torrent; after a pass without the site, then from the DHT;
while sharing, which an untick stops), the kept
and the named port, no DLL, no torrent, torrent off; `test_seed.py` (6: the
folder shared within the cap until the pipe closes, the ticks, a held port,
"Allow torrent" off or never reset by the launcher: nothing shared, at once).
Not run: the patched game starting `seed`, Windows, the public DHT and
trackers.

## Not done

- A signature on the ZIP made with a key that is not on the server. Today
  the ZIP is trusted because the HTTPS connection to the server is.
- Resuming a broken download of the ZIP (a few megabytes; it is fetched
  again). The game's archive and the patches go on from their bytes.
- Texts in other languages than English (the launcher shows them in an
  ANSI message box), but the updater's own boxes: the stop's box of "A file
  that cannot be read", "The player's boxes" and "Watch replay"'s.


## Opening local .sur files

Choose `updater_skhid.exe` (in `game\binaries\x86`) in Windows' "Open with"
for a `.sur` file, or drop the file on it: the updater registers nothing
itself. Earlier updaters registered a per-user handler (`Skhid.Replay.1` and
its entries under `HKCU\Software`); those keys are left as they are and still
open files through it: `"<x86>\updater_skhid.exe" open-replay "%1"`.

The updater locates the game beside itself and starts it from
`game\binaries\x86` with:

```text
survarium_skhid.exe -match_replay="<selected absolute path>"
```

Memory budgets come from the game executable, including future changes to its defaults.

One absolute `.sur` path is accepted, including spaces and UNC paths. The
existing ANSI/short-path conversion and installed-patch gate are shared with
Watch replay. Unreadable/missing files show their path and Windows' reason in
the game language. This does not validate replay contents or guarantee
compatibility with the installed simulation revision.

Local files are never downloaded, copied, pruned or deleted, and opening them
makes no network request. `open-replay <path> quiet` suppresses error dialogs.

`tests/check_local_replay.py --wine <wine>` builds its own temporary game folder
with the test stand-in, creates a fresh Wine prefix, exercises local/drop/Shell
launch (through the handler earlier updaters registered, written by the test)
and the remote replay regression, and retains its evidence under `/tmp`.
Run it under a virtual display for shell activation. It does not run a real game.
