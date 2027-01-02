# The match's synchronization in Rust (T5): design, not built

**Design, not built.** Nothing of this note is in the exe, in a crate or on a server. It is the design of part T5 of
[the Rust client plan](../PLAN-RUST-CLIENT.md#t5-match-synchronization): what the game does with the match's messages
above the transport. The transport is T4 ([match-link.md](match-link.md), patch 612); the timeline (input history,
rollback, pacing) is T6; the lobby's link is T8.

Where a statement about the exe comes from: **R** was read in the 0.26g exe for this note, at the address given
(`tools/port read code`); **N** is taken from the note named; **GUESS** is a guess. Numbers name their source.

## 1. The data

Everything here belongs to one connection and is touched by the logic thread alone, inside the two calls a frame the
link already runs in (what came is handed on; the queue is sent).

| What | How much | How often | From |
|---|---|---|---|
| Messages down | 20 ids (0xE3..0xF6); a relay is 10 or 11 bytes | up to 400 a second at 20 players, in 50 to 70 datagrams | the link's benchmark, RUST-CLIENT-WORK 2027-01-02 |
| A set time (0xE5) | 7 bytes | up to 5 copies, 150 ms apart, and one more with the world: 2 to 6 for each sync (2 in two of three) | `game.rs` `SET_TIME_EVERY`; counted in 369 recorded matches (section 11) |
| A ping (0xE6) | 4 bytes | one a second | `game.rs` `PING_EVERY` |
| A world down (0xE8) | 25,426 bytes the median, 30,768 the largest at 16 places; 0xF000 at most | once a sync: the first, each resync (the server allows 4 a minute) | world-rows-format.md 5; `RESYNCS_PER_MINUTE` |
| Reports up | a hash 5 bytes, 20 a second; a keep-alive a second; a time reply 6 bytes a second and one per 0xE5 | every send pass | R 0x27CBF0 |
| A world up (0xE0 chunks) | 53 chunks of 480 bytes the median, 65 the largest, 128 at most | once at ready; then when asked (0xF6), every 3 to 5 s at most | world-rows-format.md 5; N match.md 15 |
| The machines' state | under 64 bytes together | read for every message | this design |
| Two world buffers | 0xF000 bytes each today | written once a world | this design |

What follows from it:

- A message is parsed once, where it lies in the link's mail (`&'msg [u8]`), into a value of at most 16 bytes. Nothing
  is allocated for a message, a transition or a send.
- The machines' state is one block that fits a cache line (size asserted in a test). The world buffers are cold and
  apart from it.
- Every table has its capacity from the start and a decided behaviour at its bound (section 8.4).
- One owner of each piece of data (section 3.5). No second thread, no lock waited on, no hand-off (section 8.5).
- No constant stands for a setting of the game. The hash interval (`[0xA2B393C]`, the key
  `-hash_check_interval_in_ms`; R 0x27CC31..0x27CC60), `-force_send_hashes` (`[0xA2B3958]`; R 0x27D092..0x27D0D4) and
  the tick's length are read from the game's own words at the boundary and handed in. The crate has no `50`.

## 2. The message families

`network_client` (the object at ESI in the dispatcher) keeps: the game +14h; the match core +1F1C40h (its
`game_world_core` at +1F8h); the own place +1F1C44h (FFh none); the match client +1F1C48h (vtable: +4 connect, +0Ch the
ports, +14h the disconnect function, +18h `new_packet`, +1Ch `enqueue`, +20h `send_queued_packets`); the hash timer
+1F1C50h; the keep-alive timer +1F1C54h; a ping's arrival +1F1C58h and its two words +1F1C5Ch, +1F1C5Eh; the time
rule's state +1F1C60h; the connection state +1F1C64h (0, 1 ports known, 2 static info in); the generation +1F1C68h; "a
ping waits for its answer" +1F1C69h. All R, at the addresses below.

A correction to sync_core.md 3.2: the match core's +191B8h is not a copy of the last 0xE5's time. It is the core's
+18FC0h (191B8h - 1F8h), the world's time now. The 0xE5 handler is its one writer by that offset (R: a search of the
code for the displacement finds the store at 0x27B737 and 18 reads); the tick steps it (N sync_core.md 1.1). Every
relay's one-byte tick is
resolved against it (R: 0x27C625, 0x27C6CA and the like). So a relay's time is resolved against the world's time at
the moment its message is handled, and the event that carries the message carries that time.

| Family | Ids | Who sends, when | The original's handler | Native state | Effect outside the network client |
|---|---|---|---|---|---|
| Connect, ports | C 0xD8 `{u32 session, u8 flags}`; S 0xE3 `{u16, u16}`; C 0xD9 `{u32 session}` a port | 0xD8 at the connect; 0xE3 in answer; 0xD9 by the transport | `connect_to_match` 0x21BEB0 (R: returns at once for the match it is in, 0x21BED2; sets the disconnect function 0x21BE50 and the connected function 0x219FF0; +1F1C64h := 0 at 0x21C07C). `process_ports` 0x27B830 (R: the match client's +0Ch with 0xD9, the session `[nc+1EE7ECh]` and the two ports) | +1F1C64h 0 to 1 (0x27A348) | none. The flags byte carries srp's capabilities (N messages.rs: 0x80, 0x02, 0x04, 0x08) |
| Static info, loading, ready | S 0xE4 `{u8 local index, options}`; C 0xDA empty | 0xE4 in answer to 0xD9; 0xDA when the level is built | `process_static_match_info` 0x27B880 (R: unpacks with the object at nc+4Ch, `match_options::deserialize` 0x1F0E70, each profile's local byte 0x27BE5F, `switch_to_level_loading` 0x220400, `query_players` 0x27AED0). `on_match_ready` 0x27AA20 (R: the project and the match set, the first item `serialize` 0x2D04F0 at 0x27AD15, +1F1C44h at 0x27AD89, +1F1C68h := FFh at 0x27AE9A, 0xDA at 0x27AEAE) | +1F1C64h 1 to 2 (0x27A38D); the options; the match core | the loading screen, the resource queries, the level, the HUD's players |
| srp's own 0xE4s | a prefix: `FF 'L' 'J' 01` a late join's proposal, `FF 'R' 'C' 01` a file check, `FF 'E' 'X' 01` the executable's reply | the server, in a match | ours: patch 114 at the dispatch (R `message_check.rs`), the late join's `prepare_hook` 0x27A378 (N client_patch.md) | each patch's own | each patch's own |
| Time | S 0xE5 `{u8 generation, u16 echo, u32 time}`; S 0xE6 `{u16 a, u16 b}`; S 0xE7 `{i16}`; C 0xDB three `u16`; C 0xE1 empty | 0xE5 at each sync; 0xE6 a second; 0xE7 to correct; 0xDB in answer; 0xE1 a second | `process_set_time_request` 0x27B570 (R: newer than +1F1C68h, which it does not write; `set_time_in_ms` 0x1EE4A0; 0xDB built, queued and the queue sent at once 0x27B5E7..0x27B71B; `clear` 0x2D0550 (0, 1); the world's time := the time 0x27B737; the timers := 0; `[nc+18h]` := the newest own input's time + 1). `process_ping` 0x27B770 (R). `process_clock_offset` 0x27B7F0 (R: 0x1EE9E0 on the timer game+52D8h). The answers: 0x27CE02..0x27CF26 (R) | the game's clock; the history emptied; +1F1C50h, +1F1C54h, +1F1C58h..+1F1C5Eh, +1F1C69h; `[game+578h]` (GUESS: the ping shown) | every reader of the game's clock |
| A world down | S 0xE8 `{u8 generation, u8 packed, world}` | after a sync's 0xE5 | `process_dynamic_match_info` 0x27BFF0 (R: equal or newer than +1F1C68h, then +1F1C68h := it at 0x27C040, before the load; a packed one unpacked into a stack buffer; `game_world_core::deserialize` 0x2D0B70) | +1F1C68h; the whole world | R 0x27C116..0x27C1DB: the own player's view bound again, the warm-up or the player's camera by +1F1C60h, the HUD's line `st_time_was_resynchronized` |
| Roster | S 0xE9, 0xEA `{tick, place}` | when a place enters or leaves | 0x27C5F0 to `enter_match` 0x2D1470; 0x27C690 to `leave_match` 0x2D18A0 (R both; no core: read to its end and counted) | the core's events | own place: `discard_playing_order` 0x2717E0 and `close_current_match(3)` (R 0x27C74E..0x27C774); the viewed place: the view moves on (R 0x27C776..0x27C79D) |
| Relays, corrections | S 0xEB/EC, 0xED/EE, 0xEF/F0, 0xF1/F2, 0xF3, 0xF4, 0xF5; C 0xDC/DD/DE | others' inputs as they come; orders for own inputs that came late; own inputs a tick | 0x27C280 to `change_player_input` 0x1FAB50; 0x27C340; 0x27C7B0 to `move_player_input` 0x27D2D0; 0x27C8D0 to `discard_player_input` 0x27D820; 0x27C980 to 0x1FB730; 0x27CA30 to 0x27DCD0; 0x27CB50 to 0x27E200 (R: each call and the clock it resolves against). Own inputs: `synchronize<packet_sender>` 0x27E6D0 (T6) | the core's input lists and events | what the players do |
| Hash reports | C 0xDF `{tick, u32}` | every hash interval while an event-horizon world exists | R 0x27CD3C..0x27CDFC in `send_match_messages` 0x27CBF0: only when the match client's byte +4 is set (`enqueue` sets it) or `-force_send_hashes`; the timer is set before the world is asked for; `hash` 0x325150 of `event_horizon_history_item` 0x2D0B30 | +1F1C50h | none |
| A world up | S 0xF6 (one byte, or `01 tick`); C 0xE0 `{u32 time, u16 offset, u16 total, 480 bytes}` | the server asks; the game answers, and once unasked at ready | stock: the case 0x27A4F4 runs the debug `on_hash_mismatch` 0x325A60 or logs (R). Ours: patch 211 at the case, patch 4's NASM at 0x27A505 and 0x27AEA1 | none | none |
| srp's reports | C 0xE0 beginning `FF FF FF FF FF FF kind 00` (no chunk) | a world's receipt, a client report, the executable | ours: `vostok::packet_recovery` (R) | its own | none |
| Exit | C 0xE0 empty; S 0xEA of the own place; the transport's end | the player leaves; the server ends; the link closes | `close_current_match` 0x27A790 (R: the guard +1F1C60h 0x27A7A4, the reasons' table 0x27A958, the leave 0x27A828..0x27A865; the reasons N client_patch.md 3.72). `on_match_disconnected` 0x21BE50 (R) | +1F1C60h := 0 | the lobby told, the world unloaded, the results |

Beside the families (R): an id outside the table is logged (0x27A644); and the dispatcher's common exit writes every
message into the game's journal when the journal records (0x27A6FC..0x27A729, the writer 0x279480).

Reconnect has no message of its own. The lobby's order reaches `connect_to_match` again and a connection starts from
0xD8. On the server (R `game.rs`, `game/reentry.rs`, `game/rejoin_window.rs`): the 0xD8 replaces the place's old
connection with a new one whose generation starts before the first; 0xD9 gets a new 0xE4 with the roster as it is;
after the 0xDA the entry may be held until the others have played the place's last leave (2 s at most); then the
first generation's 0xE5 copies, the 0xE5 with the held relays and the 0xE8. A returning player gets no 0xE9 of its
own. A first join differs by its own 0xE9 after the load; a late join by the proposal the others get first. Nothing
comes between 0xE4 and 0xDA. So the session needs no state of its own for it.

`connect_to_match` returns at once when the match it is asked for is the one the options hold (R 0x21BEBC..0x21BED5:
the third argument against the match client's options +577B0h, which only the 0xE4's deserialize writes). So the
session's `Connect` is raised at 0x21C07C, where a connection really starts, not at the lobby's order.

## 3. The seam

### 3.1 In

T4 hands each whole message to the game's message function, which is `on_match_packet_received` 0x27A300 (R: the one
reference to its address is in the network client's constructor, 0x219C82). Its head stores the id and jumps through
the table 0x27A738 (R: the twenty entries, read from the bytes, are the cases named in section 2).

Rust takes the message at the site that is already there, `match_dispatch.message` (0x27A31F: ESI the client, EBX the
reader, EAX the id), and not one call earlier in the link's hand-over. Two reasons:

- The journal. A message handled must still leave by the common exit 0x27A6FC, which records it (R). The site gets a
  second exit there (`handled@0x27A6FC`, the reader's cursor at the message's end) beside `refused@0x27A72C`.
- The link is not the only caller. The engine's own transport calls the same function while it is the default (N
  match-link.md). And the game's own journal calls it when it plays a journal back (section 3.6).

The handler parses the message once into `Server<'msg>` and gives it to the machines. A family that is Rust's leaves by
`handled`; any other goes on into the game's own case. When the last family has moved, the function is replaced whole.

Hooks in this region become part of this one, none is added beside them:

| Today | Becomes |
|---|---|
| `match_dispatch.message`: patch 114's check (order 1), the faces' late joiner (order 2) | the parse is the check; the three srp 0xE4s are variants of `Server`; the faces read the typed proposal |
| `upload_request.case` (patch 211), NASM at 0x27A505 and 0x27AEA1 (patch 4) | the upload machine |
| `set_time.generation`, `match_ready.generation_reset`, `world_load.unpacked`, `world_load.raw` (patches 278, 87) | `Sync`'s `asked`; the check and the carried replay called directly |
| `unplayed.connect`, `.sign_off`, `.close_guard`, `.load_end`, `.ready_end` (patch 120; `.connect` is the lobby dress's too and stays for it) | the session's states before `InMatch` |
| The byte at 0x27CC53 (patch 3) | gone: the interval is read and handed in |
| The late join's NASM and C at 0x27A23D, 0x27A378, 0x27B517, 0x219E60 | step 7 |
| `match_start.built` (patch 499 holds the 0xDA until the level's textures are loaded) | stays; the end of its hold is the session's `LevelBuilt` |
| `world_load.loaded` (11 patches), `static_info.options_read` (13), `match_recovery.close` (13) | stay: they sit inside code that remains a native effect |

### 3.2 Out

The game's senders take a packet of the pool (+18h), write into it and queue it (+1Ch); T4 hooks the queueing. Rust
gives `Link::send` the id and the bytes directly: the link's own row of 512 bytes, no packet of the game. It sets the
match client's byte +4 as `enqueue` does, because the hash's test reads it.

T5's families are taken only on a connection the link runs. On the engine's own transport every family is the game's,
and a log line says so. This keeps the combinations to test at two.

### 3.3 Layers

- `net-protocol`: `message::{Server<'msg>, Client}`, the one parse and the one writer of each message. It takes
  `srp-validate`'s checks of a message in, so that `messages::check` is `parse(..).map(drop)`.
- `client-runtime::sync` (`no_std`, `#![forbid(unsafe_code)]`, no allocation after `new`): the machines.
- `patches/src/match_sync.rs` (safe): the hooks' handlers.
- `vostok/match_sync.rs`: the raw reads and the native effects of section 5, each a small `unsafe` with its reason.

### 3.4 The switch

`SKHID_MATCH_SYNC` names the families Rust takes (`time`, `hash`, `upload`, `relays`, `world`, `session`, or `all`),
read at each connect. A connection has one owner of each family from its connect to its end. A family becomes the
default with the commit that records a played match with it, as the link does; its name then leaves the switch and its
native code is trapped.

### 3.5 Who owns what

| Data | Owner | Until |
|---|---|---|
| The phase, the generations, the ping owed, the report timers, the upload | `sync::State`, kept beside the link by `vostok` | for good |
| +1F1C64h, +1F1C68h | written by the host from the session while a native reader is left (the dispatcher's cases, 0x27B59E, 0x27C006). Other native writers of +1F1C64h: the constructor (0x219BC0) and `network_client::unload` 0x27B4B0 (:= 0 at 0x27B53D, with the own place := FFh and the core := 0), which step 0's comparison has to expect | the step that retires the last reader |
| The own place, the roster's size, the world's time now, the clock | the game. Read at the boundary and handed in with the event | their parts are Rust |
| The world's bytes up and down | the two buffers of section 8 | for good |

### 3.6 Replays

Two unrelated things are called a replay (all R):

- **The game's own journal** (`-replay_journal`). The network client's constructor then builds
  `journaling::match_client` (0x219BB1, its constructor 0x2791F0, vtable 0xA083D8) in place of the live match client
  (0x219C45), and binds 0x27A300 into it the same way (0x219C81..0x219CC5). The journal's reader 0x279570 is one of
  the network world's hand-over functions; it reads the recorded messages and calls 0x27A300 for each, a run of them
  in one call, so the site 0x27A31F is passed for every replayed message. What the game sends is dropped in the
  client object (its connect 0x122350 and ports 0x2DED60 return at once, its enqueue 0x2791A0 only sets the byte +4).
  The handlers' tests for playback (0x27BEAE..0x27BFB0, 0x27C73A, 0x27A7D5, 0x27C201): the 0xE4's handler does not
  return until the match core exists, so the load and `on_match_ready` run inside it; an own 0xEA skips
  `discard_playing_order`; `close_current_match` ends the process; the statistics are not counted.
- **srp's replays** (`.sur` files, `-match_replay`). The game builds a `replay_network_client` (0x1EBF8C, vtable
  0x9FF344) that applies the records straight to the core. There is no `network_client` and no match client, and
  0x27A300 is never reached.

So T5 runs, in shadow or for real, only when the match client at nc+1F1C48h is the live class (vtable 0xA08864):
never in an srp replay, where the site is not reached, and not under the journal's playback, where there is no link,
the level is built inside the 0xE4 and a close ends the process.

## 4. The machines

Each is one enum and one function `(state, event) -> (state, actions)`, total over the events. A transition returns at
most 8 actions in a fixed array (the most is 0xE5's six); a test over every state and event holds the bound. The
function is pure. The host runs the actions after it returns, holding no borrow of the state, and gives an effect's
result back as an event. An effect that leads back into the game (a close, a connect) finds the state settled; an
action of a connection that is gone is dropped (`Epoch` is the connection's number, which the link counts).
`Generation` is one byte with the game's own comparison (R 0x27B5A9..0x27B5CD, 0x27C00C..0x27C02C), defined once in
`net-protocol`; the server's `match_msgs::Generation` becomes that one.

### 4.1 The session

```rust
pub enum Session {
    Idle,
    Greeting { link: Epoch },                       // 0xD8 is out
    Probing  { link: Epoch },                       // 0xE3 taken, 0xD9 out
    Loading  { link: Epoch, then: AfterLoad },      // 0xE4 taken, the game loads the level
    InMatch  { link: Epoch, sync: Sync },
    Ended    { why: End },
}
pub enum AfterLoad { Ready, Close(CloseReason) }
pub enum Sync {
    Ready,                                           // 0xDA is out; the generation is FFh by definition
    Timed     { asked: Generation },                 // a first 0xE5 taken; the world stands still
    Playing   { held: Generation, loaded: GameTime },
    Resyncing { held: Generation, asked: Generation },
}
```

Events: `Connect{link}` (the lobby's order), `Message{message, own, world_now}` (the parsed message, the own place and
the world's time as the game has them), `LevelBuilt` (the level is built and shown), `WorldLoaded{generation, time}`,
`WorldRefused{generation, why}`, `Leave` (the player's), `LinkClosed{why}`. `Ended` stands until the next `Connect`.

Actions: `SetPorts`, `Send(Client)`, `Flush`, `Upload(Which)`, `Effect(..)` (section 5), `Skip(why)` (counted; a log
line a second at most).

| Event | Idle | Greeting | Probing | Loading | Ready | Timed | Playing | Resyncing | Ended |
|---|---|---|---|---|---|---|---|---|---|
| `Connect` | Greeting | Greeting, new epoch | same | same | same | same | same | same | Greeting |
| 0xE3 | skip | Probing; `SetPorts` | skip | skip | skip | skip | skip | skip | skip |
| 0xE4 | skip | skip | Loading; load the level | skip | skip | skip | skip | skip | skip |
| srp's 0xE4s | skip | skip | to their patch | to their patch | to their patch | to their patch | to their patch | to their patch | skip |
| `LevelBuilt` | - | - | - | `Ready`: upload the first world, send 0xDA. `Close(r)`: Ended, close | - | - | - | - | - |
| 0xE5 newer than held | skip | skip | skip | skip (2) | Timed | Timed, `asked` the newer | Resyncing | Resyncing, `asked` the newer | skip |
| 0xE6, 0xE7 | skip | skip | skip | taken | taken | taken | taken | taken | skip |
| 0xE8 | skip | skip | skip | skip (2) | skip (1) | not older than `asked`: load | not older than `held`: load | not older than `asked`: load | skip |
| `WorldLoaded` | - | - | - | - | - | Playing; receipt | Playing; receipt | Playing; receipt | - |
| `WorldRefused` | - | - | - | - | - | same; receipt | same; receipt | same; receipt | - |
| 0xE9, 0xEA, relays | skip | skip | skip | skip | to the timeline | to the timeline | to the timeline | to the timeline | skip |
| 0xEA of the own place | skip | skip | skip | skip | Ended; tell the lobby, close (3) | same | same | same | skip |
| 0xF6 | skip | skip | skip | skip | `Upload` | `Upload` | `Upload` | `Upload` | skip |
| `Leave` | - | Ended; leave | Ended; leave | `then := Close` | Ended; send 0xE0, close (2) | same | same | same | - |
| `LinkClosed` | - | Ended; tell the lobby | same | `then := Close` | Ended; close | same | same | same | - |

A dash is an event the host cannot produce in that state; the function still answers it with `Skip`. The 0xE5's
actions: set the clock, send 0xDB, `Flush`, clear the history, set the world's time, restart the report timers.

Where this departs from sync_core.md 3.3, and why:

- No `Step` (Current, Behind, Postponed). That is the timeline's state, T6's; its pacing was declined on 2026-12-17.
- `Connecting` and `PortsKnown` are `Greeting` and `Probing`, the link's words: its greeting is the 0xE3. A message
  before the greeting is refused by the link and never reaches the session.
- No state carries the place or the clock. The own place is the game's (+1F1C44h) and the clock is the game's timer;
  a copy here would be a second owner. Both are handed in with the event.
- `Loading` carries what follows the load. Patch 120 keeps that today in a cell of its own: a close that comes while
  the level loads waits for the load's end.
- `Timed{first = true}` and `Resyncing` are already two variants, so the flag goes.
- `Resyncing` carries two generations. The original stores a generation only when it takes a world (R 0x27C040), so
  between a 0xE5 and its world it still holds the old one; patch 278 keeps the asked one beside it so that no world
  older than the newest 0xE5 loads. Both are fields here, and patch 278's cell and two hooks go.
- (1) A world in `Ready`, before any 0xE5: the original takes it onto a clock nobody set (N sync_core.md: "the server
  never does it"). Here it is skipped. A Difference (section 10).
- (2) A set time or a world while the level loads: the original's handlers take them in connection state 2 and need
  the match core, which is built only at the load's end. The server sends neither before 0xDA. Here they are skipped.
  A Difference.

### 4.2 The ping

```rust
pub enum Ping { Quiet, Owed { a: u16, b: u16, came: Millis } }
```

`Pinged{a, b, now}` gives `Owed` (a second ping replaces an unanswered one, as the original overwrites its fields: R
0x27B77C..0x27B7DD). `SendPass{now, clock}` on `Owed` gives `Quiet` and `Send(TimeReply{first: b, stamp: a + (now -
came), client_ms: clock as u16})` (R 0x27CE51..0x27CF26). A close gives `Quiet`. A 0xE5 does not touch it (R).

### 4.3 The reports

```rust
pub enum Reports { Off, On { hash: Due, alive: Due } }
pub enum Due { Now, At(GameTime) }
```

`Off` until the match has a core. A 0xE5 taken sets both to `Now` (R 0x27B74F, 0x27B755). A send pass: the hash is due
when `queued` or the force key holds and its time is reached; it is set to the next interval whether or not there is a
world to report (R 0x27CD74 before 0x27CD7A); with a world, `Send(Hash{time, number})`. The keep-alive goes every
second. The world and its number come from the timeline (`horizon()`, section 9): today the native item and its CRC.

### 4.4 The upload

```rust
pub enum Upload { Idle, Feeding { time: GameTime, count: ChunkCount, next: ChunkIx } }
```

`Ask(which)` on `Idle` gives the effect "write that world into the buffer"; its result `Written{time, len}` gives
`Feeding`, or `Nothing` (no such world) stays `Idle`. `Room{slots}` at every send pass hands over as many chunks as the
link has slots for, less the 16 kept for inputs, hashes and answers (patch 4's own reserve); after the last chunk,
`Idle`: the link holds the chunks from then on and sends them again itself. `Ask` on `Feeding` is dropped and counted
(an upload that does not come is asked for again by the server's next round: N match.md 15). `Closed` gives `Idle`.

### 4.5 What is not a machine

- **A world coming down.** The link hands on a whole message. Gate, unpack, check, the carried replay, load and receipt
  happen inside that one event; nothing of it outlives the message but its outcome, which is a session event.
- **Reconnect.** A new connection is `Connect` with a new epoch, from any state. Nothing of the old session is read.
- **Own inputs** (0xDC, 0xDD, 0xDE): the timeline sends them.

### 4.6 Error paths

| Path | State, event | To, and what is done |
|---|---|---|
| A message its state does not take | the table's "skip" | the same state; counted. As the original, which reads it to its end (R 0x27A36B, 0x27A3B2, 0x27A5AB) |
| A message the parse refuses | any | the same state; counted and logged. The rules are the validator's (`srp-validate` through `net-protocol`) |
| The options refused | Probing, 0xE4 | Probing; the receipt `OptionsRejected` |
| A world that does not unpack, or that the check refuses | Timed, Playing, Resyncing | the same state; the receipt `Rejected`. The server answers with the next generation (N `packet_recovery.rs`) |
| A world older than `asked` | Timed, Resyncing | the same state; no receipt (patch 278's rule) |
| The player leaves, or the link closes, while the level loads | Loading | `then := Close(reason)`; at `LevelBuilt`: Ended, the game's own close |
| The link closes (timeout, lost, by the server, kicked, a split message expired) | any other | Ended; the lobby told, `close_current_match(reason)` |
| The server ends the match for this game | InMatch, 0xEA of the own place | Ended; the lobby told, `close_current_match(3)` |
| An upload asked while one is fed | Feeding, `Ask` | Feeding; counted |
| A world to upload past the buffer | Idle, `Written` | the game stops with a report (section 8.4) |
| A connect while a session stands | any, `Connect` | Greeting with the new epoch; the old connection's actions are dropped |

## 5. What stays a native effect

Each is called from Rust as an action, through `vostok`. None is called from inside a transition.

| Effect | Native function | Needs | Until |
|---|---|---|---|
| Load the level for the options | `process_static_match_info` 0x27B880, entered as today | the 0xE4's reader | the options and the resources are Rust |
| Build the match | `on_match_ready` 0x27AA20 up to 0x27AE9A; its end (the generation, 0xDA) is Rust's `LevelBuilt` | the resources' callback | the same |
| Set, shift and read the clock | `set_time_in_ms` 0x1EE4A0 (EAX the game, the time on the stack); 0x1EE9E0 (ESI the timer game+52D8h, EDI the offset); 0x147110, 0x1EEA90 | the game | the clock is Rust |
| Empty the history | `game_world_core::clear` 0x2D0550 (EDI the core; 0, 1), then the world's time | the core | T6 |
| Load a world | `game_world_core::deserialize` 0x2D0B70 (the core, a reader `{begin, cursor, size}`, 1, 8), then the handler's own tail 0x27C116..0x27C1DB (view, camera, the HUD's line) | the unpacked bytes in one piece; the patches on `world_load.loaded` | the world is rows (section 8) |
| Write a world for the upload | `game_state_history_item::serialize` 0x324BE0 (stdcall: the item, a writer, the mask) of `event_horizon_history_item` 0x2D0B30 when `is_there_event_horizon_item` 0x2D1070; the first item `[core+2FC0h]` | the core; a buffer of 0xF000 | the same |
| A world's number | `game_state_history_item::hash` 0x325150 (EAX the item, the masks' list core+12280h) | the core | the same |
| Roster and inputs into the timeline | `enter_match` 0x2D1470, `leave_match` 0x2D18A0, `change_player_input` 0x1FAB50, `move_player_input` 0x27D2D0, `discard_player_input` 0x27D820, the kit's three 0x1FB730, 0x27DCD0, 0x27E200 | the core, a place, a resolved time | T6 |
| Close the match | `close_current_match` 0x27A790 (ECX the client, the reason): the lobby told, `on_finish_match` 0x1F96F0, the results 0x29AAF0 | the client | the lobby (T8) and the interface are Rust |
| The view after a leave | the client's vtable +4Ch, +5Ch, +64h (R 0x27C776..0x27C79D) | the client | the camera is Rust |
| The journal's record of a message | 0x279480, by leaving through 0x27A6FC | the reader | replays are Rust |

## 6. The order

One family at a time behind its name in the switch. Each step is played against a control: two games in one local
match, one with the family in Rust and one without, and the server compares what they report of every tick.

| Step | What moves | Needs | What proves it | Native code it retires |
|---|---|---|---|---|
| 0 | The parse and the machines in shadow: every message parsed, every transition computed, nothing acted on. After each native handler the session is compared with +1F1C64h, +1F1C68h and the world's frozen byte. Only with the live match client (section 3.6) | T4 | a played match with no `match_sync: shadow differs` line; a Unicorn check that every original handler's state change is the transition's | none |
| 1 `time` | 0xE6 and its 0xDB, 0xE7, 0xE1 | 0, the link | the server's round trips and clock corrections of the two games alike (its log); no keep-alive gap | `process_ping` 0x27B770, `process_clock_offset` 0x27B7F0, the stretch 0x27CE02..0x27CF28 |
| 2 `hash` | 0xDF: the timer and the decision. The number stays native | 1 | the server sees a report for the same ticks with the same numbers from both games; no "starved" line | the stretch 0x27CD3C..0x27CE02; patch 3's byte |
| 3 `upload` | 0xF6, the chunks, the first world at ready | 2 | `world-check` over the match's recorded uploads; an upload's tick and CRC equal to the control's report of that tick; the chunk count in the server's log | patch 4's NASM (304 lines) and its two jumps; patch 211's hook; the stock case 0x27A4F4..0x27A644 and `on_hash_mismatch` 0x325A60 (R: its one caller is 0x27A632) |
| 4 `relays` | 0xE9..0xF5: parsed, their times resolved, given to the timeline's native functions | 0 | a Unicorn check: for every recorded relay the same callee with the same arguments as the original handler; no disagreement between the two games over a match with late inputs (a held-up game) | 0x27C280, 0x27C340, 0x27C5F0, 0x27C690, 0x27C7B0, 0x27C8D0, 0x27C980, 0x27CA30, 0x27CB50, and their readers 0x318400, 0x318540, 0x318690 if nothing else calls them (not checked) |
| 5 `world` | 0xE5, the generations, 0xE8: gate, unpack, check, carried replay, load, receipt | 1, 4 | a first sync, a late join, a forced resync (the mismatch key) and a reconnect each end in the game's own "THE VERY FIRST SYNCHRONIZATION" or "FULL RESYNC" and the server's `Loaded` receipt for that generation; the two games agree after each | `process_set_time_request` 0x27B570, 0x27BFF0 up to 0x27C116; four sites of patches 87 and 278 |
| 6 `session` | 0xD8's flags, 0xE3, 0xE4's gate, 0xDA, the leave, the closes | 5 | a match from the lobby to the results; a kick, a timeout and a leave in each state before play (patch 120's cases), with the family in one game and then in the other | `process_ports` 0x27B830; 0x27AE9A..0x27AEBF; the leave 0x27A828..0x27A865; patch 120's five sites; then 0x27A300 whole with its table |
| 7 (a package of its own, after T5) | The late join's messages (its proposal and answers) from NASM and C | 6 | a private late join and a reconnect into a running match, against the control | `late_join_026g.asm` (1,217 lines), its two C files, four jumps |
| 8 | The world's format (section 8) | 3, 5, T4 the only transport, the state lane's switch | section 8.3 | the effects "load", "write" and "number" of section 5 |

Why this order: what the server can see alone comes first (1 to 3), so each is proven by its log; the hot path (4)
comes once the parse has run in shadow through whole matches; the lifecycle comes last because most other patches hang
on it. Speed is judged by instruction counts: `link_bench` grows the session, and gives instructions a relay, a frame's
mean, 99 % and worst (the frame a world arrives in). What a frame costs in time is measured in a game.

## 7. The first prototype

`crates/sync-core` and `client-patches/rust/netcode` (commit e0e44e199c, 2026-10-26) and the server's side (4dd498bcd0)
are a design of another protocol: one update a tick each way (C 0xE2, S 0xF7), the client steering its own clock.
T5 keeps today's messages, so that a game with it and a game without it play one match.

| Piece | Verdict |
|---|---|
| `time.rs` (`GameTime`, `Grid`, `TickLen`: the tick as one value of the match) | reusable: `net-protocol::time` has `GameTime` with a constant tick; the grid comes from here |
| The shape: `no_std`, one enum a machine, the game's memory read once by the glue (`netcode/game.rs`) | kept |
| `pacing.rs`, `confirm.rs`, `land.rs` | T6's and the server's; not T5 |
| `wire.rs` (0xE2, 0xF7), `clock.rs` (the client steers) | not reusable here: a protocol change, which needs every game on it |
| `netcode/machine.rs`: the new protocol turned back into stock messages for the native handlers | not reusable: T5 removes those handlers |
| 4dd498bcd0: the tick from the static info, on the server | reusable with `Grid`, when the tick's length changes |

## 8. The world's format changes once

The state lane's design is `world-rows-format.md` (branch `feat/theseus-match-state-parts`): a world on the wire
becomes its rows, packed as an LZ4 block; the number a game reports becomes a hash of the rows. T5's part of that
switch is the upload's header, the chunking, and the unpacking with its bounds.

### 8.1 Up

| | Before the switch | After |
|---|---|---|
| Who writes the world | the game: `serialize` 0x324BE0 | the state: a copy of its rows |
| Where the bytes live | `up`, one buffer of 0xF000 that the upload owns (patch 4 uses the thread's stack) | `up` (the world's bound) and `up_packed`; the state writes into the first and packs into the second, both lent by the upload |
| Who chunks | the upload: `{u32 time, u16 offset, u16 total}` and 480 bytes, in 0xE0 | the upload: `{u32 time, u8 index, u8 last}` and 480 bytes of the packed world, in a message id of its own, 0xE2 (a row of `net-protocol::table`, which both ends read) |
| How many | 53 the median, 65 the largest; 128 at most | 25 the median, 38 the largest (world-rows-format.md 5, 16 places); 128 at most |
| Who checks | the server: `srp-validate::world` | the server: unpack, the state's check, the number |

0xE0 with bytes means a chunk, a receipt or a report by its first bytes; after the switch a chunk has its id and 0xE0
with bytes is srp's reports alone. `last` is the index of the world's last chunk, the same in every chunk of it; every
chunk but the last is exactly 480 bytes, so the packed length is `last * 480` and the last chunk's own.

What the smaller world does to the send: the link sends 48 datagrams at once and one more a millisecond
([match-link.md](match-link.md)). Today's 53 to 65 chunks go over two send passes; 25 to 38 go in one.

### 8.2 Down

| | Before the switch | After |
|---|---|---|
| The message | 0xE8 `{generation, packed: 0 or 1, ..}`, whole from the link (127,755 bytes at most) | 0xE8 `{generation, form}`; `form` is a closed set: 2 is an LZ4 block of rows |
| Who unpacks | the game's LZMA2 (the object at nc+4Ch), called by Rust | Rust: the state lane's decoder |
| Where the bytes live | `down`, one buffer of 0xF000; the packed bytes stay in the link's mail | `down`, the world's bound; the packed bytes stay in the link's mail |
| Who checks | `srp-validate::world` (patch 87), on `down` | the state's check, on `down` |
| Who loads | the game: `deserialize` 0x2D0B70 reads `down` | the state: a copy of `down` into its rows |
| The replay a resync's world carries (patch 278) | after the world in `down`, fed before the load | the same: after the rows inside the block; `down`'s bound is the world's and the replay's |

The hash report does not change on the wire (0xDF `{tick, u32}`). Its number becomes the state's number of the
event-horizon world, which `horizon()` gives; the reports' machine is the same.

### 8.3 The two formats

A match has one format; no game and no server reads both. The session is given `WorldFormat` at `Connect` and says it
in 0xD8's flags (a new bit). Until the new format is played it is chosen by `SKHID_WORLD_FORMAT=rows`; the release that
ships it removes the old variant from the game.

- A server set for one format that gets a 0xD8 of the other closes that connection at once with the transport's kick
  and a log line, before any 0xE4.
- A world whose first word is not the game's format (rows begin with `format: u16`), or a `form` the game does not
  have, is refused by the parse and answered with the receipt `Rejected`.
- Players' games are kept off a server of another revision by the sign-in, which carries the revision, as at every
  release.
- 0xE2 cannot be sent by the engine's own transport (its table ends at 0xE1: N transport.md 4), so the link must be the
  only transport before the switch.

Proof of the switch on T5's side: every world a local match uploads in the new format passes the server's check and
the game's own; the corpus' worlds, written in the new format and chunked, come back the same rows with the same
number; a chunk lost, doubled or out of order gives the same world (the link's tests already make such lines).

### 8.4 Bounds

| Bound | Value | Then |
|---|---|---|
| A world unpacked, before | 0xF000 (patch 98) | down: refused, receipt `Rejected`. Up: the game stops with a report (as today, where the native writer asserts) |
| A world unpacked, after | the sum of its tables' bounds for 20 places: a constant the state lane gives. The largest seen is 59,736 at 16 places; 128 KiB is a working figure (GUESS) | the same |
| A world packed, up | 128 chunks, 61,440 bytes: 3.4 times the largest seen (17,837) | the game stops with a report |
| A world packed, down | the link's largest message, 127,755 bytes | the link refuses it (T4) |
| Work to unpack | each byte of `down` is written once, each packed byte read once; no allocation; the decoder stops before a write past the bound | refused before the check sees a byte |
| Uploads at once | one | the newer request is dropped and counted |
| Chunks handed to the link in a pass | the link's free slots less 16 | the rest goes at the next pass |
| Receipts and reports waiting | one of each kind | the newest replaces the one waiting (as today) |
| Actions of a transition | 8 | cannot happen: held by a test |

Memory: before, two buffers of 61,440 bytes; after, three (`up`, `up_packed`, `down`), some 320 KiB at the working
figure. They are reserved once at the first connect, outside the code arena, through `vostok`'s allocation owner, and
never freed.

### 8.5 Threads

T5 runs on the logic thread and shares nothing. Two pieces of work are large enough to ask the question: packing an
upload and unpacking with the check of a download. Both stay on the logic thread: a download comes at a sync, when the
game loads a world anyway, and what packing 60 KB costs is not counted yet. If it proves to be more than a few hundred
microseconds, the hand-off is one and large: the whole packed buffer goes to a worker and comes back as one event.

## 9. Not in T5, and what it leaves for them

- **T6, the timeline.** T5 gives it typed events with resolved times and takes two things back. The interface is one
  trait, which the native core implements through `vostok` today:
  `enter(place, time)`, `leave(place, time)`, `relay(place, time, input)`, `move_own(from, to)`, `discard_own(time)`,
  the kit's three, `clear(time)`, `load(&world) -> Loaded | Refused`, `horizon() -> Option<(GameTime, u32)>` and
  `write(which, &mut buffer) -> Written | Nothing`. Own inputs (0xDC, 0xDD, 0xDE) and `send_match_messages`' head stay
  the game's until T6 sends them.
- **T8, the lobby.** The order to connect (host, port, match, session) comes in as `Connect`; "left the match" goes
  out as an action, which the game's `discard_playing_order` carries out today.
- **The message statistics** (`register_message_in_stats` 0x27C1F0, R): it counts only when the console variable
  `net_stats_match_enabled` is set (the byte 0x1F1D9EA, 0 by default), and its one reader is
  `network_client::draw_match_stats` 0x27F780, drawn only with `-net_stats`, which nothing passes. Rust does not call
  it; it retires with step 4. Nothing changes for a player.
- **The per-tick protocol and a clock the game steers** (section 7): a change of protocol, in no package of the plan.
- **The options' parse and the level's load**: a native effect here; the interface's and the resources' parts.

## 10. Differences, on purpose

Each gets its row in the engine plan's Differences when its step is built.

| What | The original, or the patch shipped | This design |
|---|---|---|
| A world before any 0xE5 (`Ready`) | loaded onto the clock as it stands | skipped |
| A set time or a world before the level is built (`Loading`) | given to the handler, which needs the match core | skipped |
| A ping's answer and the keep-alive | not sent in a pass in which no own input went and no hash is due (R 0x27CD24..0x27CD36) | sent in the first pass after they are due |
| A 0xE5 of an older generation than the newest taken | taken: the clock is set again | skipped (after it was counted in real matches: section 11) |
| An upload the queue has no room for | patch 4: skipped whole | fed over the following passes |
| A second upload asked while one goes | patch 4: sent as well, if the pool has room | dropped and counted |
| Where a world is unpacked and written | the logic thread's stack | two buffers reserved at the first connect |

## 11. Decided (2027-01-02)

| Question | Decision |
|---|---|
| T5's families only on a connection the link runs | Yes. The link's played match is the gate for all of T5 |
| The chunk's own id, 0xE2 | Yes. srp's reports stay in 0xE0 as they are |
| Where the one parse lives | `net-protocol`, taking `srp-validate`'s message rules in, and the server uses that same definition: no second copy of a rule stays in `srp-validate` or `match_msgs`. The step that moves a family says which files lose their own parse |
| The unpacked world's bound after the switch | The state's constant, taken from `match-state` by name; no number of this design's |
| The late join's NASM and C (step 7) | A package of its own after T5 |
| A late copy of an older 0xE5 after a newer one | Skipped: a stale generation must not set the clock again. A Difference. Counted (below); step 0 still logs every such arrival |
| What is built when | Nothing of T5 before the link has carried a match. Then step 0 alone (shadow), over recordings where that is possible and in a headless match; its disagreements are reported before step 1. The three things not read (1 to 3 below, with the server's reconnect code) are read before step 0 |

The count of 0xE5s out of generation order, in the recorded matches of this machine (every datagram in and out of
each place, with the server's time: 220 live matches of revisions 107 to 110 and 149 local ones):

| | Live | Local |
|---|---|---|
| Connections with a set time | 463 | 156 |
| 0xE5 sent, generations | 1,938 in 761 | 369 in 172 |
| A newer generation after an older on one connection | 294 | 16 |
| The shortest time from the older's last 0xE5 to the newer's first | 43 ms (40 under 500 ms; the median 17 s) | 107 ms |
| An older 0xE5 acked, or answered by its 0xDB, after a newer one | 0 | 0 |
| The server sent out of generation order | 0 | 0 |

The server sends a copy only in the stage of the current generation and recalls none that is on its way, and the
game takes a unique message it has not seen whatever its age. So a stale arrival needs a line that delays a datagram
by more than that gap; none is seen in 310 successions. What the recordings cannot show: the arrival order when the
game's own datagrams were lost, and what the clock did. The original would set the clock and empty the history
again and answer with an echo the server no longer keeps.

## 12. Open

1. How a game comes back to the match it still holds: `connect_to_match` returns at once for the match its options
   name, and nothing read resets that field, yet live games have come back to the same match within seconds. To be
   read before step 6.
2. (Read: section 9, the message statistics. 0x27CF60 is the lobby's send of its queue every 500 ms, not a refresh of
   statistics.)
3. `on_connected_to_match` 0x219FF0: only its error branch was read.
4. (Decided and counted: section 11.)
5. The world's bound after the switch (a constant of the state lane), whether 128 chunks is the right bound of a
   packed upload at 20 places, and what packing and unpacking cost in instructions.
6. Whether srp's reports (receipts, client reports, the executable) get ids of their own at the switch, as the chunk
   does, so that 0xE0 means "leave" alone.
7. Where the one parse lives: `net-protocol` with `srp-validate`'s rules taken in (proposed), or `srp-validate` with
   the typed values taken in.
8. What `[game+5854h]` and `[nc+18h]` are compared for after a load (the HUD's "time was resynchronized" line): read
   only as far as the comparison.
9. Step 7's size: whether the late join's messages are T5's or a package of their own.
