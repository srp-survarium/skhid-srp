# The bots' HUD ledger

Every input the bots read that a human gets from the HUD, not from their own eyes and ears. One section per HUD
element, named as the `HudLine` it is in `objective.rs` (`Hud`, `ModeRules::hud`): a mode whose humans lack an element
hides its line, and the bots must lose that input too. Today no mode hides one: Blackout's own lines (its humans have no
score bar, kill feed, minimap, world battery marks or hit markers: `docs/notes/blackout.md`) wait for the owner's word,
and Blackout plays as batteries. A test (`objective.rs`, `the_hud_ledger_names_every_line`) keeps this file and
`HudLine` in step.

Each entry: where the input comes from (the `MatchView` or knowledge field), where it enters the bots' knowledge or
decisions, and its main readers. Functions, not line numbers.

## `ScoreBar`

The score bar: batteries home, or tickets, by team. Blackout hides it.

- `MatchView::points` → `ObjectiveMap::score_gap_full_at`, `MatchSignals` (`signals.rs`: `score_gap`) → the push's
  opening, the breach's points (`commander.rs`), the plays' behind-late and behind-holds inputs (`plays/mod.rs`),
  `zone_take.rs`, Collect, GuardLead, Retreat, Raid.
- `ObjectiveMap::tickets` → the self-kill check (`think.rs`).
- `ContainerView::batteries` (the score as counts per container) → `push::Stock::of`, the commander's push targets,
  GuardLead, LateDenial, Raid, Sneak, the container smoke (`think.rs`), `batteries_unaccounted` (`plays/mod.rs`).
- `MatchView::can_respawn` (whether a side has tickets left) → `ObjectiveMap::may_respawn`, `ObjectiveMap::enemy_spent`
  → the commander's strike, Retreat's `entry_below`, the reflex's paired finish, Hunt, the enemy respawn guess
  (`view.rs`). A human keeps only their own side's respawn screen.

## `Clock`

The match clock. Blackout keeps it.

- `MatchView::time_left_s`, `MatchView::total_s` → `MatchSignals` (`time_left_s`, `progress`, `behind_late`) → the
  push, LateDenial, Retreat, GuardLead, Raid, `tdm_strike.rs`, `drive.rs`, `lane_draw.rs`, the self-kill check.

## `NextBattery`

Timed batteries: the message that a battery spawned, and when the next is due.

- `MatchView::next_battery` → `ObjectiveMap::clock` → Station (`plays/station.rs`). Phase 4 replaces the due time by the
  cadence a human can see (the last spawn message + 60 ± 10 s).

## `KillFeed`

Who killed whom. Blackout hides it.

- `MatchView::deaths` (place and time) → `facts.rs` (a killer's kill count rising marks the killer) → the dead-percept
  filter (`know.rs`, `think.rs`, `reflex.rs`), Trade, `view.rs`.
- `threat.kills`, `threat.deaths` (`facts.rs`) → the breach, the commander's threat spots, `concede`.
- `HumanLanes::shown_kills` (`know.rs`, `learn_humans_as`) → `thief_lane`.
- The enemy respawn guess (a feed death plus the plain respawn delay: `view.rs`) → `MatchSignals` (`alive_theirs`,
  `enemies_dead`) → the push's wipe window, `tdm_strike.rs`.
- The bot-versus-human duel booking (`facts.rs`) → `skill.duel`.

## `TeammateMarkers`

Teammates' positions and their death spots. Blackout keeps them.

- The mates' feet and hands (`MatchView::team`, `known_place` in `plays/mod.rs`, `friends.rs`) → everywhere a bot asks
  for its mates.
- Teammate death spots (`facts.rs`: `DangerSpot`, losses) → Trade, `traps.rs`, `learn_humans`.

## `Minimap`

Spotted enemies and the charging stations on the minimap. Blackout hides it. The inventory for this ledger found no
input of the bots read from it apart from what the other lines name (the battery marks are their own line); a spotted
enemy is the bot's own sight or a callout (`sense.rs`, `know.rs`).

## `BatteryMarks`

The world marks of the batteries the team has spotted. Blackout hides them.

- `MatchView::marks` (each battery's spotted mask) → `TeamKnowledge::hud_update_on` (from `facts.rs`) →
  `KnownBattery::hud` → `TeamKnowledge::battery`, the push targets, `batteries_unaccounted`, the spawner checks, Collect,
  `think.rs`, `lost_carrier`, `theft_drop` (`facts.rs`).

## `TheftNotice`

The notice that a battery was taken from a container. Part of the score area: Blackout likely hides it (unconfirmed).

- `TeamKnowledge::thefts` (`record_theft`, from `facts.rs`) → `MatchSignals::since_theft_s`, GuardLead, Intercept,
  Collect, `TeamObjectiveView::enemy_actors` (`Told`), `knew_carrying`, the thief cheat (`cheats.rs`).

## `HitMarkers`

The marker that one's own bullet landed. Blackout hides it.

- The statistics' enemy-hit count (`Bots::hit_markers`) and the victim's last hit (`bullet_hit`) → `wounds.landed` →
  `worth::Known::of_enemies`, the reflex's finishing pushes.

## `TabScreen`

The Tab screen: time left, kills and streaks, who is a bot. Blackout keeps it.

- Enemy kills and streaks → PairUp, the commander's top-enemy focus.
- The bot flag of a place → `know.rs` (humans' lanes), `MatchSignals`.

## Open: reads of enemy truth no HUD gives

Found while writing this ledger; each is a fairness question for its own ticket, not part of the ledger:

- Whether a stolen battery is still carried (`has_stolen_carrier`, Intercept's carry check) reads
  `MatchView::batteries`; after a drop only the enemy's mask changes.
- The thief's identity (`Theft::thief`, from the world's carrier) is fair only if the 0.26g notice names the thief.
- Where an enemy died (`MatchView::deaths` positions) is read as a place in the commander, `team.rs` and
  `tdm_strike.rs`; the feed gives no place.
- `lane_draw.rs` reads enemies' true feet for the pincer cluster.
- `MatchSignals` counts the enemies alive from the truth (close to what the feed tells, but exact).
- The default-on cheats (`cheats.rs`: the thief within 10 m, the radar within 15 m) read true positions by design.
