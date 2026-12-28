mod assign;
mod battery_blocks;
mod candidates;
mod clock;
mod comeback;
mod lone_traps;
mod outing;
mod partners;
mod preempt;
mod research_plan;
mod runners;
mod running_plays;
mod score_skill;
mod sightings;
mod support;
mod swing;
mod tasks;
mod team_memory;
mod team_push;
mod team_signals;
mod team_strike;
mod threat_jobs;
mod threats;
mod trap_lanes;
mod unit_answers;
mod wreck;

use super::{
    Assignment, Bot, BotFacts, Bots, MatchView, Mode, ModeRules, Note, Place, PlaceView, Rng, Tactics, TeamKnowledge, Tuning, Vec3,
    breach, objective, plays, reflex, tactics, team, threat, view, walks_crossing,
};
use super::alert::Posing;
use super::side::{Has, Side};
use super::side_states::{ScopeBots, SideSlot, SideStates};
use super::signals::TacticsSkill;

pub(super) use clock::{CommanderClock, Wake};

/// One pass of a commander: what it reads and writes of the bots ([`Bots`]), each field borrowed by itself so that
/// the tactics stay read while the bots change, and what a stage leaves for the ones after it.
struct CommanderPass<'a> {
    /// The side of its bots: who is a foe goes by it.
    side: Side,
    /// The slot of its scope's state in `sides`.
    slot: SideSlot,
    /// The match clock of `view`.
    now: u32,
    /// The match as the plays see it (the bench's stand-in counted as a human).
    view: &'a MatchView,
    tactics: &'a Tactics,
    /// The side's tuning.
    tuning: &'a Tuning,
    level: u8,
    rules: ModeRules,
    opening_pass: bool,
    /// The side's first pass of the match.
    first_pass: bool,
    /// Whether the other team's bodies all count as humans for the team's lanes ([`Bots::bench_enemy_human_lanes`]).
    enemy_human_lanes: bool,
    /// Research's units (`MapMode::research`); none in another mode.
    research_units: Option<&'a research_rule::Params>,
    #[cfg(test)]
    bench_human: Option<Place>,
    #[cfg(test)]
    bench_human_takes: plays::PlayKind,
    #[cfg(test)]
    bench_camper: &'a Option<super::tests::BenchCamper>,
    tracker: &'a view::Tracker,
    memo: &'a plays::memo::Memo,
    sides: &'a mut SideStates,
    /// The bots it commands.
    bots: ScopeBots<'a>,
    features: &'a mut super::MatchFeatures,
    trace: &'a mut super::Trace,
    notes: &'a mut Vec<Note>,
    /// The side's held spots now (`threat_spots`, read by `threat_jobs`, taken by `threat_picture`); none with no spot, job or
    /// Breach.
    held: Option<threats::HeldNow>,
    /// The quiet holders let go to support a mate, each with the mate (`support`, read by `preempt`).
    idle_hold_pivots: Vec<(Place, Place)>,
    /// Each living bot's candidates and its running play (`candidates`, thinned by `comeback` and `preempt`, read by `assign`).
    asked: Vec<(Place, Vec<plays::Candidate>, Option<Assignment>)>,
    /// Why known batteries are no Collect candidates, by bot (`candidates`, noted by `battery_blocks`).
    blocks: Vec<(Place, plays::collect::TakeBlocks)>,
    /// Bots with no fresh hold on a slot (`candidates`, read by `assign`).
    shaky: Vec<Place>,
    /// How each bot's running play is held; a bot not listed: free (`candidates`, changed by `preempt`, read by `assign`).
    commits: Vec<(Place, team::Commit)>,
}

/// Who died lately, as the kill feed tells a commander: each where and when.
struct KillFeed {
    /// The enemies.
    kills: Vec<(Vec3, u32)>,
    /// Its own.
    losses: Vec<(Vec3, u32)>,
}

/// In whose passes a stage runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Runs {
    /// Of a side that has this. Another never runs it, so what it writes of the side's knowledge stays empty there.
    With(Has),
    /// Of a bot without mates, who does for himself what another stage gives mates to do.
    WithoutMates,
}

impl Runs {
    fn in_pass_of(self, side: Side) -> bool {
        match self {
            Self::With(needs) => needs <= side.has(),
            Self::WithoutMates => !side.has_mates(),
        }
    }
}

/// A stage of the pass.
type Stage = fn(&mut CommanderPass<'_>);

/// The pass's stages, in the order they run, each with whose passes it runs in. The order is behaviour: each reads what the ones
/// before it wrote.
const COMMANDER_STAGES: &[(Runs, Stage)] = &[
    (Runs::With(Has::Itself), |pass| pass.stage_clock()),
    (Runs::With(Has::Itself), |pass| pass.stage_team_memory()),
    (Runs::With(Has::Itself), |pass| pass.stage_team_signals()),
    (Runs::With(Has::Base), |pass| pass.stage_score_skill()),
    // The bots two by two.
    (Runs::With(Has::Mates), |pass| pass.stage_partners()),
    // Who runs what, told to the mates.
    (Runs::With(Has::Mates), |pass| pass.stage_running_plays()),
    // Who answers a mate's fight.
    (Runs::With(Has::Mates), |pass| pass.stage_support()),
    (Runs::With(Has::Itself), |pass| pass.stage_sightings()),
    (Runs::With(Has::Itself), |pass| pass.stage_trap_lanes()),
    (Runs::With(Has::Itself), |pass| pass.stage_threat_spots()),
    // Jobs on the held spots, a mate each.
    (Runs::With(Has::Mates), |pass| pass.stage_threat_jobs()),
    (Runs::WithoutMates, |pass| pass.stage_lone_traps()),
    (Runs::With(Has::Itself), |pass| pass.stage_threat_picture()),
    (Runs::With(Has::Base), |pass| pass.stage_team_push()),
    (Runs::With(Has::Base), |pass| pass.stage_team_strike()),
    (Runs::With(Has::Base), |pass| pass.stage_swing()),
    (Runs::With(Has::Base), |pass| pass.stage_research_plan()),
    (Runs::With(Has::Base), |pass| pass.stage_unit_answers()),
    // Who of a mission's group holds which ground, and who goes to look, before the plays are offered.
    (Runs::With(Has::Mates), |pass| pass.stage_tasks()),
    (Runs::With(Has::Mates), |pass| pass.stage_outing()),
    // Who of it rings the bell, of those who do not go.
    (Runs::With(Has::Mates), |pass| pass.stage_bell()),
    (Runs::With(Has::Mates), |pass| pass.stage_help()),
    // Whose turn it is at a thing that a mission's group is to wreck.
    (Runs::With(Has::Mates), |pass| pass.stage_wreck()),
    (Runs::With(Has::Itself), |pass| pass.stage_candidates()),
    (Runs::With(Has::Base), |pass| pass.stage_comeback()),
    // Who leaves a quiet post for a mate's fight.
    (Runs::With(Has::Mates), |pass| pass.stage_preempt()),
    (Runs::With(Has::Itself), |pass| pass.stage_assign()),
    (Runs::With(Has::Base), |pass| pass.stage_battery_blocks()),
];

impl CommanderPass<'_> {
    /// Where the enemies are that its bots know ([`Self::known_enemies`]).
    fn known_enemies_at(&self) -> Vec<Vec3> {
        self.known_enemies().into_iter().map(|(_, at)| at).collect()
    }

    /// The enemies its bots know by their own senses (sight, hearing, callouts), each where it last had him.
    fn known_enemies(&self) -> Vec<(Place, Vec3)> {
        let mut known: Vec<(Place, Vec3, u32)> = Vec::new();
        for bot in self.bots.iter() {
            for t in bot.told() {
                if let Some((at, time)) = t.own {
                    match known.iter_mut().find(|k| k.0 == t.who) {
                        Some(k) if k.2 < time => *k = (t.who, at, time),
                        Some(_) => {}
                        None => known.push((t.who, at, time)),
                    }
                }
            }
        }
        known.into_iter().map(|k| (k.0, k.1)).collect()
    }

    /// Its kills and its losses of late.
    fn kill_feed(&self) -> KillFeed {
        let (mut kills, mut losses) = (Vec::new(), Vec::new());
        for death in &self.view.deaths {
            let Some(dead) = self.view.place(death.place) else {
                continue;
            };
            if dead.scope() == self.bots.scope() {
                losses.push((death.at, death.time));
            } else if self.view.is_foe(self.side, dead) {
                kills.push((death.at, death.time));
            }
        }
        KillFeed { kills, losses }
    }
}

impl Bots {
    /// [PL2] The match-end line `the bots' plays: ...`: how the commanders gave, replaced and kept their bots' plays, summed by
    /// crew (`team::PlayCounts`).
    pub(crate) fn play_report(&self) -> String {
        let counts = self.sides.iter().map(|state| (state.side(), state.features.threat.play_counts));
        self.sides.crew_lines(&self.sides.by_crew(counts, |sum: &mut team::PlayCounts, one| *sum += one), team::PlayCounts::to_string)
    }

