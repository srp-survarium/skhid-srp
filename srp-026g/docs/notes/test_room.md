# The test room: matches with nobody at the keyboard

A trial in the real game needs a match: a room made, joined and started, and again after each match. The test room does that
by itself, so games that sign in to a local server play one match after another. The rooms are the ones the Rooms window makes,
through the same calls; no game is sent anything of its own.

TEST ONLY. It is compiled only with the cargo feature `client-test` (as the [client tests](client_tests.md) are) and makes
nothing unless `SRP_TEST_ROOM` is set.

- A build without the feature does not start with the variable set.
- A build with it does not start with the variable set when the configuration looks live (`SRP_ADMIN_TOKEN` set, or a public
  host that is no local address), and says at every start that it is a server for tests alone.
- No release can have it: the image (`Dockerfile`) and the players' offline server (`servers/srp/build-offline.sh`) are refused
  when those words are in the program they have built.

## Using it

```bash
cd srp-026g
SRP_TEST_ROOM=2:117:6:3 <the usual local settings> cargo run -p srp --features client-test
```

`SRP_TEST_ROOM=<players>:<map>:<size>:<matches>[:<rest>]`:

| field | what |
|---|---|
| players | How many games it waits for, the room's owner among them |
| map | The `maps_dict` id. The bots must have the map's built files, as for any room with bots |
| size | A side's places, bots among them: one of the sizes a room with bots offers |
| matches | After so many it begins no more |
| rest | Optional: seconds between "all can play" and the start; 20 without it |

Anything else is refused at the start. The first account in the lobby makes the room, the others join, and 20 s after all of
them can play its owner starts it. A game that signs in anew has its place again. Accounts past the number asked for are left
alone, and so is any room players make by hand.

A mission: name its map, with `SRP_MISSIONS` set. The room is then a mission's room at the first difficulty, of the most
players the mission takes (`<size>` is not used), its people come from the mission, and the number of players must be one
the mission takes. It has the PIN 1 where mission rooms need one (`SRP_ROOMS_MISSION_PIN=1`).

The log says each step (`TEST_ROOM: <name>: Make`, `match 1 of 3 begins`, `done, 3 matches begun`), and a refused one once, with
the reason.

The code is `servers/lobby-server/src/v026g/rooms/test_room.rs`: one step a tick, from what the lobby has at that tick.
