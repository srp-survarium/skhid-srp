//! The bench's counts of the trap code, one module a subject. No decision reads them.

use super::super::{Bot, SideState};
use super::super::think::Due;
use super::super::trap_clear::off_route_m;
use super::super::tuning::TrapTuning;
use super::super::view::PlaceView;
use super::NearMove;
use super::habit::{Refusal, State, Why};
use super::keep_off::{FIELD_M, route_hits};
use super::look::{OverHeard, TrapLegs, halts_for_look};

/// [A324] The bench's counts of the camper trap jobs, by team: points noted (a K2 job's spot, a battery hold, a killed holder's
/// place), points kept for his return, dropped, places with no way in out of his sight, ticks with an open point and no free bot,
/// bots sent, let go (by why) and traps put down by a sent bot; the sent bots' thinks by outcome and the job gate's refusals by
/// reason, the "enemy seen" ones split by whom (its camper, another) and the bot's pose, with the nearest enemy's distances; and
/// the plans (placer, time, the point's holder) to match the catches by. Kept per thread (a match runs on one) for the tallies,
/// and summed over threads for the bench's line.
#[cfg(test)]
pub(crate) mod camper {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::super::super::side::{Side, two_teams};

    pub(crate) const NOTED_JOB: usize = 0;
    pub(crate) const NOTED_BATTERY: usize = 1;
    pub(crate) const DROPPED: usize = 2;
    pub(crate) const NO_WAY: usize = 3;
    pub(crate) const NO_PLACER: usize = 4;
    pub(crate) const SENT: usize = 5;
    pub(crate) const GAVE_UP: usize = 6;
    pub(crate) const PLACED: usize = 7;
    /// Let go: dead; its play was not `TrapSpot` then; it was farther from the point than it places from; it was at the point.
    pub(crate) const GAVE_UP_DEAD: usize = 8;
    pub(crate) const GAVE_UP_NOT_PLAYING: usize = 9;
    pub(crate) const GAVE_UP_FAR: usize = 10;
    pub(crate) const GAVE_UP_AT: usize = 11;
    /// Thinks of a sent bot: on its way; at the point refused by the gate; no look; no spot by the point; waited for it; a trap
    /// planned by the point; one planned elsewhere; a `TrapSpot` play whose job is over (nothing planned).
    pub(crate) const THINK_WALKING: usize = 12;
    pub(crate) const THINK_GATE: usize = 13;
    pub(crate) const THINK_NO_LOOK: usize = 14;
    pub(crate) const THINK_NO_SPOT: usize = 15;
    pub(crate) const THINK_WAITED: usize = 16;
    pub(crate) const THINK_PLANNED: usize = 17;
    pub(crate) const THINK_PLANNED_ELSE: usize = 18;
    pub(crate) const THINK_JOB_OVER: usize = 19;
    /// The gate's "enemy seen" refusals at the point: its camper seen (crouched, standing), only others seen (crouched, standing).
    pub(crate) const SEEN_CAMPER_CROUCHED: usize = 20;
    pub(crate) const SEEN_CAMPER_STANDING: usize = 21;
    pub(crate) const SEEN_OTHER_CROUCHED: usize = 22;
    pub(crate) const SEEN_OTHER_STANDING: usize = 23;
    /// A trapped point whose trap is gone (fired, disarmed, a promise unconfirmed): open again.
    pub(crate) const TRAP_GONE: usize = 24;
    /// [bot traps] The places with no way in (`NO_WAY`) by why (`NoWayIn`): no floor; no route (no way ever, behind a zone on all
    /// match, or none found); a way too short; every point in a spawn area; every point in his sight (or some in a spawn area).
    pub(crate) const NO_FLOOR: usize = 25;
    pub(crate) const NO_ROUTE: usize = 26;
    pub(crate) const TOO_SHORT: usize = 27;
    pub(crate) const IN_SPAWN: usize = 28;
    pub(crate) const ALL_SEEN: usize = 29;
    /// [bot traps T1] Points kept past their hold; thinks of a bot whose walk passes a kept or open point it may trap; traps
    /// planned on one so.
    pub(crate) const KEPT: usize = 30;
    pub(crate) const PASS_WISHED: usize = 31;
    pub(crate) const PASS_PLANNED: usize = 32;
    /// [sliced way-in] The places' way-in searches (`way_in_ask`): the passes that popped floors, their thread CPU in all and the
    /// most in one pass (µs, the thread CPU clock of test builds); the searches that ended after more than one pass, and their
    /// passes.
    pub(crate) const WAY_IN_ASKS: usize = 33;
    pub(crate) const WAY_IN_ASK_US: usize = 34;
    pub(crate) const WAY_IN_ASK_MAX_US: usize = 35;
    pub(crate) const WAY_IN_SLICED: usize = 36;
    pub(crate) const WAY_IN_SLICES: usize = 37;
    /// [sliced way-in] Asks that waited for a free slot (`AllMatchAsk::Waiting`); searches freed as no longer asked.
    pub(crate) const WAY_IN_WAITED: usize = 38;
    pub(crate) const WAY_IN_FREED: usize = 39;
    pub(crate) const N: usize = 40;
    pub(crate) const NAMES: [&str; N] = [
        "noted_job", "noted_battery", "dropped", "no_way", "no_placer_ticks", "sent", "gave_up", "placed",
        "gave_up_dead", "gave_up_not_playing", "gave_up_far", "gave_up_at", "think_walking", "think_gate", "think_no_look",
        "think_no_spot", "think_waited", "think_planned", "think_planned_else", "think_job_over", "seen_camper_crouched",
        "seen_camper_standing", "seen_other_crouched", "seen_other_standing", "trap_gone", "no_way_no_floor", "no_way_no_route",
        "no_way_too_short", "no_way_in_spawn", "no_way_all_seen", "kept", "pass_wished", "pass_planned", "way_in_asks",
        "way_in_ask_us", "way_in_ask_max_us", "way_in_sliced", "way_in_slices", "way_in_waited", "way_in_freed",
    ];
    static TEAM: [[AtomicU64; N]; 2] = [const { [const { AtomicU64::new(0) }; N] }; 2];
    /// The gate's refusals of a sent bot at its point, in `gates::of` order from Play on.
    const GATE_NAMES: [&str; 8] = ["play", "carrying", "health", "enemy", "hit", "reloading", "team_cap", "other"];
    static GATE: [[AtomicU64; 8]; 2] = [const { [const { AtomicU64::new(0) }; 8] }; 2];
    /// The nearest enemy seen at an "enemy seen" refusal, metres: [its camper seen, only others].
    static SEEN_M: Mutex<[Vec<f32>; 2]> = Mutex::new([Vec::new(), Vec::new()]);
    /// The sent bots' deaths, `time:place:team:kind:to point/to his place/seen from him:holder`.
    static DEATHS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    thread_local! {
        static MINE: std::cell::Cell<[[u64; N]; 2]> = const { std::cell::Cell::new([[0; N]; 2]) };
        static PLANS: std::cell::RefCell<Vec<(usize, u32, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    pub(crate) fn count(side: Side, kind: usize) {
        TEAM[two_teams::index(side)][kind].fetch_add(1, Ordering::Relaxed);
        MINE.with(|cell| {
            let mut all = cell.get();
            all[two_teams::index(side)][kind] += 1;
            cell.set(all);
        });
    }

    /// Adds `v` to the team's counter `kind`.
    pub(crate) fn add(side: Side, kind: usize, v: u64) {
        TEAM[two_teams::index(side)][kind].fetch_add(v, Ordering::Relaxed);
    }

    /// The team's counter `kind` at least `v`.
    pub(crate) fn max(side: Side, kind: usize, v: u64) {
        TEAM[two_teams::index(side)][kind].fetch_max(v, Ordering::Relaxed);
    }

    pub(crate) fn gate(side: Side, k: usize) {
        GATE[two_teams::index(side)][k.min(7)].fetch_add(1, Ordering::Relaxed);
    }

    /// An "enemy seen" refusal at the point: its camper among those seen or not, the bot's pose, the nearest seen (metres).
    pub(crate) fn seen(side: Side, camper: bool, crouched: bool, nearest_m: f32) {
        count(
            side,
            match (camper, crouched) {
                (true, true) => SEEN_CAMPER_CROUCHED,
                (true, false) => SEEN_CAMPER_STANDING,
                (false, true) => SEEN_OTHER_CROUCHED,
                (false, false) => SEEN_OTHER_STANDING,
            },
        );
        if let Ok(mut m) = SEEN_M.lock() {
            m[usize::from(!camper)].push(nearest_m);
        }
    }

    /// A sent bot died: its team, place, the time, its point's kind, where it died (metres to its point, to his place, and whether
    /// a body standing there shows from his eye), and the point's holder.
    pub(crate) fn died(side: Side, placer: usize, now: u32, kind: super::super::super::know::CamperTrapKind, at: Option<(f32, f32, bool)>, holder: usize) {
        let kind = match kind {
            super::super::super::know::CamperTrapKind::Job => "job",
            super::super::super::know::CamperTrapKind::Battery => "battery",
        };
        let at = at.map_or("-".to_string(), |(p, h, seen)| format!("{p:.1}/{h:.1}/{}", if seen { "seen" } else { "hidden" }));
        if let Ok(mut d) = DEATHS.lock() {
            let team = side.byte();
            d.push(format!("{now}:{placer}:{team}:{kind}:{at}:{holder}"));
        }
    }

    static ARRIVED: Mutex<Vec<(Side, u32, u32)>> = Mutex::new(Vec::new());

    /// [#2081 v6 measure] A sent bot's walk now: its play, its go (metres from the point), its route (its length, its goal's
    /// metres from the point), its hold and pace.
    pub(crate) fn walk_state(bot: Option<&super::Bot>, point: mapdata::Vec3) -> String {
        let Some(b) = bot else {
            return "bot -".to_string();
        };
        let go = match b.playing.intent.go {
            crate::v026g::bots::plays::Go::Stay => "stay".to_string(),
            crate::v026g::bots::plays::Go::To { at, .. } => format!("to_point {:.1}", at.distance_xz(point)),
        };
        let route = b.routing.route.as_ref().map_or("none".to_string(), |(r, goal)| format!("{:.1}m goal_point {:.1}", r.length(), goal.distance_xz(point)));
        format!("play {:?} go {go} route {route} hold {} pace {:?}", b.playing.assignment.as_ref().map(|a| a.kind), b.playing.intent.hold != 0, b.playing.intent.pace)
    }

    /// [#2081 v6 measure] Whether this is the first tick the bot sent at `since` to `spot` is at its point.
    pub(crate) fn arrived(side: Side, spot: u32, since: u32) -> bool {
        ARRIVED.lock().is_ok_and(|mut a| {
            let new = !a.contains(&(side, spot, since));
            if new {
                a.push((side, spot, since));
            }
            new
        })
    }

    /// A trap planned by a sent bot `placer` at `now` on the way in of `holder`'s place.
    pub(crate) fn planned(placer: usize, now: u32, holder: usize) {
        PLANS.with(|p| p.borrow_mut().push((placer, now, holder)));
    }

    /// This thread's counts.
    pub(crate) fn counted() -> [[u64; N]; 2] {
        MINE.with(|cell| cell.get())
    }

    /// This thread's plans so far, from the `from`th on.
    pub(crate) fn plans(from: usize) -> Vec<(usize, u32, usize)> {
        PLANS.with(|p| p.borrow().get(from..).map(<[_]>::to_vec).unwrap_or_default())
    }

    pub(crate) fn line() -> String {
        let p50 = |v: &[f32]| {
            let mut v = v.to_vec();
            v.sort_by(f32::total_cmp);
            v.get(v.len() / 2).map_or("-".to_string(), |m| format!("{m:.1} m"))
        };
        let seen = SEEN_M.lock().map(|m| format!("; nearest enemy seen P50: with its camper {}, others only {}", p50(&m[0]), p50(&m[1]))).unwrap_or_default();
        let teams = (0..2)
            .map(|team| {
                let mut parts: Vec<String> = NAMES.iter().enumerate().map(|(k, n)| format!("{n} {}", TEAM[team][k].load(Ordering::Relaxed))).collect();
                parts.extend(GATE_NAMES.iter().enumerate().map(|(k, n)| format!("gate_{n} {}", GATE[team][k].load(Ordering::Relaxed))));
                format!("team {team}: {}", parts.join(", "))
            })
            .collect::<Vec<_>>()
            .join("; ");
        let deaths = DEATHS.lock().map(|d| format!("; sent bots' deaths [{}]", d.join(" "))).unwrap_or_default();
        format!("{teams}{seen}{deaths}")
    }
}

/// [#2081 v6 measure] The bench's record of each trap look (plan to its end, or to the placer's death): the nearest alive enemy
/// body at the plan and at the last think (the truth, any enemy, seen or not, as the live record measures humans), the bot's own
/// nearest track at the plan (metres, age, who), and the reflex look the trap look took the view over first (`look_over_heard`).
/// The deaths are joined with the stand-in game's kills by the bench (the killer).
/// [halt probe] Counts only: how long the view takes to come onto a look.
#[cfg(test)]
pub(super) mod probe {
    use crate::v026g::bots::kin::TICK_S;
    use crate::v026g::bots::motor::Feel;

    /// Seconds for the view to close a yaw gap of `gap` radians to `tolerance`: the motor's own ease (`Motor::turn_fed`: a rate
    /// asked of `gap / turn_time_s`, within the speed cap of the bot's skill and `max_turn_accel`), tick by tick, from rest.
    pub(crate) fn turn_in_s(gap: f32, feel: &Feel, skill: f32, tolerance: f32) -> f32 {
        let turn_time = feel.turn_time_s.max(0.02);
        let cap = feel.max_turn_speed + skill.clamp(0.0, 1.0) * (feel.max_turn_speed_top - feel.max_turn_speed).max(0.0);
        let (mut left, mut rate, mut ticks) = (gap.abs(), 0.0f32, 0u32);
        while left > tolerance && ticks < 200 {
            let want = (left / turn_time).min(cap);
            let step = feel.max_turn_accel * TICK_S;
            rate += (want - rate).clamp(-step, step);
            left -= (rate * TICK_S).min(left);
            ticks += 1;
        }
        ticks as f32 * TICK_S
    }

    /// [halt look] The placer halts only while it looks or presses, calm, walking (not staying) and with no enemy known within
    /// 15 m; never with the switch off.
    #[test]
    fn a_placer_halts_for_its_look_only_where_the_pass_allows_it() {
        use super::{halts_for_look, State, TrapLegs, TrapTuning};
        use mapdata::Vec3;
        let on = TrapTuning::default();
        let looking = State::Looking { yaw: 0.0, spot: Vec3::ZERO, since: 0, last: None };
        let down = State::Down { yaw: 0.0, spot: Vec3::ZERO, crouched: false };
        assert!(halts_for_look(&on, looking, true, false, false));
        assert!(halts_for_look(&on, down, true, false, false), "through the press to the release");
        assert!(!halts_for_look(&on, State::Idle, true, false, false));
        assert!(!halts_for_look(&on, looking, false, false, false), "called away: not calm");
        assert!(!halts_for_look(&on, looking, true, true, false), "a bot that stays keeps its play's legs");
        assert!(!halts_for_look(&on, looking, true, false, true), "an enemy within 15 m");
        assert!(TrapLegs::Halt.stay() && !TrapLegs::Walk.stay());
    }

    #[test]
    fn a_wider_gap_takes_longer_and_none_takes_none() {
        let feel = Feel::default();
        assert_eq!(turn_in_s(0.01, &feel, 0.5, 0.07), 0.0);
        let (a, b) = (turn_in_s(0.5, &feel, 0.5, 0.07), turn_in_s(1.7, &feel, 0.5, 0.07));
        assert!(a > 0.0 && b > a, "{a} {b}");
    }
}

#[cfg(test)]
pub(crate) mod placing {
    use std::sync::Mutex;

    use super::super::super::side::Side;
    use super::OverHeard;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct Ctx {
        pub(crate) place: usize,
        pub(crate) side: Side,
        pub(crate) planned: u32,
        pub(crate) last: u32,
        pub(crate) truth_plan_m: Option<f32>,
        pub(crate) truth_last_m: Option<f32>,
        pub(crate) track: Option<(f32, u32, usize)>,
        pub(crate) heard: Option<OverHeard>,
        /// [halt probe] (a) A candidate passes `choose` from the feet the bot will have at the press (feet + velocity times
        /// the view's predicted turn-in, [`super::probe::turn_in_s`]), and that turn-in, ms.
        pub(crate) predicted: Option<(bool, u32)>,
        /// [halt probe] (b) At the look's first tick, a press from the body halted there with the view on the look: `None` the
        /// press is ready (every landing rule passes), else the rule that keeps it back.
        pub(crate) halt: Option<Option<super::Why>>,
        /// [halt probe] When the view first came onto the look (yaw within the tolerance, pitch within the slack): the time a
        /// halt would hold the legs.
        pub(crate) turned: Option<u32>,
        /// [halt look] How long the legs were held for this look and its press, ms.
        pub(crate) halted_ms: u32,
    }

    impl Ctx {
        pub(crate) fn line(&self) -> String {
            let m = |v: Option<f32>| v.map_or("-".to_string(), |m| format!("{m:.1}"));
            let track = self.track.map_or("-".to_string(), |(m, age, who)| format!("{m:.1}/{:.1}/{who}", age as f32 / 1000.0));
            let heard = match self.heard {
                Some(OverHeard::Aim { m, age_ms }) => format!("aim {m:.1}/{:.1}", age_ms as f32 / 1000.0),
                Some(OverHeard::Glance { m }) => format!("glance {m:.1}"),
                None => "none".to_string(),
            };
            let predicted = self.predicted.map_or("-".to_string(), |(yes, ms)| format!("{} {ms}", if yes { "yes" } else { "no" }));
            let halt = match self.halt {
                None => "-".to_string(),
                Some(None) => "ready".to_string(),
                Some(Some(why)) => why.name().replace(' ', "_"),
            };
            let turned = self.turned.map_or("-".to_string(), |at| at.saturating_sub(self.planned).to_string());
            format!(
                "place {} {} planned {} last {} look {:.1} s truth_plan {} truth_last {} track {track} over {heard} probe predicted {predicted} halt {halt} turned_ms {turned} halted_ms {}",
                self.place,
                self.side,
                self.planned,
                self.last,
                self.last.saturating_sub(self.planned) as f32 / 1000.0,
                m(self.truth_plan_m),
                m(self.truth_last_m),
                self.halted_ms
            )
        }
    }

    static DEATHS: Mutex<Vec<Ctx>> = Mutex::new(Vec::new());

    /// [halt look] The looks whose legs were held, by how they ended (placed, called away, gave up), and the time held, ms.
    static HALTS: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];

    /// A look ended (`placed`, `called away`, `gave up`): its line at once.
    pub(crate) fn ended(c: &Ctx, how: &str) {
        eprintln!("  trap look end: {how} {}", c.line());
        if c.halted_ms > 0 {
            use std::sync::atomic::Ordering::Relaxed;
            let k = match how {
                "placed" => 0,
                "called_away" => 1,
                _ => 2,
            };
            HALTS[k].fetch_add(1, Relaxed);
            HALTS[3].fetch_add(u64::from(c.halted_ms), Relaxed);
        }
    }

    /// [halt look] The bench's line of the halted looks since the last call, set back to 0.
    pub(crate) fn halts_line() -> String {
        use std::sync::atomic::Ordering::Relaxed;
        let [placed, called, gave_up, ms] = [0, 1, 2, 3].map(|k| HALTS[k].swap(0, Relaxed));
        let looks = placed + called + gave_up;
        format!(
            "looks halted {looks}: placed {placed}, called away {called}, gave up {gave_up}; legs held {:.1} s ({:.2} s a look)",
            ms as f32 / 1000.0,
            if looks == 0 { 0.0 } else { ms as f32 / 1000.0 / looks as f32 }
        )
    }

    /// A life ended in the middle of a look or a press.
    pub(crate) fn died(c: Ctx) {
        if let Ok(mut d) = DEATHS.lock() {
            d.push(c);
        }
    }

    pub(crate) fn deaths() -> Vec<Ctx> {
        DEATHS.lock().map(|d| d.clone()).unwrap_or_default()
    }

    /// The nearest alive enemy body to `feet` in `view`, metres.
    pub(crate) fn truth(view: &super::super::super::view::MatchView, side: Side, feet: mapdata::Vec3) -> Option<f32> {
        view.places.iter().filter(|p| p.alive && p.side != side).map(|p| p.feet.distance_xz(feet)).min_by(f32::total_cmp)
    }
}

/// [A324 measure] Why trap looks are called away (`drive`'s calm false: a reflex look, fire, legs, a use or a target): the reflex's
/// seen target (by its distance), a threat look (`reflex::gate::THREAT`: a hit's shooter, a near shot), or another of its looks,
/// fire, legs or a use (a watch, a sound, a glance, a pre-aim); a `TrapSpot` bot's looks apart. Decisions are not touched.
#[cfg(test)]
pub(crate) mod called {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{Bot, PlaceView};

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) enum Why {
        Target(f32),
        Threat,
        Other(super::super::super::reflex::last_look::Kind),
    }

