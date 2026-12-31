//! The map comes to the bots: its tactics made ready, its load run a slice a poll, and the carriers' ways home searched
//! ahead.

use std::sync::Arc;

use mapdata::{Container, Vec3};
#[cfg(test)]
use mapdata::World;

use super::super::side::{Side, Team};
use super::super::tactics::{Tactics, TacticsBase};
#[cfg(test)]
use super::super::hazards;
use super::super::{Bots, Loading, Note, anomalies, artefact_know, carrier_ahead, plays, protection, zone_cost};

impl Bots {
    /// The map's walk grid is built: the tactics (hazards, exits, the
    /// regions) and the containers. 0.15-0.3 s on the big maps on a fast
    /// machine: the match server builds the tactics on a thread of its own
    /// ([`Self::tactics_ready`]). Returns a line for the log.
    #[cfg(test)]
    pub(crate) fn map_ready(&mut self, world: Arc<World>) -> String {
        let line = self.tactics_ready(self.base_on(world));
        // [sliced load] Made at once, as the map's load was: the bots have their map now.
        let parts = self.finish_load_now();
        format!("{line}{parts}")
    }

    /// The base of `world`'s tactics by this match's marking.
    #[cfg(test)]
    pub(crate) fn base_on(&self, world: Arc<World>) -> Arc<TacticsBase> {
        Arc::new(TacticsBase::build(world, hazards::Marking::of(&self.sides.match_wide().hazard)))
    }

    /// [`Self::map_ready`] with the base built ([`TacticsBase::build`] with
    /// this match's `tuning.hazard.margin_m`): the match's tactics on it, by
    /// its mode's sides; the routes, the anomalies' clocks and the
    /// containers, a few ms.
    pub(crate) fn tactics_ready(&mut self, base: Arc<TacticsBase>) -> String {
        let mut tactics = Tactics::of(base, self.rules.mode().sides());
        tactics.spawns.keep_clear(self.sides.match_wide().traps.lone_clear_m);
        std::mem::take(&mut self.layers).attach(&mut tactics);
        self.tracker.set_walker_walls(tactics.walker_walls());
        // The anomalies that switch (level_03's electric pairs, level_02's
        // cloud) run on the match clock from the seed.
        self.bases = protection::Base::of_map(&tactics.world.map);
        let anomalies = anomalies::Anomalies::new(&tactics.world.map, self.static_seed);
        tactics.hazards.attach(anomalies);
        // [bot CPU] The parts off the floors no zone opens, made here at load and not at a commander's first ask.
        let _ = tactics.never_open_parts();
        self.features.artefacts = Some(artefact_know::ArtefactKnow::of(&tactics.world.map));
        // [NV3] The map's links dead in earlier matches: each is shut at its first failure in this match (`dead_links.rs`).
        let carried = self.features.dead_links.attach_map(tactics.dead_links_known(), format!("map {} ({:?})", self.level, self.rules.mode()));
        let has_items = self.rules.mode().objective().has_items();
        self.tracker.set_containers(containers_by_id(&tactics.world.map.containers, self.container_teams, has_items));
        let sides = std::collections::BTreeSet::from_iter(tactics.spawns.sides());
        let summary = format!(
            "{} damage zones over {} floors ({}); exits by side {:?}; human routes by side {:?}",
            tactics.hazards.zones.len(),
            tactics.hazards.marked(),
            tactics.base_exit_fields_line(),
            tactics.exits_by_side(),
            sides
                .iter()
                .map(|side| (*side, tactics.routes_of(*side).count()))
                .collect::<Vec<_>>()
        );
        let summary = match &self.features.artefacts {
            Some(know) => format!(
                "{summary}; {} artefact spots ({} names unlinked)",
                know.spots().len(),
                know.unlinked()
            ),
            None => summary,
        };
        let summary = format!("{summary}; {carried} dead links carried from earlier matches on the map");
        // What the bullet mesh is made of: a file before format 5 gives every face as solid (no material), so the cover
        // tests are the old ones; a v5 file has the armor of the face.
        let census = tactics.world.sight.armor_census();
        let summary = format!(
            "{summary}; bullet mesh {} faces: {} with armor, {} free, {} without a material (solid){}",
            census.total,
            census.armored,
            census.free,
            census.unknown,
            if census.armored == 0 && census.total > 0 { " [no materials: cover is solid, load format 5 files]" } else { "" }
        );
        // Bots that spawned before the map (built cold) take their side now, from where their first life began.
        let mut late = 0;
        for bot in self.bots.iter_mut().flatten() {
            late += usize::from(bot.side_from_first_life(&tactics));
        }
        let summary = if late > 0 { format!("{summary}; {late} bots spawned before the map, sides read now") } else { summary };
        self.memo = Default::default();
        // [sliced load] The load's work for the memo (the energy cores' ways in, both sides, before any live field; the use
        // stands; the routed crossings' entries), run by the polls before the bots enter. The use stands are made at the
        // game's eyes and the match-wide tuning's use ray, which the tactics carry for every later ask (the tunings are fixed
        // from `Bots::new`), so they are those of the first ask.
        let ray_m = self.sides.match_wide().sense.use_ray_m;
        tactics.use_ray_m = ray_m;
        let asks = self.crossing_asks(&tactics);
        let work = plays::memo::MapLoad::begin(&tactics, asks, plays::memo::stand_eyes(), ray_m, self.load_units()).with_artefact(self.artefact);
        self.loading = Some(Box::new(Loading { tactics, work }));
        format!("{summary}; the map's load runs in the polls before the bots enter")
    }

