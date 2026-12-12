# Direct paths between players (0.26g): the design

Status, 2026-12-11: a design. The protocol and a first implementation exist as an experiment that
was never run in a match of two games ([peer_prediction.md](peer_prediction.md): the rendezvous,
the keys, the packet, the bounds and the review of the native path). This note says how a direct
input is used once other players are shown with an age per target, what "without waiting for the
server" then means, what can go wrong and which test covers it. Nothing here is released.

Each statement is marked CODE (read in the first implementation or in the game's and the server's
code), NOTE (taken from `peer_prediction.md`), or PROPOSED (decided here, not built).

## 1. The problem

An input travels player, match server, other players. Two players in the same region, both far
from the server, see each other after both of their trips to the server, although a packet
between them would take a fraction of that.

```text
today                        with a direct path

 A ----> server ----> B       A ----> server ----> B     (the truth, as today)
   uplink A  downlink B        \____________________/
                                   direct A to B          (a hint, earlier)
```

The lateness of A's input at B today is `uplink(A) + server + downlink(B)`. With a direct path it
is `direct(A, B)` for B's eyes, and still the server path for everything the match decides.

## 2. The rule in one paragraph

A direct input is a **hint**. It fills the sender's place in the receiving game's input timeline
early, for display only. The server's copy of the same input is the truth: when it arrives it
replaces the hint. A hint that the server's copy contradicts silences that sender for the rest of
the match in the receiving game, and the event is logged. No direct packet can change what a
match computes: the world every game hashes, uploads and records is built from the server's
copies alone.

## 3. How a hint is used

### 3.1 What travels directly

- Only a game's own grid inputs (the 50 ms input: movement keys, the view's rotation, the action
  bits), copied where the game serializes them for the server (NOTE). The same input still goes
  to the server at the same moment.
