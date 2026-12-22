//! The forecast press of a route jump ([`PressFlyer`]): the plan made by the body model, its walk-in, its rests and taps, and the
//! press followed after it ([`Motor::cast_tick`]).

use mapdata::Vec3;
use mapdata::grid::STANDING_JUMP_M;

use super::super::body::{Estimate, LinkLearned, PressOutcome, WalkIn, is_up};
use super::super::kin::{TICK_S, wrap, yaw_of};
use super::super::press_plan::{Ask, CastGait, Choice, MIN_RUN, Plan, same_body};
use super::{Footing, Motor, Pose};
use super::counters::{press_casts, takeoff_rests};
use super::jump_ahead::{Lining, let_go_travel_m};
use super::press::{JUMP_TRIES, JumpTry};
use crate::v026g::drive::key;

/// [press forecast] What the motor asks of the body model at a route jump: the caller builds it each tick (`drive/jumps.rs`: the
/// reckoned body, the grid's client walker, the match's forecast of the poll, `body::PressToken`).
///
/// A gap or rim link walked at the cap (`Leap::Gap`) and the plain ledge pressed from a stand are pressed when the body model's
/// forecast of the press lands (`body::press_forecast`, the reckoning's own steps of the client's walk and flight; design
/// `DESIGN-press-by-prediction` §2-§3): the line moved to the middle of the stored side window, locked facing its way, the ticks
/// before the take-off flown one a poll, the middle of the longest run of landing ticks pressed; with no landing tick the body
/// stops and asks from its rest (the slow press, 0-5 steps), and a try is spent when that finds none. The motor's own press gates
/// (the flown window, the lead, the walk-up from a rest box) are not asked then; they press when no flyer is ready. Each try
/// writes one nav line (`Motor::take_cast_line`): every plan's candidates and verdicts, the press or the reason none was made,
/// and 2.5 s after a press where the body is against the forecast's rest.
pub(crate) trait PressFlyer {
    /// Whether it can forecast at all (a reckoned body, a grid with the client's walker): with none the motor presses as before.
    fn ready(&self) -> bool;
    /// Whether this poll's shared forecast token is currently free without consuming it.
    fn has_token(&self) -> bool {
        true
    }
    /// The body as reckoned before this tick's decision.
    fn body(&self) -> Option<Estimate>;
    /// `keys` held with no turn for `ticks` ticks from `from` (`body::press_chain`), `from` first; none when the poll's forecast
    /// is taken.
    fn chain(&mut self, from: &Estimate, keys: u32, ticks: u32) -> Option<Vec<Estimate>>;
    /// The press `plan` from `from` (`body::press_forecast`); none when the poll's forecast is taken.
    fn fly(&mut self, from: &Estimate, plan: &super::super::body::PressPlan) -> Option<PressOutcome>;
    /// [take-off rest] `keys` held with no turn for `held` ticks from `from`, then none until the body is at rest
    /// (`body::press_tap`): the rest; none when the poll's forecast is taken.
    fn tap(&mut self, from: &Estimate, keys: u32, held: u32) -> Option<Estimate>;
    /// What the match learned of the link from `take_off` to `landing` at the walk cap `cap` m/s (`body::PressLearned`).
    fn learned(&self, take_off: Vec3, landing: Vec3, cap: f32) -> LinkLearned;
    /// Learns of it.
    fn learn(&mut self, take_off: Vec3, landing: Vec3, cap: f32, learn: &mut dyn FnMut(&mut LinkLearned));
}

/// [press forecast] What a forecast press does with this tick's keys ([`Motor::cast_tick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CastKeys {
    /// Not on the jump's line: walked to it as before (the run-up point, the route).
    Approach,
    /// On the line, not locked: walked along it, turning to its way; a sprint pass's walk-in sprints ([`CastGait`]).
    Line(CastGait),
    /// Locked on a plan: its gait's keys alone (forward, or forward and the sprint), no turn (the chain's own keys).
    Walk(CastGait),
    /// The plan's press: its gait's keys and jump, no turn.
    Press(CastGait),
    /// No key, turning to the line's way: coming to rest (the bail-out, design §3.4).
    Stand,
    /// No key and no turn: at rest, facing the way, while its rest is asked (the ask's chain starts from this very body).
    Hold,
    /// [take-off rest] These move keys and no turn: a tap from rest toward the link's take-off rest ([`CastState::Placing`]).
    Tap(u32),
}

/// [press forecast] Why a forecast press did not press ([`Motor::cast_tick`]), for the nav line and the counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CastWhy {
    /// No run of [`MIN_RUN`] landing ticks in the moving pass: `flown` flights, `unflown` candidates passed unflown, `longest` the
    /// longest run of landing ticks.
    NoTickLands { flown: u32, unflown: u32, longest: u32 },
    /// At the bail-out point with flights still to fly.
    NotFlownInTime,
    /// The body was not where the plan's chain put it (a world's fix, a push, a hit, another module's keys).
    Moved,
    /// No run of [`MIN_RUN`] landing steps from this rest: `flown` flights, `longest` the longest run.
    NoPressFromRest { flown: u32, longest: u32 },
    /// At rest where the rest was asked already.
    RestAgain,
    /// [take-off rest] The taps did not bring the body onto the stored press's own rest: not asked off it (the stored press is
    /// that rest's alone).
    OffStoredRest,
    /// No press [`PLAN_DEADLINE_S`] after the body last reached the lock (or was last pushed off the plan's chain).
    Deadline,
}

impl CastWhy {
    /// For the nav line.
    fn text(self) -> String {
        match self {
            CastWhy::NoTickLands { flown, unflown, longest } => {
                format!("no run of {MIN_RUN} landing ticks (longest {longest}; {flown} flown, {unflown} not flown in time)")
            }
            CastWhy::NotFlownInTime => "not flown in time".to_owned(),
            CastWhy::Moved => "body moved (fix / push)".to_owned(),
            CastWhy::NoPressFromRest { flown, longest } => format!("no press from rest (longest run {longest}; {flown} flown)"),
            CastWhy::RestAgain => "at a rest asked before".to_owned(),
            CastWhy::OffStoredRest => "not on the stored press's rest after the taps".to_owned(),
            CastWhy::Deadline => format!("no press {PLAN_DEADLINE_S} s after the lock"),
        }
    }
}

/// [press forecast] Where a forecast press of the route jump under way is ([`Motor::cast_tick`]).
#[derive(Clone, Debug)]
pub(super) enum CastState {
    /// Walking in, no plan.
    Approach,
    /// A plan live: a moving pass's, or a rest's whose walk-up started.
    Planned(Plan),
    /// No press from the moving pass: no key until the body is at rest.
    Stopping,
    /// [take-off rest] At rest off a take-off rest ([`CastLink::rest_at`]): `keys` held up to the motor's tick `until`, then
    /// no key to the next rest ([`Self::Stopping`]), which is asked or tapped again.
    Placing { keys: u32, until: u32 },
    /// [take-off rest] At rest off the take-off rest: a tap's length forecast, one a poll ([`Sizing`]).
    Sizing(Sizing),
    /// At rest: its steps flown ([`Ask::Rest`]), no key meanwhile; `seen_at` records `pose.seen_at` so a world-fix
    /// snap is distinguished from a genuinely creeping floor.
    Asking { plan: Plan, seen_at: u32 },
    /// [S108] At "rest" on a floor the client's walker slides the body along with no key and no speed (the level_05 gap at
    /// (11.6, 7.2, 29.9): 0.0037 m a step, the exe's own tick on the game's objects as the stand-in): the body never holds still
    /// for the ask's flights, so it is asked from the end of a hold of no key, chained ([`Creep`]).
    Creeping(Creep),
}

/// [press forecast, S108] The ask of a rest that creeps: the hold chained, then the walk-up from its end asked while the body
/// holds along it, and the walk-up started on the hold's last tick, where the plan's chain starts.
#[derive(Clone, Debug)]
pub(super) enum Creep {
    /// The hold to chain (the next forecast the poll gives).
    Seen,
    /// The hold chained; the walk-up from its end to chain.
    Held(Hold),
    /// The walk-up from the hold's end asked: its steps flown while the body holds.
    Asking(Hold, Plan),
}

/// [press forecast, S108] A hold of no key chained from the motor's tick `lock`: the body tick by tick ([`PressFlyer::chain`]).
#[derive(Clone, Debug)]
pub(super) struct Hold {
    lock: u32,
    path: Vec<Estimate>,
}

impl Hold {
    /// Whether the body as reckoned on the motor's tick `now` is where the hold has it ([`same_body`]); none past its end.
    fn follows(&self, body: &Estimate, now: u32) -> bool {
        now.checked_sub(self.lock).and_then(|k| self.path.get(k as usize)).is_some_and(|expected| same_body(body, expected))
    }

