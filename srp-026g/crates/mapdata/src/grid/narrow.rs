//! [nav-pocket] Jumps the bots' motor cannot press: the pocket exits no client press lands ([`super::Body::exits_flown`]) and the
//! jump links whose press lands only at its exact point ([`super::Body::jump_window_cut`]).
//!
//! The motor presses a jump only inside a window: from a rest its forecast needs a run of three landing walk-up steps, the press
//! on the middle one, and walking in it presses the middle tick of a run of three (`press_plan.rs` `MIN_RUN`: a run of one or
//! two is a knife edge the reckoning's error tips). The builder's measure of a window is the press's lead row
//! ([`jump::neighbourhood`]: the press 0.1 and 0.2 m earlier and later): a press is **usable** ([`usable`]) when it lands and
//! the run of landing lead neighbours through it ([`gap::Share::window`]'s lead span) is at least [`WINDOW_MIN_M`] wide. The
//! body's own error at a take-off is of that size: of the 202 press-forecast tries of the owner's rev-75 test (2026-11-28) that
//! pressed, the rest lay 0.12 m off the take-off along the link's line at the median (0.26 m at the 75th percentile), 0.11 m
//! across it (`private/pvb-343-check/nav-pocket-20261129/scripts/rest_error_v1.py`). On that test's grids the forecast's tries on
//! GapJump links whose stored press has a narrower window landed 2 of 57 times (55 spent with no press), against 100 of 308 on
//! the others (`narrow_census` probes).
//!
//! Two passes, both over every press the rim jumps fly ([`all_presses`]: the short jump at the walk cap and the sprint jump at the
//! gap leads, the slow presses from the take-off back, the sprint climb), on the game's shapes:
//!
//! - **(a) pocket exits.** An exit ([`WalkGrid::pocket_exits`]) counts toward its pocket's way out only when a usable press from
//!   its take-off toward its landing comes to rest on a floor out of the pocket ([`WalkGrid::exit_flight`]). A pocket with no such
//!   exit is shut ([`WalkGrid::in_shut_pocket`]) and no way is planned into it ([`WalkGrid::plans`]). Mamayev Kurgan day 2's
//!   pocket at (93.0, 32.3, 144.2): its one exit, a 0.59 m standing jump, is VERIFIED impossible in the exe's tick (owner's
//!   2026-11-28 analysis, section 7a: the slope turns the body aside, rock over the take-off stops the jump after 9 cm).
//! - **(b) jump links.** A flown jump link ([`LinkKind::GapJump`]) whose stored press lands but is not usable is flown again over
//!   every press ([`WalkGrid::judge_narrow`]): the best usable press onto the link's own top replaces it (the bots are taught the
//!   press, the path stays); with none the link goes. A link whose press itself lands in no flight (a share-0 sprint link) is not
//!   this pass's: its sprint variants are not the bot's to choose ([`super::share0`]). Vector Laboratory's 1.57 m ledge
//!   (-57.74, 17.80, z) -> (-58.24, 19.37, z): 1 press of 41 lands in the exe, 5 cm either way none.

use super::gap::{self, Aim, Mask, OffLink, Takeoff};
use super::rim::{gap_leads, Made};
use super::{LinkKind, NodeId, PocketExit, PocketId, WalkGrid, Wide};
use crate::controller::jump::{self, FlightStep, Kind, Kits};
use crate::controller::tick::Settings;
use crate::controller::Collision;
use crate::math::Vec3;

/// The narrowest lead window a usable press has, m: two of the neighbourhood's lead steps (0.1 m), the finest width it shows
/// on one side or across the press, and the size of the body's error at a take-off (module documentation).
pub const WINDOW_MIN_M: f32 = 0.2;

/// Whether a press with this landing mask is one the motor presses: it lands, and the run of its landing lead neighbours through
/// it ([`jump::neighbourhood`]'s 1-4: the leads -0.2 / -0.1 / +0.1 / +0.2 m; [`gap::Share::window`]'s span) is at least
/// [`WINDOW_MIN_M`] wide.
pub fn usable(mask: Mask) -> bool {
    let leads = jump::NEIGHBOUR_LEADS_M;
    let earlier = (2..=3).take_while(|&i| mask.lands(i + 1)).map(|i| leads[i]).fold(0.0f32, f32::max);
    let later = (0..=1).rev().take_while(|&i| mask.lands(i + 1)).map(|i| leads[i]).fold(0.0f32, f32::min);
    mask.lands(0) && earlier - later >= WINDOW_MIN_M - 1e-3
}

/// One row of [`WalkGrid::press_rest_census_all`]: the link and its census outcome.
pub type PressRestCensusRow = (OffLink, Option<(bool, Option<PressFound>)>);

/// What a flight test found for one jump: a usable press ([`usable`]), presses that land but none usable, or none landing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Pressed {
    Usable(PressFound),
    Narrow,
    #[default]
    NoPress,
}

/// A usable press found: the press, its share and aim, a sprint press's walking one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressFound {
    /// The floor its flights come to rest on.
    pub to: NodeId,
    pub press: Takeoff,
    pub share: gap::Share,
    pub aim: Aim,
    pub walk: Option<(gap::PressLead, gap::Share)>,
    /// [landing walk-on] The move keys of the walk-on its flights were flown with ([`jump::Ground::WalkOn`]), where no let-go
    /// flight landed; None for a let-go press.
    pub walk_on: Option<u32>,
}

impl PressFound {
    fn of(m: &Made) -> Self {
        Self { to: m.to, press: m.press, share: m.share, aim: m.aim, walk: m.walk, walk_on: None }
    }
}

/// What the jump links' pass did ([`super::BuildStats::narrow`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NarrowStats {
    /// Flown GapJump links whose stored press lands but is not usable …
    pub narrow: usize,
    /// … of them given a usable press onto the same top …
    pub re_pressed: usize,
    /// … or onto another floor of the top near it (the link goes there; dropped where that link is there already) …
    pub retargeted: usize,
    /// … or kept as it was: a usable press rests on another floor near it, but the link was flown along its own line …
    pub kept_off_top: usize,
    /// … and cut: no press lands there with the window …
    pub cut: usize,
    /// … or, with the cut off ([`super::Body::jump_window_cut`]), kept as they are: not re-pressed onto their own top.
    pub left: usize,
    /// [landing walk-on] The re-pressed, retargeted or kept links whose usable press lands only with the walk-on.
    pub walked_on: usize,
    /// The cut links (take-off, landing, the stored press and its mask bits), for the build's log.
    pub cut_links: Vec<(Vec3, Vec3, Takeoff, u16)>,
    /// Off-link invariant repairs performed at the end of this pass.
    pub finalized: super::OffFinalizeStats,
}

/// How far from a narrow link's landing a usable press may rest and keep the link (moved onto the floor it rests on), m: the
/// presses onto a slope's foot rest up it ([`WalkGrid::judge_narrow`]). A bound of the search; the press's share counts its
/// neighbours on the floor it rests on ([`WalkGrid::own_top`]).
pub const RETARGET_M: f32 = 2.0;

/// [drop landings] How far across a body at rest on the ground over no grid floor may be from the floor it rests on, m
/// ([`WalkGrid::drop_rest`]): two of the grid's 0.25 m cells.
pub const DROP_REST_ACROSS_M: f32 = 0.5;

/// [landing walk-on] How far the floor must run on from a landing for its walk-on that way, m ([`WalkGrid::walk_on_keys`]).
pub const WALK_ON_FLOOR_M: f32 = 1.0;

/// [window leads] The step the leads between a press and its landing lead neighbours are flown at, m ([`WalkGrid::trim_window`]):
/// the exe misses a stored window's lead 2 cm inside its end (level_03's twin at 0.18 of 0.00..0.20, owner-14 2026-11-29).
pub const WINDOW_SCAN_M: f32 = 0.02;

/// The leads strictly between `from` and `to` (m of extra lead, either sign) every [`WINDOW_SCAN_M`].
fn scan_leads(from: f32, to: f32) -> impl Iterator<Item = f32> {
    let n = ((to - from).abs() / WINDOW_SCAN_M).round() as i32;
    let step = (to - from).signum() * WINDOW_SCAN_M;
    (1..n).map(move |k| from + step * k as f32)
}

/// [drop landings] What a down-gap link's own press does when it does not rest on its landing ([`WalkGrid::judge_drop`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropVerdict {
    /// A usable press onto its own landing.
    RePressed(PressFound),
    /// The link moved onto the floor its press comes down on (pressed on the line to it).
    Moved(OffLink),
    /// No press lands it, and its press comes down where no link may go: the floor it rests on, if any.
    Cut { rest: Option<Vec3> },
}

/// What the drop pass did ([`super::BuildStats::drops`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropStats {
    /// Pressed, flown down-gap links …
    pub judged: usize,
    /// … of them taught a usable press onto their own landing …
    pub re_pressed: usize,
    /// … moved onto the floor their press comes down on …
    pub moved: usize,
    /// … or cut.
    pub cut: usize,
    /// [landing walk-on] The re-pressed links whose press lands only with the walk-on (take-off, landing, the press, the keys),
    /// for the build's log.
    pub walked_on_links: Vec<(Vec3, Vec3, Takeoff, u32)>,
    /// The moved links (take-off, the old landing, the new one, the press), for the build's log.
    pub moved_links: Vec<(Vec3, Vec3, Vec3, Takeoff)>,
    /// The cut links (take-off, landing, where the press rests if on a floor, the press), for the build's log.
    pub cut_links: Vec<(Vec3, Vec3, Option<Vec3>, Takeoff)>,
    /// Off-link invariant repairs performed at the end of this pass.
    pub finalized: super::OffFinalizeStats,
}

/// What the window pass did ([`super::BuildStats::windows`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowStats {
    /// Flown jump presses whose own flight lands …
    pub judged: usize,
    /// … of them with a lead window trimmed: a lead between the press and a landing neighbour does not land.
    pub trimmed: usize,
    /// The trimmed links (take-off, landing, press, the mask's bits before and after), for the build's log.
    pub trimmed_links: Vec<(Vec3, Vec3, Takeoff, u16, u16)>,
}

/// What the pocket exits' pass did ([`super::BuildStats::exits`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExitStats {
    /// Pockets judged …
    pub pockets: usize,
    /// … exits flown (the ones the walls let through, up to the first usable one of each pocket) …
    pub flown: usize,
    /// … of them with no press landing out of the pocket …
    pub no_press: usize,
    /// … or with landing presses, none usable …
    pub narrow: usize,
    /// [landing walk-on] … exits that count only with the walk-on (take-off, landing, the keys) …
    pub walked_on: Vec<(Vec3, Vec3, u32)>,
    /// … pockets shut by the flights: an exit got past the walls, but none flew …
    pub shut_by_flights: usize,
    /// … and their floors.
    pub shut_floors: usize,
    /// Each pocket shut by the flights: a floor of it, and its exits that got past the walls (take-off, landing, the verdict).
    pub shut: Vec<ShutPocket>,
    /// Pockets shut with no exit to fly (none found, or every one refused by the walls), and their floors: Mamayev Kurgan day 2's
    /// (93.15, 32.34, 144.38) once its jump no press lands is no longer kept as its way back (round 8db71202e: NO_EXIT, not
    /// among the pockets shut by the flights).
    pub shut_unflown: usize,
    pub shut_unflown_floors: usize,
    /// A floor of each, for the build's log.
    pub shut_unflown_at: Vec<Vec3>,
}

/// A pocket the flights shut ([`ExitStats::shut`]): a floor of it, and its exits that got past the walls (take-off, landing, the
/// verdict).
pub type ShutPocket = (Vec3, Vec<(Vec3, Vec3, Pressed)>);

/// One pocket's exits judged ([`WalkGrid::pocket_verdict`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PocketVerdict {
    /// An exit counts: the pocket is open.
    pub open: bool,
    /// The exits that got past the walls, with their flights' verdicts (None: not flown, none asked).
    pub judged: Vec<(PocketExit, Option<Pressed>)>,
}

/// Every press the rim jumps fly (`rim`'s `presses` over [`gap_leads`]): the short jump at the walk cap and the sprint jump at the
/// gap leads, each slow press ([`Kind::Slow`], 0 to [`jump::SLOW_STEPS_MAX`] steps) from the take-off's centre back to the last
/// lead by [`gap::GAP_PRESS_STEP_M`], and the sprint climb.
pub fn all_presses() -> Vec<(Kind, Vec<f32>)> {
    let leads = gap_leads();
    let last = leads.last().copied().unwrap_or(gap::GAP_PRESS_MAX_M);
    let n = (last / gap::GAP_PRESS_STEP_M).round() as usize;
    let near: Vec<f32> = (0..=n).map(|i| gap::GAP_PRESS_STEP_M * i as f32).collect();
    let mut out = vec![(Kind::Walk, leads.clone()), (Kind::Sprint, leads.clone())];
    out.extend((0..=jump::SLOW_STEPS_MAX).map(|k| (Kind::Slow(k), near.clone())));
    out.push((Kind::Climb, leads));
    out
}