    /// A side's commander tick: signals, modifiers, skill, and a play for
    /// each living bot ([`COMMANDER_STAGES`]).
    pub(super) fn commander(&mut self, slot: SideSlot, view: &MatchView, notes: &mut Vec<Note>) {
        let Some(tactics) = self.tactics.as_ref() else {
            return;
        };
        let _spots_cold_scope = tactics.spots_cold_cap_scope(tactics::SPOTS_KEPT_COLD_CAP_PER_TICK);
        // The bench's human stand-in: a human to the plays.
        #[cfg(test)]
        let stand_in;
        #[cfg(test)]
        let view = match self.bench_human {
            Some(place) => {
                stand_in = {
                    let mut view = view.clone();
                    if let Some(p) = view.places.iter_mut().find(|p| p.place == place) {
                        p.bot = false;
                    }
                    view
                };
                &stand_in
            }
            None => view,
        };
        let scope = self.sides.state(slot).scope;
        let side = scope.side();
        let tuning = self.sides.tuning(slot).clone();
        let now = view.clock;
        let enemy_human_lanes = self.bench_enemy_human_lanes(side);
        let mut pass = CommanderPass {
            side,
            slot,
            now,
            view,
            tactics,
            tuning: &tuning,
            level: self.level,
            rules: self.rules,
            opening_pass: self.opening_pass,
            first_pass: self.sides.state(slot).clock.last.is_none(),
            enemy_human_lanes,
            research_units: self.research_units.as_ref(),
            #[cfg(test)]
            bench_human: self.bench_human,
            #[cfg(test)]
            bench_human_takes: self.bench_human_takes,
            #[cfg(test)]
            bench_camper: &self.bench_camper,
            tracker: &self.tracker,
            memo: &self.memo,
            sides: &mut self.sides,
            bots: ScopeBots::of(scope, &mut self.bots),
            features: &mut self.features,
            trace: &mut self.trace,
            notes,
            held: None,
            idle_hold_pivots: Vec::new(),
            asked: Vec::new(),
            blocks: Vec::new(),
            shaky: Vec::new(),
            commits: Vec::new(),
        };
        for (runs, stage) in COMMANDER_STAGES {
            if runs.in_pass_of(side) {
                stage(&mut pass);
            }
        }
    }
}

/// What the plays read of `bot` at a commander pass (`me` its place now, `no_way` [`super::unreachable::NoWayMemory::no_ways_with_team`]): its running play and
/// route as they stand. The play pass asks its candidates with it, and [fix-team 1] the job staffing a mate's spot.
pub(super) fn bot_facts<'a>(
    bot: &'a Bot,
    me: &view::PlaceView,
    _tactics: &Tactics,
    tuning: &'a Tuning,
    weapons: &'a [Option<reflex::WeaponKind>],
    no_way: &'a super::unreachable::NoWays,
    shut_landings: &'a [super::stuck::Shut],
) -> BotFacts<'a> {
    let in_take = bot
        .playing.running
        .as_ref()
        .is_some_and(plays::Running::in_take)
        .then(|| bot.playing.assignment.as_ref().map(|a| a.target))
        .flatten();
    let capture_arriving = bot
        .playing.running
        .as_ref()
        .is_some_and(|running| running.capture_arriving(me.feet))
        .then(|| bot.playing.assignment.as_ref().map(|a| a.target))
        .flatten();
    BotFacts {
        personality: bot.personality(tuning),
        skill: bot.tactics_skill,
        weapon: bot.weapon(weapons, tuning),
        map_side: bot.map_side,
        current: bot.playing.assignment.as_ref().map(|a| (a.kind, a.target, a.since)),
        slot: bot.playing.assignment.as_ref().and_then(|a| a.slot),
        last_ran: &bot.playing.last_ran,
        duty: bot.features.alert.keeps(bot.playing.duty.as_ref()),
        at_peace: bot.features.alert.posing != Posing::No,
        in_scene: bot.features.alert.in_scene,
        resumes: bot.playing.resumes.as_ref(),
        hit_ms: bot.hits.fight_hit_ms,
        errand: bot.features.alert.errand(),
        withdrawal: bot.features.alert.withdrawal(),
        ground: bot.features.alert.ground(),
        hunters: bot.features.alert.hunters(),
        at_ease: bot.features.alert.is_at_ease(),
        is_unarmed: bot.features.alert.is_unarmed(),
        keeps_to_post: bot.features.alert.keeps_to_post(),
        ducks: bot.features.alert.ducks(),
        gaps: bot.features.alert.gaps(),
        partner: bot.playing.partner,
        paired: bot.playing.paired,
        pantry: &bot.features.stock.pantry,
        pools: bot.features.stock.pools,
        zone_armour: &bot.features.crossing.armour,
        no_way_to: no_way.all(),
        own_no_way_to: no_way.own(),
        no_way: bot.routing.no_ways.held(),
        set_aside: &bot.features.memory.set_aside,
        failed_stands: &bot.features.memory.failed_stands,
        prowling: &bot.features.memory.prowling,
        at_stay: bot.features.memory.at_stay.as_deref(),
        use_pressed: bot.playing.use_pressed,
        dry: bot.reflex.dry(),
        hit: bot.reflex.last_hit(),
        ammo: bot.ammo(),
        hands: bot.hand_times(),
        crossing: walks_crossing(bot),
        held_choke: bot.playing.held_choke,
        in_take,
        capture_arriving,
        shut_landings,
    }
}

/// [TR2] Why the play a bot left ended, for the trace's `takes` record (`ended`): the record's `reason` says why the new
/// play was taken, and `left` held only the play replaced (null after the play's own end or a death).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayEnded {
    /// The play ended itself (`Bot::end_play`) at this time in this life: the latest play of the bot's `last_ran` since its
    /// spawn.
    OwnEnd { play: plays::PlayKind, at: u32 },
    /// A play of the running play's band beat it by the margin (`team::MARGIN_REASON`).
    Margin,
    /// The running play was no longer among the bot's candidates.
    Dropped,
    /// The running play was not kept (`team::RAN_OUT_REASON`) and the new play's band is higher than its candidate's.
    HigherBand,
    /// The running play was not kept (`team::RAN_OUT_REASON`) while its candidate's band is as high as the new play's: the
    /// candidate was not free (its slot given to another bot this pass) or its band was lowered by the plays given so far.
    NotFree,
    /// A named interrupter suspended the held play (`team::INTERRUPT_REASON`).
    Interrupt,
    /// The interrupter is over and the suspended play is taken back (`team::RESUME_REASON`): the interrupter is left.
    Resumed,
    /// A play replaced for a reason not listed here (the record's `reason` has it).
    Other,
    /// No play since the bot's spawn: a new life after a death.
    Death,
    /// No play since the bot's spawn and no death yet: the match's first play.
    Start,
}

impl PlayEnded {
    /// From the play replaced, if any (`ranks`: its candidate's band at this pass, none when it is no candidate, and the new
    /// play's); the new play's `reason`; the bot's `last_ran` and its place `me`.
    fn of(
        ranks: Option<(Option<plays::Rank>, Option<plays::Rank>)>,
        reason: &str,
        last_ran: &[(plays::PlayKind, u32)],
        me: &PlaceView,
    ) -> PlayEnded {
        match ranks {
            Some(_) if reason == team::INTERRUPT_REASON => PlayEnded::Interrupt,
            Some(_) if reason == team::RESUME_REASON => PlayEnded::Resumed,
            Some(_) if reason == team::MARGIN_REASON => PlayEnded::Margin,
            Some((None, _)) => PlayEnded::Dropped,
            Some((Some(left), Some(taken))) if reason == team::RAN_OUT_REASON && taken > left => PlayEnded::HigherBand,
            Some(_) if reason == team::RAN_OUT_REASON => PlayEnded::NotFree,
            Some(_) => PlayEnded::Other,
            None => match last_ran.iter().filter(|&&(_, at)| at >= me.spawned).max_by_key(|&&(_, at)| at) {
                Some(&(play, at)) => PlayEnded::OwnEnd { play, at },
                None if me.deaths > 0 => PlayEnded::Death,
                None => PlayEnded::Start,
            },
        }
    }

    /// The record's field: `why`, the play that ended (`was`, the play replaced, or the one that ended itself) and how long
    /// before `now` it ended (ms; 0: at this pass).
    fn json(self, was: Option<plays::PlayKind>, now: u32) -> serde_json::Value {
        let why = match self {
            PlayEnded::OwnEnd { .. } => "own_end",
            PlayEnded::Margin => "margin",
            PlayEnded::Dropped => "dropped",
            PlayEnded::HigherBand => "higher_band",
            PlayEnded::NotFree => "not_free",
            PlayEnded::Interrupt => "interrupt",
            PlayEnded::Resumed => "resumed",
            PlayEnded::Other => "other",
            PlayEnded::Death => "death",
            PlayEnded::Start => "start",
        };
        let (play, at) = match self {
            PlayEnded::OwnEnd { play, at } => (Some(play), Some(at)),
            PlayEnded::Death | PlayEnded::Start => (None, None),
            _ => (was, Some(now)),
        };
        serde_json::json!({
            "why": why,
            "play": play.map(|p| format!("{p:?}")),
            "ms_ago": at.map(|at| now.saturating_sub(at)),
        })
    }
}

/// [fix-team push, second taker] The escape of a carrier at `from` to our container `home` (`push::Escape::of`): its way the
/// side's route (`Tactics::route`, Intercept's own), else the straight way times Intercept's `path_factor`, its points every
/// Intercept's `meet_step_m`; the known enemies `known`; the held lines `held` whose lanes cover a point of it. The speeds are
/// the game data's: a carrier walks (it cannot sprint: Intercept's `carrier_speed` note, 0x2DBF9B -> 0x397C20), at the body's
/// forward walk; a man after it sprints (`kin::Kinematics::default()`, F5).
#[allow(clippy::too_many_arguments, reason = "one call, and no two of them go on together")]
fn push_escape(
    tactics: &Tactics,
    memo: &plays::memo::Memo,
    tuning: &Tuning,
    now: u32,
    side: Option<i32>,
    from: Vec3,
    home: Vec3,
    known: &[(Place, Vec3)],
    held: &[threat::HeldLine],
) -> super::push::Escape {
    use super::path::RouteHeight;
    let num = |number| tuning.number(number);
    let step = num(plays::intercept::n::MEET_STEP_M).max(0.5);
    let along = |length: f32, at: &dyn Fn(f32) -> Vec3| -> Vec<(f32, Vec3)> {
        let n = (length / step).ceil() as usize;
        (0..=n).map(|i| (i as f32 * step).min(length)).map(|s| (s, at(s))).collect()
    };
    let (way, way_m) = match memo.route(tactics, from, home, now, side) {
        Some(route) => {
            let length = route.length();
            (along(length, &|s| route.at(s, RouteHeight::Floor)), length)
        }
        None => {
            let (straight, factor) = (from.distance_xz(home), num(plays::intercept::n::PATH_FACTOR));
            let way = along(straight, &|s| if straight > 0.0 { from + (home - from) * (s / straight) } else { from });
            (way.into_iter().map(|(s, q)| (s * factor, q)).collect::<Vec<_>>(), straight * factor)
        }
    };
    let covering: Vec<Place> =
        held.iter().filter(|line| way.iter().any(|&(_, q)| line.covers(q))).map(|line| line.shooter).collect();
    let kin = super::kin::Kinematics::default();
    super::push::Escape::of(&way, way_m, known, &covering, kin.walk[0], kin.sprint)
}