    /// The motor's tick of the hold's last body: the walk-up's tick 0.
    fn end_tick(&self) -> u32 {
        self.lock + self.path.len() as u32 - 1
    }

    fn end(&self) -> &Estimate {
        self.path.last().expect("a chain has its first body")
    }
}

/// [press forecast, S108] The ticks a creeping rest's hold lasts: one forecast for the walk-up's chain and one for each of its
/// steps ([`super::press_plan::REST_STEPS_MAX`] + 1, flown in order), with as many ticks again for polls whose forecast another
/// bot takes: 14 ticks, 0.7 s, within the try's [`PLAN_DEADLINE_S`].
const CREEP_HOLD_TICKS: u32 = 2 * (super::super::press_plan::REST_STEPS_MAX + 2);

/// [take-off rest] Where a rest is asked from against its link's take-off rest ([`CastLink::rest_place`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RestPlace {
    /// The link has none, or the try's first rest: asked where the body came to rest, as before.
    Unplaced,
    /// Within [`TAKEOFF_REST_WINDOW_M`] of it along the line and [`TAKEOFF_SIDE_M`] of the line.
    OnTakeOff,
    /// Off it: no tap brought it nearer, or the try's taps are spent.
    Off,
}

/// [take-off rest] What a rest needs before its ask ([`takeoff_need`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum TakeOffNeed {
    /// Asked here.
    Ask(RestPlace),
    /// Moved by a tap of `keys` (one move key) toward the take-off rest `at`, its length sized first ([`Sizing`]).
    Move { keys: u32, at: f32 },
}

/// [take-off rest] The rest at `feet` against the take-off rest `at` (m before the take-off; none: the link has no more): asked
/// where it is when it is on it, when there is none, or after [`TAKEOFF_TAPS_MAX`] taps; else moved by a tap: a side key onto
/// the line first (the walk-up is flown along it), then forward or back along it.
fn takeoff_need(link: &CastLink, feet: Vec3, taps: u32, at: Option<f32>) -> TakeOffNeed {
    let Some(at) = at else {
        return TakeOffNeed::Ask(RestPlace::Unplaced);
    };
    match link.rest_place(feet, Some(at)) {
        RestPlace::OnTakeOff => return TakeOffNeed::Ask(RestPlace::OnTakeOff),
        _ if taps >= TAKEOFF_TAPS_MAX => return TakeOffNeed::Ask(RestPlace::Off),
        _ => {}
    }
    let side = link.side_of(feet);
    let keys = if side.abs() > TAKEOFF_SIDE_M {
        if side > 0.0 { key::RIGHT } else { key::LEFT }
    } else if link.before(feet) > at {
        key::FORWARD
    } else {
        key::BACK
    };
    TakeOffNeed::Move { keys, at }
}

/// [take-off rest] A tap's length sized by the reckoning's own forecast ([`PressFlyer::tap`]: `keys` held `held` ticks from the
/// rest, then let go to its next rest), one length a poll from 1 tick up: the client's walker carries the body on after the key
/// goes farther than [`let_go_travel_m`] says (the rev-75 Vector Laboratory climb on the port: a 5-tick tap the formula put
/// 0.48 m on went 0.87 m), so the length is the forecast's. `best`: the length so far whose rest is nearest the take-off rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sizing {
    keys: u32,
    /// The take-off rest it sizes for, m before the take-off.
    at: f32,
    /// Feet position when sizing began: a world-fix shift off this resets sizing to `Stopping`.
    from: Vec3,
    held: u32,
    best: Option<(u32, Vec3)>,
}

/// [take-off rest] What a length's forecast rest says ([`Sizing::step`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum SizeStep {
    /// A longer tap to forecast next.
    Longer(Sizing),
    /// The tap: held this many ticks, its forecast rest `to`.
    Tap { held: u32, to: Vec3 },
    /// No length brings the rest nearer: the nearest forecast, `held` ticks and its rest.
    None { held: u32, to: Vec3 },
}

impl Sizing {
    pub(super) fn new(keys: u32, at: f32, from: Vec3) -> Self {
        Self { keys, at, from, held: 1, best: None }
    }

    /// The rest `rest` of this length, from the rest `feet`: a longer length is forecast while the rests come nearer and none has
    /// passed the take-off rest (a longer tap goes farther), up to [`TAKEOFF_TAP_TICKS_MAX`]; then the nearest, if nearer than
    /// `feet`.
    fn step(self, link: &CastLink, feet: Vec3, rest: Vec3) -> SizeStep {
        let off = |p: Vec3| link.takeoff_off(self.keys, p, self.at);
        let worse = self.best.is_some_and(|(_, best)| off(rest).abs() > off(best).abs());
        let best = match self.best {
            Some(best) if worse => best,
            _ => (self.held, rest),
        };
        let passed = off(rest) == 0.0 || off(rest).signum() != off(feet).signum();
        if !passed && !worse && self.held < TAKEOFF_TAP_TICKS_MAX {
            return SizeStep::Longer(Self { held: self.held + 1, best: Some(best), ..self });
        }
        if off(best.1).abs() < off(feet).abs() { SizeStep::Tap { held: best.0, to: best.1 } } else { SizeStep::None { held: best.0, to: best.1 } }
    }
}

/// [take-off rest] A try's first rest, asked where the body came to it: counted as on the take-off rest when it is on the first.
fn first_ask(link: &CastLink, feet: Vec3) -> TakeOffNeed {
    TakeOffNeed::Ask(match link.rest_place(feet, link.rest_at(1)) {
        RestPlace::OnTakeOff => RestPlace::OnTakeOff,
        RestPlace::Off | RestPlace::Unplaced => RestPlace::Unplaced,
    })
}

/// [take-off rest] A move key's name for the nav line.
fn key_name(keys: u32) -> &'static str {
    match keys {
        key::FORWARD => "forward",
        key::BACK => "back",
        key::LEFT => "left",
        key::RIGHT => "right",
        _ => "keys",
    }
}

/// [press forecast, S108] Whether the body left `expected` (the ask's first body) by creeping: no key held, no speed and the same
/// yaw on both, on the ground; only the feet moved.
fn creeps(now: &Estimate, expected: &Estimate) -> bool {
    let still = |body: &Estimate| {
        body.velocity[0].hypot(body.velocity[1]) <= super::super::press_plan::SAME_VELOCITY_MS && body.keys == 0 && !body.in_jump()
    };
    still(now) && still(expected) && wrap(now.yaw - expected.yaw).abs() <= super::super::press_plan::SAME_YAW_RAD
}

/// [press forecast] The forecast press of one link: its try, since when the body is at it, its state, and the rests asked.
#[derive(Clone, Debug)]
pub(super) struct PressCast {
    pub(super) take_off: Vec3,
    pub(super) landing: Vec3,
    /// The try it is at ([`JumpTry::tries`]); a new try starts it again.
    tries: u32,
    /// The motor's tick the body last reached the lock in this try, or was last pushed off the plan's chain
    /// ([`PLAN_DEADLINE_S`]); none while it is out of the lock.
    since: Option<u32>,
    /// [press forecast] Consecutive ticks at the lock denied the poll's shared `PressToken` since the last forecast or
    /// deadline reset (capped at [`MAX_STARVE_GRACE_TICKS`]).
    starved_ticks: u32,
    pub(super) state: CastState,
    /// The moving pass's last reason for no press, for the line of the try spent after it.
    why: Option<CastWhy>,
    /// The rests asked at this link (a rest asked is not asked again: [`CastWhy::RestAgain`]).
    rests: Vec<Vec3>,
    /// [take-off rest] This try's taps toward the take-off rest ([`TAKEOFF_TAPS_MAX`]).
    taps: u32,
    /// [take-off rest] This try's rests asked: the first where the body came to rest, a later one on the take-off rest.
    pub(super) asks: u32,
    /// This try's plans so far, for its nav line ([`Self::note`]).
    pub(super) notes: String,
}

impl PressCast {
    /// The longest a try's notes grow, chars; past it the rest is cut ([`Self::note`]).
    const NOTES_MAX: usize = 900;

    fn reset_since(&mut self, since: Option<u32>) {
        self.since = since;
        self.starved_ticks = 0;
    }

    /// [press forecast] Credits one tick of `PressToken` starvation so `PLAN_DEADLINE_S` does not burn down while
    /// another bot holds the poll's single token, bounded by [`MAX_STARVE_GRACE_TICKS`].
    fn note_starved(&mut self, clock: u32) {
        if let Some(since) = self.since.as_mut()
            && self.starved_ticks < MAX_STARVE_GRACE_TICKS
            && since.wrapping_sub(clock) != 1
        {
            *since = since.wrapping_add(1);
            self.starved_ticks += 1;
        }
    }

