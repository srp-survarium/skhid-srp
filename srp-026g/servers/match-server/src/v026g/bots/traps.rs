//! Bear traps: the habit that puts one down (`docs/notes/bear_traps.md`).
//!
//! A bot that carries traps ([`Habit::carry`]) puts one down as a habit, as it
//! heals or throws a grenade: it is no play, takes over nothing, and the bot
//! goes on with what it was doing. At a think where its own plan leaves it free
//! (no urgent play, no enemy near, nothing hit it lately, a good spot a metre
//! off) it picks the floor point, looks down at it with the legs as the play
//! has them, presses the trap's quick-use key one tick and lets go the next
//! (the client places on the release, PROVEN), and the plan goes on. No goal,
//! route or assignment is changed.
//!
//! - **Where the trap lands** is set by the view alone: the head ray is 2.0 m
//!   (PROVEN) and a bot looks down at most 1.0 rad (`body::MAX_PITCH`). The
//!   eye is not 1.6 m: standing it is 1.46 + 0.16 sin(pitch), crouched and
//!   still 1.04 + 0.22 sin(pitch) (`view::eye_height`, PROVEN), so at the
//!   steepest look the ray meets the floor 0.85 m out standing and 0.55 m
//!   crouched, on the trigger's reach (0.6 m) of the placer's own feet.
//!   With `TrapTuning::press_landing_m` the habit looks down only so steeply
//!   that the ray lands that far out ([`press_look`]), from the eye the bot
//!   has at the press, and presses only when the predicted landing is that
//!   far from the feet and, off its own route ahead, by the lateral rule
//!   ([`Aim`]). The eight yaws round the bot are the candidates ([`choose`]).
//! - **The score** is enemy presence at the spot (the team's lanes of the
//!   enemy humans, `know::HumanLanes`) less the friend flow (a mate there now
//!   or in 2 and 4 s weighs; a mate within `friend_m` forbids it). Round it:
//!   level floor, open floor all round (never a doorway), not in a spawn
//!   area, off the bot's own route ahead by `lateral_m`, no own trap within
//!   `near_own_m`, and the team's cap of standing traps.
//! - **The placer's own steps:** the spot lies `lateral_m` off the route ahead
//!   (the placer was the victim in 4.2 % of catches, 3 s after placing:
//!   PROVEN), so it walks on without meeting it. A replan across it is the
//!   team field's to prevent (a later change); here it is counted.
//! - **The kit decides who carries:** a bot is told its traps at its spawn
//!   (`Bot::arm`: [`Habit::of_kit`] of the traps in its kit's pocket,
//!   `survarium::v026g::loadouts::bot_trap`); the old pockets hold none, so
//!   with `SRP_BOT_KIT` off the habit is idle as ever.

mod aim;
mod camper_job;
#[cfg(test)]
mod counts;
mod guard;
mod habit;
#[cfg(test)]
mod item_eye_tests;
mod keep_off;
mod look;
mod own_route;
mod plan;
mod spot;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use mapdata::{NodeId, Vec3};

