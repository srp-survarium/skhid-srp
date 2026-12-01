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

## Names (the owner picks)

The mode's name in each dictionary (`st_mode_19_name`, the room card's `st_srp_mode_catch_the_battery`
the same), with each language's own word for the battery as its texts have it
(`st_bring_item_to_base`), and the site's (`servers/web-server/words`):

| language | name | the battery |
| --- | --- | --- |
| English | Catch the Battery | battery |
| Russian | Поймай батарею | батарея |
| Ukrainian | Злови батарею | батарея |
| Belarusian | Злаві батарэю | батарэя |
| German | Fang die Batterie | Batterie |
| Polish | Złap baterię | bateria |
| Czech | Chyť baterii | baterie |
| Croatian | Uhvati bateriju | baterija |
| Serbian | Uhvati bateriju | baterija |
| Hungarian | Kapd el az akkumulátort | akkumulátor |
| Finnish | Nappaa akku | akku |
| Portuguese (Brazil) | Pegue a bateria | bateria |

The other texts, in all twelve: `st_mode_19_description` (the loading screen), `st_srp_hud_catch_battery_start`
("Catch the Battery. Hold a battery for 2:00 to win", for the hud's start line), and the game's end
messages by mode, `st_finish_match_mode_19_winner_message` ("Victory! You held a battery the longest")
and `_loser_message` ("Defeat. Someone held a battery longer than you").

## srp

Built (server, lobby, site, content), not played:

- **The mode:** `maps::RuleMode::CatchTheBattery` (19) and `GameMode::CatchTheBattery`, lobby number 19
  (`LobbyMode::Plain`, `st_srp_mode_catch_the_battery`). A config of it needs `seconds_to_win` and
  team-2 respawn points (`MapMode::seconds_to_win`, `from_config`); its rule classes are
  `catch_battery::RULE_CLASSES`, Free for all's for now.
- **Each for himself, one question:** `maps::Sides` (`RuleMode::sides`, `GameMode::sides`: `Teams` or
  `Own`). Free for all and Catch the Battery answer `Own`; every place that asked "is this a free-for-all"
  for sides asks it: the match server's sides and squads (`registry::own_side`), radio
  (`RadioChannel::of`), the start's sides (`game/start.rs`), late joins' balance (`late_join.rs`), the
  bots' sides (`bots::view::Sides`), the lobby's seating and squads (`rooms.rs`), its `play::Side` (chat,
  late joins), plain Play's draw (never a mode of `Own`), the options' team check
  (`static_info::check_team`), the snapshot's standing (none), a recording's capture team
  (`sur_convert`), the site's live table (players in all), the results (below).
- **The seam:** `survarium::v026g::catch_battery`. `Holding` is the rule's state as a trusted snapshot has
  it: each roster place's `HeldMs` (ms of match time, by steps) and its `Phase` (`Running`, `Ended`).
  `Holding::read_back(middle, places) -> Option<(usize, Holding)>` reads it from the rules section's
  bytes between the timelimit and the kd stats (where it starts, as `FreezeTag::read_back`); it is the
  one place that reads it and returns `None` until the exe's rule is designed.
  `snapshot::Rules::catch_the_battery` holds what it read.
- **The end:** a trusted snapshot whose `Holding` is `Ended` ends the match after the end delay
  (`game.rs`, `observe`); its first terminal world owns the results, as a free-for-all's. A state is
  plausible when no place held longer than play lasted, nor than the goal and the end delay, and it is
  `Ended` exactly when a place reached the goal (`Holding::plausible`).
- **Results:** each result row carries its held time (`PlayerResult::held`, the match server's and the
  lobby's). The winners are the longest held time, a step at least, ties sharing
  (`catch_battery::top_held`, `rewards::Winners::LongestHeld`); pay and rating are Free for all's with
  them (`Winners::solo`). The ranking (`catch_battery::SoloRank`: held time, kills, score, fewer deaths,
  place) orders the results screen's columns (`rewards::solo_columns`, Free for all's the same with no
  held time) and the history's places; the screen's win is the player's own settlement
  (`solo_screen`). The history's `Winner::MostKills` is `Winner::Solo` (kept as `most_kills`).
- **Where it is played:** a mode of its own in every pool (`DEFAULT_MODES`; a live `SRP_MATCH_MODES`
  must name 19), not in the lobby's FFA-only room, never with bots (`pvb::bot_maps`), private rooms
  plain (no twist), not in plain Play or clan matches. Its share of the vote is a mode of its own's, as
  Freeze Tag's and Artifact Hunt's: each card's mode is drawn alike among the pool's modes no card
  shows (`session::v026g::rooms::Left::take`), so with the nine modes of the default pool it is on one
  card of 4/9 of the votes (44 %), never on two while another mode is left.
- **Maps:** `scripts/mode-maps/make.py --catch-battery` writes `catch-the-battery-maps-1.json`, the last
  row of `release/content.tsv`: the 49 Free for All configs copied under `game_modes/catch_battery/`,
  mode 19, ui.icon 11, `st_mode_19_*`, `parameters.seconds_to_win` 120 in place of `kills_to_win`, no
  `srp_twists_only` (Station and Military Warehouses play it too), on the map's Free for All project
  unchanged; maps_dict 600-648 (`ids.tsv`). Its rule classes are the script's `CTB_RULES`, one place.
  The pool grows to about 390 playable ids of the create window's 512.
- **The lobby movie:** `GameMode.CATCH_THE_BATTERY`, the create window's last mode, its card name and
  colour (lime), and its loading-screen icon, `SrvGameModeIcons` frame 12 (`GameModeIconCatchTheBattery`:
  a battery with a bolt, mine, for the owner to replace).
- **The site:** its name, its section of the wiki's modes page (`catch-the-battery`), the boards'
  order, in its twelve languages.

Waits for the exe's design:

- What the game saves of the rule (held times, the batteries, the 60 s, the count of batteries), the
  body of `Holding::read_back`, and the world check's reading of mode 19 (`srp_validate::world::rules`
  has no mode 19: its worlds are refused until then).
- Its options entry (`static_info::SrpBlock::of` gives none, marked): the game's own options check
  (`srp_validate::messages::options`) refuses a roster of own sides without a mode entry, so the entry
  and that check change together.
- Its rule classes (`catch_battery::RULE_CLASSES` and `make.py`'s `CTB_RULES`, the same list).
- The holding score (5 a 10 s): a statistics event and its weight (`static_info::weights_of`), and its
  cap in pay (`reward_caps::Objectives`).
- The hud: the held times, the start line (`st_srp_hud_catch_battery_start` is there), the end
  messages; what the results screen does with `game_mode` 19, and a row's held time on it (the
  screen's row has no field for it: the server ranks by it).
- The wiki's icon (`servers/web-server/wiki/icons/modes/12.webp`, `scripts/wiki/build_icons.py`).
- A `next` row of `simulation_changes.tsv` with the exe's rule.
