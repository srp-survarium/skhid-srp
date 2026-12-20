# The shooting range: the server side (0.26g)

**Status: built, tested (unit, lobby and end-to-end tests) and played in local games, online and in
the offline mode (2026-12-19); live since revision 109 (2026-12-19).** The game side (the
link hook, the updater's `range` verb, the local host `srp_offline range`, the lobby movie's entry and sandbox) is in
their own pieces; the match itself (the kind `MatchKind::ShootingRange`, the stations, the targets' driver) is
`match-server`'s `range_targets.rs` and `registry.rs`.

A player tests a gun, owned or not, with any attachments that fit, on the 0.69d range against eight targets that stand,
crouch and walk and never fire. The match runs on the player's own PC: the real server makes no match, pays nothing and
records nothing. Offline mode makes the match in its own match server.

## 1. The ask

The game's player search, `4E 06` (Flash `find_players`, as a private room's create in one request, `lobby.md`
2.16.3). ASCII, at most 255 bytes, every field a decimal number, 0 "none"
(`survarium::v026g::lobby::range::RangeAsk`):

    SR1;<weapon dict>;<owned item>                                                  the account's own weapon, as it is
    SR1;<weapon dict>;<owned item>;<scope>;<muzzle>;<grip>;<second sight>;<side>;<ammo>;<parts>

- `<parts>`: part dict ids joined by `,`, each once, at most seven; may be empty. `<side>`: 0 or 1, and 0 when there
  is no second sight. `<ammo>` 0: the gun's usual round.
- A text starting `SR1;` is never a player search and gets no search list. The ask is not answered by itself.

## 2. The answers

The movie polls `3B 00 <2 085 000 000> 01` once a second; each poll gets one `91` row at that start
(`lobby::range::range_answer`): `R1;none`, `R1;prepare`, `R1;starting` or `R1;no;<code>`. Only the asker's own
session's answer is ever sent.

| code | meaning |
|---|---|
| 2 | the ask is none: a weapon neither offered by the shop nor owned, an item that is not the account's or not of that weapon, a module that does not exist, is not of its kind for the gun or does not fit beside the others, a side with no second sight, a part the gun's set does not take or a selection the game's rules refuse, more rolls and parts than the gun's eight places, an ammunition the gun does not fire |
| 3 | busy: in a match or sent to one, waiting, in a room, in a clan team, in a squad with others, or at the range already |
| 4 | the game's patch revision is unknown or under the range's least (below) |
| 5 | the updater said the local host did not start |
| 6 | the server's game data has no range map |
| 7 | the setup not fetched within 60 s, or no "ready" within 200 s |
| 8 | the range is switched off (`SRP_SHOOTING_RANGE=off`), or the server has no token desk |

The checks run in that order: 8, 6, 4, 3, then the ask itself (2).

The poll's start is apart from every other reserved start: past the rooms' (which end at 2 079 999 999) and before
the presets' (from 2 090 000 000), so below the quick keys' span (`lobby::presets::QUICK_KEYS_BASE`, 2 098 000 000 to
2 120 588 607) too.

## 3. The player's profile

`lobby_server::v026g::range` (`tested_gun`, `range_profile`), made of a **copy** of the account, which is never written:

- the active kit as it is: its armour, pockets, skills and quick keys;
- the tested gun as weapon 1, as many rounds of its ammunition in weapon 1's ammo slot as the kit's ammo bags take; no
  weapon 2 and no other ammunition;