    impl Why {
        pub(crate) fn of(bot: &Bot, me: &PlaceView) -> Self {
            if let Some(who) = bot.reflex.target() {
                let at = bot.memory.tracks().iter().find(|t| t.who == who).map(|t| t.at);
                return Self::Target(at.map_or(f32::INFINITY, |at| at.distance_xz(me.feet)));
            }
            if bot.reflex.gates().bits & super::super::super::reflex::gate::THREAT != 0 {
                Self::Threat
            } else {
                Self::Other(super::super::super::reflex::last_look::get())
            }
        }
    }

    /// [habit, TrapSpot] x [target <15 m, 15-40, 40+ or unknown, threat, other, not judged, and of other: glance, aimed, look,
    /// legs or fire, none (a use)]
    static N: [[AtomicU64; 11]; 2] = [const { [const { AtomicU64::new(0) }; 11] }; 2];

    pub(crate) fn count(why: Option<Why>, job: bool) {
        use super::super::super::reflex::last_look::Kind;
        let k = match why {
            Some(Why::Target(m)) if m < 15.0 => 0,
            Some(Why::Target(m)) if m < 40.0 => 1,
            Some(Why::Target(_)) => 2,
            Some(Why::Threat) => 3,
            Some(Why::Other(_)) => 4,
            None => 5,
        };
        N[usize::from(job)][k].fetch_add(1, Ordering::Relaxed);
        if let Some(Why::Other(kind)) = why {
            let k = match kind {
                Kind::Glance => 6,
                Kind::Aimed => 7,
                Kind::Look => 8,
                Kind::LegsOrFire => 9,
                Kind::None => 10,
            };
            N[usize::from(job)][k].fetch_add(1, Ordering::Relaxed);
        }
    }