fn bot_archetype(bot: &Bot, tuning: &Tuning) -> Option<survarium::v026g::loadouts::BotRole> {
    use survarium::v026g::loadouts::BotRole;
    bot.role.or_else(|| {
        let name = bot.personality(tuning).name.as_str();
        BotRole::ALL.into_iter().find(|r| r.name() == name)
    })
}

/// [fix-team push] How a push member's running play `a` is held (`team::Commit`), if it is its push play: the taker's take
/// [`team::Commit::Held`], an escort's cover of the taker [`team::Commit::Held`] during `Push::Commit` (anti-shatter) or
/// [`team::Commit::Band`] during `Push::Gather`; a member escorting our carrier home runs Escort's own plays, none.
fn push_commit(committed: bool, role: super::push::Role, a: &Assignment) -> Option<team::Commit> {
    use super::push::Role;
    match role {
        Role::Taker(target) => ((a.kind, a.target) == target.play()).then_some(team::Commit::Held),
        Role::Escort { taker } => {
            (a.kind == plays::PlayKind::CoverHuman && a.target == plays::TargetRef::Place(taker))
                .then_some(if committed { team::Commit::Held } else { team::Commit::Band })
        }
        Role::Home { .. } => None,
    }
}

/// For a bot assigned as an active Push `Taker` or `Escort`, elevate its Push candidate above
/// speculative/non-alarm plays and clear non-alarm holds while keeping `Survival` (`Heal` /
/// `Retreat`), `Rank::Alarm`, `Commit::ZoneWalk`, `Commit::Finish`, carriers, and active `Breach`
/// untouched. Returns `true` when non-alarm holds were preempted to switch into the Push play.
fn apply_push_preemption(
    role: super::push::Role,
    candidates: &mut [plays::Candidate],
    current: Option<&Assignment>,
    commit: &mut team::Commit,
    busy_with_objective: bool,
) -> bool {
    let push_play = match role {
        super::push::Role::Taker(target) => target.play(),
        super::push::Role::Escort { taker } => (plays::PlayKind::CoverHuman, plays::TargetRef::Place(taker)),
        super::push::Role::Home { .. } => return false,
    };
    let protected = busy_with_objective
        || matches!(commit, team::Commit::ZoneWalk | team::Commit::Finish)
        || current.is_some_and(|a| a.kind.keeps_alive() || a.kind == plays::PlayKind::Breach);
    if protected {
        return false;
    }
    let current_is_alarm = current.is_some_and(|a| {
        candidates
            .iter()
            .any(|c| c.kind == a.kind && c.target == a.target && c.rank == plays::Rank::Alarm)
    });
    if current_is_alarm {
        return false;
    }
    let mut has_push = false;
    for c in candidates.iter_mut() {
        if (c.kind, c.target) == push_play {
            c.rank = c.rank.max(plays::Rank::Objective);
            c.score = super::curve::Score::new(c.score.get().max(0.60));
            has_push = true;
        }
    }
    if !has_push {
        return false;
    }
    if current.is_some_and(|a| (a.kind, a.target) == push_play) {
        return false;
    }
    *commit = team::Commit::Free;
    for c in candidates.iter_mut() {
        if (c.kind, c.target) != push_play
            && c.rank < plays::Rank::Alarm
            && !c.kind.keeps_alive()
        {
            c.rank = plays::Rank::Roam;
        }
    }
    true
}

/// Whether `at` is a strictly valid, reachable staging spot for a TDM strike gather.
fn valid_strike_gather(
    tactics: &Tactics,
    at: Vec3,
    from_node: Option<mapdata::NodeId>,
    side: Option<i32>,
    now: u32,
) -> bool {
    tactics.fine_goal(at, now, side)
        && !tactics.in_spawn_area(at, None)
        && tactics.world.grid.locate(at, 2.0).is_some_and(|node| {
            tactics.walkable(node)
                && from_node.is_none_or(|from| {
                    tactics.reach(from, side, false).way(node) != tactics::WayTo::Never
                })
        })
}

/// Safe cover spot out of sight of `target_at` (`16..=32 m`, falling back to `20..=42 m`) where
/// TDM strikers assemble before committing, chosen nearest to `centroid` (if known).
fn strike_gather_spot(
    tactics: &Tactics,
    target_at: Vec3,
    centroid: Option<Vec3>,
    side: Option<i32>,
    now: u32,
    rng: &mut Rng,
) -> Option<Vec3> {
    let anchor = centroid.unwrap_or(target_at);
    let from_node = centroid
        .and_then(|c| tactics.world.grid.locate(c, 2.0))
        .or_else(|| {
            tactics.spawns.of_side(side).find_map(|s| tactics.world.grid.locate(s.position, 2.0))
        });
    for (lo, hi) in [(16.0_f32, 32.0_f32), (20.0, 42.0)] {
        let query = tactics::SpotQuery {
            out_of_fire_of: Some(target_at),
            side,
            samples: 32,
            ..tactics::SpotQuery::ring(target_at, lo, hi)
        };
        let spot = tactics
            .spots(&query, now, 12, rng)
            .into_iter()
            .map(|s| s.at)
            .filter(|&at| valid_strike_gather(tactics, at, from_node, side, now))
            .min_by(|a, b| a.distance_xz(anchor).total_cmp(&b.distance_xz(anchor)));
        if spot.is_some() {
            return spot;
        }
    }
    None
}

/// Lazily computes gather spots for idle TDM strike targets, stopping after `2` valid targets.
fn collect_idle_strike_targets(
    raw_targets: Vec<super::tdm_strike::StrikeTarget>,
    mut find_gather: impl FnMut(&super::tdm_strike::StrikeTarget) -> Option<Vec3>,
) -> Vec<(super::tdm_strike::StrikeTarget, Vec3)> {
    raw_targets
        .into_iter()
        .filter_map(|target| {
            let gather_at = find_gather(&target)?;
            Some((target, gather_at))
        })
        .take(2)
        .collect()
}

/// Whether the team's bot `b` may be recruited by its TDM strike (`tdm_strike::Member::free`): not in a fight, a zone walk or
/// take, a Breach (`breaches`) or a Flank job's role (`jobs`).
fn strike_free(b: &Bot, breaches: &[breach::Breach], jobs: &[threat::Job], now: u32) -> bool {
    let in_fight = b.reflex.target().is_some() || b.hits.fight_hit_ms.is_some_and(|at| now < at.saturating_add(breach::IN_FIGHT_MS));
    let zone_walk = b.routing.zone_walk.is_some() || b.playing.running.as_ref().is_some_and(plays::Running::in_zone_take);
    let in_breach = b.playing.assignment.as_ref().is_some_and(|a| a.kind == plays::PlayKind::Breach) || breach::role_in(breaches, b.place).is_some();
    // [PL3] A bot holding a Flank job's role is not the strike's: the strike's preemption would take it off its job's play
    // (7ddf8190: the Flanker of spot 47, given the role at 421,156 ms, was gathered by a strike at 425,717 ms and let it go).
    let in_job = jobs.iter().any(|j| j.role_of(b.place).is_some());
    !in_fight && !zone_walk && !in_breach && !in_job
}

/// Why the team's bot `b` may take no Flank job or Breach role now (`threat::Mate::busy`); `None`: free. `objective`: what
/// keeps it busy with the objective ([`objective::ObjectiveMap::busy_with_objective`]: carrying first, holding a Research
/// unit's stand with the held plays); `health`: its body's;
/// `playing`: it runs the job play of a role it holds; `strike`: the team's TDM strike. Carrying, dry or on a zone walk, no
/// bot is free; a bot on its job's play is free otherwise; one not on it is not while on Retreat, in a strike role, on
/// another held play or at low health.
fn job_busy(
    b: &Bot,
    objective: Option<objective::ObjectiveBusy>,
    health: f32,
    playing: bool,
    strike: &super::tdm_strike::TdmStrike,
    now: u32,
) -> Option<threat::Busy> {
    use super::threat::Busy;
    let running = b.playing.assignment.as_ref().filter(|_| !playing);
    if objective == Some(objective::ObjectiveBusy::Carrying) {
        Some(Busy::Carrier)
    } else if b.reflex.dry() {
        Some(Busy::Dry)
    } else if b.routing.zone_walk.is_some() {
        Some(Busy::ZoneWalk)
    } else if playing {
        None
    } else if running.is_some_and(|a| a.kind == plays::PlayKind::Retreat) {
        // [PL3] A Retreat is a survival play: no job play outranks it, so its bot does not come (7ddf8190, crosser 1).
        Some(Busy::Retreat)
    } else if strike.role(b.place).is_some() {
        // [PL3] The strike holds its members on its own play (`apply_tdm_strike_preemption`).
        Some(Busy::Strike)
    } else if running.is_some_and(|a| super::team::held(a, now))
        || (running.is_some() && b.features.lane.pincer().is_some_and(|pc| pc.phase != super::pincer::Phase::In))
        || (running.is_some() && objective == Some(objective::ObjectiveBusy::Holding))
    {
        // Locked into a non-job `Commit::Held` play (Collect, Raid, LateDenial, CoverHuman, a pincer under way), or on a
        // Research unit's stand (a capture the team counts on).
        Some(Busy::HeldPlay)
    } else if health <= 0.4 {
        // Below the job health gate.
        Some(Busy::LowHealth)
    } else {
        None
    }
}

