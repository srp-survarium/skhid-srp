//! [fix-team push `mods.push`] A team behind on points pushes as one (`owner-final3/PUSH-DESIGN.md` §3; the owner's local
//! matches of 2026-11-19: "pushing alone in battery matches when they are behind is not enough"). A push is one team-level
//! state with a target and a group, not a mood that raises scores (P5: nothing held a push to its objective):
//!
//! - **When:** the team is `behind_by` points behind in a battery mode, or [OB3] level with every battery of the map in the
//!   containers and none to come ([`Opening`]), no enemy carries one of ours (Intercept's, as today), and it has a target and
//!   enough bots: at least `min_group`, or the defenders the team knows near the target.
//! - **What:** the enemy's container (a Raid) or a contested lying battery (a Collect: one with a defender known within 25 m),
//!   the one with the fewest known defenders, then the nearest. A carried one is Intercept's, as today.
//! - **Who:** one more bot than it needs, the nearest to the target, but one bot by our own container when the team has
//!   four or more (one persistent defender; UT2003's squads, CTF Arena's template). The taker is the nearest with health over
//!   `taker_health` and runs the take; the escorts follow it (CoverHuman aimed at the taker, UT's formation centre). A taker
//!   who dies is replaced by the escort nearest the target.
//! - **Gather, then commit:** the escorts meet on the taker; the group commits once `gather_m` of it holds as many as the
//!   defenders known near the target, or after `gather_s`. Gathering and committed, the members' plays are held against
//!   their band; only the alarm band (a theft, a mate's death to trade, a carrier) takes them.
//! - **A second taker** (`second`): committed on a target that holds another battery (their container two or more, or a
//!   second lying battery within 25 m), one escort takes that one too when its chance of getting away ([`Escape::chance`]:
//!   the escorts left against the enemies by the target, those who can cut its way home off and the known shooters' lanes on
//!   it) is at least `escape_min`. The two carriers go home under the escorts left.
//! - **Home:** a taker carries: the push brings it home (today's Escort plays on our carrier), the other taker still taking.
//! - **End:** the batteries home, the carriers lost, the group outnumbered by the known defenders for `short_s`, no taker left,
//!   or the target gone (the container empty). Being level again does not end a push (the owner, 2026-11-19); starting one
//!   needs the team behind, or level with nothing left to collect. Then it rests `rest_s`, for the respawns: the next push
//!   does not trickle in one by one (owner-16 §2).
//!
//! The members' attack gates count the guard net of the push's own (`Ctx::push_net`, P1).

use mapdata::Vec3;
use survarium::v026g::loadouts::BotRole;

use super::plays::{ENEMIES_NEAR_M, PlayKind, TargetRef};
use super::tuning::{PushRule, SecondTaker};
use super::view::{MatchView, Place};

/// What a push takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    /// The enemy's container `id`, at `at`, holding `batteries`: a Raid.
    Container { id: u8, at: Vec3, batteries: usize },
    /// Battery `index` lying at `at` as the team knows it, defended: a Collect.
    Battery { index: usize, at: Vec3 },
}

impl Target {
    pub(super) fn at(self) -> Vec3 {
        match self {
            Target::Container { at, .. } | Target::Battery { at, .. } => at,
        }
    }

    /// The taker's play on it.
    pub(super) fn play(self) -> (PlayKind, TargetRef) {
        match self {
            Target::Container { id, .. } => (PlayKind::Raid, TargetRef::Container(id)),
            Target::Battery { index, .. } => (PlayKind::Collect, TargetRef::Battery(index)),
        }
    }

    /// Whether `other` is the same container or battery (where the team knows a battery lies moves with what it sees).
    fn same(self, other: Target) -> bool {
        self.play().1 == other.play().1
    }
}

/// One live bot of the team as the push reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Member {
    pub(super) place: Place,
    pub(super) at: Vec3,
    pub(super) health: f32,
    pub(super) carrying: bool,
    /// Free to be recruited into a new push (not in a fight, zone walk, Finish, or Breach).
    pub(super) free: bool,
    /// Optional loadout archetype for role preference (None in standalone tests).
    pub(super) role: Option<BotRole>,
    /// Whether this bot currently carries an unused frag grenade.
    pub(super) has_frag: bool,
}

/// An escort carrying within this ground distance of the push's target is counted as having
/// taken the target; a pickup farther off is an unrelated loose battery and does not turn the
/// push into `Push::Home`.
const ESCORT_TAKE_NEAR_M: f32 = 8.0;

/// [second taker] What stands between a carrier at the push's target and our container: the inputs of [`Escape::chance`],
/// each from the world, the team's knowledge or the game data ([`Escape::of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Escape {
    /// The carrier's way home, metres (the side's route, else the straight way times Intercept's `path_factor`).
    way_m: f32,
    /// Known enemies within 25 m of the target ([`ENEMIES_NEAR_M`], the push's defenders).
    near: usize,
    /// The other known enemies within 25 m of a point of that way they can be on no later than the carrier ([`cuts_off`]).
    cut_offs: usize,
    /// The team's held threat lines (its threat map, `threat::Picture::held`) whose lanes cover a point of the way, their
    /// shooters not among the cut-offs: a known shooter who need not come to the way to stop it.
    lanes: usize,
}

impl Escape {
    /// The escape of a carrier walking `way` (`(metres along it, point)`, its first point the target, its last our container,
    /// `way_m` long) at `carrier_mps`, from the known enemies `enemies` (each `(place, at)`: those within 25 m of the target,
    /// the others who cut the way off sprinting at `hunter_mps`), and the shooters of the held lines that cover a point of it
    /// (`covering`); each man counted once.
    ///
    /// The speeds are the game data's (PROVEN): a carrier does not sprint (the battery's hands refuse it, 0x2DBF9B ->
    /// 0x397C20; Intercept's `carrier_speed`), so it walks at the body's forward walk, 3.5 m/s; a man after it sprints,
    /// 4.9587 m/s (`kin::Kinematics::default()`, F5 on traced steps).
    pub(super) fn of(
        way: &[(f32, Vec3)],
        way_m: f32,
        enemies: &[(Place, Vec3)],
        covering: &[Place],
        carrier_mps: f32,
        hunter_mps: f32,
    ) -> Escape {
        let target = way.first().map(|&(_, q)| q);
        let by_target = |at: Vec3| target.is_some_and(|t| at.distance_xz(t) < ENEMIES_NEAR_M);
        let near: Vec<Place> = enemies.iter().filter(|&&(_, at)| by_target(at)).map(|&(place, _)| place).collect();
        let cut: Vec<Place> = enemies
            .iter()
            .filter(|&&(place, at)| !near.contains(&place) && cuts_off(at, way, carrier_mps, hunter_mps))
            .map(|&(place, _)| place)
            .collect();
        let mut lanes: Vec<Place> =
            covering.iter().copied().filter(|shooter| !near.contains(shooter) && !cut.contains(shooter)).collect();
        lanes.sort_unstable();
        lanes.dedup();
        Escape { way_m, near: near.len(), cut_offs: cut.len(), lanes: lanes.len() }
    }

    /// The chance a carrier gets away with `cover` escorts by it: the escorts' share of all who meet on its way,
    /// `cover / (cover + near + cut_offs + lanes)`, 1 when nobody can stop it. Each who can stop it counts one, each escort one: the
    /// push's own rule of numbers (it commits when its escorts on the taker match the defenders, it ends outnumbered).
    ///
    /// Measured on the 51 carries of the owner's 3 matches of 2026-11-19 (recordings, true positions, the way straight times
    /// 1.25): of the enemies alive at the pick-up, those within 25 m of it came within 20 m of the carrier in 25 of 30, the
    /// cut-offs in 6 of 21, all others in 15 of 323; carries this scored 0.66 or more came home 26 of 36, under it 5 of 15
    /// (under 0.5: 1 of 8). `wsl-out/push/st_carries.py`.
    fn chance(&self, cover: usize) -> f32 {
        let against = self.near + self.cut_offs + self.lanes;
        if against == 0 {
            return 1.0;
        }
        cover as f32 / (cover + against) as f32
    }
}

/// Whether a man at `at` is within 25 m ([`ENEMIES_NEAR_M`], the ring a target's defenders are counted in) of a point of `way`
/// he can be at, sprinting at `hunter_mps`, no later than a carrier that walks it from its start at `carrier_mps`. His walk is
/// the straight line (a lower bound of his). The ring is measured: anyone who could sprint to some point first (the test
/// without it) took in 142 enemies of the owner's carries of whom 13 came at the carrier; within 25 m of the way, 6 of 21
/// ([`Escape::chance`]).
fn cuts_off(at: Vec3, way: &[(f32, Vec3)], carrier_mps: f32, hunter_mps: f32) -> bool {
    way.iter().any(|&(s, q)| {
        let d = at.distance_xz(q);
        d < ENEMIES_NEAR_M && d / hunter_mps.max(0.1) <= s / carrier_mps.max(0.1)
    })
}

/// Why a team may open a push ([`opening`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opening {
    /// Behind by the rule ([`PushRule::behind`]).
    Behind,
    /// [OB3] Level, with every battery of the map in the containers and none to come ([`Stock::none_free`]): nothing is left
    /// to collect, and the only point left is in their container (live 2026-12-04, 335cec5f: 5:5 with all 10 batteries
    /// stored from 524.6 s to 864.0 s, no push in those 340 s, a draw).
    LevelAllStored,
}

/// [OB3] The map's batteries as the HUD tells them: those in the containers (the score), of the match's, and whether more
/// come on a clock (timed batteries).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stock {
    stored: usize,
    batteries: usize,
    refills: bool,
}

impl Stock {
    /// The stock `view` shows: the batteries in the containers (the HUD's score), the match's batteries, and whether the
    /// mode brings more on a clock.
    pub(super) fn of(view: &MatchView) -> Stock {
        Stock {
            stored: view.containers.iter().map(|c| c.batteries).sum(),
            batteries: view.batteries.len(),
            refills: view.objective().refills_on_a_clock(),
        }
    }

    /// No battery is free: none lies on the map or in a spawner, none is carried, none comes on a clock.
    fn none_free(self) -> bool {
        !self.refills && self.batteries > 0 && self.stored >= self.batteries
    }
}

/// Whether a team `score_gap` points ahead (negative: behind) in a battery mode may open a push with `stock`, and why: behind
/// by the rule, or [OB3] level (a tie: the points are whole) with no battery free.
pub(super) fn opening(rule: &PushRule, score_gap: f32, stock: Stock) -> Option<Opening> {
    if rule.behind(score_gap) {
        Some(Opening::Behind)
    } else if score_gap.abs() < 0.5 && stock.none_free() {
        Some(Opening::LevelAllStored)
    } else {
        None
    }
}

