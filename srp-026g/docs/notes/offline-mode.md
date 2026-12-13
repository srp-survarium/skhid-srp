# Offline mode: playing against bots without the server

Status: being built (2026-12-13). Nothing below has shipped.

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
                                   |  3. survarium_skhid.exe -server=127.0.0.1:47234 -skhid_offline
                                   v
 game --sign-in (offline key)--> srp_offline: local account copy, bot matches, reward journal
 srp_offline --sync (sealed, real key)--> real login server: checks, applies, answers with the account
```

### 1. The real server: the sync request (lane: server)

On the login server's TCP port, beside the game's sign-in and the route probe: a request of its own,
told apart by its first byte, then the sign-in cipher (`docs/notes/sign-in-cipher.md`) with the real
key, then the account's user name and password digest (what the game sends at sign-in: the digest
alone is the account's secret), then the offline matches' rewards in records of at most 255 bytes.

The server:

1. Signs the name in as a sign-in would. A wrong digest is refused. A name no account has is
   registered when sign-ups are open (refused when closed: the rewards wait).
2. Takes each match that ended after the account's cutoff, in order. It refuses one that overlaps
   another or the one before, that is shorter than a minimum, or that pays more than one bot match
   can (silver, experience) or drops more than one item, or an item no drop can give. What it takes
   it adds to the account and moves the cutoff to its end. A refused match is logged with its reason
   and skipped. Nothing else is touched.
3. Answers with what it took and refused, then the account as it now is, for the offline copy.

The cutoff is kept with the account (a migration of `g26_*`).

### 2. `srp_offline.exe` (lane: server)

The same server code (`srp`'s login, lobby and match servers) in an offline profile. One program in
`game\binaries\x86\` beside the updater, i686-pc-windows-msvc like the other Windows programs.

- `srp_offline.exe serve --real <host:port>`: listens on 127.0.0.1 only: login 47234, lobby 47235,
  match 47236 (voice 47237). Signs in with the offline key (`sign_in_cipher::OFFLINE_SECRET`).
  Exits, saving everything, when its standard input closes: the updater holds it open while the game
  runs, so the server stops with the game, and with the updater if that dies.
- `srp_offline.exe sync --real <host:port>`: sends every local account's waiting rewards to the real
  server, then exits. Exit code 0: nothing waits, or what waited was sent; 1: the real server could
  not be reached; 2: other failure (logged).
- Its data are in `game\offline\`: `srp.db` (accounts, the reward journal, the stored digests),
  the server game data and the bots' map files it builds from the game folder's own `resources.db`
  and its patches (`srp-game-data build`, `mapdata-dump`; rebuilt when the patches change), and
  the bots' built grids. Its log is `game\logs\srp_offline.<start>.log`, kept as the updater's are.
- At a sign-in when the real server answers: sends the account's waiting rewards (the sync above),
  then replaces the local copy with the account the real server answered. When the real server does
  not answer: the local copy with that name if its digest matches; a new local account otherwise.
  When the real server refuses the digest: the sign-in is refused.
- Bot matches (Player vs Bots, and rooms with bots) pay as online, into the local copy, and each
  such match's rewards go into the journal: start, end, map, mode, silver, experience (with
  faction reputation), the dropped items. No match history row.
- The lobby must say it is offline (lane: game).

### 3. The game (lane: game)

- `-skhid_offline` on the game's command line: patch 139 signs in with `sign_in_cipher::OFFLINE`
  in the place of `SKHID`.
- The lobby shows, at all times, that the game is offline: a strong OFFLINE badge in the top bar and
  a line saying that only bot matches and private rooms can be played (the owner, 2026-12-13: not
  the rewards' sync). Every language the launcher has.

Built (exe patch 389, `client-patches/rust/patches/src/offline.rs`; not played):

- **The flag.** The engine keeps the command line after the program's name in a buffer_string of its
  own (`fields_026g.tsv` `vostok::core::image command_line`, 0xA7DDD0, written once at the start by
  0xDE300 from `GetCommandLineA`, never written after). At the game's start (`configs.start`, before
  the login screen) patch 389 parses it once into `Server::{Skhid, Offline}`, parting its keys as
  the engine parts them (0xDF020): offline with the key `-skhid_offline` (or `--skhid_offline`)
  without a value; inside a quoted value, with a value, or in capitals it is not. The engine skips
  a key it has not registered (0xDEE6A), so the game starts with it as without. It hands patch 139
  the key there (`sign_in_cipher::seal_to`), which every sign-in seals to. An offline game logs `offline mode (-skhid_offline): signs in to the
  offline server` in `srp_patches.log`.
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
- **Checked.** `cargo test offline` (the parse) in `client-patches/rust`;
  `check_sign_in_cipher_026g.py` (Unicorn: a fresh game with `-skhid_offline` in the engine's buffer
  seals its sign-in to the offline key, one without, with a value or inside a quoted value to
  Skhid's, and the log line); the movie built; `scripts/offline-lobby/shots.sh` renders the top bar
  in Ruffle (online, offline, offline with the match search, with the server's notices, Russian and
  Portuguese). Not run: the game.

### 4. The launcher and the updater (lane: launcher)

- The OFFLINE button: a control of the patched launcher, left of PLAY, smaller than or the same as
  PLAY, in PLAY's style. Always enabled, also while the updater shows an error or "Server
  maintenance". A click starts `updater_skhid.exe offline` and closes the launcher, as PLAY does.
- `updater_skhid.exe offline`: never downloads, never takes the install lock, and refuses only a game
  folder that cannot run (no exe, no `resources.db`), with a box. Runs `srp_offline.exe sync`, then
  `serve`, waits until 127.0.0.1:47234 accepts (the first start builds the game data and maps: allow
  minutes, and say so), starts the game with PLAY's arguments and
  `-server=127.0.0.1:47234 -skhid_offline`, waits for it to exit, then closes the server's input and
  waits for it to exit.
- PLAY: before the game starts, `srp_offline.exe sync` runs in the background (no window); PLAY is
  never held up by it.
- The players' ZIP carries `srp_offline.exe` (`make_client_026g.py`).

### 5. The Windows build (lane: me)

`srp_offline.exe` for i686-pc-windows-msvc: the server crates it links lose OpenSSL (which they use
for SHA-1, SHA-256 and random bytes only), and SQLite is built for the target.
