# Direct paths: who learns whose address (options for the owner)

Status, 2026-12-11: options with their costs. Nothing is chosen and nothing is built for (b),
(c) or (d). The design the options plug into is [direct_paths.md](direct_paths.md); the protocol
is [peer_prediction.md](peer_prediction.md).

## The question

A direct path needs each game to send packets to the other. In the protocol as built the match
server introduces two games by telling each the other's public IP address and UDP port. Whoever
is introduced to a player can afterwards send that address anything, during the match and after
it, and can look up roughly where and with which provider the player is. The server's switch
for the whole feature is off by default so that no address is given out before this is decided.

What a direct path gains does not depend on the option: it is the difference between the pair's
server path (`uplink A + server + downlink B`) and the path the option gives them. What differs
is who gets that path, who learns what, and what we have to run.

```text
(a) and (b)                         (c)

 A -------- direct --------- B       A ---- relay in the region ---- B
 each knows the other's address      each knows only the relay's address
```

## (a) Direct between all players of a match

Every game with the option is introduced to every other one in its match.

- **Gain.** The most there is: the pair's own route, for every pair. Largest for two players of
  one far region; real also for two players of neighbouring far regions, whose direct route is
  much shorter than both trips to the server; none against a player near the server.
- **Address.** Every player of a match learns every other player's address, rivals included. A
  player who wants a rival's connection disturbed has what he needs after one match together.
  Nothing in the game can stop packets sent to a home address.
- **Reach.** Depends on both routers. Two home routers usually open a path to each other with
  the probes the protocol sends; a provider that puts many customers behind one address with
  per-destination mappings (common on mobile and on some home providers) refuses, and the pair
  stays on the server path. Not tried on real routers; the share that works is unknown until a
  field test.
- **What we run.** Nothing new: the match server's rendezvous.
- **Work.** None beyond the port.

## (b) Direct only by consent: both opted in, or only inside a squad or a clan

The same paths, between fewer pairs.

- **Both opted in** (a setting, off by default, with the plain text that other players who also
  turned it on will learn the address). The gain is (a)'s for the pairs where both did. The
  address goes only to players who accepted the same exposure. It does not stop a player who
  opts in for the purpose of learning addresses: consent limits who is exposed, not what can
  be done to them.
- **Squad or clan only.** The address goes only to people the player chose to play with. But
  squad mates are on the same team: a fresher picture of a team mate does little for a duel,
  where the picture that matters is the enemy's. Clan against clan would need both clans'
  consent and is (b1) again.
- **Reach, what we run.** As (a).
- **Work.** A setting and its text in the lobby; the match server's rule for whom it introduces
  (a field on the session, a squad or clan lookup the server already has).

## (c) Regional relays that we run

A small forwarder in a region. A game sends its signed inputs to the relay, the relay passes
them to the other game. Neither game learns the other's address; both know only the relay's,
as they know the server's.

**What it needs**

