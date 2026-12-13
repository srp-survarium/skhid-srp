# Module reports (client patch 125)

Each game tells the match server what is loaded into it besides Windows' own DLLs, which DLLs
were loaded since its first instruction, and which other programs' always-on-top windows
(overlays) are over it. The server writes it to a log; `release/moderate modules` reads the
log across all games.

## Injected input

The match client also sends client-report kind 3. A dedicated Win32 thread installs
`WH_KEYBOARD_LL` and `WH_MOUSE_LL` after the first world loads. It counts injected
key-downs (including repeats and system keys), button-downs and mouse moves while
the top-level window the game presents to is in the foreground. The report contains
three cumulative u32 counters. The client keeps no key codes, text, button identities,
coordinates, per-event times or process names from the input hooks.

A changed total is sent at the next minute check, independently of overlay changes.
Closing a match sends the final totals if both hooks were installed and the connection
can still send. A missing report means no observation is available. The match server
deduplicates retries by connection and moment and writes `logs/input.log` with the
account and match. The flag identifies injected input, which accessibility and
remapping software can also generate. Reports are for review only.

## The rules

- **Only logged.** No automatic action, nothing in the db, nothing a player sees. Discord,
  Steam, RTSS/MSI Afterburner, OBS and DXVK put DLLs into the game and windows over it, so an
  entry is read against everyone else's (`release/moderate modules`).
- **Other processes: only whose window is over the game.** The game tells which processes
  have an always-on-top window over its own, by exe file name and folder, window class, styles
  and size. Such a process is opened only to ask Windows where its exe is, with the one right
  that can ask nothing else (`PROCESS_QUERY_LIMITED_INFORMATION`), and the handle is closed at
  once. Nothing else of another process is looked at: not its title, its other windows, what
  a window shows or its memory.
- **Such a window's exe file: its size and SHA-256, never the file.** The game reads the exe
  file of a process whose window is over it (outside the Windows folder) to tell which build
  of a program it is: the same file has the same hash on every PC. Only the size and the hash
  are told; the file is never sent, and the code that reads it has no way to the upload of
  "Executable identity and collection" below.
