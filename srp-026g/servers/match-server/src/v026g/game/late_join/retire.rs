//! Which of the server's bots leave a match being played for the newcomers
//! who take their places ([`Game::replacements`]) and for the players who
//! come back to theirs ([`Game::bots_past_the_fill`]), by the newest trusted
//! world ([`Game::retirement_order`]). When newcomers may come, and when
//! they enter, is the late join's (`late_join.rs`); when a bot comes back,
//! `refill.rs`'s.

use super::*;
use crate::v026g::game::places::{BotPlace, HumanPlace, PlaceState};
use crate::v026g::race::Race;
use crate::v026g::registry;
use session::matchmaking_policy::{BotFill, BotRefill};
use srp_validate::Team;

/// The server's bots that may make room for a newcomer, by the match's
/// sides, as the newest trusted world has them. Every list is in the order
/// they leave in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::v026g::game) enum RetireOrder {
    /// By [`Team::index`].
    Teams([Vec<usize>; 2]),
    Own(OwnOrder),
}

/// [`RetireOrder`] where every player is alone: every bot of the match the
/// world was read for is in one of the two lists. One back since is in
/// neither: [`OwnOrder::make_room`] takes it for one the world does not tell
/// of, and [`Game::bots_past_the_fill`] sees it from the next world on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::v026g::game) struct OwnOrder {
    leave: Vec<usize>,
    stay: Vec<(usize, Stays)>,
}

/// Why a bot of a match where every player is alone does not leave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stays {
    /// It has the most of the match, or as many as the one who has.
    Leads,
    /// It has the objective: the artefact, or the battery of the ladder's
    /// last rung.
    Holds,
    /// The world does not tell its count or its body.
    Unknown,
}

/// A bot of a match where every player is alone, as [`RetireOrder::own`]
/// weighs it.
struct LoneBot {
    place: usize,
    /// How far it is from the nearest living player ([`Game::apart`]);
    /// `None`: not known.
    apart: Option<f32>,
}

impl RetireOrder {
    /// Who leaves first where every player is alone: the lowest by the
    /// mode's own count ([`Race`]). Among equals a dead one before a living
    /// one, then the one farthest from every living player, then the lower
    /// roster place. Never the leader (who shares the lead leads), never the
    /// objective's holder, never one the world does not tell about.
    fn own(race: Option<&Race>, bots: &[LoneBot]) -> Self {
        let mut order = OwnOrder::default();
        let mut free = Vec::new();
        for bot in bots {
            let known = race.and_then(|race| race.runners.get(bot.place));
            match (known, bot.apart) {
                (Some(runner), _) if runner.holds => order.stay.push((bot.place, Stays::Holds)),
                (Some(runner), _) if runner.leads => order.stay.push((bot.place, Stays::Leads)),
                (Some(runner), Some(apart)) => free.push((runner.count, apart, bot.place)),
                (Some(_), None) | (None, _) => order.stay.push((bot.place, Stays::Unknown)),
            }
        }
        free.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
        order.leave = free.into_iter().map(|(_, _, place)| place).collect();
        Self::Own(order)
    }
}

/// Who a match sends out now, of those a leave is wanted of.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Departures {
    pub(super) leaving: Vec<usize>,
    /// Where those leaving are fewer than wanted: the order's bots that may
    /// not leave now ([`Game::hurry_entries`]).
    pub(super) passed_over: Vec<usize>,
}

impl Departures {
    /// The first `count` bots of `order` that `may_leave` now.
    fn of(order: &[usize], count: usize, may_leave: impl Fn(usize) -> bool) -> Self {
        let (mut leaving, mut passed_over): (Vec<usize>, Vec<usize>) =
            order.iter().copied().partition(|&bot| may_leave(bot));
        if leaving.len() >= count {
            passed_over.clear();
        }
        leaving.truncate(count);
        Self { leaving, passed_over }
    }

    /// These and `other`'s.
    fn and(mut self, other: Self) -> Self {
        self.leaving.extend(other.leaving);
        self.passed_over.extend(other.passed_over);
        self
    }
}

impl OwnOrder {
    /// Whether the bot at `place`, in the match, may leave later though not
    /// now: its entry is still to be played, or the world does not tell of it.
    fn may_leave_later(&self, place: usize, may_leave: impl Fn(usize) -> bool) -> bool {
        match self.stay.iter().find(|&&(staying, _)| staying == place) {
            Some(&(_, why)) => why == Stays::Unknown,
            None => !self.leave.contains(&place) || !may_leave(place),
        }
    }

