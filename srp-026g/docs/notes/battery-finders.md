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

- **Every game starts from it.** A game stands still until the server's 0xE8, also the one that gave the world,
  and loading writes the byte (0x3350CA). A late joiner and a player back in get the running match's world, with
  its real finders.
- **Nothing new in the exe or in the world's format**: 0xFF is what the constructor writes. Games of any run and age
  play together.
- **Recordings** name each world the server took by its hash. For the first one it is the world as handed out; the
  upload in the same recording may still have the old finders. The replay converter (`sur_convert`) finds the one from
  the other; a recording of an older server converts from its upload, as its games had it.
- The offline program is the same server.
- The last taker (+0xFD) is stale in the same way and does no harm: it is written before it is read
  (battery_taker.md).

## Tests

- `match_msgs::snapshot`: a live first world (revision 107) with eight old finders, those eight bytes changed.
- `tests/battery_finders.rs`: two games, each fresh or with old finders, in every mix; a player alone against bots; a
  late joiner with old finders. Without the server's step the batteries are not paid.
- `sur_convert`: a replay of the world as handed out, and of an older recording's.
