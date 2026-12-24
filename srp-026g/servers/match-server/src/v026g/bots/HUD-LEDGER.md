# The bots' HUD ledger

This ledger lists the inputs bots read that players get from the HUD, a section for each element of the HUD.
Blackout deliberately keeps all Batteries inputs for bots (owner, 2026-12-16).
The visibility notes below describe the player's HUD (`docs/notes/blackout.md`).
A match where every player is alone (`Mode::Lone`: the free-for-alls, Catch the Artifact, Arms Race) hides the elements that are a
team's; each says so below, and the bots get nothing instead. Tests hold what the server answers there of the score, the items and
the clock: `a_lone_mode_answers_every_question` (`objective/tests.rs`), `a_side_reads_the_standing_as_its_own` (`view/tests.rs`).

Each entry: where the input comes from (the `MatchView` or knowledge field), where it enters the bots' knowledge or
decisions, and its main readers. Functions, not line numbers.

## `ScoreBar`

The score bar: batteries home, or tickets, by team. Blackout hides it. A lone mode hides it: `Standing::points` is none there
(`Standing::Lone`), so there is no score gap, no tickets and no enemy who is spent.

- `MatchView::standing` (`Standing`, made by the tracker from the worlds' points by team, or from what a lone rule shows; `Standing::points` gives a team its
  points and the other team's, none for a lone side) → `ObjectiveMap::score_gap_full_at`, `MatchSignals` (`signals.rs`: `score_gap`) → the push's
  opening, the breach's points (`commander.rs`), the plays' behind-late and behind-holds inputs (`plays/mod.rs`),
  `zone_take.rs`, Collect, GuardLead, Retreat, Raid.
- `Standing::points` in the mode's own points, with the time left → `ScoreNow` (`score_skill.rs`): the side behind plays better, the
  side ahead aims worse. The difficulty's, not a bot's: no bot decides by it.
- `ObjectiveMap::tickets` → the self-kill check (`think.rs`).
- `ContainerView::batteries` (the score as counts per container) → `push::Stock::of`, the commander's push targets,
  GuardLead, LateDenial, Raid, Sneak, the container smoke (`think.rs`), `batteries_unaccounted` (`plays/mod.rs`).
- `Standing::may_respawn` (whether a side has tickets left; a lone side always) → `ObjectiveMap::may_respawn`, `ObjectiveMap::last_stand`,
  `ObjectiveMap::enemy_back_at`
  → the commander's strike, Retreat's `entry_below`, the reflex's paired finish, Hunt, the enemy respawn guess
  (`view.rs`). A human keeps only their own side's respawn screen.

## `Clock`

The match clock. Blackout keeps it.

- `MatchView::time_left_s`, `MatchView::total_s` → `MatchSignals` (`time_left_s`, `progress`, `behind_late`) → the
  push, LateDenial, Retreat, GuardLead, Raid, `tdm_strike.rs`, `drive.rs`, `lane_draw.rs`, the self-kill check.

## `NextBattery`

Timed batteries: the message that a battery spawned (to everyone, no place), the match clock, and the mode's period.
No HUD shows the rule's due time (`m_next_spawn_time_ms`); the bots do not read it. A lone mode hides it: its rule brings no
battery home (`ObjectiveMap::clock` says never).

- `MatchView::battery_clock` (the rule's start, `vi_spawn_time` and `vi_spawn_variation`, the batteries announced so far:
  `game/driven.rs` from the world, the stand-in from its rule) → `ObjectiveMap::clock` (the next battery's mark: the rule's
  tick puts battery `k` `k` periods after the start, give or take the variation) → Station (`plays/station.rs`: when to
  go, and that the awaited battery came).

## `KillFeed`

Who killed whom. Blackout hides it.

- `WorldFacts::kills` (the games' own table of who killed whom, exe patch 165; `game/driven.rs`, the stand-in from the same
  count) → `view::KillFeed` (`view/kill_feed.rs`: the kills since the last world, each with its killer or nobody's) → `facts.rs`,
  which gives each death's killer to the lines below.
- `MatchView::deaths` (place and time: the killer's own kill time where the feed can tell it) → the dead-percept
  filter (`know.rs`, `think.rs`, `reflex.rs`), Trade, `view.rs`.
- `threat.kills`, `threat.deaths` (`facts.rs`) → the breach, the commander's threat spots, `concede`.
- `HumanLanes::shown_kills` (`know/lanes.rs`; `learn_humans_as` in `know.rs`) → `thief_lane`.
- The enemy respawn guess (a feed death plus the plain respawn delay: `view.rs`) → `MatchSignals` (`alive_theirs`,
  `enemies_dead`) → the push's wipe window, `tdm_strike.rs`.
- The bot-versus-human duel booking (`facts.rs`) → `skill.duel`.

## `TeammateMarkers`

Teammates' positions and their death spots. Blackout keeps them. A lone mode hides it: a place's side is its own, so it has no mate.

- The mates' feet and hands (`MatchView::team`, `known_place` in `plays/mod.rs`, `friends.rs`) → everywhere a bot asks
  for its mates.
- Teammate death spots (`facts.rs`: `DangerSpot`, losses) → Trade, `traps.rs`, `learn_humans`.

## `Minimap`

Spotted enemies and the charging stations on the minimap. Blackout keeps spotted enemies on the Tab map. Apart from the stations below, the inventory for this
ledger found no input of the bots read from it beyond what the other lines name (the battery marks are their own line); a spotted
enemy is the bot's own sight or a callout (`sense.rs`, `know.rs`).

- Timed batteries: the minimap shows only the stations in play, from the match's start (the rule's `on_match_ready`
  0x315450 lists them, `fill_match_hud_state` 0x315F70 hands them to the HUD, `update_minimap_objects` 0x238CC9 draws
  them). `MatchView::stations_in_play`, the game's own draw from the match id (`mapdata::stations::draw`, checked on
  live recordings: `crates/mapdata/tests/station_draw_recordings.rs`), set once the map is loaded (`game/driven.rs`) →
  Station (`plays/station.rs`: only those stations are waited at).

## `BatteryMarks`

The world marks of the batteries the team has spotted. Blackout keeps the marks on the Tab map only. A lone mode hides it: its
world has no gather rule, so `MatchView::batteries` and `marks` are empty.

- `MatchView::marks` (each battery's spotted mask) → `TeamKnowledge::hud_update_on` (from `facts.rs`) →
  `KnownBattery::hud` → `TeamKnowledge::battery`, the push targets, `batteries_unaccounted`, the spawner checks, Collect,
  `think.rs`, `lost_carrier`, `theft_drop` (`facts.rs`).

## `TheftNotice`

The notice that a battery was taken from a container. Part of the score area: Blackout likely hides it (unconfirmed).
A lone mode hides it: no container, no battery, no theft.

- `TeamKnowledge::thefts` (`record_theft`, from `facts.rs`) → `MatchSignals::since_theft_s`, GuardLead, Intercept,
  Collect, `TeamObjectiveView::enemy_actors` (`Told`), `knew_carrying`, the thief cheat (`cheats.rs`).

## `HitMarkers`

The marker that one's own bullet landed. Blackout hides it.

- The statistics' enemy-hit count (`Bots::hit_markers`) and the victim's last hit (`bullet_hit`) → `wounds.landed` →
  `worth::Known::of_enemies`, the reflex's finishing pushes.

## `TabScreen`

The Tab screen shows time left, kills and streaks, and who is a bot. Blackout hides scores and kill counts.

- Enemy kills and streaks → PairUp, the commander's top-enemy focus.
- The bot flag of a place → `know.rs` (humans' lanes), `MatchSignals`.

## `ResearchUnits`

Research's units under the score bar (the hud movie's `ResearchUnits.as` and `ResearchAlert.as`; the world markers show
the same): each unit's owner, the ring of the capture under way, its time left (whole seconds, rounded up), the swords
when both teams are inside, the "!" when the enemy alone advances, the scores, and the player's own unit drawn larger.
Never how many enemies are inside, nor who. A lone mode hides it: no lone rule has units, and a unit is a team's.

- `view::UnitsShown::of` (`view/research.rs`), from the world's rule at the boundary (`game/driven.rs` `world_facts`,
  the map's `MapMode::research`) as the game makes its own HUD → `WorldFacts::research` → `MatchView::research`. The
  rule's counts and the other team's roster stop there: the view has the time left and the swords they give, and each
  team's own places inside.
- `MatchView::research` → `TeamKnowledge::units` (`know/units.rs`, `UnitBeliefs::read`, from `facts.rs`): each unit from
  the team's side, when its activity began, and an attack on one of ours.
- `UnitsShown::scores` → `MatchView::standing` (Research's score bar) → `ObjectiveMap::score_gap_full_at`.
- `MatchView::research` → `plays::capture` (`plays/capture.rs`): which units are not ours or ours below full (the owner
  and the ring), whether the bot is inside by its team's places (on a stand not inside, it gives the stand up), and our
  capture running (crouched on the stand; `Running::capturing`, the slot rule's `Commit::Finish`).
- `MatchView::research` → `research_plan::plan` (`research_plan.rs`, by the commander, `commander/research_plan.rs`):
  each unit's owner and ring, the scores and the match's time left; with the mode's points table and capture times
  (`research_rule::Params`, which every player knows), the units the team's Captures go for (`TeamOrders::research`).
- `UnitsShown::units[..].own_inside` with the team's places (`research_plan::humans_inside`, the commander's plan
  stage): our living humans inside each unit, as the HUD and the teammates' markers show the team's own places inside; a
  human's unit is our capture in the plan (design 5.6).
- `TeamKnowledge::units` → `UnitBelief::attack` (`know/units.rs`): an attack on one of our units, from the HUD's first
  world of the enemies on it (their "!", or the swords) until it shows neither or the unit is no longer ours →
  `unit_answers::answers` (`unit_answers.rs`, by the commander, `commander/unit_answers.rs`): whether the team answers
  it (one draw an attack), each answerer's notice delay, and who can be there before the timer runs out
  (`TeamOrders::answers`) → `plays::contest` (`plays/contest.rs`): the timer under the unit, to step inside at its end;
  the attack's end, to end.

## `ArtefactOnMap`

Catch the Artifact, and Artifact Hunt while a round is played and the artefact has appeared: the artefact on every player's corner
minimap and Tab map (`docs/notes/catch-the-battery.md`, "Always on the map"; `docs/notes/artefact_hunt.md`): where it lies, with the countdown to its next place under the match clock, or the dot of the player who
carries it, seen or not. The maps show no height. Of the carrier's dot a bot takes the place across and guesses the floor; where the
artefact lies it takes with its height (a player who knows the map's places reads the floor).

- `view::LoneShown::of` (`view/lone.rs`), from the world's rule at the boundary (`game/driven.rs` `world_facts`, the map's
  `MapMode::catch_battery`) → `WorldFacts::lone` → `MatchView::standing` (`Standing::Lone`, `LoneShown::Catch`), read by
  `MatchView::artefact` (`view/artefact.rs`, `ArtefactOnMap`: none while it is not in the world), which does not say of which mode it
  is. A world tells it, so a take or a drop is known to the bots up to a world's gap (about 2 s) after the players' own HUDs show it.
- `MatchView::artefact_carrier` → `know::Marked` (`know/marked.rs`), a side's own record of him, read at every world whether its bot
  lives or not: his dots, whether he stays where he is or comes no nearer to his base, which the maps show too (`Memo::way_home_m`: by the
  way from his dot), and his height as the side knows it. That is where the artefact lay when he took it, then where the side's bot saw or heard him, and from there
  the nearest floor at his dot; not one the bot has had in sight without him for as long as it takes to notice a man. Asked by
  `TeamKnowledge::stays`; `TeamKnowledge::marked_stay` → a place the grenade roll weighs (`reflex/grenade.rs`), and
  `TeamKnowledge::stay_of` → the place Prowl and Intercept come at (`plays/at_stay.rs`: a floor that sees it, and the view held on it over
  the last of the walk). A look at a place where a man is expected, never the gun's aim. `TeamKnowledge::shown_at` → `think.rs`: a man seen
  about where the map shows him is noticed as soon as one who moves (`know/noticing.rs`).
- Artifact Hunt: `MatchView::artefact_carrier` → `plays::intercept` (who carries it home; where he is, from the dot below), and
  `HuntMap::carrier_term` (how much slower the artefact makes him, the same for all) → `plays::Ctx::carrier_mps`, the forecast of when he
  gets where, and of the bot's own way home.
- Artifact Hunt: `MatchView::hunt`'s carrier → `PlaceView::carried` (`Carried::Artefact`, `view/carriers.rs` `carried_by`) → every
  question of his hands, his legs and his part in the objective (`body::Carried`, `ObjectiveMap::carries` and beside it), and the
  reckoned body's speed (`BodyTrack::set_carried`; the term is the map's, `HuntMap::carrier_term`).
- `TeamKnowledge::carrier_dot` (`know/minimap.rs`): at each think the dot, on that floor, as a percept of `Source::Hud`, for every other
  side → the bot's own memory: routes and looks, never an aim (`Memory::seen` takes a sight alone).
- `ObjectiveMap::quarry` → `worth.rs` (`Known`, `Why::Actor`): between enemies it sees, the carrier counts nearer.
- `ArtefactOnMap::Lying` → `plays::grab` (where it goes, whether it gets there before the countdown ends, and by `TakeRule` from where the
  mode's own rule takes it); `MatchView::artefact_carrier` → `plays::evade` (the bot has it itself, where holding it wins).
- What a new world shows of it (`ArtefactOnMap::news`: it appeared, was taken, fell, is gone) → `Bots::facts`: the commander of a side with
  jobs about it (`ObjectiveMap::jobs`) gives them at its next poll.
- `RoundShown::of_hunt` (`view/hunt.rs`), from the HUD the rule's own crate makes of the world's rule (`game/driven.rs` `HuntWorld`, the
  map's `MapMode::artefact_hunt`) → `WorldFacts::hunt` → `MatchView::hunt`, read by `MatchView::artefact` as Catch the Artifact's is.

## `HuntRounds`

Artifact Hunt, for both teams alike: whether a round is played, the time to the next respawn wave beside the match time, "Round restarts
in", the fade, the countdown and whether it counts to sudden death, and sudden death's own clock.
Never when the artefact will appear, nor where: that is on no screen. A lone mode has no rounds.

- `RoundShown::of_hunt` → `MatchView::hunt` (`view/rounds.rs`, `RoundShown`): the rule's state stops at the boundary.
- `MatchView::play_now` → `PlayNow::Held` through the fade and the countdown: the bots rest while a player's own game takes no input;
  `MatchView::held_at` → the same for the step an input is made for.
- `RoundShown::placed_anew_by` → `Bots::round_began`: everyone stands at a spawn point, which each player sees as the picture comes back.
- `RoundShown::sudden_death_left_ms` → `MatchView::time_left_s`: sudden death's clock, which the screen shows in place of the match's from
  the countdown to it on; and `MatchView::sudden_death` → `ObjectiveMap::may_respawn` and `ObjectiveMap::last_stand`.
- `MatchView::round_clock` → `ObjectiveMap::enemy_back_at` (the wave the clock counted to when an enemy died).
- The goal beside the score → `ModeRules::rounds_to_win` → `ObjectiveMap::score_gap_full_at`; the bases, which the maps show → `plays::Ctx::home_of`,
  and `MatchView::put_by` → `plays::bring` (where the bot's own carrier puts the artefact in, by the mode's own rule).
- The rounds won by team → `WorldFacts::points` → `MatchView::standing` (`Standing::Teams`), as the other modes' points.

## `HeldTimes`

Catch the Artifact: each player's held time, m:ss, on the Tab list, and the goal of 3:00 in the message at the start.

- `LoneShown::Catch` (`held_ms`, to the whole second as shown; `to_win_ms`) → `ObjectiveMap::progress` → `ObjectiveMap::quarry`
  (how near the carrier is to winning), and → `plays::grab` (how much the bot needs the artefact).

## `LadderKills`

Arms Race: each player's kills that counted for the ladder, on the Tab list: every gun climbed, he has the battery in his hands.

- `LoneShown::Race` (`ladder_kills`) → `ObjectiveMap::progress` → `ObjectiveMap::quarry` (a body with the battery), and
  `PlaceView::carried` of such a body (`view.rs`: the battery is seen in his hands, as a carrier's is) → every reader of a
  battery in the hands (the keep-off of its strike, `carrier_strike.rs`; the bot's own fire, sprint and items), and
  → `ObjectiveMap::wins_by_strike` → `plays::strike` and `drive::strike` (it goes for a strike), `drive::carrier_keep` (the
  others keep farther from it).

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