- Not inputs with a precise time (the fire button's exact millisecond): those go by the server
  only (NOTE). So a nearby player's movement and turn are seen early; his shots, tracers and
  their sound are seen as today.
- Not health, inventory, kit choices, ages, deaths, score or anything of the rules.
- PROPOSED for the first played version: the receiving game takes from a hint only the movement
  keys, posture (jump, crouch, sprint, lean) and the rotation, and takes every other action bit
  from the server's copy. The first implementation accepts most action bits (NOTE). The review
  of the native path did not establish that every item, physics and rule callback is safe when
  replayed from an input that is later taken back; narrowing the bits removes those callbacks
  from the speculative path instead of proving them. Bits can be let in one at a time later.

### 3.2 Where a hint lives

The first implementation (NOTE, CODE) keeps hints out of the game's input lists between frames:

1. Before the frame's display move the adapter puts the pending hints into the input lists.
2. The game simulates the frame from them, as it would after a late input.
3. Before anything else reads the lists the adapter takes the hints out again and marks the
   history from the oldest hint as to be recomputed.

Confirmed-input handling, the send pass, a disconnect and a core reset first restore the lists
(NOTE). A hint is therefore never present when the game takes a server input, picks the tick to
hash, uploads a world or is asked for one.

The game hashes and uploads only its oldest history item, 500 ms old (`match.md` sections 2.3
and 14). A hint is never that old (section 5), so there is a wide margin between the newest tick
a hint can touch and the tick whose content leaves the game. A long frame is the case that eats
this margin; it is in the risk table.

Known cost (CODE, estimated): while a sender has an unconfirmed hint the frame re-runs the ticks
from that hint to the present, every frame. With a server path of 100 ms that is about two
re-run ticks a frame for an active sender, several times today's load from the same sender's
inputs. It is to be measured in the first match of two games. If it is too much, the alternative
is a hint that stays in the list as a provisional entry and is adopted in place when the
server's copy matches (one re-run per input, and none at the confirmation). That form needs its
own review of everything that reads the lists between frames, and is not built.

### 3.3 The server's copy

When the server's copy of an input for time `T` of that sender arrives (CODE):

- A pending hint for `T` with the same content: the hint is dropped, the server's input is in the
  list, and the picture does not change.
- A pending hint for `T` with different content: a **contradiction**.
- No copy for `T` at all. A sender's inputs do not reach a game in time order: the server relays
  each input as it arrives, the match transport hands a message over when its datagram arrives,
  and a lost one comes again about 50 ms later (`transport.md` sections 3.3 and 4; the relay in
  the match server, CODE). So a later server input of the same sender proves nothing about `T`.
  The first implementation drops every hint older than an arriving server input (CODE); on a
  line that loses 1 % of its datagrams that takes back about 1 % of the hints one resend before
  their copy arrives, a step back and forward that today's game does not have. PROPOSED: a
  server input ends only the hint of its own time. A hint whose copy has still not come when no
  copy can come any more (the server stops resending a relay 500 ms after its tick) is
  **unconfirmed**: it was taken off the display at `K` (section 5), it is counted against its
  sender, and the sender is paused for a short time. A few unconfirmed hints in a match are
  honest (the server discards an input that reached it too late and tells only its owner); past
  a small number in a match the sender is silenced like after a contradiction.

A contradiction (CODE, except the last line):

- drops every hint of that sender and refuses his direct packets until the match ends or the game
  resyncs; a new introduction does not lift it;
- changes nothing in the world: the server's input is taken exactly as today, with today's
  rollback;
- is written to the game's log with the sender's roster place and the time;
- PROPOSED: is counted in the game's end-of-match summary to the server, so a sender whose hints
  are contradicted in many receivers shows up without anyone reading logs.

### 3.4 The age per pair

The confirmed view (draft PRs #3473, #3482, #3508, #3484) shows another player from the newest
place the world has confirmed for him, moved forward by an age, and tests a shot with the age of
the shooter for that target. As decided on 2026-12-11 the age belongs to the **pair** and is
**assigned by the server** from its own measurements of the two connections, the same in both
directions; no game declares an age into the lockstep. A game may report, outside the lockstep,
how late a peer's inputs reached it, and such a report may only **lower** the pair's age below
the server's baseline.

A direct path is the case for that report. PROPOSED:

- The game measures, per peer, the lateness of the inputs that arrived by the direct path (in
  its own clock, the world's newest time less the input's time), counted only for hints whose
  server copy then confirmed them.
- It reports that figure for the peer; the server lowers the pair's age toward
  `direct lateness + margin`, never below what both games of the pair reported, and never
  raises an age on a report.
- The adapter's own putting-in and taking-out of hints each frame is not an arrival.
- When a sender is silenced, paused or unreachable the game stops reporting for him and the
  pair's age returns to the server's baseline.
- A report cannot be used against the other player: a lower age tests a shot nearer to where
  the target really was, so understating the lateness only costs the reporter what he sees
  (bodies that step), and the server takes the larger of the pair's two reports.
- The clocks stay synchronous in this design; if they are ever steered apart, section 5's
  bounds have to be derived again.

The effect for a pair with a working direct path: each sees the other with an age near
`direct + margin` instead of the server's baseline for the pair.

## 4. What "without waiting for the server" means

For what a player **sees**: a nearby player's movement and turns reach the screen after the
direct delay. In the confirmed view his body is drawn from a newer confirmed place and moved
forward by less, so it is nearer to where he is and a change of course shows sooner. Shots,
hits, deaths, pickups and everything of the rules are seen as today.

For his **shots**: nothing is decided by a direct packet.

- He fires at once on his own screen, as today.
- Whether the shot hits is computed by every game from the shared world, once the server's
  copies of the inputs are in. Every game computes the same answer; the server's finality, the
  hashes and the kill are as today.
- With the confirmed view's hit rule the shot is tested with the pair's age. A
  smaller age puts the tested place nearer to the target's real place: a nearby target's dodge
  counts sooner, and what the shooter saw is what is tested, as for every other target.
- In the rare contradiction what he saw of that sender was a guess for at most one server-path
  lateness. A shot fired at it is tested at the confirmed place, so it can miss a body that
  looked hit. That is today's outcome for any late input. It can happen once per sender per
  match in one game, because the sender is silenced.

What is **still waited for**, by everyone: finality (500 ms), hashes, kills and score, every
player with whom there is no direct path, and every bot.

## 5. Bounds

| Bound | Value | Where |
|---|---|---|
| Packet | exactly 76 bytes, HMAC-SHA256 over every byte, per-pair key, sequence strictly rising | NOTE |
| Age of a hint at arrival | at most 150 ms older than the receiving game's clock | CODE |
| Ahead | at most 100 ms newer than the receiving game's clock | CODE |
| Floor | newer than the newest server input of that sender, and newer than the last resync | CODE |
| Pending hints per sender | 8 | CODE |
| Packets per sender | 40 a second, burst of 8; charged before any cryptography | CODE |
| Datagrams read per frame | 32, and 2 control packets | NOTE |
| Senders | the match's roster places, at most 20, each introduced by the match server | NOTE |
| Rotation | finite, magnitude under 1024 | NOTE |
| Native conditions | 50 ms grid, a retained history item before the hint, free pool nodes, history of 500 ms or more | NOTE |

**How long a pending hint is kept.** The first implementation drops a hint when it is 150 ms old
(CODE). That is shorter than the server path of the very pairs this is for: two players at a
150 ms round trip see each other's inputs by the server about 160 ms late (estimated: two
one-way trips, the server's gather and a frame), so the hint would
disappear before its confirmation and the body would step back and then forward again, which is
worse than today's one step. PROPOSED:

- the 150 ms stays as the bound **at arrival** (a direct packet older than that is no gain);
- a pending hint is then kept until the server's copy arrives, the server's stream passes it
  (section 3.3), or it is `K` old, with `K` at most the server's own reach for a delayed input
  plus a downlink and in any case under the native limit (history minus one tick, 450 ms);
- a hint that reaches `K` without its copy is taken off the display; what happens to its sender
  is section 3.3's rule for an unconfirmed hint.

**The server's own bound on delayed inputs** (`match.md` section 13, CODE). The server relays an
input at its tick only while every other game can still take it (under `500 - 75 - the largest
usual round trip` late), and otherwise discards it and tells only its owner. A discarded input
never gets a server copy, so its hint ends unconfirmed by the rule of section 3.3: the direct
path cannot make an input count that the server refused, and cannot make one count earlier or
later than the server's timeline says.

## 6. Late join, resync, bots, replays

- **Late join.** The server introduces only members that are simulating (CODE, server). A
  joining game has no direct paths until it plays; the others see it by the server until then.
  The world it is sent is another game's 500 ms old item, which no hint touches.
- **Resync.** A resync or reconnect gives the game a new instance; every key, pending hint and
  silencing of the old one is gone, the introductions start again, and hints not newer than the
  resync time are refused (NOTE). While a world loads nothing is projected.
- **Bots.** A bot is driven by the server and has no game. No introduction names a bot's place,
  so no packet for one has a key (CODE, server). Bots are seen as today.
- **Replays and recordings.** The server records the stream it relays. Direct packets are in no
  recording, and a replay reads no socket: it shows what the server's copies give, which is what
  every game's world held. A replay must not differ between a match played with the option on
  and the same inputs played with it off; this is one of the tests.
- **Spectators and the dead.** As any other receiver: hints are display only.

## 6a. Players who reach the server through the route relay

Some players reach the servers only through our route relay (`udp_transport::relay`,
`srp-relay`; the route is chosen once per run by the updater's check). Their datagrams arrive at
the match server from the relay, with a header in which the relay names the player's own
address and port as it saw them (CODE: `relay::Peer` is the client's own address and the route
it came by).

- **The rendezvous goes by the same route.** The game's direct-path socket talks to the host
  the game itself was given, which for such a player is the relay; the relay forwards any
  datagram of the match port, the hello included, and the server answers a peer by the route it
  came by (CODE, relay and server).
- **The server does know such a player's own endpoint**: the one the relay observed for the
  direct-path socket. It is the player's router's mapping toward the relay, where a direct
  player's is the mapping toward the server. Both are mappings toward a third host, so the same
  condition decides whether the pair's probes open: a router that keeps one mapping for all
  destinations. Nothing in the introduction is wrong for a relayed player.
- **What the port must do** (the first implementation predates the relay and takes a plain
  socket address): take the member's endpoint from the peer's own address, compare the hello's
  source with the member's game connection as peers (address and route), and send challenge and
  introduction by the peer's route. And keep the direct-path socket's flow at the relay alive:
  the relay forgets a flow that is silent for two minutes, so the hello has to be repeated
  inside that time or a later introduction cannot reach the game.
- **The direct packets themselves** go from player to player and touch neither the relay nor
  the server. Whether a provider that cuts flows to the server also cuts flows to another
  player's home address is not known; between two players of one country it is not expected. A
  path that is cut looks like a peer that stopped answering (section 7).
- The relay itself carries no direct packets and gets no new logic: it exists for players who
  cannot reach the server directly, and only for that.

## 7. Failure modes: always back to the server path

| What fails | What happens | Compared with today |
|---|---|---|
| One side lacks the option or the capability | no credentials, no introduction | the same |
| The server's switch is off | no credentials are issued, rendezvous datagrams are dropped | the same |
| Either player has switched address sharing off | the server does not introduce the pair | the same |
| A router refuses (no mapping, symmetric NAT) | the probes are never answered; the link never opens | the same |
| One direction works, the other does not | each direction is its own link; one side gets hints | better for one side |
| A direct packet is lost | no hint for that input; the server's copy arrives as today | the same for that input |
| The peer stops answering, or its address changes | packets from another endpoint are refused; hints stop; the reports stop and the pair's age returns to the server's baseline | the same from then on |
| The server's copy never comes | sections 3.3 and 5: off the display at `K`, counted, the sender paused, then silenced | one step of the body, as a late input today |
| The peer lies in a hint | section 3.3: one wrong picture, then silenced | as one late input, once per match |
| Rendezvous unavailable mid-match | existing links go on; no new ones | the same |
| Cryptography or socket unavailable on the PC | the option turns itself off for the session | the same |
| The frame cannot afford the re-run | PROPOSED: no projection in a frame that follows an over-budget one | the same in those frames |

"Never worse than today" has three conditions that the first implementation does not yet meet
and the port has to: the keeping rule of section 5, the frame budget of the last row, and the
rule for a hint without a copy of section 3.3.

## 8. Stability: every way this could split games or crash the engine

A split is two games computing different worlds. A crash is the native engine reading or
writing where it must not. "Unicorn" is the check of the compiled adapter against the stock
executable's code; "Wine" the socket and lifetime tests; "match" the local match of two or three
games with an artificial delay on the server path.

### 8.1 Splits

| # | Risk | Guard | Test |
|---|---|---|---|
| S1 | A hint stays in an input list | taken out every frame in reverse order; a removal that does not find its node traps | Unicorn: lists and pools equal before and after a projection; match: hashes equal to the same inputs replayed with the option off, no resync |
| S2 | A server input meets a hint of the same time and is skipped as a duplicate | the lists are restored before any server input is handled | Unicorn: the server's input at a hint's time, same and different content; match: a forced contradiction |
| S3 | A recomputation that is still owed reaches the hashed tick | a hint is at most `K` old, the hashed item 500 ms; restore before the game's own move | Unicorn: a long frame; match: a game stalled for half a second, hashes compared |
| S4 | A world is uploaded while hints are in | restore before the send pass; the upload is the 500 ms item | match: a third game joins late and passes the world check; a resync with the option on |
| S5 | A replayed tick does something a rollback does not take back (a count sent to the server, a rule's event) | narrowed action bits (section 3.1); the projection sends nothing | read: everything the send pass and the rules emit from a tick newer than the final one; match: the server's results equal with the option on and off |
| S6 | The lateness a game reports counts the adapter's own inserts as arrivals, or hints that were never confirmed | section 3.4: one sample per confirmed hint, at its arrival; the report is outside the lockstep and can only lower an age | unit test of the measurement; Unicorn: the arrival hook is not run for the adapter's inserts |
| S7 | Another patch on the input path takes a hint for a server input (validation, logging, the timeline) | the adapter's inserts are marked; each such hook skips them | one Unicorn case per hook on that path |
| S8 | A clock correction moves a hint across a bound | only acceptance changes; no hint is in the world | unit test at the bounds, with wrap-around |
| S9 | Two builds disagree on the packet | the capability names the protocol version; the key binds both sessions | session and login-server tests |
| S10 | A replay depends on direct packets | section 6 | replay of a match recorded with the option on: its hashes; the replay client opens no socket |
| S11 | A packet names a bot's or an absent place | no link without an introduction | match-server and parser tests |
| S12 | A hint from before a resync is used after it | new instance, new keys, the resync floor | Wine: resync and reconnect; match: a forced resync |

### 8.2 Crashes

| # | Risk | Guard | Test |
|---|---|---|---|
| C1 | Bytes from the network reach native code | exact size, MAC before any use, fields decoded to scalars, no packet index used as an index | parser tests with authenticated malformed packets; equivalence with the frozen reference |
| C2 | An action bit reaches a native defect | the allowed bits; bit 26 refused on send and receive (NOTE: an out-of-bounds read behind it) | Unicorn: the instruction sequence; parser: a signed packet with the bit |
| C3 | A rotation overflows native arithmetic | finite and under 1024; an existing input's time is never merged into | Unicorn |
| C4 | A timestamp makes native code rewrite the input's time | grid, age, ahead and horizon conditions before the call | Unicorn: the two native rewrite branches as counterexamples |
| C5 | A fixed pool is full and evicts a real node | free nodes checked before each insert | Unicorn: full pools |
| C6 | A removal without its node writes through null | reverse order; exact node and history required; otherwise a trap | Unicorn |
| C7 | The world is reset or destroyed while a projection, a socket call or a callback is in flight | reset and destructor tell the adapter first; captured scopes are refused afterwards | Wine: teardown inside the clock, RNG and send callbacks; match: death, respawn, match end, leaving mid-match, closing the game |
| C8 | A hook changes x87 or SSE state under the interrupted code | the entries save and restore the whole state | Unicorn: callbacks that clobber it |
| C9 | The simulation runs on another thread than the adapter assumes | thread-gated ownership; work is refused off the owning thread | Wine; to be read again against today's threading before the port is played |
| C10 | A system call fails (no provider, a socket error after an unreachable port) | every failure ends in "no direct path", never in a retry loop | Wine: a closed peer port, provider failure |
| C11 | A replayed action's callback is unsafe under an input that is taken back | narrowed action bits | match: long runs with scripted movement, deaths and respawns; this one only play discharges |
| C12 | The frame's extra work makes long frames, late inputs and resyncs | the frame budget of section 7 | match: re-run ticks and frame time with the option on and off |

### 8.3 What a local test cannot show

Real routers, Windows itself (the provider and socket calls run under Wine here), a real
connection's loss and jitter, and a full match's load. The first field test is two players on
two home connections with the option on, and it has to show: the link opening (or the refusal
and an undisturbed match), the lateness by the direct path against the server path, no more
resyncs than a match without the option, a cut of one side's connection mid-match and its
recovery, and the frame rate against a match without the option. With a player who reaches the
server through the route relay it also has to show whether his provider, which cuts flows to
the server, lets packets between two players' home connections through (section 6a).

## 9. What is not decided here

- The default of the player's switch "do not share my address". An introduction tells each
  game the other's public address; the switch and what was considered are in
  [direct_paths_addresses.md](direct_paths_addresses.md).
- Whether precise-time inputs (shots) ever travel directly.
- The provisional-entry form of section 3.2.