use super::side::two_teams;
use super::trap_know::TrapField;
/// The own-trap contact lives with the clearance rule (`trap_clear`); named here too, where the guard and the bench's count of a
/// team's own trap use it.
pub(super) use super::trap_clear::OWN_TRAP_CONTACT_M;
#[cfg(test)]
pub(super) use aim::{LOOK_DOWN, PLACE_RAY_M, client_landing, landing, press_look};
pub(super) use aim::press_reachable;
pub use camper_job::{NoWayIn, approach_points, approach_way, camper_point, hidden_by_crouching};
#[cfg(test)]
pub(super) use counts::{called, camper, defeated, gates, keep_off_counts, onpass, own_trap_counts, passes, placing, tight};
#[cfg(test)]
pub(super) use guard::{GuardWalk, OwnTrapGuard, GUARD_HOLD_TICKS, forecast, own_trap_guard, path_touches};
#[cfg(test)]
pub(super) use habit::{TrapKit, Why};
#[cfg(test)]
pub(super) use habit::PlaceCounts;
#[cfg(test)]
pub(super) use habit::LookOutcomes;
pub(super) use habit::{Habit, State};
pub(super) use keep_off::{FALLBACK_REACH_M, FIELD_M, TRIGGER_M};
pub(super) use look::{CalmFacts, trap_calm};
#[cfg(test)]
pub(super) use own_route::route_keeps_clear;
pub(super) use own_route::{OWN_TRAP_CLEAR_M, OWN_TRAP_NO_WAY_MS, REFUSED_HOLD_MS, near_own_trap};
#[cfg(test)]
use spot::{CarrierWays, choose};
#[cfg(test)]
pub(super) use aim::wanted_m;
pub(super) use camper_job::camper_tick;
pub(super) use guard::{guard_own_traps_at, step_keeps_clear, walks_tight};
#[cfg(test)]
pub(super) use guard::guard_own_traps;
pub(super) use keep_off::{fallback_field, filter, filter_state, filter_within, mark_fallback, route_hits, soften, take_fields};
#[cfg(test)]
pub(super) use keep_off::on_fallback;
pub(super) use look::{LookAt, TrapDrive, TrapLegs, drive};
pub(super) use own_route::{OwnTrapRoute, own_trap_note, own_trap_route, own_trap_route_checked, own_trap_route_within};
pub(super) use plan::{enemy_near_at, think};
pub(super) use spot::learn_enemy_lanes;
use keep_off::{FallbackRoute, MineFields};
use own_route::RefusedWay;

impl super::Bots {
    /// How the trap looks of each team's bots ended: `[team 0, team 1]`.
    #[cfg(test)]
    pub(super) fn trap_look_outcomes(&self) -> [LookOutcomes; 2] {
        let mut sums = [LookOutcomes::default(); 2];
        for bot in self.bots.iter().flatten() {
            sums[two_teams::index(bot.side)].add(&bot.features.traps.habit.outcomes());
        }
        sums
    }
}

