# Memory reports (client patch 126)

The game is a 32-bit process. At its start the engine splits its 4 GiB of address space into fixed
arenas, and the video driver gets what is left. A full arena ends the game ("not enough memory for
arena [...]"), and so does a driver that has no room left. We have sized the arenas from a few crash
dumps. These reports show how close players' games really come to those limits. The RE behind them
is in `client_patch.md` section 3.76.

## The rules

- **What is reported.** A snapshot of the whole game, read once into typed values
  (`srp_validate::memory`):
  - the process: the free address space in all and its largest free region (`VirtualQuery` over
    the whole space), and the video budget the engine worked out at its start;
  - each arena the engine registered (its list at [0xA808FC], up to 32), in the engine's order:
    its name, its size and what is known of its use:
    - **heap** (every doug_lea arena: render, sound, network, survarium, ai, resources helper,
      resources unmanaged, ...): the bytes in use, the same figure as the engine's "used" in its
      out-of-memory dump, and the largest free block (top included). The largest free block is
      the biggest allocation that still fits, and it is what ran out in the render arena at
      88 % used;
    - **counted**: the managed resources (total less free, defragmented, so no free block to
      report) and the multithreaded region (the pages ptmalloc3 has taken from it);
    - **unknown**: an allocator kind we do not read (the process heap, the C runtime's), an
      arena that is not all readable, or a heap that changed while it was being walked.
  - No high-water mark. Nothing in the engine keeps one: a fixed-base mspace's max_footprint is
    its size from the start. The two snapshots below are the measurement.
- **When.** On events, never on a timer:
  - **loaded**: when a match connection's first world is in (`world_load.loaded`, after patch
    97's receipt). By then the level, its camouflage/decal bakes and the players' textures are
    loaded, which is the load's peak. Later worlds on the same connection (resyncs) report
    nothing;
  - **ended**: when the match closes on the game (close_current_match's entry, any reason,
    before patch 97 forgets the connection), its world still there: the match's peak. Only for
    a connection that reported loaded, and only once (a second close reports nothing).
- **Where.** Each snapshot goes to `srp_patches.log` as one line for the process and one for
  each arena, so a crash report carries the last one. It is also sent to the match server on
  the generic client-report channel.
- **The channel** (`srp_validate::report`): one typed `Report` enum (memory, kind 1; the module
  report, kind 2, `module-report.md`), one carrier, one send path and one owner on the server.
  - The carrier is 0xE0 with the impossible chunk prefix `ff ff ff ff ff ff 03 00`, the match
    id (its seed), the kind, the part and the number of parts. A memory report takes 2 parts
    (10 entries each, at most 4). Each part is plain and resent until acked, like the receipts;
  - the client sends all of a report's parts at once or none of them
    (`vostok::packet_recovery::Connection::tell`). Nothing waits and nothing is retried: a
    snapshot is of its moment, and the log line keeps it;
  - the server (`match-server` `client_report`) logs each part once per connection
    (`Carrier::key`: kind, moment, part), for its own match only, whatever the place's stage. A
    game given its farewell still has its end heard. The lines go to target `memory`, which is
    `logs/memory.log` (16 files of 4 MB, about 2.5 KB a player a match);
  - nothing else: no ban, nothing a player sees, nothing in the db. `release/moderate memory`
    reads the log's end and lists, tightest first, each arena's least room left and least
    largest free block, and the address space's least largest free region, each with who, when
    and at which moment.
- **Who.** Every game of revision 126 or later in a match.
  - Server-driven bots have no game and send nothing. A test bot's own game (a headless client
    on a bot place) is logged like a player's.

## Edge cases

- **Late join**: the joiner's first world is its loaded snapshot; its match's end, its ended
  snapshot.
- **A match never played** (handshake, level loading, kicked before its first world): it gets
  no loaded snapshot, so its close reports nothing.
- **Resyncs and rollbacks**: no report. The report does not depend on the world.
- **A link already gone at the end** (timeout, lost connection, 0xFD kick): the ended snapshot
  is written to the log only (`not told` in its line). It is not sent, since only a live match
  transport (state 2) sends.
- **The end on 0xEA or on leaving by the menu**: the report is queued before the game's own
  close, while the link is still up. Whether the link flushes it before the close is LIKELY but
  not proven (the menu's own 0xE0 at the same place gets through). The log has the snapshot
  either way.
- **A pool without room** for all the parts plus late join's 16 entries: nothing is sent, and the
  log line says so.
- **A report lost or refused**: nothing retries it; 0xE0's resend covers a lost datagram while
  the link lives. A part the server cannot parse (another kind, a bad body) falls through to the
  chunk parser and is ignored like any malformed chunk. A part of another match is not logged.
- **An old server** ignores a carrier that is alone in its datagram: it reads it as a chunk
  whose offset (FFFFh) is past its total (`sent what is no message`). In a datagram with the
  multi bit set, though, it cannot measure the carrier. It reads the E0 as an empty leave and
  the carrier's first byte as message id FFh, so the whole datagram is refused unacked, together
  with whatever rode with it (DF hash reports, DB/DC). The carrier is resent until acked, so this
  repeats for the rest of the match. **The server must ship in the same release as patch 126, or
  earlier, never after.** A server with this change measures the carrier with the codec's own
  `srp_validate::report::carrier_len` (`udp-transport`'s `carrier_len` calls it).
- **Replays**: the carriers are datagrams like any other. A server replay of a recording logs
  them again under its own logger. They change nothing a match computes, so there is no
  `simulation_changes.tsv` row.
- **Threads**: the engine's arenas have no lock, and its own size queries walk a heap another
  thread may be changing (internal_mallinfo can loop for ever on a chunk being split). So the
  report calls none of them. It reads only words inside each arena (committed and readable by
  `VirtualQuery`, never freed while the game runs), walks at most 2^20 chunks, and reports a
  walk that meets something that is not a chunk as unknown. A walk that ends cleanly can still be
  slightly stale: the top and its size are read before the walk, and another thread may move the
  top or split a chunk while it runs. The figures are close, not exact.
- **Cost**: two `VirtualQuery` walks and the heap walks, twice a match, on the game's thread,
  both at moments that are a scene switch anyway. Not measured in a game.

## System info (client patch 227)

Which hardware and Windows builds our players run, for performance work (like Steam's hardware
survey): client-report kind 5 (`srp_validate::system_report`; the patch
`rust/patches/src/system_report.rs`, its reads `src/vostok/system_report.rs`). The game reads its
PC once a run, on a thread of its own that starts when the lobby is first shown (some reads can
take long: GetAdaptersAddresses with VPN or virtual adapters, a driver's EnumDisplaySettings), so
the game's thread never waits for it. Each match connection tells it once: at its first world
if the read is done, else at the first frame after it is, again each frame while the packet pool
has no room, as long as the connection lasts. The client's log line says how long the read took.
Only plain user-mode calls any program can make: no administrator rights, no driver, no WMI, no
raw disk access, nothing that shows a prompt.

- **Hardware**: the CPU's brand string (cpuid), the logical processors, the physical memory in
  MiB, the primary display adapter's name, the desktop's monitors whose current mode reads
  (their count and the first four's sizes, `EnumDisplayDevicesW` and `EnumDisplaySettingsW`).
- **System**: Windows' version and build (`RtlGetVersion`), whether it runs under Wine (ntdll
  has `wine_get_version`), the user's UI language and locale name, the installed keyboard
  layouts (at most 8, sorted), the time zone's key name and bias.
- **Hashed hardware identifiers (a per-PC id)**, logged with the match connection; the raw
  values are not sent. Each is the first 8 bytes of a SHA-256 of a fixed prefix, the
  identifier's kind and its bytes:

  | Identifier | Read from |
  |---|---|
  | `install` | HKLM `SOFTWARE\Microsoft\Cryptography`, `MachineGuid` (the 64-bit view), lowercased |
  | `system-uuid` | SMBIOS (`GetSystemFirmwareTable('RSMB')`) type 1's UUID; all zeros, all ones and 03000200-0400-0500-0006-000700080009 are absent |
  | `system-serial`, `board-serial` | SMBIOS type 1's and type 2's serial numbers, trimmed; one character repeated and the usual placeholders ("To be filled by O.E.M.", "Default string", ...) are absent |
  | `volume` | the system drive's volume serial (`GetVolumeInformationW` of the Windows folder's root) |
  | `adapters` | `GetAdaptersAddresses`: Ethernet and Wi-Fi adapters' 6-byte maker addresses (not locally administered, not a group's), sorted, at most 4 |
  | `own` | 16 random bytes of the game's own, HKCU `Software\Skhid`, `Id` (written the first time) |

- **The game install's own id** (`game-install`), hashed the same way: 16 random bytes in the
  file `skhid.id` beside the exe, written the first time the game runs in that folder. It is the
  install's, not the PC's: two game folders on one PC have two, and a folder copied or moved to
  another PC keeps its own.

Each value is read, absent (not there, or a placeholder) or not readable (the call failed);
under Wine several are absent or Wine's own. The match server writes one line a connection to
`logs/system.log` and does nothing else with it.