- the kit is the profile's first and only loaded kit; the others go empty and not loaded, as Arms Race's do;
- an **owned** gun keeps its camouflage, decals and rolled modifications; in the short form also its modules and parts;
- in the long form an **owned** gun's modules and parts are the ask's, but each one it holds in the same slot keeps
  its own record and item id (an optic's chosen reticle belongs to its item), a second sight with the asked side; the
  others' records are new;
- a **shop** gun is stock: no rolled modification; its modules and parts are the ask's, their records' item ids new
  ones that are no item of the account's;
- the usual round: the one a kit wearing the owned gun loads for it, else the lowest-level round the gun fires;
- **the gun is never changed for the kit's weight.** A kit too heavy with it is relieved on its armour as Arms Race and
  Roulette relieve theirs (`roulette::reliefs`): its pieces, the heaviest first, each given the weight relief where its
  type takes it and it has a free place of its three rolls, then each the carry relief, until the kit is carried. A
  piece with three rolls already gets none;
- a kit the match would not load (a covered slot, a pocket type twice) is refused (code 2);
- no mode notice is shown: the range counts no match of a mode.

## 4. The setup

`session::v026g::range_setup::RangeSetup` with `encode` and `decode`: a version byte (1), the match id, the match
session, the range map's id and the player's whole match profile. The targets are not in it. A setup is at most
65 536 bytes; `decode` refuses another version, a field cut short, bytes left over, a kit slot naming no item, and
values that are none (a team other than 0 or 1, a face past every list, a quick-key code that is no order).

- The match id is fresh: random, never 0, its top bit clear (a static info's id has it set), never one of the lobby's
  own matches.
- The match session is the session the game signs its match connection with (`0xD8`): the lobby session's.

## 5. The range match

`lobby_server::v026g::range_match(setup, account_id)`: the lobby's `MatchSetup` of kind `ShootingRange` on the setup's
map; the player at place 0 on team 0 with the setup's session; the eight targets on team 1, driven by the match server,
named `Target 1` to `Target 8` with no clan tag. Its pool is the growing-roster dialect: every game the range admits
speaks it.

The targets wear what Player vs Bots' bots would wear against a player of the tested gun's level:

- **The tier** (`shooting_range::target_equipment`): `BotTier::of_gear` of the tested gun's gear level, the gun
  alone (`shooting_range::tested_gun_level`: the client's rule for a kit's level, `bot_skills::held_gear_level`, over
  that one item in weapon 1's slot: its `match_making_level` times the slot's weight, rounded). The player's armour,
  pockets and round do not count, nor the gun's modules and parts. The gun is weapon 1 of the setup's profile
  (`shooting_range::tested_gun`; the setup holds the tested gun there and no weapon 2), the owned gun or the sandbox
  build alike; a setup without one makes no range match. The rusher's kit and the mask are the lobby's defaults
  (`RusherKits::owners`), as the local host has no lobby settings.
- **The outfit** (`shooting_range::target_profile`): target `n` plays the role Player vs Bots gives a team's `n`-th
  bot (`BotRole::nth`, `loadouts::bot_roles`): flanker, rusher, support, camper, flanker, rusher, support, flanker.
  It wears that bot's first kit of the tier (`loadouts::bot_kits`: armour with its upgrades and mask, the role's gun
  and round) without its pockets (no medicine, grenade, smoke, trap or radio), and that bot's skills
  (`bot_skills::bot_modifiers`), which change the damage it takes. A role goes with the target's place, not with a
  station: a target takes the station nearest to where it spawns, and the game picks its respawn point.
- **Still targets.** The driver is the range's (`range_targets`) for every place of a range match, whatever its
  profile; the fighting bots' code reads no range profile (`driven::Walkers::new` is none for the range, the registry
  rebuilds no range target's pockets, `Equipment::FactionWars` is Faction Wars' only). `servers/srp`'s `match_setup` moves it over to the match server's own `MatchSetup`, as the
lobby's match host does; the offline lobby makes it through its match host, the local host through its registry. Both
make the same match.

## 6. Online: the real server

1. The ask is checked and the profile made; the setup is kept under a token (`session::v026g::range_desk`): 128 bits
   from the system's generator, 32 lower-case hex digits, one a session, 230 s of life at most, in memory only. The
   answer is `prepare`.
2. Just before the first `prepare`, the game is sent `9E` with show off and the text `range <token>`, once. The
   packet log redacts every `9E`, as for a replay's link.
3. The web page (below) serves the setup once and takes the updater's `ready` or `failed`.
4. On `ready` with its port, the lobby sends `85` "match found" and, once that is acked, `82` with host `127.0.0.1`,
   that port, the setup's match id, team 0 and the session. The answer is `starting`. The token is withdrawn.
5. `failed`: `R1;no;5`. The setup not fetched within 60 s (no updater started), or nothing said within 200 s:
   `R1;no;7`. Each withdraws the token.

The waits, each shorter than the next, so that the player gets the first one's word: the updater's for its host's
`ready` 180 s (`READY_WAIT_MS`; then `failed`), the lobby's 200 s from the ask (`range::PREPARE_WAIT`), the movie's
polling 210 s (`RangeLaunch.POLLS`), the token's life 230 s (`range_desk::TOKEN_LIFE`). They are this long for the
first start after an update, which makes the game data (8a); a later one takes seconds. The player can close the
movie's box at any time.

The real server makes **no match**, settles nothing and records nothing for the range.

### The mark "at the range"

It belongs to the **session**, not the link (`range::Range`, by session id):

- While the host is prepared or the player is at the range, it is busy as a player in a match: a room cannot take it
  (`rooms`' fit and free checks), it cannot start a match against bots (`pvb_fit`), its Play, clan Play, room create
  and squad requests start nothing, a squad invite to it is not sent, and its friends see it "in game".
- Its lobby link has the match link timeout (120 s); a link that goes silent keeps the session as a match does, and
  the session's wait starts when the mark ends.
- A new lobby link of the same session keeps it.
- It ends with the leave (`31`, answered as any leave: `85` state 0, no `97`), with the session's end (a sign-out, a
  new session of the account, an ended wait), or 10 minutes after "ready" while the session has no lobby link.

