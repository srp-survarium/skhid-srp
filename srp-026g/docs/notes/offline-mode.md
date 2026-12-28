# Offline mode: playing against bots without the server

Offline startup was tested through the lobby under Wine on 2026-12-16. The fix is unreleased.

The owner's design, 2026-12-13:

- A player can play against bots on a server running on their own computer, `srp_offline.exe`. It
  works when Skhid's servers cannot be reached, and when the player simply picks it.
- The launcher has an **OFFLINE** button, smaller than PLAY and to its left, that is always enabled.
  PLAY stays online only.
- An account that exists online signs in offline with its own name and password. The offline server
  uses a copy of it, with the gear, levels and kits it has. A name the real server does not know
  gets a new account, made locally.
- Offline, everything a bot match does works as it does online: rewards, drops, buying in the shop,
  changing equipment. All of it lives in the local copy.
- **Not the quests and the daily bonus:** an offline match counts for neither (`rewards::Counts::PayAlone`). The real
  server takes a match's pay alone and its copy of the account replaces the local one at the next sign-in, so a quest
  met offline would be open again, and each sign-in would give the day three more doubled victories.
- **Only the bot rewards of offline matches go back to the real account**: the silver, the experience
  and the items dropped. Purchases, equipment changes and anything else do not.
- They go back once the real server can be reached. The real server applies them after **light
  checks only**: the matches do not overlap or come too often, and their numbers are within what one
  bot match can pay. This is a small server for friends; there is no protection against abuse beyond
  that.
- A **cutoff** keeps rewards from being applied twice: the real account remembers the end of the last
  offline match it took, and takes only matches that ended later.
- An account first made offline is made on the real server at its first sync, as a first sign-in
  makes one, and its rewards follow.
- Offline matches never enter the real server's match history, so never the Speedruns board or stats.
- Offline mode is **very obvious in the lobby**: the player can never mistake it for the real server.

## The pieces

```
 launcher_skhid.exe --OFFLINE--> updater_skhid.exe offline
                                   |  1. srp_offline.exe sync   (when the real server answers)
                                   |  2. srp_offline.exe serve  (127.0.0.1, until the game exits)
                                   |  3. survarium_skhid.exe -server=127.0.0.1:47234
                                   v
 game --sign-in (offline key)--> srp_offline: local account copy, bot matches, reward journal
 srp_offline --sync (sealed, real key)--> real login server: checks, applies, answers with the account
```

### 1. The real server: the sync request

On the login server's TCP port, beside the game's sign-in and the route probe: a request of its own,
told apart by its first byte, then the sign-in cipher (`docs/notes/sign-in-cipher.md`) with the real
key, then the account's user name and password digest (what the game sends at sign-in: the digest
alone is the account's secret), then the offline matches' rewards in records of at most 255 bytes.

The server:

1. Signs the name in with the account's own password, or registers a name no account has when
   sign-ups are open (refused when closed: the rewards wait). A wrong digest is refused, and so is
   an account with no password (reset, or not claimed yet): only the game's own sign-in claims one.
2. Takes each match that ended after the account's cutoff, in order. It refuses one that overlaps
   another or the one before, that is shorter than a minimum, or that pays more than one bot match
   can (silver, experience) or drops more than one item. What it takes it adds to the account and
   moves the cutoff to its end. The drop is judged on its own: an item no drop can give (as the real
   server's tables have it now) is not given, and the rest of the match is still taken. A refused
   match is logged with its reason and skipped. Nothing else is touched.
3. Answers with what it took and refused, then the account as it now is, for the offline copy.

The cutoff is kept with the account (a migration of `g26_*`).

As built (`servers/login-server/src/offline_sync.rs`, `crates/session/src/v026g/offline.rs`):

```text
offline -> real   0x10 (the request), 0x01 (its version), then the cipher's hellos
sealed, offline   user name (u8 length) | digest (40) | u64 its clock now (Unix seconds) |
                  records: u16 count (500 at most), each u8 length | record (on that clock)
record            u64 start | u64 end (Unix seconds) | u16 map | u32 silver | u32 experience |
                  u8 faction (0: none) | u32 reputation | u8 drops (0 or 1) | u16 dict id |
                  u32 count | u8 rarity as rolled            (little-endian; the map names the mode)
sealed, real      0 | u16 count | a verdict byte a record (0 taken, 1 before the cutoff, 2 taken
                  but its drop, 3.. a refusal) | u32 length | the account's copy; or one byte:
                  1 wrong digest or no password, 2 sign-ups closed, 3 banned, 4 too many
                  attempts. Then it closes.
```

- The silver is the match's own (rows, the flat silver for staying, the items' bonus), the
  experience too; the real server pays what the levels reached pay itself.