    /// A plan's word for this try's line.
    fn note(&mut self, text: &str) {
        if self.notes.len() >= Self::NOTES_MAX {
            if !self.notes.ends_with(" ...") {
                self.notes.push_str(" ...");
            }
            return;
        }
        if !self.notes.is_empty() {
            self.notes.push_str("; ");
        }
        self.notes.push_str(text);
    }
}

/// [press forecast] A forecast press made, followed for its nav line until [`CAST_WATCH_S`] after it ([`Motor::cast_watch_tick`]).
#[derive(Clone, Debug)]
pub(super) struct CastWatch {
    /// The motor's tick of the press.
    pub(super) at: u32,
    pub(super) take_off: Vec3,
    pub(super) landing: Vec3,
    /// Where the forecast had the body rest.
    pub(super) forecast: Option<Vec3>,
    /// A press from rest: its rest's lead (m before the take-off), learned for the link once the press gets up.
    pub(super) rest_lead: Option<f32>,
    /// The walk cap the link is learned at.
    pub(super) cap: f32,
    /// The press's part of the line.
    pub(super) text: String,
    /// In its flight, or held for a world after the reckoning brought the body down off the landing.
    pub(super) phase: WatchPhase,
}

/// [press forecast] Where a forecast press's watch is ([`Motor::cast_watch_tick`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum WatchPhase {
    /// From the press until the reckoned body is down on the ground.
    Flying,
    /// The reckoned body came down off the landing (not [`is_up`]) at `at` (ms, the reckoning's time; `tick` the motor's) at
    /// `feet`: the forecast flew this press to the landing and the reckoning disagrees, and only a world shows which is right
    /// (the suite's S235/2: the walk-in press landed at the forecast's rest, the reckoned flight, started 0.1 m off it, stopped at
    /// the top's face and fell; the landing brake then pushed the landed body back off). Held until a world at or after `at`
    /// ([`Pose::seen_at`]), at most [`HOLD_MOST_S`].
    Held { at: u32, tick: u32, feet: Vec3 },
}

/// What the watch makes of a walk tick ([`Motor::press_flight`], [`Motor::press_hold`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum WatchNow {
    /// No forecast press in its flight or held.
    #[default]
    Off,
    /// In its flight.
    Flight,
    /// Held for a world ([`WatchPhase::Held`]).
    Hold,
}

/// [press forecast] The longest a forecast press's body is held for a world ([`WatchPhase::Held`]), s: two of the PvB server's world
/// periods while bots play (`v026g::DEFAULT_PVB_WORLD_MS`), so a world missed or late does not hold it longer.
const HOLD_MOST_S: f32 = 2.0 * crate::v026g::DEFAULT_PVB_WORLD_MS as f32 / 1000.0;

/// [press forecast] A press is judged by its landing: up on the link's landing on the ground ([`is_up`]), or not up this long after
/// it, s: past the flight's landing step (19 steps at most) and the stay steps (7) the forecast played (1.3 s), and a world's fix
/// after them (the reckoned body is the motor's only view of the body: the map 91 test's worlds come every 1 s, 0.3 s late).
const CAST_WATCH_S: f32 = 2.5;
/// [press forecast] A learned rest's lead within this of a rest that did not get up is dropped, m.
const SAME_LEAD_M: f32 = 0.1;
/// [press forecast] A body farther than this from the forecast's rest, flat, m, is counted ([`press_casts::Slot::OffForecast`]).
const CAST_OFF_M: f32 = 0.1;

/// [press forecast] What a cast's tick goes by ([`Motor::cast_tick`]): the link, the body, whether it is at the bail-out point, and
/// whether this tick's forecast asks without the poll's `PressToken`.
#[derive(Clone, Copy)]
struct CastTick<'a> {
    link: &'a CastLink,
    body: &'a Estimate,
    bail: bool,
    token_free: bool,
}

/// [press forecast] A forecast press's link as this tick sees it ([`Motor::cast_tick`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct CastLink {
    pub(super) take_off: Vec3,
    pub(super) landing: Vec3,
    /// The press's line: its origin (the stored side window's middle) and way.
    pub(super) line_from: Vec3,
    pub(super) way: [f32; 2],
    /// The press zone, m before the take-off along the line: (near, far).
    pub(super) zone: (f32, f32),
    /// The lock is from this far before the take-off on ([`LOCK_TICKS`] at the cap before the zone).
    pub(super) lock_from: f32,
    /// The walk cap, m/s.
    pub(super) cap: f32,
    /// [sprint pass] The walk-in's keys ([`CastLink::pass`]).
    pub(super) gait: CastGait,
    /// [sprint pass] The walk-in's speed, m/s: the walk cap, or the sprint at it.
    pub(super) pace: f32,
    /// On the line's band ([`LINED_SIDE_M`]) and not under the take-off's floor.
    pub(super) on_line: bool,
    /// How far the feet are off the press's line to either side, m.
    pub(super) side: f32,
    /// The feet within [`FLOWN_RUN_UP_HEIGHT_M`] of the take-off's height.
    pub(super) level: bool,
    /// The last press still in the air ([`CARRY_S`]).
    pub(super) in_the_air: bool,
    /// The client's jump would go now: legs, the bar, not carrying a jump, the last press landed.
    pub(super) may_press: bool,
    /// What the keys do after the landing step: let go where the landing is held ([`Ahead::let_go`]).
    pub(super) after: super::super::body::AfterLanding,
    /// [take-off rest] The link's stored press from rest, its rest and walk-up ([`StoredRest`]): a try's rest that found no press
    /// is brought onto that rest and asked for that press alone ([`Self::rest_at`]); none for a link whose stored press is not
    /// made from rest (flown at the walk cap, a sprint, a ledge).
    pub(super) takeoff: Option<StoredRest>,
}

/// [take-off rest] A link's stored press from rest ([`CastLink::takeoff`]): the builder's slow press (`jump::Kind::Slow(steps)`,
/// [`WalkPress::Slow`]): the body at rest `lead` m before the take-off along the press's line (the press's own lead plus its
/// walk-up's length, `blend_steps_m`), forward held `steps` ticks, pressed on the next, let go at the landing. Only that press is
/// made from that rest, and only when the forecast lands it with its neighbours ([`super::press_plan::Plan::stored`]). The
/// 96-match bench of 2026-11-29: a take-off rest asked for any press (a second rest, a learned one, one for presses flown at the
/// cap, a standing press without a run) pressed where the forecast had refused, and the route jumps failed 99 -> 148.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StoredRest {
    pub(super) lead: f32,
    pub(super) steps: u32,
}

impl CastLink {
    /// How far `p` is before the take-off along the line, m.
    fn before(&self, p: Vec3) -> f32 {
        -((p.x - self.line_from.x) * self.way[0] + (p.z - self.line_from.z) * self.way[1])
    }

    /// The press of a candidate of a plan walked with `gait`: its keys, pressed on its tick.
    fn press(&self, gait: CastGait) -> super::super::body::PressPlan {
        let after = match self.after {
            super::super::body::AfterLanding::Held { .. } if gait != CastGait::Sprint => super::super::body::AfterLanding::Hold,
            after => after,
        };
        super::super::body::PressPlan { walk: gait.keys(), press_in: 0, take_off: self.take_off, landing: self.landing, after }
    }

    /// [sprint pass] The walk-in's gait, its press zone and its pace for a link rising `rise` m: a sprint where the rise is over the
    /// client's standing jump ([`STANDING_JUMP_M`], 0.998, PROVEN) or the gap is wide (`wide_gap`: horizontal span at least
    /// [`WIDE_GAP_SPRINT_M`] and not a steep drop), the body may sprint (`may_sprint`: the client's sprint, its run-up clear)
    /// and no sprint walk-in found a run here this match (`learned`). A sprint is pressed in `sprint_zone`; a walk in `walk_zone`.
    pub(super) fn pass(
        rise: f32,
        wide_gap: bool,
        may_sprint: bool,
        learned: LinkLearned,
        walk_zone: (f32, f32),
        sprint_zone: (f32, f32),
        cap: f32,
    ) -> (CastGait, (f32, f32), f32) {
        if (rise > STANDING_JUMP_M || wide_gap) && may_sprint && learned.sprint_in != WalkIn::NoRun {
            (CastGait::Sprint, sprint_zone, mapdata::controller::jump::Flight { cap, dy: 0.0 }.sprint_ms())
        } else {
            (CastGait::Walk, walk_zone, cap)
        }
    }

    /// [take-off rest] The rest the try's ask after its `asks`-th is brought to: the stored press's after the first ask; none
    /// past it (a refusal there spends the try), nor for a link with none.
    fn rest_at(&self, asks: u32) -> Option<f32> {
        match (self.takeoff, asks) {
            (Some(stored), 1) => Some(stored.lead),
            _ => None,
        }
    }

