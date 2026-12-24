# A battery's first finder, from match to match

What a player is paid for a found battery hangs on one byte of the battery's statistics record,
`first_finder` (+0xFC of `victory_item_status`; snapshot_rules.md §3.2). A game does not reset it between
matches, so in the second battery match of a run most found batteries counted for nobody. The server puts it
right in the match's first world.

## The game's rule (PROVEN, `victory_item_event_manager::on_event` 0x334AC0)

- The first player who picks a battery up, or marks it with the spot key, is its first finder. Both raise
  event type 4 (`set_spotted` 0x301C40; the pick-up calls it at 0x300BEA, the drop at 0x3010A4). Written only
  while it names nobody (0xFF): 0x334B14, 0x334B3A. Event 19 ("found", 5 points) is counted then.
- A **new** battery put into a container counts as "found and brought home" (event 24, the quest type 6
  `bring_x_items`) only for its first finder, and only when no teammate carried it nearer since
  (`is_solo_delivery` 0x334D00). So a battery somebody else found and dropped does not count for the one who
  brings it, and its finder's own drops change nothing.
- A **stolen** one counts whoever its finder was.

## The fault (PROVEN)

The byte is set to nobody by the record's constructor alone (0x3347F0), which runs when the game's network
client is made. The reset between two matches (0x3348A0) leaves it. The first world of a match carries it, and
every game of the match starts from that world, the one that gave it too. So when that game had played a battery
match before, all of them began with that match's finders: nobody could be the first finder of those batteries,
event 19 was never counted, and event 24 only for a player who sat at the old finder's place.

Seen in live recordings (December 2026):

| | matches | of them with old finders | new batteries one player alone brought home: counted, clean start | with old finders |
|---|---|---|---|---|
| against bots | 188 | 85 | 659 of 705 | 66 of 606 |
| between people | 48 | 28 | 81 of 82 | 19 of 148 |

- Of the players alone against bots, 79 of 98 had a clean first battery match of a sitting, and 8 of 47 a clean
  later one; 38 of those 47 began with exactly the bytes their battery match before had ended with.
- Event 24 of the games is what the byte gives by the rule above for 238 of 239 players. Nothing else is at work.

## What the server does

`Game::forget_earlier_finders` (`servers/match-server/src/v026g/game.rs`), once a match, on the world that starts
it: `Decoded::with_nothing_found` sets every battery's `first_finder` to nobody, and nothing else. It is the truth:
the server takes no first world in which anything has been counted (`not_initial`). The games go on counting by
themselves, so nothing can count twice and the rule above stays.

- **Every game starts from it, the one that gave it too** (PROVEN). A game's world is frozen (`game_world_core` +0x18FDF) until
  `deserialize` clears the flag (0x2D0FE7), and in a frozen game only the server's 0xE8 runs that (0x27BFF0: the load at 0x27C0D9 and
  0x27C111, after the generation's test and no other). Loading writes the byte whatever the game had (0x3350CA, and patch 509's as it). So no game
  plays a tick on its own first world, and old bytes have no other way in: a game's first world sent at a later join is not
  used.
- **Nothing is wiped later.** The step runs on the first world only. A late joiner, a game resynced, a player back after a lost
  connection and whoever comes after the first giver left get a world of the running match, with its real finders.
- **No game is called out of step for it.** The server compares the games' reports of a tick with each other, and takes them
  only from games that have loaded its world. The first world is compared with nothing.
- **Nothing new in the exe or in the world's format**: 0xFF is what the constructor writes. Games of any run and age
  play together.
- **Recordings** name each world the server took by its hash. For the first one it is the world as handed out; the
  upload in the same recording may still have the old finders. The replay converter (`sur_convert`) finds the one from
  the other; a recording of an older server converts from its upload, as its games had it.
- The offline program is the same server.

## The rest of the record

What the reset (0x3348A0) does not write, of a record's 0x100 bytes: the two nearest positions (+0xF0, +0xF4), which the next
match's start writes for every battery (0x334A7A, 0x334A82); the last taker (+0xFD), which is written when a battery leaves a
container and read only when it is put in again after that, and only for the enemy's (0x334B4D, 0x334C74); and +0xFE, +0xFF, which
nothing uses. The carried distances and the owner are reset. Exe patch 92's own state of each battery begins again at the
match's start (`on_match_start`). So the finder is the only one that did harm.

The game has ten records. Every map of the two battery rules (Batteries, Blackout and Faction Wars: 2; Timed Batteries: 3) has ten
batteries (all 164 of revision 112's game data). Neither rule has rounds. Catch the Battery has no such rule and no records.

## Tests

- `match_msgs::snapshot`: a live first world (revision 107) with eight old finders, those eight bytes changed.
- `tests/battery_finders.rs`: two games, each fresh or with old finders, in every mix; a player alone against bots; a late joiner,
  a game resynced, a player back, and the games that come after the first giver left. Without the server's step the
  batteries are not paid.
- `sur_convert`: a replay of the world as handed out, and of an older recording's.
- By hand, over recorded matches of a server without the step (`SRP_BATTERY_RECORDINGS`):
  `old_finders_come_with_the_first_world_alone_and_the_server_forgets_them` (every later world has the first one's finders and the
  ones found since; the same start on this server) and `recorded_matches_replay_from_the_first_world_as_it_was_handed_out`.
  On 2026-12-23, over the starts of 224 matches (108 with old finders): the giver was sent its own world back in all of them; the
  175 whose kits and artefacts today's data and draws give again (79 with old finders) started every game with no finder.
  The replays of those 108 with the finders forgotten differ from the recorded ones in the first key frame's finders alone.