- **A process.** A UDP forwarder with a table `(match, roster place) -> endpoint`. It forwards a
  packet only between two endpoints registered for the same match, one packet out for one packet
  in of the same size, with a rate limit per sender (the game's own: 40 a second). It holds no
  account data and no key that can sign an input: the packet's HMAC is between the two games, so
  a relay cannot forge or change an input, only drop or delay it, like any router.
- **Its protocol.** In place of the peer's address an introduction carries the relay's address
  and a route token issued by the match server (a MAC under a key the match server shares with
  that relay, over the session, the match, the place and an expiry). The game registers at the
  relay with the token and repeats it as a keep-alive. The peer packet is the existing 76 bytes
  behind a small route header (match, recipient). An unregistered source, an unknown recipient
  or an expired token is dropped without an answer, so the relay cannot be used to reach or
  flood a third party.
- **How a game picks one.** The match server gives a game the relays' addresses; the game
  measures its round trip to each (the registration's answer echoes a time) and tells the
  server. For a pair the server picks the relay with the smallest sum of the two one-way times,
  and only if that sum beats the pair's server path by a margin; otherwise the pair gets no
  route and nothing changes for it.
- **Hosting.** One small virtual server per region served; the load is the forwarded packets
  (a full match of 16 games all on one relay is on the order of 5,000 packets of about 100
  bytes a second). Each one is a machine to pay for, update and watch, in a jurisdiction and
  with a provider that must be chosen.

**What it gives**

- **Same-region pairs.** Nearly (a)'s gain: the pair's path becomes two short trips to a relay
  in their region instead of two long trips to the server. It loses to (a) by the detour, which
  is small when the relay is in the region and large when the "region" is a continent.
- **Cross-region pairs.** Usually nothing: a relay does not shorten the distance between two
  far-apart players, and the server's place decides their path. A relay placed between two
  neighbouring far regions helps those pairs.
- **Reach.** Every game that can reach the match server can reach a relay the same way
  (outbound UDP). No dependence on the players' routers. This is the option's second advantage
  over (a) and (b).
- **Address.** Hidden from players. A relay does see the addresses of the players it serves; a
  relay that is broken into leaks those and can drop hints, and cannot touch a match.

**How it degrades**

- A relay down, unreachable or overloaded: hints stop, the pair is on the server path, the age
  rises again by the estimator's rule. No resync, no reconnect, nothing to restart.
- A relay under attack: the same, for its region only. The match server is not involved.
- A relay far from a player: the server does not pick it for his pairs.

**Work.** The relay process and its deployment; the route token and the choice in the match
server; registration and the route header in the game (the pair keys, the packet, the bounds
and everything of [direct_paths.md](direct_paths.md) stay as they are).

### The route relay we already run, as the first hint relay

Players whose provider cuts the direct route reach the servers through our route relay. Every
input of such a player already passes it twice on the server path:

```text
server path, both relayed:   A -> relay -> server -> relay -> B
a hint turned at the relay:  A -> relay -----------------> B
```

- **Gain.** For a pair of relayed players the hint skips both trips between the relay and the
  server and the server's gather: twice the relay-to-server one-way time plus about 10 ms, the
  same for every such pair wherever the two players are. It is less than a relay in the pair's
  own region gives, and it costs no new machine.
- **Who.** Only pairs in which both players use the relay route. A relayed player with a direct
  one gains nothing from it (the direct player's inputs do not pass the relay).
- **What it needs.** The relay today forwards every datagram to the server and holds no key
  and no account data. It would get a pair table `(match, place) <-> (match, place)` that the
  match server sends it over the authenticated tunnel between them (so still no key on the
  relay), and one rule: a hint packet from one registered flow of a pair is sent to the other
  flow instead of to the server. The game's side is the registration and route header of (c).
- **Degradation.** As (c): no hints. The game traffic the relay carries is not touched by the
  rule; the pair table is bounded by the flows the relay already holds.
- **Route.** By the rule of "One route per pair" below, the server decides it at the
  introduction: both players came by the same relay.

## (d) A mix

- **Relays for everyone, direct by consent.** Every player can get a relay route with no
  address given out; a pair that both opted in (or a squad) gets the direct route instead when
  its probes open. The best path for friends, the safe one for strangers. It costs both (b)'s
  and (c)'s work.
- **Direct by consent now, relays later.** (b) needs no hosting and can be field-tested by two
  players at once; (c) is added where the numbers show enough players in a region.
- **Relays only.** (c) alone: the simplest promise to players ("nobody learns your address").

## One route per pair, decided once

Whatever is chosen, a pair's hint route is one value (`none`, `direct`, or one named relay) that
the match server decides once, when it introduces the pair, from measurements taken before the
decision (each game's round trip to each relay; whether the pair's probes opened in the
rendezvous window). Every hint of the pair uses that route for the match. There is no trying one
route and then another, no switch on errors, no sending by two routes. If the route stops
delivering, the pair has no hints until the match ends or a resync introduces it again.

The server path is not one of the routes and not a fallback: it carries every input in every
case and decides the match. "Back to the server path" in these notes means "no hints".

## Side by side

| | (a) all direct | (b) consent / squad | (c) relays | (d) relays + consent |
|---|---|---|---|---|
| Who gets a short path | every pair whose routers allow | pairs that both opted in | every pair near a relay | (c), and the direct path for opted-in pairs whose probes open |
| Same-region gain | full | full, for those pairs | nearly full | full or nearly |
| Cross-region gain | where the direct route is shorter | the same, for those pairs | only between neighbouring regions with a relay | as (b) and (c) |
| A rival learns the address | yes, everyone's | only of those who opted in | no | only of those who opted in |
| Depends on players' routers | yes | yes | no | no for the relay path |
| We run | nothing new | nothing new | a machine per region | a machine per region |
| Extra work | none | setting, lobby text, server rule | relay, token, choice, game registration | both |
| If the pair's route fails | no hints (the server path, as today) | the same | the same | the same: the route is not changed mid-match |

In every option the server's copy of an input stays the truth and the match computes the same;
the option changes only which pairs see each other sooner.
