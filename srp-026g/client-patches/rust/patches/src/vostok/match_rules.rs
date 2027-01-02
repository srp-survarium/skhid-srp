//! The rules of a match's time, of its tickets, and of its kills and deaths in the game's memory, for patch 507
//! (match_rules). All on the match's own thread. The core calls them by the methods of their classes, in the order they
//! joined it.
//!
//! Every field is fields_026g.tsv's, every function engine_026g.tsv's.

use core::ffi::CStr;
use core::num::NonZeroU32;

use engine_math::GameTime;
use game_core::kills::Killer;
use game_core::statistics::{Place, Team};
use game_core::tickets::{Side, Tickets};
use game_core::time_limit::{Begins, Limits, Phase};

use super::artefact_hunt::RuleReader;
use super::console::{self, Source};
use super::respawn::{NO_TIME, player_of};
use super::saving::Saving;
use super::ticks::{self, TickList};
use super::world::read;
use super::{Context, Reg, Thread};
use crate::raw::{self, site};
use crate::free_for_all;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchClock {
    Pregame,
    Playing { remaining_ms: NonZeroU32 },
    Finished,
}

impl MatchClock {
    fn at(state: u32, start: u32, duration: u32, now: u32) -> Option<Self> {
        match state {
            0..=2 => Some(Self::Pregame),
            3 if start != u32::MAX => {
                let left = duration.saturating_sub(now.wrapping_sub(start));
                Some(NonZeroU32::new(left).map_or(Self::Finished, |remaining_ms| Self::Playing { remaining_ms }))
            }
            _ => None,
        }
    }
}

/// The rule of the match's time among the core's.
///
/// # Safety
/// `core` and its rules are live for the current hook.
pub(super) unsafe fn time_rule(core: raw::CoreWorld) -> Option<raw::TimelimitRuleCore> {
    /// Its number of the game's kinds of rules.
    const TIME: u32 = 2;
    // SAFETY: the caller's; a rule's kind is in every one of them, and says what the rest is.
    unsafe {
        let first = core.rules_begin()?;
        let count = core.rules_end()?.index_from(first)?;
        (0..count.min(64)).find_map(|index| first.at(index).rule().filter(|&rule| read(rule.rule_type()) == TIME)).map(|rule| rule.time_limit())
    }
}

/// Where the match is at `time`.
///
/// # Safety
/// As [`time_rule`].
pub(super) unsafe fn clock_of(core: raw::CoreWorld, time: u32) -> Option<MatchClock> {
    // SAFETY: the caller's.
    unsafe {
        let rule = time_rule(core)?;
        MatchClock::at(read(rule.state()), read(rule.since()), read(rule.play_ms()), time)
    }
}

/// The rule of the match's time.
#[derive(Clone, Copy)]
struct Time<'t> {
    raw: raw::TimelimitRuleCore,
    thread: &'t Thread,
}

/// What a rule is told as the match starts; 1 is a death.
const STARTED: u32 = 0;
const DEATH: u32 = 1;