/// For a bot recruited into an active `TdmStrike` (`Gather` or `Commit`), let its strike play
/// preempt passive/non-alarm holds while keeping `Survival` (`Heal`/`Retreat`), `Rank::Alarm`,
/// `Commit::ZoneWalk`, `Commit::Finish`, actors, and active `Breach` untouched.
fn apply_tdm_strike_preemption(
    role: super::tdm_strike::Role,
    candidates: &mut [plays::Candidate],
    current: Option<&Assignment>,
    commit: &mut team::Commit,
    busy_with_objective: bool,
) -> bool {
    let strike_play = role.play();
    let protected = busy_with_objective
        || matches!(commit, team::Commit::ZoneWalk | team::Commit::Finish)
        || current.is_some_and(|a| a.kind.keeps_alive() || a.kind == plays::PlayKind::Breach);
    if protected {
        return false;
    }
    let current_is_alarm = current.is_some_and(|a| {
        candidates
            .iter()
            .any(|c| c.kind == a.kind && c.target == a.target && c.rank == plays::Rank::Alarm)
    });
    if current_is_alarm {
        return false;
    }
    if !candidates.iter().any(|c| (c.kind, c.target) == strike_play) {
        return false;
    }
    if current.is_some_and(|a| (a.kind, a.target) == strike_play) {
        return false;
    }
    *commit = team::Commit::Free;
    for c in candidates.iter_mut() {
        if (c.kind, c.target) != strike_play
            && c.rank < plays::Rank::Alarm
            && !c.kind.keeps_alive()
        {
            c.rank = plays::Rank::Roam;
        }
    }
    true
}

/// Max age of a team-sensed enemy track (`Track::own`) for a Push::Commit frag execute, ms.
const PUSH_FRAG_SENSED_MS: u32 = 10_000;
/// Defender distance from `push.target().at()` to trigger a Push::Commit frag execute, m.
const PUSH_FRAG_TARGET_M: f32 = 15.0;
/// Duration of the `throw_first` window granted to one Push escort on `Gather -> Commit`, ms.
const PUSH_FRAG_WINDOW_MS: u32 = 6_000;

/// Whether a zone within `radius_m` of `at` is currently in a post-frag flush window (`flushed_zones`
/// or an active `HeldLine` flush window).
fn target_flushed_for(knowledge: &TeamKnowledge, at: Vec3, radius_m: f32, now: u32) -> bool {
    knowledge.zone_flushed(at, now, radius_m)
        || knowledge
            .orders.threat
            .held
            .iter()
            .any(|l| l.at.distance_xz(at) <= radius_m && l.is_flushed(now))
}

/// Updates team suspension state when an assignment finishes, changes, or interrupts a `Commit::Held` play.
fn update_suspended(
    suspended: &mut Vec<team::Suspended>,
    place: Place,
    assignment: &Assignment,
    changed: bool,
    was_held: bool,
    old: Option<&Assignment>,
    now: u32,
) {
    if assignment.reason != team::INTERRUPT_REASON {
        suspended.retain(|s| s.place != place);
    } else if changed
        && !suspended.iter().any(|s| s.place == place)
        && let Some(old) = old.filter(|_| was_held)
    {
        suspended.push(team::Suspended { place, kind: old.kind, target: old.target, at: now });
    }
}

/// Collects latest fair team-sensed defender positions (`Track::own` within [`PUSH_FRAG_SENSED_MS`])
/// within [`PUSH_FRAG_TARGET_M`] of `target_at`.
fn sensed_defenders_near(bots: &ScopeBots<'_>, target_at: Vec3, now: u32) -> Vec<Vec3> {
    let mut defenders: Vec<(Place, Vec3, u32)> = Vec::new();
    for bot in bots.iter() {
        for t in bot.told() {
            let Some((at, sensed)) = t.own else {
                continue;
            };
            if now.saturating_sub(sensed) > PUSH_FRAG_SENSED_MS {
                continue;
            }
            match defenders.iter_mut().find(|d| d.0 == t.who) {
                Some(d) if d.2 < sensed => *d = (t.who, at, sensed),
                Some(_) => {}
                None => defenders.push((t.who, at, sensed)),
            }
        }
    }
    defenders
        .into_iter()
        .filter(|&(_, at, _)| at.distance_xz(target_at) <= PUSH_FRAG_TARGET_M)
        .map(|(_, at, _)| at)
        .collect()
}

/// Token gate: true when any bot in the squad token already owns an active or recent frag execute,
/// preventing 2-3 teammates from wasting frags on the same corner.
fn token_frag_active(
    bots: &ScopeBots<'_>,
    mut in_token: impl FnMut(Place) -> bool,
    now: u32,
    recent_ms: u32,
) -> bool {
    bots.iter()
        .any(|b| in_token(b.place) && b.reflex.has_active_frag_execute(now, recent_ms))
}

/// What the commander judges a squad's frag by: the match as it stands, what the team knows, and the rules.
#[derive(Clone, Copy)]
struct FragCx<'a> {
    view: &'a MatchView,
    knowledge: &'a TeamKnowledge,
    combat: &'a super::tuning::CombatTuning,
    now: u32,
}

/// The bots one frag is asked of ([`pick_squad_frag_throwers`]).
#[derive(Clone, Copy)]
struct FragSquad<'a> {
    /// Who may throw.
    candidates: &'a [Place],
    /// Of the token too, but asked no throw (a Push's taker): its own active frag holds the token.
    extra_token_member: Option<Place>,
    /// Asked after the others (a Strike's slot 0, the pinner).
    prefer_after: Option<Place>,
}

/// Whether `at` already lies within a teammate's active frag throw claim (`grenade_claim_m`).
fn zone_frag_claimed(knowledge: &TeamKnowledge, at: Vec3, combat: &super::tuning::CombatTuning, now: u32) -> bool {
    combat.grenade_claim_m > 0.0
        && knowledge
            .throws_of_others(usize::MAX, now, combat.grenade_claim_ms)
            .any(|c| c.at.distance_xz(at) < combat.grenade_claim_m)
}

/// Picks the best eligible squad thrower among `candidates` (excluding `exclude`) who can reach one
/// of `defenders` within `combat.grenade_m`, returning `(place, skill, defender_at)`.
fn pick_eligible_squad_thrower(
    bots: &ScopeBots<'_>,
    cx: FragCx<'_>,
    squad: FragSquad<'_>,
    exclude: Option<Place>,
    defenders: &[Vec3],
    target_at: Vec3,
) -> Option<(Place, TacticsSkill, Vec3)> {
    let FragCx { view, combat, .. } = cx;
    let FragSquad { candidates, prefer_after, .. } = squad;
    bots.iter()
        .filter(|b| candidates.contains(&b.place) && Some(b.place) != exclude)
        .filter(|b| b.reflex.frags_left().is_none_or(|frags| frags > 0))
        .filter_map(|b| {
            let p = view.place(b.place).filter(|p| p.alive && view.objective().free_for_a_job(p))?;
            let defender_at = defenders
                .iter()
                .copied()
                .filter(|&at| (combat.grenade_m.0..=combat.grenade_m.1).contains(&at.distance_xz(p.feet)))
                .min_by(|a, c| a.distance_xz(target_at).total_cmp(&c.distance_xz(target_at)))?;
            let unknown_kit = u8::from(b.reflex.frags_left().is_none());
            let single_frag = u8::from(b.reflex.frags_left().is_none_or(|f| f < 2));
            let defer_pinner = u8::from(prefer_after == Some(b.place));
            Some((
                (unknown_kit, defer_pinner, single_frag, p.feet.distance_xz(target_at), b.place),
                b.tactics_skill,
                defender_at,
            ))
        })
        .min_by(|(a, _, _), (b, _, _)| {
            a.0.cmp(&b.0)
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
                .then(a.3.total_cmp(&b.3))
                .then(a.4.cmp(&b.4))
        })
        .map(|(k, skill, at)| (k.4, skill, at))
}

/// Shared token-gated frag execute picker for `Push::Commit` and `TdmStrike::Commit`.
///
/// Always assigns at most one thrower when `!allow_second_high_skill`, when candidate throwers are
/// below full high-skill readiness (`< 0.75`), or when fewer than 2 distinct defenders (separated by
/// `>= combat.grenade_claim_m.max(4.0)`) are sensed near `target_at`. At `skill >= 0.75`
/// (`readiness >= 1.0`) on `Push::Commit` against 2+ distinct defenders, assigns up to 2 escorts to
/// separate defender spots.
fn pick_squad_frag_throwers(
    bots: &mut ScopeBots<'_>,
    cx: FragCx<'_>,
    squad: FragSquad<'_>,
    target_at: Vec3,
    allow_second_high_skill: bool,
) -> Vec<(Place, Vec3)> {
    let FragCx { knowledge, combat, now, .. } = cx;
    let FragSquad { candidates, extra_token_member, .. } = squad;
    if token_frag_active(
        bots,
        |p| candidates.contains(&p) || extra_token_member == Some(p),
        now,
        combat.grenade_claim_ms,
    ) {
        return Vec::new();
    }
    let near_target: Vec<Vec3> = sensed_defenders_near(bots, target_at, now)
        .into_iter()
        .filter(|&at| !zone_frag_claimed(knowledge, at, combat, now))
        .collect();
    if near_target.is_empty() {
        return Vec::new();
    }
    let Some((pick_1, skill_1, defender_1)) = pick_eligible_squad_thrower(bots, cx, squad, None, &near_target, target_at) else {
        return Vec::new();
    };
    let until = now.saturating_add(PUSH_FRAG_WINDOW_MS);
    let Some(bot_1) = bots.get_mut(pick_1) else {
        return Vec::new();
    };
    bot_1.reflex.throw_first_at(defender_1, until);
    let mut picked = vec![(pick_1, defender_1)];

    if allow_second_high_skill && super::signals::high_skill_readiness(skill_1) >= 1.0 {
        let claim_sep = combat.grenade_claim_m.max(4.0);
        let distinct_defenders: Vec<Vec3> = near_target
            .iter()
            .copied()
            .filter(|&at| at.distance_xz(defender_1) >= claim_sep)
            .collect();
        if !distinct_defenders.is_empty()
            && let Some((pick_2, skill_2, defender_2)) = pick_eligible_squad_thrower(bots, cx, squad, Some(pick_1), &distinct_defenders, target_at)
            && super::signals::high_skill_readiness(skill_2) >= 1.0
            && let Some(bot_2) = bots.get_mut(pick_2)
        {
            bot_2.reflex.throw_first_at(defender_2, until);
            picked.push((pick_2, defender_2));
        }
    }
    picked
}

