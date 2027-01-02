# The match connection in Rust (T4, patch 612)

The game's end of its connection to the match server is `client_runtime::link`
(`crates/client-runtime/src/link.rs`): sequencing, ACKs, deduplication, split messages, resends, the
keep-alive, the timeout and the ways a connection ends. The exe's match client calls it instead of
the engine's own transport. The wire is [transport.md](transport.md); its bytes are `net-protocol`'s,
which the servers read with too.

Status: see the newest entry of [RUST-CLIENT-WORK.md](../RUST-CLIENT-WORK.md).

## The boundary

| | |
|---|---|
| Cut line | `survarium::base_match_client` is an abstract class (vtable 0xA0839C, thirteen pure virtuals). A live match's implementation is `survarium::match_client` (vtable 0xA08864; one object, made by the network client's constructor at 0x219C45, `network_client+1F1C48h`); a replay has another (`vostok::journaling::match_client`). Its methods are wrappers around the engine's `vostok::network::match_client` inside it (+578B0h), which the lobby's link is too. The link takes the wrappers' calls, which are the match's alone |
| Functions the link stands in for, for this connection | `vostok::network::match_client::connect` 0x379090, `disconnect` 0x379230, `set_connection_ports` 0x379320, each for the match's engine client alone (the lobby's link calls the first two as well: "Who calls what is hooked" below); the match client's own `enqueue` 0x27A2A0, `send_queued_packets` 0x27A2C0, `is_connected` 0x279FF0, `is_disconnected` 0x27A020, `last_receive_time_in_ms` 0x27A060. Below them, unused for the match: `match_client_impl` (0x385910 on), `udp_match_client` and `udp_match_connection` (0x3F1C90 to 0x3FF800) |
| Stays native | `new_packet` 0x279FE0 and the game's message writers (a message is built in a packet of the game's pool of 256); the handlers (`network_client::on_match_packet_received` 0x27A300 and below, `on_connected_to_match` 0x219FF0, `on_match_disconnected` 0x21BE50), called through the boost functions the game set (+28h, +8, +68h of the engine client); `stats` 0x27A040; `set_players_count` 0x27A2E0 (the link reads the byte it writes) |
| Reads and writes of the game's memory | Reads: a packet's bytes (+29Ch, +2A4h), lifetime (+88h), resend time (+8Ch), its "may be joined" flag (+98h bit 6); the mask size (`match_client+23CE80h`). Writes: the match client's queued byte (+4) and send time (+8), as the wrappers do; the connected function (+8 of the engine client, a copy of the caller's, as `connect` makes it). Packets go back to their pool by the engine's own two functions (0x278DE0, 0x279D40) |
| Our hooks inside | One: `match_client.connect` at 0x27A1B0 (voice, and the lobby's looks). It is the wrapper's start and still runs: the link hooks the call the wrapper makes |
| Effects, in order | At the greeting (the server's 0xE3): the connected function with (0, 0, 0, 80h), then the message. A message before the greeting: the connected function with (0, 0, 0, 81h), and the message is dropped (`match_client_impl::on_packet_received` 0x385D50). A message: the message function with its id and a reader over its payload. A close not by the game's leave: the disconnect function with the engine's reason (0 timeout, 1 lost, 2 the server left, 4 closed by the server at once). All on the logic thread, from `network_world::dispatch_callbacks` (0x110E10), where the engine's own come from |
| Not unreachable yet | The engine's transport stays whole: the lobby's link runs on it, and every connection without `SKHID_MATCH_LINK=rust` too. Nothing is trapped by this part |

The hooks are eleven lohooks (`rust/patches/src/match_link.toml`); each leaves by the function's own
`ret` when the link answered and runs the game's own code otherwise.

### Who calls what is hooked

Every caller of each hooked function (direct calls and table slots, from the exe's references), and what the hook
does for a caller that is not the match's. The first game with the link showed why this table has to be whole: the
lobby's link calls the engine's `connect` and `disconnect` too, and the link took the lobby's connection.

| Site | In | Callers | A caller that is not the match's |
|---|---|---|---|
| `match_link.connecting` 0x27A1D8 | `survarium::match_client::connect` 0x27A1B0 | the match client's vtable 0xA08864 +4 alone. The table is written by one constructor (0x27A070), which one place calls: the network client's constructor (0x219C45). One object | none. The site records which engine client is the match's (the one inside the game's match client, +578B0h) |
| `match_link.connect` 0x379090 | `vostok::network::match_client::connect` | 0x27A247 (the game's match client) and 0x26F886 (the lobby's link) | the lobby's engine client is not the one recorded: the game's own code runs, and nothing of the match's connection is touched |
| `match_link.disconnect` 0x379230 | `vostok::network::match_client::disconnect` | 0x27A267 (the game's match client) and 0x26F94E (the lobby's link) | the same: the game's own code |
| `match_link.ports` 0x379320 | `vostok::network::match_client::set_connection_ports` | 0x27A28B (the game's match client) alone | none |
| `match_link.enqueue` 0x27A2A0, `.flush` 0x27A2C0, `.is_connected` 0x279FF0, `.is_disconnected` 0x27A020, `.last_received` 0x27A060 | the game's match client's own methods | the vtable 0xA08864 alone (+1Ch, +20h, +24h, +28h, +30h); no direct call | none: the lobby's link has no such object, and a replay's match client is another class with its own functions |
| `match_link.dispatch` 0x110E18 | `network_world::dispatch_callbacks` 0x110E10 | the network world's table (0x9EA93C) alone | not a connection's function: the logic thread's turn. The link's work is done when a connection is the link's, and the engine's own hand-over (the lobby's messages among it) always runs |
| `match_link.network_tick` 0x110B80 | `network_world::tick` | the network world's table (0x9EA934) alone | the same, on the network thread |

The hooks' check (`check_match_link_026g.py`) drives the lobby's connect and disconnect as well, before a match
and while a match is on the link.

## The crate

Sans-IO: `Link::{connect, send, set_ports, leave, abandon, receive, flush}` and a `Host` that is asked
to send a datagram, to take a message, and told a slot is free. The module's head says what the data
is and what the layout follows from. In short:

- a message out is a slot below 256 (the game's pool has as many packets); its bytes are a row of 512
  in one block, what a flush reads are columns, who waits are two sets of four words, the order is a
  list through two byte columns, and which slots went in which datagram is a row of four words a
  sequence number: an ACK frees its messages without a search;
- a datagram in is parsed where it lies; only the parts of a split message are copied, once, into one
  of four assemblies of 127,755 bytes;
- nothing is allocated after `Link::new`; the link is some 660 KiB in all.

States: `Closed(why)`, `Greeting`, `Open`, `Leaving`, `Confirming { since }`, and one function
`State::after(Event)`.

Bounds and what happens at each:

| Bound | Then |
|---|---|
| 256 messages waiting to go or for their ACK | The link closes as lost at the next send of the queue (the game's own rule at 256 unacked; and the game's next packet would be one more than its pool has) |
| 127 datagrams past the newest acked | Nothing goes, not a keep-alive either, until an ACK comes (as the original) |
| 48 datagrams at once, one more a millisecond | The rest of the queue goes at the next send of the queue (a frame later) |
| Four split messages under way | The one furthest behind is dropped and counted; its sender has to send it again whole |
| A split message's parts | 255 of 501 bytes; a part past the first part's count, or of another id than the message began with, is refused and counted |
| The mail (what came, until the game takes it): 256 KiB | Nothing is taken from the ring while a datagram's worth does not fit; what waits there waits |
| 128 datagrams in each ring between the threads | Up: the datagram is lost, and what was in it goes again. Down: the rest waits in the socket |
| Five seconds without a datagram | An open link closes (timeout); a link that is leaving gives the server up |

## What it costs

In instructions, which do not move with the machine's load (`cargo run --release -p client-runtime --example
link_bench`: a full match's traffic against the server's transport, a frame at a time as the exe's host drives
the link; the host's build, x86-64). A frame's mean is 3,861 with the server as it is (70 datagrams a second in)
and 5,865 with a server that sends every message by itself (222 a second); 99 % of frames stay under 7,338 and
10,560; the worst, 43,418, is the frame a world's parts arrive in. A datagram taken is 2,656 and 1,364 on
average, a message queued 132. The socket's calls are beside that, and what a frame costs in time is measured
in a game.

## Threads

- The logic thread owns the link and the mail. It takes the datagrams and sends inside the game's own two calls:
  the engine's hand-over of what came (`match_link.dispatch`), which runs every turn of the thread's loop, about one
  a millisecond while it waits for the renderer (`Sleep(1)`, 0x1A55D); and the send of the queue
  (`match_link.flush`), which the game calls only when a message waits or 100 ms passed (0x27CF2E), some 20 times a
  second: the pace of its hash and its inputs, not of its frames.
- The network thread owns the socket, from the order that hands it over to the one that has it closed: every call of
  the system's on it is made there, as the engine's own transport makes them. It turns about once a millisecond.
- Between them are two rings of 128 datagrams, one each way (`client_runtime::link::ring`): orders (this socket, this
  datagram, close) and what came. An entry is filled and read where it lies, so a datagram of the server's is not
  copied between the socket's call and the link's parse; the two counters and each entry have cache lines of their own.
  Neither thread waits for the other. A full ring of orders loses the datagram, as the line might; a full ring of what
  came leaves the rest in the socket (128 KB).
- When the logic thread's last turn is 300 ms old (a game that loads or hangs; the original's own bound,
  `send_heart_beat` 0x3798F4), the network thread sends the connection's last datagram again. To the server it is a
  double, which it drops, and a sign of life.
- What is late by that: during a stall the server's datagrams wait in the ring and are acked when the game is back,
  where the original's network thread acked them within 300 ms. The server sends at most 100 datagrams past the newest
  acked one and then a keep-alive a second, so the ring and the socket hold a stall of minutes.

Why the socket is not the logic thread's (it was, at first): a played match at a machine's load of 50 spent 2,119 us
on the socket's calls for each send of the queue and 3,207 us more on looks that found nothing, where the link's own
work was 27 us. Under Wine a call on a socket is a round trip to the wineserver.

## What differs from the game's own transport

Networking's class in [the engine plan](../PLAN-RUST-ENGINE.md) is "free": the link is written anew.
What it takes from the server is the same to the message (see the proof). On purpose otherwise, each
with its row in the plan's Differences:

| What | The original | The link |
|---|---|---|
| Order of a flush's messages | Sorted by size, the largest first | As they were sent |
| Which ACK frees a message | One of the last eight datagrams it went in | Any datagram it went in, while the message is still the slot's |
| How many datagrams go at once | Up to 127 in one flush (a world's upload) | 48, then one a millisecond, as the server paces its own: a copy of a datagram that comes 129 or more numbers late is taken for a new one by the server's reader |
| How many ACK bytes a datagram carries | By an estimate the original keeps of what the server has | Back to the newest of the server's datagrams the server is known to know of (an ACK of ours that named it and all before it was itself acked) |
| ACKs while the logic thread is away | Sent by the network thread | Late until it is back (above) |
| A server that never confirms a leave | 0xFA whenever something comes from it, without end | Given up five seconds after its last datagram |
| The link's statistics (`udp_match_stats`) | Counted by the transport | Not counted: the object is there, its transport's numbers stay 0 |

## The switch

The engine's own transport is the default until the link has carried a played match.
`SKHID_MATCH_LINK=rust` in the game's environment gives a connection to the link (when its socket
opens); it is read at each connect. One connection has one owner from its connect to its end.
