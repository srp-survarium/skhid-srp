# Catch the Battery (mode 19)

The owner, 2026-12-01: "let's implement catch the battery mode (catch the chicken in quake), who
holds the battery for 2 minutes wins"; "battery always seen on the map"; "maybe there should be
multiple batteries if there are many people".

A free-for-all around the battery modes' battery: whoever carries it is counted, everyone else
hunts him. The rules below marked *(pick)* are mine and open to the owner's word; the rest are his.

## Rules

- **Everyone for himself**, as Free for all (`ffa.md`): each player his own side, its spawns, its
  respawn wait and protection, its maps, voice for all, no team chat. *(pick: "who holds", one
  winner, and Quake's mode is a free-for-all.)*
- **The battery** is the battery modes' own: taken with Use (its 0.5 s take), carried in the hands
  in place of the gun, its carrier 5 % slower. The carrier does not shoot; he strikes with it
  (`battery-hit.md`). The Drop key drops it; his death or his leaving drops it where he was.
  Anyone takes a lying battery. *(pick: the battery as it is in its own modes, nothing new.)*
- **Held time:** each player's total over the match of the time he carried a battery, counted by
  the simulation's steps. It is kept through his deaths and drops; it never goes down. *(pick:
  a total, as Quake's score, not one unbroken hold.)*
- **The first to 2:00 held wins** (`seconds_to_win` 120 in the mode's configs): the match ends
  there, after the usual end delay.
- **The match's time** is Free for all's 15:00. *(pick)* When it runs out, whoever held the longest
  wins, with at least one step held; equal times share the win.
- **More batteries for more players:** one battery up to 7 players in the match, two from 8, three
  from 15. *(pick: the numbers; one for every seven players begun.)*
  - By the players in the match now: a battery is added when the count first reaches 8 and 15.
    None is removed when players leave.
  - A player carries one battery at a time; his held time is one clock whichever he carries.
- **Where a battery appears:** at one of the map's Free for all spawn points, drawn by the match's
  seed among those with no player within 20 m (any point when none is clear). The first at the
  countdown's end. *(pick: no points of its own to place on every map.)*
- **A battery nobody takes for 60 s** (fallen out of the level, out of reach) appears again at
  another point. *(pick; Artifact Hunt's time for a dropped artefact.)*
- **Always on the map:** every battery, lying or carried, is on the corner minimap and on the Tab
  list's map of every player, all match long.
  - A carried one is its carrier's dot, shown as a battery.
  - No marker over the carrier in the world through walls. *(pick: the owner's rule for Artifact
    Hunt's carrier, 2026-11-26: "which is wh and is not interesting gameplay".)*
- **The hud:** under the match timer the player's own held time, the leader's, and the 2:00 they
  run to. At the start "Catch the Battery. Hold a battery for 2:00 to win"; at the end victory to
  the winner, defeat to the others. *(pick)*
- **Tab list and results:** one ranking, as Free for all's, by held time, then kills, score, fewer
  deaths, roster place; each row shows its held time. *(pick)*
- **Score and pay:** a kill is Free for all's 10; holding pays 5 for each 10 s held (60 for a
  whole win). Pay and rating as Free for all's, the winner by held time. *(pick)*
- **Where it is played:** the rooms' pool and vote as a mode of its own, private rooms too; not
  with bots (they do not know the mode). *(pick)*
- **Maps:** every Free for all map, on its Free for all project. Free for all's own configs and
  projects are not changed.
- **Late joiners, resyncs, replays:** everything above is in the world: the batteries, each
  place's held time, the count of batteries, the 60 s. The world's check reads it
  (`packet-validation.md`).
- **Release:** the exe, the match server, the content (configs, texts, the lobby and hud movies)
  together; a `next` row of `simulation_changes.tsv`.

## Open picks for the owner

- The number of batteries by players (7 / 8-14 / 15+).
- A total of 2:00 held, or 2:00 in one hold.
- A marker in the world over a lying battery for everyone, or the map alone.
- Its share of the rooms' vote.
