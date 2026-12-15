# Squads of two

The rules the code and the tests follow (the owner's of 2026-10-31: "we should return the ability
to start in squads of 2 (not 3)"; "should be seen in room UI too"). Code: `session::squads`,
`session::v026g::rooms` (`join_with`, `take_from_queue`), the lobby's `rooms.rs`
(`room_mate`, `room_quick`, `room_join`, `room_late_join`, `squad_ready`) and `social.rs`; the
movie's `SquadList`, `RoomsLook.squadTag`. Tests: `core_tests::rooms_tests::squads`, the session's
`squads` and `rooms` tests, `scripts/rooms-start/check.sh` (`checkSquads`).

## History

- Squads of three were played until 2026-10-13, when `SRP_SQUADS=off` went live (#38): three
  strong players on one side were what kept the sides from being even (57 of 106 matches).
- #171 (squads of two, `SRP_SQUAD_SIZE`) was merged and reverted the same evening (#172,
  2026-10-17): rooms replaced the queue that day. #173 (squads of two with rooms) and its port in
  #252 were closed on 2026-10-21, parked.
- Until this note the server kept squads of three, with the rooms drawing a squad on one side,
  but live had them off, Play took nobody along, and a squad's commander could not press Play
  (the game's Play gating waits for a "ready" mate, which nothing set any more).

## Rules

- **Size:** two at most (`MAX_SQUAD_MEMBERS`), for every lobby. A squad of one is none.
- **Invite:** once a squad has two, nothing invites a third: the movie's squad panel has two
  places, and neither the friends' nor the chat's menu offers "Invite to squad" (the game's own
  `isSquadFull`, at 2); a player search left open invites nobody. The server sends no invite
  from a full squad and adds nobody to it; of two invites accepted at once only the first is
  added. Silent, as every squad refusal (the game has no text for one, `social.md` §9.2).
- **Only the commander acts for the squad** (the owner's of 2026-10-31: "only one player
  should be able to queue in squads"; "others have greyed out PLAY button and they cannot enter
  rooms"): its Play, Join (the list, a friend's menu, a PIN), Queue and Switch take the soldier
  along. The soldier goes into no room on its own: its Play is greyed all the time while in the
  squad and says "IN SQUAD" instead of PLAY (`st_srp_play_in_squad`, ten languages, in the
  game's capitals, in Play's own label), and Join, Queue, a friend's "Join room", a PIN join and New room are greyed in the
  movie (`LocalPlayerProfile.squadSoldier`: in a squad, not its leader; the greyed buttons' tip
  says "Your squad leader chooses the room."); the server refuses them too (code 17, the same
  text), "Switch and enter" before its loadout changes, and offers it no Switch. Leaving its
  room, its queue and the squad stay its own.
- **Who comes along** (one rule, `room_mate`, asked by Play, Join, Queue, the queue's turn, the
  scale-out and the late join): the commander's mate while it is free: its game there and told
  its room, not in a match or on its way to one, not in a clan team, its kit able to play, and
  waiting in no queue of its own (one it queued in before the squad keeps it: the review of
  #884). A mate idle in a room comes along with the commander's Join or Play (it leaves that
  room).
- **A squad made in a room:** a commander already in a room when the squad is made (`2A 02`)
  brings its new mate in beside it while the mate is free (the rule above), as a room it makes
  does, and the mate goes into the room's match, if one is played, by the late join on its
  commander's side. A room with no place for it (or its max level) leaves the mate where it is.
  Without this the soldier could never come: it joins no room on its own, and the commander,
  in its room already, presses no Play or Join (the report of 2026-11-01).
- **Play** (the commander's):
  - its mate in a room: into that room, beside it; that room full: its queue. A room that does
    not take it (a PIN, its max level, turned out): Play as for anyone.
  - else, with its mate along: an open room of the pair's bracket with two places, the bracket
    of the higher gear of the two (so the max level lets both in); none: the bracket's queue,
    the pair as one entry; none at all: a new room, both in it.
- **Join** (the commander's: the list, a friend's menu, a PIN, Switch): both come, or nobody
  moves. The mate the room does not let in (its max level, turned out) stays where it is and
  the commander goes alone. Too few places (below) with the commander in no room: it waits in
  the room's queue, with its mate (the answer is the queue's place, its PIN counting for both).
- **Two places means two on one side** (the owner's of 2026-10-31):
  - an open room has no teams before its match: two free places take the pair, and the sides
    drawn at the start (`rooms::sides`, every way tried) always put it on one, as two places
    of 2 a side, any players, can always be split so;
  - a private room's teams are its owner's: the pair needs two places on one team (it goes on
    the team with fewer, which has them if either does), one whose mate is in needs one on its
    mate's team; one place on each team is none (`Room::has_places`), in a join as in the
    queue;
  - a match being played: below (Late join).
- **Queue:** a pair is one entry, its commander's place (`rooms::Waiting::Pair`): taken and let
  in as one, at two free places on one side. One alone behind it may take a single place, the
  pair keeping its place (whether a pair may wait on so: the owner's decision is pending, a
  test kept aside). At the pair's turn, a mate that may not come then (in a match, its gear over
  the max level, its kit unable to play, gone) leaves its commander to go in alone; the mate
  stays where it is, out of the queue. A mate idle in another room waits with its commander
  and leaves that room at their turn, as a Join with places takes it (the review of 1314956a:
  the same rule, `room_mate`, for a Join, the queue's turn and the scale-out). The commander
  leaving the queue takes the pair out; the soldier leaving it leaves the place to its
  commander, alone. A pair whose squad breaks, or that another commands, waits as two entries
  at its place, the commander's first, then its mate's: nobody loses its place, and each is its
  own (or its new squad's) from then on. A soldier cannot queue, so it
  never jumps those between it and its commander (the review of #884).
- **The list:** a mate is listed right after the other; in a private room it comes on the
  other's team while that has a place (its owner may still move it). Its owner's
  arrangement plays as it is (`rooms.md`).
- **A private room** (the owner's of 2026-10-31): the commander's entry carries the pair, no
  PIN for the mate: a room it makes (a private one, or one Play or the scale-out makes) takes
  its free mate in with it (`Rooms::bring_mate`), and a join with the PIN brings it too, on
  the commander's team. Too few places: the usual pair rule (its queue, one entry, on the
  commander's PIN). A soldier makes no room.
- **Kits and loadouts:** each member's own kit and gear (no leader's choice): each must be able
  to play and be within the room's max level, as anyone. A Join's loadout offer (`presets.md`)
  is the asker's own; a pair's Play that would queue offers no room of the other bracket (a
  loadout changes the asker's gear, not its mate's).
- **Sides:** drawn at the start with the squad on one side (`rooms::sides`, as before), one
  squad in the match (its id; the Tab list's icon). Late joiners: below.
- **A pair alone plays no match** (the owner's of 2026-10-31): an open room whose only members
  who can play are one squad counts nobody for its start and waits as usual (no vote, no new
  text) until a third can play; then the pair is on one side. A private room plays its
  owner's arrangement, as before.
- **Late join:** a member whose mate is in the match goes in on its mate's side, or waits for
  the next match while that side is full. A soldier whose commander waits in the room goes in
  by its commander's turn. Two who wait together go in together, both places
  reserved at once at the match server (`append_players`, `join_running_group`), on a side
  with two places, or neither (one place on each side is none): they wait in the room, told
  "The match is full.". Two who go in together are a squad of their own in the
  match (the smallest squad id none of its places has). One alone of a lobby squad plays in its
  mate's squad when its mate's place is in the match, on its team, and the only live place of its
  squad (a place given up keeps its id: a late join the match server let go, coming again,
  takes its mate's squad as a new place; its old place's Tab row, read at a game's load, keeps
  the letter, the name colour and the minimap compare live players only); else in
  a squad of its own (T205, 2026-11-29), which its mate, coming later, takes. The same at the
  match's start: one of a lobby squad whose mate is not in the match has a squad of its own. A
  squad of one shows its letter after its name in the Tab list (`squad_state`,
  `game_world_ui::initialize_match` 0x2352A3) and nothing else: the name over a mate's head
  (`player::render_name` 0x1F2F8A) and the minimap's `is_squad_player`
  (`update_minimap_players` 0x23989F) compare two places' ids; it counts for one alone in the
  sides' strengths. Until 2026-11-29 every late joiner played in no squad (live 2026-11-28: no
  squad icon). A side's places count the places kept for players who may come back
  (`rooms.md`, a side's places in a match being played), for anyone, alone or not.
- **Leaving:** Leave takes only the one who leaves; its mate stays. A game gone keeps its
  place about 90 s as anyone's. Leaving the squad moves nobody. Who leaves the squad and when:
  "States" below. Until 2026-11-29 a new sign-in left the squad (live 2026-11-28: a game
  restarted in its match came back in no squad, and the next match put the two on two teams),
  and a game unheard of for 30 s left it in a match too (live 2026-11-28: 8 squads ended so).
- **Ready** (`squad_ready`, the squad info's flag, `social.md` §2.2): the commander always: the
  game lets a commander press Play while one of the two is ready (itself), and greys a soldier's
  Play while its commander is ready, so the soldier's Play is greyed all the time. The soldier is
  ready while the commander's actions take it (`room_mate`); the panel says "Ready" / "Not
  ready" by that.
- **Marked in the rooms' lists, with the match's squad icon** (the owner's of 2026-10-31): the
  match's Tab list marks every squad with its squad_icon (the hud's sprite 518: a letter in a
  ring, A, B, G, D, E, a frame by squad id), tinted green for our squad (0xB3EA97), tan for
  another of our team (0x9D7E57), red for the enemy's. The rooms do the same: each pair whose
  two members are both in a room is numbered 1, 2, ... in the room's order and shows that
  frame (a sixth pair is A again) after both names, in the room's view, both columns of a
  private room and the list's side panel: ours green, another tan (a room has no enemy side).
  The five frames are the hud's own, carried as the kill feed's icons were (`bitmaps/SquadIcon<n>.png`,
  classes `SquadIcon<n>`): no new art. No text, so every language fits; the name keeps its
  place and is cut an icon's width earlier (no layout jump). Wire: the state's `S;<marks>`
  row, the members list's `squad` field (`lobby.md` §2.16.3).
- **The scale-out** (three waiting players open a room, a pair counting two): the queue's
  order, a pair together or not at all: at its cut both stay queued.
- **Known, not done** (the review of #884, for later):
  - in a private room a pair waiting to go in late goes in together, on the team its owner
    put the first on, even when its owner split the two;
  - Play's loadout offer is for the room the asker alone would take; a pair's Play may go to
    another room (its bracket the higher gear of the two).
- **Always on** (the owner's of 2026-10-31): `SRP_SQUADS` and `SRP_SQUADS_OFF_TEXT` are gone,
  there is no off mode. The live `.env`'s `SRP_SQUADS=off` is ignored now (no setting reads
  it); remove it at the release for tidiness. The lobby movie of this change ships with it.

## States

The owner's of 2026-11-29: a player whose game is gone during a match stays in its squad until
that match ends (it leaves then if still gone); one whose game is gone outside a match ends the
squad at once, its mate alone and free ("KISS"); so does one that leaves its match by its own
word. Else a squad ends only by a member's word, the game's own sign-out or an operator's. The lobby never shows a squad the server does not
have.

One owner: `session::Squads`, changed only by `Squads::apply(Event)` (through
`SessionStore::squad`), one transition from (squads, event) to the new squads and its actions:
`Tell(account)` for every game that shows a squad that changed (both members, before and
after), `Ended`. The lobby takes the tells on every pass (`squads_changed`) and sends each game
in the lobby its squad as it is (0xA1, `social.md` §2.1); a game not in the lobby gets it at its
sign-in. A squad is a pair (`Squad { commander, soldier }`): one is none, so a member who leaves
ends it for both.

A member's state is its `Presence`; its seat is the match's (`Matchmaking`), which the squad reads
when its game goes, never keeps beside it:

| member | its game | its seat | lobby (its game / its mate's) | match |
|---|---|---|---|---|
| `Here` | there | none, or a match's | the squad, both online / the squad | its seat's squad id |
| `SeatHeld { match }` | gone (30 s unheard of, no other game) | kept in `match` | none (no game) / the squad, it offline | its place kept, its squad id |
| (no squad) | | | no squad | 0, or a squad of its own (Late join) |

| event | from | to, actions |
|---|---|---|
| invite accepted (chat type 3) | any | the invite kept; no change |
| `4A 02` add | commander in no squad, the invited in none, accepted | a squad, both `Here`; tell both |
| `4A 02` add | in a squad already, or not invited | refused (`Full`, `NotCommander`, `InASquad`, `NotInvited`): its game is sent the squad as it is |
| `4A 04` leave, `4A 03` drop (commander), `4A 01` disband (commander) | any | the squad ends; tell both |
| signed out by its game (`FA`), an operator's kick or ban, no other game of it | any | the squad ends; tell both |
| left its match by its own word (its game's 0xE0, or removed as idle: `SessionStore::leave_match`, its seat given up) | any | the squad ends; tell both (a rejoin is a new place, maybe in other gear) |
| gone (`drop_gone_players`), seat in a match being played | `Here` | `SeatHeld`; tell both |
| gone, no seat (outside a match) | `Here` | the squad ends; tell both |
| gone | `SeatHeld` | the same (found once) |
| back: a new sign-in (a game started anew), a lobby or chat connection | any | `Here`; tell both if it changed |
| a match ends | `SeatHeld` of it | the squad ends; tell both |
| a match ends | anything else | no change |
| session replaced (a newer game), lapsed (the lobby's wait over), turned away (too old) | any | no change |
| match start, late join, rejoin (back to its seat) | any | no change: they read the squads for the seats' squad ids |
| room changes (join, leave, queue, Play, the owner's kick), free for all | any | no change (a free for all zeroes the squads in the game; a room's Leave or kick gives up no seat: Play sends the player back to it) |
| a late join the match server let go (`join_failed`, its seat given up) | any | no change |

A seat's squad id is fixed when it is made: the games of a match know its squads from its start
(the static info) and from each late joiner's install, and no message tells them a squad changed
(that would take an exe change). So a lobby squad made or ended during a match shows from the
next match on.

The owner's example: Alpha and Bravo start a match M in squad S1 (both in squad 1 there).
Alpha's game drops: 30 s later Alpha is `SeatHeld { M }`, S1 stays; Bravo's lobby shows Alpha
offline. Alpha's new game signs in: `Here`, its lobby shows S1. Alpha leaves S1: S1 ends, both
lobbies show no squad. Alpha makes S2 with Charlie: both lobbies show S2. Alpha goes back into M:
its seat is the one it had, squad 1, Bravo's, so in M the two still show as one squad. Charlie
going into M beside Alpha has a squad of its own (Alpha's squad 1 has two places). M ends:
nothing changes (nobody `SeatHeld`): S2 is Alpha and Charlie, Bravo alone; the next queue takes
Alpha and Charlie together. Had Alpha not come back before M's end, S1 would have ended then.
`session` tests: `a_game_that_drops_makes_another_squad_and_goes_back_into_its_match`.

The owner's picks of 2026-11-29: a member gone outside a match ends the squad; a member gone
from its match stays until that match ends; one that leaves its match by its own word ends the squad
(two mates who both leave to play elsewhere make it again); a newer game of the account keeps the squad, the
game's own sign-out and an operator's kick end it; a squad changed during a match shows from the
next one (no exe change); a squad of one's letter in the Tab list stays.