impl WalkGrid {
    /// [drop landings] The floor a flight's `steps` come to rest on down a gap, when it is one `onto` takes: its last two steps on
    /// the ground, the last over such a floor. A press down a gap first comes down on the edge it leaves and walks off it, which the
    /// rim jumps' rule ([`Self::narrow_rest`]: the first step down is the landing, and the body stays) reads as no landing.
    ///
    /// A body on the ground over no grid floor (on a slope, past the body's radius from the floors there) rests on the nearest
    /// floor within [`DROP_REST_ACROSS_M`] across whose height band it is in ([`super::rim::LAND_HEIGHT_M`], as
    /// [`Self::floor_under`]): level_07 day 2's (10.01, 20.32, -24.79) -> (12.51, 19.46, -27.79), a sprint variant at rest on
    /// the slope at (12.78, 19.20, -27.78), 0.03 m over the floor (12.51, 19.23, -28.04) 0.38 m across; the exe lands both legs
    /// there and stays (rig_real_v3, nav-pocket exe sample of census v9). A body under every floor near it is not on one:
    /// level_06's (40.15, 38.26, 125.38) -> (42.15, 33.36, 125.62) comes to rest at 32.64, 0.72 m under its landing, as the exe's.
    fn drop_rest(&self, steps: &[FlightStep], onto: &impl Fn(NodeId) -> bool) -> Option<NodeId> {
        let [.., before, last] = steps else { return None };
        if !(before.on_ground && last.on_ground) {
            return None;
        }
        self.floor_under(last.feet).or_else(|| self.floor_near(last.feet)).filter(|&g| onto(g))
    }

    /// [drop landings] The floor nearest `feet` across within [`DROP_REST_ACROSS_M`] whose height band holds them
    /// ([`Self::stand_gap`] within [`super::rim::LAND_HEIGHT_M`]); the first found on a tie.
    fn floor_near(&self, feet: Vec3) -> Option<NodeId> {
        let i = ((feet.x - self.x0) / self.cell).floor() as i32;
        let k = ((feet.z - self.z0) / self.cell).floor() as i32;
        let reach = (DROP_REST_ACROSS_M / self.cell).ceil() as i32;
        let mut best: Option<(NodeId, f32)> = None;
        for dk in -reach..=reach {
            for di in -reach..=reach {
                let Some(c) = self.cell_index(i + di, k + dk) else { continue };
                for g in self.start[c]..self.start[c + 1] {
                    let across = self.position(g).distance_xz(feet);
                    if across <= DROP_REST_ACROSS_M
                        && self.stand_gap(g, feet.y) <= super::rim::LAND_HEIGHT_M
                        && best.is_none_or(|(_, b)| across < b)
                    {
                        best = Some((g, across));
                    }
                }
            }
        }
        best.map(|(g, _)| g)
    }

    /// The rest rule of a link of `kind`: [`Self::drop_rest`] down a gap, else [`Self::narrow_rest`].
    fn rest_by(&self, drop: bool, steps: &[FlightStep], onto: &impl Fn(NodeId) -> bool) -> Option<NodeId> {
        if drop { self.drop_rest(steps, onto) } else { self.narrow_rest(steps, onto) }
    }

    /// The floor a flight's `steps` come to rest on, when it is one `onto` takes: after a jump, the first step out of it on the
    /// ground over such a floor and the last step (the rest) over one (the rim jumps' landing rule); with no jump (a climb), the
    /// last two steps on the ground and the last over one.
    fn narrow_rest(&self, steps: &[FlightStep], onto: &impl Fn(NodeId) -> bool) -> Option<NodeId> {
        let under = |feet: Vec3| self.floor_under(feet).filter(|&g| onto(g));
        if !steps.iter().any(|f| f.in_jump) {
            let [.., before, last] = steps else { return None };
            return (before.on_ground && last.on_ground).then(|| under(last.feet)).flatten();
        }
        let (_, rest) = jump::landing_and_rest(steps, |f| under(f.feet).is_some())?;
        under(rest.feet)
    }

    /// The best usable press from `a` toward `b` along `way` among [`all_presses`], aimed by each of `aims`, whose flights come to
    /// rest on floors `onto` takes ([`Self::narrow_rest`]); scored by the rim jumps' own scorer ([`Self::best_press_with`]). The
    /// scorer keeps the most robust press by its count, which need not be a usable one: where the best of all presses is not, each
    /// press is scored alone.
    ///
    /// [landing walk-on] Where no let-go press is usable ([`Pressed::NoPress`], or [`Pressed::Narrow`]: a knife edge the motor's
    /// forecast finds no run of landing steps on, its `Choice::NoLanding`) and the body walks on
    /// ([`super::Body::landing_walk_on`]), the presses are flown again with the walk-on ([`jump::Ground::WalkOn`]) toward each
    /// way on from the landing ([`Self::walk_on_keys`]), the first usable one kept: the motor's second pass (#2880), so a link
    /// its walk-on lands is taught, not cut. With none, the let-go verdict stands. Vector Laboratory's 1.57 m ledge
    /// (-57.74, 17.80, -4.04) -> (-58.24, 19.37, -4.04): its let-go presses land on knife edges only; in the exe the slow press
    /// of 2 steps 0.9 m out lands and stays with the forward key held on (nav-pocket `exe-sample-v1`).
    #[allow(clippy::too_many_arguments)]
    fn usable_press(
        &self,
        world: &Collision,
        s: &Settings,
        a: NodeId,
        b: NodeId,
        way: (f32, f32),
        aims: &[Aim],
        onto: &impl Fn(NodeId) -> bool,
        drop: bool,
    ) -> Pressed {
        let let_go = self.usable_press_by(world, s, a, b, way, aims, onto, drop, self.fall_ground());
        if matches!(let_go, Pressed::Usable(_)) || !self.body.landing_walk_on {
            return let_go;
        }
        for keys in self.walk_on_keys(b, way, onto) {
            if let Pressed::Usable(p) = self.usable_press_by(world, s, a, b, way, aims, onto, drop, jump::Ground::WalkOn { keys }) {
                return Pressed::Usable(PressFound { walk_on: Some(keys), ..p });
            }
        }
        let_go
    }

    /// [landing walk-on] The move keys of the walk-on from the landing `b` of a press along `way`, nearest first: forward, the
    /// two diagonals, then left and right (the motor's eight-way `keys_toward`, none past 90 degrees off the press's way), each
    /// only where the floor runs on that way from the landing for [`WALK_ON_FLOOR_M`] (a floor `onto` takes under each of its
    /// quarter metres): the route's next leg on is walked, not jumped, and at least the motor's 0.3 m.
    pub fn walk_on_keys(&self, b: NodeId, way: (f32, f32), onto: &impl Fn(NodeId) -> bool) -> Vec<u32> {
        use crate::motion::keys::{FORWARD, LEFT, RIGHT};
        use std::f32::consts::FRAC_PI_4;
        let at = self.position(b);
        let left = (-way.1, way.0);
        let ways = [(FORWARD, 0.0), (FORWARD | LEFT, FRAC_PI_4), (FORWARD | RIGHT, -FRAC_PI_4), (LEFT, 2.0 * FRAC_PI_4), (RIGHT, -2.0 * FRAC_PI_4)];
        ways.into_iter()
            .filter(|&(_, angle): &(u32, f32)| {
                let (c, sn) = (angle.cos(), angle.sin());
                let dir = (way.0 * c + left.0 * sn, way.1 * c + left.1 * sn);
                (1..=4).all(|k| {
                    let d = WALK_ON_FLOOR_M * k as f32 / 4.0;
                    self.floor_under(Vec3::new(at.x + dir.0 * d, at.y, at.z + dir.1 * d)).is_some_and(onto)
                })
            })
            .map(|(keys, _)| keys)
            .collect()
    }