    /// `count` bots make room, each once it `may_leave`; `in_match` are the
    /// match's. The match's places are the cap here: who stays had one already.
    fn make_room(
        &self,
        count: usize,
        in_match: impl IntoIterator<Item = usize>,
        may_leave: impl Fn(usize) -> bool,
    ) -> Replacements {
        let Departures { leaving, .. } = Departures::of(&self.leave, count, &may_leave);
        let over = count - leaving.len();
        if over == 0 {
            return Replacements::Enter { leaving };
        }
        let waited_for: Vec<usize> = in_match
            .into_iter()
            .filter(|&place| self.may_leave_later(place, &may_leave))
            .collect();
        if waited_for.is_empty() {
            Replacements::EnterBeside { leaving, over }
        } else {
            Replacements::Wait { waited_for }
        }
    }
}

/// How a match makes room for the newcomers that caught up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Replacements {
    /// They enter and these bots leave: none, with a place to spare or no
    /// bot to replace.
    Enter { leaving: Vec<usize> },
    /// Where every player is alone: they enter, these bots leave, and the
    /// match is `over` its fill, as each bot left in it leads or holds the
    /// objective ([`Stays`]). A lead can last to the end: waiting for it to
    /// pass would let the newcomers run out of time.
    EnterBeside { leaving: Vec<usize>, over: usize },
    /// No bot can leave safely as the match stands: the newcomers wait, for
    /// these bots among others ([`Game::hurry_entries`]).
    Wait { waited_for: Vec<usize> },
}

/// Who carries Artifact Hunt's artefact, as the rule of a map of these
/// parameters has it: his own state says nothing of it, as it does of a
/// battery (`PlaceWorld::carried`).
fn artefact_carrier(params: &artefact_hunt_rule::Params, rules: &Rules) -> Option<usize> {
    rules.artefact_hunt.as_ref()?.rule(params)?.carrier().map(|place| place.index())
}

/// Who has a place in the match now, for [`Game::replacements`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Playing {
    Human,
    Bot,
}

impl Game {
    /// The latest trusted world is the only source of life, objective,
    /// standing and ticket status. Missing information leaves the bot in
    /// play.
    pub(in crate::v026g::game) fn retirement_order(
        &self,
        checked: &world_validation::Checked,
        rules: Option<&Rules>,
    ) -> RetireOrder {
        let replaces = self.replaces_bots();
        match self.game_mode().sides() {
            Sides::Teams if replaces => {
                let params = self.formed.played.map().artefact_hunt;
                let artefact_with = rules.and_then(|rules| artefact_carrier(params?, rules));
                RetireOrder::Teams(self.team_order(checked, rules, artefact_with))
            }
            Sides::Teams => RetireOrder::Teams(Default::default()),
            Sides::Own if replaces => {
                let race = rules.and_then(|rules| Race::of(self.formed.played.map(), rules));
                let bots: Vec<LoneBot> = self
                    .places
                    .with_driver()
                    .map(|place| LoneBot { place, apart: self.apart(checked, place) })
                    .collect();
                RetireOrder::own(race.as_ref(), &bots)
            }
            Sides::Own => RetireOrder::Own(OwnOrder::default()),
        }
    }