/// Assigns token-gated `throw_first_at(spot_at, until)` to the first eligible Breach crosser on
/// `Gather -> Go`: alive, not carrying, carrying a frag (preferring confirmed `frags_left() > 0`
/// and 2-frag carriers before unread kits), unless this Breach token or zone already owns an active
/// frag execute.
fn assign_breach_throw_first(
    bots: &mut ScopeBots<'_>,
    cx: FragCx<'_>,
    holders: [Option<Place>; 3],
    spot_at: Vec3,
    until: u32,
) -> Option<Place> {
    let FragCx { view, knowledge, combat, now } = cx;
    if token_frag_active(bots, |p| holders.contains(&Some(p)), now, combat.grenade_claim_ms)
        || zone_frag_claimed(knowledge, spot_at, combat, now)
    {
        return None;
    }
    let crossers = &holders[..breach::CROSSERS];
    let pick = bots
        .iter()
        .filter(|b| crossers.contains(&Some(b.place)))
        .filter(|b| view.place(b.place).is_some_and(|p| p.alive && view.objective().free_for_a_job(p)))
        .filter(|b| b.reflex.frags_left().is_none_or(|frags| frags > 0))
        .min_by_key(|b| (u8::from(b.reflex.frags_left().is_none()), u8::from(b.reflex.frags_left().is_none_or(|f| f < 2)), b.place))
        .map(|b| b.place)?;
    let bot = bots.get_mut(pick)?;
    bot.reflex.throw_first_at(spot_at, until);
    Some(pick)
}

/// On `Push::Gather -> Push::Commit`, triggers token-gated `throw_first_at` for 1 Push escort
/// carrying a frag (up to 2 distinct-target escorts when `skill >= 0.75` and `>= 2` spaced
/// defenders are sensed) when team-sensed enemies (`Track::own` within [`PUSH_FRAG_SENSED_MS`])
/// are within [`PUSH_FRAG_TARGET_M`] of `target.at()` and within `combat.grenade_m` of each escort.
fn trigger_push_commit_frag(
    bots: &mut ScopeBots<'_>,
    cx: FragCx<'_>,
    side: Side,
    target: super::push::Target,
    escorts: &[Place],
    taker: Option<Place>,
) -> Option<Place> {
    let now = cx.now;
    let squad = FragSquad { candidates: escorts, extra_token_member: taker, prefer_after: None };
    let picked = pick_squad_frag_throwers(bots, cx, squad, target.at(), true);
    for &(pick, defender_at) in &picked {
        log::debug!(
            "{side} at {now} ms: Push::Commit on {:?}: escort {pick} throws first at defender ({:.1}, {:.1}, {:.1})",
            target,
            defender_at.x,
            defender_at.y,
            defender_at.z
        );
    }
    picked.first().map(|&(pick, _)| pick)
}

/// On `TdmStrike::Gather -> TdmStrike::Commit`, triggers token-gated `throw_first_at` for ONE Strike
/// member carrying a frag when a team-sensed enemy (`Track::own` within [`PUSH_FRAG_SENSED_MS`])
/// is within [`PUSH_FRAG_TARGET_M`] of `target.at()` and within `combat.grenade_m` of that thrower,
/// preferring non-slot-0 flankers/support before slot 0 (`Pinner`).
fn trigger_strike_commit_frag(
    bots: &mut ScopeBots<'_>,
    cx: FragCx<'_>,
    side: Side,
    target: super::tdm_strike::StrikeTarget,
    members: &[Place],
) -> Option<Place> {
    let now = cx.now;
    let squad = FragSquad { candidates: members, extra_token_member: None, prefer_after: members.first().copied() };
    let picked = pick_squad_frag_throwers(bots, cx, squad, target.at(), false);
    let &(pick, defender_at) = picked.first()?;
    log::debug!(
        "{side} at {now} ms: TdmStrike::Commit on {:?}: member {pick} throws first at defender ({:.1}, {:.1}, {:.1})",
        target,
        defender_at.x,
        defender_at.y,
        defender_at.z
    );
    Some(pick)
}