    /// [take-off rest] A rest plan of a try's ask after its `asks`-th: from the second on (the one on the stored press's rest), the
    /// stored press alone ([`Plan::stored`]); the first as it was.
    /// [Slow(5)] The ticks a rest's ask chains: [`super::press_plan::REST_STEPS_MAX`], and one more for a stored walk-up of that many
    /// steps (its late neighbour, [`super::press_plan::STORED_EXTRA_STEPS`]).
    fn rest_ticks(&self, asks: u32) -> u32 {
        let stored = self.takeoff.filter(|_| asks >= 1).map(|stored| stored.steps);
        super::super::press_plan::REST_STEPS_MAX
            + if stored == Some(super::super::press_plan::REST_STEPS_MAX) { super::super::press_plan::STORED_EXTRA_STEPS } else { 0 }
    }

    fn stored_plan(&self, plan: Plan, asks: u32) -> Plan {
        match self.takeoff.filter(|_| asks >= 1) {
            Some(stored) => plan.stored(stored.steps),
            None => plan,
        }
    }

    /// [take-off rest] Where the feet `p` are against the take-off rest `at` ([`Self::rest_at`]).
    fn rest_place(&self, p: Vec3, at: Option<f32>) -> RestPlace {
        match at {
            None => RestPlace::Unplaced,
            Some(at) if (self.before(p) - at).abs() <= TAKEOFF_REST_WINDOW_M && self.side_of(p).abs() <= TAKEOFF_SIDE_M => {
                RestPlace::OnTakeOff
            }
            Some(_) => RestPlace::Off,
        }
    }

    /// [take-off rest] How far `p` is off the take-off rest on the axis a tap of `keys` moves it on, signed: to the left of the
    /// line for a side key, before the rest along it for forward or back.
    fn takeoff_off(&self, keys: u32, p: Vec3, at: f32) -> f32 {
        if keys & (key::LEFT | key::RIGHT) != 0 { self.side_of(p) } else { self.before(p) - at }
    }

    /// [take-off rest] How far `p` is to the left of the press's line (facing its way), m; negative to the right.
    fn side_of(&self, p: Vec3) -> f32 {
        let left = super::super::kin::to_world([0.0, 1.0], yaw_of(self.way));
        (p.x - self.line_from.x) * left[0] + (p.z - self.line_from.z) * left[1]
    }

    /// The ticks a moving chain from `before` m out plays: to the zone's near end at the pass's pace, and the 6-step blend's more for
    /// a body still speeding up, at most [`CHAIN_TICKS_MAX`].
    fn chain_ticks(&self, before: f32) -> u32 {
        let ticks = ((before - self.zone.0).max(0.0) / (self.pace * TICK_S).max(1e-3)).ceil() as u32;
        (ticks + LOCK_TICKS).min(CHAIN_TICKS_MAX)
    }
}

/// [press forecast] The ticks of travel at the pass's pace before the press zone at which the body locks on the line (design §3.2).
pub(super) const LOCK_TICKS: u32 = 6;

/// [press forecast] Vertical rise, m, above which no rim or jump link can land (above [`mapdata::grid::RIM_REACH_M`] = 2.20 m):
/// a rest ask with `NoLanding { longest: 0 }` exhausts tries on try 1 instead of burning all [`JUMP_TRIES`] tries.
pub(super) const IMPOSSIBLE_RISE_M: f32 = 2.25;
const _: () = assert!(IMPOSSIBLE_RISE_M > mapdata::grid::RIM_REACH_M);

/// [press forecast] Facing the line's way within this, rad, the body locks and turns no more (the plan's chain has no turn).
const LOCK_YAW_RAD: f32 = 0.01;
/// [press forecast] Within this of the press's line to either side, m, the body locks; farther off it the walk steers onto it.
pub(super) const LOCK_SIDE_M: f32 = 0.03;

/// [press forecast] The most ticks a moving plan's chain plays.
const CHAIN_TICKS_MAX: u32 = 24;
/// [press forecast] A plan not pressed this long after the body first reached the lock spends the try, s (design §3.4 step 5).
const PLAN_DEADLINE_S: f32 = 2.0;
/// [press forecast] Most ticks of `PressToken` starvation credited to [`PLAN_DEADLINE_S`] (40 ticks = 2.0 s at 50 ms/tick),
/// keeping the total hard deadline bounded at `PLAN_DEADLINE_S + 2.0 s`.
const MAX_STARVE_GRACE_TICKS: u32 = 40;
/// [press forecast] A rest within this of one asked, m, is that rest again.
const SAME_REST_M: f32 = 0.05;
/// [take-off rest] A rest within this of the stored press's rest along the line, m, is on it. The rev-75 local test of
/// 2026-11-28 (rig_real_v3 on the game's own collision capture, exe = port on 74 of 75 presses): the standing presses that land
/// lie within 0-0.2 m before the take-off.
const TAKEOFF_REST_WINDOW_M: f32 = 0.1;
/// [take-off rest] … and within this of the line to a side, m (the exe's presses are flown on the line; the rev-75 rest 0.46 m
/// beside Vector Laboratory's 1.12 m ledge flew `SLLSLL`).
const TAKEOFF_SIDE_M: f32 = 0.1;
/// [take-off rest] The most taps a try makes to bring its rest there; then it is asked where it is.
const TAKEOFF_TAPS_MAX: u32 = 4;
/// [take-off rest] The most ticks a tap holds its key: the longest length [`Sizing`] forecasts.
const TAKEOFF_TAP_TICKS_MAX: u32 = 6;

impl Motor {
    /// [take-off rest] Whether the press forecast holds the body at a route jump's take-off on purpose: coming to rest, brought onto
    /// the stored press's rest, or asked there (no key, or a tap's, for up to [`PLAN_DEADLINE_S`] a rest). A held-body watch
    /// counts this as the jump's approach, as [`Self::lining_up`] and [`Self::on_jump_line`].
    pub(crate) fn at_takeoff_rest(&self) -> bool {
        self.forecast.cast.as_ref().is_some_and(|cast| {
            matches!(
                cast.state,
                CastState::Stopping | CastState::Placing { .. } | CastState::Sizing(_) | CastState::Asking { .. } | CastState::Creeping(_)
            )
        })
    }

    /// Tests: forecast cast holding at a take-off rest ([`Self::at_takeoff_rest`]).
    #[cfg(test)]
    pub(crate) fn test_at_takeoff_rest(&mut self) {
        self.forecast.cast = Some(PressCast {
            take_off: Vec3::ZERO,
            landing: Vec3::new(1.0, 1.0, 0.0),
            tries: 0,
            since: None,
            starved_ticks: 0,
            state: CastState::Stopping,
            why: None,
            rests: Vec::new(),
            taps: 0,
            asks: 0,
            notes: String::new(),
        });
    }

    /// [press forecast] Tests: a forecast press in its flight ([`Self::press_flight`]).
    #[cfg(test)]
    pub(crate) fn test_press_flight(&mut self) {
        self.forecast.watch_now = WatchNow::Flight;
    }

    /// [take-off rest] Tests: forecast placement tap active ([`Self::press_tapping`]).
    #[cfg(test)]
    pub(crate) fn test_press_tapping(&mut self, keys: u32) {
        self.forecast.cast_keys = Some(CastKeys::Tap(keys));
    }

    /// [sprint pass] This tick's keys are a forecast press's sprint walk-in (its line, its plan's chain or its press): the lining
    /// keeps the sprint ([`Self::lined_keys`]). The forecast presses gap and rim links alone, never a sprint link, so the lining
    /// was a walking jump's and the drive let the sprint go: the plan, flown with forward and the sprint, had the body off its
    /// chain on its first tick, every time (the combined checks of 2026-11-23: 55 sprint plans, none pressed).
    pub(super) fn keep_cast_sprint(&mut self) {
        #[cfg(test)]
        if self.decision.lining == Lining::Walk {
            press_casts::count(press_casts::Slot::SprintKept);
        }
        self.decision.lining = Lining::Sprint;
    }

    /// [press forecast] This tick of the forecast press of `link` ([`PressFlyer`], design §2-§3): its keys. The state is the
    /// link's ([`PressCast`]), started again at each try; `jump`'s tries are spent here when the forecast finds no press.
    pub(super) fn cast_tick(&mut self, jump: &mut JumpTry, link: &CastLink, pose: &Pose, flyer: &mut dyn PressFlyer) -> CastKeys {
        let Some(body) = flyer.body() else {
            return CastKeys::Approach;
        };
        let same_link = |cast: &PressCast| (cast.take_off - link.take_off).length() < 0.3 && (cast.landing - link.landing).length() < 0.3;
        let mut cast = match self.forecast.cast.take() {
            Some(cast) if same_link(&cast) => cast,
            _ => PressCast {
                take_off: link.take_off,
                landing: link.landing,
                tries: jump.tries,
                since: None,
                starved_ticks: 0,
                state: CastState::Approach,
                why: None,
                rests: Vec::new(),
                taps: 0,
                asks: 0,
                notes: String::new(),
            },
        };
        if cast.tries != jump.tries {
            cast.tries = jump.tries;
            cast.reset_since(None);
            cast.state = CastState::Approach;
            cast.why = None;
            cast.taps = 0;
            cast.asks = 0;
            cast.notes.clear();
        }
        let keys = self.cast_step(&mut cast, jump, link, pose, &body, flyer);
        self.forecast.cast = Some(cast);
        keys
    }