- One clock: the real server shifts each record by its own clock less the offline server's (both
  read at the request), so a player's clock set wrong neither loses a match nor moves the cutoff
  past matches to come.
- Checks: a map of `pvb::MAPS`; at least 60 s long; not starting before the cutoff nor overlapping
  another record; silver, experience and reputation within
  `offline::Ceiling` (the server's own PvB terms: its share, its levels' cap and rates, the flat
  silver, as if every enemy a match holds were killed at each respawn for the map's whole time).
  Then the drop apart: one the PvB drop table can give at its levels (`DropTable::could_give`) is
  given anew with its rolled rarity; another is not given (verdict 2). No session is made.
- The account's copy is its `g26_*` rows written by the repository into a database of their own,
  serialized and deflated (`persist::offline::account_copy`); the offline server brings it to its own
  schema and refuses a newer one.
- The cutoff is `g26_offline_cutoffs` (migration 35), written in the same transaction as the account.

### 2. `srp_offline.exe`

The same server code (`srp`'s login, lobby and match servers) in an offline profile. One program in
`game\binaries\x86\` beside the updater, i686-pc-windows-msvc like the other Windows programs.

- `srp_offline.exe serve [--real <host:port>]`: listens on 127.0.0.1 only: login 47234, lobby 47235,
  match 47236 (no voice). Signs in with the offline key (`sign_in_cipher::OFFLINE_SECRET`), games of
  the revision of the folder's newest patch and later (srp's `SRP_MIN_PATCH_REVISION`, which a release
  sets to its own): the one game that signs in is that folder's, which has every patch its game data
  is made of. Once its
  ports are bound it writes the line `ready` (`ready\n`, flushed) to its standard output, a pipe the
  updater holds: the only thing it ever writes there (its log goes to its file, errors to stderr).
  Exits, saving everything, when its standard input closes: the updater holds it open while the game
  runs, so the server stops with the game, and with the updater if that dies. Exit code 0 then; 2
  when it could not start (logged).
- Antivirus and firewall: `srp_offline.exe` lies in `game\binaries\x86`, the folder Skhid-defender-setup.cmd and Skhid-get.bat already exclude from Defender. Its loopback ports need no firewall rule; Skhid-get.bat's firewall rules allow its outbound TCP (`srp_offline.exe TCP out`, the reward sync to the real server) beside the launcher's, the game's and the updater's.
- `srp_offline.exe sync [--real <host:port>]`: sends every local account's waiting rewards to the real
  server, then exits. Exit code 0: nothing waits, or what waited was answered for (or another
  `srp_offline` has the data: it syncs itself); 1: the real server could not be reached, or none was
  given; 2: other failure (logged).
- `srp_offline.exe prepare-range [--game <folder>]` prepares just the local server data. PLAY
  starts it in the background on installations with a previous data receipt. This command
  leaves the accounts, rewards and bot maps alone. See `shooting-range.md` section 8a.
- `srp_offline.exe range --setup <file> --game <folder>`: the shooting range's local host, while the game stays
  online (`shooting-range.md`, "The local host"): one range match from the setup the real server made, the match
  server alone on a port of 127.0.0.1 the system gives, `ready <port>` on its standard output, exit once the match is
  over. No login, no lobby, no account, no bots' maps, and not the lock below: it reads and, when it must, makes the
  server's game data beside a running `serve` (its own record `made-of-game-data.txt`).
- `serve` and `sync` take `--real-key <64 hex>` (the real server's public key; default `sign_in_cipher::SKHID`) and
  `--game <folder>` (default: two folders above the program; `range` takes it too). Without `--real`, `serve` signs in
  locally only and the journal keeps everything for a later sync.
- One `srp_offline` at a time has `game\offline\`: `serve` takes the lock file
  `srp_offline.lock` there and waits for a sync holding it; a `sync` that finds it held skips.
- It writes nothing outside the game folder. What SQLite would put in a temporary file in the
  system's temporary folder (a sort that outgrows its memory, a statement's journal) its connections
  keep in memory (`PRAGMA temp_store = MEMORY`: `session::persist::open_offline_in`,
  `SqliteGameRepository::open_offline_in`, `Journal::open`); the real server's keep SQLite's files.
- Its data are in `game\offline\`: `srp.db` (accounts, the reward journal, the stored digests),
  `server-game-data.db` and `mapdata\` (the 16 bots' maps' files) it builds from the game folder's
  own `resources.db` and its patches (in-process, as `srp-game-data build` and `mapdata-dump`; built
  again when a file's name, size or time changes). The server data uses the shared record
  `made-of-game-data.txt`. Only the offline server updates `made-of.txt` for the map files.
  The folder also holds the bots' built grids,
  sight trees and tactics in `mapdata\built\`, which it does not build (hours a map): the updater
  downloads them from the real server (below), and the lobby offers only the maps whose built files
  are there (each map left out is an ERROR line of the log, with the file it lacks). It makes only
  the `.mapdata` the updater's ledger `mapdata\bot-data.txt` lacks (below), and never writes or
  deletes a path the ledger names: a downloaded `.mapdata` is never made again from the game's files,
  so the built files' keys stay those of its bytes. Its log is
  `game\logs\srp_offline.<UTC start>.log`, the newest 100 kept.
- At a sign-in when the real server answers: sends the account's waiting rewards (the sync above),
  then replaces the local copy with the account the real server answered (and its name, when free
  locally; a password changed online replaces the local one). When the real server does not answer
  (5 s to connect): the local copy with that name if its digest matches; a new local account
  otherwise. When the real server refuses the digest: the sign-in is refused. Its other refusals
  (sign-ups closed, banned, too many attempts) play on the local copy.
- Bot matches (Player vs Bots, and rooms with bots: a match paid as `WithBots`) pay as online, into
  the local copy, and each such match's rewards go into the journal (`g26_offline_journal`, one
  record a player that was paid anything): start, end, map, silver, experience (with faction
  reputation), the dropped item. No match history row (`SqliteGameRepository::open_offline_in`).
  Every record the real server answered for leaves the journal, taken or refused.
- Only Player vs Bots and private rooms (with bots or without) are played offline (`lobby::Profile::Offline`,
  which srp takes from its own profile): Play (the rooms' and the game's own) enters and makes no public
  room and says in the chat "Offline: only bot and private rooms are playable." (in the player's
  language), and the lobby keeps no permanent room (FFA-only, the level rooms), so there is no public
  room to join or queue for. A room with bots is the one way to a bots' match (since 115's room window): it holds
  the maps whose bot files the match server names at its start, once `prepare` has written the map files
  (`pvb::Config::with_built`).
- The lobby must say it is offline.

#### The bots' data (the real server's web page)

The files the real server's bots use on the maps it offers against bots (`web-server/src/bot_data.rs`;
`srp` names them at its start, the web page hashes them once):

```text
GET /bot-data         200, text/plain: one line a file, `<path> <sha256> <size>\n` (one space
                      between; sha256 64 lowercase hex; size in bytes, decimal); 404 when the
                      server offers none
GET /bot-data/<path>  200 the file (application/octet-stream, Content-Length), or 206 from a
                      single `Range: bytes=<first>-[<last>]` (Content-Range); 404 for any path
                      not in the list; 503 + Retry-After while 5 downloads of them run.
                      `bot-leaves.bin` and `bot-grass.json`, which every map needs, have
                      4 places of their own, so that the maps never keep them out
```

- `<path>` is under the mapdata folder, `/` between its parts, each part of `A-Z a-z 0-9 . _ -`,
  never `.` or `..` (the server lists no other): `<project>.mapdata` (`level_01_day_4.mapdata`)
  and `built/{grid,sight,tactics}-<16 hex>.bin` of each offered map whose built files are there,
  then `bot-routes.json`, `bot-leaves.bin`, `bot-grass.json` when the bots read them. More than
  6 GB in all (`release/bot-data.tsv` has each size).
- Only for players who want it: nothing is downloaded, a changed file neither, before the button is
  clicked for it (the owner, 2026-12-23; `client/updater/README.md`, "The bots' data"). Nothing else reads these files: the
  shooting range, replays and PLAY's reward sync do not, and online rooms with bots run on the
  real server.
- The updater puts each file at `game\offline\mapdata\<path>` (`/` as `\`) and checks its sha256.
- `srp_offline check` says whether a map can be played against bots with the files as they are (0 yes,
  1 no): the lobby's own check at its start. The updater asks it before it lets old files be played.
- `game\offline\mapdata\bot-data.txt` is the updater's ledger of the files in place: one line a
  file, `<path> <sha256> <size>` as `/bot-data` lists it, added as each file lands, removed before
  its file is replaced or deleted. `srp_offline` reads the files there as they are, makes only the
  `.mapdata` the ledger lacks, and never writes or deletes a path the ledger names.

### 3. The game

- **Sign-in.** The game rejects the unregistered `-skhid_offline` switch before login.
  The updater now sets `SKHID_OFFLINE=1` in the game's environment. At `configs.start`,
  patch 389 reads it and the engine's command line once. Only that marker and a single
  `-server=127.0.0.1:47234` select the offline lobby and `sign_in_cipher::OFFLINE` for
  patch 139. Other launches keep `SKHID`.
- **The lobby.** At the lobby camera's tick (`lobby_camera.view`, after patch 81's) an offline game
  calls the lobby movie's `root.srp_offline()`, once a movie (its id kept; the movie lives the
  game's life). The movie
  (`LobbyMenu.srp_offline`, `StatusPanel.showOffline`, `survarium/controls/OfflineNotice.as`) shows
  a notice in the top bar's notices under the player panel, first of them (the replay link and the
  server's maintenance and admin notices move down under it): the admin notice's own plate with a
  red edge, a red light in the place of its warning sign, **OFFLINE** in red (`st_srp_offline_badge`)
  and the line `st_srp_offline_note` ("Only bot matches and private rooms can be played."), in the
  twelve dictionaries. The top bar is made in the movie's constructor, before the exe can tell it.
  Nothing changes online.
- **Checked.** Rust parser tests and `check_sign_in_cipher_026g.py` cover the marker,
  endpoint and choice of key. An isolated Wine run reached the local lobby and exited cleanly.

### 4. The launcher and the updater

- The OFFLINE button: a control of the patched launcher, left of PLAY, smaller than or the same as
  PLAY, in PLAY's style; "DOWNLOAD OFFLINE", then the per cent, while the bots' data is not there or has changed
  (launcher patch 19). Always enabled, also while the updater shows an error or "Server
  maintenance". A click stops the update watch and hands a fresh pipe to
  `updater_skhid.exe offline`. Launcher patch 23 shows sync or server startup and elapsed
  time on the download line. Closing the launcher cancels startup.
- `updater_skhid.exe offline`: with bots' data to download only saves the click, and the launcher's
  own updater downloads it. Never downloads itself, never takes the install lock, and refuses the folders
  PLAY refuses (`patches::ready`), with PLAY's box, or one without `srp_offline.exe`. Runs
  `srp_offline.exe sync` when the real address is known, then `serve` with its stdin and stdout as
  pipes, waits for `ready` on stdout, then starts the game as in section 3.
  The launcher closes once the game starts. The updater waits for the game to exit,
  then closes the server's input and waits for it to exit. The sequence is one state machine,
  `updater_logic::offline`.
- The bots' data: once clicked for, in the launcher's 10 s watch, while the server answers, the updater brings
  `game\offline\mapdata\` in line with `GET /bot-data` and keeps `bot-data.txt` as the ledger of the
  files in place (above). It never keeps PLAY off.
- PLAY: before the game starts, `srp_offline.exe sync` runs in the background (no window); PLAY is
  never held up by it.
- The players' ZIP carries `srp_offline.exe` (`make_client_026g.py`).

### 5. The Windows build

`servers/srp/build-offline.sh` (in the dev shell: `tools/dev srp-026g/servers/srp/build-offline.sh`)
builds `srp_offline.exe` for i686-pc-windows-msvc, as the players' other Windows programs are:
Microsoft's C runtime linked in (the pinned `SKHID_MSVC_LIB`), rust-lld. It imports only Windows' own
DLLs (kernel32, ntdll, advapi32, ws2_32, bcrypt, bcryptprimitives, api-ms-win-core-synch).

- The servers use no OpenSSL any more: SHA-1, SHA-256, random bytes and base64 come from the pure
  Rust `sha1`, `sha2`, `getrandom` and `base64` crates, on Linux too.
- Its one C library, SQLite, is compiled by mingw's GCC (`SKHID_MINGW32_CC`) to COFF, as the voice
  DLL's libopus is; GCC's 64-bit division helpers come from its libgcc, and the exe is linked
  without SafeSEH (GCC's objects carry no table).
- `bcrypt.lib` is not among the pinned MSVC libraries, and that download can no longer be made
  again (Microsoft's manifest of today has no x86 SDK libraries for it): the script makes the import
  library of its one function with `llvm-dlltool`.
- The environment is `servers/srp/offline-env.sh`, which `tools/checks/offline_keys.sh` builds with too.
- The built files are named by keys of floats the exe derives itself (the placed triangles' bits,
  `mapdata::World::map_grid_key`, `mapdata::sight_key`), so the exe must derive them to the bit as
  the Linux build that made the files. A libm call does not: 32-bit MSVC has no `sinf`, LLVM rounds
  the CRT's `sin(double)`, and glibc's `sinf` is up to 0.56 ulp off, so 79 of the live maps' 3,533
  placement angles placed otherwise, every grid and sight key moved, and revisions 97 and 98 offered
  "0 of 16 maps" offline (2026-12-17). The placements' sines and cosines are
  `mapdata::math::sin_cos_portable`: glibc's algorithm in plain IEEE operations, the same bits on
  every target and the Linux keys as before. The `offline-keys` check builds mapdata's `platform_keys`
  example for both and wants the same keys (synthetic maps; `SRP_OFFLINE_KEYS_MAPS=<folder>` adds a
  player's `.mapdata`).
