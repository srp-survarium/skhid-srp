# Missions against bots: from an author's file to a match

One to three players against the match server's people, on a map of the missions' own. A mission is text that an author
writes. This page names the pieces in the order in which a mission goes through them, each with its home and the page
that says more. `match-server` is `servers/match-server/src/v026g`.

| Step | What happens | Home | More |
|---|---|---|---|
| 1. The files | An author writes a mission as text: its head, people, stages, talks | a folder of `.kdl` files, not in this repository | - |
| 2. The tool | `srp-missions check` tells every fault with its file and line, and compiles a mission without one | `scripts/srp-missions`, on `crates/mission-content` | the crate's front page |
| 3. The compiled mission | One JSON file. Whoever plays a mission reads this and never the author's files | `crates/mission` (`Mission`) | - |
| 4. The server's missions | The folder in `SRP_MISSIONS` is read at the start, at most one mission for a map. One that no match could play is not offered and stops nothing: it has too many people, a map without its built files, or something that the server has nobody for yet. The log and the admin's Online page say why, and a build of what is shipped fails on that log line | match-server, `missions/folder.rs`; the list of what nobody plays yet: `missions/unmet.rs` | [SRP-026G.md](../SRP-026G.md), the settings |
| 5. The map | A project of the missions' own, map 800 and up, mode 200. No pool, vote or list offers it | `scripts/mission-maps` | [mission_maps.md](mission_maps.md) |
| 6. The room | A mission has a room card of its own: the room made from it plays that mission, at the difficulty its owner chooses, with a PIN or, unless `SRP_ROOMS_MISSION_PIN=1`, without one. The lobby makes the roster: its players, and behind them a place for each of the mission's people in a match of so many | `lobby-server`, `v026g/rooms.rs`, `v026g/missions.rs` | - |
| 7. The match | It gets the room's mission at its level, with one option of each variant drawn. It has no countdown, and nobody is in it, its players neither, before the server has read its map | match-server, `registry.rs`, `game/driven.rs` | - |
| 8. The tables | The match's options tell every game what the two numbers of a life mean: the point, and the character with its kits, side and name. They also have the traps, the sounds and the motions that the men can be told to play: a motion is one or three clips of the game's list, whose rows `scripts/motions/clips.tsv` has | match-server, `missions/tables.rs`; `crates/mission-rule` (`Tables`) | - |
| 9. The people | When and where each of them comes in, and that no player sees it. The server's bots play them | match-server, `missions/bodies.rs`, `entries.rs`, `bots.rs`; `game/mission.rs` | `bots/ARCHITECTURE.md` |
| 10. The rule in the world | Who lives with which life, and the verdict. The server commands it, every game reckons it alike, so it survives a rollback and a game that comes back | `crates/mission-rule` (`State`), exe patch 600 | [client_patch.md](client_patch.md) |
| 11. The story | Ten times a second the match looks at itself: where everybody is, who lives, what the players use. The story goes on by that, and what is to be done for it comes out | match-server, `game/story.rs`, `missions/observer.rs`; `crates/mission-run` (`in_play`, `run`, `watch`) | the modules' front pages; what a character says and notices: [mission_remarks.md](mission_remarks.md) |
| 12. The panel | The goal, the time, hints and what people say, as lines from the server to the HUD, and the player's answers back | `crates/mission-run` (`tell`); match-server, `game/panel.rs`; exe patch 601, `flash/hud` | [mission_panel.md](mission_panel.md), [mission_panel_link.md](mission_panel_link.md) |
| 13. The end | The story's verdict is told to the games, and 3 s later the match is over with it, by the server's clock. The map's match time never ends a mission | match-server, `Game::end_mission` | - |

**A friend and a player pass through each other.** A man of the players' side who stands where a player comes steps out
of his way, if nothing holds him (a seat, a pose, a motion with another, an errand, a gesture, his hands) and there is
ground for it (`crates/keep-apart`); the game does not draw a friend the player's eye is in (patch 647). A man who
is **on his way** does not give way and does not stop for a player: in a narrow place he goes on through, and in the
open he passes round a player who stands in his way, where the ground allows it. A leg of his way counts as walked only
by where the world has him, not by where the server reckoned him to be (`bots/fixed/leg_behind.rs`).

**What stands where** follows from who has to know it. A game knows only what it needs to reckon the same world as the
others (8, 10) and what its panel shows (12). The story, the people's posts and what a player has not found out yet stay
on the server.

**A match that cannot be played** is over at once, without a verdict: nobody has won it, and the log says why. So it is when
a man without whom the mission cannot do never comes in. Nobody is told that he was killed. A match whose map the server cannot
read is not made at all: nothing of it counts.

**More people than bodies.** A match has so many bodies, and whoever is there from the start has one. The men of the waves
have what is left, then whoever a step brings by himself (`body=#false`). One of those for whom none is left borrows: his
look is dressed on every body that is lent, and his `bring` takes the first that is free, a man's who is dead or gone. It
waits 30 s of the story's time and no longer. He never comes in while a short scene's picture is shown, only in play or under
a black, and no scene waits for him: a shot that has him had better bring him before the scene. The players' side lends to
nobody and borrows from nobody (`crates/mission`, `bodies`, `borrowed`; `missions/lending.rs`).

**While the map is read** the match waits, however long the read takes, and every 15 s its log says what the read is doing.
