# Team spawns on a map without sides (exe patch 245)

The owner (2026-11-29), of Training Camp: "training camp tdm/freeze tag respawns are atrocious, we
played 3vs3 and enemies were always spawning behind me and even worse at one point we spawned on
the same spawn point".

## What the recordings show

Match 4635 (Freeze Tag, maps_dict 450, 3 v 3, `rec026g_20261128-215932_22875264`), each place's
`m_inserted_time_in_ms` and controller position in the uploaded worlds (every 5 s), every spawn
exactly on a point (0.0 m; `servers/match-server/examples/respawns.rs`):

- 175.9 s, a round's start: place 1 (team 0, point 39) and place 4 (team 1, point 39: the owner),
  the same place, 0.0 m apart.
- 350.5 s: place 1 (team 0, point 45) and place 5 (team 1, point 24), 1.6 m apart.
- Of 49 spawns after the start, the nearest enemy (living, or spawned at the same tick) was under
  10 m for 14, under 20 m for 33 (median 13.7 m).
- Team Deathmatch on the same map (matches 2806, 2834, 7 and 8 players): 16 of 148 and 21 of 116
  respawns under 10 m of a living enemy, 62 and 50 under 20 m (median 23 m).

## Why

- **The map has no sides.** `training-camp-teams-1` made each of Free for All's 47 places a point of
  team 0 and one of team 1 (the owner, 2026-11-22: "all teams spawns everywhere randomly"): team 0's
  point i and team 1's point i are one place. No other map's teams share a place (every project of
  the live db and patches: the next nearest pair of opposing points is 25.6 m, Experimental Pool).
- **The game's choice sees neither the enemy nor the other team's choice.**
  `select_respawn_points` (0x3171D0): the team's points no living teammate stands within 0.8 m of
  and no living enemy within 1.2 m of (0x2F4800), shuffled by the rule's random (0x3175C0), sorted
  by priority (all 1), the first as many as are due. The tick (0x316820) lists the living once,
  before it chooses team 0's and then team 1's: a player spawned at this tick is not living for the
  other team's choice. So at a round's start (Freeze Tag spawns everyone at one tick) each place is
  as likely for both teams: 3 a side on 47 places, 18 % a round that two players share one.
- **No sides between rounds either:** a round's restart spawns everyone through the same choice.

## The rule (a map without sides only)

- **Which maps:** a team match whose map has a team-1 point within a team-0 point's enemy radius
  (where the game's choice can put both teams at once). Today: Training Camp, Team Deathmatch (212)
  and Freeze Tag (450). Every other map and mode keeps the game's choice, byte for byte; a
  free-for-all keeps patch 142's.
- **Each due player of a team, in the tick's order, takes one of the team's points that:**
  - passes the game's own clear test (its points have no zones, the game's other test) and is 2 m from every point given at this tick, either team's:
    never two players on one place;
  - is safe if any point is: 20 m from every threat (a living enemy, a point given to an enemy at
    this tick) and out of each threat's sight (the static world's ray between eyes 1.5 m over each,
    the ray Freeze Tag's thaw casts);
  - of the safe points, the nearest third (3 at least) to a teammate, living or given a point at
    this tick: the team spawns on its own side of the fight; with no teammate, any safe point;
  - with no safe point, one of the three farthest from the nearest threat;
  - with no point open, none: he waits for the next tick (50 ms), as in the game.
- **A round's start:** team 0's first player anywhere, his team near him, team 1 20 m away and out
  of their sight, near its own first: two sides, a new place each round.
- **Picked by** Free for All's turn of the match time and the place (no random state).

## Determinism

- Every input is the world's at the tick: the team's points, the players in the world, the points
  given at this tick, the static physics world, the time, the place. Each game, a late joiner, a
  rollback and a replay choose alike. The points given at a tick are kept only through that tick
  (emptied at the respawn tick's start, `respawn.tick` order 2): nothing saved, the world format
  unchanged.
- It changes what a match computes on those two maps: `simulation_changes.tsv` `next`.

## Tested, not played

- Rust tests of the rule (`team_spawns.rs`): a round's start with 10 a side never puts two players
  within 2 m; 3 a side spawn 20 m from the other team; a respawn 20 m from living enemies, near his
  team; a seen point is not safe; the fallback; the game's clear test; the map test.
- Offline over the recordings (sight not modelled): no respawn under 20 m of an enemy, none on one
  place (Freeze Tag median 32 m, Team Deathmatch 28 m).
- Not played. To try: Training Camp Freeze Tag 3 v 3, a few rounds: each team starts together,
  apart from the other; Team Deathmatch: a respawn near teammates, out of the enemies' sight.
- Not done: new points (the 47 are the owner's picks and enough: at a respawn in the recorded
  matches a median 26-28 of them were 20 m from every living enemy, at least 13).
