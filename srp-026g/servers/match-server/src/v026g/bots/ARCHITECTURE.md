# The bots: architecture

Read this before you change the bot code. It says where things are, which way the calls go, the rules every change keeps,
and the steps for the common changes. The design notes behind it are `srp-026g/docs/notes/player_bots*.md`.

## Overview

The bots are server-side players for Player vs Bots. The match server holds one `Bots` (`mod.rs`) per match and polls it
every few milliseconds. A poll builds a `MatchView` from the relayed inputs and the trusted worlds (`view.rs`). Each
team's commander hands every bot a play about every 0.5 s (`commander.rs`, `team.rs`). Each bot then thinks when due
(senses, knowledge, reflex, the play's step: `think.rs`), and its ticks turn the play's intent and the reflex into the
keys and turns a client would send (`drive.rs`, `motor.rs`, `encode.rs`). Orders go down, reports come up. Every number
is the tuning's (`tuning/`), and each bot has its own random numbers (`rng.rs`).

The bench is the test `v026g::bots::tests::real_bot_cost` (`tests/bench.rs`): whole matches on the real maps against a
stand-in game. It prints a decision digest per match (`tests/tallies/decisions.rs`): one hash of every input the bots
made and every note they wrote. Two builds that decide the same print the same digest.

## Codemap

One entry per file directly in `bots/`, and one per subfolder. The headings go from the low layers to the high ones
(see [Layers](#layers)). `tests/architecture.rs` checks that every file and folder has exactly one entry here.

### Foundations: game rules and pure models

- `rng.rs`: each bot's own random numbers (SplitMix64), seeded from the match and the place.
- `curve.rs`: utility scoring: considerations through response curves, multiplied into a play's score.
- `kin.rs`: the bots' model of the client's movement for the keys held (`Kinematics`).
- `geom.rs`: ground geometry the bots share, each helper named by its convention (`compass_deg`, `angle_zx`, `angle_xz`, `yaw_to`, `step_along`, `view_dir`, and the twins `flat_to_segment_hypot` and `flat_to_segment_sqrt`, kept apart for their rounding).
- `pitch.rs`: the view's pitch: the client's `[-1, 1]` unit and the elevation the bots reckon in.
- `jump_arc.rs`: the client's jump arc for the reckoned body, from the jump clip's root.
- `sprint_gates.rs`: what the client's keys cannot do for the reckoned body (no sprint while aiming, reloading, staggered).
- `stamina.rs`: the bot's own reckoning of its stamina bar from the keys it sent.
- `legs.rs`: the client's leg-damage gate on movement.
- `hands.rs`: the client's broken-hands gate on a bot's own weapon.
- `protection.rs`: spawn protection: when an enemy cannot be hurt.
- `hit_kind.rs`: whether a bot's last hit came from an enemy, from its own statistics record.
- `guns.rs`: the weapons as the client has them (rounds, fire rate, trigger, reload) and the rounds a bot carries.
- `recoil.rs`: a weapon's kick as the client moves it, kept for each bot's own weapon.
- `shot_reach.rs`: how far a shot is heard, per weapon, from the game's sound data.
- `arc.rs`: a thrown grenade's flight, first touch and rest, as the client launches it.
- `pockets.rs`: the one reader of a profile's pocket slots (drugs and grenades).
- `pools.rs`: a bot's own health pools as the HUD shows them (body, head, legs, hands, pain, infection).
- `zone_cost.rs`: what walking through a damage zone costs, in the pools the zone's hits take from.
- `clip_tree.rs`: reads the clocks of a player block's saved animation mixing tree.
- `client_walker.rs`: the walk grid's client walker as the shared body model's world.
- `rays.rs`: the bots' rays on the bullet mesh, one function per kind, so the bench counts every ray.
- `encode.rs`: a bot's decisions as the inputs a client would send, on the 50 ms tick grid.

### The match as the bots get it: view, body, map

- `side.rs`: whom a place plays for: a `Side`, read once from the roster's team byte by `game/driven.rs`; a `MatchShape`, into what sides a match is split; a `Crew`, the bots that share a tuning, a difficulty dial and a column of the counts; a `Scope`, the bots that share what they know, which is a side or a `Part` of one; a `Party`, one side of a mission; `Relations`, who is at peace with whom; `Has`, what a side has that a play or a stage of the commander needs.
- `view.rs`: the `view` layer: `Tracker` keeps the match up; a `MatchView` is a copy of one moment that the layers above read.
- `view/`: parts split out of `view.rs`: `view/moment.rs` (the `MatchView` and what is in it), `view/carriers.rs` (who carries a battery), `view/kill_feed.rs` (who killed whom since the last world: `KillFeed`, read from the games' own table), `view/throws.rs` (the grenades and the smoke), `view/things.rs` (a mission's things as the bots know them: `SparedThing`, `ThingStrike`), `view/research.rs` (Research's units as the HUD shows them: `UnitsShown`, made from the world's rule at the boundary), `view/lone.rs` (what the HUD shows of Catch the Artifact and Arms Race: `LoneShown`, made the same way; its tests `view/lone/tests.rs`), `view/artefact.rs` (a mode's one artefact on everyone's maps: `ArtefactOnMap`, and the mode's own rules that take it and put it into a base: `TakeRule`, `PutRule`), `view/rounds.rs` (a match of rounds as the screen shows it: `RoundShown`; whether the games take the players' input now: `PlayNow`, made once a poll), `view/hunt.rs` (Artifact Hunt as the screen shows it, its rounds and its artefact: `HuntShown`, made from the rule's own HUD at the boundary); `view/tests.rs` holds the unit tests.
- `night.rs`: night lighting and darkness sight scaling for mission bots and lamps.
- `night/`: parts split out of `night.rs`: `night/tests.rs`, the unit tests of `night.rs`.
- `body.rs`: where a bot's body is between two worlds: a world's word on it (`Fix`) and the reckoning's own (`Estimate`).
- `body/`: parts split out of `body.rs`: `body/track.rs` (`BodyTrack`: reckoned from its inputs, put right by each world), `body/carried.rs` (what a body has taken up: `Carried`), `body/advance.rs` (one reckoned tick), `body/calm.rs` (the walk of a man whom a mission calls calm, by his clips' metres), `body/kept.rs` (the client's controller kept across the steps, the crouch selector, the flown jump), `body/slide.rs` (a step along the grid's floors), `body/stop.rs` (where the body stops if the keys are let go), `body/press.rs` (the forecast of a jump's press, and `is_up`), `body/counters.rs` (the counts); `body/tests.rs` holds the unit tests.
- `facts.rs`: `impl Bots` for the rest of a trusted world: deaths become danger spots and duels, a lost battery a theft, and a new round ends what the sides knew of the one before.
- `objective.rs`: what a match is won by, asked as questions (`ObjectiveMap`, `TeamObjectiveView`): the one mode seam.
- `objective/`: parts split out of `objective.rs`: `objective/rules.rs` (the modes, `Mode`: `Teams(TeamMode)`, `Mission` or `Lone(LoneMode)`; what each has, `TeamShape`; a match's numbers from its map, `ModeRules` and `LoneGoal`); `objective/tests.rs` holds the unit tests of both.
- `maps.rs`: the maps the bots path on: one `mapdata::World` and `TacticsBase` per project, built off the match loop.
- `maps/`: parts split out of `maps.rs`: `maps/build_map.rs` (one map made: its files read, or built and written), `maps/prebuilt.rs` (the maps built ahead of a release), `maps/relabel.rs` (built files put under new names); `maps/tests.rs` holds the unit tests.
- `maps_cache.rs`: a map pre-build through the shared cache of built maps.
- `layers.rs`: what the match is told of its map besides the walk grid (`MapLayers`: routes, leaves, grass).
- `routes.rs`: the routes humans took, per map, mode and side (the private `bot-routes.json`).
- `leaves.rs`: how much of a man the map's leaves and grass hide, which stop a human's eye but not the bullet mesh.
- `grass.rs`: grass that hides a crouched body from a human but not from the bullet mesh.
- `anomalies.rs`: which anomaly zones are on and when they switch, run on the match clock as the client runs them.
- `hazards.rs`: where the map hurts a body: the damage zones marked on the walk grid's floors.
- `field_source.rs`: the only place that knows how a world shows a live anomaly field (`WorldField`).
- `live_zones.rs`: anomaly fields that appear during a match, a second source of damage zones.
- `live_grenades.rs`: the server's own list of thrown fragmentation grenades, from the throw keys it sees.
- `smoke.rs`: the smoke clouds of a match, what they hide from a bot's eyes, and which of them a bot knows (`KnownClouds`).
- `smoke/`: parts split out of `smoke.rs`: `smoke/plan.rs` (where a bot's smoke goes, the view that throws it, the hold for its cloud), `smoke/tally.rs` (the bench's counts); the unit tests `smoke/tests.rs` and `smoke/scenarios.rs`.

### Ground and ways: paths, searches, spots

- `path.rs`: walkable routes (`Route`, `Waypoint`), and the names other files use of `path/`.
- `path/`: parts split out of `path.rs`: `path/planning.rs` (the searches), `path/pull.rs` (the grid's A* path pulled straight), `path/edit.rs`, `path/follow.rs`, `path/links.rs` and `path/unverified_legs.rs` (`Route`'s methods: made and changed, followed, its links, its legs not tested yet), `path/presses.rs` (how links are pressed), `path/floors.rs` (the floors a walk starts and ends on: `goal_floor`), `path/wall_clear.rs` (a route's corners kept where the capsule fits), `path/counts.rs` (the bench's counts); `path/tests.rs` holds the unit tests.
- `route_filter.rs`: what a route search keeps out besides the tactics' own tests, one owned value per search.
- `trap_clear.rs`: the clearance a way keeps from a bear trap's disc (the route check's one rule) and the off-mesh links a team's trap discs shut to the searches by it (`TrapLinks`).
- `match_spawns.rs`: the spawn points a match plays with (`MatchSpawns`), by its shape: every point by its team, the solo points alone, or none (parties). The one reader of the map's list, but for the build of a map's base (`tactics/base.rs`) and the real client's jump test (`jump_test.rs`), which have no match.
- `doors.rs`: the map's doors as bots know them: the leaves as walls to their eyes and shots, the steps of a route that are shut to each man, and the leaf he would walk into.
- `doors/`: `doors/tests.rs`, the unit tests of `doors.rs`.
- `tactics.rs`: the `tactics` layer: where to stand and how to get there. Plays ask it; they never walk the grid.
- `tactics/`: parts split out of `tactics.rs`: `tactics/base.rs` (a map's base: made, written, read), `tactics/route_search.rs` (the route searches), `tactics/no_way.rs` (what rules a search out before it runs), `tactics/spots.rs` (where to stand), `tactics/way_out.rs` (out of a zone), `tactics/carrier.rs` (a carrier's static way home), `tactics/lines.rs` (the straight lines walked without a route), `tactics/walk_up.rs` (the floors a walk up from a point gets to), `tactics/progress.rs` (how far forward a place is between the spawns); `tactics/tests.rs` holds the unit tests. All but the tests are in the built maps' guard (`tools/checks/bot_map_keys.sh`).
- `crossing.rs`: crossing zones that are on all match, where they are the only way.
- `crossing/`: `crossing/tests.rs`, the unit tests of `crossing.rs`.
- `zone_search.rs`: the cheapest way over the floors of zones that never switch off.
- `escape.rs`: getting out of pockets (floors no walk gets back from).
- `switch_take.rs`: the forecast of a battery take inside an energy core's switching zones.
- `zone_errand.rs`: whether the floors of zones with a known clock are open when a body gets there and for as long as its errand takes, and if not, from when.
- `carrier_home.rs`: a battery carrier's way home, forecast from the take on.
- `carrier_ahead.rs`: the carriers' static ways home, made ahead of the ask in slices of the polls.
- `lane_draw.rs`: a second lane for a long walk, and the draw between the two; the two lanes between two places for nobody in particular (`two_lanes`).
- `lane_ahead.rs`: the one "known lane ahead" test for crossing decisions.
- `dead_links.rs`: the match's dead links: grid jumps and drops that bodies failed too often.
- `unit_spots.rs`: Research's units on the map: each unit's stands (floors inside it a walk gets to, with what zones they are under (`Ground`: none, a band, zones that switch, stood on while they are off, or zones on all match of a known hit, at a price; a zone of no known hit refuses the floor) and their cover) and watch spots (3-10 m off it, with their cover and whether they see the station), made once a match at the map's load (`plays::memo::MapLoad`, with the crossings to its priced stands, so that no commander pass works them out) from the match's units, and the build check `srp-build-maps` runs (`check_built`: every unit has a stand both sides reach). No file, no key. Where a unit's cover stands to see a way the enemy comes in by is its play's: `plays/cover_spot.rs`.
- `unit_spots/`: `unit_spots/tests.rs`, the unit tests of `unit_spots.rs`.
- `unreachable.rs`: the one owner of the goals with no way to them: a bot's (`NoWayMemory`: the goal it holds off and why, those proven, and its failed searches' cool-down) and its team's (`TeamNoWays`).

### Senses and knowledge

Who is left of a mission's group is one question, `think::alert::Watch::mate`: it asks what the group knows (`alert::Group::known`), so a man
who died unseen counts until a mate finds or misses him. `PlaceView::alive` is the truth, which his mates do not have.
In a fight the men call to each other, and whoever does not answer for 5 s is missed. The partners and the plays of a fight ask who is
alive: a man no longer keeps to a partner who fell, and learns no more by it.

- `sense.rs`: what a bot sees and hears at a think: the only way enemy facts reach it besides callouts and cheats. How far its senses reach is one value, `Senses`.
- `sense/`: parts split out of `sense.rs`: `sense/unalarmed.rs` (the senses of a man of a mission's group who neither searches nor fights: `Senses::unalarmed`; how somebody is to be seen: `figure`).
- `cheats.rs`: the small cheats, all here; they give only `Source::Cheat` percepts, which the motor cannot aim at.
- `know.rs`: what a team knows (`TeamKnowledge`), and the names other files use of `know/`. Every enemy fact carries the sense it came by.
- `know/`: parts split out of `know.rs`: `know/memory.rs` (what one bot knows of each enemy: `Source`, `Memory`), `know/noticing.rs` (how long it takes to notice a man, in the open and behind leaves, and when it loses him there: `Noticing`), `know/lanes.rs` (each enemy human's lanes: `HumanLanes`), `know/reach.rs` (how far a word goes among the bots of a scope: `Telling`, `Reach`), `know/region_field.rs` (the danger of the map's regions), `know/units.rs` (the team's belief of Research's units: `UnitBeliefs`, an attack on one of ours), `know/minimap.rs` (the dot of Catch the Artifact's carrier, a percept for every player), `know/marked.rs` (that carrier as a side knows him, read at every world: `Marked`; the one rule of when a man stays where he is: `Trail`; its tests `know/marked/tests.rs`); `know/tests.rs` holds the unit tests.
- `alert.rs`: how alarmed a man of a mission's group is, from calm to fighting (`Awareness`, `Man`), how alarmed his group is (`Group`), and the types their parts share. Pure: signs, calls and times in, new states and what a man calls out.
- `alert/`: parts split out of `alert.rs`: `alert/signs.rs` (what he can sense of an enemy or of a mate's trouble, and how much each sign can do: `SignKind::strength`), `alert/awareness.rs` (the levels and the one function that moves them: `Awareness::step`), `alert/errand.rs` (what he leaves his duty for: `Errand`), `alert/bell.rs` (the bell of a group's site, and who runs to ring it: `Bell`), `alert/withdrawal.rs` (what a man does while his group gives ground: `Withdrawal`), `alert/wreck.rs` (a thing that men are to wreck, by work or by fire, and whose turn it is at work on it: `Job`, `Means`, `Turn`; the turn is given by `commander/wreck.rs`), `alert/man.rs` (a man among his mates: his awareness, and whom of them he waits for: `Man`), `alert/eyes.rs` (how far he sees while he neither searches nor fights, and how soon he is sure of somebody: `Eyes`), `alert/friend.rs` (when a man who goes with the players uses his gun: `SquadFight`), `alert/calls.rs` (what he calls out to his mates), `alert/outing.rs` (how many of a group go to a trouble, and which of them: `Outing`), `alert/times.rs` (moments of the match, how long he stays wary, and the numbers he goes by), `alert/turns.rs` (where a mission's story has had him look while he stands, and the gesture that waits for that turn: `Turns`; `root/turns.rs` drives it), `alert/group.rs` (what a group has been told and what it knows of its men: `Group`; `alert/group/tests.rs`).
- `fairness.rs`: the bench's fairness count: decisions that read an enemy position the team had not sensed in 15 s.
- `threat.rs`: threat spots: where a shooter killed the team's bots from, so routes keep out of his line.
- `threat/`: parts split out of `threat.rs`: `threat/spots.rs` (the spots and what a held one covers), `threat/jobs.rs` (the team's jobs on held spots), `threat/exposure.rs` (a route through covered ground), `threat/counts.rs` (the bench's counts and a job's offers); `threat/tests.rs` holds the unit tests of `threat.rs`.
- `concede.rs`: the team's memory of failed tries on a shooter's area, and when the area is conceded.
- `trap_know.rs`: what a team knows of its bear traps, and the floors its bots keep off.
- `grenade_threat.rs`: stepping out of a live grenade the bot knows of.
- `artefact_know.rs`: what the bots know of the artefact places (knowledge only, no pickup).
- `worth.rs`: what a seen enemy is worth shooting first, beyond how near he is (hurt as the team saw it; a lone rule's quarry).
- `research_plan.rs`: Research's team plan over the units (which units the team's Captures go for, and how many bots each), scored by the points each plan is expected to earn from what the HUD shows; made by the commander (`commander/research_plan.rs`), kept in `TeamOrders::research`, read by `plays::capture`. A human of ours inside a unit is our capture in it: the bots leave his unit to him, cover him or join him.
- `research_plan/`: `research_plan/tests.rs`, the unit tests of `research_plan.rs` (a file of their own: they take Capture's tuned numbers, a layer above the plan).
- `unit_answers.rs`: Research's answers to the attacks on the team's units (whether the team answers an attack, one draw an attack; each answerer's notice delay; the nearest that can be there before the unit falls), from the team's belief of its units (`know/units.rs`, `UnitBelief::attack`); made by the commander (`commander/unit_answers.rs`), kept in `TeamOrders::answers`, read by `plays::contest`.

### Hands and legs: motor, reflex, unstick

- `motor.rs`: how a bot moves its body, smooth as a player's hands: the tuning (`Feel`), what the motor is told of the body (`Pose`, `Hurt`), and `Motor`.
- `motor/`: parts split out of `motor.rs`: `motor/keys.rs` (the view's turn, the walk keys, standing), `motor/steer.rs` (the point of the route steered at), `motor/walk.rs` (the walk of a route, the sprint, drops), `motor/jump_ahead.rs` (the next jump's line-up and run-up), `motor/press.rs` (its press and tries), `motor/forecast.rs` (the forecast press), `motor/landing.rs` (after a jump), `motor/hop.rs` (the hop on rising ground), `motor/counters.rs` (the counts), `motor/state.rs` (the sub-states of `Motor`); `motor/tests.rs` holds the unit tests.
- `press_plan.rs`: when a route jump is pressed, by the body model's own forecast.
- `jump_carry.rs`: a route jump once pressed is carried through the client's jump clip.
- `walk_off.rs`: the walk-off at release for a shallow drop link.
- `precise.rs`: the motor's precise mode on a thin top (a rail, a wall top).
- `view_schedule.rs`: when a walking bot's view may leave its course.
- `pace.rs`: the calm-stretch sprint gate: walk near a known danger, sprint otherwise.
- `rest.rs`: a body at rest keeps its centre on the floor (it steps in off a lip).
- `apart.rs`: a teammate inside the body: the side to step to.
- `stuck.rs`: a body that does not move: the watches, its spots and the crew's (`CrewGround`), the recovery ladder, the self-kill.
- `stuck/`: parts split out of `stuck.rs`: `stuck/walks.rs` (the walk steps shut to its searches), `stuck/landings.rs` (the jumps and drops given up, their landings shut), `stuck/nowhere.rs` (a player alone stuck beyond doubt gives its life up sooner), `stuck/counts.rs` (the bench's counts); `stuck/tests.rs` holds the unit tests.
- `reflex.rs`: the combat reflex: the order of its think and its tick, `Situation`, `Override`; it may take the legs for a moment to survive.
- `reflex/`: parts split out of `reflex.rs`: `reflex/target.rs` (whom it fights, where it looks), `reflex/matchup.rs` (its weapon against his), `reflex/aim.rs` (the sights, the aim's error), `reflex/fire.rs` (the trigger), `reflex/at_mark.rs` (fire at a thing that a mission's order has him destroy), `reflex/gates.rs` (why a tick fired no shot), `reflex/gun.rs` (the rounds and the reload), `reflex/leash.rs` (a Research capturer's leash: its cover and legs keep to its unit's stands), `reflex/legs.rs` (the push and the side steps), `reflex/cover.rs` (the hide and the peek), `reflex/grenade.rs` (the roll and the throw), `reflex/grenade_arc.rs` (where a throw lands), `reflex/smoke.rs` (a smoke throw's steps, the holds), `reflex/stats.rs` (its counts), `reflex/tables.rs` (the recorded players' holds and bursts), `reflex/state.rs` (the sub-states of `Reflex`); `reflex/tests.rs` holds the unit tests.
- `aimpoint.rs`: where on a seen enemy a bot aims, and whether its shot would go clear.
- `aim_settle.rs`: the aim settling with time on target, and the deliberate shot.
- `friends.rs`: holding fire while a teammate, or a thing of the shooter's side, is in the line of fire.
- `stock.rs`: what a bot has to use: its kits' drugs as the HUD shows them (`Pantry`).
- `traps.rs`: the bear-trap habit: its state in a bot (`BotState`), and the names other files use of `traps/`.
- `traps/`: parts split out of `traps.rs`: `traps/habit.rs` (the states and the gate), `traps/plan.rs` (a think), `traps/look.rs` (a tick), `traps/spot.rs` (where a trap goes), `traps/aim.rs` (the look and where the trap lands), `traps/camper_job.rs` (a side's camper trap jobs), `traps/ways_in.rs` (the ways to a held place, and where on them its trap goes), `traps/keep_off.rs` (the trap fields and the searches' filters), `traps/own_route.rs` (a route checked against the team's own traps), `traps/guard.rs` (the motor's guard of them), `traps/tally.rs` (the match-end counts), `traps/counts.rs` (the bench's counts); the unit tests `traps/tests.rs` and `traps/item_eye_tests.rs`.
- `trap_react.rs`: a bot and an enemy trap: the chance to notice it, and shooting it.

### Plays and team jobs

- `plays/`: one file per play, with `plays/mod.rs` (`PlayKind`, `Running`, `Ctx`, `Intent`, `candidates()`, the dispatch), `plays/num.rs` (`Num` and `numbers!`: a play's numbers as constants), `plays/memo.rs` (the plays' map caches), `plays/goals.rs` (shared goal rules), `plays/search_area.rs` (the look spots round a known place, walked by the plays that go looking for someone), `plays/prowl.rs` (what a player alone does all match long: seek, fight, search, sweep; `think.rs` keeps what it saw, heard and walked at every think, whatever play runs), `plays/at_stay.rs` (how a bot comes at a man who stays where he is, whom every map shows: from a floor that sees his place, the view on it; Prowl's and Intercept's; its tests `plays/at_stay/tests.rs`), `plays/intercept/` (`plays/intercept/posts.rs`: where the bots that go for a carrier stand, by their slots; `plays/intercept/armed.rs`: against a carrier who can shoot; `plays/intercept/stays.rs`: against one who stays where he is or does not come, and its tests `plays/intercept/stays/tests.rs`), `plays/press.rs` (what USE is pressed for where the mode has an artefact, to take it or to put it into a base, and the floors that is done from), `plays/approach.rs` (the way to such a floor and the press from it: Grab's and Bring's), `plays/ways_home.rs` (the ways home of a side's carriers that the map keeps, which its own traps stay off), `plays/duty.rs` (what a man of a mission does while nothing is wrong), `plays/sentry.rs` (a man at the post he was given), `plays/round.rs` (a calm man's round, alone or as the second of a pair), `plays/follow.rs` (a friend who goes with the players, in the steps of the nearest), `plays/lead.rs` (a friend who goes a way before the players, at their pace), `plays/left_behind.rs` (a friend who waits by a player's word says now and then that he is still there), `plays/look_into.rs` (a man who has noticed something: he faces it, goes there, looks round, searches the ground), `plays/ground.rs` (the ground for a player alone: the whole map's look spots and when a bot last saw the ground at each, for Prowl's sweep; walks over the map's regions and whether a place has two ways out, for Evade's legs), `plays/objective_way.rs` (a way to an objective by a route humans took, drawn against the direct one: Capture's) and its unit tests (`plays/objective_way/tests.rs`), `plays/tests.rs` (the scenario builder) and `plays/collect/`, the parts of `plays/collect.rs`: `plays/collect/stand.rs` (where it stands and looks), `plays/collect/take.rs` (the presses, and what a failed take leaves), `plays/collect/crossing.rs` (through zones on all match), `plays/collect/take_block.rs` (why a battery is no candidate), `plays/collect/carry.rs` (the carry home), `plays/collect/zone_wait.rs` (the wait for a battery's zones to open), `plays/collect/ways.rs` (the humans' routes out and home) and its unit tests.
- `hunt_spots.rs`: Artifact Hunt on a built map, for `srp-build-maps` (`check_built`): every place of the artefact has a stand both sides reach, every base one its own side reaches, and each side a way home from each place without sprint, and a lane for those who go ahead of its carrier or cut him off, or the build fails; it fails too where no bot goes for more than one place in three, for a place in zones that are on all match is left by whoever would not come home from it (the plays' own question, `plays/collect/carry.rs` `HealthyMan`). Its report says in how many of the bots' kits one does, which stands lie in ground closed to a side, how much of a way home goes through zones that are on all match, whether it has a second passage, and where a man in closed ground is seen from no open ground. The stands are the plays' (`plays/press.rs` `stands_for`: to take the artefact, and to put it into a base), made at a match's map load. No file, no key.
- `hunt_spots/`: `hunt_spots/tests.rs`, the unit tests of `hunt_spots.rs`.
- `push.rs`: a team behind on points pushes as one, with one target and one group.
- `breach.rs`: the Breach job on a held spot: two crossers and a pinner.
- `group.rs`: grouping up and trading in Team Deathmatch.
- `pincer.rs`: two teammates heading for one objective come in on two lanes.
- `tdm_strike.rs`: a split-angle strike of a team at men, when the mode lets it (`ObjectiveMap::strike_now`): Team Deathmatch's trailing team.
- `carrier_strike.rs`: the strike with a carried battery: when one lands (Arms Race's last rung), and keeping out of an enemy carrier's reach.

### Team, root and the per-poll pipeline

- `mod.rs`: the root: `Bots` (all the match sees of its bots) and its poll (`Bots::poll`), `Bot`, the module list.
- `bangs.rs`: what players have fired and thrown, as the story of a mission hears of it: each shot and each blast once.
- `bangs/`: `bangs/tests.rs`, the unit tests of `bangs.rs`.
- `remembered.rs`: what a man of a mission who has left the match alive still knows when he comes back.
- `seated.rs`: who a man of a mission is to the bots: all that `Bots::seat` is told of him when he has a body, at the start or after
  another man. No other call says it.
- `root/`: the methods of `Bots` and `Bot` by subject (`root/mod.rs` the list): `root/bot.rs` (one bot's own state, its kits and its new life), `root/setup.rs` (what the match gives its bots before it begins), `root/map_load.rs` (the map comes), `root/night.rs` (the night of a mission: the map's lamps and what burns now), `root/guides.rs` (the friends who guide the players past calm enemies ask when a stretch is free), `root/men_ahead.rs` (a group's men run ahead, with all that they go by), `root/readings.rs` (a trusted world's word on one place), `root/calm.rs` (who goes calmly, for the match to tell the games), `root/turns.rs` (whom a mission's story turns to a place or has point at one), `root/alarms.rs` (how alarmed a mission's groups are, for its story, and the players' fight for the men who go with them), `root/doors.rs` (how the match's doors are now, and who asks to have one opened), `root/world_objects.rs` (a world's anomalies, grenades and traps), `root/reports.rs` (the match-end lines); the unit tests `root/live_vision_tests.rs`.
- `bot_state.rs`: the sub-states of `Bot`, by what they are about (its route, its play, its reckoning, ...), each with its start (`new`) and its reset at a new life (`new_life`).
- `fixed/`: `Bots::fixed`, a trusted world's word on one body, as ordered stages (`fixed/mod.rs` holds the list), one file a stage.
- `side_states.rs`: what a match's bots keep by side and by crew, in one owner (`SideStates`): a side's knowledge, orders, signals, cheat and commander clocks (`SideState`), a crew's tuning, difficulty dial, the score's part of its skill and memory of bad ground (`CrewState`), each found by a `SideSlot`. See [Each side's state](#each-sides-state).
- `side_states/`: `side_states/scope_bots.rs`, the bots of one scope, all that a commander's pass reaches (`ScopeBots`).
- `dog.rs`: mission guard dog sensing, alerting, and movement behavior.
- `features.rs`: per-feature state, one line each in sorted lists (`BotFeatures`, `MatchFeatures`, `SideFeatures`).
- `control.rs`: who has a bot's body (`Driver`): its play, the bench's stand-in, or a client test's script.
- `signals.rs`: adjusting the bots during a match: match signals, team modifiers, the skill (the dial, and the skill a life takes from it).
- `score_skill.rs`: what the score adds to a team's skill or takes from it, over the dial: how decided the match is, and the steps there.
- `team.rs`: the commander's rules: rank bands, scores, slots and commitment.
- `commander.rs`: `Bots::commander`, a side's pass that hands out plays, jobs and Breaches.
- `commander/`: the stages of `Bots::commander`, one file each, run in the order of `COMMANDER_STAGES` in `commander.rs`.
- `think.rs`: `impl Bots`: a bot's think when due (`think`) and its ticks (`ticks`).
- `think/`: the stages of a tick (`think/tick.rs` their shared types, `think/tick_*.rs`); `think/alert.rs`, what a man of a mission's group makes of what he senses, and what he and his group keep of it (`alert.rs` has the rules; `think/alert/fallen.rs`: a mate's death; `think/alert/bullets.rs`: a silenced gun's bullet; `think/alert/did.rs`: what he does that the players are told of); `think/smoke_uses.rs`, the think's smoke uses (`smoke_uses`: against an outranging sniper, across a held
  lane). Under `think/`, not `plays/`: it uses the think's `Due` and `share`, and a play naming `think` is a back-edge.
- `search.rs`: the poll's route-search queue (`Searching`): a bounded number of searches and floors a poll, shared by crew (a lane a crew; the lanes never hold more searches under way than a poll goes on with).
- `drive.rs`: a bot's tick (`drive_tick`): the play's intent and the reflex's override through ordered stages into keys.
- `drive/`: the stages of `drive_tick`, one file each, run in the order of `STAGES` in `drive.rs` (`drive/ctx.rs` holds what they share); what the stages call, by subject: `drive/at_doors.rs` (a man at a shut leaf stands, and asks for it), `drive/gait.rs` (how fast the keys may go), `drive/jumps.rs` (a route jump's tick), `drive/lip.rs` and `drive/lip_keys.rs` (the lip guard), `drive/on_foot.rs` (a man on his duty, who leaps and drops nowhere), `drive/pincer_tick.rs`, `drive/riser.rs` (a riser the body is held by), `drive/route_rules.rs` (what a route is asked with, and what is done with the answer), `drive/side_steps.rs` (the fight's side step), `drive/unstick_keys.rs`, `drive/walk_end.rs` (where a walk ends), `drive/watches.rs` (creep, held walk, crouched climb), `drive/ways_out.rs` (out of a zone or a blast); `drive/bench_hooks.rs` (the bench's hooks); `drive/route_search/`: the stages of a granted route search, run in the order of `SEARCH_STAGES` in `drive/route_search.rs` (`drive/route_search/ctx.rs` holds what they share); the unit tests of `drive.rs`: `drive/tests.rs`, `drive/held_tests.rs` and `drive/carrier_tests.rs`.
- `foresight.rs`: what will be in the next seconds, as far as the men of a mission decide it: for a friend who guides the players past them.
- `foresight/`: `foresight/men.rs`: copies of men on their duty that go on by their plays' own code: where each will stand and look; `foresight/passage.rs`: whether a player who sets out now would be noticed on his way.
- `tuning/`: every number the bots go by: one section per area file, `all_off/` (the all-off patch, one file a section) and `report_golden.txt` (the switch report, one entry a line).

### Logs, counters and test tools (they decide nothing)

- `trace.rs`: the decision trace: one JSON line per bot when its play changes and every `trace_every_ms`.
- `switch_log.rs`: the data files and environment switches the bots run on, for the logs.
- `counters.rs`: the counters of the match-end report (`Bots::drift_report`), one row each in `counters!`, and how a count finds its match: the thread's open `Scope`.
- `polls.rs`: what a match's polls and the bots' sight came to, for the match-end log line.
- `accuracy.rs`: the bots' shooting accuracy by bot, weapon class and skill band.
- `hit_share.rs`: the match's hit share by who fired.
- `death_log.rs`: one record per death for the match log and the bot trace.
- `holds.rs`: Catch the Artifact: every hold of the artefact and what came to pass round its holder, for the match-end log line and the bench's `lone sums`; in both modes with an artefact how long it lay with a bot near and nobody of that bot's side offered it, and the log's line about it.
- `nav_log.rs`: the bots' falls and route jumps as lines of the server's log.
- `nav_drift.rs`: a bot's drift between its reckoning and the world, with a likely cause.
- `key_sources.rs`: which stage of the drive tick set each change of the walk and crouch keys.
- `link_time.rs`: test builds only: what a jump link costs in time against cruising.
- `contact.rs`: a walking body pressing into a jamb or a wall face, counted.
- `spawn_check.rs`: the build check of an own-sides map's spawn points (`_8`): a floor under each, and a way off it by the grid's own links onto the main walkable part its points lead to; run by the map build (`maps/build_map.rs`) and over built sets by its ignored test.
- `spawn_check/`: `spawn_check/tests.rs`, the unit tests of `spawn_check.rs` and that run (`real_spawn_points`).
- `route_end.rs`: why a bot's route ended and how old it was (`Bot::end_route`, `Bot::set_route`).
- `bench_cpu.rs`: test builds only: the bench's split of a poll's thread CPU by part.
- `bench_probe.rs`: test builds only: what the bench reads of a bot beside its state (`Bot::bench`), written through `bench!`.
- `bench_work.rs`: test builds only: the bench's deterministic work counters, by crew.
- `cpu_time.rs`: test builds only: the calling thread's CPU time.
- `hold_trace.rs`: test builds only: how the hold plays end.
- `pair_counts.rs`: test builds only: how often the pair and route-start rules changed what a bot did.
- `route_twins.rs`: test builds only: teammates who draw the same human route at nearly the same time.
- `jump_test.rs`: feature `jump-test` only: the jump test for the real client.
- `client_tests/`: feature `client-test` only: client tests run by the server while a person plays (`client_tests/mod.rs` the runner, `client_tests/plan.rs`, `client_tests/step.rs`, `client_tests/run.rs`).
- `tests/`: unit tests, soaks and the bench: `tests/bench.rs` (`real_bot_cost`; its stages in `tests/bench/`), the stand-in game (`tests/standin.rs` and `standin_*`; who sits at each place, of two teams or alone: `tests/seats.rs`), `tests/settings.rs`, `tests/sorted.rs`, `tests/layer_table.rs` (the layers' direction), `tests/tallies/`.

## Layers

From low to high. A layer may use the layers below it, not the ones above.

1. **Foundations**: game rules and pure models (`rng`, `curve`, `kin`, `guns`, `recoil`, `encode`). No bot state.
2. **The match as seen**: `view` (`Tracker`, `MatchView`), `body`, the map data (`maps`, `hazards`, `anomalies`), `objective`.
3. **Ground and ways**: `path`, `route_filter`, `tactics`, crossings and escapes. They answer questions and decide nothing.
4. **Senses and knowledge**: `sense`, `cheats`, `know`, `threat`. Each enemy fact with its source.
5. **Hands and legs**: `motor`, `stuck`, `reflex`, `aimpoint`, `traps`. They carry out an intent.
6. **Plays and team jobs**: `plays/`, `push`, `breach`, `group`, `pincer`. They choose targets.
7. **Team and pipeline**: `team`, `commander`, `think`, `search`, `drive`, `mod.rs`. They call the rest, once a poll.

`tuning/` is read by every layer. The logs, counters and test tools sit beside the layers and decide nothing.

The direction is checked by `tests/layer_table.rs`: a bot file may name no module of a higher layer (a `use`, a
`super::` path from `bots/`, or `crate::v026g::bots::`), save the back-edges its `KNOWN` lists, a list that only shrinks.
A layer is the codemap heading a file stands under; `tuning/` and the logs, counters and test tools are not checked.
A back-edge (a low layer naming a constant or function of a higher one) is a debt to fix by moving the item down a
layer, then dropping its line from `KNOWN`. One of them:

- `path/counts.rs` uses `plays::memo::STOREY_GAP_M` (inside a `#[cfg(test)] impl Gap`).

Fixed so: `CROSS_MPS`, `CROSS_MAX_M` and `ARRIVE_M` live in `tactics.rs`, `CROSS_STEP_M` in `crossing.rs` and `is_up` in
`body/press.rs`, the lowest layer that uses each.

Others, of the 92 `KNOWN` lists (2026-12-14): `know.rs` names `reflex::WeaponKind` and `plays::PlayKind`,
`plays::TargetRef`, `plays::collect::TeamTakes`; `tactics.rs` names `team::GangTally`, `tactics/base.rs` names
`plays::collect::contract_inputs`; `reflex/cover.rs` names `plays::heal::Wish`; `objective.rs` names `know::TeamKnowledge`.

## Each side's state

`SideStates` (`side_states.rs`) is the one owner of what a side's bots share and what a crew's share. A side's state is found by
its `SideSlot`, a crew's by the side's `Crew`; `SideStates::new` makes both. The route searches are shared by crew.

- **The match's shape** (`MatchShape`, `side.rs`): two teams, parties, or every player alone. A side has one (`Side::shape`), which is how
  `SideStates` knows its match's. A mode of the game has one too (`Mode::shape`): two teams, a mission's parties, or every player alone.
  Whoever sets a match up may make parties of another mode's sides instead. A party (`Side::Party`) has mates and no base, and a match as many of them as it names. The rules
  by which two teams' bots differ from the others' hang on the shape.
- **Whose knowledge: the scope** (`Scope`, `side.rs`). What one bot of a scope senses all its bots know, and one commander gives them
  their plays: one `SideState` a scope. A scope is a whole side, but for a party that the match divides in groups (`side::Part`): the guards
  of a camp and the pair on the road are two scopes of one side, and what the one goes through the other does not know
  (`tests/groups.rs`). Who is a foe goes by the side, never by the scope. So
  there are three questions about the others, and each has its own name:
  - who shares what he knows: `Bot::scope` and `PlaceView::scope`, `MatchView::mates_of(scope)`, and for the bots `ScopeBots` (all that a
    commander's pass reaches) and `Bots::bots_of`. A play that counts on a mate, a mate's place on the HUD, what the bots sensed together;
  - who is a foe: `MatchView::is_foe` and `enemies_of`. Whom the bots of a side sense as an enemy, aim at and trap. How two sides stand to each
    other is the match's to say (`Relations`, `side.rs`): teams and players alone are all foes, and so are parties, but for those that
    the match has leave each other alone;
  - who is none: `MatchView::spared_by(side)`, the side's own and whoever leaves it alone. Whom a shot, a grenade or a trap must miss, who
    stands in the way.

  What bots know is never gathered by `bot.side == side`, and `a.side != b.side` says only that two bodies block each other, as they do in the
  game, foes or not.
- **What a mate tells: the reach** (`know/reach.rs`). What a scope knows (`TeamKnowledge`) is there for all its bots. What goes into
  a bot's own memory or turns his head because a mate told him is a `Word`: a callout, a mate's death by the kill feed, "shot from there".
  Who hears it is one question, `TeamKnowledge::reach`. A whole side has its radio: all of them hear all of it. The men of a group have
  their voices alone (`Telling::Voice`): only a shout, only those near. `MatchView::deaths` is the whole match's kill feed, so a play that
  reads a mate's death there asks the reach first.
- **Slots.** Two teams: a slot a team, by its index, both made also for a team with no bot. Else a slot for each side with a
  bot, in the order of their first bots' places (every player alone: a slot a bot), and none for a side of people alone: nobody there
  asks it.
- **Crews.** The bots that play by one tuning and share the difficulty dial and the memory of bad ground (`CrewGround`: the
  stuck spots, the goals proven to have no way, the self-kills of the last minute). Two teams: a team's bots. Parties, and
  every player alone: all the bots, so they share the route searches by turns. Ground flaws are the map's, not a secret of a side. The
  dial goes by what the mode has it read
  (`ObjectiveMap::dial_reads`), each reading with a dead band of its own (`SkillTuning::dial_band`): the K/D against humans, by which
  a team is to be about even with them and the bots of a lone room to lose more duels than they win; in Catch the Artifact the best
  bot's held time over the best human's, and no kill. There it never steps down while a person leads by the whole match's held time.
- **A life's skill** is made in one place (`CrewState::life_skill`) and taken at the spawn (`Bot::take_skill`): the dial's with the
  score's part (`score_skill.rs`; the commander's stage of that name looks at the score, two teams only). It is two numbers. A side
  behind gains in both; a side ahead loses in the first alone. `Bot::skill` is the aim's and the reactions' (the hit rate, the
  noticing, the turn). `Bot::tactics_skill` is what the advanced tactics' shares, the grenades, the smokes, the traps and the squad's
  second throw go by; its type (`TacticsSkill`) keeps the aim's from being read there. Both parts are 0 in every bench run whose
  patch does not name them (`Tuning::bench`).
- **A side** (`SideState`): what it knows (`TeamKnowledge`), its modifiers and signals, its features (`SideFeatures`), its cheat
  clock (none for a side without a base: no cheat percept), whose lanes its trap habit reads (`LaneSource::of`: a team the enemy humans'
  while one is in the match, any other side always every enemy's), its commander's clock (`CommanderClock`, `commander/clock.rs`; a
  wake-up goes through `CommanderClock::wake`), the plays an interrupter suspended.
- **When a side's commander runs** has two rules, by the match's shape (`SideStates::shape`), asked where the poll
  picks the passes (`Bots::commanders`) and in the pass's `clock` stage (`commander/clock.rs`). Two teams: the rule they always had
  (team 1 put off a tick, or pulled half a period early, so the two passes seldom share a poll). Any other match: at most two
  passes a poll, the side due longest first, its due time counted from no earlier than the match's latest pass, so a wake-up to an
  old time (a world's new life) does not put a side ahead of those waiting longer; each side due runs by the `ceil(n / 2)`-th poll.
- **A new round** (a mode of rounds, `view/rounds.rs`). While the screen fades and counts down the bots are held (`PlayNow::Held`, made
  once a poll by `MatchView::play_now`; an input is held by its own step, `MatchView::held_at`): they rest, as before the match's go. The
  world that first shows everyone at a spawn point (`RoundShown::placed_anew_by`) ends the round before for the sides
  (`Bots::round_began` in `facts.rs`, `SideState::round_began`): what a side knows and plans goes, and the match's deaths, but not its traps
  and the ways of the enemies' people. Then each side's commander opens the round once,
  still in the countdown (`CommanderClock::open_again`). A new field of the knowledge or of the threat state goes with the round unless
  its `round_began` keeps it.
- **Each enemy side.** What a death tells the dead's enemies (`facts.rs`: the dead shooter's spots, the breach's kill list, the
  concede memory, the lost carrier) goes to the states of his foes, `SideStates::that_learn_of_a_death`: two teams, the other
  team's; of a party in groups, those of the groups whose men killed him. Who
  killed him is the kill feed's word (`view/kill_feed.rs`); a teammate's kill names no killer to any of them. A human
  killed by bots books the duel once for each crew of his killers (the dial is a crew's). The score the view shows is
  `view::Standing`: two teams' points and respawn rights by `Team`, read by a side as its own (`Standing::points`, none for a
  lone side and a party; the score gap is an `Option`), or the lone rule's own picture (`Standing::Lone`, `LoneShown`), read through
  `ObjectiveMap::progress`.
- **Counts and logs** are kept where they happen (a bot's in the bot, a place's smokes in its place) and summed in a column a crew
  when they are printed: `SideStates::by_crew`, `crew_lines`. A crew has one name in every line (`Crew::name`): "team 0" and
  "team 1", "the match" of parties, "the room", or "crew 0" and "crew 1" where a bench has two arms in a room. A lone human is of
  no crew, so of no
  column. The tests' and the bench's counts are their thread's, not a match's: they take the column of `side::column` and its
  name of `side::column_names`, which know the crews of the match the thread made last.
- **What a side has** is one ladder, `Has` (`side.rs`): the bot itself, mates, a base; each rung has all below it. A side says its own
  (`Side::has`), and a play, a stage and a rule ask it (`Side::has_mates`, `Side::has_base`). It is never concluded from the mode.
- **Rules that two teams' bots do not have yet** (`MatchShape::by_newer_rules`): how a gun is judged by its sights, and the way out for a body
  that stands in a zone. They came with the matches without teams, and two teams' bots keep to the older ones until their own bench of them.
- **What only a team has** takes a `Team`, asked with `Side::team`: a container and the other team's, the HUD's battery marks, a
  Research unit's owner, ring and roster (`view/research.rs`), the spawn points' protection. No line of `bots/` finds the other
  side, or a side's thing, by a team's number (`1 - team`, `team & 1`, `points[team]`): `tests/two_team_lines.rs`; `tactics/`,
  where a side is a map side, is not read.

- **Traps where every player is alone.** The limit of standing traps is the crew's (`TrapTuning::cap_crew`,
  `SideStates::others_standing_traps`): four a team, four a room. No trap within `TrapTuning::lone_clear_m` of a point players
  spawn at, planned or pressed (`traps::spot::may_lie_at_a_solo_point`), and none beside a place its placer stays at: a lone
  bot's trap is on a way others use, it guards no stay. The camper trap's point is where most of the ways from the nearest solo
  points pass (`traps/ways_in.rs`); its jobs are a stage of their own (`commander/lone_traps.rs`, `Runs::WithoutMates`), since a side
  of one opens no jobs on its held spots. It goes only while it may lay the trap, and stays
  at the point a few seconds at most.

**`TeamKnowledge` is not split by the match's shape.** A lone side has the whole struct, and the parts only a team's stages
write (the callouts others hear, `fights`, the push, the strike, the Breaches, the battery and Research parts) stay empty:

- The struct is loose by mode already, not by shape: `stolen`, `loose`, `taking` and `carriers` mean nothing in Team
  Deathmatch, `units` only in Research. A cut by shape would leave that as it is.
- There is no clean seam by shape: `orders` holds the push and the strike (teams) beside the held-spot picture (every side);
  `calls` holds the callouts (teams) beside the shots a side heard itself (every side).
- What keeps those parts empty for a lone side: only the commander's stages that need mates or a base (`Runs::With` in
  `COMMANDER_STAGES`) and the battery and Research readings of `facts.rs` write them, and the plays that read them need the same
  (`Play::needs`). The lone soak checks some of them at the match's end (`lone_players_race_to_the_kills_that_win`): the Breaches,
  the push, the strike, the jobs on held spots, the fights and who runs what.

A full split of `TeamKnowledge` by mode would be a refactor of the know layer of its own.

## The drive tick's stages

`STAGES` in `drive.rs` runs the files of `drive/` in this order. The key trail (`key_sources::Stage`, the `[keys]` lines of
the log) has names of its own for where a tick's keys came from; a stage's line says which it notes.

- `unstick`: the jump watched; an unstick replay's keys end the tick (`drive_tick` notes `Unstick`).
- `reflex_tick`: the reflex's wish.
- `look`: where the view goes.
- `strike`: a body that wins by its strike (Arms Race's last rung), whatever its play: at an enemy near it, and the strike's key.
- `trap_habit`: the bear-trap habit and the reaction to a trap.
- `fight_legs`: the reflex's legs.
- `carrier_keep`: out of an enemy carrier's strike.
- `grenade_avoid`: out of a grenade's blast.
- `zone_run`: off a floor a zone hurts on.
- `arrival`: where the walk ends.
- `zone_exit`: out of a zone with no goal to walk.
- `pocket_escape`: out of a pocket first.
- `goal_step`: a straight step or a stand at once, else the `RoutePlan` begins.
- `route_due`: whether the walk is planned again.
- `route_search`: the search and the route it gives. A search granted this tick runs stages of its own, `SEARCH_STAGES`.
- `walk_pace`: pace and gait.
- `leg_check`: the next legs tested before they are walked.
- `route_walk`: the route walked by the motor.
- `motor_keys`: the motor's keys as made (notes `MotorPick` or `MotorOther`).
- `strafe_step`: the fight's side step (notes `SideStep`).
- `apart_step`: a step away from a teammate (notes `Apart`).
- `queue`: behind a teammate ahead (notes `Queue`).
- `calm`: a calm man's straight walk, and the key let go for his stop (notes `Calm`).
- `key_guards`: the lip guard, then the own-trap guard (notes `LipGuard`, `OwnTrap`).
- `stance`: the crouch and the pace's keys (notes `Stance`).
- `reflex_keys`: the reflex's fire and keys, the play's holds and presses (notes `Reflex`).
- `jump_keys`: lining up, the riser, the tick's jump (notes `LiningUp`, `Riser`, `Jump`).

After the stages `drive_tick` has a fixed tail that runs on every path, the unstick's too: the lane's claim, the keys at a
shot's clip end (`Sent`), the carry of a route jump (`Carry`), the legs' gate (`Legs`), the trail itself.

## Rules

### A refactor changes no behaviour

- **Prove it with identical decision digests**: every bench cell (map, mode, size, seed) prints the same `decisions` line
  before and after. Also: the same test count and a clean clippy.
- **The digest proves the test build, not the server.** Production files hold about 1,100 `#[cfg(test)]` attributes and
  220 `bench!` hooks. So a refactor also passes a non-test `cargo check --release` and clippy of
  the lib, and it adds, removes or moves no line across a `#[cfg(test)]` or `#[cfg(not(test))]` boundary, a hook's included.
- **The RNG draw order and the candidate order are behaviour.** Bodies move verbatim. Walk orders are fixed: explicit
  lists, never `inventory` or `linkme` for anything ordered or anything that draws random numbers (those are fine for
  logs, tallies and settings only).
- **No tuning value changes inside a refactor.**
- **Goldens are regenerated with `SRP_WRITE_GOLDEN`, never edited by hand.**
- **Pure moves are separate commits** from any edit, so that `git log --follow` and blame keep working.
- **Test names stay findable.** A wrong `--exact` name runs 0 tests and exits 0. A PR that moves tests keeps their paths
  or rewrites the scripts that name them.

### The quiet-change checklist

A "same behaviour" rewrite can still change the digest. Check each of these in review:

- `max_by` and `max_by_key` return the **last** of equal maxima; `min_by` and `min_by_key` return the **first**; a loop
  with `>` keeps the first.
- Float sums re-associated (`a + b + c` is not `a + (b + c)`).
- `HashMap` and `HashSet` iteration, which is in random order.
- A side effect moved into an extracted call, which can change its order.
- A `&&` or `||` short-circuit made eager.
- A note's text reworded: decision notes are hashed into the digest (`Note.kind` `NoteKind::Log` ones are skipped in
  `Decisions::note`).

### Behaviour

- **General rules only.** No per-map tweaks. Report a change's effect on all the offered maps (`session::v026g::pvb::MAPS`) where behaviour could change.
- **Bots never get dumber.** A behaviour change has its own A/B bench gate (`srp-026g/scripts/bot-bench/`).
- **A switch is for the bench.** Once the bench confirms a fix, it stays ON and the switch and its OFF path go.
- **Plays choose targets; search and drive only report proofs** (a failed search, a shut link). They do not pick a goal.
- **Re-pick only on a proof, and by score.**
- **Check reachability before a search** (`Ctx::reachable` and its siblings in `plays/mod.rs`).
- **One floor snap**: a goal's floor comes from `path::goal_floor`; no second rule puts a point on a floor.
- **Shared rules have one home** (for example `plays/goals.rs`); a targeted rule lives with its play, objective or mode.
- **Map caches live in `plays::memo`** (`Memo`, reached as `Ctx::memo`).
- **Commitment is in the slot rule** (`team.rs`), not in each play.
- **Fairness: enemy actors come only from the side's knowledge** (`TeamObjectiveView::enemy_actors`, `know::Source`).
  A decision that reads an enemy position calls `fairness::read`. `MatchView` holds every enemy's true state; decisions
  must not read it for enemies.
- **HUD inputs are in the ledger** (`HUD-LEDGER.md`): an input a human gets from the HUD is listed there under its element, with
  the modes whose HUD hides it, so that what a mode hides can be taken from the bots too. A new such input gets its entry in
  the same PR.
- **Counts, not constants**: derive a number from the map, the mode or the match (the team size, the batteries left),
  not from a literal that fits one case.
- **Cross-cutting code asks the objective, never the mode** (`ObjectiveMap`), and a number that differs by team mode goes
  through `ObjectiveMap::by_mode` (a `ByMode` holds one of each team mode, so a new one does not compile before each has its
  own; a lone mode has none).

### Parallel work

- **One feature, one new file.** Its wiring is one line in a sorted list, with a test that enforces the sort:
  `mod` lists, the stages' too (`tests/sorted.rs`), `use` lines of `mod.rs` and `tuning/mod.rs` (`tests/sorted_use.rs`), `features.rs`.
- **No tail appends.** Tests go into topic files; goldens keep one item per line; the bench's settings and the route
  tally's `topics()` are sorted by name (`tests/sorted.rs`). Lists whose order is behaviour (`plays!` in `plays/mod.rs`)
  are the exception: there the place is chosen, not the tail by habit.
- **Pure-move PRs** land in quiet windows, announced, and ship their move script so open branches can replay it. A branch
  from before `Bot`, `Motor`, `Reflex` and `TeamKnowledge` had sub-states renames its field accesses with
  `srp-026g/scripts/bot-refactor/split_fields.py` (the README there).

### The ratchet: big files and functions do not grow

`tools/check bot-ratchet` (`srp-026g/scripts/bot-refactor/ratchet.py`) compares the files a branch changed with its
merge-base. It refuses three things:

- a file over 3,000 production lines that has more of them than before (no test code, no `#[cfg(test)]` lines, no comments);
- a production function over 300 lines of code that has more production lines than before. A bench hook in it is free. A
  moved or renamed function is held to its old size;
- a function that is a list of stages now (`commander`, `drive_tick_inner`, `fixed`, `drift_report`, `ticks`,
  `real_bot_cost`) over its own small limit (`SPLIT` in `ratchet.py`).

Smaller files and functions are free up to the limit, and only what your branch changed is looked at. When it refuses:

1. Take the new work out: a function of its own in a file under the limit, a stage, the feature's own module. Or take as
   much out of the big one as you put in.
2. A fix that belongs in the middle of a big function and is worse anywhere else goes in as it is. Say so in a commit message
   of the branch, one line an exception; the refusal prints the line to fill in:

   ```text
   Ratchet-exception: plays/collect.rs step +3: the take is asked again once the door is open
   ```

   The check prints every exception it goes by, and a reviewer reads the reason. The line of a function counts for its file
   too. After the merge the new size is the one the next branch is held to; no list is kept.

## Recipes

### Add a play

Follow `plays/station.rs` or `plays/trap_spot.rs`; `git grep -n "TrapSpot\|trap_spot"` lists every wiring point.

1. Write `plays/<name>.rs` with the parts every play has: `NUMBERS` (its tunable numbers and defaults), `tuning()`
   (`PlayTuning`: rank and considerations), `candidates(cx, out)`, `State`, `start(target, cx, rng)` and
   `step(state, target, cx, rng) -> Step`. A play reads the match only through `Ctx`, hands the body an `Intent`, and
   never sets the bot's play itself.
   After `tuning()` comes its row of the table, `pub const PLAY: Play`: the facts that depend on the kind alone (`family`,
   `seeks_fight`, `holds_angle`, `takes_post`, `keeps_alive`, `attacks_container`, `needs`; each field's doc in `plays/mod.rs`
   says what it means). No field has a default: each is a question about the new play. `needs` is what a side must have for its
   bots to be offered it (`Has`: the bot itself, mates, a base). A play that needs mates says in one line what for: a base stands in
   every match with mates today, so a play that needs one and says mates passes every test.
2. In `plays/mod.rs`:
   - `pub mod <name>;` in the sorted `mod` list;
   - a row `<Name>(<name>),` with the kind's doc **at the end** of `plays! { .. }` (the order decides the scoring order and,
     as a `BTreeMap` key's, the visit order). The macro writes `PlayKind`, `Running`, the dispatch and the table from it.
     `<Name>(<name>, slot)` when its `start` needs the assignment's slot (`guard_lead`).
3. Its numbers (`plays/num.rs`): `super::num::numbers! { <Kind> { /// What it is. FRESH_S = 60.0, .. } }` makes `n::FRESH_S`, read with
   `cx.num(n::FRESH_S)` (a misspelt one does not compile), and the list `NUMBERS`; `fresh_s` is its name in the tuning's JSON.
   A weight per team mode is a `ByMode` with one of each: `cx.num(cx.view.objective().by_mode(WEIGHT)?)` (`plays/crossfire.rs`);
   it is none in a lone mode, so such a play needs mates or a base.
4. The tuning needs no new code: `PlaysTuning::default()` holds every `PlayKind::ALL` entry, and the JSON key is the
   play's snake_case name under `plays`.
5. The compiler asks for the play in each `match` over the kinds (`team.rs`, `pincer.rs`, `lane_draw.rs`, `traps/habit.rs`,
   `plays/goals.rs`, `tuning/tdm.rs`): put it where it belongs. A few conditions use a set once, inline (`matches!`): check
   them too (`git grep -n "PlayKind::Raid"` shows most). A set that a second place needs for the same reason becomes a field
   of `Play`. Add the play to the lists of `the_table_answers_for_every_play` in `plays/tests.rs`.
6. Tests: the play's own tests, and scenarios with the builder in `plays/tests.rs`. A bench line for the play, if any,
   goes in `tests/bench/report_plays.rs`.
7. Bench it as behaviour (an A/B with `srp-026g/scripts/bot-bench/run-ab.sh`).

### Add a team mode

The mode seam is `objective.rs`, with the modes themselves in `objective/rules.rs`. **Do not create `modes.rs`**: it would be a
second mode seam next to `objective.rs`. A mode says its shape: two teams (`TeamMode`, here), a mission's parties (`Mode::Mission`, the
one there is) or every player alone (`LoneMode`, the next recipe).

1. In `objective/rules.rs`: a `TeamMode` variant; its entries in `Mode::ALL` and `TeamMode::ALL`; move its `RuleMode` out of the
   refused arm of `Mode::of_rules`; its row in `TeamMode::shape` (what the mode has; every number is read from the map's
   `MapMode` in `ModeRules::of`, never a literal); arms in `Mode::rules()` and `TeamMode::by_mode()` with its field in `ByMode`
   (the plays that have a number per team mode then need theirs); its stock numbers in the tests' `From<Mode> for ModeRules`.
2. In `objective.rs`: answer every `ObjectiveMap` question for it: `has_items`, `home`, `score`, `may_respawn`, `home_spots`, the body questions
   (`carries`, `keeps_way`, `shaky_slot`, `busy_with_objective`, `escorted`: each the carrier of a battery or of the artefact;
   `wins_by_strike`: Arms Race's last rung; a mode whose
   scoring act is a play's state answers `busy_with_objective` from that play too, through `objective::AtObjective` on
   `plays::Running` (Research's capturer on its stand), a body running it at the objective being busy for the
   commander's jobs and pre-emption, and the others for no body), `refills_on_a_clock`, `clock`,
   `tickets`, `score_gap`,
   `last_stand`, `enemy_back_at`, `jobs`, `carrier_alarm`, `has_strikes`, `strike_now`; and `TeamObjectiveView`. `Mode::routes_of` says whose human routes its
   bots walk.
3. **Items, a home, score and respawn are four questions.** `has_items()` (batteries, carried to a container), `home()` (what a side
   brings the mode's item to: a container, or Artifact Hunt's base), `score()` (items, tickets, points or rounds) and
   `may_respawn(view, side)` (always, while tickets last, or in the waves of a round) each answer one thing, from the mode's
   `TeamShape`. A mode with items but no tickets, or with neither, gets each right by its row; check the callers of each
   (`git grep -n "has_items()\|home()\|score()\|may_respawn"`) for what the new mode means by it. A mode of rounds shows them as a
   `RoundShown` (`view/rounds.rs`), which `MatchView::round_clock` and `MatchView::sudden_death` read.
4. Offer it only once it is benched: the mode gets its row in `session::v026g::pvb::BOT_PLAYS` (`What::team`, or
   `What::Lone` for a version of the free-for-all, and the places it is offered from) and its projects
   (their own lines, or a variant of a benched project) join `crates/session/src/v026g/bot-projects.tsv`; together they
   give `pvb::MAPS`. `registry.rs` takes server bots only in a match against them (`MatchKind::WithBots`), and of those
   refuses one that `pvb::plays` refuses (what it plays, on its map, for the place it was made at), or whose mode
   `ModeRules::of` refuses. `tests/pvb_modes.rs` then fails by name for each place the mode is still missing:
   `Mode::ALL`, `run-ab.sh`'s cells, the mode's row in the lobby's `Modes.tsv`.
5. The new field of `ByMode` does not compile until every play that has a number by mode names its own: a `WEIGHT_<MODE>` in
   the play's `numbers!` and its place in `WEIGHT` (Flank, Crossfire, HoldExit, Cut), and the mode's hold times in `HOLD_S`
   (Crossfire, HoldExit, Cut). Add the mode to `objective/tests.rs`'s `every_play_table_has_every_modes_keys`, which has each mode's
   names written out.
6. The human routes table (`routes.rs`) is keyed by the mode id (`Mode::id`): the new mode has none until the table does.
7. Bench cells: `SRP_BENCH_MAPS=<level>/<mode id>` (the map's `mode.mode`, read by `RuleMode::of_config`); the default
   is `6/2, 1/4, 3/3`. A new-mode PR leaves the Batteries and Team Deathmatch digests identical.

### Add a lone mode

A kit twist is no mode: it is `LoneMode::FreeForAll` with other kits, and nothing here changes for it. How its bots come to
another kit for their next life is `Bots::with_twist` (`root/setup.rs`).

1. In `objective/rules.rs`: a `LoneMode` variant, its entries in `Mode::ALL` and `LoneMode::ALL`, its `RuleMode` out of the refused arm of
   `Mode::of_rules`, its arm in `Mode::rules()`. What wins it is a `LoneGoal`, read from the map in `LoneGoal::of`: an old variant, or
   a new one with its numbers. A map without the number is refused there (`ModeError::NoRule`).
2. What its HUD shows everyone besides the kills is a `view::LoneShown` (`view/lone.rs`), with the number that wins in it:
   `LoneShown::start` makes it empty, the world's word fills it at the boundary (`game/driven.rs`). Never more than a player sees:
   each input gets its entry in `HUD-LEDGER.md`. An artefact on everyone's maps is a `view::ArtefactOnMap`, whichever mode has it: the
   layers above read it by `MatchView::artefact`.
3. The questions of `ObjectiveMap` that differ by lone mode go two ways. `may_respawn`, `wins_by_strike` and `prize_is_held` name each
   `LoneMode`: the compiler asks them. `busy_with_objective`, `progress` and `quarry` go by what the HUD shows (`LoneShown`): the compiler asks them of a
   new variant, but **not of a mode that shares an old one**; read their answers for it yourself. The others hold for every
   lone rule and have one arm: no items, homes, tickets, score gap or number by team mode, and enemies who are never spent.
4. Which plays its bots are offered is the play table's `needs` column, the same for every lone mode. A play for this mode alone asks
   the objective in its own `candidates`.
5. Tests: `a_lone_mode_answers_every_question`, `a_lone_modes_holder_is_busy_with_the_objective` and `a_places_progress_is_the_tab_lists`
   (`objective/tests.rs`), `every_mode_starts_its_matchs_standing` (`view/tests.rs`). `Scenario::field(Mode::Lone(..))` (`plays/tests.rs`) is a
   field where every place is a side of its own.
6. Offer it as a team mode is offered (step 4 above).

### Add a tuning value

1. Find the section: a struct in `tuning/<area>.rs` (for example `PaceTuning` in `tuning/pace.rs`) with
   `#[serde(default, deny_unknown_fields)]`. Add the field with a doc line, and its default in the section's `Default`.
   Use the typed limits of `tuning/limits.rs` (`Metres`, `Positive`, `Span`) or a `check()` listed in
   `Tuning::validate`.
2. A new section is a new file: `mod <area>;` in the sorted `mod` list of `tuning/mod.rs`, one sorted
   `pub use <area>::<Type>;` line per type, and a field on `Tuning`.
3. A switch that the defaults have ON gets its OFF value in its section's `tuning/all_off/<section>.json` (the bench's OFF arm; a new section adds its file and its line to `ALL_OFF` in `tuning/mod.rs`), unless the old
   value is wrong by the game (`KEPT_RIGHT`) or a cheat (`NO_CHEATS`), both in `tuning/mod.rs`. A match-wide key also
   updates `MATCH_WIDE` or `ALL_OFF_MATCH_WIDE` in `tests/match_wide.rs`.
4. Regenerate `tuning/report_golden.txt`: run the test `the_default_tuning_report_is_what_it_was` with
   `SRP_WRITE_GOLDEN=1 -- --nocapture`; it prints the new text, which replaces the file.
5. Read the value from the `Tuning` the code is given. Never `std::env` in the decision path.
6. A bench environment switch is a row in `SETTINGS` in `tests/settings.rs` (an unlisted name panics), where its name
   sorts in its section.
7. A play's own numbers are not here: they go in the play's `NUMBERS`.

### Add a stage

Six passes are ordered lists of stages. The place in the list is behaviour: choose it, and say in the PR why there.

| Pass | The list | A stage is | What the stages share |
| --- | --- | --- | --- |
| a drive tick | `STAGES` in `drive.rs` | `run(ctx) -> ControlFlow<Decision>` in `drive/<name>.rs` | `DriveCtx` (`drive/ctx.rs`) |
| a granted route search | `SEARCH_STAGES` in `drive/route_search.rs` | `run(ctx) -> ControlFlow<()>` in `drive/route_search/<name>.rs` | `SearchCtx` (`drive/route_search/ctx.rs`) |
| a commander pass | `COMMANDER_STAGES` in `commander.rs` | `CommanderPass::stage_<name>` in `commander/<name>.rs` | `CommanderPass` |
| a world's word on a body | `STAGES` in `fixed/mod.rs` | `Bots::fix_<name>` in `fixed/<name>.rs` | `WorldFix` |
| a bot's ticks | the calls in `Bots::ticks` (`think.rs`) | a method of `TickCtx` in `think/tick_<name>.rs` | `TickCtx` (`think/tick.rs`) |
| the bench's report | `REPORT` in `tests/bench/report.rs` | a function in `tests/bench/report_<name>.rs` | `MatchBench` and `Report` |

1. One file for the stage, with a doc line that says what it decides; its `mod` line in the sorted list (`tests/sorted.rs`).
2. Its line in the list of stages.
   A commander stage's line also says in whose passes it runs (`Runs`): of a side that has what it needs (`Runs::With`, with the ladder the
   plays go by), or of a bot without mates (`Runs::WithoutMates`). One that needs mates says what for, as a play does.
3. What it hands on is a field of the pass's context, with a doc that names the stage that writes it. Before that stage the
   field holds a neutral value, so a stage that reads it must stand after the one that sets it. Nothing checks this: look up
   who sets each field you read.
4. `Break` ends the tick or the pass for every stage after it. Mind what they would have done: the fixed tail of
   `drive_tick` still runs, the stages do not.
5. A drive stage that changes the keys notes it: `bot.keying.key_tick.after(key_sources::Stage::<Name>, decision.keys)`, with
   a new name in `key_sources.rs` if none fits. Add its line to "The drive tick's stages" above.

### Add a `Bot` field

1. State of one feature goes in that feature's module: a `State` with `Default`, and one sorted line `name: module::State,` in
   `BotFeatures` (`features.rs`), with `Feature::new_life`, which names each of its fields: reset, or kept (`field: _`).
   `Bot` does not change.
2. State that several parts of the bot read together goes in the sub-state it is about (`bot_state.rs`: `routing`, `playing`,
   `walking`, ...), and only that file changes: the field, its first value in the struct's `new`, its name in the struct's
   `new_life`. `new_life` takes the struct apart without `..`, so it does not compile until the new field is named there:
   reset, or kept over the life (`field: _`, with the reason where it is not plain).
3. `Bot` itself gets a field only for a new sub-state, with its `new` and `new_life` called in `Bot::new` and `Bot::new_life`.
4. `Motor`, `Reflex` and `TeamKnowledge` are grouped the same way (`motor/state.rs`, `reflex/state.rs`, `know.rs`). What only the
   bench reads is a field of `Probe` (`bench_probe.rs`): see "Add a bench hook".

### Add a match-end counter

1. One bot's count lives on the bot (`bot.measured`). The match's is one row of `counters!` in `counters.rs`, in the order of
   the rows' names (`tests/sorted.rs`); the report prints its lines in that order. A plain one is the whole change:
   `steady_creeps: [Count; 2] = "steady creeps" ["ticks", "unparks"],` prints `steady creeps in this match: ticks 12, unparks 3`.
   A line with other words has a reader in `counters.rs` (`=> my_reader`), and a counter of many parts its `parts!` in the
   module that counts.
2. Where the thing happens: `counters::here(|c| c.steady_creeps[0].add(1))`. `here` finds the match by the scope open on the
   thread. `Game::receive`, `Game::poll` and `Game::close` open it, and the bench over a whole match: a count made outside them (a map's
   build on its own thread) is in no report. Work handed to another thread enters the match's scope there (`MatchCounts::enter`).
3. No decision reads a counter. A count only the bench reads is not one of these: "Add a bench counter or a tally" below.

### Add a bench hook

Production code tells the bench something with one line, `bench!(call);` (`mod.rs`). In a test build it is the call; every other
build drops it, arguments included, so the server has nothing of it.

1. One call: no block, no `return`, no `?`. What is longer is a method of `Probe` (`bench_probe.rs`, the bot's field `bench`), or
   a function of `drive/bench_hooks.rs` when it reads the drive's own types. Call the method on `bot.bench`, not on `bot`: the
   route is often borrowed there.
2. It only watches. It takes values and shared references; the only `&mut` is the probe's or a test-only tally's.
3. It calls nothing that takes or moves the bot's state: no `path::end_since_mark`, no `Route::progress`, no draw of its `Rng`.
4. Names are written out (`super::super::stuck::blind::count(0)`): an import only a hook uses is unused in the server's build, and so is
   a value worked out for it alone.
5. A line that changes what a bot does in the bench (a stand-in, an OFF switch, a pinned goal) is never a `bench!`: it is a
   `#[cfg(test)]` of its own, with a comment that says what it changes. So are a `let` that must live on (a CPU span) and a
   gate with a feature in it.

`cfg_boundary.py` counts a hook's lines as test lines: a line moved into or out of one is refused like any other.

### Add a bench counter or a tally

1. Counts kept by production code: a `#[cfg(test)]` module in the feature's own file with a `Count` enum, `NAMES`, a static
   array of atomics and `count()`/`add()`, called through `bench!` (see `in_flight_counts` in `drive/jumps.rs`). Some older ones are
   plain calls to a `count()` that is empty outside test builds (`plays::collect::take_counts`). No decision may read a counter.
2. To print it on the bench's `routes:` line: a function returning `Delta::of(now, show)` in
   `tests/tallies/route/counters.rs`, and one line in `topics()` in `tests/tallies/route/mod.rs`. A topic with its own
   state is its own file there with a `RouteTopic` impl. `topics()` is sorted by the topic's name (`tests/sorted.rs`).
3. A count of the `tests/tallies/owner/` tally: a `Topic` in `tests/tallies/owner/<name>.rs`, its `mod` and `use` lines in
   `tests/tallies/owner/mod.rs`, and one line in `topics()` in `tests/tallies/owner/topic.rs`. Regenerate its golden with
   `SRP_WRITE_GOLDEN=<dir>` and the test `the_counts_of_a_made_up_match_are_what_they_were`.
4. State a feature keeps per bot, match or side: one sorted line `name: module::State,` in a list of `features.rs`, with
   `Feature::new_life` for a bot's: it names each field, reset at a new life or kept.
5. A log-only note must not move the digest: make it with `Note::log` (or `push_as`/`push_once_as` with `NoteKind::Log`
   on the nav log); `Decisions::note` skips it by its kind. A note that a decision follows stays `Note::decision`.

## Proof and bench

- The bench: `cargo test -p match-server --release --lib v026g::bots::tests::real_bot_cost -- --ignored --exact --nocapture`
  with `SRP_MAPDATA_DIR` (map dumps) and `SRP_GAME_DATA` (the server's game data). The cells come from `SRP_BENCH_MAPS`
  (`level/mode,...`), `SRP_BENCH_SIDES` (bots a side), `SRP_BENCH_SEED` and `SRP_BENCH_SECONDS`. Every setting is listed
  in `tests/settings.rs`.
- The digest: each match prints `<project> <n>v<n>: decisions <hash> (<inputs> inputs, <notes> notes)`
  (`Decisions::line`). Equal hashes per cell prove equal decisions. `SRP_TRACE_DECISIONS=<file>` writes every hashed line,
  so two runs' files show where they part.
- A refactor's gate: `srp-026g/scripts/bot-refactor/gate.sh` (the cfg-boundary rule, the bot maps' keys, non-test and test clippy, the unit
  tests, the test names), and a digest run: `run-ab.sh` with `CELLS=cells-digest-smoke.env` per PR or
  `CELLS=cells-digest-checkpoint.env` at a checkpoint (Timed batteries cells included; every cell's decisions and per-tick
  fingerprint, `SRP_BENCH_FINGERPRINT`, identical in both arms).
- The ratchet: `tools/check bot-ratchet`; for a PR into another branch than main, `tools/check --base origin/<branch> bot-ratchet`.
- A/B runs: `srp-026g/scripts/bot-bench/run-ab.sh` runs two builds (or two tunings with `SRP_BENCH_TUNING_A`/`_B`) over
  the same cells; `ab-read.py` prints `identical decisions: N of M` and the scorecard. `offered.env` is the 16-map preset;
  `README.md` there has the steps, `srp-026g/docs/BOT-MAPS-AND-BENCH.md` the data setup.
- The release gate for bot changes is in the root `AGENTS.md` ("Bot safety and release gate").