    /// [traps.look_over_heard] Looks that took the view over a reflex look: [a glance, a heard aim].
    static OVER: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(crate) fn over_heard(aim: bool) {
        OVER[usize::from(aim)].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn line() -> String {
        let over = format!(
            "; looks that took the view over a glance {}, over a heard aim {}",
            OVER[0].load(Ordering::Relaxed),
            OVER[1].load(Ordering::Relaxed)
        );
        (0..2)
            .map(|j| {
                let n = |k: usize| N[j][k].load(Ordering::Relaxed);
                format!(
                    "{}: target <15 m {}, 15-40 m {}, 40+ m {}, threat look {}, another look/fire/legs/use {}, not judged {} (other: glance {}, aimed {}, look {}, legs or fire {}, none {})",
                    if j == 0 { "habit" } else { "TrapSpot" },
                    n(0),
                    n(1),
                    n(2),
                    n(3),
                    n(4),
                    n(5),
                    n(6),
                    n(7),
                    n(8),
                    n(9),
                    n(10)
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
            + &over
    }
}

/// [#2081 FIX 2] The bench's feet off the route within 3 m of a standing own trap, by mover, at the thinks.
#[cfg(test)]
pub(crate) mod tight {
    use std::sync::Mutex;

    pub(super) const WALK: usize = 0;
    pub(super) const SPRINT: usize = 1;
    pub(super) const WEAVE: usize = 2;
    pub(super) const SIDE: usize = 3;
    pub(super) const APART: usize = 4;
    const NAMES: [&str; 5] = ["walk", "sprint", "weave", "side step", "step apart"];
    /// Faster than the forward walk's 3.71 m/s (`kin.rs`) and short of the sprint's 5.2562: a sprint.
    pub(super) const SPRINT_MPS: f32 = 4.45;
    static OFF: Mutex<[Vec<f32>; 5]> = Mutex::new([const { Vec::new() }; 5]);

    pub(super) fn add(mover: usize, off: f32) {
        if let Ok(mut o) = OFF.lock() {
            o[mover].push(off);
        }
    }

    pub(crate) fn line() -> String {
        let Ok(o) = OFF.lock() else { return String::new() };
        NAMES
            .iter()
            .zip(o.iter())
            .map(|(n, v)| {
                let mut v = v.clone();
                v.sort_by(f32::total_cmp);
                let q = |p: f32| v.get(((v.len() as f32 * p) as usize).min(v.len().saturating_sub(1))).copied().unwrap_or(f32::NAN);
                format!("{n} n {} P50 {:.2} P90 {:.2} P95 {:.2} P99 {:.2} max {:.2}", v.len(), q(0.5), q(0.9), q(0.95), q(0.99), v.last().copied().unwrap_or(f32::NAN))
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// [#2081] The bench's counts of the refusals and re-routes for own traps, by kind.
#[cfg(test)]
pub(crate) mod own_trap_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    const NAMES: [&str; 15] = [
        "route refused",
        "route dropped",
        "side step refused",
        "step apart refused",
        "keys guarded",
        "held route ended",
        "noticed route dropped",
        "held ticks without a route",
        "fallback routes",
        "keys guarded on a fallback",
        "held ticks on a fallback",
        "fallback holds waited",
        "tight ticks",
        "goals in a disc (cut or refused)",
        "held refusals taken at contact",
    ];
    pub(crate) const GUARDED_ON_FALLBACK: usize = 9;
    pub(crate) const HELD_ON_FALLBACK: usize = 10;
    pub(crate) const FALLBACK_WAITED: usize = 11;
    pub(crate) const TIGHT_TICKS: usize = 12;
    /// [`NAMES`]' indices counted by [`bump`] rather than by a note.
    pub(crate) const NOTICED_ROUTE_DROPPED: usize = 6;
    pub(crate) const HELD_WITHOUT_ROUTE: usize = 7;
    static COUNTS: [AtomicU64; 15] = [const { AtomicU64::new(0) }; 15];

    pub(crate) fn bump(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn count(what: &str) {
        let k = if what.starts_with("a goal") {
            13
        } else if what.starts_with("a way refused") {
            14
        } else if what.starts_with("a route of") {
            0
        } else if what.starts_with("the route ahead") {
            1
        } else if what.starts_with("a side step") {
            2
        } else if what.starts_with("the guard held") {
            5
        } else if what.starts_with("a fallback route") {
            8
        } else if what.starts_with("the guard") {
            4
        } else {
            3
        };
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn line() -> String {
        NAMES.iter().zip(&COUNTS).map(|(n, c)| format!("{n} {}", c.load(Ordering::Relaxed))).collect::<Vec<_>>().join(", ")
    }
}

/// The bench's counts of the pass rule, by team (A169): thinks that looked along the route, waits, traps placed on the
/// pass and at the feet, and the lane presence of the cells they were placed at (hundredths, summed).
#[cfg(test)]
pub(crate) mod onpass {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::super::super::side::{Side, two_teams};

    pub(crate) const WEIGHED: usize = 0;
    pub(crate) const WAIT: usize = 1;
    const ON_PASS: usize = 2;
    const AT_FEET: usize = 3;
    const PRESENCE_ON_PASS: usize = 4;
    const PRESENCE_AT_FEET: usize = 5;
    /// A bot that was waiting at the next think: refused by the gate (a play, an enemy, a hit, ...), missed the chance,
    /// a jump ahead, no look, no spot there, or waited again.
    pub(crate) const LOST_GATE: usize = 6;
    pub(crate) const LOST_CHANCE: usize = 7;
    pub(crate) const LOST_JUMP: usize = 8;
    pub(crate) const LOST_NO_SPOT: usize = 9;
    pub(crate) const WAITED_AGAIN: usize = 10;
    pub(crate) const LOST_STALE: usize = 11;
    static COUNTS: [[AtomicU64; 12]; 2] = [const { [const { AtomicU64::new(0) }; 12] }; 2];

    pub(crate) fn count(side: Side, kind: usize) {
        COUNTS[two_teams::index(side)][kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn placed(side: Side, on_pass: bool, presence: f32) {
        let (n, sum) = if on_pass { (ON_PASS, PRESENCE_ON_PASS) } else { (AT_FEET, PRESENCE_AT_FEET) };
        count(side, n);
        COUNTS[two_teams::index(side)][sum].fetch_add((presence * 100.0) as u64, Ordering::Relaxed);
    }

    pub(crate) fn line() -> String {
        (0..2)
            .map(|team| {
                let c = |k: usize| COUNTS[team][k].load(Ordering::Relaxed);
                let mean = |sum: usize, n: usize| if c(n) == 0 { 0.0 } else { c(sum) as f64 / 100.0 / c(n) as f64 };
                format!(
                    "team {team}: weighed {}, waited {}, placed on the pass {} (lane presence {:.2}), at the feet {} (lane presence {:.2}); a waiting bot's next think: gate {}, chance {}, jump {}, no spot {}, waited again {}, stale {}",
                    c(WEIGHED),
                    c(WAIT),
                    c(ON_PASS),
                    mean(PRESENCE_ON_PASS, ON_PASS),
                    c(AT_FEET),
                    mean(PRESENCE_AT_FEET, AT_FEET),
                    c(LOST_GATE),
                    c(LOST_CHANCE),
                    c(LOST_JUMP),
                    c(LOST_NO_SPOT),
                    c(WAITED_AGAIN),
                    c(LOST_STALE)
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// The bench's counts of the traps on the spots of killed holders (A145): the records the winning team made (a held threat spot,
/// a camp), thinks with such a spot on the carrier's route, those that waited for the body to reach it, traps placed on one; and,
/// of the candidates within reach of a wished spot, what refused them.
#[cfg(test)]
pub(crate) mod defeated {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::super::super::side::{Side, two_teams};

    pub(crate) const THINKS: usize = 0;
    pub(crate) const WAITED: usize = 1;
    pub(crate) const PLACED: usize = 2;
    static TEAM: [[AtomicU64; 3]; 2] = [const { [const { AtomicU64::new(0) }; 3] }; 2];

    pub(crate) const CANDIDATES: usize = 0;
    pub(crate) const R_FLOOR: usize = 1;
    pub(crate) const R_LOOK: usize = 2;
    pub(crate) const R_SPAWN: usize = 3;
    pub(crate) const R_OWN: usize = 4;
    pub(crate) const R_ROUTE: usize = 5;
    pub(crate) const R_BODY: usize = 6;
    pub(crate) const R_FRIEND: usize = 7;
    static CANDIDATE: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];

    pub(crate) fn count_team(side: Side, kind: usize) {
        TEAM[two_teams::index(side)][kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn count(kind: usize) {
        CANDIDATE[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn line() -> String {
        let team = (0..2)
            .map(|team| {
                let c = |k: usize| TEAM[team][k].load(Ordering::Relaxed);
                format!(
                    "team {team}: thinks with a wished spot {}, waited {}, trap planned on one {}",
                    c(THINKS),
                    c(WAITED),
                    c(PLACED)
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        let n = |k: usize| CANDIDATE[k].load(Ordering::Relaxed);
        format!(
            "{team}; candidates at a wished spot {}: refused by floor {}, no look {}, spawn {}, own trap {}, own route {}, own body {}, a mate near {}",
            n(CANDIDATES),
            n(R_FLOOR),
            n(R_LOOK),
            n(R_SPAWN),
            n(R_OWN),
            n(R_ROUTE),
            n(R_BODY),
            n(R_FRIEND)
        )
    }
}

/// The bench's count of how bodies come to the team's standing traps (A165): each time a body of the team comes within
/// 3 m of a standing trap of its team's, its class (the route it walks: none / clear of the discs / over one; whether its
/// field has this trap; whether the route's goal lies in the trap's disc), seen and, when the trap then went off under it,
/// caught. Decisions are not touched.
#[cfg(test)]
pub(crate) mod passes {
    use std::sync::atomic::{AtomicU64, Ordering};

    use mapdata::Vec3;

    use super::{Bot, Due, FIELD_M, SideState, route_hits};

    /// route (none, clear, over a disc) x field has the trap x goal in the disc.
    const CLASSES: usize = 12;
    /// Of the placer (1) or of a mate (0).
    static SEEN: [[AtomicU64; CLASSES]; 2] = [const { [const { AtomicU64::new(0) }; CLASSES] }; 2];
    static CAUGHT: [[AtomicU64; CLASSES]; 2] = [const { [const { AtomicU64::new(0) }; CLASSES] }; 2];
    static UNSEEN: AtomicU64 = AtomicU64::new(0);
    /// The route's ground clearance from the disc's centre at the first sight (<0.8, <1.0, <1.3, <2.0, more, no
    /// route), mates only: seen and caught; and the body's distance from its route at the catch (<0.2, <0.4, <0.7,
    /// <1.2, more, no route).
    static CLEAR_SEEN: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
    static CLEAR_CAUGHT: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
    static DEVIATION: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

    fn bin(value: f32, edges: [f32; 4]) -> usize {
        edges.iter().position(|&e| value < e).unwrap_or(4)
    }

    fn clearance_bin(bot: &Bot, feet: Vec3, at: Vec3) -> usize {
        let Some((route, _)) = bot.routing.route.as_ref() else {
            return 5;
        };
        let mut route = route.clone();
        let (s, _) = route.progress(feet);
        let points: Vec<Vec3> = (0..=15).map(|k| route.point_at((s + k as f32).min(route.length()))).collect();
        bin(super::off_route_m(&points, at), [0.8, 1.0, 1.3, 2.0])
    }

    fn class(route: usize, field_has: bool, goal_in: bool) -> usize {
        route * 4 + usize::from(field_has) * 2 + usize::from(goal_in)
    }

    /// [#2081 v6 measure] Before the keep-off check: whether it has a route, and the route ahead's nearest approach to the nearest
    /// standing own trap within 2 m of the feet.
    pub(crate) fn route_near(bot: &Bot, due: &Due, state: &SideState) -> (bool, Option<f32>) {
        let feet = due.me.feet;
        let trap = state.knowledge.trapping.traps.standing().map(|k| k.at).filter(|at| at.distance_xz(feet) < 2.0).min_by(|a, b| a.distance_xz(feet).total_cmp(&b.distance_xz(feet)));
        let near = trap.and_then(|at| {
            let (route, _) = bot.routing.route.as_ref()?;
            let mut route = route.clone();
            let (s, _) = route.progress(feet);
            let points: Vec<Vec3> = (0..=15).map(|k| route.point_at((s + k as f32).min(route.length()))).collect();
            Some(super::off_route_m(&points, at))
        });
        (bot.routing.route.is_some(), near)
    }

    pub(crate) fn observe(bot: &mut Bot, due: &Due, state: &SideState, pre: (bool, Option<f32>)) {
        let feet = due.me.feet;
        // [#2081 FIX 2] Within 3 m of a standing own trap, with a route: the feet off it, by mover.
        if let Some((route, _)) = bot.routing.route.as_ref()
            && state.knowledge.trapping.traps.standing().any(|k| k.at.distance_xz(feet) < 3.0)
        {
            let mut route = route.clone();
            let off = route.progress(feet).1;
            if off.is_finite() {
                let mover = if bot.bench.keys_from == 2 {
                    super::tight::APART
                } else if bot.bench.stepped == 2 {
                    super::tight::WEAVE
                } else if bot.bench.stepped == 1 {
                    super::tight::SIDE
                } else if due.me.speed() > super::tight::SPRINT_MPS {
                    super::tight::SPRINT
                } else {
                    super::tight::WALK
                };
                super::tight::add(mover, off);
            }
        }
        // [#2081 v6 measure] What moved its legs while within 2 m of a standing own trap (the own-catch line's).
        if let Some(d) = state.knowledge.trapping.traps.standing().map(|k| k.at.distance_xz(feet)).filter(|&d| d < 2.0).min_by(f32::total_cmp) {
            let m = super::NearMove {
                t: due.now,
                d,
                keys_from: bot.bench.keys_from,
                apart: bot.bench.apart,
                stepped: bot.bench.stepped,
                route: bot.routing.route.is_some(),
                stay: matches!(bot.playing.intent.go, crate::v026g::bots::plays::Go::Stay),
                hold: bot.playing.intent.hold != 0,
                speed: due.me.speed(),
                route_m: pre.1,
                ended: pre.0 && bot.routing.route.is_none(),
            };
            let moves = &mut bot.features.traps.near_moves;
            if moves.len() == 6 {
                moves.remove(0);
            }
            moves.push(m);
        }
        let nearest = state
            .knowledge
            .trapping.traps
            .standing()
            .map(|trap| (trap, trap.at.distance_xz(feet)))
            .filter(|&(_, d)| d < 3.0)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((trap, _)) = nearest else {
            if bot
                .features
                .traps
                .near
                .is_some_and(|(at, _, _)| at.distance_xz(feet) > 4.0)
            {
                bot.features.traps.near = None;
            }
            return;
        };
        if bot
            .features
            .traps
            .near
            .is_some_and(|(at, _, _)| at.distance_xz(trap.at) < 0.3)
        {
            return;
        }
        let field = bot.features.traps.field.clone();
        let field_has = field.discs().iter().any(|d| d.distance_xz(trap.at) < 0.3);
        let (route, goal_in) = match bot.routing.route.as_ref() {
            None => (0, false),
            Some((_, goal)) => (
                if route_hits(bot, &field, feet) { 2 } else { 1 },
                goal.distance_xz(trap.at) < FIELD_M,
            ),
        };
        let class = class(route, field_has, goal_in);
        let clear = clearance_bin(bot, feet, trap.at);
        bot.features.traps.near = Some((trap.at, class, clear));
        SEEN[usize::from(trap.by == bot.place)][class].fetch_add(1, Ordering::Relaxed);
        if trap.by != bot.place {
            CLEAR_SEEN[clear].fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A trap of the team at `at` went off under `victim`'s feet: its class when it had been seen.
    pub(crate) fn caught(bot: &Bot, at: Vec3, placer: bool, feet: Vec3) {
        match bot.features.traps.near {
            Some((trap, class, clear)) if trap.distance_xz(at) < 1.0 => {
                CAUGHT[usize::from(placer)][class].fetch_add(1, Ordering::Relaxed);
                if !placer {
                    CLEAR_CAUGHT[clear].fetch_add(1, Ordering::Relaxed);
                    let deviation = bot.routing.route.as_ref().map_or(5, |(route, _)| {
                        let mut route = route.clone();
                        bin(route.progress(feet).1, [0.2, 0.4, 0.7, 1.2])
                    });
                    DEVIATION[deviation].fetch_add(1, Ordering::Relaxed);
                }
            }
            _ => {
                UNSEEN.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub(crate) fn line() -> String {
        let row6 = |counts: &[AtomicU64; 6]| {
            counts.iter().map(|c| c.load(Ordering::Relaxed).to_string()).collect::<Vec<_>>().join(",")
        };
        let row = |counts: &[AtomicU64; CLASSES]| {
            counts
                .iter()
                .map(|c| c.load(Ordering::Relaxed).to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            "classes [route none/clear/over x field-has-trap no/yes x goal-in-disc no/yes]; mates seen [{}] caught [{}]; placer seen [{}] caught [{}]; caught unseen {}; mates' route clearance (<0.8,<1.0,<1.3,<2.0,more,no route) seen [{}] caught [{}]; body off its route at the catch (<0.2,<0.4,<0.7,<1.2,more,no route) [{}]",
            row(&SEEN[0]),
            row(&CAUGHT[0]),
            row(&SEEN[1]),
            row(&CAUGHT[1]),
            UNSEEN.load(Ordering::Relaxed),
            row6(&CLEAR_SEEN),
            row6(&CLEAR_CAUGHT),
            row6(&DEVIATION)
        )
    }
}

/// The bench's counts of what the habit's thinks came to (the places it was refused at, the chance missed, a jump
/// ahead, no spot, a spot planned), for the `trap habit` line.
#[cfg(test)]
pub(crate) mod gates {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::Refusal;

    pub(crate) const THINKS: usize = 0;
    pub(crate) const CHANCE: usize = 1;
    pub(crate) const JUMP: usize = 2;
    pub(crate) const NO_SPOT: usize = 3;
    pub(crate) const PLANNED: usize = 4;
    const FIRST_REFUSAL: usize = 5;
    /// The names of the counts, in order.
    pub(crate) const R_FLOOR: usize = 13;
    pub(crate) const R_SPAWN: usize = 14;
    pub(crate) const R_OWN: usize = 15;
    pub(crate) const R_ROUTE: usize = 16;
    pub(crate) const R_BODY: usize = 17;
    pub(crate) const R_FRIEND: usize = 18;
    pub(crate) const R_SCORE: usize = 19;
    /// No look of the body's pose reaches the floor far enough from the feet (`press_landing_m`).
    pub(crate) const NO_LOOK: usize = 20;
    const NAMES: [&str; 22] = [
        "thinks", "chance", "jump", "no_spot", "planned", "play", "carrying", "health", "enemy", "hit", "reloading",
        "team_cap", "other", "cand_floor", "cand_spawn", "cand_own", "cand_route", "cand_body", "cand_friend",
        "cand_score", "no_look", "press_wait",
    ];

    static COUNTS: [AtomicU64; 22] = [const { AtomicU64::new(0) }; 22];

    pub(crate) fn of(refusal: Refusal) -> usize {
        FIRST_REFUSAL
            + match refusal {
                Refusal::Play(_) => 0,
                Refusal::Carrying => 1,
                Refusal::Health => 2,
                Refusal::Enemy => 3,
                Refusal::Hit => 4,
                Refusal::Reloading => 5,
                Refusal::TeamCap => 6,
                _ => 7,
            }
    }

    pub(crate) fn count(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn line() -> String {
        NAMES
            .iter()
            .zip(&COUNTS)
            .map(|(name, count)| format!("{name} {}", count.load(Ordering::Relaxed)))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// [keep_off] Bench counts (`tests::tallies::route`): the route searches made with `traps.keep_off` on, and the routes refused for
/// an own trap ([`own_trap_route`], #2081: the narrow fallback search is gone).
#[cfg(test)]
pub(crate) mod keep_off_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(crate) const SEARCHES: usize = 0;
    pub(crate) const REFUSED: usize = 1;

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(crate) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}
