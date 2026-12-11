# Direct paths: who learns whose address

Status, 2026-12-11: the owner's direction and what is still his to decide. Nothing of the
switch is built. The design this belongs to is [direct_paths.md](direct_paths.md); the protocol
is [peer_prediction.md](peer_prediction.md).

## The question

A direct path needs each game to send packets to the other. The match server introduces two
games by telling each the other's public IP address and UDP port. Whoever is introduced to a
player can afterwards send that address anything, during the match and after it, and can look
up roughly where and with which provider the player is. Nothing in the game can stop packets
sent to a home address.

## The direction: direct between the two games, with a switch per player

- The path is **direct**, game to game. The server path carries every input in every case and
  decides the match; the direct packets are hints ([direct_paths.md](direct_paths.md)).
- Each player has a switch, **"do not share my address"**. A pair gets a direct path only if
  **neither** player has switched sharing off.
- The server enforces it: the introduction is what gives an address away, so the match server
  does not introduce a pair in which either session has sharing off. A game with sharing off
  also opens no direct-path socket and sends no hello, so the server never learns an endpoint of
  its for this purpose.
- The server operator's switch for the whole feature stays, off by default, above the players'.

### The default (the owner's to decide)

Open. The owner, 2026-12-11: to be decided later, most likely on by default. The switch is not
built until it is.

Proposed: **sharing on by default, with the switch**, and a notice the first time.

- On by default is what makes the feature exist: a pair needs both players, so with an opt-in
  that 30 % take, 9 % of pairs get a path; the players it is for are few and spread out.
- Its cost is plain: a player who never opens the settings has his address given to the other
  players of his matches who also share. The notice and the switch are the answer to that, and
  it has to be said to him once, not only written in a settings page.
- Off by default (opt-in) costs nobody anything unasked and gives the feature to almost nobody.

### What the lobby must tell the player

Once, before the first match after the update, and as the setting's own description:

> **Direct connection to other players: on**
> Your game and other players' games send movement to each other directly, so players near you
> are shown with less delay. Players in your matches can learn your IP address this way.
> Turn it off in Settings to keep your address private: you will see other players as before.

Three things it must not leave out: that an address is shared, with whom (the players of his
matches who also share), and that turning it off costs nothing but the gain.

## What the switch does not solve

- **A rival who shares on purpose.** Consent limits who is exposed, not what can be done to
  them: a player who wants addresses keeps sharing on. The server can count introductions and
  who silences whom, not what happens to a home connection afterwards.
- **Routers.** A direct path opens only if both players' routers keep one mapping for all
  destinations. A provider that puts many customers behind one address with per-destination
  mappings (common on mobile and on some home providers) refuses, and the pair stays on the
  server path. Not tried on real routers; the share that works is unknown until a field test.
- **Players who reach the server through the route relay** are introduced like everyone else
  ([direct_paths.md](direct_paths.md) section 6a); whether their providers let packets between
  two home connections through is a question for the field test.

## One route per pair, decided once

A pair's hint route is one value, `none` or `direct`, that the match server decides once, when
it introduces the pair. Every hint of the pair uses it for the match. There is no second route
to try and no switch on errors: if the direct path stops delivering, the pair has no hints until
the match ends or a resync introduces it again. The server path is not a route and not a
fallback: "back to the server path" in these notes means "no hints".

## Considered, not planned

- **Direct between all players, no switch.** The same paths with everyone's address given to
  everyone; the switch costs little and answers the one objection.
- **Direct only inside a squad or a clan.** Team mates are not shot at: the picture that
  matters in a duel is the enemy's.
- **Relays that we run** (a forwarder in a region that passes the signed packets between that
  region's players and hides addresses; or the route relay turning hints around). They would
  hide addresses and not depend on routers, at the cost of machines to run and logic in the
  relay. The owner's decision: players speak to each other, and the route relay exists only for
  players who cannot reach the server directly.