/// What the commander knows at its tick, for the push.
pub(super) struct Picture<'a> {
    pub(super) now: u32,
    /// Why the team may open a push in a battery mode ([`opening`]); none: it may not (a push under way goes on).
    pub(super) opening: Option<Opening>,
    /// Symmetric `[0, 1]` deficit severity (`MatchSignals::behind()`), scaling rest/gather cadence.
    pub(super) behind_share: f32,
    /// Fair match HUD time remaining, seconds (`MatchSignals::time_left_s`).
    pub(super) time_left_s: f32,
    /// Fair match HUD share of enemy team currently dead on respawn timers (`MatchSignals::enemies_dead`).
    pub(super) enemies_dead_share: f32,
    /// An enemy carries one of our batteries: Intercept's, the push waits.
    pub(super) enemy_carrier: bool,
    /// Total entered bots on this team (alive + dead), used to scale small-team launch size.
    pub(super) team_bots: usize,
    /// The team's live bots.
    pub(super) bots: &'a [Member],
    /// Our container.
    pub(super) home: Vec3,
    /// What a push may take, each with the enemies the team knows within 25 m of it.
    pub(super) targets: &'a [(Target, usize)],
    /// Weak-side scores (`RegionField::weak_side_score`) parallel to `targets` for tie-breaking.
    pub(super) target_weakness: &'a [f32],
    /// Whether a friendly post-frag flush window is active near the push target.
    pub(super) target_flushed: bool,
    /// [second taker] The escape from the push's target, when its tick may pick a second taker ([`Push::second_wanted`]).
    pub(super) escape: Option<Escape>,
    /// [fix-team logging] The enemies alive, where the worlds put them (the truth, not the team's knowledge): the push's lines
    /// count them by the target. No decision reads them.
    pub(super) enemies: &'a [Vec3],
}

impl Picture<'_> {
    /// The team is behind by the rule ([`PushRule::behind`]): the cadence's urgency reads it; a level push keeps the rule's
    /// own times.
    fn behind(&self) -> bool {
        self.opening == Some(Opening::Behind)
    }

    fn bot(&self, place: Place) -> Option<&Member> {
        self.bots.iter().find(|b| b.place == place)
    }

    fn weakness_of(&self, target: Target) -> f32 {
        self.targets
            .iter()
            .position(|(t, _)| t.same(target))
            .and_then(|i| self.target_weakness.get(i).copied())
            .unwrap_or(0.0)
    }

    /// [fix-team logging] By `target`: our live bots within 25 m of it, of them the members of `push`, and the enemies alive
    /// there (the truth): the push line's counts.
    fn at_target(&self, target: Target, push: &[Place]) -> (usize, usize, usize) {
        let near = |at: Vec3| at.distance_xz(target.at()) < ENEMIES_NEAR_M;
        let ours: Vec<&Member> = self.bots.iter().filter(|b| near(b.at)).collect();
        let members = ours.iter().filter(|b| push.contains(&b.place)).count();
        (ours.len(), members, self.enemies.iter().filter(|&&e| near(e)).count())
    }

    fn defenders(&self, target: Target) -> Option<usize> {
        self.targets.iter().find(|(t, _)| t.same(target)).map(|&(_, n)| n)
    }

    /// `target` as this tick sees it (a container's batteries, where a battery lies), if it is still there.
    fn now_of(&self, target: Target) -> Option<Target> {
        self.targets.iter().find(|(t, _)| t.same(target)).map(|&(t, _)| t)
    }
}

/// [second taker] A second battery of `target` for a second taker: their container itself when it holds two or more, else the
/// lying battery nearest `target` within 25 m of it (the ring its defenders are counted in, [`ENEMIES_NEAR_M`]).
fn second_target(targets: &[(Target, usize)], target: Target) -> Option<Target> {
    let now = targets.iter().find(|(t, _)| t.same(target)).map(|&(t, _)| t)?;
    match now {
        Target::Container { batteries, .. } => (batteries >= 2).then_some(now),
        Target::Battery { at, .. } => targets
            .iter()
            .map(|&(t, _)| t)
            .filter(|t| matches!(t, Target::Battery { .. }) && !t.same(now) && t.at().distance_xz(at) < ENEMIES_NEAR_M)
            .min_by(|a, b| a.at().distance_xz(at).total_cmp(&b.at().distance_xz(at))),
    }
}

/// [second taker] A member taking a second battery of the push's target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Second {
    pub(super) place: Place,
    pub(super) target: Target,
}

/// [second taker] Bringing one home, the push's other taker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Other {
    /// It carries one too: home with the first.
    Carrying(Place),
    /// It still takes its own.
    Taking(Second),
}

/// The team's push.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Push {
    #[default]
    Idle,
    /// After a push, until the respawns are back (`since`: when rest started; `until`: nominal end).
    Resting { since: u32, until: u32 },
    /// The escorts meet on the taker.
    Gather { target: Target, taker: Place, escorts: Vec<Place>, since: u32 },
    /// The group goes in, held; `short_since`: since when the known defenders outnumber it; `second`: an escort taking a
    /// second battery of the target.
    Commit { target: Target, taker: Place, escorts: Vec<Place>, short_since: Option<u32>, second: Option<Second> },
    /// A taker carries: the group brings it home; `other`: the push's other taker, carrying or still taking.
    Home { carrier: Place, other: Option<Other>, escorts: Vec<Place> },
}

/// A bot's part in the push.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Role {
    /// It runs the take on the target.
    Taker(Target),
    /// It follows the taker.
    Escort { taker: Place },
    /// It escorts our carrier home (Escort's plays).
    Home { carrier: Place },
}

/// Why a push ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// The (last) carrier came home.
    Home,
    /// The (last) carrier died or dropped it away from home.
    Lost,
    /// The known defenders outnumbered the group for `short_s`.
    Outnumbered,
    /// No live member could take.
    NoTaker,
    /// The target is gone (their container empty).
    TargetGone,
}

/// [second taker] A second carrier's chance of getting away and what it was made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chance {
    chance: f32,
    /// The escorts left by the taker (within `group_m`).
    cover: usize,
    escape: Escape,
}

/// What a tick of the push did (its log line).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Event {
    Started { target: Target, taker: Place, group: usize, defenders: usize, why: Opening },
    Committed { near: usize, defenders: usize, waited: bool },
    /// [second taker] An escort takes a second battery: its chance of getting away, what it was made of, and the bar `min` it
    /// met.
    Second { second: Second, chance: Chance, min: f32 },
    Took { carrier: Place },
    /// [second taker] One of two carriers let go, home or not; the push goes on with the other.
    Carried { carrier: Place, home: bool },
    Ended(End),
}

fn target_name(t: Target) -> String {
    match t {
        Target::Container { id, .. } => format!("their container {id}"),
        Target::Battery { index, .. } => format!("battery {index}"),
    }
}

impl Event {
    /// [fix-team push, item 3] The event's log line (the team's note, after "team T: "): the target, the group, the defenders
    /// the team knows within 25 m of the target, the net count, the outcome. `before` is the push the tick began with, `after`
    /// the one it left, `p` its picture.
    pub(super) fn line(&self, before: &Push, after: &Push, p: &Picture) -> String {
        let net = |defenders: usize, group: usize| defenders.saturating_sub(group);
        let counts = |target: Option<Target>, push: &[Place]| {
            target.map_or_else(String::new, |t| {
                let (ours, members, theirs) = p.at_target(t, push);
                format!("; at the target ours {ours} bots ({members} of the push), theirs {theirs} there")
            })
        };
        match self {
            // [OB3] With why it opened, last (the readers parse the line up to the net count): behind, or level with no battery
            // free and the time left.
            Event::Started { target: t, taker, group, defenders, why } => format!(
                "push on {} started: taker {taker}, group {group} {:?}, {defenders} defenders known, net {}; opened {}",
                target_name(*t),
                after.members(),
                net(*defenders, *group),
                match why {
                    Opening::Behind => "behind".to_string(),
                    Opening::LevelAllStored => format!("level, no battery free, {:.0} s left", p.time_left_s),
                }
            ),
            // [fix-team logging] With the taker and both counts at the target: ours (and of them the push's), the defenders the
            // team knows and the enemies there.
            Event::Committed { near, defenders, waited } => format!(
                "push on {} committed: taker {}, {near} on the taker, {defenders} defenders known, net {}, {}{}",
                before.target().map_or_else(|| "?".to_string(), target_name),
                after.takers().first().map_or_else(|| "?".to_string(), |(t, _)| t.to_string()),
                net(*defenders, *near),
                if *waited { "after the gather time" } else { "gathered" },
                counts(before.target(), &after.members())
            ),
            Event::Second { second, chance: c, min } => format!(
                "push on {}: second taker {} on {}, escape {:.2} (at least {min:.2}): cover {} against {} by the target, {} \
                 cut-offs and {} lanes on a {:.0} m way home",
                after.target().map_or_else(|| "?".to_string(), target_name),
                second.place,
                target_name(second.target),
                c.chance,
                c.cover,
                c.escape.near,
                c.escape.cut_offs,
                c.escape.lanes,
                c.escape.way_m
            ),
            // [fix-team logging] What was taken: a steal from their container, or a lying battery.
            Event::Took { carrier } => {
                let group = before.members();
                let what = match before.target() {
                    Some(Target::Container { id, .. }) => format!(" (stole from their container {id})"),
                    Some(Target::Battery { index, .. }) => format!(" (took battery {index})"),
                    None => String::new(),
                };
                format!(
                    "push: {carrier} took a battery{what}, home with {:?}",
                    group.iter().filter(|&&m| m != *carrier).collect::<Vec<_>>()
                )
            }
            Event::Carried { carrier, home } => {
                format!("push: {carrier} {}, the push goes on with {:?}", if *home { "brought one home" } else { "lost its battery" }, after.members())
            }
            // [fix-team logging] With the outcome in words and both counts at the target.
            Event::Ended(why) => {
                let members = before.members();
                let alive = members.iter().filter(|&&m| p.bot(m).is_some()).count();
                let defenders = before.target().and_then(|t| p.defenders(t));
                let outcome = match why {
                    End::Home => "gained: the battery home",
                    End::Lost => "lost the carrier",
                    End::Outnumbered => "outnumbered",
                    End::NoTaker => "lost men: no taker left",
                    End::TargetGone => "the target gone",
                };
                format!(
                    "push{} ended: {why:?}, {outcome} (group {:?}, {alive} alive{}{})",
                    before.target().map_or_else(String::new, |t| format!(" on {}", target_name(t))),
                    members,
                    defenders.map_or_else(String::new, |d| format!(", {d} defenders known, net {}", net(d, alive))),
                    counts(before.target(), &members)
                )
            }
        }
    }
}