    /// [`Self::cast_tick`]'s transition: from the cast's state and this tick's body, its next state and the keys.
    fn cast_step(&mut self, cast: &mut PressCast, jump: &mut JumpTry, link: &CastLink, pose: &Pose, body: &Estimate, flyer: &mut dyn PressFlyer) -> CastKeys {
        if jump.back || link.in_the_air {
            cast.state = CastState::Approach;
            return if jump.back { CastKeys::Approach } else { CastKeys::Line(link.gait) };
        }
        let before = link.before(body.feet);
        let at_lock = link.on_line && link.level && before <= link.lock_from;
        // [try deadline] The deadline runs from the body's last arrival at the lock: a body put back out of it (pushed back by a
        // teammate at a crowded take-off, off the line's band or off its level) starts it again when it is back. batt-m3's spawn
        // exit: tries spent "no press 2 s after the lock" 2-4 m out while teammates held the body back, then the landing shut.
        if !at_lock && cast.since.is_some() {
            cast.reset_since(None);
            jump.hold = None;
            cast.note(&format!("deadline restarted: off the lock at {before:.2} m out (the lock from {:.2} m)", link.lock_from));
        }
        if at_lock && cast.since.is_none() {
            cast.reset_since(Some(self.decision.clock));
        }
        if cast.since.is_some_and(|since| self.since(since) > PLAN_DEADLINE_S) {
            self.cast_spend(cast, jump, link, body, CastWhy::Deadline);
            return CastKeys::Approach;
        }
        // Snapshot before this tick's own forecast calls so a second call after our own `chain`/`fly` is not
        // miscounted as cross-bot token starvation.
        let token_free = flyer.has_token();
        let speed = body.velocity[0].hypot(body.velocity[1]);
        // The body must come to rest short of the zone's near end from here on (design §3.4 step 1).
        let bail = before <= link.zone.0 + let_go_travel_m(speed) + speed * TICK_S;
        // [press forecast] What the match learned of the link (design §9.5): a walk-in with no run, or a rest that got up, skips
        // the walk-in; the body comes to rest at the learned rest, or at the bail-out, and asks from there. [sprint pass] A sprint
        // walk-in is skipped for neither: it is the human jump, and it is made only until one found no run here ([`CastLink::pass`]).
        let learned = flyer.learned(link.take_off, link.landing, link.cap);
        let skip_walk_in = link.gait == CastGait::Walk && (learned.walk_in == WalkIn::NoRun || learned.rest_lead.is_some());
        let line = CastKeys::Line(link.gait);
        let walk_in = match link.gait {
            CastGait::Walk => "walk-in",
            CastGait::Sprint => "sprint walk-in",
        };
        let state = std::mem::replace(&mut cast.state, CastState::Approach);
        let (state, keys) = match state {
            CastState::Approach if !link.on_line => (CastState::Approach, CastKeys::Approach),
            CastState::Approach if !at_lock || !link.may_press => (CastState::Approach, if at_lock && bail { CastKeys::Stand } else { line }),
            CastState::Approach if skip_walk_in => {
                let stop = learned.rest_lead.map_or(bail, |lead| before <= lead + let_go_travel_m(speed));
                if stop {
                    bench!(press_casts::count(press_casts::Slot::LearnedSkip));
                    cast.note(&format!(
                        "walk-in skipped ({}), stopping at {before:.2} m out",
                        learned.rest_lead.map_or(String::from("no run here this match"), |lead| format!("a rest at {lead:.2} m got up this match"))
                    ));
                    (CastState::Stopping, CastKeys::Stand)
                } else {
                    (CastState::Approach, line)
                }
            }
            CastState::Approach if link.side > LOCK_SIDE_M || wrap(yaw_of(link.way) - pose.yaw).abs() > LOCK_YAW_RAD => {
                if bail { (CastState::Stopping, CastKeys::Stand) } else { (CastState::Approach, line) }
            }
            CastState::Approach => match flyer.chain(body, link.gait.keys(), link.chain_ticks(before)) {
                None => {
                    if !token_free {
                        cast.note_starved(self.decision.clock);
                    }
                    if bail { (CastState::Stopping, CastKeys::Stand) } else { (CastState::Approach, line) }
                }
                Some(chain) => {
                    cast.starved_ticks = 0;
                    match Plan::new(self.decision.clock, Ask::Moving { zone: link.zone, gait: link.gait }, press_casts::chained_with(chain), |p| link.before(p)) {
                        Some(plan) => {
                            bench!(press_casts::count(press_casts::Slot::Planned));
                            #[cfg(test)]
                            if link.gait == CastGait::Sprint {
                                press_casts::count(press_casts::Slot::SprintPlanned);
                            }
                            self.cast_planned(cast, CastTick { link, body, bail, token_free }, plan, flyer)
                        }
                        None => {
                            bench!(press_casts::count(press_casts::Slot::NoZone));
                            cast.note(&format!("{walk_in}: no tick in the zone from {before:.2} m out at {speed:.2} m/s"));
                            if bail { (CastState::Stopping, CastKeys::Stand) } else { (CastState::Approach, line) }
                        }
                    }
                }
            },
            CastState::Planned(plan) => self.cast_planned(cast, CastTick { link, body, bail, token_free }, plan, flyer),
            // At rest: the stop blend's last step leaves no speed (a body still creeping would leave the chain's first place).
            CastState::Stopping if speed > super::super::press_plan::SAME_VELOCITY_MS => (CastState::Stopping, CastKeys::Stand),
            // At rest: turned to the way first, so the walk-up goes along the line (the ask flies the body as it faces).
            CastState::Stopping if wrap(yaw_of(link.way) - pose.yaw).abs() > LOCK_YAW_RAD => (CastState::Stopping, CastKeys::Stand),
            // [take-off rest] The try's first rest is asked where the body came to it, as before; a later one (the first found no
            // press, [`Self::rest_found_none`]) is tapped onto the link's take-off rest first, and asked there.
            CastState::Stopping => match if cast.asks == 0 { first_ask(link, body.feet) } else { takeoff_need(link, body.feet, cast.taps, link.rest_at(cast.asks)) } {
                TakeOffNeed::Ask(_) if cast.rests.iter().any(|rest| rest.distance_xz(body.feet) < SAME_REST_M) => {
                    self.cast_spend(cast, jump, link, body, CastWhy::RestAgain);
                    (CastState::Approach, CastKeys::Approach)
                }
                TakeOffNeed::Move { keys, at } => (CastState::Sizing(Sizing::new(keys, at, body.feet)), CastKeys::Stand),
                // [take-off rest] The stored press is its own rest's alone: off it after the taps, the try is spent, as the first
                // ask's refusal spent it before.
                TakeOffNeed::Ask(RestPlace::Off) if cast.asks >= 1 => {
                    self.cast_spend(cast, jump, link, body, CastWhy::OffStoredRest);
                    (CastState::Approach, CastKeys::Approach)
                }
                TakeOffNeed::Ask(place) => match flyer.chain(body, key::FORWARD, link.rest_ticks(cast.asks)) {
                    None => {
                        if !token_free {
                            cast.note_starved(self.decision.clock);
                        }
                        (CastState::Stopping, CastKeys::Stand)
                    }
                    Some(chain) => {
                        cast.starved_ticks = 0;
                        match Plan::new(self.decision.clock, Ask::Rest, chain, |p| link.before(p)).map(|plan| link.stored_plan(plan, cast.asks)) {
                            Some(plan) => {
                                bench!(press_casts::count(press_casts::Slot::RestAsk));
                                press_casts::chained();
                                // [Slow(5)] A stored 5-step walk-up asked with its 6th step, the late neighbour.
                                if link.rest_ticks(cast.asks) > super::super::press_plan::REST_STEPS_MAX {
                                    takeoff_rests::count(takeoff_rests::Slot::Slow5Asked);
                                    cast.note("stored press Slow(5): asked with its 6th step, the late neighbour");
                                }
                                match place {
                                    RestPlace::OnTakeOff => takeoff_rests::count(takeoff_rests::Slot::AskedOn),
                                    RestPlace::Off => takeoff_rests::count(takeoff_rests::Slot::AskedOff),
                                    RestPlace::Unplaced => {}
                                }
                                (CastState::Asking { plan, seen_at: pose.seen_at }, CastKeys::Hold)
                            }
                            None => (CastState::Stopping, CastKeys::Stand),
                        }
                    }
                },
            },
            // [take-off rest] A tap's length sized at rest, one forecast a poll; a body that moves or snaps on a world fix
            // meanwhile comes to rest and re-evaluates from its new feet.
            CastState::Sizing(sizing)
                if speed > super::super::press_plan::SAME_VELOCITY_MS
                    || (body.feet.x - sizing.from.x).hypot(body.feet.z - sizing.from.z) > super::super::press_plan::SAME_FEET_M
                    || (body.feet.y - sizing.from.y).abs() > super::super::press_plan::SAME_FEET_M =>
            {
                (CastState::Stopping, CastKeys::Stand)
            }
            CastState::Sizing(sizing) => match flyer.tap(body, sizing.keys, sizing.held) {
                None => {
                    if !token_free {
                        cast.note_starved(self.decision.clock);
                    }
                    (CastState::Sizing(sizing), CastKeys::Stand)
                }
                Some(rest) => {
                    cast.starved_ticks = 0;
                    press_casts::chained();
                    match sizing.step(link, body.feet, rest.feet) {
                        SizeStep::Longer(next) => (CastState::Sizing(next), CastKeys::Stand),
                        SizeStep::Tap { held, to } => {
                            cast.taps += 1;
                            takeoff_rests::count(takeoff_rests::Slot::Taps);
                            cast.note(&format!(
                                "take-off rest: tap {} of {} {} for {held} ticks from {before:.2} m out, {:.2} m beside the line, to {:.2} m out, {:.2} m beside (the rest at {:.2} m)",
                                cast.taps,
                                TAKEOFF_TAPS_MAX,
                                key_name(sizing.keys),
                                link.side_of(body.feet),
                                link.before(to),
                                link.side_of(to),
                                sizing.at
                            ));
                            // [try deadline] A tap starts it again, as an arrival at the lock: the taps are bounded ([`TAKEOFF_TAPS_MAX`]).
                            cast.reset_since(Some(self.decision.clock));
                            (CastState::Placing { keys: sizing.keys, until: self.decision.clock + held }, CastKeys::Tap(sizing.keys))
                        }
                        SizeStep::None { held, to } => {
                            cast.note(&format!(
                                "take-off rest: no {} tap brings the rest at {before:.2} m out, {:.2} m beside the line nearer (the nearest: {held} ticks to {:.2} m out, {:.2} m beside)",
                                key_name(sizing.keys),
                                link.side_of(body.feet),
                                link.before(to),
                                link.side_of(to)
                            ));
                            cast.taps = TAKEOFF_TAPS_MAX;
                            (CastState::Stopping, CastKeys::Stand)
                        }
                    }
                }
            },
            CastState::Placing { keys, until } if self.decision.clock < until => (CastState::Placing { keys, until }, CastKeys::Tap(keys)),
            CastState::Placing { .. } => (CastState::Stopping, CastKeys::Stand),
            CastState::Asking { plan, seen_at }
                if !same_body(body, plan.at(0)) && pose.seen_at == seen_at && creeps(body, plan.at(0)) =>
            {
                bench!(press_casts::count(press_casts::Slot::Creeps));
                cast.note(&format!(
                    "rest creeps off ({:.2}, {:.2}) by {:.3} m with no key: asked from the end of a hold",
                    plan.at(0).feet.x,
                    plan.at(0).feet.z,
                    body.feet.distance_xz(plan.at(0).feet)
                ));
                (CastState::Creeping(Creep::Seen), CastKeys::Hold)
            }
            CastState::Creeping(creep) => self.cast_creep(cast, jump, CastTick { link, body, bail, token_free }, creep, flyer),
            CastState::Asking { mut plan, .. } => {
                if !same_body(body, plan.at(0)) {
                    bench!(press_casts::count(press_casts::Slot::Moved));
                    cast.note(&format!("rest moved off ({:.2}, {:.2}): asked again", plan.at(0).feet.x, plan.at(0).feet.z));
                    (CastState::Stopping, CastKeys::Stand)
                } else {
                    self.cast_fly(cast, &mut plan, link, flyer, token_free);
                    match plan.decide(self.decision.clock) {
                        Choice::Pending => (CastState::Asking { plan, seen_at: pose.seen_at }, CastKeys::Hold),
                        Choice::Press { .. } => {
                            cast.note(&format!("rest at ({:.2}, {:.2}, {:.2}), {:.2} m out: steps {}", body.feet.x, body.feet.y, body.feet.z, before, plan.text()));
                            plan.start(self.decision.clock);
                            self.cast_planned(cast, CastTick { link, body, bail, token_free }, plan, flyer)
                        }
                        Choice::NoLanding { flown, longest, .. } => {
                            #[cfg(test)]
                            if (1..MIN_RUN).contains(&longest) {
                                press_casts::count(press_casts::Slot::Narrow);
                            }
                            cast.note(&format!("rest at ({:.2}, {:.2}, {:.2}), {:.2} m out: steps {}", body.feet.x, body.feet.y, body.feet.z, before, plan.text()));
                            cast.rests.push(body.feet);
                            cast.asks += 1;
                            if Self::rest_found_none(cast, link, body.feet) {
                                (CastState::Stopping, CastKeys::Stand)
                            } else {
                                if longest == 0 && (link.landing.y - link.take_off.y) > IMPOSSIBLE_RISE_M {
                                    jump.tries = jump.tries.max(JUMP_TRIES.saturating_sub(1));
                                }
                                self.cast_spend(cast, jump, link, body, CastWhy::NoPressFromRest { flown, longest });
                                (CastState::Approach, CastKeys::Approach)
                            }
                        }
                    }
                }
            }
        };
        cast.state = state;
        keys
    }