/// A bot's trap state, by feature ([`super::features`]): the habit, the point of the trap it let go of since the
/// last think, its notice of the traps of others (`trap_react.rs`) and the floors of its team's traps it keeps off
/// (`trap_know.rs`, shared at each commander tick).
#[derive(Default)]
pub(super) struct BotState {
    pub(super) habit: Habit,
    pub(super) placed: Option<(mapdata::Vec3, u32)>,
    pub(super) react: super::trap_react::React,
    pub(super) field: std::sync::Arc<super::trap_know::TrapField>,
    /// [G61] The traps it put down that only it knows, its team not told: the bench's stand-in human's
    /// (`Bots::bench_placer_knows_trap`), whose team learns them as a live team learns a human mate's. A bot's own release goes to
    /// its team's list instead, so a bot's is empty. Followed by the worlds as the team's list is; kept across its lives.
    pub(super) mine: super::trap_know::TrapList,
    /// [G61] The fields of its team's traps with [`Self::mine`] ([`take_fields`]); none while none of `mine` stands.
    mine_fields: Option<MineFields>,
    /// [keep_off] The floors of the wider field it may still take: within the disc of a trap it stands inside, farther from the
    /// trap than its feet were at its last think (sorted): so it walks out, never round.
    keep_off_open: std::sync::Arc<Vec<NodeId>>,
    /// The version of the team's traps its route was last looked at against the ring for (`keep_off`).
    ringed: u64,
    /// The richer cell ahead the habit is waiting to pass, and since when (`TrapTuning::on_the_pass`).
    pass_wait: Option<(mapdata::Vec3, u32)>,
    /// [A292] Its counts for the match-end log line, over all its lives ([`tally::Tally`]).
    tally: tally::Tally,
    /// [A292 S4a] When it last let go of a trap, ms: its legs stay `AfterPress::hold_ms` from then.
    pressed_at: Option<u32>,
    /// [A309] Its fresh trap and until when it keeps off it (`TrapTuning::fresh_ring`), and the floors its searches may not take:
    /// those within `ring_m` of the trap nearer it than its feet were at the last think.
    pub(super) fresh: Option<(Vec3, u32)>,
    pub(super) fresh_shut: std::sync::Arc<Vec<NodeId>>,
    /// [A292] Log notes of the ticks since its last think (a press, a look that ended) with their times: the think writes them.
    notes: Vec<(u32, String)>,
    /// [traps.look_over_heard] The look (its start) whose taking of the view over a heard aim or a glance was noted.
    over_heard_noted: Option<u32>,
    /// [#2081] When it last noted a refusal or a re-route for an own trap ([`own_trap_note`]).
    own_trap_noted: Option<u32>,
    /// The bench's: the standing own trap this body last came within 3 m of, and the class it came with
    /// ([`passes`]).
    #[cfg(test)]
    pub(super) near: Option<(mapdata::Vec3, usize, usize)>,
    /// The bench's: its last press, where it landed, its ground velocity then and the time (for the catch lines).
    #[cfg(test)]
    pub(super) pressed: Option<(mapdata::Vec3, [f32; 2], u32)>,
    /// [A309] The bench's: what chose its planned spot, which way it walked against its side's home (the spawns' centre) and how
    /// far home was, for the press line.
    #[cfg(test)]
    planned_by: Option<(&'static str, &'static str, f32, f32)>,
    /// [#2081 v6 measure] The bench's: its thinks within 2 m of a standing own trap (newest last, at most 6) and what moved its
    /// legs then, for the own-catch line.
    #[cfg(test)]
    pub(super) near_moves: Vec<NearMove>,
    /// [#2081 v6 measure] The bench's: the feet the motor's own-trap guard last saw of itself (the bot's believed feet) and when,
    /// for the own-catch line's believed against true distance.
    #[cfg(test)]
    pub(super) guard_seen: Option<(u32, Vec3)>,
    /// [#2081] Since when the motor's own-trap guard has held its route's keys with the body at rest ([`guard_own_traps`]).
    guard_stall: Option<u32>,
    /// [#2081] The armed traps the last world showed (`Bots::traps_from_world`): the guard takes a promised trap's real place from
    /// them at once, not at the next think ([`guard_discs`]).
    pub(super) world_armed: std::sync::Arc<Vec<Vec3>>,
    /// [#2081] The route the contact-only fallback search gave ([`on_fallback`]), its goal while its search goes on, and the field
    /// at [`FALLBACK_REACH_M`] with the field it was built from.
    fallback: Option<FallbackRoute>,
    pub(super) fallback_pending: Option<Vec3>,
    /// [shut links] The goal whose search went on over several polls and ended with no way while trap links were shut to it
    /// (`crossing::Found::trap_links_shut`): its next search goes to the narrow fallback at once
    /// (`drive/route_search/trap_fallback.rs`), which a search in one
    /// poll runs after the plain one finds none.
    pub(super) fallback_first: Option<Vec3>,
    fallback_field: Option<(Arc<TrapField>, Arc<TrapField>)>,
    /// [bot traps] When the route check last took a search's route at the guard's contact ([`own_trap_route_within`]): the route set
    /// next is marked as the fallback's (`Bot::set_route` takes it, set or not).
    pub(super) taken_at_contact: Option<u32>,
    /// [bot traps] The ways the route check has been refusing ([`own_trap_route_within`]), one run for each goal's way
    /// ([`refused_run`]): a run ends when its way is kept or taken, or is not refused for [`REFUSED_GONE_MS`].
    refusing: Vec<RefusedWay>,
    /// [#2081 v6 measure] The bench's: the look in hand ([`placing`]).
    #[cfg(test)]
    look_ctx: Option<placing::Ctx>,
}