/// [unstick.dead_links] A commander tick's dead links (`Bots::commander`): the links `bots` failed, for the match
/// (one failed `after` times, whichever bots, is shut to every search of the team's bots for the rest of the match, and the map's
/// list goes to the log), the links a world showed them up made again, and the match's shut links shared back to each of them.
/// [held link] Its own function so a walk test can poll it as the commander does, without the commander's plays.
#[allow(clippy::too_many_arguments, reason = "its own function only for a walk test: the commander's stage has them as its pass's fields")]
pub(super) fn dead_links_poll(
    dead: &mut super::dead_links::DeadLinks,
    bots: &mut ScopeBots<'_>,
    grid: &mapdata::WalkGrid,
    tuning: &Tuning,
    level: u8,
    mode: Mode,
    now: u32,
    humans: &[(usize, u32, u32, Vec3)],
    notes: &mut Vec<Note>,
) {
    // [unstick.dead_links] The links its bots failed, for the match: one failed `after` times, whichever bots ([held link] a
    // walk by `after` different bots), is shut to every search of the team's bots for the rest of the match, and the map's list
    // goes to the log.
    let dead_tuning = tuning.unstick.dead_links.unwrap_or_default();
    // [held link] A walk the match failed or shut that a human's body crossed between two worlds is made again, and one crossed
    // before is never shut (`DeadLinks::humans_seen`): a walk humans take is never kept shut.
    for (place, newly) in dead.humans_seen(humans) {
        let text = format!(
            "link made on map {level} ({mode:?}): {} by human player {place} after {} failures by players {:?}{}; the map's dead links: {}",
            super::dead_links::ends(&newly.link),
            newly.failed_by.len(),
            newly.failed_by,
            newly.was_shut.map_or(String::new(), |at| format!(", shut at {at} ms: opened")),
            dead.list()
        );
        log::debug!("{text}");
        notes.push(Note::decision(usize::MAX, now, text));
    }
    let mut newly_shut: Vec<super::dead_links::FailedLink> = Vec::new();
    for bot in bots.iter_mut() {
        // [unstick.link_made] The links a world showed its bots up: a link known failed is made for the match (a shut
        // one opened), before the failures of this tick are heard.
        for made in bot.stuck.tell_made_links() {
            let Some(newly) = dead.made(now, bot.place, &made) else {
                continue;
            };
            let (from, to) = (newly.link.take_off, newly.link.landing);
            let text = format!(
                "link made on map {} ({:?}): {:?} ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1}): a world showed player {} up it after {} failures by players {:?}{}{}; the map's dead links: {}",
                level,
                mode,
                newly.link.kind,
                from.x,
                from.y,
                from.z,
                to.x,
                to.y,
                to.z,
                bot.place,
                newly.failed_by.len(),
                newly.failed_by,
                newly.was_shut.map_or(String::new(), |at| format!(", shut at {at} ms: opened")),
                if newly.ledge_opened.is_empty() {
                    String::new()
                } else {
                    let opened: Vec<String> = newly.ledge_opened.iter().map(super::dead_links::ends).collect();
                    format!("; its ledge's links opened with it: {}", opened.join(", "))
                },
                dead.list()
            );
            log::debug!("{text}");
            notes.push(Note::decision(usize::MAX, now, text));
        }
        for newly in dead.learn(now, bot.place, &bot.stuck.tell_failed_links(), &dead_tuning) {
            // [ledge siblings] Its ledge's parallel links die with it, each with its line naming the link that shut it.
            let siblings = dead.shut_siblings(now, &newly.link, grid);
            if tuning.unstick.dead_links.is_some() {
                newly_shut.push(newly.link);
                newly_shut.extend(siblings.iter().copied());
            }
            let (from, to) = (newly.link.take_off, newly.link.landing);
            notes.push(super::dead_links::note(
                usize::MAX,
                now,
                format!(
                    "{}{} ({:?}): {:?} ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1}) failed {} times, by players {:?}{}; the map's dead links: {}",
                    super::dead_links::PREFIX,
                    level,
                    mode,
                    newly.link.kind,
                    from.x,
                    from.y,
                    from.z,
                    to.x,
                    to.y,
                    to.z,
                    newly.by.len(),
                    newly.by,
                    if tuning.unstick.dead_links.is_some() { "" } else { " (logged only: the team's switch is off)" },
                    dead.list()
                ),
            ));
            for sibling in siblings {
                notes.push(super::dead_links::note(
                    usize::MAX,
                    now,
                    format!(
                        "{}{} ({:?}): {} shut with {}, its ledge's (same take-off edge, rise and landing floor){}",
                        super::dead_links::PREFIX,
                        level,
                        mode,
                        super::dead_links::ends(&sibling),
                        super::dead_links::ends(&newly.link),
                        if tuning.unstick.dead_links.is_some() { "" } else { " (logged only: the team's switch is off)" },
                    ),
                ));
            }
        }
    }
    let dead_shut = if tuning.unstick.dead_links.is_some() { dead.shut() } else { Vec::new() };
    // [held fail-fast] The match's dead walks, as steps shut one way.
    let dead_walks = if tuning.unstick.dead_links.is_some() { dead.shut_walks(grid) } else { Vec::new() };
    // [held link] The walks a body was seen across: no bot keeps one shut for itself.
    let made_walks = dead.made_walks(grid);
    let dead_failing: std::sync::Arc<[(f32, f32, f32)]> = if tuning.unstick.dead_links.is_some() {
        dead.failing_landings().into()
    } else {
        std::sync::Arc::from([])
    };
    const MAX_INVALIDATED_PER_TICK: usize = 2;
    let mut invalidated = 0usize;
    for bot in bots.iter_mut() {
        bot.stuck.share_dead(dead_shut.clone());
        bot.stuck.share_dead_walks(dead_walks.clone(), now);
        bot.stuck.share_made_walks(made_walks.clone());
        bot.stuck.share_failing_landings(std::sync::Arc::clone(&dead_failing));
        if !newly_shut.is_empty()
            && invalidated < MAX_INVALIDATED_PER_TICK
            && bot.control.reacts()
            && !bot.motor.letting_go()
            && bot.motor.jumped().is_none()
            && bot.features.crossing.goal.is_none()
            && bot.routing.zone_walk.is_none()
            && !bot.stuck.escape.as_ref().is_some_and(super::escape::Escape::trying)
            && bot.routing.route.as_ref().is_some_and(|(route, _)| {
                let points = route.points();
                let start = route.segment();
                points.get(start..).is_some_and(|rem| {
                    rem.windows(2).any(|leg| {
                        let (a, b) = (leg[0].at, leg[1].at);
                        newly_shut.iter().any(|link| {
                            a.distance_xz(link.take_off) <= 0.35
                                && (a.y - link.take_off.y).abs() <= 0.5
                                && b.distance_xz(link.landing) <= 0.35
                                && (b.y - link.landing.y).abs() <= 0.5
                        })
                    })
                })
            })
        {
            bot.end_route(super::route_end::RouteEnd::LegUnwalked, now);
            invalidated += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::curve::{Explain, Score};
    use crate::v026g::bots::plays::{Candidate, PlayKind, Rank, TargetRef};
    use crate::v026g::bots::push::{Role, Target};
    use crate::v026g::bots::side::Scope;
    use crate::v026g::bots::signals::LifeSkill;

    fn cand(kind: PlayKind, target: TargetRef, rank: Rank, score: f32) -> Candidate {
        Candidate {
            kind,
            target,
            rank,
            score: Score::new(score),
            why: Explain::default(),
            slot: None,
        }
    }

    fn assign_of(kind: PlayKind, target: TargetRef) -> Assignment {
        Assignment {
            kind,
            target,
            slot: None,
            score: 0.8,
            since: 1_000,
            reason: "running",
        }
    }

    #[test]
    fn push_preemption_breaks_non_alarm_holds_but_respects_alarm_and_survival() {
        let target = Target::Container { id: 1, at: Vec3::new(68.0, 0.0, 30.0), batteries: 2 };
        let role = Role::Taker(target);
        // Non-alarm held Collect is preempted by Push Raid.
        let current = assign_of(PlayKind::Collect, TargetRef::Battery(2));
        let mut commit = team::Commit::Held;
        let mut cands = vec![
            cand(PlayKind::Collect, TargetRef::Battery(2), Rank::Objective, 0.88),
            cand(PlayKind::Raid, TargetRef::Container(1), Rank::Objective, 0.40),
        ];
        assert!(apply_push_preemption(role, &mut cands, Some(&current), &mut commit, false));
        assert_eq!(commit, team::Commit::Free);
        assert_eq!(cands[0].rank, Rank::Roam, "non-alarm Collect demoted below Push");
        assert_eq!(cands[1].rank, Rank::Objective);
        assert!(cands[1].score.get() >= 0.60);
        // Rank::Alarm Intercept stays Rank::Alarm and beats Push.
        let mut commit = team::Commit::Free;
        let mut with_alarm = vec![
            cand(PlayKind::Intercept, TargetRef::Place(3), Rank::Alarm, 0.70),
            cand(PlayKind::Raid, TargetRef::Container(1), Rank::Objective, 0.40),
        ];
        assert!(apply_push_preemption(role, &mut with_alarm, None, &mut commit, false));
        assert_eq!(with_alarm[0].rank, Rank::Alarm, "Alarm stays above Push");
        // Finish, ZoneWalk, Breach, and Survival (Heal/Retreat) are never preempted.
        for (cur, mut cm) in [
            (assign_of(PlayKind::Collect, TargetRef::Battery(2)), team::Commit::Finish),
            (assign_of(PlayKind::Collect, TargetRef::Battery(2)), team::Commit::ZoneWalk),
            (assign_of(PlayKind::Breach, TargetRef::ThreatSpot(1)), team::Commit::Held),
            (assign_of(PlayKind::Heal, TargetRef::None), team::Commit::Free),
            (assign_of(PlayKind::Retreat, TargetRef::None), team::Commit::Free),
        ] {
            let mut c = vec![
                cand(cur.kind, cur.target, Rank::Objective, 0.8),
                cand(PlayKind::Raid, TargetRef::Container(1), Rank::Objective, 0.5),
            ];
            assert!(!apply_push_preemption(role, &mut c, Some(&cur), &mut cm, false));
        }
    }

    fn place_view(place: Place, team: u8, feet: Vec3) -> super::super::view::PlaceView {
        super::super::view::PlaceView {
            place,
            side: Side::of_byte(team),
            part: crate::v026g::bots::side::Part::Whole,
            bot: true,
            present: true,
            alive: true,
            feet,
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 1.0,
            spawned: 0,
            kills: 0,
            deaths: 0,
            streak: 0,
            carried: Carried::Nothing,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            seat_height_m: None,
            fix_feet: None,
            colliding_with_player: false,
            by_night: Default::default(),
        }
    }

    fn match_view(clock: u32, places: Vec<super::super::view::PlaceView>) -> MatchView {
        MatchView {
            world_time: clock,
            mode: super::super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries),
            time: super::super::view::MatchTime::before_the_end(300.0, 600.0),
            standing: crate::v026g::bots::view::Standing::Teams { points: [0, 1], can_respawn: [true, true] },
            ..MatchView::for_test(clock, places)
        }
    }

    #[test]
    fn any_breach_gather_to_go_assigns_throw_first_to_first_frag_crosser() {
        let tuning = Tuning::default();
        let mut b0 = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut b1 = Bot::new(2, 1, Side::FIRST, None, &tuning);
        let mut b2 = Bot::new(3, 2, Side::FIRST, None, &tuning);
        // Crosser 0 has no frags left; crosser 1 carries 1 frag; pinner 2 carries 2 frags.
        b0.reflex.set_frags_left(Some(0));
        b1.reflex.set_frags_left(Some(1));
        b2.reflex.set_frags_left(Some(2));
        let mut bots = vec![Some(b0), Some(b1), Some(b2)];
        let view = match_view(
            5_000,
            vec![
                place_view(0, 0, Vec3::new(10.0, 0.0, 0.0)),
                place_view(1, 0, Vec3::new(12.0, 0.0, 0.0)),
                place_view(2, 0, Vec3::new(14.0, 0.0, 0.0)),
            ],
        );
        let spot_at = Vec3::new(30.0, 0.0, 0.0);
        let knowledge = TeamKnowledge::default();
        // Pinner (slot 2) is excluded; crosser 0 is empty -> crosser 1 gets throw_first_at.
        let picked = assign_breach_throw_first(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 5_000 }, [Some(0), Some(1), Some(2)], spot_at, 9_000);
        assert_eq!(picked, Some(1));
        // Token gate: calling again while crosser 1 holds an active frag execute returns None even if crosser 0 gains frags.
        bots[0].as_mut().unwrap().reflex.set_frags_left(Some(1));
        assert_eq!(
            assign_breach_throw_first(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 5_000 }, [Some(0), Some(1), Some(2)], spot_at, 9_000),
            None
        );
        // After window expires (no throw in flight / claim expired) and both crossers empty, nobody gets throw_first.
        bots[1].as_mut().unwrap().reflex.set_frags_left(Some(0));
        bots[0].as_mut().unwrap().reflex.set_frags_left(Some(0));
        assert_eq!(
            assign_breach_throw_first(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 12_000 }, [Some(0), Some(1), Some(2)], spot_at, 16_000),
            None
        );
    }

    #[test]
    fn push_commit_triggers_throw_first_for_single_escort_with_fresh_defender() {
        use crate::v026g::bots::know::{Percept, Source};
        let tuning = Tuning::default();
        let target_at = Vec3::new(60.0, 0.0, 30.0);
        let target = Target::Battery { index: 0, at: target_at };
        let mut taker = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut escort_a = Bot::new(2, 1, Side::FIRST, None, &tuning);
        let mut escort_b = Bot::new(3, 2, Side::FIRST, None, &tuning);
        taker.reflex.set_frags_left(Some(1));
        escort_a.reflex.set_frags_left(Some(0)); // out of frags
        escort_b.reflex.set_frags_left(Some(1)); // carries frag
        // Taker sensed a defender 6 m from target 3 s ago (`Track::own` within 10 s & 15 m).
        taker.memory.update(
            &[Percept {
                who: 5,
                at: target_at + Vec3::new(6.0, 0.0, 0.0),
                time: 7_000,
                source: Source::Heard,
                error_m: 1.0,
                busy: false,
            }],
            7_000,
            |_| 0,
            3_000,
            20_000,
        );
        let mut bots = vec![Some(taker), Some(escort_a), Some(escort_b)];
        let view = match_view(
            10_000,
            vec![
                place_view(0, 0, target_at - Vec3::new(14.0, 0.0, 0.0)),
                place_view(1, 0, target_at - Vec3::new(12.0, 0.0, 0.0)),
                place_view(2, 0, target_at - Vec3::new(15.0, 0.0, 0.0)),
            ],
        );
        let knowledge = TeamKnowledge::default();
        // Only ONE escort with a frag within grenade_m triggers throw_first_at (escort 1 is empty -> escort 2 picked).
        let picked = trigger_push_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 10_000 }, Side::FIRST, target, &[1, 2], Some(0));
        assert_eq!(picked, Some(2));
        // Token gate: calling again while escort 2 holds active execute does not double-assign another escort.
        bots[1].as_mut().unwrap().reflex.set_frags_left(Some(1));
        assert_eq!(
            trigger_push_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 10_500 }, Side::FIRST, target, &[1, 2], Some(0)),
            None
        );
        // Stale track (> 10 s old) does not trigger.
        let stale = trigger_push_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 20_000 }, Side::FIRST, target, &[1, 2], Some(0));
        assert_eq!(stale, None);
    }

    #[test]
    fn strike_commit_triggers_single_token_gated_frag_preferring_non_pinner() {
        use crate::v026g::bots::know::{Percept, Source};
        use crate::v026g::bots::tdm_strike::StrikeTarget;
        let tuning = Tuning::default();
        let target_at = Vec3::new(60.0, 0.0, 30.0);
        let target = StrikeTarget::Cluster { enemy: 5, at: target_at };
        let mut pinner = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut flanker_a = Bot::new(2, 1, Side::FIRST, None, &tuning);
        let mut flanker_b = Bot::new(3, 2, Side::FIRST, None, &tuning);
        pinner.reflex.set_frags_left(Some(2));
        flanker_a.reflex.set_frags_left(Some(1));
        flanker_b.reflex.set_frags_left(Some(1));
        pinner.memory.update(
            &[Percept {
                who: 5,
                at: target_at + Vec3::new(3.0, 0.0, 0.0),
                time: 8_000,
                source: Source::Seen,
                error_m: 0.5,
                busy: false,
            }],
            8_000,
            |_| 0,
            3_000,
            20_000,
        );
        let mut bots = vec![Some(pinner), Some(flanker_a), Some(flanker_b)];
        let view = match_view(
            10_000,
            vec![
                place_view(0, 0, target_at - Vec3::new(12.0, 0.0, 0.0)),
                place_view(1, 0, target_at - Vec3::new(15.0, 0.0, 0.0)),
                place_view(2, 0, target_at - Vec3::new(18.0, 0.0, 0.0)),
            ],
        );
        let mut knowledge = TeamKnowledge::default();
        // Prefers flanker over slot 0 (Pinner) when flanker has a frag in range.
        let picked = trigger_strike_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 10_000 }, Side::FIRST, target, &[0, 1, 2]);
        assert_eq!(picked, Some(1));
        assert!(bots[1].as_ref().unwrap().reflex.has_active_frag_execute(10_000, 6_000));
        // Second call in same window is blocked by token gate (max 1 active frag execute per Strike token).
        assert_eq!(
            trigger_strike_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 10_500 }, Side::FIRST, target, &[0, 1, 2]),
            None
        );
        // Team grenade claim also blocks a new Strike execute near the same corner.
        knowledge.claim_throw(9, target_at + Vec3::new(2.0, 0.0, 0.0), 17_000);
        assert_eq!(
            trigger_strike_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots), FragCx { view: &view, knowledge: &knowledge, combat: &tuning.aim.combat, now: 17_500 }, Side::FIRST, target, &[0, 1, 2]),
            None
        );
    }

    #[test]
    fn strike_gather_spot_validates_grid_and_rejects_offgrid_zero() {
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let centroid = Vec3::new(22.0, 0.0, 20.0);
        let from_node = tactics.world.grid.locate(centroid, 2.0);
        // Off-grid origin / spawn area point is rejected by strict validation.
        assert!(!valid_strike_gather(&tactics, Vec3::new(-500.0, 0.0, -500.0), from_node, Some(0), 10_000));
        assert!(!valid_strike_gather(&tactics, Vec3::ZERO, from_node, Some(0), 10_000));
        // Valid gather spot chosen by `strike_gather_spot` is on the grid, fine_goal, and outside spawn areas.
        let target_at = Vec3::new(55.0, 0.0, 12.0);
        let mut rng = Rng::new(7);
        let spot = strike_gather_spot(&tactics, target_at, Some(centroid), Some(0), 10_000, &mut rng)
            .expect("should find a cover spot behind the wall");
        assert_ne!(spot, Vec3::ZERO);
        assert!(valid_strike_gather(&tactics, spot, from_node, Some(0), 10_000));
    }

    #[test]
    fn idle_strike_gather_stops_lazily_after_two_valid_targets() {
        use super::super::tdm_strike::StrikeTarget;
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let centroid = Vec3::new(22.0, 0.0, 20.0);
        let mut rng = Rng::new(7);
        let raw_targets = vec![
            StrikeTarget::Cluster { enemy: 1, at: Vec3::new(-500.0, 0.0, -500.0) },
            StrikeTarget::Cluster { enemy: 2, at: Vec3::new(55.0, 0.0, 12.0) },
            StrikeTarget::Cluster { enemy: 3, at: Vec3::new(56.0, 0.0, 16.0) },
            StrikeTarget::Cluster { enemy: 4, at: Vec3::new(57.0, 0.0, 20.0) },
            StrikeTarget::Cluster { enemy: 5, at: Vec3::new(58.0, 0.0, 24.0) },
        ];
        let mut calls = 0usize;
        let selected = collect_idle_strike_targets(raw_targets, |target| {
            calls += 1;
            strike_gather_spot(&tactics, target.at(), Some(centroid), Some(0), 10_000, &mut rng)
        });
        assert_eq!(selected.len(), 2);
        assert_eq!(calls, 3, "must skip 1 invalid target, pick next 2 valid targets, and stop lazily");
        assert_eq!(selected[0].0.enemy(), 2);
        assert_eq!(selected[1].0.enemy(), 3);
    }

    #[test]
    fn push_commit_upgrades_escort_to_held_during_commit() {
        let a = assign_of(PlayKind::CoverHuman, TargetRef::Place(5));
        let role = Role::Escort { taker: 5 };
        assert_eq!(push_commit(false, role, &a), Some(team::Commit::Band));
        assert_eq!(push_commit(true, role, &a), Some(team::Commit::Held));
        // Escorting someone other than the push taker returns None.
        let other = assign_of(PlayKind::CoverHuman, TargetRef::Place(9));
        assert_eq!(push_commit(true, role, &other), None);
    }

    fn running(kind: PlayKind, target: TargetRef) -> Assignment {
        Assignment { kind, target, slot: None, score: 0.5, since: 100, reason: "test" }
    }

    /// [PL3] A bot on Retreat or in a TDM strike role is not free for the jobs and the Breaches (7ddf8190, 455,258 ms:
    /// crossers 1 on Retreat and 6 on the strike's Flank); one on its job's play keeps its role; a free bot stays free.
    #[test]
    fn a_bot_on_retreat_or_in_a_strike_role_takes_no_job_role() {
        use crate::v026g::bots::tdm_strike::{StrikeTarget, TdmStrike};
        use crate::v026g::bots::threat::Busy;
        let tuning = Tuning::default();
        let mut bot = Bot::new(1, 6, Side::SECOND, None, &tuning);
        let idle = TdmStrike::Idle;
        let target = StrikeTarget::HeldLine { id: 47, shooter: 0, at: Vec3::new(27.3, 1.5, 117.7) };
        let strike = TdmStrike::Gather { target, members: vec![6, 8], gather_at: Vec3::new(41.4, 1.8, 92.1), since: 448_331 };
        assert_eq!(job_busy(&bot, None, 1.0, false, &idle, 455_258), None);
        assert_eq!(job_busy(&bot, None, 1.0, false, &strike, 455_258), Some(Busy::Strike));
        bot.playing.assignment = Some(running(PlayKind::Retreat, TargetRef::None));
        assert_eq!(job_busy(&bot, None, 1.0, false, &idle, 455_258), Some(Busy::Retreat));
        // On its job's play (a Flank of the spot it holds the Flanker role of): free, whatever the strike says.
        bot.playing.assignment = Some(running(PlayKind::Flank, TargetRef::ThreatSpot(47)));
        assert_eq!(job_busy(&bot, None, 0.3, true, &strike, 455_258), None);
        // The old reasons keep their order: a carrier first; a held play (the Flank on a held spot it is not the job's bot
        // for) before low health.
        assert_eq!(job_busy(&bot, Some(objective::ObjectiveBusy::Carrying), 1.0, true, &strike, 455_258), Some(Busy::Carrier));
        assert_eq!(job_busy(&bot, None, 0.3, false, &idle, 455_258), Some(Busy::HeldPlay));
        // A Research capturer on its unit's stand (the objective's question, its play's answer): a held play.
        bot.playing.assignment = Some(running(PlayKind::Capture, TargetRef::Unit(0)));
        assert_eq!(job_busy(&bot, Some(objective::ObjectiveBusy::Holding), 1.0, false, &idle, 455_258), Some(Busy::HeldPlay));
        assert_eq!(job_busy(&bot, None, 1.0, false, &idle, 455_258), None);
        bot.playing.assignment = None;
        assert_eq!(job_busy(&bot, None, 0.3, false, &idle, 455_258), Some(Busy::LowHealth));
    }

    /// [PL3] The TDM strike recruits no bot holding a Flank job's role (7ddf8190: the Flanker of spot 47, given the role at
    /// 421,156 ms, was gathered by the strike at 425,717 ms and let the role go `outscored_by_Trade`).
    #[test]
    fn the_strike_recruits_no_job_role_holder() {
        let tuning = Tuning::default();
        let bot = Bot::new(1, 10, Side::SECOND, None, &tuning);
        let flanker = threat::Holder { place: 10, since: 421_156 };
        let other = threat::Holder { place: 12, since: 421_156 };
        assert!(strike_free(&bot, &[], &[], 425_717));
        assert!(strike_free(&bot, &[], &[threat::Job::for_test(47, 0, 421_156, Some(other), None)], 425_717));
        assert!(!strike_free(&bot, &[], &[threat::Job::for_test(47, 0, 421_156, Some(flanker), None)], 425_717));
        assert!(!strike_free(&bot, &[], &[threat::Job::for_test(47, 0, 421_156, None, Some(flanker))], 425_717));
    }

    #[test]
    fn tdm_strike_held_play_records_suspension_when_interrupted_by_retreat() {
        // `Trade(TargetRef::Point(_))` is not in `team::held_kind`, yet `tdm.strike` grants it `Commit::Held`.
        // Verify the suspension filter accepts any interrupted `Commit::Held` play while keeping `Retreat` running.
        let strike_point = TargetRef::Point(Vec3::new(-44.99, 20.94, -18.79));
        assert!(!team::held_kind(PlayKind::Trade, strike_point, None));

        let old = Assignment {
            kind: PlayKind::Trade,
            target: strike_point,
            slot: None,
            score: 0.7,
            since: 100,
            reason: "running strike",
        };
        let strike_cand = cand(PlayKind::Trade, strike_point, Rank::Objective, 0.7);
        let retreat_cand = cand(PlayKind::Retreat, TargetRef::None, Rank::Fight, 0.88);
        let decisions = team::assign(
            vec![team::Asking {
                place: 0,
                candidates: vec![strike_cand.clone(), retreat_cand.clone()],
                current: Some(&old),
                commit: team::Commit::Held,
            }],
            1_000,
        );
        assert_eq!(decisions[0].assignment.kind, PlayKind::Retreat);
        assert_eq!(decisions[0].assignment.reason, team::INTERRUPT_REASON);

        let mut suspended = Vec::new();
        update_suspended(&mut suspended, 0, &decisions[0].assignment, decisions[0].changed, true, Some(&old), 1_000);
        assert_eq!(
            suspended,
            vec![team::Suspended { place: 0, kind: PlayKind::Trade, target: strike_point, at: 1_000 }]
        );

        // Next poll with `Commit::Resumes`: `Retreat` (`survival`) stays active instead of flip-flopping back to `Trade`.
        let next = team::assign(
            vec![team::Asking {
                place: 0,
                candidates: vec![strike_cand, retreat_cand],
                current: Some(&decisions[0].assignment),
                commit: team::Commit::Resumes { kind: PlayKind::Trade, target: strike_point },
            }],
            1_500,
        );
        assert!(!next[0].changed);
        assert_eq!(next[0].assignment.kind, PlayKind::Retreat);
        update_suspended(&mut suspended, 0, &next[0].assignment, next[0].changed, false, Some(&decisions[0].assignment), 1_500);
        assert_eq!(suspended.len(), 1, "active Retreat must keep suspended strike intact");
    }

    #[test]
    fn push_commit_second_frag_requires_075_readiness_and_two_spaced_defenders() {
        use crate::v026g::bots::know::{Percept, Source};
        let tuning = Tuning::default();
        let target_at = Vec3::new(60.0, 0.0, 30.0);
        let target = Target::Battery { index: 0, at: target_at };
        let knowledge = TeamKnowledge::default();

        let setup = |skill: f32, defenders: &[Vec3]| {
            let mut taker = Bot::new(1, 0, Side::FIRST, None, &tuning);
            let mut escort_a = Bot::new(2, 1, Side::FIRST, None, &tuning);
            let mut escort_b = Bot::new(3, 2, Side::FIRST, None, &tuning);
            for bot in [&mut taker, &mut escort_a, &mut escort_b] {
                bot.take_skill(LifeSkill::even(skill));
            }
            taker.reflex.set_frags_left(Some(1));
            escort_a.reflex.set_frags_left(Some(1));
            escort_b.reflex.set_frags_left(Some(1));
            let percepts: Vec<Percept> = defenders
                .iter()
                .enumerate()
                .map(|(i, &at)| Percept {
                    who: 5 + i,
                    at,
                    time: 8_000,
                    source: Source::Heard,
                    error_m: 0.5,
                    busy: false,
                })
                .collect();
            taker.memory.update(&percepts, 8_000, |_| 0, 3_000, 20_000);
            let bots = vec![Some(taker), Some(escort_a), Some(escort_b)];
            let view = match_view(
                10_000,
                vec![
                    place_view(0, 0, target_at - Vec3::new(14.0, 0.0, 0.0)),
                    place_view(1, 0, target_at - Vec3::new(15.0, 0.0, 4.0)),
                    place_view(2, 0, target_at - Vec3::new(16.0, 0.0, -4.0)),
                ],
            );
            (bots, view)
        };

        let two_spaced = [
            target_at + Vec3::new(5.0, 0.0, -5.0),
            target_at + Vec3::new(5.0, 0.0, 5.0), // 10 m apart (>= grenade_claim_m = 8 m)
        ];
        // 1. At skill == 0.60, exact 1-thrower behavior even against 2 spaced defenders.
        let (mut bots_06, view_06) = setup(0.60, &two_spaced);
        assert_eq!(
            trigger_push_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots_06), FragCx { view: &view_06, knowledge: &knowledge, combat: &tuning.aim.combat, now: 10_000 }, Side::FIRST, target, &[1, 2], Some(0)),
            Some(1)
        );
        assert!(bots_06[1].as_ref().unwrap().reflex.throw_order().is_some());
        assert!(bots_06[2].as_ref().unwrap().reflex.throw_order().is_none(), "skill 0.60 must never trigger 2nd thrower");

        // 2. At skill == 0.75 vs only 1 defender, capped at 1 thrower.
        let (mut bots_one, view_one) = setup(0.75, &two_spaced[..1]);
        assert_eq!(
            trigger_push_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots_one), FragCx { view: &view_one, knowledge: &knowledge, combat: &tuning.aim.combat, now: 10_000 }, Side::FIRST, target, &[1, 2], Some(0)),
            Some(1)
        );
        assert!(bots_one[1].as_ref().unwrap().reflex.throw_order().is_some());
        assert!(bots_one[2].as_ref().unwrap().reflex.throw_order().is_none(), "single defender caps at 1 thrower");

        // 3. At skill == 0.75 vs 2 defenders too close (< grenade_claim_m = 8 m), capped at 1 thrower.
        let two_close = [target_at + Vec3::new(4.0, 0.0, -1.5), target_at + Vec3::new(4.0, 0.0, 1.5)];
        let (mut bots_close, view_close) = setup(0.75, &two_close);
        assert_eq!(
            trigger_push_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots_close), FragCx { view: &view_close, knowledge: &knowledge, combat: &tuning.aim.combat, now: 10_000 }, Side::FIRST, target, &[1, 2], Some(0)),
            Some(1)
        );
        assert!(bots_close[2].as_ref().unwrap().reflex.throw_order().is_none(), "too-close defenders cap at 1 thrower");

        // 4. At skill == 0.75 vs 2 spaced defenders (>= grenade_claim_m apart), BOTH escorts target distinct defenders!
        let (mut bots_075, view_075) = setup(0.75, &two_spaced);
        assert_eq!(
            trigger_push_commit_frag(&mut ScopeBots::of(Scope::FIRST, &mut bots_075), FragCx { view: &view_075, knowledge: &knowledge, combat: &tuning.aim.combat, now: 10_000 }, Side::FIRST, target, &[1, 2], Some(0)),
            Some(1)
        );
        let ord_1 = bots_075[1].as_ref().unwrap().reflex.throw_order().expect("escort 1 active");
        let ord_2 = bots_075[2].as_ref().unwrap().reflex.throw_order().expect("escort 2 active at skill 0.75");
        assert!(
            ord_1.0.distance_xz(ord_2.0) >= tuning.aim.combat.grenade_claim_m,
            "two throwers must target distinct spots: {ord_1:?} vs {ord_2:?}"
        );
    }

    /// A stage runs in the pass of a side that has what it needs: all but the lone traps in a team's, and in a lone player's the nine
    /// that need nobody else, with his traps.
    #[test]
    fn a_stage_runs_where_the_side_has_what_it_needs() {
        let of = |side: Side| COMMANDER_STAGES.iter().map(|(runs, _)| runs.in_pass_of(side)).collect::<Vec<_>>();
        let lone_traps = COMMANDER_STAGES.iter().position(|(runs, _)| *runs == Runs::WithoutMates).expect("the lone traps' stage");
        for (at, runs) in of(Side::FIRST).into_iter().enumerate() {
            assert_eq!(runs, at != lone_traps, "stage {at}");
        }
        let alone: Vec<usize> = of(Side::Lone(3)).into_iter().enumerate().filter(|&(_, runs)| runs).map(|(at, _)| at).collect();
        assert_eq!(alone, [0, 1, 2, 7, 8, 9, 11, 12, 23, 26]);
    }

    /// [TR2] The trace's `ended` tells each way a play is left: the commander's (an interrupter, a resume, the margin, no
    /// longer a candidate, a higher band, a candidate not free) and the bot's own (its play's end in this life, a new life
    /// after a death, the match's first play).
    #[test]
    fn the_takes_record_says_why_the_play_before_ended() {
        let mut me = place_view(2, 0, Vec3::ZERO);
        me.spawned = 50_000;
        let replaced = |left, taken, reason| PlayEnded::of(Some((left, taken)), reason, &[], &me);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Alarm), team::INTERRUPT_REASON), PlayEnded::Interrupt);
        assert_eq!(replaced(Some(Rank::Alarm), Some(Rank::Objective), team::RESUME_REASON), PlayEnded::Resumed);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Objective), team::MARGIN_REASON), PlayEnded::Margin);
        assert_eq!(replaced(None, Some(Rank::Objective), team::RAN_OUT_REASON), PlayEnded::Dropped);
        assert!(Rank::Alarm > Rank::Objective);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Alarm), team::RAN_OUT_REASON), PlayEnded::HigherBand);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Objective), team::RAN_OUT_REASON), PlayEnded::NotFree);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Objective), "the best play"), PlayEnded::Other);
        // No play replaced: the latest play that ended in this life ended itself; one of the life before does not count.
        let ran = [(PlayKind::Trade, 52_000), (PlayKind::Collect, 40_000), (PlayKind::Roam, 51_000)];
        assert_eq!(PlayEnded::of(None, "the best play", &ran, &me), PlayEnded::OwnEnd { play: PlayKind::Trade, at: 52_000 });
        let before = [(PlayKind::Collect, 40_000)];
        assert_eq!(PlayEnded::of(None, "the best play", &before, &me), PlayEnded::Start);
        me.deaths = 1;
        assert_eq!(PlayEnded::of(None, "the best play", &before, &me), PlayEnded::Death);
        let json = PlayEnded::OwnEnd { play: PlayKind::Trade, at: 52_000 }.json(None, 52_300);
        assert_eq!(json, serde_json::json!({"why": "own_end", "play": "Trade", "ms_ago": 300}));
        assert_eq!(PlayEnded::Margin.json(Some(PlayKind::Cut), 9_000)["play"], "Cut");
        assert_eq!(PlayEnded::Death.json(None, 9_000), serde_json::json!({"why": "death", "play": null, "ms_ago": null}));
    }
}
