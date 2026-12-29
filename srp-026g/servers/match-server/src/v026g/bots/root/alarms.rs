//! How alarmed a mission's groups are: for the story, which asks it (`mission_run::run::World`), for the posts of their sites
//! (`missions::guard`) and for the men who go with the players; and what their men do that the players are told of (`mission_run::tell`).

use std::collections::BTreeSet;
use std::time::Duration;

use mapdata::Vec3;
use mission::Name;
use mission::words::{Alarm, Alert, Bark};

use super::super::alert::{BELL_RUNS, Does, Job, Signal, Task, Time, Where};
use super::super::side::{Part, Scope};
use super::super::think::alert::{Awaited, BotState, Did, Haven, Strike, Watch};
use super::super::view::{Blast, Death, MatchView, Place, SoundKind};
use super::super::{Bot, Bots};

/// In milliseconds: so long after a shot at him a player is still being shot at. It bridges the gaps between the presses
/// of a fight.
const STILL_SHOT_AT_MS: u32 = 2_000;

impl Bots {
    /// What the men of the groups have done since the last call.
    pub(crate) fn take_done(&mut self) -> Vec<Did> {
        self.bots.iter_mut().flatten().flat_map(|bot| bot.features.alert.take_done()).collect()
    }

    /// The bells that men have struck since the last call.
    pub(crate) fn take_strikes(&mut self) -> Vec<Strike> {
        self.bots.iter_mut().flatten().filter_map(|bot| bot.features.alert.take_strike()).collect()
    }