    /// [take-off rest] The try's rest ask at `feet` found no press: whether the try goes on to the link's next take-off rest
    /// ([`CastLink::rest_at`]) instead of being spent: there is one, the rest is off it, and the try has taps left. The rest
    /// asked is kept ([`CastWhy::RestAgain`] if a tap brings it nowhere).
    fn rest_found_none(cast: &mut PressCast, link: &CastLink, feet: Vec3) -> bool {
        let next = link.rest_at(cast.asks);
        let on = cast.taps < TAKEOFF_TAPS_MAX && next.is_some() && link.rest_place(feet, next) == RestPlace::Off;
        if let Some(at) = next.filter(|_| on) {
            takeoff_rests::count(takeoff_rests::Slot::ToTakeOff);
            cast.note(&format!(
                "take-off rest: no press where it came to rest, {:.2} m out: to the take-off rest at {at:.2} m",
                link.before(feet)
            ));
        }
        on
    }

    /// [press forecast, S108] A creeping rest's tick ([`Creep`]): the hold chained, the walk-up from its end chained and flown while
    /// the body holds along it, and pressed from the hold's end; a body off the hold (a world's fix, a push) is asked again.
    fn cast_creep(
        &mut self,
        cast: &mut PressCast,
        jump: &mut JumpTry,
        seen: CastTick<'_>,
        creep: Creep,
        flyer: &mut dyn PressFlyer,
    ) -> (CastState, CastKeys) {
        let CastTick { link, body, token_free, .. } = seen;
        let held = |state: Creep| (CastState::Creeping(state), CastKeys::Hold);
        match creep {
            Creep::Seen => match flyer.chain(body, 0, CREEP_HOLD_TICKS) {
                None => {
                    if !token_free {
                        cast.note_starved(self.decision.clock);
                    }
                    held(Creep::Seen)
                }
                Some(path) => {
                    cast.starved_ticks = 0;
                    held(Creep::Held(Hold { lock: self.decision.clock, path: press_casts::chained_with(path) }))
                }
            },
            Creep::Held(hold) | Creep::Asking(hold, _) if !hold.follows(body, self.decision.clock) => {
                bench!(press_casts::count(press_casts::Slot::Moved));
                cast.note("creeping rest off its hold: asked again");
                held(Creep::Seen)
            }
            Creep::Held(hold) => match flyer.chain(hold.end(), key::FORWARD, link.rest_ticks(cast.asks)) {
                None => {
                    if !token_free {
                        cast.note_starved(self.decision.clock);
                    }
                    held(Creep::Held(hold))
                }
                Some(chain) => {
                    cast.starved_ticks = 0;
                    match Plan::new(hold.end_tick(), Ask::Rest, press_casts::chained_with(chain), |p| link.before(p))
                        .map(|plan| link.stored_plan(plan, cast.asks))
                    {
                        Some(plan) => {
                            bench!(press_casts::count(press_casts::Slot::RestAsk));
                            held(Creep::Asking(hold, plan))
                        }
                        None => (CastState::Stopping, CastKeys::Stand),
                    }
                }
            },
            Creep::Asking(hold, mut plan) => {
                self.cast_fly(cast, &mut plan, link, flyer, token_free);
                let end = *hold.end();
                let rest = |plan: &Plan| {
                    format!(
                        "rest at the hold's end ({:.2}, {:.2}, {:.2}), {:.2} m out: steps {}",
                        end.feet.x,
                        end.feet.y,
                        end.feet.z,
                        link.before(end.feet),
                        plan.text()
                    )
                };
                match plan.decide(self.decision.clock) {
                    Choice::Press { .. } if self.decision.clock == hold.end_tick() => {
                        cast.note(&rest(&plan));
                        plan.start(self.decision.clock);
                        self.cast_planned(cast, seen, plan, flyer)
                    }
                    Choice::Press { .. } | Choice::Pending if self.decision.clock < hold.end_tick() => held(Creep::Asking(hold, plan)),
                    Choice::Press { .. } | Choice::Pending => {
                        cast.note(&format!("creeping rest: the ask not flown by the hold's end ({}): asked again", plan.text()));
                        held(Creep::Seen)
                    }
                    Choice::NoLanding { flown, longest, .. } => {
                        #[cfg(test)]
                        if (1..MIN_RUN).contains(&longest) {
                            press_casts::count(press_casts::Slot::Narrow);
                        }
                        cast.note(&rest(&plan));
                        cast.rests.push(end.feet);
                        cast.asks += 1;
                        if Self::rest_found_none(cast, link, end.feet) {
                            (CastState::Stopping, CastKeys::Stand)
                        } else {
                            if longest == 0 && ((link.landing.y - link.take_off.y) > IMPOSSIBLE_RISE_M || jump.tries >= 1) {
                                jump.tries = jump.tries.max(JUMP_TRIES.saturating_sub(1));
                            }
                            self.cast_spend(cast, jump, link, body, CastWhy::NoPressFromRest { flown, longest });
                            (CastState::Approach, CastKeys::Approach)
                        }
                    }
                }
            }
        }
    }