impl Push {
    /// `place`'s part in it, if any.
    pub(super) fn role(&self, place: Place) -> Option<Role> {
        match self {
            Push::Gather { target, taker, escorts, .. } => {
                if *taker == place {
                    Some(Role::Taker(*target))
                } else {
                    escorts.contains(&place).then_some(Role::Escort { taker: *taker })
                }
            }
            Push::Commit { target, taker, escorts, second, .. } => {
                if *taker == place {
                    Some(Role::Taker(*target))
                } else if let Some(s) = second.filter(|s| s.place == place) {
                    Some(Role::Taker(s.target))
                } else {
                    escorts.contains(&place).then_some(Role::Escort { taker: *taker })
                }
            }
            Push::Home { carrier, other, escorts } => match other {
                Some(Other::Taking(s)) if s.place == place => Some(Role::Taker(s.target)),
                _ => escorts.contains(&place).then_some(Role::Home { carrier: *carrier }),
            },
            Push::Idle | Push::Resting { .. } => None,
        }
    }

    /// The push's members (taker or carrier first, then the other taker), none when idle or resting.
    pub(super) fn members(&self) -> Vec<Place> {
        match self {
            Push::Gather { taker, escorts, .. } => std::iter::once(*taker).chain(escorts.iter().copied()).collect(),
            Push::Commit { taker, escorts, second, .. } => {
                std::iter::once(*taker).chain(second.map(|s| s.place)).chain(escorts.iter().copied()).collect()
            }
            Push::Home { carrier, other, escorts } => {
                let other = other.map(|o| match o {
                    Other::Carrying(c) => c,
                    Other::Taking(s) => s.place,
                });
                std::iter::once(*carrier).chain(other).chain(escorts.iter().copied()).collect()
            }
            Push::Idle | Push::Resting { .. } => Vec::new(),
        }
    }

    /// The target it goes for, gathering or committed.
    pub(super) fn target(&self) -> Option<Target> {
        match self {
            Push::Gather { target, .. } | Push::Commit { target, .. } => Some(*target),
            _ => None,
        }
    }

    /// Its takers still taking and their targets: the taker, a second taker, the other taker of a push bringing one home.
    pub(super) fn takers(&self) -> Vec<(Place, Target)> {
        match self {
            Push::Gather { target, taker, .. } => vec![(*taker, *target)],
            Push::Commit { target, taker, second, .. } => {
                std::iter::once((*taker, *target)).chain(second.map(|s| (s.place, s.target))).collect()
            }
            Push::Home { other: Some(Other::Taking(s)), .. } => vec![(s.place, s.target)],
            _ => Vec::new(),
        }
    }

    /// The index of `place` among the push's escorts (for formation spread), if it is an escort.
    pub(super) fn escort_index(&self, place: Place) -> Option<usize> {
        let escorts = match self {
            Push::Gather { escorts, .. } | Push::Commit { escorts, .. } | Push::Home { escorts, .. } => escorts,
            Push::Idle | Push::Resting { .. } => return None,
        };
        escorts.iter().position(|&p| p == place)
    }

    /// [second taker] The target whose way home this tick's pick of a second taker reads ([`Picture::escape`]): a committed
    /// push with no second taker on a target that holds another battery; none otherwise (no way searched).
    pub(super) fn second_wanted(&self, targets: &[(Target, usize)], rule: &PushRule) -> Option<Target> {
        match self {
            Push::Commit { target, second: None, escorts, .. } if rule.second.is_some() && !escorts.is_empty() => {
                second_target(targets, *target).map(|_| *target)
            }
            _ => None,
        }
    }

    /// The push at the commander's tick `p`, and what it did: the one transition of the state.
    pub(super) fn next(self, p: &Picture, rule: &PushRule) -> (Push, Vec<Event>) {
        let end = |why| (rest(p, rule), vec![Event::Ended(why)]);
        match self {
            Push::Idle => start(p, rule),
            Push::Resting { since, until } => {
                let nominal_ms = until.saturating_sub(since);
                let urgency_ms = ms(rule.effective_rest_s_for(p.behind(), p.behind_share, p.time_left_s));
                let base_ms = nominal_ms.min(urgency_ms);
                let wipe = rule.wipe_window(p.behind(), p.enemies_dead_share);
                let effective_ms = if wipe {
                    ((base_ms as f32) * PushRule::WIPE_REST_FACTOR) as u32
                } else {
                    base_ms
                };
                if p.now >= since.saturating_add(effective_ms) {
                    if effective_ms < nominal_ms {
                        log::debug!(
                            "push: accelerated rest wakeup at {} ms (elapsed={} ms vs nominal={} ms, time_left={:.1} s, enemies_dead={:.2}, wipe={wipe})",
                            p.now,
                            p.now.saturating_sub(since),
                            nominal_ms,
                            p.time_left_s,
                            p.enemies_dead_share
                        );
                    }
                    start(p, rule)
                } else {
                    (Push::Resting { since, until }, Vec::new())
                }
            }
            Push::Gather { target, taker, escorts, since } => match group(target, taker, escorts, None, p, rule) {
                Err(done) => done,
                Ok(Group { target, taker, escorts, .. }) => {
                    let defenders = p.defenders(target).unwrap_or(0);
                    let near = near_taker(taker, escorts.iter().copied(), p, rule.gather_m);
                    let met = near >= defenders.max(1);
                    let gather_s = rule.effective_gather_s_for(p.behind(), p.behind_share, p.time_left_s);
                    let waited = p.now >= since.saturating_add(ms(gather_s));
                    let flushed_go = p.target_flushed && near >= 1;
                    if met || waited || flushed_go {
                        if waited && !met && gather_s < rule.gather_s {
                            log::debug!(
                                "push: urgency-compressed gather timeout {:.1} -> {:.1} s committed push at {} ms (time_left={:.1} s)",
                                rule.gather_s,
                                gather_s,
                                p.now,
                                p.time_left_s
                            );
                        }
                        let event = Event::Committed { near: near + 1, defenders, waited: !met };
                        (Push::Commit { target, taker, escorts, short_since: None, second: None }, vec![event])
                    } else {
                        (Push::Gather { target, taker, escorts, since }, Vec::new())
                    }
                }
            },
            Push::Commit { target, taker, escorts, short_since, second } => {
                match group(target, taker, escorts, second, p, rule) {
                    Err(done) => done,
                    Ok(Group { target, taker, mut escorts, second }) => {
                        let defenders = p.defenders(target).unwrap_or(0);
                        let strength = commit_strength(
                            taker,
                            escorts.iter().copied().chain(second.map(|s| s.place)),
                            target.at(),
                            p,
                            rule.group_m,
                        );
                        let near_target = p.bot(taker).is_some_and(|t| t.at.distance_xz(target.at()) <= 15.0)
                            || second.is_some_and(|s| p.bot(s.place).is_some_and(|b| b.at.distance_xz(s.target.at()) <= 15.0));
                        let outnumbered = !near_target
                            && p.time_left_s > 60.0
                            && strength < defenders
                            && (strength <= 1 || defenders >= strength + 2);
                        let short_since = match (outnumbered, short_since) {
                            (true, Some(since)) if p.now >= since.saturating_add(ms(rule.short_s)) => return end(End::Outnumbered),
                            (true, since) => Some(since.unwrap_or(p.now)),
                            (false, _) => None,
                        };
                        let picked = match second {
                            None => pick_second(target, taker, &escorts, p, rule),
                            Some(_) => None,
                        };
                        match picked {
                            Some((second, event)) => {
                                escorts.retain(|&e| e != second.place);
                                (Push::Commit { target, taker, escorts, short_since, second: Some(second) }, vec![event])
                            }
                            None => (Push::Commit { target, taker, escorts, short_since, second }, Vec::new()),
                        }
                    }
                }
            }
            Push::Home { carrier, other, escorts } => home(carrier, other, escorts, p, rule),
        }
    }
}

fn ms(s: f32) -> u32 {
    (s * 1000.0) as u32
}

/// Enter `Push::Resting` using the urgency-compressed `rest_s` for the current clock.
fn rest(p: &Picture, rule: &PushRule) -> Push {
    let rest_s = rule.effective_rest_s_for(p.behind(), p.behind_share, p.time_left_s);
    if rest_s < rule.rest_s {
        log::debug!(
            "push: urgency-compressed rest_s {:.1} -> {:.1} s at {} ms (time_left={:.1} s)",
            rule.rest_s,
            rest_s,
            p.now,
            p.time_left_s
        );
    }
    Push::Resting { since: p.now, until: p.now.saturating_add(ms(rest_s)) }
}

/// The members of `of` within `m` of the taker.
fn near_taker(taker: Place, of: impl Iterator<Item = Place>, p: &Picture, m: f32) -> usize {
    let Some(t) = p.bot(taker) else {
        return 0;
    };
    of.filter_map(|e| p.bot(e)).filter(|e| e.at.distance_xz(t.at) <= m).count()
}

/// Active committed group strength within `m` of either the taker or `target_at`.
fn commit_strength(taker: Place, of: impl Iterator<Item = Place>, target_at: Vec3, p: &Picture, m: f32) -> usize {
    let taker_at = p.bot(taker).map(|t| t.at);
    let near_either = |at: Vec3| at.distance_xz(target_at) <= m || taker_at.is_some_and(|ta| at.distance_xz(ta) <= m);
    usize::from(taker_at.is_some())
        + of.filter_map(|e| p.bot(e)).filter(|e| near_either(e.at)).count()
}

/// A gathering or committed group after this tick's deaths.
struct Group {
    target: Target,
    taker: Place,
    escorts: Vec<Place>,
    second: Option<Second>,
}