- **Privacy.** A module is told by its file name and where its folder is: below the game's
  folder, below the temporary one, or (any other) its path from the drive with a user's name
  left out (`C:\Users\*\Downloads\tools`; also Wine's `Z:\home\*`). At most 64 bytes of it.
  Modules in the Windows folder are not told.
- **When.** With a match connection's first world (`world_load.loaded`) and when the match
  closes on the game (`match_recovery.close`), once each, on the client-report channel
  (`srp_validate::report`, kind 2; `memory-report.md` describes the channel).
- **Each minute in between** (the owner, 2026-11-11: a window opened and closed again mid-match
  was never seen): a minute after the last look, a frame of the match (`game.tick`) looks at the
  windows over the game again. When it saw otherwise than the last look, a report of moment
  `minute <n>` (minutes since the first world, up to 254) tells those windows alone (and the
  exe files read through by then), so an
  overlay that stays the whole match is told once and an empty one says the windows are gone.
  The modules, loads and code are told only at the first world and the end. Nothing is
  taken from the process list when no window is over the game, the usual look.
- **What is told** (`srp_validate::modules`), the rare kinds first so a long module list cannot
  crowd them out; up to 144 entries a report, more are only counted:
  - **over**: each other process's window that is visible, always on top (`WS_EX_TOPMOST`), above
    the game's window in the windows' order and over some of it: the exe's file name and where
    its folder is (as a module's, a user's name left out; `windows` for the Windows folder, `?`
    where Windows does not tell), the window's class, its extended styles and how much of
    the game's window it covers. Needs no right. Discord's,
    Steam's and a recorder's overlays, the taskbar and a volume pop-up are such windows too:
    read rarest first. The first 16 from the top. Where it cannot be told, one entry says why:
    the game has no window yet, or its window is not in the order;
  - **exe**: the file of an over window's exe outside the Windows folder: its name, its place
    and its size and SHA-256, or that it is larger than 16 MiB (`too big`: told by its size,
    such a file is never read) or could not be opened, asked its size or read (`unread`).
    Reading takes some seconds (below), so a file is told by the
    first report after its end: the next minute's (a file read through is a change to tell,
    its window still there or gone) or the match's end. The first 8 exes a connection;
  - **module**: each module of the loader's list: name, place, image size, the PE header's
    link time and checksum (a build of a DLL, not just its name);
  - **load**: each DLL the loader said it loaded after the game's start, with its place, size
    and PE marks as it was loaded, when, and whether the loader's list still has it. One that was
    loaded and then taken out of the list stays on record. The first 32;
  - **code**: each executable allocation that is no listed module (a DLL mapped by hand, JIT
    code, an overlay's trampolines): kind of memory, protection, sizes, a fingerprint of its
    first 256 executable bytes, the PE marks of a header at its start. Its bytes are sent too
    when the server has not kept them yet ("The game's code that is no module" below).
- **Times** are whole seconds since the game's start.

## How

- **The start.** The exe's TLS directory (0xA365A8) names a callback list of ours
  (`module_watch_callbacks`; the original's list was empty). Windows calls a TLS callback on the
  main thread before the exe's entry point, so before the C runtime, `bugtrap.dll` (which the exe
  loads itself, later) and anything loaded afterwards (and then on every new thread, which the
  watch does nothing with). Only the DLLs the exe imports run earlier; one of those replaced by a file
  in the game's folder shows in the module list by its folder.
- **The watch** (`vostok::module_watch`). At the first call it notes the time and the folders
  and registers ntdll's DLL notification (`LdrRegisterDllNotification`). The notification tells
  loads; the DLL's header is read then, mapped already. It comes with the loader's lock held,
  so it only keeps a record in fixed room.
- **Windows over the game.** The game's window is the one its swap chain last presented to
  (`render_output.present`), or the top-level window that one is in. From the top of the
  windows' order (`GetTopWindow`, `GetWindow` next) down to the game's own, each window is asked
  its process, whether it is visible, its extended styles, its rectangle and its class
  (user32's own questions; no message is sent to it). The exe's path of each one found is asked
  with `QueryFullProcessImageNameW`. A window that is not always on top cannot
  stay above the game while it is played, so only those are told: what the player has open
  beside the game is not.
- **An over window's exe file** (`vostok::modules`, `Files`). A look hands each such exe's path
  (as Windows named it) to the connection's files, each path once. Each frame of the match
  (`game.tick`) takes one step: the first file not read through is opened (`CreateFileW`,
  read-only; others may read, rename or delete it meanwhile, so an updater is never in the
  game's way, but not write it) and asked its size (`SetFilePointer` to its end and back: one
  over 16 MiB is `too big` at once, with no read, one whose size Windows does not tell is
  `unread`), or its next 8 KiB are read and hashed
  (`executable_report::Hashing`, the running executable's own pacing), so a 2 MB exe takes
  about 4 s at 60 frames a second and no frame reads more. One file is open at a time; the
  match's close closes it and forgets the connection's files, and another match reads anew.
- **Memory is read with `ReadProcessMemory`**, which fails instead of faulting on a page made
  unreadable or freed meanwhile.
- **Windows' functions** are called through their own exports (dynamic rows of the engine
  library). A Windows without one (`LdrRegisterDllNotification` is Vista's) leaves that part off.

## The server and the tool

- The match server logs each part once per connection to `logs/modules.log` (16 files of 4 MB):
  `<name> (account <id>), match <id>, <moment>, part 1/2 of 12 entries: <entry> | <entry> ...`
  (`client_report.rs` gives each entry's form), the moment `loaded`, `ended` or `minute <n>`.
- `release/moderate modules` lists each entry with the accounts that have it, rarest first, a
  module with the folders it was told in; `--account <name>` lists one account's entries with
  how many accounts share each. An over window's exe file is a `file` line: its name, its
  hash and size (or why it has none) and the folders it was told in, so one program's usual
  build is shared by many accounts and another file under the same name stands apart.
- A server from before an entry kind cannot read a part that has one, and a part it cannot read
  is to it the game's leave message (the carrier's own id): the server that knows the kind
  goes live before or with the game that tells it, as a release does.

## Checked, and not

- Checked: the codec, the folder and name rules, the address-space scan, the
  windows' overlap (`srp-validate`'s tests); the watch's records (the patch
  crate's tests); the server's line and that a report removes no one from a match (match server's tests); the
  watch as Windows calls it, in Unicorn (`check_module_report_026g.py`: the TLS directory, both
  callbacks' stack and registers from every stack skew, the registration once, what is asked and
  kept).
- Run in a game once (2026-11-10, one headless Wine client with DXVK, a bot match, a test build
  of this branch and its server): the game starts with the TLS callback and plays; the report
  at the world's load reached the server's log with the modules, the three DLLs loaded after
  the start (`dxgi.dll`, `BugTrap.dll`, `d3d11.dll`, each with its PE marks as loaded and still
  listed). Wine has one executable image no module
  lists (`code image rx 2000/c000`), not traced.
- Windows over the game, in the same kind of run with Wine's task manager set always on top
  over the game: with the game in a window the report has `over "taskmgr.exe" class "#32770"
  10108 404x453 from windows` (its exe is in Wine's Windows folder; a place outside it has
  only been seen in tests); with the game fullscreen (its window above the task manager, which the
  screen does not show either) and without the task manager, no over entry. On Windows it has
  not run: what the taskbar, Windows' own pop-ups and the usual overlays look like will show
  in the first live reports.
- Unseen so far: the report at a match's close; a minute's report in a game (only the state machine's tests
  and the server's line); Windows; what overlays look like in the log.
- An over window's exe file (2026-11-12): the entry's codec (`srp-validate`'s tests), the files
  read one after the other, a step a frame, with one that cannot be opened and one too big
  (told by its size, never read; the patch crate's tests), the server's line and the tool's `file` lines. Not run in a game:
  no file of another program has been opened by the game yet, on Wine or Windows, so what a
  frame's step costs there (the open, a read from a cold disk) is not measured.

## Executable identity and collection

The client now hashes the **file of the running executable**, located with
`GetModuleFileNameW(NULL)`, using SHA-256. It opens that one Unicode path
read-only, denying concurrent writes/deletes, and keeps that same handle through
hashing and any upload. It does not select files by a server-provided path, scan
folders or read DLL files. A renamed executable is still
identified. The file includes all its bytes, including appended data; the hash
is of the disk file, not of relocated/mutated process memory. A modified client
can lie: this is a client report, not remote attestation.

After the first world, hashing reads at most 8 KiB per frame. An offer carries
only size and SHA-256, logged in `modules.log` as `executable sha256 <hex> size
<bytes>` and included by `release/moderate modules` (also `--account` and
`--json`). The executable is hashed and offered whatever its size. Empty files
or read/open failures produce no offer; the size is asked right after the open,
so a file whose size cannot be told is not read at all. Only a file of at most
16 MiB is ever sent (`srp_validate::executable::Sent`): the offer of a larger
one is logged like any other and answered `Refused`, or `Stored` when it is the
release's own.

The match server replies with `Stored`, `Refused`, or the next window offset.
Only `Need` starts an upload. E0 carriers have the separate impossible prefix
`ff ff ff ff ff ff 04 00`, an explicit length, match id, kind, hash, and size or
offset. Data chunks are at most 400 bytes. E4 replies start `ff 45 58 01` and are
consumed by the Rust message guard before native options handling; only clients
that offered the protocol receive them. The shared codec is
`srp_validate::executable`. Existing report formats remain unchanged.

There is at most one 16-chunk (6,400-byte) window outstanding and four new chunks
per 25 ms (64,000 file bytes/s maximum, less on a slower link/frame rate).
Transport ACK/resend handles packet loss; an unanswered offer is repeated at
most once per second. Chunks within a window may arrive out of order; exact
duplicates are harmless and conflicting duplicates abort. Match and hash must
match. Closing the connection drops the file handle; a later match opens and
hashes again. Known hashes need no file transfer, including after server restart.
Older clients continue reporting normally; an old server sends no upload request.
Deploy the updated server with/before the client.

The server stores verified files as `client-executables/<sha256>.exe` under
`SRP_DATA_DIR` (the working directory when unset), mode 0600 inside a directory created mode 0700.
It computes SHA-256 itself as complete windows arrive, checks the `MZ` header,
and publishes only when size and hash match. Nothing executes these files.
There is no automatic ban or match simulation change. At most 16 uploads are
active, a transfer times out after ten minutes, and stored bytes plus reservations
are capped at 256 MiB (1,024 completed/active files maximum). Partial files are
removed on failure/disconnect/timeout; leftovers after a process crash count
against the capacity on restart. A full/unavailable store refuses new uploads
but still logs hashes. Operators may archive/remove files and restart to rebuild
the in-memory catalog. Raw match recordings can also contain these protocol
packets; playable replays select gameplay records, not executable payloads.

**The release's own executable is not collected.** The release writes the
SHA-256 of the game executable in the players' download into the server's
`.env` (`SRP_RELEASED_EXE_SHA256`, beside `SRP_MIN_PATCH_REVISION`; `release/lib.sh`,
`swap_server`), and the match server reads it once, at its start: the
release's restart. An offer of that hash is answered `Stored` without
looking at the store: no upload, nothing written, nothing reserved; the
hash is logged as any other. Every other hash the server has not stored is
collected as above, and no one is refused or removed by either answer.
Without the setting (a local server) the release's own executable is
collected like any other. A rollback puts the line back as it was. Before
this, the first players after each release (up to 16 at once) each uploaded
the 14 MB executable the release had just given them.

**The game's code that is no module** (the owner, 2026-11-17: it is in the game's own
process, so it is ours to read). After the executable (stored, refused or not
offered), the same connection offers each executable allocation of the game's own
process that is no listed module, as the module report's `code` entries walk them at the
first world (`vostok::modules::Blocks`): the first 32 in address order, each at most 1 MiB
(`MAX_CODE`), one after another. A block is the whole allocation, from its base to its
last committed region's end, read with `ReadProcessMemory` a page at a time; a page
that cannot be read reads as zeros. Its offer is kind 2 (`Upload::Code`: size and
SHA-256), hashed and sent as the executable is (8 KiB hashed a frame, the same windows
and pacing). The server logs each block's first offer in `modules.log` as
`code sha256 <hex> size <bytes>` and keeps it as `client-code/<sha256>.bin` (no `MZ`
check; at most 512 MiB and 16,384 files), so a block another game sent already is
answered `Stored` and sent once in all. A block that changed between its hash and its
sending fails the server's SHA-256 and is refused. The fingerprint a report tells is
FNV-1a of the 256 bytes at the block's first executable region, so a kept file is
found from a report's entry by its size and that fingerprint at one of its page
offsets. Nothing of another process is read.

Implementation and validation before its release are recorded below; it shipped in revision 57
(#1685, #1718).

2026-11-12, branch `feat/executable-hash`, based on `6952d835e`:

- Implemented: shared wire codec, safe Rust client owner and pacing, generated
  Win32 ABI/hooks, bounded server store, moderation output and replay filtering.
- Host-tested under `nix develop` through `tools/check`: client (302 passed,
  two existing ignored tests), `srp-validate`, `udp-transport`, `sign-in-cipher`
  and match server tests and Clippy. The receiver test transfers 4 MiB + 17 bytes
  with reordered/duplicate chunks and verifies the stored bytes, restart dedup,
  corruption rejection, interruption cleanup, capacity and timeout handling.
  A scripted three-player match checks wrong-match/malformed traffic without
  disrupting the match. Moderation grouping tests pass.
- Native-tested: generated engine bindings, hook entries and arena lock agree;
  engine ABI, hooks and existing module-watch callbacks pass in Unicorn
  (`executable-report-native`, input key `3043657a1902`). Arena size `0x11b0a8`,
  SHA-256 `c299bf62d999e3481a14d345225049286a5c742a13357386576cfab316b82ca5`.
- Broader corpus check: **failed** (`world-check`, input key `5f6178a2ea77`):
  250,760 worlds checked, 9,606 accepted, 241,154 refused, none unread or skipped.
  Failures include older revision-50 object layouts, owner IDs and weapon-pickup
  records. The refusal summary is byte-for-byte identical to cached check
  `45d112cb5e2f`, completed at 09:36 CET before this feature's sources were
  created (13:12 CET). This change does not modify the world parser or game data.
  These existing failures remain unresolved, so the full suite is not clean.
  Detailed output remains in
  `/tmp/check-world-check-ss5mqt7q/world-check.log`.
- Client/server world drift: **failed before comparing worlds** (input key
  `aeede6693482`), all 20 chunks stop with Unicorn `UC_ERR_READ_UNMAPPED` at
  `0xa4ccfd`. The same fault exists in earlier logs `b7c1d21bd976` (09:42 CET)
  and `c4955b14d2b8` (09:41 CET). This run therefore establishes no corpus-wide
  client/server agreement. Per-chunk traces: `/tmp/check-world-drift-_7e3zf5z`.
- HUD options: existing `configs.start` registers/stack/settings assertion
  fails (`0e2841881d8d`), matching the earlier 13:08 CET run `bd3e019c3746`.
  No HUD configuration code is changed here. The automatic `tools/check` run
  therefore fails these three broader checks; affected Rust and the new
  executable-report checks pass.
- Played: not yet exercised in a real Windows/Wine match. These tests do not
  establish the real disk-read/frame-time cost or full native upload lifecycle.
- Released: no; no revision bump, deployment, restart or live collection.
  Existing installed clients cannot send files until they receive this feature.

Review and main integration, 2026-11-12:

- Reviewed framing/bounds, match/hash binding, retries and duplicate windows,
  file ownership and cleanup, store reservations/publication, native ABI/hooks
  and replay filtering. No blocking defect found.
- Integrated main `a3af060cd` (distance detail), retaining both sets of engine
  bindings and check registrations. Regenerated the combined arena rather than
  choosing either branch's old lock: size `0x11c44c`, SHA-256
  `7594be1bdbd2489701f167791eb4b953133e220ede48d96ea8a38799a26b4f5f`.
- Combined client tests/Clippy pass (`77ed6b05abf0`); generated ABI/hooks/lock
  and targeted native checks pass (`925d11babbfd`). Affected server/codec/
  transport/cipher checks retain their matching-input passes; `cargo:srp` also
  passes (`ebf346cc3a4e`). Combined world-check (`20d740daa842`) has the same
  refusal summary as the pre-feature baseline, compared byte for byte.
- The distance-detail native and Ruffle menu checks pass on this combined
  arena (`606f218a6035`), covering the main change that shared its placement.
- Combined world-drift (`22193f666e77`) reproduces the same pre-existing
  `0xa4ccfd` fault in all 20 chunks. No corpus-wide agreement is claimed.
- Combined HUD-options (`b8439d25a4a9`) reproduces the same `configs.start`
  assertion. The automatic run finishes with only these three known failures.

Main advanced during verification to `b4e08f97f` (local replay-file opening).
Integrated that change too and regenerated the shared arena: size `0x11c44c`,
SHA-256 `0d4bd09a888d78f6811e55e0930f3d793bf849165d7f860c0d79f2797aa0e070`.
Client tests/Clippy (`55b5f488ecd8`), generated ABI/hooks/lock and native checks
(`006beff71781`), and distance-detail native/menu checks (`a8c013d943bd`)
pass together on this tree. World-check (`78e885993975`) again reports
9,606 accepted and 241,154 refused of 250,760, the same existing baseline.
Replay-file native success/failure, generated hooks and client tests/Clippy
also pass on the final combined arena (`1fc057583b52`).
The final automatic run reproduces only the three documented baseline failures:
world-check above, world-drift (`7fcf3f90b666`, the same `0xa4ccfd` fault), and
HUD-options (`c963856499a8`, the same `configs.start` assertion). All affected
Rust checks and the executable-report, distance-detail and replay-file checks
pass. Real Windows/Wine executable-upload testing and release remain outstanding.

2026-11-12, branch `fix/released-exe-hash`, based on `ec63bb36e` (the release's
own executable is not collected):

- Implemented: the setting and its type (`executable::Released`, read with the
  match server's settings at its start), the offer's answer, the release's
  write of the line at the swap, its rollback, the line the release prints.
- Tested: the match server's tests and Clippy (683 passed, 19 ignored);
  `release/test.sh` against its stand-ins (all passed: the line at the swap of
  `deploy` and `release.sh`, back or gone after a rollback, back in place by the
  way a refused rollback names).
- Played, the collection's first run in a game: one headless Wine client (DXVK,
  an Xorg dummy display), a debug server of this branch with
  `SRP_RELEASED_EXE_SHA256` the test exe's hash, revision 57 content, a Player vs
  Bots match on Rudnya, nobody playing.
  - The exe whose hash the server was given (1920x1080, 17 frames a second):
    the offer came 105 s after the world (8 KiB hashed a frame), the answer was
    `Stored`; one offer, one reply, no data packet in 3.5 minutes, and
    `client-executables/` was never created.
  - The same exe with one byte of its DOS stub's text changed (1280x720, 42
    frames a second): the offer 42 s after the world, `Need 0`, 35,208 data
    packets, `Stored` 387 s after the offer (36 kB/s). The stored file is the
    changed exe's 14,083,192 bytes and SHA-256, mode 0600 in a folder 0700. Frame
    times while it ran were those after it (median 22.3 ms against 23.0 ms; 14
    frames over 100 ms in 387 s against 22 in the 143 s after); the server took
    31 % of a core against 27 % after (debug build, 15 bots, its packet log on).
    The match's recording is 9.8 MB (the first run's 3.5 minutes: 1.0 MB).
- Not seen: Windows; more than one upload at once; a frame rate under 17 (the
  upload's speed follows the frame rate, and the server gives it ten minutes);
  the release's swap on a host (only the stand-ins).
- Released: no.