    /// [`Self::usable_press`]'s one pass: its flights with `ground` after the landing.
    #[allow(clippy::too_many_arguments)]
    fn usable_press_by(
        &self,
        world: &Collision,
        s: &Settings,
        a: NodeId,
        b: NodeId,
        way: (f32, f32),
        aims: &[Aim],
        onto: &impl Fn(NodeId) -> bool,
        drop: bool,
        ground: jump::Ground,
    ) -> Pressed {
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: self.body.fastest_walk_cap };
        let lands = |st: &[FlightStep]| self.rest_by(drop, st, onto);
        let presses = all_presses();
        let (mut landed, mut best) = (false, None::<Made>);
        // [R83] An aimed press the file cannot hold (a slow press: [`gap::Aim::fits`]) is no press a link can be taught: the aimed
        // sweep flies the walk and the sprint only, and a slow press aimed by a link's aim read back as no link (round b's grids,
        // "off link 664: mask 0x1eef against Share(None)").
        let keep = |p: super::rim::RimPress, landed: &mut bool, best: &mut Option<Made>| keep_usable(&p, landed, best);
        for &aim in aims {
            keep(self.best_press_with(world, s, a, b, way, &presses, aim, lands, kits, ground, None), &mut landed, &mut best);
        }
        if best.is_none() && landed {
            for &aim in aims {
                for (kind, leads) in &presses {
                    for &lead in leads {
                        let p = self.best_press_with(world, s, a, b, way, &[(*kind, vec![lead])], aim, lands, kits, ground, None);
                        keep(p, &mut landed, &mut best);
                    }
                }
            }
        }
        pressed_of(landed, best)
    }

    /// (a) The pocket exit `exit` flown: a press from its take-off toward its landing that comes to rest on a floor out of the
    /// pocket ([`Self::returns`]).
    pub fn exit_flight(&self, exit: &PocketExit, world: &Collision, s: &Settings) -> Pressed {
        let (p, q) = (self.position(exit.from), self.position(exit.to));
        let len = p.distance_xz(q).max(1e-4);
        let way = ((q.x - p.x) / len, (q.z - p.z) / len);
        self.usable_press(world, s, exit.from, exit.to, way, &[Aim::STRAIGHT], &|g| self.returns(g), false)
    }

    /// (a) The exits of `pocket` (all its floors looked at when it has more than [`super::POCKET_EXIT_FLOORS`]), surest first:
    /// open when one gets past `takes` (the walls) and, with `flown`, flies ([`Self::exit_flight`]); flying stops at the first.
    pub fn pocket_verdict(&self, pocket: PocketId, floors: usize, takes: &impl Fn(&PocketExit) -> bool, flown: Option<(&Collision, &Settings)>) -> PocketVerdict {
        let limit = if floors <= super::POCKET_EXIT_FLOORS { super::POCKET_EXIT_FLOORS } else { usize::MAX };
        let mut verdict = PocketVerdict::default();
        for exit in self.pocket_exits_within(pocket, limit) {
            if !takes(&exit) {
                continue;
            }
            let pressed = flown.map(|(world, s)| self.exit_flight(&exit, world, s));
            verdict.judged.push((exit, pressed));
            if pressed.is_none_or(|p| matches!(p, Pressed::Usable(_))) {
                verdict.open = true;
                break;
            }
        }
        verdict
    }

    /// (a) Every pocket's exits judged ([`Self::pocket_verdict`]): what the flights did, and the pockets with no exit that counts.
    pub(super) fn exit_pass(&self, takes: &(impl Fn(&PocketExit) -> bool + Sync), flown: Option<(&Collision, &Settings)>) -> (ExitStats, std::collections::HashSet<PocketId>) {
        let mut floors: std::collections::HashMap<PocketId, usize> = Default::default();
        for &(_, p) in &self.pockets {
            *floors.entry(p).or_default() += 1;
        }
        let mut pockets: Vec<(PocketId, usize)> = floors.into_iter().collect();
        pockets.sort_unstable();
        let verdicts = super::controlled::parallel(&pockets, |&(p, n)| self.pocket_verdict(p, n, takes, flown));
        let mut stats = ExitStats { pockets: pockets.len(), ..Default::default() };
        let mut shut = std::collections::HashSet::new();
        for (&(p, n), verdict) in pockets.iter().zip(&verdicts) {
            for (_, pressed) in &verdict.judged {
                stats.flown += usize::from(pressed.is_some());
                stats.no_press += usize::from(*pressed == Some(Pressed::NoPress));
                stats.narrow += usize::from(*pressed == Some(Pressed::Narrow));
            }
            for (exit, pressed) in &verdict.judged {
                if let Some(Pressed::Usable(PressFound { walk_on: Some(keys), .. })) = pressed {
                    stats.walked_on.push((self.position(exit.from), self.position(exit.to), *keys));
                }
            }
            if verdict.open {
                continue;
            }
            shut.insert(p);
            if verdict.judged.is_empty() {
                stats.shut_unflown += 1;
                stats.shut_unflown_floors += n;
                stats.shut_unflown_at.push(self.position(p));
            } else {
                stats.shut_by_flights += 1;
                stats.shut_floors += n;
                let exits = verdict.judged.iter().map(|(e, pressed)| (self.position(e.from), self.position(e.to), pressed.unwrap_or_default())).collect();
                stats.shut.push((self.position(p), exits));
            }
        }
        (stats, shut)
    }

    /// [census] (a) on a grid read back: the exits [`super::ExitReach::Takes`] (the file's walled exits are its walls' verdict),
    /// flown. Changes nothing.
    pub fn exit_census(&self, world: &Collision, s: &Settings) -> ExitStats {
        self.exit_pass(&|e: &PocketExit| e.reach == super::ExitReach::Takes, Some((world, s))).0
    }

    /// [census] The window pass on a grid read back: its off links' trimmed shares ([`Self::trim_window`]), in order. Changes
    /// nothing.
    pub fn window_census(&self, world: &Collision, s: &Settings) -> Vec<(OffLink, Option<gap::Share>)> {
        let trimmed = super::controlled::parallel(&self.off, |l| self.trim_window(l, world, s));
        self.off.iter().copied().zip(trimmed).collect()
    }

    /// [census] (b) on a grid read back: its off links judged ([`Self::judge_narrow`]), in order. Changes nothing.
    pub fn narrow_census(&self, world: &Collision, s: &Settings) -> Vec<(OffLink, Option<Pressed>)> {
        let verdicts = super::controlled::parallel(&self.off, |l| self.judge_narrow(l, world, s));
        self.off.iter().copied().zip(verdicts).collect()
    }

    /// [census] Each of [`all_presses`] from the link `l`'s take-off on its line, scored alone: the floor its flights rest on and
    /// its landing mask's bits ([`Self::best_press_with`]), for the presses that land anywhere.
    pub fn press_masks(&self, l: &OffLink, world: &Collision, s: &Settings) -> Vec<(Kind, f32, Vec3, u16)> {
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: self.body.fastest_walk_cap };
        let (a, b) = (self.position(l.from), self.position(l.to));
        let up = self.height[l.from as usize] - self.body.step;
        let onto = |g: NodeId| self.height[g as usize] > up;
        let lands = |st: &[FlightStep]| self.narrow_rest(st, &onto);
        let mut out = Vec::new();
        for (kind, leads) in all_presses() {
            for lead in leads {
                let p = self.best_press_with(world, s, l.from, l.to, l.press_way(a, b), &[(kind, vec![lead])], l.aim, lands, kits, self.fall_ground(), None);
                for m in p.made.iter().chain(&p.others) {
                    out.push((kind, lead, self.position(m.to), m.share.mask().map_or(0, Mask::bits)));
                }
            }
        }
        out
    }

    /// [census] A grid read back carries its body's sizes only ([`super::Body::values`]): `body`'s switches with them, for the
    /// census' flights ([`super::Body::fastest_walk_cap`], [`super::Body::exits_in_reach`]). Panics when the sizes differ.
    pub fn narrow_census_body(&mut self, body: super::Body) {
        assert_eq!(self.body.values(), body.values(), "the grid's body is another");
        self.body = body;
    }

    /// (b) The flown link `l`, judged: None when it is not this pass's (no GapJump, no jump press, not flown, or its press lands in
    /// no flight) or its press is usable; else the usable press found onto its own top ([`Self::own_top`]), or none.
    pub fn judge_narrow(&self, l: &OffLink, world: &Collision, s: &Settings) -> Option<Pressed> {
        let sp = self.narrow_spec(l)?;
        // The link's top: a floor no lower than a step under its landing, within [`RETARGET_M`] of it (the presses of a
        // landing on a slope rest up it: Mamayev Kurgan day 2's (120.15, 30.53, 95.38) -> (119.40, 32.33, 96.38), all 12 of
        // the exe's presses rest 0.3-0.7 m higher, 0.6-1.6 m on).
        let top = |g: NodeId| self.narrow_top(sp.a, sp.b, g);
        Some(self.usable_press(world, s, sp.a, sp.b, sp.way, &sp.aims, &top, false))
    }

    /// (b) Whether a narrow link's press from `from` rests on its top at `to` when it rests on `g` ([`Self::judge_narrow`]): not
    /// back on the take-off, and on the link's own top or a floor no lower than a step under the landing within [`RETARGET_M`].
    fn narrow_top(&self, from: NodeId, to: NodeId, g: NodeId) -> bool {
        let b = self.position(to);
        g != from
            && (self.own_top(to, g)
                || (self.height[g as usize] >= b.y - self.body.step && self.position(g).distance_xz(b) <= RETARGET_M))
    }

    /// (b) The jump links' pass's flight test of `l` before any flight ([`Self::judge_narrow`]'s gate): its take-off, landing,
    /// press way and aims, or None when it is not this pass's.
    fn narrow_spec(&self, l: &OffLink) -> Option<NarrowSpec> {
        let pressed = matches!(l.press, Takeoff::Press(_) | Takeoff::Slow { .. } | Takeoff::Sprint(_) | Takeoff::SprintHeld(_) | Takeoff::Climb);
        let mask = l.share.mask()?;
        if l.kind != LinkKind::GapJump || !pressed || !mask.lands(0) || usable(mask) {
            return None;
        }
        let (a, b) = (self.position(l.from), self.position(l.to));
        let mut aims = vec![Aim::STRAIGHT];
        if l.aim != Aim::STRAIGHT {
            aims.push(l.aim);
        }
        Some(NarrowSpec { a: l.from, b: l.to, way: l.press_way(a, b), aims })
    }

    /// [drop landings] A down-gap link's own press flown ([`Body::drop_landings_flown`]): None when it is not this pass's (no
    /// GapDrop, no jump press, not flown, no flight from its take-off) or when every flight of its stored press comes to rest on
    /// its own top. Else, in order: a usable press onto its top ([`Self::usable_press`]: the link taught it); the link moved onto
    /// the floor most of its press's flights rest on, when that is within the harmless drop ([`super::Body::max_drop`]) under the
    /// take-off and the press, flown again on the line to it, rests there ([`DropVerdict::Moved`]); else cut. Owner-14's exe runs
    /// of 2026-11-29: on 7 of 7 down-gap links checked the link's own press came down 1.2-4.5 m past its landing and 0.4-5 m off
    /// its height (Mamayev Kurgan (-25.6, 38.6, 139.1) -> (-21.4, 34.4, 139.1): 1.15-1.55 m on, 0.37-0.47 m higher).
    ///
    /// [`Body::drop_landings_flown`]: super::Body::drop_landings_flown
    pub fn judge_drop(&self, l: &OffLink, world: &Collision, s: &Settings) -> Option<DropVerdict> {
        let (kind, lead) = Self::press_kind(l.press)?;
        l.share.mask()?;
        if l.kind != LinkKind::GapDrop {
            return None;
        }
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: self.body.fastest_walk_cap };
        let (a, b) = (self.position(l.from), self.position(l.to));
        let way = l.press_way(a, b);
        let n = jump::Neighbour { lead: 0.0, side: l.aim.side_m(), turn: l.aim.turn_rad(), dy: 0.0, fastest: false };
        let any = |_: NodeId| true;
        // [tie-safe] Settled: where the floors its flights rest on turn on the order of a tie's contacts, the press is taken as
        // resting nowhere (the link is taught a usable press onto its landing, or cut).
        let rests: Vec<Option<NodeId>> = crate::controller::ties::settled(
            crate::controller::ties::Site::DropLanding,
            2,
            || {
                let flights = crate::motion::flights::press_flights(world, s, a, way, kind, lead, n, kits, self.fall_ground()).filter(|f| !f.is_empty())?;
                Some(flights.iter().map(|st| self.drop_rest(st, &any)).collect::<Vec<_>>())
            },
            |_, _| Some(vec![None]),
        )?;
        if rests.iter().all(|r| r.is_some_and(|g| self.own_top(l.to, g))) {
            return None;
        }
        let mut aims = vec![Aim::STRAIGHT];
        if l.aim != Aim::STRAIGHT {
            aims.push(l.aim);
        }
        if let Pressed::Usable(p) = self.usable_press(world, s, l.from, l.to, way, &aims, &|g| self.own_top(l.to, g), true) {
            return Some(DropVerdict::RePressed(p));
        }
        // Where the stored press comes down: the floor most of its flights rest on, the lowest id on a tie.
        let on = |f: NodeId| rests.iter().filter(|&&r| r == Some(f)).count();
        let rest = rests.iter().flatten().copied().max_by_key(|&f| (on(f), std::cmp::Reverse(f)));
        let harmless = |f: NodeId| {
            let fall = self.height[l.from as usize] - self.height[f as usize];
            fall > self.body.step && fall <= self.body.max_drop
        };
        if let Some(t) = rest.filter(|&t| harmless(t)) {
            let q = self.position(t);
            let len = a.distance_xz(q).max(1e-4);
            let line = ((q.x - a.x) / len, (q.z - a.z) / len);
            let lands = |st: &[FlightStep]| self.drop_rest(st, &|g| self.own_top(t, g));
            let p = self.best_press_with(world, s, l.from, t, line, &[(kind, vec![lead])], l.aim, lands, kits, self.fall_ground(), None);
            if let Some(m) = p.made.iter().find(|m| self.own_top(t, m.to) && m.share.mask().is_some_and(|k| k.lands(0))) {
                return Some(DropVerdict::Moved(OffLink { to: m.to, press: m.press, share: m.share, walk: m.walk, aim: m.aim, way: None, ..*l }));
            }
        }
        Some(DropVerdict::Cut { rest: rest.map(|f| self.position(f)) })
    }

    /// [drop landings] The pass over `wide`'s off links ([`Self::judge_drop`]): each pressed down-gap link landed where its press
    /// comes down, taught a press onto its own landing, or cut. A moved link already there (the same take-off and landing) goes.
    pub(super) fn fly_drop_landings(&self, wide: &mut Wide, world: &Collision, s: &Settings) -> DropStats {
        let verdicts = super::controlled::parallel(&wide.off, |l| self.judge_drop(l, world, s));
        let mut stats = DropStats::default();
        let mut there: std::collections::HashSet<(NodeId, NodeId)> = wide.off.iter().map(|l| (l.from, l.to)).collect();
        let mut kept = Vec::with_capacity(wide.off.len());
        for (l, verdict) in wide.off.iter().zip(verdicts) {
            let (a, b) = (self.position(l.from), self.position(l.to));
            stats.judged += usize::from(l.kind == LinkKind::GapDrop && Self::press_kind(l.press).is_some() && l.share.mask().is_some());
            match verdict {
                None => kept.push(*l),
                Some(DropVerdict::RePressed(p)) => {
                    stats.re_pressed += 1;
                    if let Some(keys) = p.walk_on {
                        stats.walked_on_links.push((a, b, p.press, keys));
                    }
                    kept.push(OffLink { press: p.press, share: p.share, aim: p.aim, walk: p.walk, ..*l });
                }
                Some(DropVerdict::Moved(m)) => {
                    stats.moved += 1;
                    stats.moved_links.push((a, b, self.position(m.to), l.press));
                    if there.insert((m.from, m.to)) {
                        kept.push(m);
                    }
                }
                Some(DropVerdict::Cut { rest }) => {
                    stats.cut += 1;
                    stats.cut_links.push((a, b, rest, l.press));
                }
            }
        }
        wide.off = kept;
        stats.finalized = self.finalize_off_links(&mut wide.off);
        stats
    }

    /// [census] The stored press of the link `l` flown as [`Self::judge_drop`] flies it: each flight's last step (feet, on the
    /// ground) and the floor [`Self::narrow_rest`] finds it resting on, any floor.
    pub fn drop_rests(&self, l: &OffLink, world: &Collision, s: &Settings) -> Vec<(Vec3, bool, Option<Vec3>)> {
        let Some((kind, lead)) = Self::press_kind(l.press) else { return Vec::new() };
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: self.body.fastest_walk_cap };
        let (a, b) = (self.position(l.from), self.position(l.to));
        let n = jump::Neighbour { lead: 0.0, side: l.aim.side_m(), turn: l.aim.turn_rad(), dy: 0.0, fastest: false };
        let flights = crate::motion::flights::press_flights(world, s, a, l.press_way(a, b), kind, lead, n, kits, self.fall_ground());
        flights
            .into_iter()
            .flatten()
            .map(|st| {
                let last = st.last().copied();
                (last.map_or(a, |f| f.feet), last.is_some_and(|f| f.on_ground), self.drop_rest(&st, &|_| true).map(|g| self.position(g)))
            })
            .collect()
    }

    /// [census] The drop pass on a grid read back: each off link's verdict ([`Self::judge_drop`]), in order. Changes nothing.
    pub fn drop_census(&self, world: &Collision, s: &Settings) -> Vec<(OffLink, Option<DropVerdict>)> {
        let verdicts = super::controlled::parallel(&self.off, |l| self.judge_drop(l, world, s));
        self.off.iter().copied().zip(verdicts).collect()
    }

    /// [window leads] The gait and lead of a stored jump press, None for a press with no lead row (a walk-off, a release, a climb).
    /// [press rest] [census] The link `l`'s stored press against the rest and centre rules ([`super::Body::press_rest_centre`]):
    /// None when it is no jump or drop press, or when its press rests on the take-off's floor and has as many landing lead
    /// neighbours on each side (`-0.1` and `+0.1` both or neither). Else whether its rest is off the floor, and the press the
    /// line's scorer chooses now onto its own top ([`Self::best_press_with`] over the rim jumps' presses, with the link's aim),
    /// if any lands there.
    pub fn press_rest_census(&self, l: &OffLink, world: &Collision, s: &Settings) -> Option<(bool, Option<PressFound>)> {
        if !matches!(l.kind, LinkKind::GapJump | LinkKind::GapDrop) {
            return None;
        }
        let (kind, lead) = Self::press_kind(l.press)?;
        let mask = l.share.mask().filter(|m| m.lands(0))?;
        let (a, b) = (self.position(l.from), self.position(l.to));
        let way = l.press_way(a, b);
        let backs = super::rim::slow_backs(s, jump::WALK_CAP_MS);
        let rest_off = !self.rest_on_takeoff(world, s, a, way, l.aim, kind, lead, &backs);
        if !rest_off && mask.lands(2) == mask.lands(3) {
            return None;
        }
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: self.body.fastest_walk_cap };
        let drop = l.kind == LinkKind::GapDrop;
        let lands = |st: &[FlightStep]| self.rest_by(drop, st, &|g| self.own_top(l.to, g));
        let p = self.best_press_with(world, s, l.from, l.to, way, &super::rim::presses(&gap_leads()), l.aim, lands, kits, self.fall_ground(), None);
        let now = p.made.iter().chain(&p.others).find(|m| self.own_top(l.to, m.to)).map(PressFound::of);
        Some((rest_off, now))
    }

    /// [press rest] [census] [`Self::press_rest_census`] over the off links, in order. Changes nothing.
    pub fn press_rest_census_all(&self, world: &Collision, s: &Settings) -> Vec<PressRestCensusRow> {
        let found = super::controlled::parallel(&self.off, |l| self.press_rest_census(l, world, s));
        self.off.iter().copied().zip(found).collect()
    }

    fn press_kind(press: Takeoff) -> Option<(Kind, f32)> {
        match press {
            Takeoff::Press(lead) => Some((Kind::Walk, lead.metres())),
            Takeoff::Slow { lead, steps } => Some((Kind::Slow(steps), lead.metres())),
            Takeoff::Sprint(lead) => Some((Kind::Sprint, lead.metres())),
            Takeoff::SprintHeld(lead) => Some((Kind::SprintHeld, lead.metres())),
            Takeoff::WalkOff | Takeoff::WalkOffCrouched | Takeoff::Climb | Takeoff::Release { .. } => None,
        }
    }

    /// [window leads] Whether the link `l`'s stored press, moved `extra` m earlier (negative: later) on its aimed line, lands: every
    /// flight (every sprint variant) comes to rest on `l`'s own top ([`Self::narrow_rest`], [`Self::own_top`]). False where the
    /// press point is over a floor only a crouched body fits or the run-up does not fit (no flight: no press there).
    fn lead_lands(&self, l: &OffLink, kind: Kind, lead: f32, extra: f32, world: &Collision, s: &Settings) -> bool {
        self.lead_lands_on(&WindowLeadsLink::of(self, l, kind, lead), extra, world, s, &|_| ())
    }

    /// [window leads] [`Self::lead_lands`] of the link's parts `w`, each step of its flights shown to `seen` (the memo's window
    /// check). Its flights fly the grid body's walk cap: no neighbour of them is the fastest kit's.
    fn lead_lands_on(&self, w: &WindowLeadsLink, extra: f32, world: &Collision, s: &Settings, seen: &dyn Fn(&FlightStep)) -> bool {
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: self.body.fastest_walk_cap };
        let a = self.position(w.from);
        let n = jump::Neighbour { lead: extra, side: w.aim.side_m(), turn: w.aim.turn_rad(), dy: 0.0, fastest: false };
        let at = jump::press_point(a, w.way, w.lead, n);
        if self.floor_under(at).is_some_and(|f| !self.can_stand(f)) {
            return false;
        }
        let onto = |g: NodeId| self.own_top(w.to, g);
        // [tie-safe] Settled: a lead that lands in one order of a tie's contacts and not in the other does not land (the window
        // is cut there).
        let lands = || {
            crate::motion::flights::press_flights(world, s, a, w.way, w.kind, w.lead, n, kits, self.fall_ground()).is_some_and(|fl| {
                fl.iter().flatten().for_each(seen);
                !fl.is_empty() && fl.iter().all(|st| self.rest_by(w.drop, st, &onto).is_some())
            })
        };
        crate::controller::ties::settled(crate::controller::ties::Site::Leads, 2, lands, |_, _| false)
    }

    /// [window leads] `bits` (a press's landing mask's) with each side's run of landing lead neighbours cut at the first lead
    /// between that does not land ([`Self::trim_window`]): `lands` tells whether the press `extra` m earlier lands. Only the lead
    /// neighbours' bits (1-4) are read or cleared.
    fn trim_lead_bits(bits: u16, lands: impl Fn(f32) -> bool) -> u16 {
        let leads = jump::NEIGHBOUR_LEADS_M;
        let mut bits = bits;
        // Each side: the neighbours 0.1 then 0.2 m out (bit indices), scanned from the press outward.
        for side in [[3usize, 4], [2, 1]] {
            let mut reach = 0.0f32;
            for (k, &i) in side.iter().enumerate() {
                if bits & (1 << i) == 0 {
                    // A neighbour that does not land ends the run: the ones past it are no part of the window.
                    side[k..].iter().for_each(|&j| bits &= !(1 << j));
                    break;
                }
                let target = leads[i - 1];
                let ok = scan_leads(reach, target).all(&lands);
                if !ok {
                    side[k..].iter().for_each(|&j| bits &= !(1 << j));
                    break;
                }
                reach = target;
            }
        }
        bits
    }

    /// [window leads] The link `l`'s share with its lead window trimmed to the leads that land ([`Body::window_leads_flown`]):
    /// between the press and each landing lead neighbour ([`jump::NEIGHBOUR_LEADS_M`], 0.1 and 0.2 m either way) the leads every
    /// [`WINDOW_SCAN_M`] are flown, and at the first that does not land that neighbour and the ones past it are cleared from the
    /// mask. None when nothing changes (no lead row, no landing lead neighbour, or every lead between lands). The level_03 twins
    /// (8.47, 1.96, -25.29) -> (7.97, 3.81, -25.04): slow=4 stored 0.00..0.20, the exe misses at 0.18 (owner-14, 2026-11-29).
    ///
    /// [`Body::window_leads_flown`]: super::Body::window_leads_flown
    pub fn trim_window(&self, l: &OffLink, world: &Collision, s: &Settings) -> Option<gap::Share> {
        let (kind, lead) = Self::press_kind(l.press)?;
        let mask = l.share.mask().filter(|m| m.lands(0))?;
        let bits = Self::trim_lead_bits(mask.bits(), |extra| self.lead_lands(l, kind, lead, extra, world, s));
        (bits != mask.bits()).then(|| gap::Share::of_mask(Mask::of_bits(bits).expect("bits of the neighbourhood")))
    }

    /// [window leads] The pass over `wide`'s off links ([`Self::trim_window`]): each flown jump press's window kept to the leads
    /// that land.
    pub(super) fn trim_windows(&self, wide: &mut Wide, world: &Collision, s: &Settings, memo: &mut super::memo::Memo) -> WindowStats {
        let trimmed = self.trim_windows_memo(&wide.off, world, s, memo);
        let mut stats = WindowStats::default();
        for (l, share) in wide.off.iter_mut().zip(trimmed) {
            stats.judged += usize::from(Self::press_kind(l.press).is_some() && l.share.mask().is_some_and(|m| m.lands(0)));
            if let Some(share) = share {
                stats.trimmed += 1;
                stats.trimmed_links.push((self.position(l.from), self.position(l.to), l.press, l.share.mask().map_or(0, Mask::bits), share.mask().map_or(0, Mask::bits)));
                l.share = share;
            }
        }
        stats
    }

    /// (b) The pass over `wide`'s off links ([`Self::judge_narrow`]): a narrow link given its usable press, or cut. With `cut`
    /// false ([`super::Body::jump_window_taught`] alone) a link is only re-pressed onto its own top, and every other is left as
    /// it is (no retarget, no cut).
    pub(super) fn cut_narrow_jumps(
        &self,
        wide: &mut Wide,
        world: &Collision,
        s: &Settings,
        cut: bool,
        memo: &mut super::memo::Memo,
    ) -> NarrowStats {
        let verdicts = self.judge_narrow_all(&wide.off, world, s, memo);
        let mut stats = NarrowStats::default();
        let mut kept = Vec::with_capacity(wide.off.len());
        let mut there: std::collections::HashSet<(NodeId, NodeId)> = wide.off.iter().map(|l| (l.from, l.to)).collect();
        for (l, verdict) in wide.off.iter().zip(verdicts) {
            match verdict {
                None => kept.push(*l),
                Some(Pressed::Usable(p)) if self.own_top(l.to, p.to) => {
                    stats.walked_on += usize::from(p.walk_on.is_some());
                    stats.narrow += 1;
                    stats.re_pressed += 1;
                    kept.push(OffLink { press: p.press, share: p.share, aim: p.aim, walk: p.walk, ..*l });
                }
                Some(_) if !cut => {
                    stats.narrow += 1;
                    stats.left += 1;
                    kept.push(*l);
                }
                Some(Pressed::Usable(p)) if l.way.is_some() => {
                    stats.walked_on += usize::from(p.walk_on.is_some());
                    stats.narrow += 1;
                    stats.retargeted += 1;
                    // Onto the floor its presses rest on, along the grid way flown; dropped where a link there is already.
                    if there.insert((l.from, p.to)) {
                        kept.push(OffLink { to: p.to, press: p.press, share: p.share, aim: p.aim, walk: p.walk, ..*l });
                    }
                }
                Some(Pressed::Usable(p)) => {
                    stats.walked_on += usize::from(p.walk_on.is_some());
                    // Flown along its own line (no grid way), which a link to another floor would not be pressed along: kept as
                    // it is (a usable press lands near it: teach, do not cut).
                    stats.narrow += 1;
                    stats.kept_off_top += 1;
                    kept.push(*l);
                }
                Some(Pressed::Narrow | Pressed::NoPress) => {
                    stats.narrow += 1;
                    stats.cut += 1;
                    let bits = l.share.mask().map_or(0, Mask::bits);
                    stats.cut_links.push((self.position(l.from), self.position(l.to), l.press, bits));
                }
            }
        }
        wide.off = kept;
        stats.finalized = self.finalize_off_links(&mut wide.off);
        stats
    }
}