    /// The bot at `place` is to wreck this from now on; none: nothing.
    pub(crate) fn orders_to_wreck(&mut self, place: Place, job: Option<Job>) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.has_job(job);
        }
    }

    /// Records a newly opened mission door for nearby hearing (`S-14`) and unalarmed environmental-sign checks (`S-28`).
    pub(crate) fn note_door_opened(
        &mut self,
        row: mission_rule::DoorRow,
        at: Vec3,
        starts_open: bool,
        by_place: Option<Place>,
        time: u32,
    ) {
        self.tracker.door_opened(row, at, starts_open, by_place, time);
    }

    /// The story sets something off at `at`, at `now` of the match's clock: the men of the groups hear it.
    pub(crate) fn goes_off(&mut self, at: Vec3, now: u32) {
        self.tracker.goes_off(Blast { at, time: now, by: None });
    }

    /// The things at which a man has done his work since the last call: each has lost a life.
    pub(crate) fn take_wrecked(&mut self) -> Vec<Name> {
        let slots: Vec<_> = self.sides.slots().collect();
        let of_slot = |slot| self.sides.state_mut(slot).features.alert.as_mut().map(Watch::take_wrecked);
        slots.into_iter().filter_map(of_slot).flatten().collect()
    }

    /// What the men of one side have shouted since the last call of this reaches the men of the sides allied with it.
    pub(in super::super) fn pass_shouts(&mut self) {
        let slots: Vec<_> = self.sides.slots().collect();
        let mut shouts = Vec::new();
        for &slot in &slots {
            let state = self.sides.state_mut(slot);
            let side = state.side();
            if let Some(watch) = state.features.alert.as_mut() {
                shouts.extend(watch.shouts_to_pass_on().into_iter().map(|said| (side, said)));
            }
        }
        for (side, said) in shouts {
            for &slot in &slots {
                let state = self.sides.state_mut(slot);
                if state.side() != side
                    && self.tracker.relations().are_allies(state.side(), side)
                    && let Some(watch) = state.features.alert.as_mut()
                {
                    watch.hears_an_ally(said);
                }
            }
        }
    }

    /// The things at which men work at `now` of the match's clock, each with the time that the work still takes.
    pub(crate) fn at_work(&self, now: u32) -> Vec<(Name, Duration)> {
        let watches = self.sides.slots().filter_map(|slot| self.sides.state(slot).features.alert.as_ref());
        let works = watches.flat_map(|watch| watch.at_work(Time::of_clock(now)));
        works.map(|(target, left)| (target.clone(), left)).collect()
    }

    /// The things at which men work at `now`, each with the place of the man.
    pub(crate) fn workers(&self, now: u32) -> Vec<(Name, Place)> {
        let watches = self.sides.slots().filter_map(|slot| self.sides.state(slot).features.alert.as_ref());
        let works = watches.flat_map(|watch| watch.workers(Time::of_clock(now)));
        works.map(|(target, man)| (target.clone(), man)).collect()
    }

    /// Who is calling for help by radio: the man who runs to it for his side, until it is reached or he is stopped; and
    /// the man who tells of his camp's order back, until he has spoken or is stopped. A dead man calls no more, whatever
    /// his group knows of him.
    pub(crate) fn callers(&self) -> Vec<Place> {
        let watches = self.sides.slots().filter_map(|slot| self.sides.state(slot).features.alert.as_ref());
        let runners = watches.filter_map(|watch| watch.help()?.signal.runner());
        let reports = |place: Place| self.bots[place].as_ref().is_some_and(|bot| bot.features.alert.is_reporting());
        runners.chain((0..self.bots.len()).filter(|&place| reports(place))).filter(|&place| self.tracker.is_alive(place)).collect()
    }

    /// Who has called for help over a radio since the last call of this, as the plan of his group had him.
    pub(crate) fn take_calls(&mut self) -> Vec<Place> {
        let slots: Vec<_> = self.sides.slots().collect();
        let taken = slots.into_iter().filter_map(|slot| self.sides.state_mut(slot).features.alert.as_mut()?.take_call());
        taken.collect()
    }

    /// Whether the group of the bot at `place` stays on guard for the rest of the run and has settled to it at `now` of the match's clock:
    /// for all that it knows, none of its men looks, searches or fights any more.
    pub(crate) fn has_settled_on_guard(&self, place: Place, now: u32) -> bool {
        self.watch_of(place).is_some_and(|(bot, watch)| {
            let men = self.bots.iter().flatten().filter(|mate| mate.scope() == bot.scope());
            watch.has_settled_on_guard(men, now)
        })
    }

    /// Whether the group of the bot at `place` has been told of an enemy, and is not through with him at `now` of the match's clock.
    pub(crate) fn is_raised(&self, place: Place, now: u32) -> bool {
        self.watch_of(place).is_some_and(|(_, watch)| watch.is_raised(now))
    }

    /// Whether the man of a group at `place` knows of no trouble: he is calm if he lives, and his group does not stand on guard.
    /// None: he is no man of a group on watch.
    pub(crate) fn is_at_ease(&self, place: Place, now: u32) -> Option<bool> {
        let (bot, watch) = self.watch_of(place)?;
        if bot.features.alert.in_scene {
            return Some(true);
        }
        let is_calm = !self.tracker.is_alive(place) || bot.features.alert.level().is_none_or(|level| level == Alert::Calm);
        Some(is_calm && !watch.is_on_guard(now))
    }

    /// A man of `scope` is dead at the hands of `killers`: his mates may hear or see it, and the other groups that stand with him may find him.
    pub(in super::super) fn lies_dead(&mut self, death: &Death, scope: Scope, killers: &[Place], view: &MatchView) {
        let heard_by_group = self.sides.slot(scope).is_some() && {
            let near_bang_m = self.sides.tuning_of(scope).alert.hears.near_bang_m.get();
            self.bots.iter().flatten().any(|bot| {
                bot.scope() == scope
                    && self.tracker.is_alive(bot.place)
                    && view.place(bot.place).is_some_and(|me| me.feet.distance_xz(death.at) <= near_bang_m)
            })
        };
        for slot in self.sides.slots() {
            let state = self.sides.state_mut(slot);
            let (his, others) = (state.scope == scope, view.relations.are_allies(state.side(), scope.side()));
            match state.features.alert.as_mut() {
                Some(watch) if his => watch.learns_of(death, killers, view, heard_by_group),
                Some(watch) if others => watch.has_an_ally_dead(death, killers),
                Some(_) | None => {}
            }
        }
    }

    /// Whether his group counts on the bot at `place`: on one who died and whom nobody has found or missed as on any other. None: as for
    /// [`Self::alert_of`].
    pub(crate) fn is_counted_on(&self, place: Place) -> Option<bool> {
        Some(self.watch_of(place)?.1.counts_on(place))
    }

    /// Whether a man of his group or of one that stands with it lives who does not know of the death of the man at `place`: he can still
    /// find him, or miss him.
    pub(crate) fn is_still_to_be_found(&self, place: Place) -> bool {
        self.sides.iter().any(|state| {
            let lives = |bot: &Bot| bot.scope() == state.scope && self.tracker.is_alive(bot.place);
            state.features.alert.as_ref().is_some_and(|watch| watch.can_still_find(place)) && self.bots.iter().flatten().any(lives)
        })
    }

    /// Distance (m) from the dead man at `place` to the nearest living mate who can still find or miss him.
    /// Returns `None` if nobody living can still find him; falls back to `f64::INFINITY` if still unfound but no
    /// living mate has a world fix yet.
    pub(crate) fn nearest_finder_dist(&self, place: Place) -> Option<f64> {
        if !self.is_still_to_be_found(place) {
            return None;
        }
        let Some(fallen_at) = self.fell_at(place) else {
            return Some(f64::INFINITY);
        };
        let dist = self
            .sides
            .iter()
            .filter_map(|state| {
                if !state.features.alert.as_ref().is_some_and(|watch| watch.can_still_find(place)) {
                    return None;
                }
                self.bots
                    .iter()
                    .flatten()
                    .filter(|bot| bot.scope() == state.scope && self.tracker.is_alive(bot.place))
                    .filter_map(|bot| self.tracker.body(bot.place)?.last_alive().map(|(_, feet)| f64::from(feet.distance_xz(fallen_at))))
                    .min_by(f64::total_cmp)
            })
            .min_by(f64::total_cmp);
        Some(dist.unwrap_or(f64::INFINITY))
    }

    /// The places at which a living bot has fired in the last [`STILL_SHOT_AT_MS`] before `now` of the match's clock.
    pub(crate) fn under_fire(&self, now: u32) -> BTreeSet<Place> {
        let shooters = self.bots.iter().flatten().filter(|bot| self.tracker.is_alive(bot.place));
        shooters.filter_map(|bot| bot.reflex.fired_at(now, STILL_SHOT_AT_MS)).collect()
    }

    /// Where the dead man or player at `place` fell, as he was last reckoned alive. None: he lives, or has never stood anywhere.
    pub(crate) fn fell_at(&self, place: Place) -> Option<Vec3> {
        let dead = Some(place).filter(|&place| !self.tracker.is_alive(place))?;
        self.tracker.body(dead)?.last_alive().map(|(_, feet)| feet)
    }

    /// The bot at `place`, if it is a man of a group on watch.
    fn watch_of(&self, place: Place) -> Option<(&Bot, &Watch)> {
        let bot = self.bots.get(place)?.as_ref()?;
        Some((bot, self.sides.of(bot.scope()).features.alert.as_ref()?))
    }

    /// The men of its group who live, itself among them.
    fn living_mates(&self, bot: &Bot) -> impl Iterator<Item = &BotState> {
        let scope = bot.scope();
        let lives = move |mate: &&Bot| mate.scope() == scope && self.tracker.is_alive(mate.place);
        self.bots.iter().flatten().filter(lives).map(|mate| &mate.features.alert)
    }

    /// How sure of somebody the group of the bot at `place` is at `now` of the match's clock: its alarm or its most aware man who lives,
    /// whichever is higher. A man whose gun still comes up only looks. None: he is no man of a group on watch.
    pub(crate) fn alert_of(&self, place: Place, now: u32) -> Option<Alert> {
        let (bot, watch) = self.watch_of(place)?;
        Some(watch.alert(self.living_mates(bot), now))
    }

    /// The highest that the group of the bot at `place` has been told in the match. A man who was stopped before he told anybody has not
    /// moved it. None: as for [`Self::alert_of`].
    pub(crate) fn was_alarmed(&self, place: Place) -> Option<Alarm> {
        Some(self.watch_of(place)?.1.was_alarmed())
    }

    /// The middle of the safe ground of the man at `place`, whom his group's retreat has sent there and who has got
    /// there. None: it gives no ground, or he is not on it yet.
    pub(crate) fn has_given_ground_to(&self, place: Place) -> Option<Vec3> {
        let (stands, _) = self.on_watch(place)?;
        let withdrawal = self.bots.get(place)?.as_ref()?.features.alert.withdrawal()?;
        withdrawal.haven.has(stands).then(|| withdrawal.haven.middle())
    }

    /// The group of the bot at `place` does this in a fight from now on, the first task first. Whoever has no task does as in a group without a
    /// plan.
    pub(crate) fn plans(&mut self, place: Place, tasks: Vec<Task>) {
        let Some(bot) = &self.bots[place] else {
            return;
        };
        let slot = self.sides.slot_of(bot.scope());
        if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
            watch.plans(tasks);
        }
    }

    /// The group of the bot at `place` gives ground to this from now on, or never.
    pub(crate) fn has_haven(&mut self, place: Place, haven: Option<Haven>) {
        let Some(bot) = &self.bots[place] else {
            return;
        };
        let slot = self.sides.slot_of(bot.scope());
        if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
            watch.has_haven(haven);
        }
    }

    /// The story has sent the bot at `place` somewhere, or not any more: until then it does nothing by the plan of its group.
    pub(crate) fn has_an_order(&mut self, place: Place, has: bool) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.has_an_order(has);
        }
    }

    /// The story has the bot at `place` do this in a fight. None: nothing of its own.
    pub(crate) fn is_told_to(&mut self, place: Place, does: Option<Does>) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.is_told_to(does);
        }
    }

    /// The group `scope` lives at a site with a bell, which hangs at `at`.
    pub(crate) fn hang_the_bell(&mut self, scope: Scope, at: Vec3) {
        let slot = self.sides.slot_of(scope);
        if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
            watch.has_bell(Signal::at(at, BELL_RUNS));
        }
    }

    /// Where the bot at `place` stands and how worried it is. None: it is dead, or no man of a group on watch.
    pub(crate) fn on_watch(&self, place: Place) -> Option<(Vec3, Alert)> {
        let bot = self.bots.get(place)?.as_ref().filter(|_| self.tracker.is_alive(place))?;
        bot.features.alert.on_watch()
    }

    /// The bot at `place` says this kind of thing now.
    pub(crate) fn says(&mut self, place: Place, what: Bark) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.says(place, what, None);
        }
    }

    /// Whether the bot at `place` is currently running the `Shelter` play.
    pub(crate) fn is_sheltering(&self, place: Place) -> bool {
        self.bots
            .get(place)
            .and_then(Option::as_ref)
            .is_some_and(|bot| bot.playing.running.as_ref().is_some_and(|run| run.kind() == super::super::plays::PlayKind::Shelter))
    }

    /// The bot at `place` goes to the radio there and stays at it, or goes back to its duty.
    pub(crate) fn speaks_at(&mut self, place: Place, radio: Option<Vec3>) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.speaks_at(radio);
        }
    }

    /// Whether the bot at `place` is at the radio at which it is to speak. None: it is dead, or something keeps it from that.
    pub(crate) fn is_at_the_radio(&self, place: Place) -> Option<bool> {
        let bot = self.bots.get(place)?.as_ref().filter(|_| self.tracker.is_alive(place))?;
        bot.features.alert.is_at_the_radio()
    }

    /// The bot at `place` gets no answer over the radio from a group, at `now` of the match's clock. One of its mates goes to look for it at
    /// `places`, one after the other.
    pub(crate) fn hears_no_answer(&mut self, place: Place, places: Vec<Vec3>, now: u32) {
        let Some(bot) = &self.bots[place] else {
            return;
        };
        let slot = self.sides.slot_of(bot.scope());
        if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
            watch.hears_no_answer(place, places, Time::of_clock(now));
        }
    }

    /// Raises every group in `scopes` to fighting alarm immediately (`alarm <site>`).
    pub(crate) fn alarm_site(&mut self, scopes: &[Scope], at: Vec3, now: u32) {
        let when = Time::of_clock(now);
        for &scope in scopes {
            if let Some(slot) = self.sides.slot(scope)
                && let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut()
            {
                watch.raise_alarm(Where::At(at), when);
            }
        }
    }

    /// The bot at `place` waits in vain, at `now` of the match's clock, for its mate at `mate`: `send` of its group go to look for
    /// that one at `at`.
    pub(crate) fn misses_a_mate(&mut self, place: Place, mate: Place, at: Vec3, send: usize, now: u32) {
        let Some(bot) = &self.bots[place] else {
            return;
        };
        let slot = self.sides.slot_of(bot.scope());
        if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
            watch.misses(mate, Awaited { mate, by: place, at, send }, Time::of_clock(now));
        }
    }

    /// A bell that a man of one group has rung is heard by all the groups of its site. A step of every poll.
    pub(in super::super) fn the_bells_are_heard(&mut self) {
        let bells = self.sides.slots().filter_map(|slot| self.sides.state(slot).features.alert.as_ref()?.bell());
        let rung: Vec<(Vec3, Where)> = bells.filter_map(|bell| Some((bell.hangs_at(), bell.has_rung()?))).collect();
        for slot in self.sides.slots() {
            let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() else {
                continue;
            };
            let its = watch.bell().filter(|bell| bell.has_rung().is_none());
            if let Some((_, enemy)) = its.and_then(|bell| rung.iter().find(|(at, _)| *at == bell.hangs_at())) {
                watch.bell_rings(*enemy);
            }
        }
    }

    /// Whoever goes with the players knows where their enemies are who search or fight. Whoever fires with them uses his gun while they
    /// fight, and only at such an enemy: he gives nobody away who has not been noticed. A step of every poll.
    pub(in super::super) fn friends_join_the_fight(&mut self, view: &MatchView) {
        let is_friend = |bot: &&Bot| bot.features.alert.is_with_the_players();
        let Some((side, scope)) = self.bots.iter().flatten().find(is_friend).map(|bot| (bot.side, bot.scope())) else {
            return;
        };
        let is_active_dog = |place: Place| {
            self.bots
                .get(place)
                .and_then(Option::as_ref)
                .is_some_and(|b| b.features.dog.brain.is_some() && !b.features.dog.held && b.features.dog.has_aggro())
        };
        let level_of = |place: Place| {
            if is_active_dog(place) {
                return Some(Alert::Fighting);
            }
            self.bots.get(place)?.as_ref()?.features.alert.level()
        };
        let is_active_threat = |place: Place| {
            if is_active_dog(place) {
                return true;
            }
            self.bots.get(place).and_then(Option::as_ref).is_some_and(|b| {
                b.features.alert.level() == Some(Alert::Fighting) && b.features.alert.gun() == super::super::alert::Gun::Free
            })
        };
        let foes = view.enemies_of(side).filter_map(|foe| Some((foe, level_of(foe.place)?)));
        let (hunt, unaware): (Vec<_>, Vec<_>) = foes.partition(|(_, level)| *level >= Alert::Searching);
        let active_threat = hunt.iter().any(|(foe, _)| is_active_threat(foe.place));
        let hunters: Vec<Vec3> = hunt.into_iter().map(|(foe, _)| foe.feet).collect();
        let unaware: Vec<Place> = unaware.into_iter().map(|(foe, _)| foe.place).collect();

        let is_player = |place: Place| view.place(place).is_some_and(|one| one.side == side && one.part == Part::Whole);
        let fired = view
            .sounds
            .iter()
            .filter(|sound| sound.kind == SoundKind::Shot && !sound.is_quiet_shot() && is_player(sound.from))
            .map(|sound| sound.time);
        let thrown = view.grenades.iter().filter(|grenade| is_player(grenade.by)).map(|grenade| grenade.press);
        let squad = view.places.iter().filter(|one| one.side == side);
        let hit = squad.filter_map(|one| self.life_hits.get(one.place)?.1.last().copied());
        let lasts = Duration::from_secs_f32(self.sides.tuning_of(scope).alert.squad_fights_s.get());
        let shots = fired.chain(thrown).chain(hit).map(Time::of_clock);
        self.features.squad_fight.step(Time::of_clock(view.clock), shots, !hunters.is_empty(), active_threat, lasts);

        let fight = self.features.squad_fight.goes_on();
        for bot in self.bots.iter_mut().flatten() {
            bot.features.alert.hunters_are_at(&hunters);
            if bot.features.alert.fires_with_the_players() {
                bot.features.alert.players_fight(fight);
                bot.reflex.leaves_alone(unaware.clone());
            }
        }
    }
}