    /// [press forecast] A live plan's tick: the body where its chain put it, the next flight flown, and the press rule's word.
    fn cast_planned(&mut self, cast: &mut PressCast, seen: CastTick<'_>, mut plan: Plan, flyer: &mut dyn PressFlyer) -> (CastState, CastKeys) {
        let CastTick { link, body, bail, token_free } = seen;
        let rest = plan.ask() == Ask::Rest;
        let gait = plan.gait();
        let walk_in = match gait {
            CastGait::Walk => "walk-in",
            CastGait::Sprint => "sprint walk-in",
        };
        if plan.expected(self.decision.clock).is_none_or(|expected| !same_body(body, expected)) {
            bench!(press_casts::count(press_casts::Slot::Moved));
            cast.note(&format!(
                "{}: body off the chain at plan tick {} ({:.2} m out) {}",
                if rest { "rest walk-up" } else { walk_in },
                self.decision.clock.wrapping_sub(plan.lock()),
                link.before(body.feet),
                plan.text()
            ));
            cast.why = Some(CastWhy::Moved);
            // [try deadline] Pushed off the plan's chain: the deadline starts again from here (the chain test above, no margin of
            // its own), as from a new arrival at the lock.
            cast.reset_since(Some(self.decision.clock));
            return if rest || bail { (CastState::Stopping, CastKeys::Stand) } else { (CastState::Approach, CastKeys::Line(link.gait)) };
        }
        self.cast_fly(cast, &mut plan, link, flyer, token_free);
        let tick = self.decision.clock.wrapping_sub(plan.lock());
        match plan.decide(self.decision.clock) {
            Choice::Press { j, run } if j == tick => {
                if !link.may_press {
                    return (CastState::Stopping, CastKeys::Stand);
                }
                bench!(press_casts::count(press_casts::Slot::Pressed));
                #[cfg(test)]
                if gait == CastGait::Sprint {
                    press_casts::count(press_casts::Slot::SprintPressed);
                }
                if rest {
                    if cast.asks >= 1 && link.rest_place(plan.at(0).feet, link.rest_at(cast.asks)) == RestPlace::OnTakeOff {
                        takeoff_rests::count(takeoff_rests::Slot::PressedOn);
                        if cast.taps > 0 {
                            takeoff_rests::count(takeoff_rests::Slot::PressedAfterTaps);
                        }
                    }
                    if j == 0 {
                        takeoff_rests::count(takeoff_rests::Slot::Standing);
                    }
                    // [Slow(5)] Only a stored 5-step walk-up's plan reaches its 5th step with a late neighbour.
                    if j == super::super::press_plan::REST_STEPS_MAX {
                        takeoff_rests::count(takeoff_rests::Slot::Slow5Pressed);
                    }
                }
                let forecast = match plan.outcome(j) {
                    Some(PressOutcome::Lands { rest }) => Some(rest),
                    _ => None,
                };
                let notes = std::mem::take(&mut cast.notes);
                let text = format!(
                    "{}press forecast: try {} pressed{} at plan tick {j} (a run of {run}, {} flown, {}) from ({:.2}, {:.2}, {:.2}) at {:.2} m/s, {:.2} m before the take-off{}{notes}; take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2})",
                    super::super::nav_log::PREFIX,
                    cast.tries + 1,
                    match (rest, gait) {
                        (true, _) => " from rest",
                        (false, CastGait::Sprint) => " sprinting",
                        (false, CastGait::Walk) => "",
                    },
                    plan.flown(),
                    plan.text(),
                    body.feet.x,
                    body.feet.y,
                    body.feet.z,
                    body.velocity[0].hypot(body.velocity[1]),
                    link.before(body.feet),
                    if notes.is_empty() { "" } else { "; before it: " },
                    link.take_off.x,
                    link.take_off.y,
                    link.take_off.z,
                    link.landing.x,
                    link.landing.y,
                    link.landing.z
                );
                let rest_lead = rest.then(|| link.before(plan.at(0).feet));
                let watch = CastWatch {
                    at: self.decision.clock,
                    take_off: link.take_off,
                    landing: link.landing,
                    forecast,
                    rest_lead,
                    cap: link.cap,
                    text,
                    phase: WatchPhase::Flying,
                };
                if let Some(old) = self.forecast.cast_watch.replace(watch) {
                    self.forecast.cast_line = Some(format!("{}; not followed to its rest", old.text));
                }
                (CastState::Approach, CastKeys::Press(gait))
            }
            Choice::Press { .. } => (CastState::Planned(plan), CastKeys::Walk(gait)),
            Choice::Pending if bail && !rest => {
                bench!(press_casts::count(press_casts::Slot::NotFlownInTime));
                cast.note(&format!("{walk_in}: not flown in time at {:.2} m out {}", link.before(body.feet), plan.text()));
                cast.why = Some(CastWhy::NotFlownInTime);
                (CastState::Stopping, CastKeys::Stand)
            }
            Choice::Pending => (CastState::Planned(plan), CastKeys::Walk(gait)),
            Choice::NoLanding { flown, unflown, longest } => {
                bench!(press_casts::count(press_casts::Slot::NoLanding));
                // [sprint pass] A sprint walk-in with no run is learned for the sprint alone: the next try walks in at the cap.
                match gait {
                    _ if rest || !plan.coarse_in_time() => {}
                    CastGait::Walk => {
                        bench!(press_casts::count(press_casts::Slot::LearnedNoRun));
                        flyer.learn(link.take_off, link.landing, link.cap, &mut |learned| learned.walk_in = WalkIn::NoRun);
                    }
                    CastGait::Sprint => {
                        bench!(press_casts::count(press_casts::Slot::SprintNoRun));
                        flyer.learn(link.take_off, link.landing, link.cap, &mut |learned| learned.sprint_in = WalkIn::NoRun);
                    }
                }
                #[cfg(test)]
                if (1..MIN_RUN).contains(&longest) {
                    press_casts::count(press_casts::Slot::Narrow);
                }
                cast.note(&format!("{walk_in}: no run of {MIN_RUN} landing ticks (longest {longest}) {}", plan.text()));
                cast.why = Some(CastWhy::NoTickLands { flown, unflown, longest });
                (CastState::Stopping, CastKeys::Stand)
            }
        }
    }

    /// [press forecast] The plan's next flight, when the poll's forecast is free.
    fn cast_fly(&mut self, cast: &mut PressCast, plan: &mut Plan, link: &CastLink, flyer: &mut dyn PressFlyer, token_free: bool) {
        if let Some(j) = plan.next_flight(self.decision.clock) {
            if let Some(outcome) = flyer.fly(plan.at(j), &link.press(plan.gait())) {
                cast.starved_ticks = 0;
                bench!(press_casts::count(press_casts::Slot::Flights));
                press_casts::flown();
                plan.record(j, outcome);
            } else if !token_free {
                cast.note_starved(self.decision.clock);
            }
        }
    }