/// (b) A narrow link's flight test ([`WalkGrid::narrow_spec`]): its take-off and landing, the press way and the aims flown.
#[derive(Clone, Debug)]
pub(super) struct NarrowSpec {
    a: NodeId,
    b: NodeId,
    way: (f32, f32),
    aims: Vec<Aim>,
}

/// [`WalkGrid::usable_press_by`]'s rule for one scored press group `p`: a press that lands makes the test landed; the best usable
/// one by its share's rank is kept, the first on a tie. An aimed press the file cannot hold is none ([R83], [`Aim::fits`]).
fn keep_usable(p: &super::rim::RimPress, landed: &mut bool, best: &mut Option<Made>) {
    for m in p.made.iter().chain(&p.others).filter(|m| m.aim.is_straight() || m.press.takes_aim()) {
        *landed = true;
        if m.share.mask().is_some_and(usable) && best.is_none_or(|b| m.share.rank() > b.share.rank()) {
            *best = Some(*m);
        }
    }
}

/// [`WalkGrid::usable_press_by`]'s verdict from [`keep_usable`]'s state.
fn pressed_of(landed: bool, best: Option<Made>) -> Pressed {
    match best {
        Some(m) => Pressed::Usable(PressFound::of(&m)),
        None if landed => Pressed::Narrow,
        None => Pressed::NoPress,
    }
}