    /// [sliced load] The map's load run to its end now (the map made at once: the tests' and the bench's [`Self::map_ready`]),
    /// the tactics the bots': the parts of its line.
    #[cfg(test)]
    fn finish_load_now(&mut self) -> String {
        let Some(mut loading) = self.loading.take() else {
            return String::new();
        };
        loading.work.run(&self.memo, &mut loading.tactics, None, 0);
        let parts = loading.work.parts_line(&loading.tactics);
        self.tactics = Some(loading.tactics);
        parts
    }

    /// [sliced load] Advance the map's load by one poll slice before entering bots so the poll that finishes loading
    /// hands the map over before entries are stamped; `Self::poll` skips its own load slice for the same poll.
    pub(crate) fn step_load(&mut self, now: u32) -> Vec<Note> {
        if self.loading.is_none() {
            return Vec::new();
        }
        let mut notes = Vec::new();
        self.load_poll(now, &mut notes);
        self.load_stepped = true;
        notes
    }

    /// [sliced load] A poll's part of the map's load, with a poll's budgets (`plays::memo::MapLoad::run`); once it ends the
    /// tactics are the bots' (from this poll on) and its line is a note. At the start of every poll (`poll`, and the bench's
    /// `timed_poll`).
    pub(crate) fn load_poll(&mut self, now: u32, notes: &mut Vec<Note>) {
        let Some(loading) = self.loading.as_mut() else {
            self.carrier_ahead_poll();
            return;
        };
        if !loading.work.run(&self.memo, &mut loading.tactics, Some(plays::memo::LoadBudget::POLL), now) {
            return;
        }
        let Some(loading) = self.loading.take() else {
            return;
        };
        let text = loading.work.done_line(&loading.tactics);
        self.tactics = Some(loading.tactics);
        notes.push(Note::decision(usize::MAX, now, text));
    }

    /// [carrier ahead] The queue of the carriers' ways home made ahead (`carrier_ahead.rs`), begun on the bots' tactics: the
    /// map's containers and each team's bots' sides. Not while no bot has a side, nor before every bot there is has its
    /// side (`Bot::map_side`, from its first life): the fetches ask with it. A bot that comes later adds its side once it has
    /// it. Whether it is begun.
    fn begin_carrier_ahead(&mut self) -> bool {
        if let Some(ahead) = self.carrier_ahead.as_mut() {
            for bot in self.bots.iter().flatten().filter(|bot| bot.map_side.is_some()) {
                ahead.add_side(bot.side, bot.map_side);
            }
            return true;
        }
        if self.tactics.is_none() {
            return false;
        }
        let mut sides: Vec<(Side, Option<i32>)> = Vec::new();
        for bot in self.bots.iter().flatten() {
            if bot.map_side.is_none() {
                return false;
            }
            if !sides.contains(&(bot.side, bot.map_side)) {
                sides.push((bot.side, bot.map_side));
            }
        }
        if sides.is_empty() {
            return false;
        }
        let ahead = carrier_ahead::CarrierAhead::begin(self.tracker.containers(), &sides);
        self.carrier_ahead = Some(Box::new(ahead));
        true
    }

    /// [carrier ahead] A poll's part of the queue, after the load: the batteries come to lie at new places listed, the ways
    /// the thinks wait for put first, then [`carrier_ahead::POPS_A_POLL`] floors of its searches.
    fn carrier_ahead_poll(&mut self) {
        // Only a mode with a home has carriers; where every player is alone no bot ever has a side to begin with.
        if self.rules.mode().objective().home().is_none() || !self.begin_carrier_ahead() {
            return;
        }
        let (Some(tactics), Some(ahead)) = (self.tactics.as_ref(), self.carrier_ahead.as_mut()) else {
            return;
        };
        ahead.watch(tactics, self.tracker.batteries());
        ahead.put_first(tactics, self.memo.take_carrier_wanted());
        ahead.run(tactics, carrier_ahead::POPS_A_POLL);
    }