    /// Each team's bots that may leave: the dead, then the living, the one
    /// furthest from its nearest opponent first. Never one with a battery or
    /// `artefact_with` ([`artefact_carrier`]), nor a living one of a team that
    /// respawns no more.
    fn team_order(
        &self,
        checked: &world_validation::Checked,
        rules: Option<&Rules>,
        artefact_with: Option<usize>,
    ) -> [Vec<usize>; 2] {
        let mut order = [Vec::new(), Vec::new()];
        let mut choices = Vec::new();
        for (index, (place, world)) in self.formed.places.iter().zip(&checked.places).enumerate() {
            let (Some(team), Some(world)) = (Team::of(place.team), world) else { continue };
            let Some(motion) = &world.motion else { continue };
            if !self.places.has_driver(index)
                || world.carried.is_some()
                || artefact_with == Some(index)
                || motion.alive && !rules.is_some_and(|rules| rules.team_respawn[team.index()])
            {
                continue;
            }
            let Some(distance) = self.apart(checked, index) else { continue };
            choices.push((distance, team, index));
        }
        choices.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, team, index) in choices {
            order[team.index()].push(index);
        }
        order
    }

    /// How far the player at `place` is from its nearest living enemy
    /// ([`registry::enemies`]), squared: infinite when it is dead, the most a
    /// number holds with no enemy alive. `None`: `checked` does not tell.
    fn apart(&self, checked: &world_validation::Checked, place: usize) -> Option<f32> {
        let own = checked.places.get(place)?.as_ref()?.motion.as_ref()?;
        if !own.alive {
            return Some(f32::INFINITY);
        }
        let [x, y, z] = own.body.as_ref()?.feet();
        let sides = self.game_mode().sides();
        Some(
            checked
                .places
                .iter()
                .enumerate()
                .filter(|&(other, _)| registry::enemies(sides, &self.formed.places, place, other))
                .filter_map(|(_, world)| {
                    let motion = world.as_ref()?.motion.as_ref().filter(|motion| motion.alive)?;
                    let [a, b, c] = motion.body.as_ref()?.feet();
                    Some((a - x).powi(2) + (b - y).powi(2) + (c - z).powi(2))
                })
                .fold(f32::MAX, f32::min),
        )
    }

    /// Who has the place at `index` as `entering` come in: they, and the
    /// bots and players in the match. With the bots' refill off, also a bot
    /// yet to enter and a player whose place is kept, as no bot can make
    /// room for them later.
    fn playing(&self, index: usize, entering: &[usize], clock: u32) -> Option<Playing> {
        let to_come_count = self.settings.timing.bot_refill == BotRefill::Off;
        match self.place_state(index, clock) {
            PlaceState::Bot(BotPlace::In { .. }) => Some(Playing::Bot),
            PlaceState::Bot(BotPlace::Coming(_)) => to_come_count.then_some(Playing::Bot),
            PlaceState::Bot(
                BotPlace::Out { .. } | BotPlace::Returning { .. } | BotPlace::Installing { .. } | BotPlace::Dropped,
            ) => None,
            PlaceState::Human(HumanPlace::In) => Some(Playing::Human),
            PlaceState::Human(HumanPlace::Kept) if to_come_count => Some(Playing::Human),
            PlaceState::Human(HumanPlace::Coming | HumanPlace::Kept | HumanPlace::Away | HumanPlace::Open) => {
                entering.contains(&index).then_some(Playing::Human)
            }
        }
    }

    /// Whether the bot at `place` may be sent out now: it has its driver, and
    /// with the bots' refill on it has entered and every game has played that
    /// entry (a bot just back may not be in a game yet, which would drop its
    /// leave).
    fn may_leave(&self, place: usize) -> bool {
        match self.settings.timing.bot_refill {
            BotRefill::Off => self.places.has_driver(place),
            BotRefill::On { .. } => matches!(
                self.places.bot(place),
                Some(BotPlace::In { entered, .. }) if self.not_played(*entered).is_empty()
            ),
        }
    }

    /// The order of the newest trusted world, if it is fresh enough to go by.
    fn fresh_order(&self, clock: u32) -> Option<&RetireOrder> {
        self.state
            .as_ref()
            .filter(|state| clock.saturating_sub(state.time) <= FRESH_SNAPSHOT_MS)
            .map(|state| &state.retire)
    }

    /// A leave is wanted and waits, among others, for `bots`. Where one's
    /// entry has not been played by every game, so that it may not leave
    /// ([`Self::may_leave`]), and those games were waited for long enough, they
    /// are started again from a world that has it, as for a place that is
    /// entered again ([`Self::restart_behind`]). Only that restart is capped:
    /// the leave still waits until the games have loaded, or are gone. Nothing
    /// with the bots' refill off.
    pub(super) fn hurry_entries(&mut self, bots: &[usize], clock: u32, now: Instant) {
        if self.settings.timing.bot_refill == BotRefill::Off {
            return;
        }
        for &bot in bots {
            let Some(&BotPlace::In { entered, .. }) = self.places.bot(bot) else {
                continue;
            };
            let behind = self.not_played(entered);
            if behind.is_empty() {
                continue;
            }
            // Waited for since the entry; one that has loaded or shown that it goes on since
            // (`Peer::simulating_at`), from then: it does not stand, and may not have had time to show a tick.
            let since_entry = Duration::from_millis(u64::from(clock.saturating_sub(entered)));
            let waited = behind
                .iter()
                .filter_map(|&game| self.peers[game].as_ref()?.simulating_at)
                .fold(since_entry, |waited, at| waited.min(now.saturating_duration_since(at)));
            self.restart_behind(&behind, waited, entered, "a bot's entry", now);
        }
    }

    /// The bots to send out now of a match that has more players in it than
    /// its `fill`: a team's past its size from that team, or where every
    /// player is alone those past the fill in all, of those that may leave
    /// ([`Self::may_leave`]), in the order of the newest trusted world. A side
    /// with none that may waits, and holds up no other.
    pub(super) fn bots_past_the_fill(&self, fill: BotFill, clock: u32) -> Departures {
        let there = (0..self.players()).filter(|&index| self.place_state(index, clock).is_in());
        let is_bot = |index: usize| self.places.bot(index).is_some();
        match (fill, self.fresh_order(clock)) {
            (BotFill::Teams(fill), Some(RetireOrder::Teams(order))) => {
                let mut total = [0; 2];
                let mut bots = [0; 2];
                for index in there {
                    let Some(team) = Team::of(self.formed.places[index].team) else {
                        continue;
                    };
                    total[team.index()] += 1;
                    bots[team.index()] += usize::from(is_bot(index));
                }
                order
                    .iter()
                    .zip(fill.over(total, bots))
                    .map(|(side, count)| Departures::of(side, count, |bot| self.may_leave(bot)))
                    .fold(Departures::default(), Departures::and)
            }
            (BotFill::Own(fill), Some(RetireOrder::Own(order))) => {
                let total = there.clone().count();
                let bots = there.filter(|&index| is_bot(index)).count();
                Departures::of(&order.leave, fill.over(total, bots), |bot| self.may_leave(bot))
            }
            (BotFill::Teams(_) | BotFill::Own(_), _) => Departures::default(),
        }
    }

    /// Resolve a whole admission against the current roster, including any
    /// partial failure. No bot leaves until all required exits are safe.
    pub(super) fn replacements(&self, entering: &[usize], clock: u32) -> Replacements {
        let Some(fill) = self.formed.bots.map(|bots| bots.fill).filter(|_| self.replaces_bots()) else {
            return Replacements::Enter { leaving: Vec::new() };
        };
        let there =
            (0..self.players()).filter_map(|index| Some((index, self.playing(index, entering, clock)?)));
        let order = || self.fresh_order(clock);
        let may_leave = |bot: usize| self.may_leave(bot);
        // Nothing to hurry: no order, a player of no side, or a match no number of bots can make room in.
        let wait = || Replacements::Wait { waited_for: Vec::new() };
        match fill {
            BotFill::Teams(fill) => {
                let mut bots = [0; 2];
                let mut total = [0; 2];
                for (index, who) in there {
                    let Some(team) = Team::of(self.formed.places[index].team) else {
                        return wait();
                    };
                    total[team.index()] += 1;
                    bots[team.index()] += usize::from(who == Playing::Bot);
                }
                let Some(counts) = fill.retire_bots(total, bots) else {
                    return wait();
                };
                if counts == [0; 2] {
                    return Replacements::Enter { leaving: Vec::new() };
                }
                let Some(RetireOrder::Teams(order)) = order() else {
                    return wait();
                };
                let Departures { leaving, passed_over } = order
                    .iter()
                    .zip(counts)
                    .map(|(side, count)| Departures::of(side, count, may_leave))
                    .fold(Departures::default(), Departures::and);
                if leaving.len() < counts.iter().sum() {
                    Replacements::Wait { waited_for: passed_over }
                } else {
                    Replacements::Enter { leaving }
                }
            }
            BotFill::Own(fill) => {
                let (bots, humans): (Vec<_>, Vec<_>) = there.partition(|&(_, who)| who == Playing::Bot);
                match (fill.retire_bots(humans.len(), bots.len()), order()) {
                    (Some(0), _) => Replacements::Enter { leaving: Vec::new() },
                    (Some(count), Some(RetireOrder::Own(order))) => {
                        order.make_room(count, self.places.with_driver(), may_leave)
                    }
                    (Some(_), Some(RetireOrder::Teams(_)) | None) | (None, _) => wait(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::race::fixtures::*;
    use crate::v026g::tests::Bench;
    use session::matchmaking_policy::OwnFill;
    use session::v026g::match_kind::{BotsFrom, MatchKind};
    use session::v026g::pvb::MatchBots;
    use survarium::v026g::loadouts::{BotEquipment, BotTier, RusherKits};
    use survarium::v026g::maps::GameMode;

    /// A bot that has entered, on the stage 0 script.
    fn script_in() -> BotPlace {
        let driver = driven::PlaceDriver::Script(crate::v026g::drive::Drive::new(crate::v026g::drive::stage_0()));
        BotPlace::In { driver, entered: 0 }
    }

    /// Every place of `0..count` a bot, dead: only its count tells it apart.
    fn dead(count: usize) -> Vec<LoneBot> {
        (0..count).map(|place| LoneBot { place, apart: Some(f32::INFINITY) }).collect()
    }

    fn own(race: Option<&Race>, bots: &[LoneBot]) -> OwnOrder {
        match RetireOrder::own(race, bots) {
            RetireOrder::Own(order) => order,
            RetireOrder::Teams(_) => unreachable!("own sides"),
        }
    }

    /// The lowest by the mode's own count leaves first, whatever the kills
    /// say, and the leader never.
    #[test]
    fn the_lowest_by_the_modes_own_count_leaves_first() {
        for (name, race) in [
            ("kills", free_for_all(&[7, 2, 9, 0])),
            ("held", catch_the_battery(&[7_000, 2_000, 9_000, 0], None)),
            ("ladder", arms_race(&[7, 2, 9, 0])),
        ] {
            let order = own(Some(&race), &dead(4));
            assert_eq!(order.leave, [3, 1, 0], "{name}");
            assert_eq!(order.stay, [(2, Stays::Leads)], "{name}");
        }
    }

    /// A human at place 0 leads: every bot may leave. Humans are never in
    /// the order.
    #[test]
    fn a_human_leader_keeps_no_bot_in_the_match() {
        let race = free_for_all(&[9, 2, 5]);
        let bots: Vec<LoneBot> = dead(3).into_iter().skip(1).collect();
        assert_eq!(own(Some(&race), &bots), OwnOrder { leave: vec![1, 2], stay: vec![] });
    }

    #[test]
    fn the_objectives_holder_never_leaves() {
        // The artefact's carrier has held it least.
        let race = catch_the_battery(&[50_000, 0, 9_000, 4_000], Some(1));
        let order = own(Some(&race), &dead(4));
        assert_eq!(order.leave, [3, 2]);
        assert_eq!(order.stay, [(0, Stays::Leads), (1, Stays::Holds)]);
        // The battery's rung is the ladder's top: who is on it has both.
        let order = own(Some(&arms_race(&[4, 30, 29])), &dead(3));
        assert_eq!(order.leave, [0, 2]);
        assert_eq!(order.stay, [(1, Stays::Holds)]);
    }

    /// Among equals: the dead, then the farthest from every living player,
    /// then the lower place. The count goes before all of them.
    #[test]
    fn equals_leave_by_one_fixed_order() {
        let race = free_for_all(&[2, 2, 2, 2, 2, 1, 8]);
        let apart = [Some(9.0), Some(400.0), Some(f32::INFINITY), Some(400.0), Some(f32::INFINITY), Some(1.0), Some(1.0)];
        let mut bots: Vec<LoneBot> =
            apart.into_iter().enumerate().map(|(place, apart)| LoneBot { place, apart }).collect();
        let expected = [5, 2, 4, 1, 3, 0];
        assert_eq!(own(Some(&race), &bots).leave, expected);
        // Whatever order they are looked at in.
        bots.reverse();
        assert_eq!(own(Some(&race), &bots).leave, expected);
    }

    /// Who shares the lead leads; with nothing done yet nobody does.
    #[test]
    fn a_shared_lead_protects_all_of_it_and_no_lead_nobody() {
        let order = own(Some(&free_for_all(&[4, 1, 4])), &dead(3));
        assert_eq!(order.leave, [1]);
        assert_eq!(order.stay, [(0, Stays::Leads), (2, Stays::Leads)]);
        assert_eq!(own(Some(&free_for_all(&[0, 0, 0])), &dead(3)).leave, [0, 1, 2]);
    }

    #[test]
    fn a_bot_the_world_does_not_tell_about_stays() {
        let mut bots = dead(2);
        bots[1].apart = None;
        let race = free_for_all(&[0, 0]);
        assert_eq!(
            own(Some(&race), &bots),
            OwnOrder { leave: vec![0], stay: vec![(1, Stays::Unknown)] }
        );
        // No count read: nobody is known to be the lowest.
        let order = own(None, &dead(2));
        assert_eq!((order.leave.len(), order.stay.len()), (0, 2));
        assert!(order.stay.iter().all(|&(_, why)| why == Stays::Unknown));
    }

    #[test]
    fn newcomers_enter_beside_bots_that_lead_or_hold_and_wait_for_an_unknown_one() {
        let order = OwnOrder {
            leave: vec![3, 1],
            stay: vec![(0, Stays::Leads), (2, Stays::Holds)],
        };
        let all = |_: usize| true;
        let wait = |waited_for: &[usize]| Replacements::Wait { waited_for: waited_for.to_vec() };
        assert_eq!(order.make_room(1, 0..4, all), Replacements::Enter { leaving: vec![3] });
        // One that left meanwhile is passed over.
        assert_eq!(order.make_room(1, 0..3, |bot| bot != 3), Replacements::Enter { leaving: vec![1] });
        assert_eq!(
            order.make_room(3, 0..4, all),
            Replacements::EnterBeside { leaving: vec![3, 1], over: 1 }
        );
        assert_eq!(
            order.make_room(1, [0], |bot| bot == 0),
            Replacements::EnterBeside { leaving: vec![], over: 1 }
        );
        // One in the match whose entry a game has still to play may leave soon: the newcomer waits for it.
        assert_eq!(order.make_room(2, 0..4, |bot| bot != 1), wait(&[1]));
        // So does one back since the world was read, which is in neither list.
        assert_eq!(order.make_room(3, 0..5, all), wait(&[4]));
        // A later world may tell of it: nobody leaves till then.
        let unknown = OwnOrder { leave: vec![1], stay: vec![(0, Stays::Leads), (2, Stays::Unknown)] };
        assert_eq!(unknown.make_room(1, 0..3, all), Replacements::Enter { leaving: vec![1] });
        assert_eq!(unknown.make_room(2, 0..3, all), wait(&[2]));
        assert_eq!(
            unknown.make_room(2, 0..2, all),
            Replacements::EnterBeside { leaving: vec![1], over: 1 }
        );
    }

    /// A game that has just loaded a world from before a bot's entry has had no time to show a tick past it: a leave that
    /// is wanted starts it again only once it has stood for the cap (2 s) since that load.
    #[test]
    fn a_game_that_has_just_loaded_is_not_started_again_for_a_bots_leave() {
        let mut bench = Bench::growing(4, map(GameMode::TeamDeathmatch).id, Settings::default());
        bench.join_all();
        bench.run_long(25_000);
        let (clock, now) = (bench.clock(), bench.now());
        let game = bench.server.games.get_mut(&bench.match_id).unwrap();
        // Place 3 is a bot's, in for 5 s; game 1 has just loaded a world from before that.
        let entered = clock - 5_000;
        game.places.set_bot(3, BotPlace::In { driver: driven::PlaceDriver::Target, entered });
        game.finish_sync(1, entered - 1_000, false, now);
        assert_eq!(game.not_played(entered), [1], "the others have played the entry");
        game.hurry_entries(&[3], clock, now);
        game.hurry_entries(&[3], clock + 1_900, now + Duration::from_millis(1_900));
        assert_eq!(game.resyncs(1), 0, "it has just loaded");
        game.hurry_entries(&[3], clock + 2_000, now + Duration::from_millis(2_000));
        assert_eq!(game.resyncs(1), 1, "it has stood for the cap");
    }

    /// The bot the rule has with the artefact is not in its team's order; while
    /// the artefact lies, every bot is.
    #[test]
    fn the_artefacts_carrier_never_leaves_its_team() {
        use artefact_hunt_rule::{ArtefactView, Event, Rule, Team, Time};
        use survarium::v026g::match_msgs::{players::PlayerState, snapshot::ArtefactHunt};
        // Four dead bodies of two teams, which every world tells of; places 1 to 3 are bots here.
        let mut bench = Bench::growing(4, map(GameMode::TeamDeathmatch).id, Settings::default());
        bench.join_all();
        bench.run_long(25_000);
        let body = PlayerState {
            current_index: 0,
            target_index: 0,
            pickup: weapon_pickup::Record::EMPTY,
            items: vec![1],
            alive: false,
            has_to_die: false,
            look_pitch: 0.0,
            rotation_y: 0.0,
            actions_mask: 0,
            effects: 0,
        };
        bench.clients[0].sim.player_states[..4].fill(Some(body));
        let time = bench.clients[0].clock();
        let world = bench.clients[0].sim.world(time);
        let game = bench.server.games.get_mut(&bench.match_id).unwrap();
        let checked = world_validation::check_kept(&world, time, MAX_PLAYERS, world_validation::Roster::of(&game.formed))
            .expect("a game's world");
        for bot in 1..4 {
            game.places.set_bot(bot, script_in());
        }
        let params = super::super::artefact_hunt_tests::params();
        let order = |rule: &Rule| {
            let rules = Rules { artefact_hunt: Some(ArtefactHunt::of(rule)), ..rules_of(&[0; 4]) };
            let mut order = game.team_order(&checked, Some(&rules), artefact_carrier(&params, &rules));
            order.iter_mut().for_each(|team| team.sort_unstable());
            order
        };
        // The rule from its start till the artefact lies, then taken by place 3.
        let place = artefact_hunt_rule::Place::new(3).unwrap();
        let mut now = Time::from_ms(21_000);
        let mut rule = Rule::new(1).step(&params, Event::Entered { place, team: Team::One, now }).0;
        rule = rule.step(&params, Event::Start { now }).0;
        while !matches!(rule.artefact(&params), ArtefactView::Lying { .. }) {
            now = Time::from_ms(now.ms() + 50);
            assert!(now.ms() < 200_000, "the artefact comes");
            rule = rule.step(&params, Event::Tick { now }).0;
        }
        assert_eq!(order(&rule), [vec![2], vec![1, 3]], "it lies");
        rule = rule.step(&params, Event::Take { place, now }).0;
        assert_eq!(rule.carrier(), Some(place));
        assert_eq!(order(&rule), [vec![2], vec![1]], "place 3 carries it");
    }

    /// A human's state at `index` (none: a server's place) at `clock`, and who has the place as others come in and as its
    /// own player does.
    fn has(game: &Game, index: usize, clock: u32) -> (Option<HumanPlace>, Option<Playing>, Option<Playing>) {
        let human = match game.place_state(index, clock) {
            PlaceState::Human(human) => Some(human),
            PlaceState::Bot(_) => None,
        };
        (human, game.playing(index, &[], clock), game.playing(index, &[index], clock))
    }

    /// With the bots' refill off a player has his place by his game and his seat, and a bot before it enters.
    #[test]
    fn who_has_a_place_goes_by_its_state() {
        use super::super::AdmissionPhase;
        let mut settings = Settings::default();
        settings.timing.bot_refill = BotRefill::Off;
        let mut bench = Bench::growing(4, map(GameMode::TeamDeathmatch).id, settings);
        bench.join_all();
        bench.run_long(25_000);
        let clock = bench.clock();
        let game = bench.server.games.get_mut(&bench.match_id).unwrap();
        let (stays, comes) = (Some(Playing::Human), Some(Playing::Human));
        let held_out = (Some(HumanPlace::Open), None, comes);

        // A player whose game is connected, then one who gave the match up.
        assert_eq!(has(game, 0, clock), (Some(HumanPlace::In), stays, comes));
        game.given_up[0] = true;
        assert_eq!(has(game, 0, clock), held_out);

        // A game that is gone: its player has the place only while his seat stands, and never once he gave it up.
        game.peers[1].as_mut().expect("its game").stage = Stage::Gone;
        game.held_places = 0;
        assert_eq!(has(game, 1, clock), held_out);
        game.held_places = 0b11;
        assert_eq!(has(game, 1, clock), (Some(HumanPlace::Kept), stays, comes));
        assert_eq!(has(game, 0, clock), held_out);

        // A late joiner, connected: coming until he enters or fails.
        game.admissions[2] = Some(LatePlace::Player(Admission::new(Instant::now())));
        assert_eq!(has(game, 2, clock), (Some(HumanPlace::Coming), None, comes));
        game.fail_admission(2);
        assert_eq!(has(game, 2, clock), held_out);
        let mut admission = Admission::new(Instant::now());
        admission.phase = AdmissionPhase::CatchingUp { snapshot_after: 0 };
        admission.enter();
        game.admissions[2] = Some(LatePlace::Player(admission));
        assert_eq!(has(game, 2, clock), (Some(HumanPlace::In), stays, comes));

        // One of the server's: its own state says it, whatever is among the entering.
        let driver = || driven::PlaceDriver::Target;
        game.places.set_bot(3, BotPlace::Coming(driver()));
        assert_eq!(has(game, 3, clock), (None, Some(Playing::Bot), Some(Playing::Bot)));
        game.places.set_bot(3, script_in());
        assert_eq!(has(game, 3, clock), (None, Some(Playing::Bot), Some(Playing::Bot)));
        game.places.left(3, clock);
        assert_eq!(has(game, 3, clock), (None, None, None));
    }

    /// With the bots' refill on a player is in by his place's last roster change and kept for the wait after his leave, and
    /// a group's entry counts those in the match alone.
    #[test]
    fn with_the_refill_on_a_place_is_filled_by_who_is_in() {
        let mut bench = Bench::growing(4, map(GameMode::TeamDeathmatch).id, Settings::default());
        bench.join_all();
        bench.run_long(25_000);
        let clock = bench.clock();
        let game = bench.server.games.get_mut(&bench.match_id).unwrap();
        let (stays, comes) = (Some(Playing::Human), Some(Playing::Human));
        let not_in = |state| (Some(state), None, comes);

        // In comes before given up: his leave is not sent yet.
        game.given_up[0] = true;
        assert_eq!(has(game, 0, clock), (Some(HumanPlace::In), stays, comes));
        game.places.left(0, clock);
        assert_eq!(has(game, 0, clock), not_in(HumanPlace::Open));
        // One who left and has not given up: kept for the wait from his leave, away after it.
        game.places.left(1, clock);
        assert_eq!(has(game, 1, clock + 29_999), not_in(HumanPlace::Kept));
        assert_eq!(has(game, 1, clock + 30_000), not_in(HumanPlace::Away));
        // His game connected again, 20 s on: the wait once more from then.
        game.places.connected(1, clock + 20_000, None);
        assert_eq!(has(game, 1, clock + 49_999), not_in(HumanPlace::Kept));
        assert_eq!(has(game, 1, clock + 50_000), not_in(HumanPlace::Away));

        // A bot counts once its entry is sent.
        let driver = || driven::PlaceDriver::Target;
        game.places.set_bot(3, BotPlace::Coming(driver()));
        assert_eq!(has(game, 3, clock), (None, None, None));
        game.places.set_bot(3, script_in());
        assert_eq!(has(game, 3, clock), (None, Some(Playing::Bot), Some(Playing::Bot)));
        game.places.left(3, clock);
        game.places.choose(3, clock).expect("out");
        assert_eq!(has(game, 3, clock), (None, None, None));
    }

    /// A game where every player is alone resolves a newcomer against its
    /// own order. Two of the bench's places are made bots here.
    #[test]
    fn a_newcomer_takes_the_lowest_bots_place_where_every_player_is_alone() {
        let mut bench = Bench::growing(4, map(GameMode::FreeForAll).id, Settings::default());
        bench.join_all();
        bench.run_long(25_000);
        let clock = bench.clock();
        let game = bench.server.games.get_mut(&bench.match_id).unwrap();
        let formed = Arc::make_mut(&mut game.formed);
        formed.kind = MatchKind::WithBots(BotsFrom::Standing);
        // The match was filled to three, so place 3 is the newcomer.
        formed.bots = Some(MatchBots {
            fill: BotFill::Own(OwnFill { start_in_all: 3, cap_in_all: 4 }),
            equipment: BotEquipment::of(BotTier::Low, RusherKits::default()),
        });
        for bot in [1, 2] {
            formed.places[bot].driven = true;
            game.places.set_bot(bot, script_in());
        }
        let mut retire = |kills: &[u16], time: u32| {
            let state = game.state.as_mut().expect("a trusted world");
            state.retire = RetireOrder::own(Some(&free_for_all(kills)), &dead(3)[1..]);
            state.time = time;
            game.replacements(&[3], clock)
        };
        assert_eq!(retire(&[1, 5, 2, 0], clock), Replacements::Enter { leaving: vec![2] });
        assert_eq!(
            retire(&[0, 5, 5, 0], clock),
            Replacements::EnterBeside { leaving: vec![], over: 1 }
        );
        // A world too old to go by.
        assert_eq!(retire(&[1, 5, 2, 0], clock - FRESH_SNAPSHOT_MS - 1), Replacements::Wait { waited_for: vec![] });
        // Below its fill it has a place to spare, whatever the world says.
        game.places.left(1, clock);
        assert_eq!(game.replacements(&[3], clock), Replacements::Enter { leaving: vec![] });
        // The order itself is read from a world: with none of its bodies
        // known, every bot stays.
        let read = game.retirement_order(&world_validation::Checked::default(), Some(&rules_of(&[1, 5, 2, 0])));
        assert_eq!(
            read,
            RetireOrder::Own(OwnOrder { leave: vec![], stay: vec![(2, Stays::Unknown)] })
        );
    }
}