/// [incremental grids] The presses one narrow scan flies: every press ([`all_presses`]), or one gait at one lead (the second
/// pass of [`WalkGrid::usable_press_by`], each press scored alone).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PressSet {
    All,
    One(Kind, f32),
    /// [`super::rim::presses`] at [`gap_leads`]: the risers' ([`WalkGrid::fly_risers`]).
    GapLeads,
}

impl PressSet {
    fn list(self) -> Vec<(Kind, Vec<f32>)> {
        match self {
            PressSet::All => all_presses(),
            PressSet::One(kind, lead) => vec![(kind, vec![lead])],
            PressSet::GapLeads => super::rim::presses(&gap_leads()),
        }
    }

    fn feed(self, d: &mut crate::digest::Digest128) {
        match self {
            PressSet::All => d.u32(0),
            PressSet::One(kind, lead) => {
                d.u32(1);
                super::rim::kind_feed(kind, d);
                d.u32(lead.to_bits());
            }
            PressSet::GapLeads => d.u32(2),
        }
    }
}

/// [incremental grids] Where a press site's flights land: the jump links' pass's rule ([`WalkGrid::narrow_top`] with
/// [`WalkGrid::rest_by`]: from the request's take-off onto its top), or a riser's ([`WalkGrid::riser_lands_on`]: onto the
/// request's top's level), or a rim jump's re-anchored take-off's ([`WalkGrid::rim_lands_on`]: above a step over the take-off's
/// height, on no floor the take-off is linked to already).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum PressLands {
    NarrowTop,
    Riser,
    /// [memo floor] The floors the take-off has a link to (its sides' and its off-mesh links'), sorted, each once.
    RimLanding { linked: Box<[NodeId]> },
}

impl PressLands {
    /// The floor a flight of the request from `a` to `b` comes to rest on, by this rule.
    fn rest(&self, grid: &WalkGrid, a: NodeId, b: NodeId, steps: &[FlightStep]) -> Option<NodeId> {
        match self {
            PressLands::NarrowTop => grid.rest_by(false, steps, &|g: NodeId| grid.narrow_top(a, b, g)),
            PressLands::Riser => grid.riser_lands_on(steps, b),
            PressLands::RimLanding { linked } => grid.rim_lands_on(steps, grid.height[a as usize], linked),
        }
    }

    fn feed(&self, ids: &super::memo::StableIds, d: &mut crate::digest::Digest128) {
        use super::memo::MemoInput;
        match self {
            PressLands::NarrowTop => d.u32(0),
            PressLands::Riser => d.u32(1),
            PressLands::RimLanding { linked } => {
                d.u32(2);
                d.u64(linked.len() as u64);
                linked.iter().for_each(|&n| ids.id(n).feed(d));
            }
        }
    }
}

/// [incremental grids] A flight's ground after its landing in a key.
fn ground_feed(ground: jump::Ground, d: &mut crate::digest::Digest128) {
    match ground {
        jump::Ground::Steps(n) => {
            d.u32(0);
            d.u32(n);
        }
        jump::Ground::FallOn { drop } => {
            d.u32(1);
            d.u32(drop.to_bits());
        }
        jump::Ground::WalkOn { keys } => {
            d.u32(2);
            d.u32(keys);
        }
    }
}

/// [incremental grids] One [`WalkGrid::best_press_with`] of the jump links' pass: from `a` toward its top at `b` along `way`, the
/// presses `presses` aimed by `aim`, with `ground` after the landing; landing as the pass's flights do ([`WalkGrid::narrow_top`]).
#[derive(Clone, Debug)]
pub(super) struct PressReq {
    pub(super) a: NodeId,
    pub(super) b: NodeId,
    pub(super) way: (f32, f32),
    pub(super) presses: PressSet,
    pub(super) aim: Aim,
    pub(super) ground: jump::Ground,
    pub(super) lands: PressLands,
}

/// [incremental grids] A request's part of a narrow site's key: its floors by their stable ids, the way, presses, aim and ground.
fn press_req_feed(r: &PressReq, ids: &super::memo::StableIds, d: &mut crate::digest::Digest128) {
    use super::memo::MemoInput;
    ids.id(r.a).feed(d);
    ids.id(r.b).feed(d);
    d.u32(r.way.0.to_bits());
    d.u32(r.way.1.to_bits());
    r.presses.feed(d);
    d.u32(r.aim.side_m().to_bits());
    d.u32(r.aim.turn_rad().to_bits());
    ground_feed(r.ground, d);
    r.lands.feed(ids, d);
}

/// [incremental grids] One job of the press scan site (`press.scan`): a request and the digest of the floors in its window
/// ([`WalkGrid::press_site_window`]).
#[derive(Clone, Debug)]
pub(super) struct PressScanItem {
    req: PressReq,
    window: super::memo::Window,
}

/// [incremental grids] A job's box: its window's.
impl super::memo::Placed for PressScanItem {
    fn bound(&self) -> Option<crate::controller::query_bound::WorldBox> {
        self.window.bound
    }
}

crate::memo_ctx! {
    /// [incremental grids] The narrow scan site's context: the grid body's walk cap (the fastest kit's flights are the narrow fast
    /// site's), the reach and the window (hashed), and the grid, the world and the tick's settings, read through the items'
    /// windows and the memo's global inputs.
    pub(super) struct PressScanCtx<'a> {
        body_cap: f32,
        reach_m: f32,
        window_cells: i64,
    } through {
        grid: &'a super::WalkGrid,
        world: &'a crate::controller::Collision,
        s: &'a crate::controller::tick::Settings,
    }
}

/// [incremental grids] A narrow scan job's result: the scan ([`WalkGrid::scan_press_with`]: its flights at the body's cap) and how
/// far from the take-off its flights went (the window's check).
#[derive(Clone, Debug, Default)]
pub(super) struct PressScanOut {
    scan: super::rim::PressScan,
    reach_m: f32,
}

impl super::memo::MemoCodec for PressScanOut {
    const TAG: u32 = 0x4e53_4f01;
    fn encode(&self, out: &mut super::memo::Codec<'_>) {
        super::memo::MemoCodec::encode(&self.scan, out);
        out.put_f32(self.reach_m);
    }
    fn decode(input: &mut super::memo::Codec<'_>) -> Option<Self> {
        Some(PressScanOut { scan: <super::rim::PressScan as super::memo::MemoCodec>::decode(input)?, reach_m: input.f32()? })
    }
}

/// [incremental grids] The narrow scan site's key of a job: its request and its window.
fn press_scan_key(_: &PressScanCtx<'_>, ids: &super::memo::StableIds, item: &PressScanItem) -> u128 {
    let mut d = crate::digest::Digest128::default();
    press_req_feed(&item.req, ids, &mut d);
    d.u128(item.window.digest);
    d.finish()
}

/// [incremental grids] The narrow scan site's job: [`WalkGrid::best_press_with`]'s scan of the request, its flights landing as
/// [`WalkGrid::usable_press_by`]'s do, and the farthest any step of them went from the take-off.
fn press_scan_job(ctx: &PressScanCtx<'_>, item: &PressScanItem) -> PressScanOut {
    let (grid, r) = (ctx.grid, &item.req);
    let takeoff = grid.position(r.a);
    let reach = std::cell::Cell::new(0.0f32);
    let lands = |st: &[FlightStep]| {
        for f in st {
            reach.set(reach.get().max(f.feet.distance_xz(takeoff)));
        }
        r.lands.rest(grid, r.a, r.b, st)
    };
    // [builder cuts 3] No bar: a scan job stands alone (its result is stored by its own key), so no other aim's scan bounds it.
    let scan = grid.scan_press_with(ctx.world, ctx.s, r.a, r.b, r.way, &r.presses.list(), r.aim, &lands, ctx.body_cap, r.ground, None);
    PressScanOut { scan, reach_m: reach.get() }
}

/// [incremental grids] One job of the press fast site (`press.fast`): a request, the fastest kit's flights its scan left
/// ([`super::rim::PressScan::fast`]) and the digest of the floors in its window (the fastest kit's reach).
#[derive(Clone, Debug)]
pub(super) struct PressFastItem {
    req: PressReq,
    reqs: Vec<super::rim::FastReq>,
    window: super::memo::Window,
}

/// [incremental grids] A job's box: its window's.
impl super::memo::Placed for PressFastItem {
    fn bound(&self) -> Option<crate::controller::query_bound::WorldBox> {
        self.window.bound
    }
}

crate::memo_ctx! {
    /// [incremental grids] The narrow fast site's context: the walk caps (the fastest kit's with them), the reach and the window
    /// (hashed), and the grid, the world and the tick's settings, read through the items' windows and the memo's global inputs.
    pub(super) struct PressFastCtx<'a> {
        kits: crate::controller::jump::Kits,
        reach_m: f32,
        window_cells: i64,
    } through {
        grid: &'a super::WalkGrid,
        world: &'a crate::controller::Collision,
        s: &'a crate::controller::tick::Settings,
    }
}

/// [incremental grids] A narrow fast job's result: the fastest kit's flights ([`WalkGrid::fly_fast`]), in the item's order, and
/// how far from the take-off they went.
#[derive(Clone, Debug, Default)]
pub(super) struct PressFastOut {
    fast: Vec<super::rim::FastOut>,
    reach_m: f32,
}

impl super::memo::MemoCodec for PressFastOut {
    const TAG: u32 = 0x4e46_4f01;
    fn encode(&self, out: &mut super::memo::Codec<'_>) {
        super::memo::MemoCodec::encode(&self.fast, out);
        out.put_f32(self.reach_m);
    }
    fn decode(input: &mut super::memo::Codec<'_>) -> Option<Self> {
        Some(PressFastOut { fast: <Vec<super::rim::FastOut> as super::memo::MemoCodec>::decode(input)?, reach_m: input.f32()? })
    }
}

/// [incremental grids] The narrow fast site's key of a job: its request, its window and its fastest kit's flights (gait, lead,
/// top).
fn press_fast_key(_: &PressFastCtx<'_>, ids: &super::memo::StableIds, item: &PressFastItem) -> u128 {
    let mut d = crate::digest::Digest128::default();
    press_req_feed(&item.req, ids, &mut d);
    d.u128(item.window.digest);
    d.u64(item.reqs.len() as u64);
    for q in &item.reqs {
        super::rim::fast_req_feed(q, ids, &mut d);
    }
    d.finish()
}

/// [incremental grids] The narrow fast site's job: the fastest kit's flight of each scored press, as [`WalkGrid::best_press_with`]
/// flies it after its scan, and the farthest any step of them went from the take-off.
fn press_fast_job(ctx: &PressFastCtx<'_>, item: &PressFastItem) -> PressFastOut {
    let (grid, r) = (ctx.grid, &item.req);
    let takeoff = grid.position(r.a);
    let reach = std::cell::Cell::new(0.0f32);
    let lands = |st: &[FlightStep]| {
        for f in st {
            reach.set(reach.get().max(f.feet.distance_xz(takeoff)));
        }
        r.lands.rest(grid, r.a, r.b, st)
    };
    let fast = item.reqs.iter().map(|&q| grid.fly_fast(ctx.world, ctx.s, r.a, r.way, r.aim, q, &lands, ctx.kits, r.ground)).collect();
    PressFastOut { fast, reach_m: reach.get() }
}