    /// [carrier ahead] The queue's line and the ways' (the bench's).
    #[cfg(test)]
    pub(crate) fn carrier_ways_lines(&self) -> Option<String> {
        let tactics = self.tactics.as_ref()?;
        let ahead = self.carrier_ahead.as_ref().map_or_else(|| "no queue".to_owned(), |a| a.line());
        Some(format!("{ahead}; {}", tactics.carrier_ways_line()))
    }

    /// [sliced load] The map's load as the server runs it: [`Self::tactics_ready`] and then polls `poll_ms` apart that run the
    /// load alone, from the clock's 0, until it ends (the bench, before its match begins). The two lines.
    #[cfg(test)]
    pub(crate) fn map_ready_in_polls(&mut self, world: Arc<World>, poll_ms: u32) -> String {
        let line = self.tactics_ready(self.base_on(world));
        let (mut notes, mut clock) = (Vec::new(), 0);
        while self.loading.is_some() {
            clock += poll_ms;
            self.load_poll(clock, &mut notes);
        }
        let done: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
        format!("{line}; {}", done.join("; "))
    }

    /// [sliced load] The map's load's counts, while it runs or once it ran in the polls (none for a load made at once).
    #[cfg(test)]
    pub(crate) fn loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Research's units for the load, with the most priced stands of one any crew's Captures ask a crossing to; none in
    /// another mode.
    fn load_units(&self) -> Option<plays::memo::LoadUnits> {
        let priced_stands = self.sides.crews().map(|crew| plays::capture::priced_stands_asked(&crew.tuning)).fold(0, usize::max);
        self.research_units.map(|params| plays::memo::LoadUnits { params, priced_stands })
    }

    /// [crossing prewarm] The (armour, rule) pairs the routed crossings' entries are made at map load for
    /// ([`plays::memo::MapLoad`]): each bot's present armour and its kits', under its team's rule, and those of the bots a
    /// match without one may get ([`Self::set_coming_armours`]); the armour none where its team's `hazard.zone_pools` is raw
    /// (`Ctx::zone_armour`).
    fn crossing_asks(&self, tactics: &Tactics) -> Vec<(Option<std::sync::Arc<zone_cost::ZoneArmour>>, plays::memo::RoutedRule)> {
        let radius = tactics.world.grid.body().radius;
        let mut asks: Vec<(Option<std::sync::Arc<zone_cost::ZoneArmour>>, plays::memo::RoutedRule)> = Vec::new();
        let mut keys: Vec<(u64, plays::memo::RoutedRule)> = Vec::new();
        let mut ask = |armour: &Arc<zone_cost::ZoneArmour>, rule: plays::memo::RoutedRule| {
            let key = (armour.key(), rule);
            if !keys.contains(&key) {
                keys.push(key);
                asks.push((Some(armour.clone()), rule));
            }
        };
        for (place, bot) in self.bots.iter().enumerate() {
            let Some(bot) = bot else { continue };
            let tuning = self.sides.tuning_of(bot.side);
            let rule = plays::memo::RoutedRule::of(&tuning.hazard, radius);
            let kits = self.kit_armours.get(place).map_or(&[][..], Vec::as_slice);
            for armour in std::iter::once(&bot.features.crossing.armour).chain(kits) {
                ask(armour, rule);
            }
        }
        for (side, armour) in &self.coming_armours {
            ask(armour, plays::memo::RoutedRule::of(&self.sides.tuning_to_come(*side).hazard, radius));
        }
        asks
    }
}

/// The map's containers by id, each with its team ([`numbered`]) and where it is used. An id or a team that is not 0 or 1 stops a
/// match whose mode has items. Another mode has no use for a container, and a project copied from a battery map may keep one, which
/// the game data's reader does not read there either (`survarium`'s `ProjectObjects`): it is passed over.
fn containers_by_id(of_map: &[Container], teams: Option<[u8; 2]>, has_items: bool) -> Vec<(Team, Vec3)> {
    let mut containers = Vec::new();
    for container in of_map {
        let Some((id, team)) = numbered(container, teams) else {
            let Container { id, team, .. } = container;
            assert!(!has_items, "the map's container {id} of team {team} (by the game data: {teams:?}): each number is 0 or 1");
            continue;
        };
        if containers.len() <= id {
            containers.resize(id + 1, (Team::First, Vec3::ZERO));
        }
        containers[id] = (team, container.use_point());
    }
    containers
}

/// A container's number and its team: by the game data's `teams` where the match has them, else the map file's. None where either
/// is not 0 or 1.
fn numbered(container: &Container, teams: Option<[u8; 2]>) -> Option<(usize, Team)> {
    let id = usize::try_from(container.id).ok().filter(|&id| id < 2)?;
    let team = teams.map_or(u8::try_from(container.team).ok(), |teams| Some(teams[id]))?;
    Some((id, Team::of(team)?))
}