    /// [press forecast] The try spent for `why`: backed off to the run-up, and the nav line written.
    fn cast_spend(&mut self, cast: &mut PressCast, jump: &mut JumpTry, link: &CastLink, body: &Estimate, why: CastWhy) {
        jump.tries += 1;
        jump.back = true;
        jump.none_lands |= matches!(why, CastWhy::NoPressFromRest { .. });
        bench!(self.timing.links.backed_off());
        bench!(press_casts::count(match why {
            CastWhy::Deadline => press_casts::Slot::SpentDeadline,
            CastWhy::RestAgain => press_casts::Slot::SpentRestAgain,
            _ => press_casts::Slot::SpentNoPress,
        }));
        self.forecast.cast_line = Some(format!(
            "{}press forecast: try {} spent: {}{} at ({:.2}, {:.2}, {:.2}), {:.2} m before the take-off{}{}; take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2})",
            super::super::nav_log::PREFIX,
            jump.tries,
            why.text(),
            cast.why.map_or(String::new(), |before| format!(" after {}", before.text())),
            body.feet.x,
            body.feet.y,
            body.feet.z,
            link.before(body.feet),
            if cast.notes.is_empty() { "" } else { "; plans: " },
            cast.notes,
            link.take_off.x,
            link.take_off.y,
            link.take_off.z,
            link.landing.x,
            link.landing.y,
            link.landing.z
        ));
        cast.reset_since(None);
        cast.why = None;
        cast.notes.clear();
        cast.state = CastState::Approach;
    }

    /// [press forecast] Whether the last forecast press is in its flight this tick: from the press to the body's first step on the
    /// ground after the take-off, at most the forecast's flight. The lip guard leaves it (`drive::guard_keys`): the forecast flew it
    /// to its landing, and a brake in the air turns the air control back. A route jump's carry (`jump_carry`) lasts the short
    /// clip's air time only; a rest press up a metre is still in the air after it (the suite's S057/2: 0.75 s after the press,
    /// braked back and right, pulled back to the top's edge and walked off).
    pub(crate) fn press_flight(&self) -> bool {
        self.forecast.watch_now == WatchNow::Flight
    }

    /// [press forecast] Whether the last forecast press's body is held this tick ([`WatchPhase::Held`]): the reckoning has it down
    /// off the landing and no world since has shown where it is. The move keys and the jump are let go ([`Self::walk_with`]), and
    /// the lip guard, the landing brake and the stuck and progress watches leave it ([`Self::letting_go`]): they would act on that
    /// reckoning.
    pub(super) fn press_hold(&self) -> bool {
        self.forecast.watch_now == WatchNow::Hold
    }

    /// [press forecast] Whether the forecast press stops the body this tick (no key, coming to rest: no press from this walk-in, the
    /// jump blocked at its tick): it coasts on up to [`let_go_travel_m`], so the lip guard judges it as any body (`drive::guard_keys`).
    /// A body walking a plan's chain or held at rest for its ask is not stopping.
    pub(crate) fn press_stops(&self) -> bool {
        self.forecast.cast_keys == Some(CastKeys::Stand)
    }

    /// [take-off rest] Whether the forecast press is executing a placement tap (`CastKeys::Tap`):
    /// side or back taps from rest toward the stored take-off rest are intentional and exempt from the lip guard.
    pub(crate) fn press_tapping(&self) -> bool {
        matches!(self.forecast.cast_keys, Some(CastKeys::Tap(_)))
    }

    /// [press forecast] The log line of the last forecast press or spent try, for the driver.
    pub(crate) fn take_cast_line(&mut self) -> Option<String> {
        self.forecast.cast_line.take()
    }

    /// [press forecast] Where a world showed a held press's body up on its landing ([`WatchPhase::Held`]), once: the reckoning had it
    /// down off the landing, so the route the walk followed on that reckoning is planned again from the body (`drive`), as after a
    /// world `REPLAN_ERROR_M` off it (the suite's S204/2: up 0.7 m from the reckoned fall, the walk on to the link's landing point,
    /// 0.3 m over the floor it lands on, held the forward key into the rim for 3.5 s).
    pub(crate) fn take_held_up(&mut self) -> Option<Vec3> {
        self.forecast.held_up.take()
    }

    /// [press forecast] A forecast press followed to [`CAST_WATCH_S`] after it: its line, with whether the body is up and how far
    /// it is from the forecast's rest (the reckoned body, the world's fixes in it).
    pub(super) fn cast_watch_tick<'f>(&mut self, pose: &Pose, flyer: Option<&mut (dyn PressFlyer + 'f)>) {
        let clock = self.decision.clock;
        let Some(watch) = self.forecast.cast_watch.as_mut() else {
            self.forecast.watch_now = WatchNow::Off;
            return;
        };
        let after = clock.wrapping_sub(watch.at) as f32 * TICK_S;
        // In its flight: from the press to its first step on the ground after the take-off's (the press tick's and the next may
        // still be on the ground), at most the forecast's own flight ([`super::body::PRESS_FLIGHT_STEPS`] and the press's step).
        let ticks = clock.wrapping_sub(watch.at);
        let flying = ticks <= super::super::body::PRESS_FLIGHT_STEPS + 1 && !(ticks >= 2 && pose.footing == Footing::Ground);
        // Judged by the landing: up on the link's landing on the ground, or not up in time.
        let up = pose.footing == Footing::Ground && is_up(pose.feet, watch.take_off, watch.landing);
        // Down off the landing on the reckoning: held until a world shows where the body is ([`WatchPhase::Held`]).
        if watch.phase == WatchPhase::Flying && !flying && !up && pose.footing == Footing::Ground {
            watch.phase = WatchPhase::Held { at: pose.known_at, tick: clock, feet: pose.feet };
            bench!(press_casts::count(press_casts::Slot::Held));
        }
        let held = match watch.phase {
            WatchPhase::Held { at, tick, .. } => !up && pose.seen_at < at && clock.wrapping_sub(tick) as f32 * TICK_S < HOLD_MOST_S,
            WatchPhase::Flying => false,
        };
        self.forecast.watch_now = if flying {
            WatchNow::Flight
        } else if held {
            WatchNow::Hold
        } else {
            WatchNow::Off
        };
        if held || (!up && after < CAST_WATCH_S) {
            return;
        }
        let Some(watch) = self.forecast.cast_watch.take() else {
            return;
        };
        bench!(press_casts::count(if up { press_casts::Slot::WatchedUp } else { press_casts::Slot::WatchedNotUp }));
        // The hold's part of the line: where the reckoning had the body down, how long it was held, and the world that ended it.
        let hold = match watch.phase {
            WatchPhase::Held { at, tick, feet } => {
                let seen = pose.seen_at >= at;
                if up {
                    bench!(press_casts::count(press_casts::Slot::HeldUp));
                    if seen {
                        self.forecast.held_up = Some(pose.feet);
                    }
                }
                let world = match (seen, up) {
                    (true, _) => format!("the world of {} ms", pose.seen_at),
                    (false, true) => String::from("up on the reckoning before a world came"),
                    (false, false) => String::from("no world came"),
                };
                format!(
                    "; the reckoning had it down off the landing at ({:.2}, {:.2}, {:.2}) at {at} ms: held {:.2} s, {world}",
                    feet.x,
                    feet.y,
                    feet.z,
                    clock.wrapping_sub(tick) as f32 * TICK_S
                )
            }
            WatchPhase::Flying => String::new(),
        };
        // A rest that got up is the link's learned rest; one that did not is dropped from it (design §9.5).
        if let (Some(flyer), Some(lead)) = (flyer, watch.rest_lead) {
            if up {
                bench!(press_casts::count(press_casts::Slot::LearnedRest));
                flyer.learn(watch.take_off, watch.landing, watch.cap, &mut |learned| learned.rest_lead = Some(lead));
            } else {
                flyer.learn(watch.take_off, watch.landing, watch.cap, &mut |learned| {
                    learned.rest_lead = learned.rest_lead.filter(|old| (old - lead).abs() > SAME_LEAD_M);
                });
            }
        }
        let off = watch.forecast.map_or(String::from(", no forecast rest"), |rest| {
            let flat = rest.distance_xz(pose.feet);
            if flat > CAST_OFF_M {
                bench!(press_casts::count(press_casts::Slot::OffForecast));
            }
            format!(", {flat:.2} m flat and {:+.2} m in height off the forecast rest ({:.2}, {:.2}, {:.2})", pose.feet.y - rest.y, rest.x, rest.y, rest.z)
        });
        self.forecast.cast_line = Some(format!(
            "{}; {} {after:.2} s after at ({:.2}, {:.2}, {:.2}){off}{hold}",
            watch.text,
            if up { "landed up" } else { "not up" },
            pose.feet.x,
            pose.feet.y,
            pose.feet.z
        ));
    }
}