impl WalkGrid {
    /// [incremental grids] The digest of the floors a narrow job reads: the box of `cells` about its take-off's cell (its flights,
    /// their landings' floors and own tops: [`Self::rim_window_cells`]), grown to hold its top's cell and the cells about it.
    fn press_site_window(&self, windows: &super::memo::Windows, world: &Collision, a: NodeId, b: NodeId, cells: i64) -> super::memo::Window {
        let nx = self.nx.max(1) as i64;
        let (ca, cb) = (self.cell_of[a as usize] as i64, self.cell_of[b as usize] as i64);
        let (ia, ka, ib, kb) = (ca % nx, ca / nx, cb % nx, cb / nx);
        windows.window(world, (ia - cells).min(ib - 1), (ka - cells).min(kb - 1), (ia + cells).max(ib + 1), (ka + cells).max(kb + 1))
    }

    /// [incremental grids] [`Self::best_press_with`] of each of `reqs` through the memo's sites `press.scan` (the scans at the
    /// body's cap) and `press.fast` (each scored press's fastest kit's flight), in order. With the memo on, a flight past the
    /// window's reach stops the build: the window would not hold every floor its job read.
    pub(super) fn best_presses_memo(
        &self,
        world: &Collision,
        s: &Settings,
        reqs: &[PressReq],
        memo: &mut super::memo::Memo,
    ) -> Vec<super::rim::RimPress> {
        let on = memo.mode() != super::memo::Mode::Off;
        let windows = on.then(|| super::memo::Windows::of_floors(self));
        // [memo windows in parallel] The requests' windows, made on the machine's threads (`memo::windows_each`).
        let windows_of = |rs: &[PressReq], cells: i64| {
            super::memo::windows_each(windows.as_ref(), rs, |w, r| self.press_site_window(w, world, r.a, r.b, cells))
        };
        let body_cap = jump::WALK_CAP_MS;
        let reach_m = self.flight_reach_at(body_cap);
        let window_cells = self.rim_window_cells(reach_m);
        let items: Vec<PressScanItem> =
            reqs.iter().zip(windows_of(reqs, window_cells)).map(|(req, window)| PressScanItem { req: req.clone(), window }).collect();
        let ctx = PressScanCtx { body_cap, reach_m, window_cells, grid: self, world, s };
        let site = super::memo::Site { id: "press.scan", source: crate::source::site("press.scan") };
        let scans = memo.run(site, self, &ctx, &items, press_scan_key, press_scan_job);
        if on {
            let farthest = scans.iter().map(|o| o.reach_m).fold(0.0f32, f32::max);
            eprintln!(
                "memo: press.scan: {} scans, the farthest flight {farthest:.2} m from its take-off (window {reach_m} m, {window_cells} cells)",
                scans.len()
            );
            assert!(
                farthest <= reach_m,
                "memo: ERROR site press.scan: a flight went {farthest} m from its take-off, past the window's {reach_m} m \
                 (WalkGrid::flight_reach_at)"
            );
        }
        // The fastest kit's flights the scans left, in the fast site's window.
        let kits = Kits { body: body_cap, fastest: self.body.fastest_walk_cap };
        let fast_reach_m = self.flight_reach_m();
        let fast_cells = self.rim_window_cells(fast_reach_m);
        let with_fast: Vec<usize> = (0..reqs.len()).filter(|&i| !scans[i].scan.fast.is_empty()).collect();
        let fast_reqs: Vec<PressReq> = with_fast.iter().map(|&i| reqs[i].clone()).collect();
        let fast_items: Vec<PressFastItem> = with_fast
            .iter()
            .zip(windows_of(&fast_reqs, fast_cells))
            .map(|(&i, window)| PressFastItem { req: reqs[i].clone(), reqs: scans[i].scan.fast.clone(), window })
            .collect();
        let fast_ctx = PressFastCtx { kits, reach_m: fast_reach_m, window_cells: fast_cells, grid: self, world, s };
        let fast_site = super::memo::Site { id: "press.fast", source: crate::source::site("press.fast") };
        let fast_out = memo.run(fast_site, self, &fast_ctx, &fast_items, press_fast_key, press_fast_job);
        if on {
            let farthest = fast_out.iter().map(|o| o.reach_m).fold(0.0f32, f32::max);
            eprintln!(
                "memo: press.fast: {} scans, {} fastest kit's flights, the farthest {farthest:.2} m from its take-off (window \
                 {fast_reach_m} m, {fast_cells} cells)",
                fast_items.len(),
                fast_items.iter().map(|i| i.reqs.len()).sum::<usize>()
            );
            assert!(
                farthest <= fast_reach_m,
                "memo: ERROR site press.fast: a flight went {farthest} m from its take-off, past the window's {fast_reach_m} m \
                 (WalkGrid::flight_reach_m)"
            );
        }
        let mut fast_of: Vec<Vec<super::rim::FastOut>> = vec![Vec::new(); reqs.len()];
        for (&i, out) in with_fast.iter().zip(fast_out) {
            fast_of[i] = out.fast;
        }
        scans.iter().zip(&fast_of).map(|(o, fast)| super::rim::finish_press(&o.scan, fast)).collect()
    }

    /// [incremental grids] [`Self::usable_press_by`] of each spec with its ground, the narrow pass's flights, as batches through the
    /// memo's sites: every press for each aim first, then, for a spec where a press landed and none is usable, each press alone.
    fn usable_presses_memo(
        &self,
        world: &Collision,
        s: &Settings,
        specs: &[(&NarrowSpec, jump::Ground)],
        memo: &mut super::memo::Memo,
    ) -> Vec<Pressed> {
        let req = |sp: &NarrowSpec, presses: PressSet, aim: Aim, ground: jump::Ground| PressReq {
            a: sp.a,
            b: sp.b,
            way: sp.way,
            presses,
            aim,
            ground,
            lands: PressLands::NarrowTop,
        };
        let first: Vec<PressReq> =
            specs.iter().flat_map(|&(sp, ground)| sp.aims.iter().map(move |&aim| req(sp, PressSet::All, aim, ground))).collect();
        let first = self.best_presses_memo(world, s, &first, memo);
        let mut state: Vec<(bool, Option<Made>)> = vec![(false, None); specs.len()];
        let mut got = first.iter();
        for (at, (sp, _)) in specs.iter().enumerate() {
            for _ in &sp.aims {
                let (landed, best) = &mut state[at];
                keep_usable(got.next().expect("a press for each aim"), landed, best);
            }
        }
        // Each press alone, where the best of all presses is not usable but one landed.
        let again: Vec<usize> = (0..specs.len()).filter(|&at| state[at].0 && state[at].1.is_none()).collect();
        let presses = all_presses();
        let mut second = Vec::new();
        for &at in &again {
            let (sp, ground) = specs[at];
            for &aim in &sp.aims {
                for (kind, leads) in &presses {
                    for &lead in leads {
                        second.push(req(sp, PressSet::One(*kind, lead), aim, ground));
                    }
                }
            }
        }
        let second = self.best_presses_memo(world, s, &second, memo);
        let mut got = second.iter();
        for &at in &again {
            let n = specs[at].0.aims.len() * presses.iter().map(|(_, leads)| leads.len()).sum::<usize>();
            let (landed, best) = &mut state[at];
            for _ in 0..n {
                keep_usable(got.next().expect("a press for each aim and lead"), landed, best);
            }
        }
        state.into_iter().map(|(landed, best)| pressed_of(landed, best)).collect()
    }

    /// (b) [`Self::judge_narrow`] of every link of `links`, through the memo's sites `press.scan` and `press.fast`: the same
    /// verdicts, flown in batches. [`Self::usable_press`]'s order kept: the let-go presses first; then, with
    /// [`super::Body::landing_walk_on`], for a link with none usable, the walk-on toward each way on from its landing
    /// ([`Self::walk_on_keys`]), nearest first, one round a way, the first usable kept.
    pub(super) fn judge_narrow_all(
        &self,
        links: &[OffLink],
        world: &Collision,
        s: &Settings,
        memo: &mut super::memo::Memo,
    ) -> Vec<Option<Pressed>> {
        let specs: Vec<Option<NarrowSpec>> = links.iter().map(|l| self.narrow_spec(l)).collect();
        let at: Vec<usize> = (0..links.len()).filter(|&i| specs[i].is_some()).collect();
        let spec = |i: usize| specs[i].as_ref().expect("a narrow link's spec");
        let fall = self.fall_ground();
        let let_go = self.usable_presses_memo(world, s, &at.iter().map(|&i| (spec(i), fall)).collect::<Vec<_>>(), memo);
        let mut out: Vec<Option<Pressed>> = vec![None; links.len()];
        for (&i, &p) in at.iter().zip(&let_go) {
            out[i] = Some(p);
        }
        if !self.body.landing_walk_on {
            return out;
        }
        let open: Vec<(usize, Vec<u32>)> = at
            .iter()
            .zip(&let_go)
            .filter(|(_, p)| !matches!(p, Pressed::Usable(_)))
            .map(|(&i, _)| {
                let sp = spec(i);
                (i, self.walk_on_keys(sp.b, sp.way, &|g: NodeId| self.narrow_top(sp.a, sp.b, g)))
            })
            .collect();
        for round in 0.. {
            let now: Vec<(usize, u32)> = open
                .iter()
                .filter(|(i, keys)| keys.len() > round && !matches!(out[*i], Some(Pressed::Usable(_))))
                .map(|(i, keys)| (*i, keys[round]))
                .collect();
            if now.is_empty() {
                break;
            }
            let specs: Vec<(&NarrowSpec, jump::Ground)> = now.iter().map(|&(i, keys)| (spec(i), jump::Ground::WalkOn { keys })).collect();
            let walked = self.usable_presses_memo(world, s, &specs, memo);
            for (&(i, keys), p) in now.iter().zip(walked) {
                if let Pressed::Usable(p) = p {
                    out[i] = Some(Pressed::Usable(PressFound { walk_on: Some(keys), ..p }));
                }
            }
        }
        out
    }
}

/// [window leads] The parts of a flown link its lead window's flights read ([`WalkGrid::lead_lands_on`]): its floors, whether it
/// goes down a gap (its rest rule), the press way, its aim and its stored press.
#[derive(Clone, Copy, Debug)]
pub(super) struct WindowLeadsLink {
    from: NodeId,
    to: NodeId,
    drop: bool,
    way: (f32, f32),
    aim: Aim,
    kind: Kind,
    lead: f32,
}

impl WindowLeadsLink {
    fn of(grid: &WalkGrid, l: &OffLink, kind: Kind, lead: f32) -> Self {
        let (a, b) = (grid.position(l.from), grid.position(l.to));
        Self { from: l.from, to: l.to, drop: l.kind == LinkKind::GapDrop, way: l.press_way(a, b), aim: l.aim, kind, lead }
    }
}

/// [incremental grids] The bits of a landing mask the window leads' pass reads: the press's own (0) and its lead neighbours'
/// (1-4, [`jump::neighbourhood`]). The fastest kit's bit is not one: a change of its cap leaves the pass's jobs alone.
const WINDOW_LEAD_BITS: u16 = 0b1_1111;

/// [incremental grids] One job of the window leads site (`window.leads`): the link's parts, its mask's lead bits
/// ([`WINDOW_LEAD_BITS`]) and the digest of the floors in its window ([`WalkGrid::press_site_window`]).
#[derive(Clone, Debug)]
pub(super) struct WindowLeadsItem {
    link: WindowLeadsLink,
    bits: u16,
    window: super::memo::Window,
}

/// [incremental grids] A job's box: its window's.
impl super::memo::Placed for WindowLeadsItem {
    fn bound(&self) -> Option<crate::controller::query_bound::WorldBox> {
        self.window.bound
    }
}

crate::memo_ctx! {
    /// [incremental grids] The window leads site's context: the grid body's walk cap (the only one its flights fly), the reach and
    /// the window (hashed), and the grid, the world and the tick's settings, read through the items' windows and the memo's
    /// global inputs.
    pub(super) struct WindowLeadsCtx<'a> {
        body_cap: f32,
        reach_m: f32,
        window_cells: i64,
    } through {
        grid: &'a super::WalkGrid,
        world: &'a crate::controller::Collision,
        s: &'a crate::controller::tick::Settings,
    }
}

/// [incremental grids] A window leads job's result: the lead bits its window lost ([`WalkGrid::trim_lead_bits`]), and how far
/// from the take-off its flights went (the window's check).
#[derive(Clone, Debug, Default)]
pub(super) struct WindowLeadsOut {
    cleared: u16,
    reach_m: f32,
}