impl<'t> Time<'t> {
    /// # Safety
    /// `rule` is live, on the match's thread.
    unsafe fn of(rule: Option<raw::TimelimitRuleCore>, thread: &'t Thread) -> Time<'t> {
        Time { raw: rule.expect("time rule: whose rule"), thread }
    }

    fn core(self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract; the core is the rule's from the match's start on.
        unsafe { self.raw.core() }.expect("time rule: its world")
    }

    fn limits(self) -> Limits {
        // SAFETY: `of`'s contract.
        unsafe {
            Limits {
                wait: read(self.raw.wait_ms()),
                countdown: read(self.raw.countdown_ms()),
                play: read(self.raw.play_ms()),
                places: read(self.raw.places()),
                share: read(self.raw.enough()),
            }
        }
    }

    /// Its phase, and since when it is.
    fn phase(self) -> (Option<Phase>, GameTime) {
        // SAFETY: `of`'s contract.
        unsafe { (Phase::of(read(self.raw.state())), GameTime(read(self.raw.since()))) }
    }

    /// The core has the state too, for whoever asks it whether the match is on.
    fn set(self, state: u32, since: GameTime) {
        // SAFETY: `of`'s contract; the live core.
        unsafe {
            self.raw.state().write(state);
            self.raw.since().write(since.0);
            self.core().time_state().write(state);
        }
    }

    fn tell_started(self) {
        // SAFETY: `of`'s contract; every rule of the live core hears of it.
        unsafe { raw::engine_rules_on_event(Some(self.core()), STARTED, None) };
    }

    /// A step: the phase that follows begins, one a step.
    fn step(self, now: GameTime) {
        // SAFETY: `of`'s contract.
        let entered = unsafe { read(self.raw.entered()) };
        let (Some(phase), since) = self.phase() else { return };
        let limits = self.limits();
        match limits.next(phase, since, entered, now) {
            None => {}
            Some(Begins::Countdown) => {
                self.set(Phase::Countdown as u32, now);
                self.say(0x77, c"Countdown: [%d]Match begins in %d seconds", [now.0, limits.countdown / 1000]);
            }
            Some(Begins::Play { start }) => {
                self.set(Phase::Playing as u32, start);
                self.tell_started();
                self.say(0x80, c"Match started [%d]", [now.0, 0]);
                // The effect is told a whole countdown later than the match started, by what the other rules left of both.
                let ((_, since), limits) = (self.phase(), self.limits());
                // SAFETY: `of`'s contract; the live core.
                unsafe { raw::engine_play_start_effect(Some(self.core()), since.after(limits.countdown).0) };
            }
        }
    }

    fn say(self, line: u32, format: &CStr, words: [u32; 2]) {
        let from = Source {
            channel: c"rule",
            file: c".\\timelimit_rule_core.cpp",
            line,
            function: c"void __thiscall survarium::timelimit_rule_core::logic_tick(const unsigned int)",
        };
        // SAFETY: the two formats take one number and two.
        unsafe { console::log(self.thread, &from, format, words) };
    }
}

/// The match waits for its players from now on.
pub fn time_ready(ctx: &mut Context<'_>) {
    use site::time_rule_ready as at;
    // SAFETY: at on_match_ready's start ECX is the rule, and the time is on the stack.
    unsafe {
        let rule = Time::of(at::rule(ctx), ctx.thread());
        let now = read(at::arguments(ctx).expect("time rule: the time").time());
        rule.set(Phase::Waiting as u32, GameTime(now));
        rule.raw.now().write(now);
    }
}

pub fn time_tick(ctx: &mut Context<'_>) {
    use site::time_rule_tick as at;
    // SAFETY: at the tick's start ECX is the rule, and the step's time is on the stack.
    unsafe {
        let rule = Time::of(at::rule(ctx), ctx.thread());
        let now = read(at::arguments(ctx).expect("time rule: the step").time());
        rule.step(GameTime(now));
        rule.raw.now().write(now);
    }
}

/// The step for who has its own tick around it: the client's rule.
pub fn time_step(ctx: &mut Context<'_>) {
    // SAFETY: at logic_tick's start the rule and the time are on the stack.
    unsafe {
        let told = site::time_rule_step::arguments(ctx).expect("time rule: the step");
        Time::of(told.rule(), ctx.thread()).step(GameTime(read(told.time())));
    }
}

/// Who enters may be the last the match waited for.
pub fn time_entered(ctx: &mut Context<'_>) {
    use site::time_rule_entered as at;
    // SAFETY: at on_player_entered_match's start ECX is the rule, and the place and the time are on the stack.
    unsafe {
        let rule = Time::of(at::rule(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("time rule: who entered");
        let entered = rule.raw.entered();
        entered.write(read(entered) | place(read(told.place())).bit());
        rule.step(GameTime(read(told.time())));
    }
}

pub fn time_left(ctx: &mut Context<'_>) {
    use site::time_rule_left as at;
    // SAFETY: at on_player_left_match's start ECX is the rule, and the place and the time are on the stack.
    unsafe {
        let rule = Time::of(at::rule(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("time rule: who left");
        let entered = rule.raw.entered();
        entered.write(read(entered) & !place(read(told.place())).bit());
        rule.step(GameTime(read(told.time())));
    }
}

/// The match takes the rule in: it is asked at every step.
pub fn time_set_core(ctx: &mut Context<'_>) {
    use site::time_rule_set_core as at;
    // SAFETY: at set_game_world_core's start, which comes once, ECX is the rule, and the core is on the stack.
    unsafe {
        let rule = at::rule(ctx).expect("time rule: whose rule");
        let core = at::arguments(ctx).and_then(|told| told.core()).expect("time rule: its world");
        rule.set_core(Some(core));
        ticks::come_to(core, rule.tick(), TickList::Rules);
    }
}

pub fn time_save(ctx: &mut Context<'_>) {
    use site::time_rule_save as at;
    // SAFETY: at serialize's start ECX is the rule, and the writer is on the stack.
    unsafe {
        let rule = Time::of(at::rule(ctx), ctx.thread()).raw;
        let out = Saving::of(at::arguments(ctx).and_then(|told| told.writer()), c"time rule", ctx.thread());
        out.u32(c"m_state_start_time_ms", read(rule.since()));
        out.u32(c"m_current_time_in_ms", read(rule.now()));
        out.u32(c"m_players_mask", read(rule.entered()));
        out.u8(c"(u8)m_current_state", read(rule.state()) as u8);
    }
}

/// A world that is loaded may be of a match that has started since: the rules hear of the start now.
pub fn time_load(ctx: &mut Context<'_>) {
    use site::time_rule_load as at;
    // SAFETY: at deserialize's start ECX is the rule, and the reader is on the stack.
    unsafe {
        let rule = Time::of(at::rule(ctx), ctx.thread());
        let reader = RuleReader::from_raw(rule.thread, at::arguments(ctx).and_then(|told| told.reader()));
        let (since, now, entered, state) =
            reader.parse(|from| Some((from.u32()?, from.u32()?, from.u32()?, from.u8()?))).expect("time rule: a world with its state");
        let before = read(rule.raw.state());
        rule.raw.now().write(now);
        rule.raw.entered().write(entered);
        rule.set(u32::from(state), GameTime(since));
        if u32::from(state) != before && Phase::of(u32::from(state)) == Some(Phase::Playing) {
            rule.tell_started();
        }
    }
}

pub fn time_is_over(ctx: &mut Context<'_>) {
    use site::time_rule_is_over as at;
    // SAFETY: at rule_completed's start ECX is the rule, and the time is on the stack.
    let over = unsafe {
        let rule = Time::of(at::rule(ctx), ctx.thread());
        let now = GameTime(read(at::arguments(ctx).expect("time rule: the time").time()));
        let (phase, since) = rule.phase();
        phase.is_some_and(|phase| rule.limits().is_over(phase, since, now))
    };
    ctx.set_reg(Reg::Eax, u32::from(over));
}

fn place(place: u8) -> Place {
    Place::new(place).expect("rules: a place of the match")
}

/// The team of the player a place has now.
///
/// # Safety
/// `core` is a live match's.
unsafe fn team_of(core: raw::CoreWorld, place: Place) -> Team {
    // SAFETY: the caller's; a player of the match has their profile.
    unsafe { Team(read(player_of(core, place).profile().expect("rules: a player's profile").team())) }
}

/// The game's number for a death without a killer.
const NOBODY: u8 = u8::MAX;

/// Who killed whom, as a rule is told of a death.
///
/// # Safety
/// `core` is a live match's; `death` is what it tells its rules of one.
unsafe fn who(core: raw::CoreWorld, death: Option<raw::KillEvent>) -> (Killer, Place, Team) {
    // SAFETY: the caller's.
    unsafe {
        let death = death.expect("rules: who died");
        let (by, victim) = (read(death.killer()), place(read(death.victim())));
        let killer = match by {
            NOBODY => Killer::Nobody,
            by if by == victim.get() => Killer::Themselves,
            by => Killer::OfTeam(team_of(core, place(by))),
        };
        (killer, victim, team_of(core, victim))
    }
}

/// The rule of Team Deathmatch.
#[derive(Clone, Copy)]
struct TeamMatch(raw::TdmRuleCore);

impl TeamMatch {
    /// # Safety
    /// `rule` is live, on the match's thread.
    unsafe fn of(rule: Option<raw::TdmRuleCore>) -> TeamMatch {
        TeamMatch(rule.expect("tdm: whose rule"))
    }

    fn core(self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract; the core is the rule's from the match's start on.
        unsafe { self.0.core() }.expect("tdm: its world")
    }

    fn statistics(self) -> raw::SharedStatistics {
        // SAFETY: as `core`; a match that is on has its statistics.
        unsafe { self.core().statistics().expect("tdm: a match's statistics").shared() }
    }

    fn tickets(self) -> Tickets {
        // SAFETY: `of`'s contract; the rule has the tickets of two teams.
        unsafe {
            Tickets {
                left: [read(self.0.tickets()), read(self.0.tickets().add(1))],
                alive: read(self.0.alive()),
                in_match: read(self.0.in_match()),
            }
        }
    }

    fn keep(self, tickets: &Tickets) {
        // SAFETY: as `tickets`.
        unsafe {
            self.0.tickets().write(tickets.left[0]);
            self.0.tickets().add(1).write(tickets.left[1]);
            self.0.alive().write(tickets.alive);
            self.0.in_match().write(tickets.in_match);
        }
    }

    fn side(team: Team) -> Side {
        Side::of(team).expect("tdm: a team")
    }

    /// Nobody of the team comes back any more.
    fn end_respawns(self, side: Side) {
        let no = 0u8;
        // SAFETY: `of`'s contract; the match's blackboard, which copies the answer.
        unsafe { raw::engine_blackboard_set_bool(side as u32, self.0.blackboard(), &raw const no) };
    }

    /// Counts who is alive, and tells the statistics how the match stands.
    fn publish(self, tickets: &Tickets) -> [u8; 2] {
        let mut alive = [0; 2];
        for place in Place::all().filter(|&place| tickets.is_alive(place)) {
            // SAFETY: `of`'s contract.
            alive[Self::side(unsafe { team_of(self.core(), place) }) as usize] += 1;
        }
        let statistics = self.statistics();
        // SAFETY: `of`'s contract; the match's statistics have a number of each of its two teams.
        unsafe {
            for team in 0..2 {
                self.0.players_left().add(team).write(alive[team]);
                statistics.team_points().add(team).write(tickets.left[team]);
                statistics.players_left().add(team).write(u32::from(alive[team]));
            }
            statistics.winner().write(tickets.leader(alive) as u32);
        }
        alive
    }

    /// Once a team is gone the match has an end, and nothing hurts the others until then.
    fn finish(self, tickets: &Tickets, alive: [u8; 2], now: GameTime) {
        // SAFETY: `of`'s contract; a place of the match has a player with a body.
        unsafe {
            if let Some(end) = tickets.end(alive, now) {
                self.0.end().write(end.0);
            }
            let end = read(self.0.end());
            if end == NO_TIME {
                return;
            }
            for place in Place::all().filter(|&place| tickets.is_alive(place)) {
                let body = player_of(self.core(), place).damage_model().expect("tdm: a player's body");
                body.invulnerable_until().write(end);
                body.invulnerability_fades().write(0);
            }
        }
    }
}

/// The match starts, or somebody died. A death after the match's end counts too: the end is in no world, and a match played
/// again from before the last death would skip that death.
pub fn tdm_event(ctx: &mut Context<'_>) {
    use site::tdm_rule_event as at;
    // SAFETY: at on_event's start ECX is the rule, and its three arguments are on the stack.
    unsafe {
        let rule = TeamMatch::of(at::rule(ctx));
        let told = at::arguments(ctx).expect("tdm: on_event's arguments");
        let mut tickets = rule.tickets();
        match read(told.event()) {
            STARTED => {
                if read(rule.0.tickets_at_start()) == 0 {
                    Side::BOTH.into_iter().for_each(|side| rule.end_respawns(side));
                }
                rule.publish(&tickets);
            }
            DEATH => {
                let (killer, victim, team) = who(rule.core(), told.data());
                let side = TeamMatch::side(team);
                let none_come_back = tickets.death(victim, side, killer);
                rule.keep(&tickets);
                if none_come_back {
                    rule.end_respawns(side);
                }
                let alive = rule.publish(&tickets);
                rule.finish(&tickets, alive, GameTime(read(told.time())));
            }
            _ => {}
        }
    }
}

pub fn tdm_entered(ctx: &mut Context<'_>) {
    use site::tdm_rule_entered as at;
    // SAFETY: at on_player_entered_match's start ECX is the rule, and the place is on the stack.
    unsafe {
        let rule = TeamMatch::of(at::rule(ctx));
        let mut tickets = rule.tickets();
        tickets.enter(place(read(at::arguments(ctx).expect("tdm: who entered").place())));
        rule.keep(&tickets);
        rule.statistics().active().write(tickets.in_match);
    }
}

pub fn tdm_left(ctx: &mut Context<'_>) {
    use site::tdm_rule_left as at;
    // SAFETY: at on_player_left_match's start ECX is the rule, and the place and the time are on the stack.
    unsafe {
        let rule = TeamMatch::of(at::rule(ctx));
        let told = at::arguments(ctx).expect("tdm: who left");
        let mut tickets = rule.tickets();
        tickets.leave(place(read(told.place())));
        rule.keep(&tickets);
        rule.statistics().active().write(tickets.in_match);
        let alive = rule.publish(&tickets);
        rule.finish(&tickets, alive, GameTime(read(told.time())));
    }
}

pub fn tdm_set_core(ctx: &mut Context<'_>) {
    use site::tdm_rule_set_core as at;
    // SAFETY: at the method's start ECX is the rule, and the core is on the stack.
    unsafe { TeamMatch::of(at::rule(ctx)).0.set_core(at::arguments(ctx).and_then(|told| told.core())) };
}

pub fn tdm_set_board(ctx: &mut Context<'_>) {
    use site::tdm_rule_set_board as at;
    // SAFETY: at the method's start ECX is the rule, and the blackboard is on the stack.
    unsafe { TeamMatch::of(at::rule(ctx)).0.set_blackboard(at::arguments(ctx).and_then(|told| told.blackboard())) };
}

pub fn tdm_save(ctx: &mut Context<'_>) {
    use site::tdm_rule_save as at;
    // SAFETY: at serialize's start ECX is the rule, and the writer is on the stack.
    unsafe {
        let tickets = TeamMatch::of(at::rule(ctx)).tickets();
        let out = Saving::of(at::arguments(ctx).and_then(|told| told.writer()), c"tdm", ctx.thread());
        out.u16(c"m_team_tickets[0]", tickets.left[0]);
        out.u16(c"m_team_tickets[1]", tickets.left[1]);
        out.u32(c"m_alive_players_mask", tickets.alive);
        out.u32(c"m_active_players_mask", tickets.in_match);
    }
}

pub fn tdm_load(ctx: &mut Context<'_>) {
    use site::tdm_rule_load as at;
    // SAFETY: at deserialize's start ECX is the rule, and the reader is on the stack.
    unsafe {
        let reader = RuleReader::from_raw(ctx.thread(), at::arguments(ctx).and_then(|told| told.reader()));
        let tickets = reader.parse(|from| Some(Tickets { left: [from.u16()?, from.u16()?], alive: from.u32()?, in_match: from.u32()? }));
        TeamMatch::of(at::rule(ctx)).keep(&tickets.expect("tdm: a world with its tickets"));
    }
}

pub fn tdm_hud(ctx: &mut Context<'_>) {
    use site::tdm_rule_hud as at;
    // SAFETY: at fill_match_hud_state's start ECX is the rule, and the hud's state is on the stack.
    unsafe {
        let rule = TeamMatch::of(at::rule(ctx));
        let state = at::arguments(ctx).and_then(|told| told.state()).expect("tdm: the hud's state");
        let left = rule.tickets().left;
        state.team_zero_points().write(left[0]);
        state.team_one_points().write(left[1]);
        for team in 0..2 {
            state.players_left().add(team).write(read(rule.0.players_left().add(team)));
        }
    }
}

pub fn tdm_is_over(ctx: &mut Context<'_>) {
    use site::tdm_rule_is_over as at;
    // SAFETY: at rule_completed's start ECX is the rule, and the time is on the stack.
    let over = unsafe { read(TeamMatch::of(at::rule(ctx)).0.end()) < read(at::arguments(ctx).expect("tdm: the time").time()) };
    ctx.set_reg(Reg::Eax, u32::from(over));
}

/// The rule that counts each place's kills and deaths.
#[derive(Clone, Copy)]
struct Kills(raw::KdStatsRule);

impl Kills {
    /// # Safety
    /// `rule` is live, on the match's thread.
    unsafe fn of(rule: Option<raw::KdStatsRule>) -> Kills {
        Kills(rule.expect("kills: whose rule"))
    }

    fn core(self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract; the core is the rule's from the match's start on.
        unsafe { self.0.core() }.expect("kills: its world")
    }

    fn record(self, place: Place) -> raw::HudKd {
        // SAFETY: `of`'s contract; the rule has a record of every place.
        unsafe { self.0.records().at(place.index()) }
    }

    /// The records a world and the hud have: of the places the rule was made for.
    fn records(self) -> impl Iterator<Item = (Place, raw::HudKd)> {
        // SAFETY: `of`'s contract.
        let places = unsafe { read(self.0.places()) };
        (0..places).map(place).map(move |place| (place, self.record(place)))
    }

    /// Where the match is, and the most kills anybody has.
    fn standing(self, time: u32) -> Option<(MatchClock, u16)> {
        // SAFETY: `of`'s contract; the live core.
        unsafe {
            let top = self.records().map(|(_, record)| read(record.kills())).max()?;
            Some((clock_of(self.core(), time)?, top))
        }
    }
}

pub fn kd_event(ctx: &mut Context<'_>) {
    use site::kd_rule_event as at;
    // SAFETY: at on_event's start ECX is the rule, and its three arguments are on the stack; the records are its own.
    unsafe {
        let rule = Kills::of(at::rule(ctx));
        let told = at::arguments(ctx).expect("kills: on_event's arguments");
        if read(told.event()) != DEATH || !free_for_all::counts_a_death(ctx.thread(), || rule.standing(read(told.time()))) {
            return;
        }
        let death = told.data().expect("kills: who died");
        let (by, victim) = (read(death.killer()), place(read(death.victim())));
        let deaths = rule.record(victim).deaths();
        deaths.write(read(deaths).wrapping_add(1));
        // Who died by nobody's hand or by their own gives nobody a kill. Only for two players are the match and their
        // profiles asked for their teams, as in the original (0x323800..0x32384F).
        if by == NOBODY || by == victim.get() {
            return;
        }
        let core = rule.core();
        if Killer::OfTeam(team_of(core, place(by))).has_a_kill(team_of(core, victim)) {
            let kills = rule.record(place(by)).kills();
            kills.write(read(kills).wrapping_add(1));
        }
    }
}

pub fn kd_entered(ctx: &mut Context<'_>) {
    use site::kd_rule_entered as at;
    // SAFETY: at on_player_entered_match's start ECX is the rule, and the place is on the stack.
    unsafe { Kills::of(at::rule(ctx)).record(place(read(at::arguments(ctx).expect("kills: who entered").place()))).in_match().write(1) };
}

pub fn kd_left(ctx: &mut Context<'_>) {
    use site::kd_rule_left as at;
    // SAFETY: at on_player_left_match's start ECX is the rule, and the place is on the stack.
    unsafe { Kills::of(at::rule(ctx)).record(place(read(at::arguments(ctx).expect("kills: who left").place()))).in_match().write(0) };
}

pub fn kd_set_core(ctx: &mut Context<'_>) {
    use site::kd_rule_set_core as at;
    // SAFETY: at set_game_world_core's start ECX is the rule, and the core is on the stack.
    unsafe { Kills::of(at::rule(ctx)).0.set_core(at::arguments(ctx).and_then(|told| told.core())) };
}

pub fn kd_save(ctx: &mut Context<'_>) {
    use site::kd_rule_save as at;
    // SAFETY: at serialize's start ECX is the rule, and the writer is on the stack.
    unsafe {
        let out = Saving::of(at::arguments(ctx).and_then(|told| told.writer()), c"kills", ctx.thread());
        for (_, record) in Kills::of(at::rule(ctx)).records() {
            out.u16(c"m_kd_stats[i].kills", read(record.kills()));
            out.u16(c"m_kd_stats[i].deaths", read(record.deaths()));
            out.bool(c"m_kd_stats[i].online", read(record.in_match()) != 0);
        }
    }
}

pub fn kd_load(ctx: &mut Context<'_>) {
    use site::kd_rule_load as at;
    // SAFETY: at deserialize's start ECX is the rule, and the reader is on the stack.
    unsafe {
        let rule = Kills::of(at::rule(ctx));
        let reader = RuleReader::from_raw(ctx.thread(), at::arguments(ctx).and_then(|told| told.reader()));
        reader
            .parse(|from| {
                for (_, record) in rule.records() {
                    record.kills().write(from.u16()?);
                    record.deaths().write(from.u16()?);
                    record.in_match().write(u8::from(from.u8()? != 0));
                }
                Some(())
            })
            .expect("kills: a world with its records");
    }
}

pub fn kd_hud(ctx: &mut Context<'_>) {
    use site::kd_rule_hud as at;
    // SAFETY: at fill_match_hud_state's start ECX is the rule, and the hud's state, with a record of every place, is on the
    // stack.
    unsafe {
        let shown = at::arguments(ctx).and_then(|told| told.state()).expect("kills: the hud's state").kd();
        for (place, record) in Kills::of(at::rule(ctx)).records() {
            let shown = shown.at(place.index());
            shown.kills().write(read(record.kills()));
            shown.deaths().write(read(record.deaths()));
            shown.in_match().write(read(record.in_match()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_fractional_second_is_still_play_and_the_deadline_wraps() {
        for start in [20_000u32, u32::MAX - 400] {
            let end = start.wrapping_add(900_000);
            for left in [999, 50, 1] {
                assert_eq!(MatchClock::at(3, start, 900_000, end.wrapping_sub(left)),
                           Some(MatchClock::Playing { remaining_ms: NonZeroU32::new(left).unwrap() }));
            }
            assert_eq!(MatchClock::at(3, start, 900_000, end), Some(MatchClock::Finished));
            assert_eq!(MatchClock::at(3, start, 900_000, end.wrapping_add(50)), Some(MatchClock::Finished));
        }
        assert_eq!(MatchClock::at(2, 0, 900_000, 950_000), Some(MatchClock::Pregame));
        assert_eq!(MatchClock::at(3, u32::MAX, 900_000, 1), None);
        assert_eq!(MatchClock::at(4, 0, 900_000, 1), None);
    }
}