/// [#2081 v6 measure] One think of a bot within 2 m of a standing own trap: when, how near, and what moved its legs at its last
/// tick (`Probe::keys_from`: 0 the walk or stand, 1 the fight's side step, 2 the step apart from a mate; `Probe::apart`,
/// `Probe::stepped` as the drive set them), whether it had a route, an order to stay, a hold, and its speed.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) struct NearMove {
    t: u32,
    d: f32,
    keys_from: u8,
    apart: u8,
    stepped: u8,
    route: bool,
    stay: bool,
    hold: bool,
    speed: f32,
    /// The route ahead's nearest approach to the trap (its next 15 m) before this think's keep-off check, and whether that check
    /// ended the route.
    route_m: Option<f32>,
    ended: bool,
}

#[cfg(test)]
impl NearMove {
    pub(super) fn line(moves: &[NearMove], now: u32) -> String {
        moves
            .iter()
            .map(|m| {
                format!(
                    "-{:.1}s {:.2}m from{} ap{} st{} {}{}{} {:.1} pre {}{}",
                    now.saturating_sub(m.t) as f32 / 1000.0,
                    m.d,
                    m.keys_from,
                    m.apart,
                    m.stepped,
                    if m.route { "R" } else { "r" },
                    if m.stay { "S" } else { "g" },
                    if m.hold { "H" } else { "h" },
                    m.speed,
                    m.route_m.map_or("-".to_string(), |r| format!("{r:.2}")),
                    if m.ended { " ENDED" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

impl super::features::Feature for BotState {
    fn new_life(&mut self, life: &super::features::Life) {
        let Self {
            habit,
            // Taken at its next think.
            placed: _,
            react,
            // The team's traps and its own: they stand over its lives, and are read again at each world and commander tick.
            field: _,
            mine: _,
            mine_fields: _,
            keep_off_open,
            ringed: _,
            pass_wait,
            // Counted over all its lives.
            tally: _,
            pressed_at,
            fresh,
            fresh_shut,
            // Not yet written to the log, and when it last noted.
            notes: _,
            over_heard_noted: _,
            own_trap_noted: _,
            #[cfg(test)]
            near,
            #[cfg(test)]
            pressed: _,
            #[cfg(test)]
            planned_by: _,
            #[cfg(test)]
            near_moves,
            #[cfg(test)]
            guard_seen: _,
            // The guard's and the route check's: each ends or replaces its own.
            guard_stall: _,
            world_armed: _,
            fallback: _,
            fallback_pending: _,
            fallback_first: _,
            fallback_field: _,
            taken_at_contact: _,
            refusing: _,
            #[cfg(test)]
            look_ctx,
        } = self;
        #[cfg(test)]
        {
            if matches!(habit.state(), State::Looking { .. } | State::Down { .. })
                && let Some(c) = *look_ctx
            {
                placing::died(c);
            }
            *look_ctx = None;
            near_moves.clear();
        }
        habit.new_life();
        habit.wear(life.kit);
        react.new_life();
        *pass_wait = None;
        *pressed_at = None;
        *fresh = None;
        *fresh_shut = Default::default();
        *keep_off_open = Default::default();
        #[cfg(test)]
        {
            *near = None;
        }
    }
}

/// [A292] What the habit did, live and per bot: where its thinks stopped, why its candidate spots were refused, and how
/// its looks ended. Only counts: no decision reads it. Summed by team into the match-end log line ([`super::Bots::trap_report`]).
pub(super) mod tally;

impl super::Bots {
    /// [A292] The trap habit's counts of both teams, as the match-end log line (`the bots' traps: ...`).
    pub(crate) fn trap_report(&self) -> String {
        let mut sums = [tally::Tally::default(), tally::Tally::default()];
        for bot in self.bots.iter().flatten() {
            sums[two_teams::index(bot.side)].add(&bot.features.traps.tally);
        }
        format!("team 0: {}; team 1: {}", sums[0].line(), sums[1].line())
    }
}