impl super::memo::MemoCodec for WindowLeadsOut {
    const TAG: u32 = 0x574c_4f01;
    fn encode(&self, out: &mut super::memo::Codec<'_>) {
        out.put_u32(u32::from(self.cleared));
        out.put_f32(self.reach_m);
    }
    fn decode(input: &mut super::memo::Codec<'_>) -> Option<Self> {
        let cleared = u16::try_from(input.u32()?).ok().filter(|c| c & !WINDOW_LEAD_BITS == 0)?;
        Some(WindowLeadsOut { cleared, reach_m: input.f32()? })
    }
}

/// [incremental grids] The window leads site's key of a job: its floors by their stable ids, its rest rule, way, aim, press, lead
/// bits and window.
fn window_leads_key(_: &WindowLeadsCtx<'_>, ids: &super::memo::StableIds, item: &WindowLeadsItem) -> u128 {
    use super::memo::MemoInput;
    let w = &item.link;
    let mut d = crate::digest::Digest128::default();
    ids.id(w.from).feed(&mut d);
    ids.id(w.to).feed(&mut d);
    w.drop.feed(&mut d);
    d.u32(w.way.0.to_bits());
    d.u32(w.way.1.to_bits());
    d.u32(w.aim.side_m().to_bits());
    d.u32(w.aim.turn_rad().to_bits());
    super::rim::kind_feed(w.kind, &mut d);
    d.u32(w.lead.to_bits());
    d.u32(u32::from(item.bits));
    d.u128(item.window.digest);
    d.finish()
}

/// [incremental grids] The window leads site's job: [`WalkGrid::trim_window`]'s scan of the item's lead bits, the bits it
/// cleared, and the farthest any step of its flights went from the take-off.
fn window_leads_job(ctx: &WindowLeadsCtx<'_>, item: &WindowLeadsItem) -> WindowLeadsOut {
    let grid = ctx.grid;
    let takeoff = grid.position(item.link.from);
    let reach = std::cell::Cell::new(0.0f32);
    let seen = |f: &FlightStep| reach.set(reach.get().max(f.feet.distance_xz(takeoff)));
    let kept = WalkGrid::trim_lead_bits(item.bits, |extra| grid.lead_lands_on(&item.link, extra, ctx.world, ctx.s, &seen));
    WindowLeadsOut { cleared: item.bits & !kept, reach_m: reach.get() }
}

impl WalkGrid {
    /// [window leads] [`Self::trim_window`] of each of `off` through the memo's site `window.leads` ([`window_leads_job`]): the
    /// same shares. With the memo on, a flight past the window's reach stops the build.
    fn trim_windows_memo(&self, off: &[OffLink], world: &Collision, s: &Settings, memo: &mut super::memo::Memo) -> Vec<Option<gap::Share>> {
        let on = memo.mode() != super::memo::Mode::Off;
        let windows = on.then(|| super::memo::Windows::of_floors(self));
        let body_cap = jump::WALK_CAP_MS;
        let reach_m = self.flight_reach_at(body_cap);
        let window_cells = self.rim_window_cells(reach_m);
        let (at, mut items): (Vec<usize>, Vec<WindowLeadsItem>) = off
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let (kind, lead) = Self::press_kind(l.press)?;
                let mask = l.share.mask().filter(|m| m.lands(0))?;
                let window = super::memo::Window::default();
                Some((i, WindowLeadsItem { link: WindowLeadsLink::of(self, l, kind, lead), bits: mask.bits() & WINDOW_LEAD_BITS, window }))
            })
            .unzip();
        // [memo windows in parallel] The links' windows, made on the machine's threads.
        let wins = super::memo::windows_each(windows.as_ref(), &at, |w, &i| self.press_site_window(w, world, off[i].from, off[i].to, window_cells));
        for (item, window) in items.iter_mut().zip(wins) {
            item.window = window;
        }
        let ctx = WindowLeadsCtx { body_cap, reach_m, window_cells, grid: self, world, s };
        let site = super::memo::Site { id: "window.leads", source: crate::source::site("window.leads") };
        let got = memo.run(site, self, &ctx, &items, window_leads_key, window_leads_job);
        if on {
            let farthest = got.iter().map(|o| o.reach_m).fold(0.0f32, f32::max);
            eprintln!(
                "memo: window.leads: {} windows, the farthest flight {farthest:.2} m from its take-off (window {reach_m} m, {window_cells} cells)",
                got.len()
            );
            assert!(
                farthest <= reach_m,
                "memo: ERROR site window.leads: a flight went {farthest} m from its take-off, past the window's {reach_m} m \
                 (WalkGrid::flight_reach_at)"
            );
        }
        let mut out = vec![None; off.len()];
        for (&i, o) in at.iter().zip(got) {
            if o.cleared != 0 {
                let mask = off[i].share.mask().expect("a judged link's mask");
                out[i] = Some(gap::Share::of_mask(Mask::of_bits(mask.bits() & !o.cleared).expect("bits of the neighbourhood")));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Body, OffMeshLinks, Share, STANDING_JUMP_M};
    use crate::{Triangle, WalkerBehaviour};

    /// A usable press's window is 0.2 m of landing leads through it, on either side or across it; the leads are the
    /// neighbourhood's 1-4 (-0.2, -0.1, +0.1, +0.2 m) and agree with [`gap::Share::window`]'s span.
    #[test]
    fn a_usable_press_has_two_tenths_of_landing_leads_through_it() {
        let n = jump::neighbourhood();
        assert_eq!((1..=4).map(|i| n[i].lead).collect::<Vec<_>>(), jump::NEIGHBOUR_LEADS_M.to_vec());
        let mask = |bits: u16| Mask::of_bits(bits).unwrap();
        // The press with -0.1 and +0.1; with -0.1 and -0.2; with +0.1 and +0.2: usable.
        for bits in [0b01101, 0b00111, 0b11001] {
            assert!(usable(mask(bits)), "{bits:#b}");
        }
        // The press alone, with its sides and turns; with -0.2 but not -0.1; with +0.1 only; leads without the press: not.
        for bits in [0b1_1110_0001, 0b00011, 0b01001, 0b11110] {
            assert!(!usable(mask(bits)), "{bits:#b}");
        }
        // The span is the stored window's.
        let w = gap::Share::of_mask(mask(0b00111)).window(Takeoff::Press(gap::PressLead::from_metres(0.8)), Aim::STRAIGHT).unwrap();
        assert!((w.lead_m.1 - w.lead_m.0 - WINDOW_MIN_M).abs() < 1e-4, "{w:?}");
    }

    /// The leads a window is scanned at: strictly between its two ends, every 2 cm, either way.
    #[test]
    fn a_window_is_scanned_every_two_centimetres_between_its_ends() {
        let near = |v: Vec<f32>, want: &[f32]| v.len() == want.len() && v.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5);
        assert!(near(scan_leads(0.0, 0.1).collect(), &[0.02, 0.04, 0.06, 0.08]));
        assert!(near(scan_leads(0.1, 0.2).collect(), &[0.12, 0.14, 0.16, 0.18]));
        assert!(near(scan_leads(0.0, -0.1).collect(), &[-0.02, -0.04, -0.06, -0.08]));
    }

    fn quad(tris: &mut Vec<Triangle>, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        tris.push(Triangle { v: [a, b, c], walker: WalkerBehaviour::BySlope });
        tris.push(Triangle { v: [a, c, d], walker: WalkerBehaviour::BySlope });
    }

    /// Ground at 0 for x < 5 and a block from x 5 to 12 whose top is `top` high (share0's `block`).
    fn block(top: f32) -> Vec<Triangle> {
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(5.0, 0.0, 6.0));
        tris
    }

    /// (b) A rim link onto a 1.0 m top stored with a knife-edge press (its own flight landing, no neighbour) is given a usable
    /// press onto the same top; the same press stored onto a floor of the ground behind its take-off, where nothing comes to rest,
    /// is cut; a
    /// usable link, a link whose press lands in no flight and a walk-off are not judged. Onto a 1.40 m top only the sprint jump
    /// pressed 1.3 m before the take-off lands (1.2 and 1.4 m miss): that link is cut.
    #[test]
    fn a_narrow_jump_link_is_taught_a_usable_press_or_cut() {
        let body = Body { rim_jumps: true, exe_collision: true, start_witness: true, max_jump: STANDING_JUMP_M, ..Body::client() };
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (caster, s) = body.controller();
        let built = |top: f32| {
            let tris = block(top);
            let (grid, _) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, body, &start, &start, OffMeshLinks::Gaps);
            let made = grid.off_links().iter().find(|l| l.kind == LinkKind::GapJump).copied().expect("a rim link onto the top");
            (grid, Collision::build(&tris).with_caster(caster), made)
        };
        let (grid, world, made) = built(1.40);
        assert!(matches!(grid.judge_narrow(&made, &world, &s), Some(Pressed::Narrow)), "{made:?}");
        let (grid, world, made) = built(1.0);
        assert_eq!(grid.judge_narrow(&OffLink { share: Share::FULL, ..made }, &world, &s), None);
        let knife = OffLink { share: Share::of_mask(Mask::of_bits(1).unwrap()), ..made };
        let Some(Pressed::Usable(p)) = grid.judge_narrow(&knife, &world, &s) else { panic!("a usable press onto the top") };
        assert!(p.share.mask().is_some_and(usable), "{p:?}");
        let far = grid.locate(Vec3::new(-1.0, 0.0, 3.0), 0.3).expect("a floor on the ground behind the take-off");
        let past = OffLink { to: far, way: None, ..knife };
        assert!(matches!(grid.judge_narrow(&past, &world, &s), Some(Pressed::Narrow | Pressed::NoPress)));
        assert_eq!(grid.judge_narrow(&OffLink { share: Share::landed(0), ..knife }, &world, &s), None);
        assert_eq!(grid.judge_narrow(&OffLink { press: Takeoff::WalkOff, ..knife }, &world, &s), None);
        // [window leads] A press with no landing lead neighbour and a walk-off have nothing to trim; a trimmed window still
        // holds its press.
        assert_eq!(grid.trim_window(&knife, &world, &s), None);
        // [drop landings] A GapJump, and a GapDrop walk-off, are not the drop pass's.
        assert_eq!(grid.judge_drop(&made, &world, &s), None);
        assert_eq!(grid.judge_drop(&OffLink { kind: LinkKind::GapDrop, press: Takeoff::WalkOff, ..made }, &world, &s), None);
        assert_eq!(grid.trim_window(&OffLink { press: Takeoff::WalkOff, ..made }, &world, &s), None);
        if let Some(share) = grid.trim_window(&made, &world, &s) {
            assert!(share.mask().is_some_and(|m| m.lands(0) && m.bits() & !made.share.mask().unwrap().bits() == 0), "{share:?}");
        }
    }

    /// [landing walk-on] The walk-on's keys from a landing are the ways (forward, the diagonals, left, right) the floor runs on
    /// for a metre: all five in the middle of a block's top, none toward its far side's edge, and with the walk-on on, a press
    /// its let-go flights land keeps its let-go verdict (the 1.40 m top's knife edge stays narrow).
    #[test]
    fn the_walk_on_goes_only_where_the_floor_runs_on() {
        use crate::motion::keys::{FORWARD, LEFT, RIGHT};
        let body = Body { rim_jumps: true, exe_collision: true, start_witness: true, max_jump: STANDING_JUMP_M, landing_walk_on: true, ..Body::client() };
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let tris = block(1.0);
        let (grid, _) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, body, &start, &start, OffMeshLinks::Gaps);
        let top = |g: NodeId| grid.height[g as usize] > 0.5;
        let middle = grid.locate(Vec3::new(6.0, 1.0, 3.0), 0.3).expect("a floor in the top's middle");
        assert_eq!(grid.walk_on_keys(middle, (1.0, 0.0), &top), vec![FORWARD, FORWARD | LEFT, FORWARD | RIGHT, LEFT, RIGHT]);
        // Near the top's z = 6 side, heading +x: its left (+z) runs off the top within a metre, its right does not.
        let side = grid.locate(Vec3::new(6.0, 1.0, 5.6), 0.3).expect("a floor near the top's side");
        assert_eq!(grid.walk_on_keys(side, (1.0, 0.0), &top), vec![FORWARD, FORWARD | RIGHT, RIGHT]);
        // Heading off the top's far end (x = 12): no way on.
        let end = grid.locate(Vec3::new(11.6, 1.0, 3.0), 0.3).expect("a floor near the top's end");
        assert_eq!(grid.walk_on_keys(end, (1.0, 0.0), &top), vec![LEFT, RIGHT]);
        let (caster, s) = body.controller();
        let tris = block(1.40);
        let (grid, _) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, body, &start, &start, OffMeshLinks::Gaps);
        let made = grid.off_links().iter().find(|l| l.kind == LinkKind::GapJump).copied().expect("a rim link onto the top");
        let world = Collision::build(&tris).with_caster(caster);
        assert!(matches!(grid.judge_narrow(&made, &world, &s), Some(Pressed::Narrow)), "{made:?}");
    }

    /// [incremental grids] The jump links' pass through the memo's sites (`press.scan`, `press.fast`) judges every link as
    /// [`WalkGrid::judge_narrow`] does, one at a time: with the memo off, written (`write-only`), taken whole (`use`: every job a
    /// hit) and run again at every hit (`verify=1`); with the walk-on off and on (its rounds fly the 1.40 m top's knife edge
    /// again). After a change of the fastest kit's walk cap alone the scans are taken from the memo and only the fastest kit's
    /// flights are flown again, and the verdicts are the per-link ones at the new cap.
    #[test]
    fn the_jump_links_pass_through_the_memo_judges_as_one_link_at_a_time() {
        use super::super::memo::{Memo, Mode, SiteStats};
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let dir = std::env::temp_dir().join(format!("srp-memo-narrow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let of = |memo: &Memo, id: &str| memo.stats.iter().filter(|s| s.site == id).cloned().collect::<Vec<SiteStats>>();
        let sum = |stats: &[SiteStats], f: fn(&SiteStats) -> usize| stats.iter().map(f).sum::<usize>();
        for (walk_on, global) in [(false, 11u128), (true, 12)] {
            let at = |level: f32| Body {
                rim_jumps: true,
                exe_collision: true,
                start_witness: true,
                max_jump: STANDING_JUMP_M,
                landing_walk_on: walk_on,
                fastest_walk_cap: jump::WALK_CAP_MS * level,
                ..Body::client()
            };
            let build = |body: Body, top: f32| {
                let tris = block(top);
                let (grid, _) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, body, &start, &start, OffMeshLinks::Gaps);
                let (caster, s) = body.controller();
                (grid, Collision::build(&tris).with_caster(caster), s)
            };
            for top in [1.0, 1.40] {
                let (grid, world, s) = build(at(1.13), top);
                let made = grid.off_links().iter().find(|l| l.kind == LinkKind::GapJump).copied().expect("a rim link onto the top");
                let knife = OffLink { share: Share::of_mask(Mask::of_bits(1).unwrap()), ..made };
                let far = grid.locate(Vec3::new(-1.0, 0.0, 3.0), 0.3).expect("a floor on the ground behind the take-off");
                let mut links = grid.off_links().to_vec();
                links.extend([
                    made,
                    knife,
                    OffLink { to: far, way: None, ..knife },
                    OffLink { share: Share::FULL, ..made },
                    OffLink { press: Takeoff::WalkOff, ..knife },
                ]);
                // The pass runs before the build packs the grid: its tables empty, as a memo site sees them.
                let grid = grid.memo_unpacked();
                let one: Vec<Option<Pressed>> = links.iter().map(|l| grid.judge_narrow(l, &world, &s)).collect();
                let what = format!("walk-on {walk_on}, top {top}");
                assert!(one.iter().any(Option::is_some), "{what}: a link the pass judges");
                assert_eq!(grid.judge_narrow_all(&links, &world, &s, &mut Memo::off()), one, "{what}: memo off");
                let mut written = Memo::new(Mode::WriteOnly, dir.clone(), global);
                assert_eq!(grid.judge_narrow_all(&links, &world, &s, &mut written), one, "{what}: write-only");
                let mut used = Memo::new(Mode::Use, dir.clone(), global);
                assert_eq!(grid.judge_narrow_all(&links, &world, &s, &mut used), one, "{what}: use");
                for id in ["press.scan", "press.fast"] {
                    let st = of(&used, id);
                    assert!(st.iter().all(|s| s.hits == s.items && s.misses == 0 && s.errors == 0), "{what}: {id}: every job a hit: {st:?}");
                }
                assert!(sum(&of(&used, "press.scan"), |s| s.items) > 0, "{what}: the scan site ran");
                let mut verified = Memo::new(Mode::Verify { per_million: 1_000_000 }, dir.clone(), global);
                assert_eq!(grid.judge_narrow_all(&links, &world, &s, &mut verified), one, "{what}: verify=1");
                // The fastest kit's walk cap alone moved: the scans are hits, every fastest kit's flight is flown again.
                // The floors are the same (the cap moves links only), so the links' floors are the moved grid's too.
                let (moved, world, s) = build(at(1.11), top);
                assert_eq!(moved.len(), grid.len(), "{what}: the cap moved no floor");
                let moved = moved.memo_unpacked();
                let one: Vec<Option<Pressed>> = links.iter().map(|l| moved.judge_narrow(l, &world, &s)).collect();
                let mut used = Memo::new(Mode::Use, dir.clone(), global);
                assert_eq!(moved.judge_narrow_all(&links, &world, &s, &mut used), one, "{what}: the cap moved");
                let (scan, fast) = (of(&used, "press.scan"), of(&used, "press.fast"));
                assert!(sum(&scan, |s| s.hits) > 0, "{what}: the cap moved: scans taken: {scan:?}");
                assert!(fast.iter().all(|s| s.hits == 0 && s.misses == s.items), "{what}: the cap moved: fast flights flown: {fast:?}");
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [R83] A press taught along a link's aim is one the built file holds: no aimed slow press (the aimed sweep flies the walk
    /// and the sprint only; [`gap::Aim::fits`]), so the grid with the taught link writes and reads back with the same links. Before
    /// the fix the teach passes kept an aimed slow press, its record read back as no link and the masks table refused the file
    /// (round b: "off link 664: mask 0x1eef against Share(None)"); the build's own check now refuses such a link too.
    #[test]
    fn a_taught_aimed_press_writes_and_reads_back() {
        let body = Body { rim_jumps: true, exe_collision: true, start_witness: true, max_jump: STANDING_JUMP_M, ..Body::client() };
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (caster, s) = body.controller();
        let tris = block(1.0);
        let (mut grid, _) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, body, &start, &start, OffMeshLinks::Gaps);
        let world = Collision::build(&tris).with_caster(caster);
        let i = grid.off.iter().position(|l| l.kind == LinkKind::GapJump).expect("a rim link onto the top");
        let l = grid.off[i];
        let (a, b) = (grid.position(l.from), grid.position(l.to));
        let to = l.to;
        for &(side, turn) in super::super::rim::AIMS.iter().take(6) {
            let aim = Aim::new(side, turn).expect("an aim in range");
            let pressed = grid.usable_press(&world, &s, l.from, l.to, l.press_way(a, b), &[aim], &|g| grid.own_top(to, g), false);
            if let Pressed::Usable(p) = pressed {
                assert!(p.aim.fits(l.kind, p.press), "an aimed press the file cannot hold: {p:?}");
                grid.off[i] = OffLink { press: p.press, share: p.share, aim: p.aim, walk: p.walk, ..l };
                assert_eq!(grid.off_links_problem(), None);
                let path = std::env::temp_dir().join(format!("narrow-aimed-{}-{side}-{turn}.bin", std::process::id()));
                grid.write(&path, 7).expect("written");
                let back = WalkGrid::read(&path, 7, body).expect("read back");
                let _ = std::fs::remove_file(&path);
                assert_eq!(back.off_links(), grid.off_links(), "aim ({side}, {turn})");
                grid.off[i] = l;
            }
        }
        // The build's own check refuses an aimed slow press.
        let slow = Takeoff::Slow { lead: gap::PressLead::from_metres(0.2), steps: 2 };
        let (side, turn) = super::super::rim::AIMS[0];
        grid.off[i] = OffLink { press: slow, share: Share::of_mask(Mask::of_bits(1).unwrap()), aim: Aim::new(side, turn).expect("an aim"), walk: None, ..l };
        assert!(grid.off_links_problem().is_some(), "an aimed slow press passed the build's check");
    }

    #[test]
    fn finalize_off_links_drops_self_loops_sorts_dedups_and_caps_incoming() {
        let tris = [
            Triangle { v: [Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0)], walker: WalkerBehaviour::Walk },
            Triangle { v: [Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0), Vec3::new(0.0, 0.0, 10.0)], walker: WalkerBehaviour::Walk },
        ];
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 10.0, 10.0], 0.25, Body::default());
        assert!(grid.len() > gap::GAP_LINKS_IN_MAX + 5);
        let target: NodeId = 0;
        let mk = |from: NodeId, to: NodeId, share: Share| OffLink {
            from,
            to,
            kind: LinkKind::GapJump,
            press: Takeoff::Press(gap::PressLead::from_metres(0.4)),
            share,
            walk: None,
            aim: Aim::STRAIGHT,
            way: None,
        };
        let mut off = Vec::new();
        // Out of order + self-loop + duplicate pair + 36 incoming onto target (> GAP_LINKS_IN_MAX = 32).
        off.push(mk(target, target, Share::landed(3)));
        off.push(mk(5, target, Share::UNFLOWN));
        off.push(mk(5, target, Share::landed(4)));
        for from in (1..=(gap::GAP_LINKS_IN_MAX as NodeId + 4)).rev() {
            if from != 5 {
                off.push(mk(from, target, Share::landed(2)));
            }
        }
        let fin = grid.finalize_off_links(&mut off);
        assert_eq!(fin.reordered, 1);
        assert_eq!(fin.self_loops, 1);
        assert_eq!(fin.duplicates, 1);
        assert_eq!(fin.in_cap_trimmed, 4);
        assert_eq!(off.len(), gap::GAP_LINKS_IN_MAX);
        assert!(off.iter().all(|l| l.from != l.to));
        assert!(off.windows(2).all(|w| (w[0].from, w[0].to) < (w[1].from, w[1].to)));
        // Flown duplicate was kept over UNFLOWN when both were for (5, target).
        if let Some(l5) = off.iter().find(|l| l.from == 5 && l.to == target) {
            assert_eq!(l5.share, Share::landed(4));
        }
    }
}