impl Tactics {
    /// How many exits each side the map's spawns name has ([`Tactics::exits`]), in side order: the map load's "exits by
    /// side" (a side with none gives the other team no exit to hold), and `srp-grid-query`'s line of a map's tactics.
    pub fn exits_by_side(&self) -> Vec<(i32, usize)> {
        std::collections::BTreeSet::from_iter(self.spawns.sides()).into_iter().map(|side| (side, self.exits(side).len())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tactics::tests::field_with;
    use super::super::super::{Arc, Trace, Tuning};
    use super::*;

    /// Two places of either team, each a bot's or a human's by `driven`, on the map.
    fn on_the_map(driven: [bool; 2]) -> Bots {
        let sides = [Side::FIRST, Side::SECOND];
        let mode = survarium::v026g::maps::RuleMode::Batteries;
        let mut bots = Bots::new(0x7A1, mode, 0, &sides, &driven, &[None; 2], Arc::new(Tuning::default()), Trace::none(0));
        bots.map_ready(field_with(|_| {}));
        bots
    }

    /// [carrier ahead] No queue is begun while no bot has a side, and the one begun takes the side of a bot that has its
    /// own only later.
    #[test]
    fn the_carriers_queue_waits_for_a_bots_side() {
        assert!(!on_the_map([false; 2]).begin_carrier_ahead(), "no bot");
        let mut bots = on_the_map([true; 2]);
        assert!(!bots.begin_carrier_ahead(), "no bot has lived yet");
        let second = bots.bots[1].take().expect("a bot");
        bots.bots[0].as_mut().expect("a bot").map_side = Some(0);
        assert!(bots.begin_carrier_ahead());
        bots.bots[1] = Some(second);
        assert!(bots.begin_carrier_ahead());
        let sides = |bots: &Bots| bots.carrier_ahead.as_ref().expect("begun").sides().to_vec();
        assert_eq!(sides(&bots), [(Side::FIRST, Some(0))], "its side of the map is not known yet");
        bots.bots[1].as_mut().expect("a bot").map_side = Some(1);
        assert!(bots.begin_carrier_ahead());
        assert_eq!(sides(&bots), [(Side::FIRST, Some(0)), (Side::SECOND, Some(1))]);
    }

    /// [crossing prewarm] A match without a bot has the crossings of the bots it may get asked at its map's load.
    #[test]
    fn a_match_without_a_bot_asks_the_crossings_of_the_bots_to_come() {
        let mut bots = on_the_map([false; 2]);
        let asks = |bots: &Bots| bots.crossing_asks(bots.tactics.as_ref().expect("the map")).len();
        assert_eq!(asks(&bots), 0, "no bot, none to come");
        bots.set_coming_armours(vec![(Side::FIRST, Default::default()), (Side::SECOND, Default::default())]);
        assert_eq!(asks(&bots), 1, "one armour under one rule");
    }

    fn container(id: i32, team: i32) -> Container {
        Container { position: Vec3::new(id as f32, 0.0, 5.0), team, id, use_shapes: Vec::new() }
    }

    #[test]
    fn a_container_has_the_game_datas_team_else_the_files_and_no_number_but_0_and_1() {
        let of = |id, team, teams| numbered(&container(id, team), teams);
        assert_eq!([of(0, 1, None), of(1, 0, None)], [Some((0, Team::Second)), Some((1, Team::First))]);
        assert_eq!([of(0, 1, Some([0, 1])), of(1, -1, Some([0, 1]))], [Some((0, Team::First)), Some((1, Team::Second))]);
        for (id, team, teams) in [(0, 2, None), (0, -1, None), (2, 0, None), (-1, 0, None), (2, 0, Some([0, 1])), (0, 0, Some([2, 1]))] {
            assert_eq!(of(id, team, teams), None, "container {id} of team {team}, {teams:?}");
        }
    }

    /// A battery map's leftover in a map of another mode, of number 3 or of no team, is passed over; the two of a battery map stand by
    /// their ids in every mode.
    #[test]
    fn a_mode_without_items_passes_over_a_container_it_cannot_number() {
        let left = [container(3, 1), container(1, 0), container(0, 1)];
        let two = [(Team::Second, left[2].position), (Team::First, left[1].position)];
        assert_eq!(containers_by_id(&left, None, false), two);
        assert_eq!(containers_by_id(&left[1..], None, true), two);
        assert_eq!(containers_by_id(&[container(3, 1), container(0, -1)], None, false), []);
    }

    #[test]
    #[should_panic(expected = "the map's container 3 of team 1")]
    fn a_mode_with_items_refuses_a_container_it_cannot_number() {
        containers_by_id(&[container(3, 1)], Some([0, 1]), true);
    }
}