## 7. The web page

`web-server/src/range.rs`. Only a `GET` whose target, exactly as sent, is one of these is looked up:

| target | answer |
|---|---|
| `/range/<token>` | `200`, `application/octet-stream`, the setup's bytes, once |
| `/range/<token>/ready?port=<1-65535>` | `200` once, after the setup was served |
| `/range/<token>/failed?code=<1-255>` | `200` once, after the setup was served |

Everything else under `/range` gets the replays' one "not found" (64 bytes) and counts as a failed lookup of its
address, with `/replays/`'s: 30 in a minute, then `429` for a minute. Nothing is read from a disk; a log line shows a
token's first six hex digits only.

## 8. Offline

The offline server (`srp_offline`) is the lobby and the match server in one program: the same ask and checks, then the
lobby makes the match with `range_match` in its own match server (its account is the player's), answers `starting` and
sends `85` / `82` as for any match. No link, no token, no `prepare`. The match's end reaches the lobby with no result
(`Settler::match_ended`): the player is back in the lobby, nothing is settled, nothing goes into the offline journal.

## 8a. The local host: `srp_offline range`

    srp_offline.exe range --setup <file> --game <folder>

What the updater starts once it has the setup (`servers/srp`: `offline::range`, `range_host`):

1. Reads the setup file and deletes it (a file that cannot be deleted is a warning of the log); a setup `decode` refuses
   stops it.
2. `offline::range_game_data` opens the prepared server data. On subsequent online launches
   the updater starts `srp_offline.exe prepare-range` after the game process is running. This
   happens only for an installation with `offline/made-of-game-data.txt`. Replay playback and
   the OFFLINE button skip this extra process. Preparation runs at below-normal priority and
   needs no profile, login credentials, setup, network port or account lock.
   - `serve`, `prepare-range` and `range` use the same `Archives::in_place` operation. The
     ordered archive names, sizes and modification times must match `made-of-game-data.txt`.
     Older offline-only installs can use `made-of.txt` until the first separate data build.
     Only `serve` writes that second file after building the bots' maps.
   - Concurrent builders share `server-game-data.lock`. Each rechecks the archives after
     acquiring the lock. A mount change during the build stops publication. The host writes
     the data through a temporary file between invalidating and replacing its receipt.
     A range opened during preparation waits only for the remaining work.
   - The data contains each archive's SHA-256. An updater record for the same size, last-write
     time, volume and file index takes precedence. The host records its own full reads in
     `offline/archive-reads.txt` using the updater's same identity check and seven-day expiry.
     Reuse preserves the original read time. An unknown, changed or expired archive is read
     in full. Without a usable file identity the ordinary builder reads it as well.
     The updater continues to check files against the server's published list independently.
   - A first build still reads the inputs for the server tables, clip lengths and match file
     checks. An unchanged launch reuses the whole result. `prepare-range --game <folder>`
     runs just the data step for a local test that bypasses PLAY.
   - On 2026-12-20 the Windows build under Wine took 26.17 s to add one lobby movie
     patch to a prepared test folder. It needed one full archive read. Starting with
     the same 20 archives and no receipts took 67.29 s and 20 full reads. Both outputs
     were 53,611,560 bytes with the same SHA-256. An immediate repeat took 0.52 s.
     The installed 19-archive test setup reused its result in 0.42 s. These are elapsed
     times for the preparation command, excluding host startup and map loading.
     Machine load and the updater's existing records affect these timings.
   - The previous local run needed 34.04 s from the lobby accepting weapon 106 to
     its host reporting ready. With data prepared ahead of time, match `0x01e63ba3`
     needed 4.86 s for that interval (09:35:53.119 to 09:35:57.981 UTC).
     The game connected at 09:35:58 and finished loading at 09:36:19. The map
     still loads after preparation. The next prepared host needed 7.79 s. Adding the
     weapon measurement patch later took 11.53 s with one full archive read and a
     second preparation took 0.21 s without rereading an archive in full.
3. One match, made with `range_match` and `match_setup` as the offline lobby's, in a match registry of its own,
   **under the setup's match id** (`MatchRegistry::create_growing_as`, a `GivenMatchId`: never 0, never with the
   static info's bit; refused while a match has it). Its static info carries `static_id` of that id, as every match's:
   the id the `82` names and the one of the static info differ, so a game whose match link broke takes the `82` of its
   range again (`connects_to_match`). Its one human place is the setup's match session's: a game that connects with
   another session has no seat and is told to disconnect.
4. The match server alone (`match_server::v026g::run_alone`) on a UDP port of 127.0.0.1 the system gives: no login
   server, no lobby, no web page, no account database (an empty session store of its own), no bots' maps, no snapshot,
   no recording, no result beyond "the match is over". Its game is taken to be of the revision of the folder's newest
   patch (what its clock correction goes by), as `serve`'s sign-in gate has it.
5. Writes `ready <port>\n` on its standard output, flushed: the only thing it ever writes there (the updater has
   gone once it read it; everything else goes to the log, `game\logs\srp_offline.<UTC start>.log`).
6. Exits once the match is over: its player leaves by the menu, its game went silent for 45 s, or no game reached it
   within 120 s of its making (`range_host::NO_GAME`, the match server's "no client came"; the match is made a moment
   before `ready`). It waits for the match to leave the server (its linger, 15 s at most) and stops.

Exit codes: 0 when its match is over; 2 when it could not start (before `ready`: logged, and on its standard error if
it has one); 1 when its match server stopped before its match was over (after `ready`, logged).

## 9. The range map out of everything else

A map whose project has patrol graphs is a range map (`MapMode::is_range`). `maps::playable` leaves it out: that one
function feeds the match pools, the rooms' pools and votes, `SRP_MATCH_MAPS`, the wiki's lists and the bots' maps. A
range match is played on `maps::range_map`, the one map whose stations read, found by its data and never by its id.
Every stock map has no patrol graph, so every pool is what it was.

## 10. Settings

| setting | default | what |
|---|---|---|
| `SRP_SHOOTING_RANGE` | `on` | `off`: every ask is refused with code 8 |

Read once at start with the lobby's others. The range map is the game data's. The least patch revision of a game sent
to the range is the newest `resources.db` patch the server's game data was made of (`patch_check::
newest_patch_revision`): the release that ships the range carries its map and the game's link hook in that patch, so
from then on every game let in has both. No revision number is written in code.

## 10a. The artefacts

The owner, 2026-12-19: "all the artefacts lying somewhere, respawning quickly". Content edit
`range-artefacts-1.json` (`scripts/range-069/artefacts.py`), map 251 only. *(pick)* marks a choice the owner
has not made.

- **What**: one of each artefact kind in the game data, the dictionary's six (category 12, Keeper's table):
  Larkspur, Onyx, Spring, Sponge, Rattle, Coil *(pick: all of them, none left out)*.
- The two tables either side of the weapon desk each hold three artefacts, in that order along +z.
  Each row follows its tabletop with 54 cm between neighbours. The old boxes, their collision and
  loose ammunition are removed. The steel box over Coil was part of the render cluster
  `alike21_-2_0` even after its collision was gone. Its last 420 vertices in each detail
  level occupied the tabletop. The edit replaces the cluster with the other three boxes
  at their original transforms. The separate resupply boxes are unchanged.
  `artefacts.py --prove` checks each spot against the range's collision
  for support, clearance and a standing place within reach of the 2 m use ray.
- **When**: from the match's first tick (first spawn 0 s), visible and takeable once it has appeared
  (its item's `spawn_sec`: 1 s, Larkspur and Sponge 2 s). After a take the next one of that kind starts to
  appear 4 s later, so it is takeable 5 s (6 s) after the take *(pick: about 5 s)*. One lies at a time
  at each spot.
- **Who**: the player, as anywhere: the stock container's take (look at it, hold Use for its 6 s search,
  4.5 s with the Artifact-master), with an artefact container in his kit; every container held, the
  take replaces the first one's *(pick: the game's own take, untouched)*.
- **How**: one anomaly a kind as Keeper's hidden one (energy off, one empty state, no zone, nothing
  drawn or heard, under the map), with one stock artefact container (cooldown 0, so the anomaly's 4 s
  alone decide) whose use sphere (0.24 m radius) lies over the spot, `max_artefacts_count` 1, chance 1, no
  variation, and a pool of 20 of its kind (`spawn_artefact` draws from the anomaly's own pool, so one kind
  an anomaly keeps each kind at its spot). No exe change; srp-validate reads the range's anomalies from
  the map data as on any map (240 artefacts with Keeper's 120, the registry holds 255).
- **Edge cases**: a copy lying on the ground (dropped from the hand with H, a Sponge II throw, a
  carrier's death with it in the hand) is out of its pool until taken again; the pool is 20 a kind so
  that drops do not empty a spot, and with twenty of a kind on the ground its spot stays empty
  (accepted).
- **Release**. The project is built from the edit lists in `release/content.tsv`.
  The table positions, collision changes and restored ordinary weapon drops are
  included in the pending simulation change.

## 11. Test status

- The 2026-12-20 local tests started the real client and host through the online lobby.
  Three local matches reached the range. In the third the player selected two weapons with
  attachments at the desk. The host kept the lobby link while the match ran.
- The offline lobby test covers starting a range and freeing the player's place on exit.
  The scripted client in `servers/srp/tests/v026g_range_host.rs` exercises the match host.
  A full run through the OFFLINE button with the final table layout is still open.
- The relief of an overloaded kit was tested on the test data's heaviest pieces only.