#[cfg(test)]
mod tie_tests {
    use super::*;
    use crate::controller::ties;
    use crate::grid::tie_fixture::{ground_y, twin_ground, AREA};
    use crate::grid::{Body, OffMeshLinks, STANDING_JUMP_M};

    const TILT: f32 = 0.1;

    /// [tie-safe] A lead of a link's window flown from a ground laid twice (`tie_fixture`) onto a 1 m top: it lands in the
    /// order that meets the face a body walks on first, and has no run-up in the other. Settled, it does not land (the
    /// window is cut there), one play played again and decided; on the ground laid once it lands and the rule decides nothing.
    #[test]
    fn a_lead_that_lands_in_one_order_of_a_tie_does_not_land() {
        let body = Body { rim_jumps: true, exe_collision: true, start_witness: true, max_jump: STANDING_JUMP_M, ..Body::client() };
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (grid, _) = WalkGrid::build_kept_with_links(&twin_ground(TILT, 1.0, false), AREA, 0.25, body, &start, &start, OffMeshLinks::Gaps);
        // The pass runs before the build packs the grid: its tables empty.
        let grid = grid.memo_unpacked();
        let (caster, s) = body.controller();
        let world = Collision::build(&twin_ground(TILT, 1.0, true)).with_caster(caster);
        let a = grid.locate(Vec3::new(4.6, ground_y(TILT, 3.1), 3.1), 0.3).expect("a floor by the top");
        let top = grid.locate(Vec3::new(5.4, 1.0, 3.1), 0.3).expect("a floor on the top");
        let link = |kind: Kind, lead: f32| WindowLeadsLink { from: a, to: top, drop: false, way: (1.0, 0.0), aim: Aim::STRAIGHT, kind, lead };
        let lands = |world: &Collision, w: &WindowLeadsLink| grid.lead_lands_on(w, 0.0, world, &s, &|_| ());
        // The first press the orders part on.
        let w = [Kind::Walk, Kind::Sprint]
            .into_iter()
            .flat_map(|kind| (0..=14).map(move |tenths| (kind, tenths as f32 / 10.0)))
            .map(|(kind, lead)| link(kind, lead))
            .find(|w| {
                let plays = [0u8, 1].map(|order| ties::raw(order, || lands(&world, w)));
                plays[0] != plays[1]
            })
            .expect("a press that lands in one order alone");
        assert_eq!(ties::counted(ties::Site::Leads, || lands(&world, &w)), (false, 1, 1), "{w:?}");
        let once = Collision::build(&twin_ground(TILT, 1.0, false)).with_caster(caster);
        let (landed, _, decided) = ties::counted(ties::Site::Leads, || lands(&once, &w));
        assert!(landed && decided == 0, "{w:?}");
    }
}