/// The group of a push on `target` this tick: the dead out, a dead or wounded (`<= taker_health`) taker replaced by the escort
/// nearest the target with health over `taker_health` (keeping a live wounded taker if no healthy escort exists, else a dead
/// taker replaced by the second taker on its own battery); or the push's turn home (a member carries), or its end (the target
/// gone, no taker). A second taker whose battery is gone escorts again; the first's gone, the second's battery is the push's
/// target.
fn group(
    target: Target,
    taker: Place,
    mut escorts: Vec<Place>,
    second: Option<Second>,
    p: &Picture,
    rule: &PushRule,
) -> Result<Group, (Push, Vec<Event>)> {
    let end = |why| (rest(p, rule), vec![Event::Ended(why)]);
    escorts.retain(|&e| p.bot(e).is_some());
    let mut second = second.filter(|s| p.bot(s.place).is_some());
    // Only a taker, a second taker, or an escort carrying right at the push's target turns the
    // push home; an escort that picks up an unrelated loose battery elsewhere leaves the push so
    // it can carry its own battery home without hijacking a container push.
    let mut unrelated_carriers: Vec<Place> = Vec::new();
    let is_target_carrier = |m: Place| -> bool {
        let Some(b) = p.bot(m).filter(|b| b.carrying) else {
            return false;
        };
        if m == taker || second.is_some_and(|s| s.place == m) {
            return true;
        }
        let dist = b.at.distance_xz(target.at());
        if dist <= ESCORT_TAKE_NEAR_M {
            true
        } else {
            log::debug!(
                "push: escort {m} carrying unrelated battery {dist:.1} m from {} at {} ms; keeping push on target",
                target_name(target),
                p.now
            );
            false
        }
    };
    let members: Vec<Place> = std::iter::once(taker).chain(second.map(|s| s.place)).chain(escorts.iter().copied()).collect();
    let mut carriers: Vec<Place> = Vec::new();
    for &m in &members {
        if is_target_carrier(m) {
            carriers.push(m);
        } else if p.bot(m).is_some_and(|b| b.carrying) {
            unrelated_carriers.push(m);
        }
    }
    if !unrelated_carriers.is_empty() {
        escorts.retain(|e| !unrelated_carriers.contains(e));
    }
    if let Some(&carrier) = carriers.first() {
        // The other: a second carrier, else a live taker whose target is still there takes on.
        let other = carriers.get(1).map(|&c| Other::Carrying(c)).or_else(|| {
            std::iter::once((taker, target))
                .chain(second.map(|s| (s.place, s.target)))
                .filter(|&(t, _)| !carriers.contains(&t) && p.bot(t).is_some())
                .find_map(|(place, target)| p.now_of(target).map(|target| Other::Taking(Second { place, target })))
        });
        let in_other = other.map(|o| match o {
            Other::Carrying(c) => c,
            Other::Taking(s) => s.place,
        });
        let escorts = members
            .into_iter()
            .filter(|&m| m != carrier && Some(m) != in_other && !unrelated_carriers.contains(&m))
            .collect();
        let mut events = vec![Event::Took { carrier }];
        if let Some(Other::Carrying(c)) = other {
            events.push(Event::Took { carrier: c });
        }
        return Err((Push::Home { carrier, other, escorts }, events));
    }
    // The second's battery gone: it escorts again.
    if let Some(s) = second.filter(|s| p.now_of(s.target).is_none()) {
        escorts.push(s.place);
        second = None;
    }
    let (target, taker, second) = match (p.now_of(target), second) {
        (Some(now), second) => (now, taker, second),
        // The first's gone, the second's still there: the push's target, the first taker its escort.
        (None, Some(s)) => {
            if p.bot(taker).is_some() {
                escorts.push(taker);
            }
            (s.target, s.place, None)
        }
        (None, None) => return Err(end(End::TargetGone)),
    };
    let taker_alive = p.bot(taker).is_some();
    if p.bot(taker).is_some_and(|b| b.health > rule.taker_health) {
        return Ok(Group { target, taker, escorts, second });
    }
    let next = escorts
        .iter()
        .filter_map(|&e| p.bot(e))
        .filter(|e| e.health > rule.taker_health)
        .min_by(|a, b| a.at.distance_xz(target.at()).total_cmp(&b.at.distance_xz(target.at())))
        .map(|e| e.place);
    match (next, second) {
        (Some(next), second) => {
            escorts.retain(|&e| e != next);
            if taker_alive {
                escorts.push(taker);
            }
            Ok(Group { target, taker: next, escorts, second })
        }
        (None, _) if taker_alive => Ok(Group { target, taker, escorts, second }),
        (None, Some(s)) => Ok(Group { target: s.target, taker: s.place, escorts, second: None }),
        (None, None) => Err(end(End::NoTaker)),
    }
}

/// [second taker] The escort that takes a second battery of `target` this tick, if any: the one nearest that battery with health
/// over `taker_health`, when its chance of getting away with the escorts left by the taker ([`Escape::chance`]) is at least
/// `escape_min`.
fn pick_second(target: Target, taker: Place, escorts: &[Place], p: &Picture, rule: &PushRule) -> Option<(Second, Event)> {
    let second: &SecondTaker = rule.second.as_ref()?;
    let aim = second_target(p.targets, target)?;
    let place = escorts
        .iter()
        .filter_map(|&e| p.bot(e))
        .filter(|e| !e.carrying && e.health > rule.taker_health)
        .min_by(|a, b| a.at.distance_xz(aim.at()).total_cmp(&b.at.distance_xz(aim.at())))?
        .place;
    let cover = near_taker(taker, escorts.iter().copied().filter(|&e| e != place), p, rule.group_m);
    let escape = p.escape?;
    let chance = Chance { chance: escape.chance(cover), cover, escape };
    if chance.chance < second.escape_min {
        return None;
    }
    let pick = Second { place, target: aim };
    Some((pick, Event::Second { second: pick, chance, min: second.escape_min }))
}

/// Bringing it home: the other taker's take or its own carry, each carrier that lets go home or lost; once none carries the
/// push ends (`Home` when the last came home), or goes back to the other taker's take.
fn home(carrier: Place, other: Option<Other>, mut escorts: Vec<Place>, p: &Picture, rule: &PushRule) -> (Push, Vec<Event>) {
    let carrying = |c: Place| p.bot(c).is_some_and(|b| b.carrying);
    let at_home = |c: Place| p.bot(c).is_some_and(|b| b.at.distance_xz(p.home) <= rule.home_m);
    let mut events = Vec::new();
    escorts.retain(|&e| p.bot(e).is_some());
    let other = match other {
        Some(Other::Taking(s)) if carrying(s.place) => {
            events.push(Event::Took { carrier: s.place });
            Some(Other::Carrying(s.place))
        }
        Some(Other::Taking(s)) if p.bot(s.place).is_some() && p.now_of(s.target).is_some() => Some(Other::Taking(s)),
        Some(Other::Taking(s)) => {
            if p.bot(s.place).is_some() {
                escorts.push(s.place);
            }
            None
        }
        other => other,
    };
    let taking = match other {
        Some(Other::Taking(s)) => Some(s),
        _ => None,
    };
    let (mut carriers, mut done) = (Vec::new(), Vec::new());
    for c in std::iter::once(carrier).chain(match other {
        Some(Other::Carrying(c)) => Some(c),
        _ => None,
    }) {
        if carrying(c) {
            carriers.push(c);
        } else {
            done.push((c, at_home(c)));
        }
    }
    match (carriers.first().copied(), taking) {
        (Some(carrier), taking) => {
            events.extend(done.iter().map(|&(carrier, home)| Event::Carried { carrier, home }));
            let other = carriers.get(1).map(|&c| Other::Carrying(c)).or(taking.map(Other::Taking));
            (Push::Home { carrier, other, escorts }, events)
        }
        (None, Some(s)) => {
            events.extend(done.iter().map(|&(carrier, home)| Event::Carried { carrier, home }));
            (Push::Commit { target: s.target, taker: s.place, escorts, short_since: None, second: None }, events)
        }
        (None, None) => {
            if done.len() > 1 {
                events.extend(done.iter().map(|&(carrier, home)| Event::Carried { carrier, home }));
            }
            let why = if done.last().is_some_and(|&(_, home)| home) { End::Home } else { End::Lost };
            events.push(Event::Ended(why));
            (rest(p, rule), events)
        }
    }
}

fn taker_rank_dist(b: &Member, target_at: Vec3) -> f32 {
    let raw = b.at.distance_xz(target_at);
    let bias = match (b.role, b.has_frag) {
        (Some(BotRole::Rusher), _) => -4.0,
        (Some(BotRole::Support), true) => 3.0,
        _ => 0.0,
    };
    (raw + bias).max(0.0)
}

fn escort_rank_dist(b: &Member, target_at: Vec3) -> f32 {
    let raw = b.at.distance_xz(target_at);
    let bias = if b.role == Some(BotRole::Support) && b.has_frag {
        -4.0
    } else {
        0.0
    };
    (raw + bias).max(0.0)
}

/// A push from idle: an opening ([`Opening`]), no enemy carrier, a target, and the bots for it.
fn start(p: &Picture, rule: &PushRule) -> (Push, Vec<Event>) {
    let Some(why) = p.opening else {
        return (Push::Idle, Vec::new());
    };
    if p.enemy_carrier {
        return (Push::Idle, Vec::new());
    }
    let mut free: Vec<&Member> = p.bots.iter().filter(|b| !b.carrying && b.free).collect();
    if free.len() >= 4
        && p.time_left_s > 120.0
        && let Some(guard) = (0..free.len()).min_by(|&a, &b| free[a].at.distance_xz(p.home).total_cmp(&free[b].at.distance_xz(p.home)))
    {
        free.remove(guard);
    }
    if free.is_empty() {
        return (Push::Idle, Vec::new());
    }
    let centre = free.iter().fold(Vec3::new(0.0, 0.0, 0.0), |s, b| s + b.at) * (1.0 / free.len() as f32);
    // A lying battery nobody is known to defend is plain Collect's, not a push's.
    let contested = |&&(t, defenders): &&(Target, usize)| !matches!(t, Target::Battery { .. }) || defenders > 0;
    let Some(&(target, defenders)) = p.targets.iter().filter(contested).min_by(|a, b| {
        a.1.cmp(&b.1)
            .then(p.weakness_of(a.0).total_cmp(&p.weakness_of(b.0)))
            .then(a.0.at().distance_xz(centre).total_cmp(&b.0.at().distance_xz(centre)))
    }) else {
        return (Push::Idle, Vec::new());
    };
    let min_group = rule.effective_min_group(p.behind(), p.time_left_s);
    let team_cap = if p.team_bots == 0 || p.team_bots >= 5 {
        usize::from(min_group)
    } else {
        2
    };
    let min_launch = usize::from(min_group).min(team_cap);
    let want = min_launch.max(defenders).saturating_add(1);
    if free.len() < min_launch {
        return (Push::Idle, Vec::new());
    }
    if min_group < rule.min_group && free.len() < usize::from(rule.min_group) {
        log::debug!(
            "push: final-90s urgency relaxed min_group {} -> {} for {} free bots at {} ms (time_left={:.1} s)",
            rule.min_group,
            min_group,
            free.len(),
            p.now,
            p.time_left_s
        );
    }
    free.sort_by(|a, b| a.at.distance_xz(target.at()).total_cmp(&b.at.distance_xz(target.at())).then(a.place.cmp(&b.place)));
    free.truncate(want);
    let Some(taker) = free
        .iter()
        .filter(|b| b.health > rule.taker_health)
        .min_by(|a, b| {
            taker_rank_dist(a, target.at())
                .total_cmp(&taker_rank_dist(b, target.at()))
                .then(a.place.cmp(&b.place))
        })
        .map(|b| b.place)
    else {
        return (Push::Idle, Vec::new());
    };
    let mut escort_members: Vec<&Member> = free.into_iter().filter(|b| b.place != taker).collect();
    escort_members.sort_by(|a, b| {
        escort_rank_dist(a, target.at())
            .total_cmp(&escort_rank_dist(b, target.at()))
            .then(a.place.cmp(&b.place))
    });
    let escorts: Vec<Place> = escort_members.into_iter().map(|b| b.place).collect();
    let event = Event::Started { target, taker, group: escorts.len() + 1, defenders, why };
    (Push::Gather { target, taker, escorts, since: p.now }, vec![event])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::side::Side;

    const HOME: Vec3 = Vec3::new(0.0, 0.0, 0.0);
    const THEIRS: Target = Target::Container { id: 1, at: Vec3::new(100.0, 0.0, 0.0), batteries: 1 };

    fn bot(place: Place, x: f32) -> Member {
        Member { place, at: Vec3::new(x, 0.0, 0.0), health: 1.0, carrying: false, free: true, role: None, has_frag: false }
    }

    fn picture<'a>(now: u32, bots: &'a [Member], targets: &'a [(Target, usize)]) -> Picture<'a> {
        Picture {
            now,
            opening: Some(Opening::Behind),
            behind_share: 0.0,
            time_left_s: 600.0,
            enemies_dead_share: 0.0,
            enemy_carrier: false,
            team_bots: 8,
            bots,
            home: HOME,
            targets,
            target_weakness: &[],
            target_flushed: false,
            escape: None,
            enemies: &[],
        }
    }

    fn commit(target: Target, taker: Place, escorts: Vec<Place>) -> Push {
        Push::Commit { target, taker, escorts, short_since: None, second: None }
    }

    /// Behind with five bots and two defenders known by their container: one stays home, the four nearest the target push
    /// (two needed but `min_group` 3, one more), the nearest healthy one takes; they gather, then commit once two are on it.
    #[test]
    fn a_team_behind_pushes_with_a_taker_and_escorts_and_commits_once_gathered() {
        let rule = PushRule::default();
        let bots = [bot(1, 5.0), bot(2, 40.0), bot(3, 50.0), bot(4, 60.0), bot(5, 70.0)];
        let targets = [(THEIRS, 2)];
        let (push, events) = Push::Idle.next(&picture(0, &bots, &targets), &rule);
        let Push::Gather { taker, ref escorts, .. } = push else { panic!("{push:?}") };
        assert_eq!(taker, 5, "the nearest the target takes");
        assert_eq!(escorts.len(), 3);
        assert!(!push.members().contains(&1), "the one by our container stays");
        assert!(matches!(events[..], [Event::Started { group: 4, defenders: 2, .. }]), "{events:?}");
        // Not met yet (the escorts are 10-30 m off the taker): it gathers.
        let (push, events) = push.next(&picture(1_000, &bots, &targets), &rule);
        assert!(matches!(push, Push::Gather { .. }) && events.is_empty(), "{push:?}");
        // Two escorts on the taker: it commits.
        let met = [bot(1, 5.0), bot(2, 40.0), bot(3, 65.0), bot(4, 66.0), bot(5, 70.0)];
        let (push, events) = push.next(&picture(2_000, &met, &targets), &rule);
        assert!(matches!(push, Push::Commit { .. }), "{push:?}");
        assert_eq!(events, vec![Event::Committed { near: 3, defenders: 2, waited: false }]);
    }

    /// Committed: outnumbered for `short_s` it ends and rests; a dead taker is replaced by the escort nearest the target.
    #[test]
    fn a_committed_push_replaces_its_taker_and_ends_outnumbered() {
        let rule = PushRule::default();
        let push = commit(THEIRS, 5, vec![3, 4]);
        // The taker dead: escort 4 (nearer the target) takes.
        let bots = [bot(3, 60.0), bot(4, 66.0)];
        let (push, _) = push.next(&picture(0, &bots, &[(THEIRS, 1)]), &rule);
        assert_eq!(push.role(4), Some(Role::Taker(THEIRS)));
        assert_eq!(push.role(3), Some(Role::Escort { taker: 4 }));
        // Five defenders against two: short from now, ended `short_s` later.
        let (push, events) = push.next(&picture(1_000, &bots, &[(THEIRS, 5)]), &rule);
        assert!(matches!(push, Push::Commit { short_since: Some(1_000), .. }) && events.is_empty(), "{push:?}");
        let later = 1_000 + (rule.short_s * 1000.0) as u32;
        let (push, events) = push.next(&picture(later, &bots, &[(THEIRS, 5)]), &rule);
        assert_eq!(events, vec![Event::Ended(End::Outnumbered)]);
        assert!(matches!(push, Push::Resting { .. }));
    }

    /// The taker picks one up: the group brings it home; at home the push ends, and rests.
    #[test]
    fn a_push_brings_its_battery_home() {
        let rule = PushRule::default();
        let push = commit(THEIRS, 5, vec![4]);
        let mut bots = [bot(4, 90.0), bot(5, 100.0)];
        bots[1].carrying = true;
        let (push, events) = push.next(&picture(0, &bots, &[(THEIRS, 0)]), &rule);
        assert_eq!(events, vec![Event::Took { carrier: 5 }]);
        assert_eq!(push.role(4), Some(Role::Home { carrier: 5 }));
        let home = [bot(4, 8.0), Member { at: Vec3::new(2.0, 0.0, 0.0), ..bot(5, 0.0) }];
        let (push, events) = push.next(&picture(30_000, &home, &[(THEIRS, 0)]), &rule);
        assert_eq!(events, vec![Event::Ended(End::Home)]);
        assert!(matches!(push, Push::Resting { .. }));
    }

    /// [item 3] The push's lines name the target, the group, the known defenders, the net count and the outcome.
    #[test]
    fn a_push_logs_its_target_group_defenders_net_and_outcome() {
        let rule = PushRule::default();
        let bots = [bot(1, 5.0), bot(2, 40.0), bot(3, 50.0), bot(4, 60.0), bot(5, 70.0)];
        let targets = [(THEIRS, 2)];
        let p = picture(0, &bots, &targets);
        let (push, events) = Push::Idle.next(&p, &rule);
        let line = events[0].line(&Push::Idle, &push, &p);
        assert_eq!(line, "push on their container 1 started: taker 5, group 4 [5, 4, 3, 2], 2 defenders known, net 0; opened behind");
        let gone = [bot(1, 5.0)];
        let p = picture(1_000, &gone, &targets);
        let (after, events) = push.clone().next(&p, &rule);
        let line = events[0].line(&push, &after, &p);
        assert_eq!(
            line,
            "push on their container 1 ended: NoTaker, lost men: no taker left (group [5, 4, 3, 2], 0 alive, 2 defenders known, net \
             2; at the target ours 0 bots (0 of the push), theirs 0 there)"
        );
    }

    /// A contested lying battery with fewer defenders than their container is the target, its taker on Collect; a battery
    /// nobody defends is not (plain Collect's). Once the taker carries it the push turns home, though it lies no more.
    #[test]
    fn a_push_takes_a_contested_battery_and_brings_it_home() {
        let rule = PushRule::default();
        let battery = Target::Battery { index: 3, at: Vec3::new(60.0, 0.0, 20.0) };
        let free = Target::Battery { index: 4, at: Vec3::new(30.0, 0.0, 0.0) };
        let bots = [bot(2, 40.0), bot(3, 50.0), bot(4, 55.0)];
        let targets = [(THEIRS, 3), (battery, 1), (free, 0)];
        let (push, _) = Push::Idle.next(&picture(0, &bots, &targets), &rule);
        assert_eq!(push.target(), Some(battery), "{push:?}");
        let Push::Gather { taker, .. } = push else { panic!("{push:?}") };
        assert_eq!(push.role(taker).map(|r| matches!(r, Role::Taker(t) if t.play().0 == PlayKind::Collect)), Some(true));
        // It is seen a metre off where it was thought: the same battery.
        let moved = [(THEIRS, 3), (Target::Battery { index: 3, at: Vec3::new(61.0, 0.0, 20.0) }, 1)];
        let (push, events) = push.next(&picture(1_000, &bots, &moved), &rule);
        assert!(matches!(push, Push::Gather { .. } | Push::Commit { .. }), "{push:?} {events:?}");
        // The taker picks it up: it lies no more, and the push turns home.
        let mut carrying = bots;
        carrying.iter_mut().find(|b| b.place == taker).expect("taker").carrying = true;
        let (push, events) = push.next(&picture(2_000, &carrying, &[(THEIRS, 3)]), &rule);
        assert_eq!(events, vec![Event::Took { carrier: taker }]);
        assert!(matches!(push, Push::Home { .. }), "{push:?}");
    }

    /// No push level on points, with an enemy carrying ours (Intercept's), or with too few bots.
    #[test]
    fn no_push_level_with_a_thief_out_or_too_few() {
        let rule = PushRule::default();
        let bots = [bot(2, 40.0), bot(3, 50.0), bot(4, 60.0)];
        let targets = [(THEIRS, 1)];
        let level = Picture { opening: None, ..picture(0, &bots, &targets) };
        assert_eq!(Push::Idle.next(&level, &rule).0, Push::Idle);
        let thief = Picture { enemy_carrier: true, ..picture(0, &bots, &targets) };
        assert_eq!(Push::Idle.next(&thief, &rule).0, Push::Idle);
        let two = [bot(3, 50.0), bot(4, 60.0)];
        assert_eq!(Push::Idle.next(&picture(0, &two, &targets), &rule).0, Push::Idle);
    }

    /// [OB3] Level with every battery stored and none to come, a team opens a push with the rule's own group and times (no
    /// late relaxing of `min_group`, which reads behind), and its line says why; level with a battery free, lying, carried
    /// or to come on a clock, it does not; one point ahead, it does not.
    #[test]
    fn a_level_team_pushes_when_no_battery_is_free() {
        let rule = PushRule::default();
        let all = Stock { stored: 10, batteries: 10, refills: false };
        assert_eq!(opening(&rule, 0.0, all), Some(Opening::LevelAllStored));
        assert_eq!(opening(&rule, -1.0, all), Some(Opening::Behind));
        assert_eq!(opening(&rule, 1.0, all), None, "ahead");
        assert_eq!(opening(&rule, 0.0, Stock { stored: 9, ..all }), None, "one lying, in a spawner or carried");
        assert_eq!(opening(&rule, 0.0, Stock { refills: true, ..all }), None, "timed batteries: one to come");
        assert_eq!(opening(&rule, 0.0, Stock { stored: 0, batteries: 0, refills: false }), None, "no batteries");

        let bots = [bot(1, 5.0), bot(2, 40.0), bot(3, 50.0), bot(4, 60.0), bot(5, 70.0)];
        let targets = [(THEIRS, 2)];
        let level = Picture { opening: Some(Opening::LevelAllStored), time_left_s: 400.0, ..picture(0, &bots, &targets) };
        let (push, events) = Push::Idle.next(&level, &rule);
        assert!(matches!(push, Push::Gather { taker: 5, .. }), "{push:?}");
        assert!(
            matches!(events[..], [Event::Started { group: 4, defenders: 2, why: Opening::LevelAllStored, .. }]),
            "{events:?}"
        );
        let line = events[0].line(&Push::Idle, &push, &level);
        assert!(line.ends_with("net 0; opened level, no battery free, 400 s left"), "{line}");
        // The rule's own gather time (one escort on the taker against two defenders: not met), not the trailing team's
        // compressed one.
        let late = |now| Picture { opening: Some(Opening::LevelAllStored), time_left_s: 60.0, ..picture(now, &bots, &targets) };
        let gather = push;
        assert!(matches!(gather.clone().next(&late(19_000), &rule).0, Push::Gather { .. }));
        assert!(matches!(gather.next(&late(20_000), &rule).0, Push::Commit { .. }));
        // Two bots late on: a level team keeps `min_group` 3.
        let two = [bot(3, 50.0), bot(4, 60.0)];
        let level_late = Picture { opening: Some(Opening::LevelAllStored), time_left_s: 30.0, ..picture(0, &two, &targets) };
        assert_eq!(Push::Idle.next(&level_late, &rule).0, Push::Idle);
    }

    /// [OB3] From the match as the commander sees it (`Stock::of` and the score gap the signals read): 5:5 with all 10
    /// batteries in the containers opens a level push; 4:5 opens one as before (behind); 5:4 none; 5:5 with one lying,
    /// one carried, or in timed batteries, none.
    #[test]
    fn a_level_match_with_all_ten_stored_opens_a_push() {
        use super::super::plays::tests::Scenario;
        use super::super::objective::{Mode, TeamMode};
        use super::super::view::BatteryState;
        let rule = PushRule::default();
        let match_at = |mode: Mode, ours: u32, theirs: u32, last: BatteryState| {
            let mut s = Scenario::field(mode);
            for _ in 0..9 {
                s.battery(BatteryState::Home(0));
            }
            s.battery(last);
            let stored_last = usize::from(matches!(last, BatteryState::Home(_)));
            s.container_count(0, ours.min(5) as usize).container_count(1, 4 + stored_last);
            s.points(ours, theirs);
            let gap = s.view.objective().score_gap(&s.view, Side::FIRST).expect("a team has a gap");
            opening(&rule, gap, Stock::of(&s.view))
        };
        let home = BatteryState::Home(1);
        assert_eq!(match_at(Mode::Teams(TeamMode::Batteries), 5, 5, home), Some(Opening::LevelAllStored));
        assert_eq!(match_at(Mode::Teams(TeamMode::Batteries), 4, 5, home), Some(Opening::Behind));
        assert_eq!(match_at(Mode::Teams(TeamMode::Batteries), 5, 4, home), None, "ahead");
        assert_eq!(match_at(Mode::Teams(TeamMode::Batteries), 5, 4, BatteryState::Free(Vec3::new(40.0, 0.0, 30.0))), None);
        assert_eq!(match_at(Mode::Teams(TeamMode::Batteries), 5, 5, BatteryState::Free(Vec3::new(40.0, 0.0, 30.0))), None, "one lying");
        assert_eq!(match_at(Mode::Teams(TeamMode::Batteries), 5, 5, BatteryState::Carried(Some(1))), None, "one carried");
        assert_eq!(match_at(Mode::Teams(TeamMode::TimedBatteries), 5, 5, home), None, "timed batteries: one to come");
    }

    /// A push under way goes on once the team is level again (no `Level` end): gathering and committed alike.
    #[test]
    fn a_push_goes_on_when_the_team_is_level_again() {
        let rule = PushRule::default();
        let bots = [bot(3, 95.0), bot(4, 96.0), bot(5, 100.0)];
        let targets = [(THEIRS, 1)];
        let level = Picture { opening: None, ..picture(0, &bots, &targets) };
        let gather = Push::Gather { target: THEIRS, taker: 5, escorts: vec![3, 4], since: 0 };
        let (push, events) = gather.next(&level, &rule);
        assert!(matches!(push, Push::Commit { .. }), "{push:?} {events:?}");
        let (push, events) = push.next(&level, &rule);
        assert!(matches!(push, Push::Commit { .. }) && events.is_empty(), "{push:?} {events:?}");
    }

    /// The rule with the second taker's bar at 2/3 (two escorts for each who can stop the carrier).
    fn second_rule() -> PushRule {
        PushRule { second: Some(SecondTaker { escape_min: 0.66 }), ..PushRule::default() }
    }

    /// A second taker on their container holding two, its escape high (two escorts left against one defender, 0.67): the
    /// escort nearest takes, its Raid on the same container; the line says who, on what, the escape and its parts. One
    /// holding one battery gets none; no escape known, none.
    #[test]
    fn a_second_taker_raids_a_container_of_two_when_it_would_get_away() {
        let rule = second_rule();
        let two = Target::Container { id: 1, at: Vec3::new(100.0, 0.0, 0.0), batteries: 2 };
        let bots = [bot(2, 90.0), bot(3, 95.0), bot(4, 97.0), bot(5, 100.0)];
        let one = [(THEIRS, 1)];
        let escape = Some(Escape { way_m: 125.0, near: 1, cut_offs: 0, lanes: 0 });
        let p = Picture { escape, ..picture(0, &bots, &one) };
        let (push, events) = commit(THEIRS, 5, vec![2, 3, 4]).next(&p, &rule);
        assert!(events.is_empty() && matches!(push, Push::Commit { second: None, .. }), "{push:?} {events:?}");
        let targets = [(two, 1)];
        let (push, events) = commit(THEIRS, 5, vec![2, 3, 4]).next(&picture(0, &bots, &targets), &rule);
        assert!(events.is_empty() && matches!(push, Push::Commit { second: None, .. }), "no escape: {push:?} {events:?}");
        let p = Picture { escape, ..picture(1_000, &bots, &targets) };
        let before = commit(THEIRS, 5, vec![2, 3, 4]);
        let (push, events) = before.clone().next(&p, &rule);
        let Push::Commit { second: Some(second), ref escorts, .. } = push else { panic!("{push:?}") };
        assert_eq!(second, Second { place: 4, target: two });
        assert_eq!(escorts, &vec![2, 3]);
        assert_eq!(push.role(4), Some(Role::Taker(two)));
        assert_eq!(push.takers().len(), 2);
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0].line(&before, &push, &p),
            "push on their container 1: second taker 4 on their container 1, escape 0.67 (at least 0.66): cover 2 against 1 by \
             the target, 0 cut-offs and 0 lanes on a 125 m way home"
        );
    }

    /// In a crowd no second taker: one escort left against two by the target and one cut-off is 0.25; the nearer of two lying
    /// batteries is the second's when two escorts are left against one cut-off (0.67).
    #[test]
    fn no_second_taker_in_a_crowd() {
        let rule = second_rule();
        let first = Target::Battery { index: 3, at: Vec3::new(100.0, 0.0, 0.0) };
        let near = Target::Battery { index: 6, at: Vec3::new(100.0, 0.0, 10.0) };
        let far = Target::Battery { index: 7, at: Vec3::new(100.0, 0.0, 40.0) };
        let bots = [bot(2, 92.0), bot(3, 94.0), bot(4, 96.0), bot(5, 100.0)];
        let targets = [(first, 2), (near, 2), (far, 0)];
        let crowd = Escape { way_m: 120.0, near: 2, cut_offs: 1, lanes: 0 };
        let p = Picture { escape: Some(crowd), ..picture(0, &bots, &targets) };
        let (push, events) = commit(first, 5, vec![2, 3]).next(&p, &rule);
        assert!(events.is_empty() && matches!(push, Push::Commit { second: None, .. }), "{push:?} {events:?}");
        let clear = Escape { way_m: 120.0, near: 0, cut_offs: 1, lanes: 0 };
        let p = Picture { escape: Some(clear), ..picture(0, &bots, &targets) };
        let (push, events) = commit(first, 5, vec![2, 3, 4]).next(&p, &rule);
        let Push::Commit { second: Some(second), .. } = push else { panic!("{push:?} {events:?}") };
        assert_eq!(second, Second { place: 4, target: near }, "the nearer battery, by the escort nearest it");
    }

    /// Both take: the first carries, the second still takes (the push turns home, the second held on its battery); it
    /// carries too, home with the first; the first home, the push goes on with the second; the second home ends it.
    #[test]
    fn two_carriers_go_home_together_and_the_last_ends_it() {
        let rule = PushRule::default();
        let first = Target::Battery { index: 3, at: Vec3::new(100.0, 0.0, 0.0) };
        let near = Target::Battery { index: 6, at: Vec3::new(100.0, 0.0, 10.0) };
        let push = Push::Commit { target: first, taker: 5, escorts: vec![2], short_since: None, second: Some(Second { place: 4, target: near }) };
        let mut bots = [bot(2, 92.0), bot(4, 98.0), bot(5, 100.0)];
        bots[2].carrying = true;
        let (push, events) = push.next(&picture(0, &bots, &[(near, 1)]), &rule);
        assert_eq!(events, vec![Event::Took { carrier: 5 }]);
        assert_eq!(push, Push::Home { carrier: 5, other: Some(Other::Taking(Second { place: 4, target: near })), escorts: vec![2] });
        assert_eq!(push.role(4), Some(Role::Taker(near)));
        bots[1].carrying = true;
        let (push, events) = push.next(&picture(1_000, &bots, &[]), &rule);
        assert_eq!(events, vec![Event::Took { carrier: 4 }]);
        assert_eq!(push, Push::Home { carrier: 5, other: Some(Other::Carrying(4)), escorts: vec![2] });
        // The first lets go at home: the push goes on with the second carrier.
        let first_home = [bot(2, 30.0), Member { carrying: true, ..bot(4, 20.0) }, bot(5, 3.0)];
        let p = picture(20_000, &first_home, &[]);
        let before = push.clone();
        let (push, events) = push.next(&p, &rule);
        assert_eq!(events, vec![Event::Carried { carrier: 5, home: true }]);
        assert_eq!(push, Push::Home { carrier: 4, other: None, escorts: vec![2] });
        assert_eq!(events[0].line(&before, &push, &p), "push: 5 brought one home, the push goes on with [4, 2]");
        let both_home = [bot(2, 10.0), bot(4, 2.0), bot(5, 3.0)];
        let (push, events) = push.next(&picture(25_000, &both_home, &[]), &rule);
        assert_eq!(events, vec![Event::Ended(End::Home)]);
        assert!(matches!(push, Push::Resting { .. }));
    }

    /// The first taker dead with no escort to take: the second takes on its own battery as the push's target; the first's
    /// battery gone, the same.
    #[test]
    fn the_second_taker_takes_over_the_push() {
        let rule = PushRule::default();
        let first = Target::Battery { index: 3, at: Vec3::new(100.0, 0.0, 0.0) };
        let near = Target::Battery { index: 6, at: Vec3::new(100.0, 0.0, 10.0) };
        let second = Some(Second { place: 4, target: near });
        let push = Push::Commit { target: first, taker: 5, escorts: vec![], short_since: None, second };
        let bots = [bot(4, 98.0)];
        let (push, _) = push.next(&picture(0, &bots, &[(first, 1), (near, 1)]), &rule);
        assert_eq!((push.target(), push.role(4)), (Some(near), Some(Role::Taker(near))));
        let push = Push::Commit { target: first, taker: 5, escorts: vec![], short_since: None, second };
        let bots = [bot(4, 98.0), bot(5, 100.0)];
        let (push, _) = push.next(&picture(0, &bots, &[(near, 1)]), &rule);
        assert_eq!((push.target(), push.role(4), push.role(5)), (Some(near), Some(Role::Taker(near)), Some(Role::Escort { taker: 4 })));
    }

    /// [second taker] The escape from game data: a carrier walks 3.5 m/s, a man sprints 4.9587. A man 20 m off the way's 60th
    /// metre is there in 4 s against its 17 s: a cut-off; one 150 m off it is not, nor one 30 m behind the target (no point of
    /// the way within 25 m of him); one by the target counts as near, not as a cut-off; a lane whose shooter is already
    /// counted counts once, and each man once.
    #[test]
    fn the_escape_counts_cut_offs_and_lanes_from_the_game_speeds() {
        let (carrier, hunter) = (mapdata::controller::jump::WALK_CAP_MS, mapdata::controller::jump::SPRINT_MS);
        let way: Vec<(f32, Vec3)> = (0..=25).map(|i| (i as f32 * 4.0, Vec3::new(100.0 - i as f32 * 4.0, 0.0, 0.0))).collect();
        assert!(cuts_off(Vec3::new(40.0, 0.0, 20.0), &way, carrier, hunter));
        assert!(!cuts_off(Vec3::new(50.0, 0.0, 150.0), &way, carrier, hunter));
        assert!(!cuts_off(Vec3::new(130.0, 0.0, 0.0), &way, carrier, hunter));
        let enemies = [(7, Vec3::new(40.0, 0.0, 20.0)), (8, Vec3::new(50.0, 0.0, 150.0)), (6, Vec3::new(105.0, 0.0, 5.0))];
        let escape = Escape::of(&way, 100.0, &enemies, &[7, 6, 9, 9], carrier, hunter);
        assert_eq!(escape, Escape { way_m: 100.0, near: 1, cut_offs: 1, lanes: 1 });
        assert!((escape.chance(3) - 0.5).abs() < 1e-6);
        assert_eq!(Escape { way_m: 100.0, near: 0, cut_offs: 0, lanes: 0 }.chance(0), 1.0);
    }

    /// An escort picking up an unrelated loose battery far from the container does not hijack the
    /// push into `Push::Home`; an escort carrying right at the container does.
    #[test]
    fn unrelated_escort_carry_does_not_hijack_container_push_home() {
        let rule = PushRule::default();
        let push = commit(THEIRS, 5, vec![3, 4]);
        // Escort 3 picks up a loose battery 60 m away from the enemy container (x=100).
        let bots = [
            Member { carrying: true, ..bot(3, 40.0) },
            bot(4, 90.0),
            bot(5, 95.0),
        ];
        let (after, events) = push.next(&picture(1_000, &bots, &[(THEIRS, 1)]), &rule);
        assert!(events.is_empty(), "unrelated escort carry should not emit Took: {events:?}");
        assert_eq!(
            after,
            Push::Commit { target: THEIRS, taker: 5, escorts: vec![4], short_since: None, second: None },
            "push stays committed on container with remaining escort"
        );
        // Escort 4 picking up right at the enemy container (within ESCORT_TAKE_NEAR_M) turns home.
        let at_box = [
            Member { carrying: true, ..bot(4, 98.0) },
            bot(5, 95.0),
        ];
        let (home_push, events) = after.next(&picture(2_000, &at_box, &[(THEIRS, 0)]), &rule);
        assert_eq!(events, vec![Event::Took { carrier: 4 }]);
        assert!(matches!(home_push, Push::Home { carrier: 4, .. }), "{home_push:?}");
    }

    /// Bots marked not free (in fight, zone walk, Finish, or Breach) are excluded from push recruitment.
    #[test]
    fn busy_bots_are_excluded_from_push_recruitment() {
        let rule = PushRule::default();
        let bots = [
            bot(1, 5.0),
            bot(2, 40.0),
            Member { free: false, ..bot(3, 50.0) },
            bot(4, 60.0),
            Member { free: false, ..bot(5, 70.0) },
        ];
        let targets = [(THEIRS, 1)];
        let (push, events) = Push::Idle.next(&picture(0, &bots, &targets), &rule);
        let Push::Gather { taker, ref escorts, .. } = push else { panic!("{push:?} {events:?}") };
        assert_eq!(taker, 4, "busy bot 5 skipped; nearest free bot 4 takes");
        assert!(!push.members().contains(&3) && !push.members().contains(&5), "{escorts:?}");
    }

    #[test]
    fn late_clock_compresses_rest_and_gather_cadence_smoothly() {
        let rule = PushRule::default();
        // Smooth compression curves: 120 s -> nominal, 60 s -> midpoint, 0 s -> floor; level/ahead untouched.
        assert!((rule.effective_rest_s(true, 120.0) - 15.0).abs() < 1e-4);
        assert!((rule.effective_rest_s(true, 60.0) - 10.0).abs() < 1e-4);
        assert!((rule.effective_rest_s(true, 0.0) - 5.0).abs() < 1e-4);
        assert!((rule.effective_rest_s(false, 30.0) - 15.0).abs() < 1e-4);
        assert!((rule.effective_gather_s(true, 120.0) - 20.0).abs() < 1e-4);
        assert!((rule.effective_gather_s(true, 60.0) - 15.0).abs() < 1e-4);
        assert!((rule.effective_gather_s(true, 0.0) - 10.0).abs() < 1e-4);
        // Gather timeout compresses to 10 s near 0 s left even while escorts are still > gather_m away.
        let bots = [bot(2, 10.0), bot(3, 20.0), bot(4, 70.0)];
        let targets = [(THEIRS, 2)];
        let gather = Push::Gather { target: THEIRS, taker: 4, escorts: vec![2, 3], since: 1_000 };
        let mid = Picture { time_left_s: 300.0, ..picture(12_000, &bots, &targets) };
        assert!(matches!(gather.clone().next(&mid, &rule).0, Push::Gather { .. }), "11 s < 20 s mid-match");
        let late = Picture { time_left_s: 0.0, ..picture(11_000, &bots, &targets) };
        let (committed, events) = gather.next(&late, &rule);
        assert!(matches!(committed, Push::Commit { .. }), "10 s compressed timeout commits late: {committed:?}");
        assert!(matches!(events[..], [Event::Committed { waited: true, .. }]), "{events:?}");
    }

    #[test]
    fn final_90s_relaxes_min_group_to_two_while_trailing() {
        let rule = PushRule::default();
        let two = [bot(3, 50.0), bot(4, 60.0)];
        let targets = [(THEIRS, 1)];
        // At 100 s left, min_group stays 3 -> 2 bots stay Idle.
        let before_90 = Picture { time_left_s: 100.0, ..picture(0, &two, &targets) };
        assert_eq!(Push::Idle.next(&before_90, &rule).0, Push::Idle);
        // At 90 s left while trailing, min_group drops to 2 -> 2 bots mount a Push!
        let final_90 = Picture { time_left_s: 90.0, ..picture(0, &two, &targets) };
        let (push, events) = Push::Idle.next(&final_90, &rule);
        assert!(matches!(push, Push::Gather { taker: 4, .. }), "2 bots push in final 90 s: {push:?}");
        assert!(matches!(events[..], [Event::Started { group: 2, .. }]), "{events:?}");
        // Not while level/ahead.
        let level_late = Picture { opening: None, time_left_s: 30.0, ..picture(0, &two, &targets) };
        assert_eq!(Push::Idle.next(&level_late, &rule).0, Push::Idle);
    }

    #[test]
    fn enemy_wipe_window_halves_resting_cooldown() {
        let rule = PushRule::default();
        let bots = [bot(2, 40.0), bot(3, 50.0), bot(4, 60.0)];
        let targets = [(THEIRS, 1)];
        let resting = Push::Resting { since: 10_000, until: 25_000 };
        // Without enemy wipe at +8 s (7 s short of nominal 15 s): still resting.
        let calm = Picture { enemies_dead_share: 0.20, ..picture(18_000, &bots, &targets) };
        assert!(matches!(resting.clone().next(&calm, &rule).0, Push::Resting { .. }));
        // With enemy wipe (`enemies_dead_share >= 0.35`, e.g. 3/8 = 0.375) at +7.5 s: wakes immediately!
        let wipe = Picture { enemies_dead_share: 0.375, ..picture(17_500, &bots, &targets) };
        let (started, events) = resting.clone().next(&wipe, &rule);
        assert!(matches!(started, Push::Gather { .. }), "wipe halves 15 s rest to 7.5 s: {started:?}");
        assert!(matches!(events[..], [Event::Started { .. }]), "{events:?}");
        // At +7.0 s even during a wipe: still resting (doesn't bypass half cooldown).
        let too_early = Picture { enemies_dead_share: 0.50, ..picture(17_000, &bots, &targets) };
        assert!(matches!(resting.next(&too_early, &rule).0, Push::Resting { .. }));
    }

    #[test]
    fn wounded_taker_hands_off_to_healthy_escort_or_stays_alive_when_none_healthy() {
        let rule = PushRule::default();
        let targets = [(THEIRS, 1)];

        // 1. Wounded taker (health <= taker_health = 0.5) with healthy escorts:
        //    nearest healthy escort (4) becomes taker, old wounded taker (5) moves into escorts.
        let push = commit(THEIRS, 5, vec![3, 4]);
        let bots = [
            bot(3, 60.0),
            bot(4, 70.0),
            Member { health: 0.4, ..bot(5, 80.0) },
        ];
        let (after, events) = push.next(&picture(1_000, &bots, &targets), &rule);
        assert!(events.is_empty(), "{events:?}");
        assert_eq!(after.role(4), Some(Role::Taker(THEIRS)), "nearest healthy escort takes over: {after:?}");
        assert_eq!(after.role(5), Some(Role::Escort { taker: 4 }), "live wounded old taker becomes escort: {after:?}");
        assert_eq!(after.role(3), Some(Role::Escort { taker: 4 }));

        // 2. Wounded taker with NO healthy escorts: keeps live wounded taker rather than aborting to NoTaker.
        let push = commit(THEIRS, 5, vec![3]);
        let all_wounded = [
            Member { health: 0.3, ..bot(3, 70.0) },
            Member { health: 0.4, ..bot(5, 80.0) },
        ];
        let (kept, events) = push.next(&picture(2_000, &all_wounded, &targets), &rule);
        assert!(events.is_empty(), "must not abort to NoTaker while wounded taker is alive: {events:?}");
        assert_eq!(kept.role(5), Some(Role::Taker(THEIRS)));
        assert_eq!(kept.role(3), Some(Role::Escort { taker: 5 }));

        // 3. Wounded taker with no healthy escorts and a second taker: still keeps live wounded taker and second.
        let two = Target::Container { id: 1, at: Vec3::new(100.0, 0.0, 0.0), batteries: 2 };
        let sec = Second { place: 4, target: two };
        let push_with_second = Push::Commit {
            target: two,
            taker: 5,
            escorts: vec![],
            short_since: None,
            second: Some(sec),
        };
        let bots_sec = [
            bot(4, 75.0),
            Member { health: 0.4, ..bot(5, 80.0) },
        ];
        let (kept_sec, events) = push_with_second.next(&picture(3_000, &bots_sec, &[(two, 1)]), &rule);
        assert!(events.is_empty(), "{events:?}");
        assert_eq!(
            kept_sec,
            Push::Commit { target: two, taker: 5, escorts: vec![], short_since: None, second: Some(sec) }
        );

        // 4. Actually dead taker with only wounded escort: ends with End::NoTaker.
        let push = commit(THEIRS, 5, vec![3]);
        let dead_taker = [Member { health: 0.3, ..bot(3, 70.0) }];
        let (ended, events) = push.next(&picture(4_000, &dead_taker, &targets), &rule);
        assert_eq!(events, vec![Event::Ended(End::NoTaker)]);
        assert!(matches!(ended, Push::Resting { .. }));
    }

    #[test]
    fn push_breaks_deadlocks_counts_strength_at_target_and_prefers_roles() {
        let rule = PushRule::default();
        assert!((rule.short_s - 12.0).abs() < 1e-4, "short_s raised to 12 s");

        // 1. Late guard release at <= 120 s (4 bots -> guard reserved at 121 s, released at 120 s).
        let four = [bot(1, 5.0), bot(2, 40.0), bot(3, 50.0), bot(4, 70.0)];
        let (p_keep, _) = Push::Idle.next(&Picture { time_left_s: 121.0, ..picture(0, &four, &[(THEIRS, 2)]) }, &rule);
        let Push::Gather { escorts: e_keep, .. } = p_keep else { panic!("{p_keep:?}") };
        assert_eq!(e_keep.len(), 2, "guard retained at 121 s -> 3 in push");
        let (p_release, _) = Push::Idle.next(&Picture { time_left_s: 120.0, ..picture(0, &four, &[(THEIRS, 2)]) }, &rule);
        let Push::Gather { escorts: e_release, .. } = p_release else { panic!("{p_release:?}") };
        assert_eq!(e_release.len(), 3, "guard released at <= 120 s -> all 4 in push");

        // 2. 3v4 launch with min_launch = min_group (3) vs 4 defenders (decoupled from want).
        let three = [bot(2, 40.0), bot(3, 50.0), bot(4, 70.0)];
        let (p_3v4, ev_3v4) = Push::Idle.next(&picture(0, &three, &[(THEIRS, 4)]), &rule);
        assert!(matches!(p_3v4, Push::Gather { .. }), "3 free bots launch vs 4 defenders: {p_3v4:?} {ev_3v4:?}");

        // 3. weak_side_score tie-breaking prefers weaker side when defenders tie.
        let alt_box = Target::Container { id: 2, at: Vec3::new(100.0, 0.0, 20.0), batteries: 1 };
        let tied = [(THEIRS, 1), (alt_box, 1)];
        let weak_pic = Picture { target_weakness: &[1.4, -0.6], ..picture(0, &three, &tied) };
        let (p_weak, _) = Push::Idle.next(&weak_pic, &rule);
        assert_eq!(p_weak.target(), Some(alt_box), "weakest weak_side_score breaks defender ties");

        // 4. Commit strength counts members near taker OR target.at(), only aborts when decisively outnumbered,
        //    and suppresses Outnumbered inside 15 m of target or final 60 s.
        let spread = [bot(3, 82.0), bot(4, 52.0)]; // 30 m apart, but bot 3 is within 25 m of target (x=100)
        let c = commit(THEIRS, 4, vec![3]);
        // 2v3 (strength 2, defenders 3): NOT decisively outnumbered (3 < 2 + 2 and strength > 1).
        let (c_2v3, _) = c.clone().next(&picture(1_000, &spread, &[(THEIRS, 3)]), &rule);
        assert!(matches!(c_2v3, Push::Commit { short_since: None, .. }), "2v3 must not start outnumbered timer");
        // 2v4 (defenders >= strength + 2): starts short_since, aborts only after 12 s.
        let (c_2v4, ev) = c.next(&picture(1_000, &spread, &[(THEIRS, 4)]), &rule);
        assert!(matches!(c_2v4, Push::Commit { short_since: Some(1_000), .. }) && ev.is_empty());
        // Within 15 m of target or final 60 s resets short_since and suppresses abort.
        let close_taker = [bot(3, 82.0), bot(4, 86.0)];
        let (c_close, _) = c_2v4.clone().next(&picture(13_000, &close_taker, &[(THEIRS, 5)]), &rule);
        assert!(matches!(c_close, Push::Commit { short_since: None, .. }));
        let (c_late, _) = c_2v4.clone().next(&Picture { time_left_s: 60.0, ..picture(13_000, &spread, &[(THEIRS, 5)]) }, &rule);
        assert!(matches!(c_late, Push::Commit { short_since: None, .. }));
        let (ended, ev_end) = c_2v4.next(&picture(13_000, &spread, &[(THEIRS, 4)]), &rule);
        assert_eq!(ev_end, vec![Event::Ended(End::Outnumbered)]);
        assert!(matches!(ended, Push::Resting { .. }));

        // 5. Archetype preference: Rusher beats slightly closer Support+frag as taker, Support+frag ranks ahead in escorts.
        let role_bots = [
            Member { role: Some(BotRole::Camper), ..bot(1, 5.0) },
            Member { role: Some(BotRole::Support), has_frag: true, ..bot(2, 68.0) },
            Member { role: Some(BotRole::Rusher), ..bot(3, 66.0) },
            Member { role: Some(BotRole::Flanker), ..bot(4, 70.0) },
        ];
        let (p_role, _) = Push::Idle.next(&picture(0, &role_bots, &[(THEIRS, 1)]), &rule);
        let Push::Gather { taker, escorts, .. } = p_role else { panic!("{p_role:?}") };
        assert_eq!(taker, 3, "Rusher preferred for taker: {taker}");
        assert_eq!(escorts[0], 2, "Support with frag prioritized in escort slots: {escorts:?}");

        // 6. Small 4v4 teams (team_bots <= 4) allow 2 free bots to launch a Push.
        let two = [bot(2, 50.0), bot(3, 60.0)];
        let (p_4v4, _) = Push::Idle.next(&Picture { team_bots: 4, ..picture(0, &two, &[(THEIRS, 1)]) }, &rule);
        assert!(matches!(p_4v4, Push::Gather { taker: 3, .. }), "4-bot team launches with 2 free bots: {p_4v4:?}");
        let (p_8v8, _) = Push::Idle.next(&Picture { team_bots: 8, ..picture(0, &two, &[(THEIRS, 1)]) }, &rule);
        assert_eq!(p_8v8, Push::Idle, "8-bot team still requires 3 free bots outside final 90 s");
    }

    #[test]
    fn target_flushed_commits_gather_early_when_one_member_is_near() {
        let rule = PushRule::default();
        // 1 escort (3) within gather_m of taker (2), 1 far (4), against 2 defenders (met = 1 >= 2 is false).
        let bots = [bot(2, 85.0), bot(3, 82.0), bot(4, 30.0)];
        let gather = Push::Gather { target: THEIRS, taker: 2, escorts: vec![3, 4], since: 1_000 };
        let (stay, _) = gather.clone().next(&picture(2_000, &bots, &[(THEIRS, 2)]), &rule);
        assert!(matches!(stay, Push::Gather { .. }), "unflushed 1 near vs 2 defenders must stay Gather: {stay:?}");

        let (commit, events) = gather.next(&Picture { target_flushed: true, ..picture(2_000, &bots, &[(THEIRS, 2)]) }, &rule);
        assert!(matches!(commit, Push::Commit { taker: 2, .. }), "flushed target commits with 1 near escort: {commit:?}");
        assert!(matches!(events[..], [Event::Committed { near: 2, .. }]), "{events:?}");
    }

    #[test]
    fn deficit_severity_compresses_push_rest_and_gather_smoothly() {
        let rule = PushRule::default();
        // Exact identity at behind_share = 0.0 (and when behind == false).
        assert_eq!(rule.effective_rest_s_for(true, 0.0, 300.0), 15.0);
        assert_eq!(rule.effective_gather_s_for(true, 0.0, 300.0), 20.0);
        assert_eq!(rule.effective_rest_s_for(false, 1.0, 30.0), 15.0);
        assert_eq!(rule.effective_gather_s_for(false, 1.0, 30.0), 20.0);

        // Midpoint behind_share = 0.5 (-1.5 points).
        assert!((rule.effective_rest_s_for(true, 0.5, 300.0) - 11.5).abs() < 1e-4);
        assert!((rule.effective_gather_s_for(true, 0.5, 300.0) - 16.0).abs() < 1e-4);

        // Full deficit behind_share = 1.0 (-3+ points): 15 -> 8 s rest, 20 -> 12 s gather, and 5 / 10 s late.
        assert!((rule.effective_rest_s_for(true, 1.0, 300.0) - 8.0).abs() < 1e-4);
        assert!((rule.effective_rest_s_for(true, 1.0, 120.0) - 8.0).abs() < 1e-4);
        assert!((rule.effective_rest_s_for(true, 1.0, 0.0) - 5.0).abs() < 1e-4);
        assert!((rule.effective_gather_s_for(true, 1.0, 300.0) - 12.0).abs() < 1e-4);
        assert!((rule.effective_gather_s_for(true, 1.0, 0.0) - 10.0).abs() < 1e-4);

        // Respects custom rule upper bounds smoothly.
        let custom = PushRule { rest_s: 10.0, gather_s: 15.0, ..rule };
        assert!((custom.effective_rest_s_for(true, 1.0, 300.0) - 10.0 * (8.0 / 15.0)).abs() < 1e-4);
        assert!((custom.effective_gather_s_for(true, 1.0, 300.0) - 15.0 * (12.0 / 20.0)).abs() < 1e-4);

        // State machine integration: Resting wakes at 8 s and Gather times out at 12 s when behind_share == 1.0.
        let bots = [bot(2, 10.0), bot(3, 20.0), bot(4, 70.0)];
        let targets = [(THEIRS, 2)];
        let resting = Push::Resting { since: 10_000, until: 25_000 };
        let calm_zero = Picture { behind_share: 0.0, ..picture(18_000, &bots, &targets) };
        assert!(matches!(resting.clone().next(&calm_zero, &rule).0, Push::Resting { .. }));
        let full_def = Picture { behind_share: 1.0, ..picture(18_000, &bots, &targets) };
        assert!(matches!(resting.next(&full_def, &rule).0, Push::Gather { .. }), "full deficit wakes at 8 s");

        let gather = Push::Gather { target: THEIRS, taker: 4, escorts: vec![2, 3], since: 1_000 };
        let gather_zero = Picture { behind_share: 0.0, ..picture(13_000, &bots, &targets) };
        assert!(matches!(gather.clone().next(&gather_zero, &rule).0, Push::Gather { .. }));
        let gather_full = Picture { behind_share: 1.0, ..picture(13_000, &bots, &targets) };
        assert!(matches!(gather.next(&gather_full, &rule).0, Push::Commit { .. }), "full deficit commits at 12 s");
    }
}
