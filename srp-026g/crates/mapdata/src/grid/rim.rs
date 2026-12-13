//! [A364 C2 rows 11/12, A385] The rim jumps ([`Body::rim_jumps`]): jumps up a ledge, or across a gap, to a top higher than the
//! Jump and gap links reach, each flown on the exact tick ([`crate::controller::jump`]) over the presses a client can make, made
//! a GapJump link carrying the press that lands most robustly and its share, and not made where none lands.
//!
//! The client's air branch never steps up (`player_step` 0x7BF26: the jump branch has no `step_up`; 0.0000 m over the clip in
//! 2,245 flights): a top over the clip's apex is got onto when the capsule's round bottom comes to rest on its edge as the clip
//! comes down and the ground steps after `end_jump` climb the rest, and only from a run-up (exactness `notes-mapflights.md` §2 C,
//! Chemical Plant's deck: walking 44 of 396, sprint 143 of 424, standing 0 of 396). Whether it does depends on the edge's
//! shape and where the jump is pressed, so no rule of heights says it: each link is flown.
//!
//! The presses (A385-FORMAT, `private/pvb-343-check/nav-builder2-20261112/A385-FORMAT.md`, signed by nav-motor and nav-builder,
//! the client claims VERIFIED by exactness 2026-11-14): the short jump from the walk at the body's cap and the sprint jump from
//! the sprint (all [`jump::sprint_variants`]: the leg and the prepare's phase are the client's, so a sprint press lands only when
//! every variant does), each from the exactness rig's run-up ([`crate::motion::flights::run_up_to`]) and pressed at each of the gap links' leads
//! ([`gap_leads`], the built file's range) before the take-off floor's centre, the keys let go at the landing. A press lands
//! when the body lands on a floor up from the take-off ([`WalkGrid::rim_lands_on`]) and stays there. Of the presses that land, the
//! link carries the one whose neighbourhood ([`jump::neighbourhood`]: the motor's measured spread of lead, side and heading,
//! the world 1-2 cm off, the bots' fastest kit) lands most ([`Share`]); a walking press on a tie. The share prices the link
//! ([`WalkGrid::link_cost`]); nothing is cut (the owner, 2026-11-13: the bots are taught the press, the path is not taken
//! away). Made after the erosion, with no press from a floor only a crouched body fits (a jump is never pressed from a crouch:
//! the jump's gate 0x2FBDC0 -> 0x2FC230 reads `on_ground` 0x7EF90, false for a crouched capsule, exactness 2026-11-14), and
//! before the reach, so a top only a rim jump gets to is kept.
use super::gap::{self, Aim, GridWay, OffLink, PressLead, Share, Takeoff};
use super::{LinkKind, NodeId, WalkGrid, Wide, DIRS, NONE, RIM_REACH_M};
use crate::controller::jump::{self, FlightStep, Kind, Kits, Neighbour};
use crate::controller::tick::Settings;
use crate::controller::{ties, Collision};
use crate::math::Vec3;
use crate::digest::Digest128;
use super::memo::{Codec, Memo, MemoCodec, MemoInput, Mode, Site, StableIds, Windows};

/// A flight lands when the feet end within this of the landing floor's height, metres (the walk check's [`super::controlled`]
/// arrival band, `AT_HEIGHT_M`).
pub const LAND_HEIGHT_M: f32 = 0.2;

/// What the rim pass did ([`super::BuildStats`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RimStats {
    /// Rim jumps flown …
    pub tried: usize,
    /// [C2 rows 11/12, S2] … of them plain Jump links ([`WalkGrid::flown_jump`]) …
    pub jumps_flown: usize,
    /// … and of those, replaced by the flown link (a press landed on the Jump link's own top that a body with no sprint takes
    /// too) …
    pub jumps_replaced: usize,
    /// [S2] … or kept beside it: the best presses that land on its top need the sprint and carry no walking press, but a slow
    /// press lands there too ([`Made::walker_lands`]), so the Jump link stays the way of a body with no sprint (S6's per-state
    /// choice prices both) …
    pub jumps_beside: usize,
    /// [S2] … and of the replaced, those only sprint presses land on the top of (no walking or slow press does): a body with
    /// no sprint has no way up there by the flights …
    pub jumps_sprint_only: usize,
    /// … or cut: no client press, straight or aimed, lands on its top (as a rim jump no press lands is not made) …
    pub jumps_cut: usize,
    /// … except those kept as a floor's only way in or back (`cut_keeping_reach`, [`super::Body::keep_last_resorts`]: a pit's
    /// way out).
    pub jumps_kept: usize,
    /// … made with a walking press …
    pub walked: usize,
    /// … with a sprint press …
    pub sprinted: usize,
    /// … and with a slow press ([`Kind::Slow`]); the rest no press made.
    pub slowed: usize,
    /// Of the made, those whose presses land on another floor of the top than the one tried: the link goes to the floor reached.
    pub retargeted: usize,
    /// Of the sprint-made, those that carry a walking press too ([`OffLink::walk`]).
    pub with_walk: usize,
    /// The made links by share: under 0.2, 0.2 to 0.6, 0.6 and over (owner-5's knife-edge / middle / robust classes).
    pub by_share: [usize; 3],
    /// [A385 rule (d)] Risers flown ([`WalkGrid::riser`]: Walk links up [`super::Body::walked_step`] or more) …
    pub risers: usize,
    /// … got up by a walking press …
    pub risers_walked: usize,
    /// … by a sprint press …
    pub risers_sprinted: usize,
    /// … and by a slow press; the rest no press gets up ([`Riser::NoPress`]).
    pub risers_slowed: usize,
    /// The pressed risers by share, as [`Self::by_share`].
    pub risers_by_share: [usize; 3],
    /// [S1] Of the made rim links, those that carry a sprint climb ([`Takeoff::Climb`]).
    pub climbed: usize,
    /// [S1] Of the pressed risers, those climbed at a sprint.
    pub risers_climbed: usize,
    /// [R83] Rim jumps no press on the line made, one of whose flights came near the top ([`RimPress::near`]), flown again with
    /// the aimed presses ([`AIMS`]) …
    pub aimed_tried: usize,
    /// … made by one …
    pub aimed_made: usize,
    /// … in this many flights (in [`Self::flights`] too).
    pub aimed_flights: usize,
    /// [item 10] Rim jumps the aimed presses did not make either, where a let-go sprint flight of the line's or the aimed presses
    /// came to rest on the ground under the top ([`RimPress::under`], [`AimedSweep::under`]), flown again with the forward key held after the landing ([`Kind::SprintHeld`] at
    /// [`HELD_LEADS`], straight and at each of [`AIMS`]) …
    /// ([item 10b] or that an aimed press made at share 0, the same bound) …
    pub held_tried: usize,
    /// … made by one (its link: [item 10b] over a share-0 aimed press only at a higher share) …
    pub held_made: usize,
    /// … in this many flights (in [`Self::flights`] too).
    pub held_flights: usize,
    /// [item 10b] Rim jumps the aimed presses made at share 0 (one exact press, no neighbour lands) …
    pub aimed_share0: usize,
    /// … of them flown again with the held sprints (a let-go sprint rested under the top) …
    pub held_over_share0: usize,
    /// … and of those, the links a held sprint at a higher share replaced.
    pub held_replaced: usize,
    /// [row 5] Made rim links whose take-off floor only a crouched body fits ([`WalkGrid::can_stand`]) …
    pub crouched_takeoffs: usize,
    /// … flown again from the standing floor behind it on the line ([`WalkGrid::standing_behind`]) and moved there …
    pub reanchored: usize,
    /// … or kept where they were: no standing floor behind, or no press from it lands (teach, do not cut).
    pub reanchor_kept: usize,
    /// Flights flown.
    pub flights: usize,
}

/// [R83] The aims flown at a rim jump no press on the line makes and one of whose flights came near the top (`R83-FORMAT.md`,
/// the bounded sweep), as (side, turn) in [`Aim::STEP`]s: the side 0.3 m or 0.15 m with the heading turned 0.2 or 0.3 rad,
/// the side 0.15 m straight, the heading turned 0.3 rad, every sign. Every proven row's press is one of them
/// (`a385-lost-links-client-truth.md` §1, the exe's tick): R83 (-0.3, 0.2) = (-6, 4), R94 (-0.3, -0.3) = (-6, -6), R95
/// (0.3, 0.2) = (6, 4), R85 (0.15, -0.3) = (3, -6), R98 (0.15, 0.2) = (3, 4); and the side 0.3 m straight, Mamayev Kurgan
/// day_2's gap jump from the rock pile onto the 1.80 m box (sprint at lead 0.0, side 0.3 = (6, 0); at lead 0.1, side 0.15 =
/// (3, 0): 6 of 7 replayed in the exe rest on the top, owner-5 `owner-5-mamayev-box-press-20261115.md`); and the heading
/// turned 0.1 rad, straight or with the side 0.15 m: Mamayev Kurgan day_4's top at (-38.15, 35.88, 84.13) on the grid's
/// diagonal, a sprint at lead 0.0, side 0.15, turn 0.1 = (3, 2) (all six variants rest on the top: the port on the game's shapes;
/// the exe on the export in both tie orders seen; owner-5 `owner-5-item10-old-runup-edges-20261115.md`). Flown in this order; the best share wins, the first on a tie.
pub const AIMS: [(i8, i8); 28] = [
    (-6, 4),
    (-6, -4),
    (6, 4),
    (6, -4),
    (-6, 6),
    (-6, -6),
    (6, 6),
    (6, -6),
    (-3, 4),
    (-3, -4),
    (3, 4),
    (3, -4),
    (-3, 6),
    (-3, -6),
    (3, 6),
    (3, -6),
    (-3, 0),
    (3, 0),
    (-6, 0),
    (6, 0),
    (-3, 2),
    (-3, -2),
    (3, 2),
    (3, -2),
    (0, 2),
    (0, -2),
    (0, 6),
    (0, -6),
];

/// [R83] The leads an aimed press is flown at, m, a walk and a sprint at each: every proven row's lead is one (R98's walk at
/// the take-off's centre, [`gap::PRESS_LEAD_LOWEST_M`]; R94's sprint at 0.1; R94's kit walk and R95 at 0.3; R85 at 0.7; R83
/// at 1.2), with the gap leads 0.6, 1.0 and 1.4. Not 0.2: Mamayev Kurgan day_4's top along (0, -1) at lead 0.2 rests only at
/// turn 0.2 (0.18 and 0.22 miss: a knife edge), owner-5; the diagonal (3, 2) at the lowest lead carries that top.
pub const AIMED_LEADS: [f32; 8] = [gap::PRESS_LEAD_LOWEST_M, 0.1, 0.3, 0.6, 0.7, 1.0, 1.2, 1.4];

/// [item 10] The leads a held sprint ([`Kind::SprintHeld`]) is flown at, m: [`AIMED_LEADS`] and the line presses' last,
/// [`gap::GAP_PRESS_MAX_M`] (Rudnya day 2's press is at 1.6 m, its window 1.50 to 1.62, owner-5
/// `owner-5-item10-old-runup-edges-20261115.md` §2).
pub const HELD_LEADS: [f32; 9] = [gap::PRESS_LEAD_LOWEST_M, 0.1, 0.3, 0.6, 0.7, 1.0, 1.2, 1.4, gap::GAP_PRESS_MAX_M];

/// [R83] A flight came near a rim jump's top when one of its steps was within this of the top floor's height, below or above,
/// m, and within [`NEAR_FLAT_M`] of its centre across: the bound of the aimed presses' sweep (a cost bound, not a claim of the
/// client's).
pub const NEAR_HEIGHT_M: f32 = 0.5;
/// [R83] See [`NEAR_HEIGHT_M`], m.
pub const NEAR_FLAT_M: f32 = 1.0;

/// [R83] What [`WalkGrid::best_press_with`] found: the links made, the flights flown, and whether a flight came near the top
/// ([`NEAR_HEIGHT_M`]).
#[derive(Clone, Debug, Default)]
pub(super) struct RimPress {
    pub(super) made: Vec<Made>,
    /// [body physics S5b] L1: the links to the other tops the jumps land and stay on ([`WalkGrid::best_press_with`]), apart from
    /// step 2's [`Self::made`]: the gap passes judge a group by step 2's floors alone.
    pub(super) others: Vec<Made>,
    pub(super) flights: usize,
    pub(super) near: bool,
    /// [item 10] Whether a let-go sprint flight came to rest on the ground under the top: within the client's step
    /// ([`Settings::step_height`]: what held walk steps climb) under it and over [`LAND_HEIGHT_M`] under it, within
    /// [`NEAR_FLAT_M`] of its centre across (the held sweep's bound, [`held_of`]).
    pub(super) under: bool,
    /// [tie-safe] The links the content order's own play makes onto its own step 2's floors ([`finish_press`]): what a line
    /// with no link may open is the content order's to say ([`opens_sweeps`], the gap passes' flows, [`held_flown`]). A link
    /// the settling took away opens no sweep the content order never flew: a link made there would be one it does not have,
    /// priced over its own line press. [`Self::near`] and [`Self::under`] are the content order's own play's too.
    pub(super) own: Vec<Made>,
}

/// [R83] What [`WalkGrid::best_aimed`] found: the best aimed link, the flights flown, and [item 10] whether a let-go sprint
/// flight of the sweep came to rest under the top ([`RimPress::under`]).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct AimedSweep {
    pub(super) made: Option<Made>,
    pub(super) flights: usize,
    pub(super) under: bool,
    /// [tie-safe] The best aimed link of the content order's own play ([`RimPress::own`], [`aimed_of`]).
    pub(super) own: Option<Made>,
}

/// A press that lands: its gait and lead, the floor it lands on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Landing {
    kind: Kind,
    lead: f32,
    to: NodeId,
}

/// [A385 rule (d)] How a body jumps up a riser (a Walk link rising [`super::Body::walked_step`] or more,
/// [`super::WalkGait::SprintOrJump`]), flown as a rim jump (A385-FORMAT §5): the press the most of whose neighbourhood lands
/// on the riser's top and its share, or no press gets up it (priced as a share of 0, [`Share::failed_tries`]; a sprinting body
/// still steps up it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Riser {
    /// A short jump or a sprint jump ([`Takeoff::Press`], [`Takeoff::Sprint`]; never a walk-off) and its share.
    Pressed { press: Takeoff, share: Share },
    /// No flown press lands on the top.
    NoPress,
}

impl Riser {
    /// The share that prices it: a pressed riser's own, none (0 of the neighbourhood) for one no press gets up.
    pub fn share(self) -> Share {
        match self {
            Riser::Pressed { share, .. } => share,
            Riser::NoPress => Share::landed(0),
        }
    }

    /// [F1b] This riser (read from its record's count) with the masks table's `bits` ([`Share::with_bits`]); None when they
    /// disagree. One no press gets up has no bits.
    pub(super) fn with_bits(self, bits: u16) -> Option<Self> {
        match self {
            Riser::Pressed { press, share } => share.with_bits(bits).map(|share| Riser::Pressed { press, share }),
            Riser::NoPress => (bits == 0).then_some(Riser::NoPress),
        }
    }

    /// [F1b] Where its press lands from ([`Share::window`], on the riser's line); None for one no press gets up.
    pub fn window(self) -> Option<gap::TakeoffWindow> {
        match self {
            Riser::Pressed { press, share } => share.window(press, Aim::STRAIGHT),
            Riser::NoPress => None,
        }
    }

    /// The run a failed try walks again ([`Takeoff::run_up_m`]); a walking press's for one no press gets up (the motor's
    /// riser press is a walking one).
    pub fn run_up_m(self) -> f32 {
        match self {
            Riser::Pressed { press, .. } => press.run_up_m(),
            Riser::NoPress => Takeoff::Press(PressLead::from_metres(gap::GAP_PRESS_MIN_M)).run_up_m(),
        }
    }

    /// In a built file: the press's centimetres ([`Takeoff`]'s, 0 for none) and the share's byte.
    pub(super) fn bytes(self) -> (u16, u8) {
        match self {
            Riser::Pressed { press, share } => (press.centimetres(), share.byte()),
            Riser::NoPress => (0, 0),
        }
    }

    /// From a built file's press and share: None when they are no riser's (a walk-off press, a press out of the built range, a
    /// share that is no count of the neighbourhood or is not flown, a no-press riser with a share).
    pub(super) fn from_bytes(cm: u16, share: u8) -> Option<Self> {
        let share = Share::from_byte(share).filter(|s| s.flown().is_some())?;
        match Takeoff::from_centimetres(cm) {
            Takeoff::WalkOff => (share == Share::landed(0)).then_some(Riser::NoPress),
            press => Self::flies(press).then_some(Riser::Pressed { press, share }),
        }
    }

    /// Whether the riser's press and share match what [`Self::from_bytes`] accepts on read.
    pub(super) fn riser_round_trips(self) -> bool {
        match self {
            Riser::NoPress => true,
            Riser::Pressed { press, share } => Self::flies(press) && share.flown().is_some(),
        }
    }

    /// Whether `press` is one [`WalkGrid::fly_risers`] flies: a walking or a sprint press at a lead of [`gap_leads`]
    /// ([`gap::GAP_PRESS_MIN_M`] to [`gap::GAP_PRESS_MAX_M`], straight: a riser has no aimed sweep, so not
    /// [`PressLead::is_valid`]'s floor, which is an aimed rim press's), a slow press, or a sprint climb ([`presses`]). Never a
    /// walk-off, a held sprint or a release: no riser press flies them.
    fn flies(press: Takeoff) -> bool {
        let in_leads = |lead: PressLead| (gap::GAP_PRESS_MIN_M - 1e-3..=gap::GAP_PRESS_MAX_M + 1e-3).contains(&lead.metres());
        match press {
            Takeoff::Press(lead) | Takeoff::Sprint(lead) => in_leads(lead),
            Takeoff::Slow { .. } | Takeoff::Climb => press.is_valid(),
            Takeoff::WalkOff | Takeoff::WalkOffCrouched | Takeoff::SprintHeld(_) | Takeoff::Release { .. } => false,
        }
    }
}

/// A rim link made: where it goes, its press and share, and a sprint link's walking press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Made {
    pub(super) to: NodeId,
    pub(super) press: Takeoff,
    pub(super) share: Share,
    pub(super) walk: Option<(PressLead, Share)>,
    /// [R83] Where its press is aimed ([`Aim::STRAIGHT`]: on the link's line).
    pub(super) aim: Aim,
    /// [S2] Whether a press a body with no sprint plays (a walking or a slow one, [`Kind::Walk`], [`Kind::Slow`]) lands on `to`
    /// too, whatever press won: [`Self::walk`] carries a walking press only, so a slow one that lands shows here alone.
    pub(super) walker_lands: bool,
}

/// What the rim pass made of its jumps ([`WalkGrid::fly_rim_jumps`]): its stats, the jumps no press made as (take-off, landing),
/// and [C2 rows 11/12/14] the plain Jump links no press lands on the top of as (take-off, way, 0), for the caller's cut.
pub(super) type RimFlown = (RimStats, Vec<(NodeId, NodeId)>, Vec<(u32, usize, f32)>);

impl WalkGrid {
    /// The floor under `feet`: in the feet's own cell (the feet within half a cell of its centre on both axes, the grid's own
    /// test), the one within [`LAND_HEIGHT_M`] of the feet's height, the nearest in height; where that cell has none, the floor
    /// within [`LAND_HEIGHT_M`] whose centre is nearest across, within the capsule's radius ([`super::Body::radius`]): a body
    /// stands on a top over a cell the grid has no floor in at that height (the erosion's, or a top one cell wide). Chemical
    /// Plant (-64.71, 7.58, 45.97): a walking press let go at its landing rests there, on the 7.625 strip (one cell row, its
    /// floors' centres at z 45.625, 0.35 m across), its own cell's floors 12.2 m up.
    pub(super) fn floor_under(&self, feet: Vec3) -> Option<NodeId> {
        // [A389] On a `walk` face the body is on the floor anywhere down the face in the cell ([`super::Body::walk_face_stands`]).
        let near = |f: NodeId| self.stand_gap(f, feet.y) <= LAND_HEIGHT_M;
        let i = ((feet.x - self.x0) / self.cell).floor() as i32;
        let k = ((feet.z - self.z0) / self.cell).floor() as i32;
        let cell = self.cell_index(i, k)?;
        let own = (self.start[cell]..self.start[cell + 1])
            .filter(|&f| near(f))
            .min_by(|&p, &q| self.stand_gap(p, feet.y).total_cmp(&self.stand_gap(q, feet.y)));
        if own.is_some() {
            return own;
        }
        let r = self.body.radius;
        let reach = (r / self.cell).ceil() as i32;
        let across = |f: NodeId| self.position(f).distance_xz(feet);
        (-reach..=reach)
            .flat_map(|dk| (-reach..=reach).map(move |di| (di, dk)))
            .filter_map(|(di, dk)| self.cell_index(i + di, k + dk))
            .flat_map(|c| self.start[c]..self.start[c + 1])
            .filter(|&f| near(f) && across(f) <= r)
            .min_by(|&p, &q| across(p).total_cmp(&across(q)))
    }

    /// The floor a flight's `steps` (keys let go at the landing, [`jump::STAY_KEYS`]) from the take-off floor `a` lands on and
    /// stays on (A385-FORMAT §1): its landing ([`jump::landing_and_rest`]: the first step out of the jump on the ground,
    /// `on_ground` 0x7EF90) over a top floor ([`Self::floor_under`]: up from `a`, higher than a step, the walk's own climb, and
    /// not one `a` has a link to, `linked`), the body on the ground from there to its rest, and at rest over a top floor too: the
    /// floor it rests on, where the link goes. On a sloped or stepped top the ground steps after the landing climb on (Rudnya
    /// (33.26, 24.26, -85.21): out of the jump over the 24.39 floor, at rest on the 24.67 one beside it). Not where a straight
    /// walk on ends: a bot that has landed follows its route (Vector Laboratory's ledge by the shelf, (23.76, 25.39, -28.8), is
    /// landed on, then walked off its far end by a straight walk); and on the floor the body is on, whichever of the top it is
    /// (Vector Laboratory's (-23.72, 23.18, -22.0): a jump meant for the floor at 23.49 stops on the one at 23.18 beside it), any
    /// floor up from the take-off (Vector Laboratory's (-45.35, 25.61, 4.93), 0.88 m over the take-off at 24.73: no fixed height).
    /// [rule A] Up from `base`: the take-off's height, or the edge's for a jump from back down a slope ([`Self::rim_base`]).
    pub(super) fn rim_lands_on(&self, steps: &[FlightStep], base: f32, linked: &[NodeId]) -> Option<NodeId> {
        let up = base + self.body.step;
        let onto = |feet: Vec3| self.floor_under(feet).filter(|&g| self.height[g as usize] > up && !linked.contains(&g));
        if !steps.iter().any(|f| f.in_jump) {
            return self.climb_end(steps).filter(|&g| self.height[g as usize] > up && !linked.contains(&g));
        }
        let (_, rest) = jump::landing_and_rest(steps, |f| onto(f.feet).is_some())?;
        onto(rest.feet)
    }

    /// [A385 rule (d)] The floor a flight's `steps` up the riser to `b` lands on and stays on: `b` when its landing (as
    /// [`Self::rim_lands_on`]'s, the first step out of the jump on the ground) is over a floor of `b`'s level (within
    /// [`LAND_HEIGHT_M`]) in the feet's own cell, the body on the ground from there to its rest, and at rest on that level.
    pub(super) fn riser_lands_on(&self, steps: &[FlightStep], b: NodeId) -> Option<NodeId> {
        let level = self.height[b as usize];
        let onto = |feet: Vec3| self.floor_under(feet).filter(|&g| (self.height[g as usize] - level).abs() <= LAND_HEIGHT_M);
        if !steps.iter().any(|f| f.in_jump) {
            return self.climb_end(steps).filter(|&g| (self.height[g as usize] - level).abs() <= LAND_HEIGHT_M).map(|_| b);
        }
        let (landing, rest) = jump::landing_and_rest(steps, |f| onto(f.feet).is_some())?;
        onto(landing.feet)?;
        onto(rest.feet).map(|_| b)
    }

    /// The press that gets a body from the take-off floor `a` up toward the floor `b` along `way`, among the leads `leads` (metres
    /// before the take-off) and both gaits (A385-FORMAT §3), and the flights flown; `lands` is the floor a flight lands and
    /// stays on ([`Self::rim_lands_on`], [`Self::riser_lands_on`]):
    ///
    /// 1. each (gait, lead) is flown ([`crate::motion::flights::press_flights_stay`] at the press itself): the floors its flights land on;
    /// 2. the link goes to `b` when some jump lands there, else to the floor the most jumps land on (re-targeted: the link
    ///    goes where the body lands), the lowest id on a tie; [S1] the sprint climbs compete on that floor when one lands
    ///    there, else make a second link to their own floor, chosen the same way among them;
    /// 3. each press onto that floor is scored by its neighbourhood ([`jump::neighbourhood`]; its lead row reuses step 1's
    ///    flights): a neighbour counts when every one of its flights lands and stays on a top floor, whichever (a neighbour's
    ///    rest spreads over the top's cells and levels: Chemical Plant R9, 13 of 14 up in the exe's tick, 6 on the press's own
    ///    floor, owner-5 `a385-lost-links-client-truth.md` §3), and the link carries the highest share; on a tie a walking press, then the lead nearest the middle of that
    ///    gait's leads onto the floor; a sprint link also carries the best walking press onto it ([`Made::walk`]), for a body
    ///    the client refuses the sprint.
    ///
    /// Empty when no press lands.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn best_press(
        &self,
        world: &Collision,
        s: &Settings,
        a: NodeId,
        b: NodeId,
        way: (f32, f32),
        leads: &[f32],
        lands: impl Fn(&[FlightStep]) -> Option<NodeId>,
        kits: Kits,
        ground: jump::Ground,
    ) -> RimPress {
        self.best_press_with(world, s, a, b, way, &presses(leads), Aim::STRAIGHT, lands, kits, ground, None)
    }

    /// [R83] The best aimed press from `a` toward `b` along `way` (`R83-FORMAT.md`): the walk and the sprint at [`AIMED_LEADS`] at
    /// each of [`AIMS`] ([`Self::best_press_with`]), the best share, the first aim on a tie; with the flights flown. For the rim
    /// jumps and [A389]'s gap links no press on the line makes.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn best_aimed(
        &self,
        world: &Collision,
        s: &Settings,
        a: NodeId,
        b: NodeId,
        way: (f32, f32),
        lands: &impl Fn(&[FlightStep]) -> Option<NodeId>,
        kits: Kits,
        ground: jump::Ground,
    ) -> AimedSweep {
        let presses = aimed_presses();
        let bar = SweepBar::default();
        let ps: Vec<RimPress> =
            aimed_aims().into_iter().map(|aim| self.best_press_with(world, s, a, b, way, &presses, aim, lands, kits, ground, Some(&bar))).collect();
        aimed_of(ps)
    }

    /// [`Self::best_press`] over `presses` (each kind with its leads), every press and neighbour aimed by `aim` ([R83]: its
    /// press point moved `aim`'s side to the way's right and its heading turned by `aim`'s turn, [`jump::press_point`],
    /// [`crate::motion::flights::press_flights_stay`]).
    /// [incremental grids (a)] It is [`Self::scan_press_with`] (every flight at the grid body's cap), the fastest kit's flight of
    /// each scored press ([`Self::fly_fast`]) and [`Self::finish_press`] (the choices): the memo keeps the first apart from the
    /// second, so a change of the bots' fastest kit flies only the second again.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn best_press_with(
        &self,
        world: &Collision,
        s: &Settings,
        a: NodeId,
        b: NodeId,
        way: (f32, f32),
        presses: &[(Kind, Vec<f32>)],
        aim: Aim,
        lands: impl Fn(&[FlightStep]) -> Option<NodeId>,
        kits: Kits,
        ground: jump::Ground,
        bar: Option<&SweepBar>,
    ) -> RimPress {
        let scan = self.scan_press_with(world, s, a, b, way, presses, aim, &lands, kits.body, ground, bar);
        let fast: Vec<FastOut> = scan.fast.iter().map(|&r| self.fly_fast(world, s, a, way, aim, r, &lands, kits, ground)).collect();
        finish_press(&scan, &fast)
    }

    /// [incremental grids (a)] The fastest kit's flight of one scored press ([`FastReq`]), as [`Self::scan_press_with`]'s step 3
    /// would fly its neighbour [`Neighbour::fastest`]: aimed by `aim`, not flown from a crouch-only press point, landing when every
    /// one of its flights rests on the press's top ([`Self::own_top`]).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fly_fast(
        &self,
        world: &Collision,
        s: &Settings,
        a: NodeId,
        way: (f32, f32),
        aim: Aim,
        r: FastReq,
        lands: &impl Fn(&[FlightStep]) -> Option<NodeId>,
        kits: Kits,
        ground: jump::Ground,
    ) -> FastOut {
        // [tie-safe] Settled: a flight that lands in one order of a tie's contacts and not in the other does not land. The
        // content order's own landing goes beside it ([`FastOut::content`]).
        let (settled, content) = ties::settled_with_content(
            ties::Site::Fast,
            2,
            || self.fly_fast_played(world, s, a, way, aim, r, lands, kits, ground),
            |x, y| x.lands == y.lands,
            |x, _| FastOut { lands: false, ..x },
        );
        FastOut { content: content.lands, ..settled }
    }

    /// [`Self::fly_fast`]'s flight as played once, in the thread's order.
    #[allow(clippy::too_many_arguments)]
    fn fly_fast_played(
        &self,
        world: &Collision,
        s: &Settings,
        a: NodeId,
        way: (f32, f32),
        aim: Aim,
        r: FastReq,
        lands: &impl Fn(&[FlightStep]) -> Option<NodeId>,
        kits: Kits,
        ground: jump::Ground,
    ) -> FastOut {
        let takeoff = self.position(a);
        let n = fastest_neighbour();
        let n = Neighbour { side: n.side + aim.side_m(), turn: n.turn + aim.turn_rad(), ..n };
        let at = jump::press_point(takeoff, way, r.lead, n);
        if self.floor_under(at).is_some_and(|f| !self.can_stand(f)) {
            return FastOut::default();
        }
        let began = super::profile::on().then(std::time::Instant::now);
        // [builder cuts] Every flight must rest on the press's top: a sprint's variants after the first that does not are not
        // flown (`motion::flights::press_flights_land`).
        let on_top = |st: &[FlightStep]| lands(st).is_some_and(|g| self.own_top(r.to, g));
        let out = match crate::motion::flights::press_flights_land(world, s, takeoff, way, r.kind, r.lead, n, kits, ground, &on_top) {
            None => FastOut::default(),
            Some(l) => {
                if began.is_some() {
                    super::profile::add(super::profile::FAST_AFTER_FAIL, l.after_fail as u64, 0);
                }
                FastOut { lands: l.all, flights: l.flights, content: l.all }
            }
        };
        if let Some(began) = began {
            super::profile::add(super::profile::FAST, 1, super::profile::nanos(began));
        }
        out
    }

    /// [incremental grids (a)] [`Self::best_press_with`]'s flights at the grid body's walk cap `body_cap` (steps 1 and 2, and step
    /// 3's every neighbour but the fastest kit's), the fastest kit's flight of each scored press left as a [`FastReq`]. Its
    /// choices are [`finish_press`]'s. The kits it flies have no fastest cap (NaN): a flight of it that read one would land
    /// nowhere and show in the tests.
    ///
    /// [tie-safe] Each flight is settled ([`crate::controller::ties`]): a press's own flights, a neighbour's and a run-up's
    /// rest that met a tie turning on the order of its contacts are played again in the order turned round, and where the two
    /// differ the flight lands nowhere ([`OwnFlown::unsettled`]), the neighbour does not land, the rest is off the take-off's
    /// floor. The scan over them reads nothing else of the world.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn scan_press_with(
        &self,
        world: &Collision,
        s: &Settings,
        a: NodeId,
        b: NodeId,
        way: (f32, f32),
        presses: &[(Kind, Vec<f32>)],
        aim: Aim,
        lands: &impl Fn(&[FlightStep]) -> Option<NodeId>,
        body_cap: f32,
        ground: jump::Ground,
        bar: Option<&SweepBar>,
    ) -> PressScan {
        let kits = Kits { body: body_cap, fastest: f32::NAN };
        // [builder profile] The scan's start and the thread's counts then (`SRP_GRID_PROFILE`; reads clocks only).
        let prof = super::profile::on().then(|| (std::time::Instant::now(), super::profile::snapshot()));
        let mut fast: Vec<FastReq> = Vec::new();
        let takeoff = self.position(a);
        let own = jump::neighbourhood()[0];
        let mut flights = 0;
        let (top, top_at) = (self.height[b as usize], self.position(b));
        let mut near = false;
        let mut under = false;
        // Rule (e): no jump is pressed from a crouch (the jump's gate 0x2FBDC0 -> 0x2FC230 reads `on_ground` 0x7EF90, false for a
        // crouched capsule): a press whose press point is over a floor only a crouched body fits ([`WalkGrid::can_stand`]) is not
        // flown and does not land. The press point, not the take-off floor: the body presses `lead` back and flies over the
        // take-off, which may be under the top's overhang (Mamayev Kurgan: 17,363 of 48,606 rim take-offs are crouch-only floors).
        let fly = |kind: Kind, lead: f32, n: Neighbour| {
            let n = Neighbour { side: n.side + aim.side_m(), turn: n.turn + aim.turn_rad(), ..n };
            let at = jump::press_point(takeoff, way, lead, n);
            if self.floor_under(at).is_some_and(|f| !self.can_stand(f)) {
                return None;
            }
            crate::motion::flights::press_flights(world, s, takeoff, way, kind, lead, n, kits, ground)
        };
        // [builder cuts] A step-3 neighbour: whether every one of its flights `ok`, as `fly` then `all` (the crouch rule the same),
        // a sprint's variants after the first that fails not flown (`motion::flights::press_flights_land`).
        let fly_land = |kind: Kind, lead: f32, n: Neighbour, ok: &dyn Fn(&[FlightStep]) -> bool| {
            let n = Neighbour { side: n.side + aim.side_m(), turn: n.turn + aim.turn_rad(), ..n };
            let at = jump::press_point(takeoff, way, lead, n);
            if self.floor_under(at).is_some_and(|f| !self.can_stand(f)) {
                return (None, false);
            }
            // [tie-safe] Settled: a neighbour that lands in one order of a tie's contacts and not in the other does not land. With
            // it, whether it lands in the content order's own play.
            let (settled, content) = ties::settled_with_content(
                ties::Site::Neighbour,
                2,
                || crate::motion::flights::press_flights_land(world, s, takeoff, way, kind, lead, n, kits, ground, ok),
                |x, y| x.map(|l| l.all) == y.map(|l| l.all),
                |x, _| x.map(|l| crate::motion::flights::Landed { all: false, ..l }),
            );
            (settled, content.is_some_and(|l| l.all))
        };
        // [tie-safe] A neighbour of a press only the content order lands ([`Lost`]): its play in the content order alone.
        let fly_content = |kind: Kind, lead: f32, n: Neighbour, ok: &dyn Fn(&[FlightStep]) -> bool| {
            let n = Neighbour { side: n.side + aim.side_m(), turn: n.turn + aim.turn_rad(), ..n };
            let at = jump::press_point(takeoff, way, lead, n);
            if self.floor_under(at).is_some_and(|f| !self.can_stand(f)) {
                return false;
            }
            ties::plain(|| crate::motion::flights::press_flights_land(world, s, takeoff, way, kind, lead, n, kits, ground, ok)).is_some_and(|l| l.all)
        };
        // Step 1: every press at the press itself: the floors its flights land on (one, or one per sprint variant).
        let mut flown: Vec<(Kind, f32, Vec<Option<NodeId>>)> = Vec::new();
        let own_flown = |kind: Kind, lead: f32| {
            fly(kind, lead, own).map(|fl| OwnFlown {
                // [R83] Whether a flight came near the top, the aimed sweep's bound.
                near: fl.iter().flatten().any(|f| (f.feet.y - top).abs() <= NEAR_HEIGHT_M && f.feet.distance_xz(top_at) <= NEAR_FLAT_M),
                // [item 10] Whether a let-go sprint came to rest under the top, the held sweep's bound.
                under: kind == Kind::Sprint
                    && fl.iter().filter_map(|st| st.last()).any(|f| {
                        f.on_ground && (LAND_HEIGHT_M..=s.step_height).contains(&(top - f.feet.y)) && f.feet.distance_xz(top_at) <= NEAR_FLAT_M
                    }),
                floors: fl.iter().map(|st| lands(st)).collect(),
            })
        };
        // [tie-safe] The floors each press's own flights land on in the content order's own play, in `flown`'s order.
        let mut content: Vec<Vec<Option<NodeId>>> = Vec::new();
        for (kind, leads) in presses {
            for &lead in leads {
                // [tie-safe] Settled ([`OwnFlown::unsettled`]).
                let (own, own_content) = ties::settled_with_content(ties::Site::Scan, 2, || own_flown(*kind, lead), |x, y| x == y, OwnFlown::unsettled);
                let floors = own.map_or_else(Vec::new, |own| {
                    flights += own.floors.len();
                    own.floors
                });
                flown.push((*kind, lead, floors));
                // [tie-safe] What opens the aimed and held sweeps is the content order's own play's ([`RimPress::own`]).
                content.push(own_content.map_or_else(Vec::new, |own| {
                    near |= own.near;
                    under |= own.under;
                    own.floors
                }));
            }
        }
        let step1 = prof.map(|(began, _)| (super::profile::nanos(began), flights));
        // A press is a candidate when some flight of it lands: a sprint press some of whose variants land is a way a client
        // makes (the owner's rule, 2026-11-13: teach, do not cut), onto the floor the most of its variants land on; its share
        // counts only neighbours where every variant lands (A385-FORMAT §2, rule (b)), so it may be 0 (the largest price).
        let landing = |kind: Kind, lead: f32, floors: &[Option<NodeId>]| {
            let on = |f: NodeId| floors.iter().filter(|&&g| g == Some(f)).count();
            let to = floors.iter().flatten().copied().max_by_key(|&f| (on(f), std::cmp::Reverse(f)))?;
            Some(Landing { kind, lead, to })
        };
        let landings: Vec<Landing> = flown.iter().filter_map(|(kind, lead, floors)| landing(*kind, *lead, floors)).collect();
        // [tie-safe] The presses that land in the content order's own play: with those that land settled, the presses the
        // content order chooses among ([`press_onto`], [`pinned`]).
        let content_landings: Vec<Landing> = flown.iter().zip(&content).filter_map(|((kind, lead, _), floors)| landing(*kind, *lead, floors)).collect();
        // Step 2: the floors. The jumps' floor is chosen among the jumps' landings alone ([S1]: the sprint climbs, flown at
        // every lead, would outnumber them and move a jump's link off its floor; Vector Laboratory, 6 floors whose only way in
        // was such a jump), and the climb competes there when it lands there too. A climb landing on another floor makes a
        // link of its own to the floor the climbs land on.
        let floor_of = |of: &[&Landing]| {
            let count = |f: NodeId| of.iter().filter(|l| l.to == f).count();
            if count(b) > 0 { Some(b) } else { of.iter().map(|l| l.to).max_by_key(|&f| (count(f), std::cmp::Reverse(f))) }
        };
        let jumps: Vec<&Landing> = landings.iter().filter(|l| l.kind != Kind::Climb).collect();
        let climbs: Vec<&Landing> = landings.iter().filter(|l| l.kind == Kind::Climb).collect();
        let mut floors: Vec<NodeId> = floor_of(&jumps).into_iter().collect();
        if let Some(c) = floor_of(&climbs).filter(|c| !floors.contains(c) && !climbs.iter().any(|l| floors.contains(&l.to))) {
            floors.push(c);
        }
        // [press rest] Whether a press's run-up rest is on the take-off's own floor ([`WalkGrid::rest_on_takeoff`]); every press
        // rests there with the switch off.
        let backs = self.body.press_rest_centre.then(|| slow_backs(s, body_cap));
        let rest_of = |on: bool| if on { Rest::On } else { Rest::Off };
        // The settled rest, and the content order's own.
        let rest_on = |kind: Kind, lead: f32| match &backs {
            None => (Rest::Unjudged, Rest::Unjudged),
            // [tie-safe] Settled: a rest on the take-off's floor in one order of a tie's contacts alone is off it.
            Some(b) => {
                let (settled, content) =
                    ties::settled_with_content(ties::Site::PressRest, 2, || self.rest_on_takeoff(world, s, takeoff, way, aim, kind, lead, b), |x, y| x == y, |_, _| false);
                (rest_of(settled), rest_of(content))
            }
        };
        // [tie-safe] The rest of a press only the content order lands ([`Lost`]): its play in the content order alone.
        let rest_content = |kind: Kind, lead: f32| match &backs {
            None => Rest::Unjudged,
            Some(b) => rest_of(ties::plain(|| self.rest_on_takeoff(world, s, takeoff, way, aim, kind, lead, b))),
        };
        let own_plays = OwnPlays { flown: &flown, content: &content };
        // [builder cuts 3] The bound of step 3 ([`press_onto`]), off where the centre rule orders the presses; and a sweep's
        // bar ([`SweepBar`]): its first top alone, its presses not over the earlier aims beaten.
        let bound = score_bound() && backs.is_none();
        let bar = bar.filter(|_| bound && sweep_bound());
        if bar.is_some() {
            floors.truncate(1);
        }
        let made: Vec<OntoScan> = floors
            .iter()
            .map(|&to| {
                let over = bar.and_then(|b| b.0.get());
                let flies = Flies { land: &fly_land, content: &fly_content, rest: &rest_on, rest_content: &rest_content };
                let (onto, place) = press_onto(own_plays, &landings, &content_landings, to, &|g| self.own_top(to, g), lands, &flies, bound, over, &mut flights, &mut fast);
                if let (Some(bar), Some(place)) = (bar, place)
                    && bar.0.get().is_none_or(|b| place > b)
                {
                    bar.0.set(Some(place));
                }
                onto
            })
            .collect();
        // [tie-safe] The content order's own step 2 ([`RimPress::own`]): its floors by the same rule over its own landings.
        // One that is none of the settled floors is scored in the content order alone (every press on it a [`Lost`] one): it
        // makes no link ([`finish_onto`]), and says what the content order's own play made of the line.
        let content_jumps: Vec<&Landing> = content_landings.iter().filter(|l| l.kind != Kind::Climb).collect();
        let content_climbs: Vec<&Landing> = content_landings.iter().filter(|l| l.kind == Kind::Climb).collect();
        let mut content_floors: Vec<NodeId> = floor_of(&content_jumps).into_iter().collect();
        if let Some(c) = floor_of(&content_climbs).filter(|c| !content_floors.contains(c) && !content_climbs.iter().any(|l| content_floors.contains(&l.to))) {
            content_floors.push(c);
        }
        let mut made = made;
        for &to in content_floors.iter().filter(|&&c| !floors.iter().any(|&t| self.own_top(t, c))) {
            let flies = Flies { land: &fly_land, content: &fly_content, rest: &rest_on, rest_content: &rest_content };
            made.push(press_onto(own_plays, &[], &content_landings, to, &|g| self.own_top(to, g), lands, &flies, false, None, &mut flights, &mut fast).0);
        }
        // [body physics S5b] L1: a link to every other top the jumps land and stay on, not one floor a group. Step 2 takes `b` when
        // any jump lands on it; with the flights flown on to the rest a few presses reach a far floor that a walk covers, and the
        // top every other press lands and stays on got no link (Cologne TDM (45.32, 36.39, 20.12): Slow 0.4/0.5 reach b 1.8 m
        // lower, Slow 0/0.1 land on (46.32, 33.77, 19.12) and stay there in the exe; the walk round then dropped the b link and
        // left none). Each other top (by [`Self::own_top`], so a variant that rocked a cell over is the same top) is scored by its
        // one best press (the most variants landing on it, then the gait rank, then the lead), and makes a link when that press's
        // own flights all land and stay on it (its share's bit 0): the thinning prunes what a walk covers.
        let own_variants = |l: &Landing| {
            flown.iter().find(|(k, ld, _)| *k == l.kind && ld.to_bits() == l.lead.to_bits()).map_or(0, |(.., f)| f.iter().filter(|&&g| g == Some(l.to)).count())
        };
        let mut others: Vec<&Landing> = jumps.iter().copied().filter(|l| bar.is_none() && !floors.iter().any(|&t| self.own_top(t, l.to))).collect();
        others.sort_by(|p, q| {
            own_variants(q).cmp(&own_variants(p)).then(rank(p.kind).cmp(&rank(q.kind))).then(p.lead.total_cmp(&q.lead)).then(p.to.cmp(&q.to))
        });
        let mut tops: Vec<NodeId> = Vec::new();
        let mut other_made: Vec<OntoScan> = Vec::new();
        for l in others {
            if tops.iter().any(|&t| self.own_top(t, l.to)) {
                continue;
            }
            tops.push(l.to);
            let one = [*l];
            // Kept whether or not it makes a link: that is its best press's bit 0 ([`finish_press`]), and which press is best
            // turns on the fastest kit's bits.
            // An other top's link is its one press's: no other press to choose, in any order.
            let flies = Flies { land: &fly_land, content: &fly_content, rest: &rest_on, rest_content: &rest_content };
            other_made.push(press_onto(own_plays, &one, &[], l.to, &|g| self.own_top(l.to, g), lands, &flies, bound, None, &mut flights, &mut fast).0);
        }
        let scan = PressScan { aim, made, others: other_made, flights, near, under, fast };
        if let (Some((began, before)), Some((step1_ns, step1_flights))) = (prof, step1) {
            self.profile_scan(a, b, way, &flown, &landings, &scan, began, &before, step1_ns, step1_flights);
        }
        scan
    }

    /// [builder profile] A scan's counts and its `scans.tsv` row ([`super::profile`]).
    #[allow(clippy::too_many_arguments)]
    fn profile_scan(
        &self,
        a: NodeId,
        b: NodeId,
        way: (f32, f32),
        flown: &[(Kind, f32, Vec<Option<NodeId>>)],
        landings: &[Landing],
        scan: &PressScan,
        began: std::time::Instant,
        before: &super::profile::Counts,
        step1_ns: u64,
        step1_flights: usize,
    ) {
        use super::profile;
        let ns = profile::nanos(began);
        profile::add(profile::SCAN, 1, ns);
        profile::add(profile::SCAN_STEP1, flown.len() as u64, step1_ns);
        profile::add(profile::SCAN_STEP3, 0, ns.saturating_sub(step1_ns));
        let now = profile::snapshot();
        let step3 = now.n[profile::SCAN_STEP3] - before.n[profile::SCAN_STEP3];
        let reused = now.n[profile::SCAN_STEP3_REUSED] - before.n[profile::SCAN_STEP3_REUSED];
        let kind = |k: Kind| match k {
            Kind::Walk => "W".to_string(),
            Kind::Sprint => "S".to_string(),
            Kind::SprintHeld => "H".to_string(),
            Kind::Climb => "C".to_string(),
            Kind::Slow(n) => format!("L{n}"),
        };
        let onto = |o: &OntoScan| {
            let ps: Vec<String> = o
                .scored
                .iter()
                .map(|p| format!("{}{:.2}:{:x}:{}", kind(p.kind), p.lead, p.bits, match p.rest { Rest::Unjudged => 'u', Rest::On => 'o', Rest::Off => 'f' }))
                .collect();
            format!("{:.2}={}", self.height[o.to as usize], ps.join(","))
        };
        let scored: Vec<String> = scan.made.iter().map(|o| format!("m{}", onto(o))).chain(scan.others.iter().map(|o| format!("o{}", onto(o)))).collect();
        let (p, q) = (self.position(a), self.position(b));
        let (call, job) = profile::job();
        profile::row(
            "scans",
            format!(
                "{call}\t{job}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.3}\t{:.3}\t{}\t{}\t{step1_flights}\t{step3}\t{reused}\t{}\t{}\t{}\t{ns}\t{}",
                p.x,
                p.y,
                p.z,
                q.x,
                q.y,
                q.z,
                way.0,
                way.1,
                scan.aim.side_m(),
                scan.aim.turn_rad(),
                flown.len(),
                landings.len(),
                scan.flights - step1_flights,
                scan.made.len(),
                scan.others.len(),
                scored.join(";")
            ),
        );
    }
}

/// [incremental grids (a)] One press of a top scored on its neighbourhood ([`press_onto`]): its gait and lead, the bits of the
/// neighbours that land (in [`jump::neighbourhood`]'s order) save the fastest kit's, and the index of the fastest kit's flight
/// in its [`PressScan::fast`].
///
/// [builder cuts 3] Only the best press's bits (and the best walking press's) are whole: a press beaten before it was scored
/// in full ([`score_bound`]) keeps the bits known when it was beaten, the rest 0. Nothing but the choice of the best reads
/// them ([`chosen`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Scored {
    pub(super) kind: Kind,
    pub(super) lead: f32,
    pub(super) bits: u16,
    /// [builder cuts 3] None for a press beaten before it was scored in full ([`press_onto`]): no fastest kit's flight is
    /// flown or read for it.
    pub(super) fast: Option<u32>,
    /// [press rest] Where its run-up rests ([`WalkGrid::rest_on_takeoff`]).
    pub(super) rest: Rest,
    /// [tie-safe] [`Self::bits`] in the content order's own play (the same where no flight of the press met a tie that
    /// turns on the order; with [`score_bound`], as far as the press was scored).
    pub(super) content: u16,
    /// [tie-safe] [`Self::rest`] in the content order's own play.
    pub(super) content_rest: Rest,
}

/// [tie-safe] A press whose own flights land on a top in the content order's own play and not settled (they land otherwise
/// in the order turned round): no press of the link, but one the content order may have chosen ([`pinned`]). Its bits and its
/// rest are the content order's; its fastest kit's flight is one of its scan's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lost {
    pub(super) kind: Kind,
    pub(super) lead: f32,
    pub(super) bits: u16,
    pub(super) fast: u32,
    pub(super) rest: Rest,
}

/// [incremental grids (a)] A top's presses scored ([`press_onto`]), before the best is chosen ([`finish_onto`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OntoScan {
    pub(super) to: NodeId,
    pub(super) scored: Vec<Scored>,
    /// [tie-safe] The presses only the content order lands on the top ([`Lost`]).
    pub(super) lost: Vec<Lost>,
}

/// [incremental grids (a)] The fastest kit's flight of a scored press not flown yet: the press, and the top it must rest on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FastReq {
    pub(super) kind: Kind,
    pub(super) lead: f32,
    pub(super) to: NodeId,
}

/// [incremental grids (a)] A [`FastReq`] flown ([`WalkGrid::fly_fast`]): whether it lands, and the flights it took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FastOut {
    pub(super) lands: bool,
    pub(super) flights: usize,
    /// [tie-safe] Whether it lands in the content order's own play ([`WalkGrid::fly_fast`]): the same where the flight met no
    /// tie that turns on the order.
    pub(super) content: bool,
}

/// [incremental grids (a)] What [`WalkGrid::scan_press_with`] flew: step 2's floors and the other tops with their presses
/// scored on the body's neighbours, the flights at the body's cap, [`RimPress::near`] and [`RimPress::under`] (step 1's, at the
/// press itself), and the fastest kit's flights it leaves.
///
/// [builder cuts 3] A sweep's scan ([`SweepBar`]) scores its first top alone: `made` holds that top only and `others` is
/// empty, as a sweep reads nothing else ([`aimed_of`], [`held_of`]).
///
/// [tie-safe] After the settled floors `made` holds the tops only the content order's own play makes, each press on them a
/// [`Lost`] one: no link ([`finish_onto`]), and part of what that play made of the line ([`RimPress::own`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PressScan {
    pub(super) aim: Aim,
    pub(super) made: Vec<OntoScan>,
    pub(super) others: Vec<OntoScan>,
    pub(super) flights: usize,
    pub(super) near: bool,
    pub(super) under: bool,
    pub(super) fast: Vec<FastReq>,
}

/// A press's own flights as a scan reads them ([`WalkGrid::scan_press_with`]'s step 1): the floor each lands on (one, or one a
/// sprint variant), whether one came near the top and whether a let-go sprint came to rest under it.
#[derive(Clone, Debug, PartialEq)]
struct OwnFlown {
    floors: Vec<Option<NodeId>>,
    near: bool,
    under: bool,
}

impl OwnFlown {
    /// [tie-safe] A press's own flights of two plays that differ by the order of a tie's contacts: a flight lands only on the
    /// floor it lands on in both, and a press flown in one alone lands nowhere. [`Self::near`] and [`Self::under`] are
    /// either play's here; the scan reads the content order's own ([`RimPress::own`]).
    fn unsettled(first: Option<Self>, other: Option<Self>) -> Option<Self> {
        match (first, other) {
            (Some(a), Some(b)) => Some(OwnFlown {
                floors: match a.floors.len() == b.floors.len() {
                    true => a.floors.iter().zip(&b.floors).map(|(x, y)| x.filter(|_| x == y)).collect(),
                    false => vec![None; a.floors.len().max(b.floors.len())],
                },
                near: a.near || b.near,
                under: a.under || b.under,
            }),
            (Some(a), None) | (None, Some(a)) => Some(OwnFlown { floors: vec![None; a.floors.len()], ..a }),
            (None, None) => None,
        }
    }
}

/// [incremental grids (a)] The index of the fastest kit's neighbour in [`jump::neighbourhood`] (its bit in a press's bits).
fn fastest_bit() -> usize {
    jump::neighbourhood().iter().position(|n| n.fastest).expect("the neighbourhood has the fastest kit's flight")
}

/// [incremental grids (a)] The neighbourhood's fastest kit's flight ([`Neighbour::fastest`]).
fn fastest_neighbour() -> Neighbour {
    jump::neighbourhood()[fastest_bit()]
}

/// [incremental grids (a)] [`WalkGrid::best_press_with`]'s choices over a [`PressScan`] and its fastest kit's flights `fast` (in
/// [`PressScan::fast`]'s order): each of step 2's floors' best press ([`finish_onto`]), each other top's where its best
/// press's own flights land (bit 0), the flights of both.
pub(super) fn finish_press(scan: &PressScan, fast: &[FastOut]) -> RimPress {
    assert_eq!(fast.len(), scan.fast.len(), "a fastest kit's flight for each of the scan's");
    let aim = scan.aim;
    // [tie-safe] A top whose press the settling promoted and whose content order's press did not survive makes no link
    // ([`pinned`]).
    let made = scan.made.iter().filter_map(|o| finish_onto(o, fast)).map(|m| Made { aim, ..m }).collect();
    let others = scan
        .others
        .iter()
        .filter_map(|o| finish_onto(o, fast))
        .filter(|m| m.share.mask().is_some_and(|k| k.lands(0)))
        .map(|m| Made { aim, ..m })
        .collect();
    let flights = scan.flights + fast.iter().map(|f| f.flights).sum::<usize>();
    // [tie-safe] The content order's own play of the same tops ([`RimPress::own`]).
    let own = scan.made.iter().filter_map(|o| own_onto(o, fast)).map(|m| Made { aim, ..m }).collect();
    RimPress { made, others, flights, near: scan.near, under: scan.under, own }
}

/// [R83] Whether a line's result opens the aimed sweep (and with it the held one) at a rim jump: no press on the line made
/// the jump and a flight came near the top. [tie-safe] Both in the content order's own play too ([`RimPress::own`]): a line
/// link the settling took away opens no sweep.
fn opens_sweeps(p: &RimPress) -> bool {
    p.made.is_empty() && p.own.is_empty() && p.near
}

/// [incremental grids (a)] The aimed presses' gaits and leads ([`WalkGrid::best_aimed`]): the walk and the sprint at
/// [`AIMED_LEADS`].
pub(super) fn aimed_presses() -> Vec<(Kind, Vec<f32>)> {
    vec![(Kind::Walk, AIMED_LEADS.to_vec()), (Kind::Sprint, AIMED_LEADS.to_vec())]
}

/// [incremental grids (a)] The aims of [`WalkGrid::best_aimed`]: each of [`AIMS`].
pub(super) fn aimed_aims() -> Vec<Aim> {
    AIMS.iter().map(|&(side, turn)| Aim::new(side, turn).expect("an aim in range")).collect()
}

/// [incremental grids (a)] The held sprints' gait and leads ([`held_of`]): [`Kind::SprintHeld`] at [`HELD_LEADS`].
pub(super) fn held_presses() -> Vec<(Kind, Vec<f32>)> {
    vec![(Kind::SprintHeld, HELD_LEADS.to_vec())]
}

/// [incremental grids (a)] The aims of the held sweep ([`held_of`]): on the line, then each of [`AIMS`].
pub(super) fn held_aims() -> Vec<Aim> {
    std::iter::once(Aim::STRAIGHT).chain(aimed_aims()).collect()
}

/// [incremental grids (a)] [`WalkGrid::best_aimed`]'s choice over its aims' presses (in [`aimed_aims`]' order): the best share,
/// the first aim on a tie; every aim's flights, and whether any let-go sprint came to rest under the top.
pub(super) fn aimed_of(ps: Vec<RimPress>) -> AimedSweep {
    let mut flights = 0;
    let mut under = false;
    let mut best: Option<Made> = None;
    let mut own: Option<Made> = None;
    for p in ps {
        flights += p.flights;
        under |= p.under;
        if let Some(m) = p.made.into_iter().next().filter(|m| best.is_none_or(|b| m.share.rank() > b.share.rank())) {
            best = Some(m);
        }
        // [tie-safe] The content order's own best, over every top its play makes.
        for m in p.own {
            if own.is_none_or(|b| m.share.rank() > b.share.rank()) {
                own = Some(m);
            }
        }
    }
    AimedSweep { made: best, flights, under, own }
}

/// [item 10] The held sweep's choice over its aims' presses (in [`held_aims`]' order; [`Kind::SprintHeld`] at [`HELD_LEADS`]:
/// the forward key held [`jump::HELD_STEPS`] ground steps after the landing, then let go): the best share, the first on a tie,
/// and every aim's flights. Flown for the rim jumps neither the line's presses nor the aimed ones make, where a let-go sprint of
/// either came to rest under the top ([`RimPress::under`]).
pub(super) fn held_of(ps: Vec<RimPress>) -> (Option<Made>, usize) {
    let mut flights = 0;
    let mut best: Option<Made> = None;
    for p in ps {
        flights += p.flights;
        if let Some(m) = p.made.into_iter().next().filter(|m| best.is_none_or(|b| m.share.rank() > b.share.rank())) {
            best = Some(m);
        }
    }
    (best, flights)
}

impl WalkGrid {
    /// [body physics S5a fix] How long every pass's scoring flights run after the landing step (the rim jumps, the gap links,
    /// the drop check's jumps down): on until the body is down ([`jump::Ground::FallOn`]), to a fall of the body's
    /// [`super::Body::max_drop`] from a jump's apex ([`super::Body::max_jump`] over the take-off). Cut at [`jump::STAY_STEPS`], a
    /// flight off a deep edge still falling read as no landing (Chemical Plant batteries (20.12, 10.17, 29.12): 5 of a sprint
    /// press's 6 variants of a 3.4 m drop were still in the air); a flight down by then flies the same steps as before.
    pub(super) fn fall_ground(&self) -> jump::Ground {
        jump::Ground::FallOn { drop: self.body.max_drop + self.body.max_jump }
    }

    /// [body physics S5a fix] How far from its take-off a scoring flight's job may read the ground, m (the memo windows of the rim
    /// and gap sites; with the memo on, a job past it stops the build): its press point at the farthest (the longest lead of the
    /// line's, the aimed and the held presses, the neighbours' farthest lead and side, the widest aim's side) and the fastest
    /// flight's travel over its longest run (the sprint at the fastest kit's cap and the air control, over a sprint jump's air
    /// steps and the most ground steps a flight runs: fly-to-ground's bound, [`Self::fall_ground`], or the held sprint's steps;
    /// and one). From the flights' own bounds, so a flight cannot pass it (was 10 m fixed, past which fly-to-ground's flights
    /// went).
    pub(super) fn flight_reach_m(&self) -> f32 {
        self.flight_reach_at(self.body.fastest_walk_cap)
    }

    /// [incremental grids (a)] [`Self::flight_reach_m`] for flights whose fastest walk cap is `cap` (the grid body's for a scan
    /// site's flights, which fly no fastest kit's).
    pub(super) fn flight_reach_at(&self, cap: f32) -> f32 {
        let n = jump::neighbourhood();
        let aim_m = AIMS.iter().map(|&(side, turn)| Aim::new(side, turn).expect("an aim in range").side_m().abs()).fold(0.0f32, f32::max);
        let lead = gap_leads().into_iter().chain(AIMED_LEADS).chain(HELD_LEADS).fold(0.0f32, f32::max);
        let press_m = lead + n.iter().map(|n| n.lead.abs()).fold(0.0f32, f32::max) + n.iter().map(|n| n.side.abs()).fold(0.0f32, f32::max) + aim_m;
        let ground = match self.fall_ground() {
            jump::Ground::FallOn { drop } => jump::fall_on_steps(drop, crate::controller::tick::GRAVITY_MS2),
            jump::Ground::Steps(steps) => steps,
            jump::Ground::WalkOn { .. } => jump::STAY_STEPS,
        };
        let steps = jump::SPRINT_LANDING_N + ground.max(jump::HELD_STEPS + jump::STAY_STEPS) + 1;
        let cap = cap.max(jump::WALK_CAP_MS);
        let speed = jump::SPRINT_MS * cap / jump::WALK_CAP_MS + jump::AIR_CONTROL_MS;
        press_m + speed * steps as f32 * jump::DT
    }
}

/// [F1] How far across from the link's landing floor a flight may rest and still have landed on the link's own top, m:
/// [`NEAR_FLAT_M`], the sweep's own bound of "near the top". A neighbour of a press rests a little aside of the press's own
/// rest (Chemical Plant R9: the exe's tick rests 13 of 14 neighbours over three cells and two levels of the top, 6 on the
/// press's own floor node, owner-5 `a385-lost-links-client-truth.md` §3), so the node alone is too narrow; any top floor at
/// all, the rule before, counts a neighbour that rests on another top as landed although the route goes on from this one.
pub const OWN_TOP_FLAT_M: f32 = NEAR_FLAT_M;

impl WalkGrid {
    /// [F1] Whether floor `g` is on the link's own landing top at `to` (owner-16 part 3 F1: "lands" means ending standing on
    /// the link's own landing floor): `to` itself, or a floor within [`OWN_TOP_FLAT_M`] across of it and within a step
    /// ([`super::Body::step`]: what a walk on climbs) of its height.
    pub fn own_top(&self, to: NodeId, g: NodeId) -> bool {
        g == to
            || (self.position(g).distance_xz(self.position(to)) <= OWN_TOP_FLAT_M
                && (self.height[g as usize] - self.height[to as usize]).abs() <= self.body.step)
    }
}

/// [builder cuts 3] Whether step 3 stops scoring a press that cannot be its top's best ([`press_onto`]; `SRP_GRID_SCORE_BOUND`,
/// on unless `off`; off with [`crate::motion::flights::exact_cuts`] off).
pub fn score_bound() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::motion::flights::exact_cuts() && std::env::var("SRP_GRID_SCORE_BOUND").map_or(true, |v| v != "off"))
}

/// [builder cuts 3] Whether the scans of an aimed or held sweep share a [`SweepBar`] ([`score_bound`], and
/// `SRP_GRID_SCORE_BOUND` not `press`).
pub fn sweep_bound() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| score_bound() && std::env::var("SRP_GRID_SCORE_BOUND").map_or(true, |v| v != "press"))
}

/// [builder cuts 3] What the scans of one aimed or held sweep share ([`aimed_of`], [`held_of`]: the best share over the aims,
/// the first on a tie, each aim's first top alone): the best place (the priced count and the count, [`Share::rank`]) of the
/// earlier aims' presses onto their first top, each with its fastest kit's flight not landing. An aim replaces an earlier one
/// only with a higher place, and an earlier aim's place with its fastest kit's flights is at least this: a press of a later
/// aim whose highest place is not over it cannot carry its aim past the earlier ones, whatever the fastest kit's flights do.
/// Such a scan scores its first top alone (the sweep reads no other), and stops a press that is not a walking press there (a
/// walking press may still be the best walking press of a link another press of its aim carries). A sweep's scans are flown
/// in the aims' order with one bar; a scan with no bar (the line's presses, the narrow jumps') is scored as before.
#[derive(Debug, Default)]
pub(super) struct SweepBar(std::cell::Cell<Option<(u8, u8)>>);

/// [`WalkGrid::best_press`] step 3: each press of `landings` onto `to`'s own top (`same`, [`WalkGrid::own_top`]) scored by its
/// neighbourhood (`flown` is step 1's flights at the press itself, reused for the lead row); [incremental grids (a)] the fastest
/// kit's neighbour left to `fast` ([`FastReq`]), the best press chosen by [`finish_onto`]. [F1] A neighbour counts only when
/// every one of its flights rests on that top, not on any top.
///
/// [builder cuts 3] With `bound`, a press that cannot be the top's best is not scored further. A link carries its top's best
/// press and its best walking press alone ([`chosen`], [`made_of`]), by [`cand_order`]; a press's own bit and its lead neighbours that
/// are step 1's presses are known before any neighbour is flown. The presses are scored in the order of their known landings,
/// and before each neighbour of a press its highest place is taken (every neighbour not yet flown landing, and the fastest
/// kit's): where a press scored in full is over that even with its own fastest kit's flight not landing, the press is beaten
/// whatever its other neighbours and the fastest kit's flights do, and its neighbours are flown no more. A walking press goes on
/// while it may be the best walking press. A beaten press stays in the scan with the bits known (the others 0: under its
/// highest place, so the choice does not change) and with no fastest kit's flight ([`Scored::fast`]). The choice is
/// [`chosen`]'s over every outcome of the fastest kit's flights, bit for bit. Not with the centre rule
/// ([`super::Body::press_rest_centre`]: its order reads more than a press's own bits), where every press is scored as before.
/// With `bar` (a sweep's, [`SweepBar`]) a press not over it is beaten too; the second answer is the best place of the presses
/// scored in full, each with its fastest kit's flight not landing.
///
/// [tie-safe] Beside each press's settled bits and rest go the content order's own ([`Scored::content`],
/// [`Scored::content_rest`]: the first play's of each flight), and the presses only the content order lands on the top are
/// scored in the content order alone ([`Lost`], from `content_landings`): what [`pinned`] chooses the content order's press
/// from. With `bound`, a press beaten before it was scored in full has the content order's bits as far as it was scored: a
/// top one of whose flights differed between the orders (or with a lost press) is scored again in full, with no bound and no
/// bar.
#[allow(clippy::too_many_arguments)]
fn press_onto(
    own_plays: OwnPlays<'_>,
    landings: &[Landing],
    content_landings: &[Landing],
    to: NodeId,
    same: &impl Fn(NodeId) -> bool,
    lands: &impl Fn(&[FlightStep]) -> Option<NodeId>,
    flies: &Flies<'_>,
    bound: bool,
    bar: Option<(u8, u8)>,
    flights: &mut usize,
    fast: &mut Vec<FastReq>,
) -> (OntoScan, Option<(u8, u8)>) {
    let kept = fast.len();
    let (onto, place, differed) = press_onto_once(own_plays, landings, content_landings, to, same, lands, flies, bound, bar, flights, fast);
    if bound && differed {
        fast.truncate(kept);
        let (onto, place, _) = press_onto_once(own_plays, landings, content_landings, to, same, lands, flies, false, None, flights, fast);
        return (onto, place);
    }
    (onto, place)
}

/// [tie-safe] Step 1's own flights as [`press_onto`] reads them: the floors each press's flights land on settled (`flown`),
/// and in the content order's own play (`content`, in `flown`'s order).
#[derive(Clone, Copy)]
struct OwnPlays<'a> {
    flown: &'a [(Kind, f32, Vec<Option<NodeId>>)],
    content: &'a [Vec<Option<NodeId>>],
}

/// What [`press_onto`] flies of a press and one of its neighbours, `ok` saying whether a flight rests on the top.
type Flight<'a, R> = &'a dyn Fn(Kind, f32, Neighbour, &dyn Fn(&[FlightStep]) -> bool) -> R;

/// [`press_onto`]'s flights: a neighbour's, settled, with whether every one of its flights lands in the content order's own
/// play (`land`); a neighbour's in the content order alone (`content`); a press's run-up's rest, settled and the content
/// order's own (`rest`), and in the content order alone (`rest_content`).
struct Flies<'a> {
    land: Flight<'a, (Option<crate::motion::flights::Landed>, bool)>,
    content: Flight<'a, bool>,
    rest: &'a dyn Fn(Kind, f32) -> (Rest, Rest),
    rest_content: &'a dyn Fn(Kind, f32) -> Rest,
}

/// [`press_onto`] played once, `bound` and `bar` as given: the top's scan, the bar's place, and whether a flight it read
/// differed between the settled play and the content order's own (or a press is lost).
#[allow(clippy::too_many_arguments)]
fn press_onto_once(
    own_plays: OwnPlays<'_>,
    landings: &[Landing],
    content_landings: &[Landing],
    to: NodeId,
    same: &impl Fn(NodeId) -> bool,
    lands: &impl Fn(&[FlightStep]) -> Option<NodeId>,
    flies: &Flies<'_>,
    bound: bool,
    bar: Option<(u8, u8)>,
    flights: &mut usize,
    fast: &mut Vec<FastReq>,
) -> (OntoScan, Option<(u8, u8)>, bool) {
    let OwnPlays { flown, content } = own_plays;
    let own = jump::neighbourhood()[0];
    let hood = jump::neighbourhood();
    let fast_bit = fastest_bit();
    let profiled = super::profile::on();
    let on_top = |f: Option<NodeId>| f.is_some_and(same);
    let all_on = |floors: &[Option<NodeId>]| !floors.is_empty() && floors.iter().all(|&f| on_top(f));
    // A press of step 1: whether its own flights all rest on the top, settled and in the content order's own play.
    let reused = |kind: Kind, lead: f32| flown.iter().position(|(k, l, _)| *k == kind && (l - lead).abs() < 1e-3).map(|i| (all_on(&flown[i].2), all_on(&content[i])));
    // [F1] A press resting on another floor of the same top lands this link too (teach, do not cut).
    let presses: Vec<&Landing> = landings.iter().filter(|l| same(l.to)).collect();
    let lost: Vec<&Landing> =
        content_landings.iter().filter(|l| same(l.to) && !presses.iter().any(|p| p.kind == l.kind && p.lead.to_bits() == l.lead.to_bits())).collect();
    let mut differed = !lost.is_empty();
    // Each press's bits known from step 1 (its own flights, its lead neighbours that are presses of step 1), settled and the
    // content order's, and the neighbours to fly.
    let mut known: Vec<(u16, u16, u16)> = presses
        .iter()
        .map(|l| {
            let (mut bits, mut content_bits, mut unknown) = (0u16, 0u16, 0u16);
            for (i, n) in hood.iter().enumerate() {
                if n.fastest {
                    continue;
                }
                let lead_only = *n == Neighbour { lead: n.lead, ..own };
                match lead_only.then(|| reused(l.kind, l.lead + n.lead)).flatten() {
                    Some((lands, content_lands)) => {
                        if profiled {
                            super::profile::add(super::profile::SCAN_STEP3_REUSED, 1, 0);
                        }
                        bits |= u16::from(lands) << i;
                        content_bits |= u16::from(content_lands) << i;
                    }
                    None => unknown |= 1 << i,
                }
            }
            (bits, content_bits, unknown)
        })
        .collect();
    differed |= known.iter().any(|k| k.0 != k.1);
    let cand = |j: usize, bits: u16| -> Cand { (presses[j].kind, presses[j].lead, bits.count_ones() as u8, bits, Rest::Unjudged) };
    let all: Vec<Cand> = (0..presses.len()).map(|j| cand(j, 0)).collect();
    let order = cand_order(&all, false);
    // A press's place among the aims of a sweep ([`Share::rank`]).
    let place = |c: &Cand| (gap::Mask::of_bits(c.3).map_or(0, gap::Mask::priced), c.2);
    let mut turn: Vec<usize> = (0..presses.len()).collect();
    if bound {
        turn.sort_by_key(|&j| (std::cmp::Reverse(known[j].0.count_ones()), rank(presses[j].kind), j));
    }
    // The best press scored in full, at its lowest place (its fastest kit's flight not landing); and the best walking press.
    let (mut best, mut best_walk): (Option<Cand>, Option<Cand>) = (None, None);
    let mut full = vec![false; presses.len()];
    for j in turn {
        let l = presses[j];
        let (mut bits, mut content_bits, unknown) = known[j];
        let mut left = unknown;
        let mut beaten = false;
        for (i, n) in hood.iter().enumerate() {
            if unknown >> i & 1 == 0 {
                continue;
            }
            if bound {
                let highest = cand(j, bits | left | 1 << fast_bit);
                let under = |b: &Option<Cand>| b.as_ref().is_some_and(|b| order(&highest, b) == std::cmp::Ordering::Less);
                // [`SweepBar`]: not over the sweep's earlier aims.
                let barred = bar.is_some_and(|bar| place(&highest) <= bar);
                if (under(&best) || barred) && (l.kind != Kind::Walk || under(&best_walk)) {
                    beaten = true;
                    break;
                }
            }
            // [builder cuts] Only "every flight rests on the top" is read: a sprint's variants after the first that does not are
            // not flown.
            let (settled, content_landed) = (flies.land)(l.kind, l.lead, *n, &|st| on_top(lands(st)));
            let landed = settled.is_some_and(|landed| {
                *flights += landed.flights;
                if profiled {
                    super::profile::add(super::profile::SCAN_STEP3, 1, 0);
                    super::profile::add(super::profile::SPRINT_AFTER_FAIL, landed.after_fail as u64, 0);
                }
                landed.all
            });
            bits |= u16::from(landed) << i;
            content_bits |= u16::from(content_landed) << i;
            differed |= landed != content_landed;
            left &= !(1 << i);
        }
        known[j] = (bits, content_bits, unknown);
        if !beaten {
            full[j] = true;
            let lowest = cand(j, bits);
            if best.as_ref().is_none_or(|b| order(&lowest, b) == std::cmp::Ordering::Greater) {
                best = Some(lowest);
            }
            if l.kind == Kind::Walk && best_walk.as_ref().is_none_or(|b| order(&lowest, b) == std::cmp::Ordering::Greater) {
                best_walk = Some(lowest);
            }
        }
    }
    // The fastest kit's flights: one for each press scored in full, in the presses' order; none for a beaten press.
    let scored: Vec<Scored> = presses
        .iter()
        .enumerate()
        .map(|(j, l)| {
            let fast = full[j].then(|| {
                fast.push(FastReq { kind: l.kind, lead: l.lead, to });
                u32::try_from(fast.len() - 1).expect("a scan's fastest flights fit a u32")
            });
            let (rest, content_rest) = (flies.rest)(l.kind, l.lead);
            Scored { kind: l.kind, lead: l.lead, bits: known[j].0, fast, rest, content: known[j].1, content_rest }
        })
        .collect();
    differed |= scored.iter().any(|s| s.rest != s.content_rest);
    // [tie-safe] The presses only the content order lands, scored in the content order alone, each in full.
    let lost = lost
        .iter()
        .map(|l| {
            let mut bits = 0u16;
            for (i, n) in hood.iter().enumerate() {
                if n.fastest {
                    continue;
                }
                let lead_only = *n == Neighbour { lead: n.lead, ..own };
                let landed = match lead_only.then(|| reused(l.kind, l.lead + n.lead)).flatten() {
                    Some((_, content_lands)) => content_lands,
                    None => (flies.content)(l.kind, l.lead, *n, &|st| on_top(lands(st))),
                };
                bits |= u16::from(landed) << i;
            }
            fast.push(FastReq { kind: l.kind, lead: l.lead, to });
            let fast = u32::try_from(fast.len() - 1).expect("a scan's fastest flights fit a u32");
            Lost { kind: l.kind, lead: l.lead, bits, fast, rest: (flies.rest_content)(l.kind, l.lead) }
        })
        .collect();
    (OntoScan { to, scored, lost }, best.as_ref().map(place), differed)
}

/// [incremental grids (a)] [`press_onto`]'s choice: each scored press with its fastest kit's bit from `fast`, the best of them
/// (the priced count, the count, the gait, the lead nearest its gait's middle; the last on a tie), with a sprint's best walking
/// press; [tie-safe] none where the settling promoted a press and the content order's own did not survive it ([`pinned`]).
fn finish_onto(o: &OntoScan, fast: &[FastOut]) -> Option<Made> {
    let (scored, content) = cands(o, fast);
    Some(made_of(o.to, &scored, &content, pinned(&scored, &content)?))
}

/// [tie-safe] The link the content order's own play makes onto a top ([`RimPress::own`]): the best of its presses as that
/// play has them, with its own walking press.
fn own_onto(o: &OntoScan, fast: &[FastOut]) -> Option<Made> {
    let (_, content) = cands(o, fast);
    Some(made_of(o.to, &content, &content, chosen(&content, false)?))
}

/// A top's presses as the choice reads them ([`Cand`]), each with its fastest kit's bit from `fast`: settled, and
/// [tie-safe] in the content order's own play (the same presses, and those only it lands).
fn cands(o: &OntoScan, fast: &[FastOut]) -> (Vec<Cand>, Vec<Cand>) {
    let bit = fastest_bit();
    let fast_bit = |f: Option<u32>, lands: fn(&FastOut) -> bool| u16::from(f.is_some_and(|f| lands(&fast[f as usize]))) << bit;
    let cand = |kind: Kind, lead: f32, bits: u16, rest: Rest| -> Cand { (kind, lead, bits.count_ones() as u8, bits, rest) };
    // [F1b] Each press with its landing neighbours' count and bits (the bits in `jump::neighbourhood`'s order), [press rest] and
    // whether its rest is on the take-off's floor.
    let scored: Vec<Cand> = o.scored.iter().map(|s| cand(s.kind, s.lead, s.bits | fast_bit(s.fast, |f| f.lands), s.rest)).collect();
    // [tie-safe] The same in the content order's own play, with the presses only it lands.
    let content: Vec<Cand> = o
        .scored
        .iter()
        .map(|s| cand(s.kind, s.lead, s.content | fast_bit(s.fast, |f| f.content), s.content_rest))
        .chain(o.lost.iter().map(|l| cand(l.kind, l.lead, l.bits | fast_bit(Some(l.fast), |f| f.content), l.rest)))
        .collect();
    (scored, content)
}

/// [tie-safe] A tie may take away, never promote: the press of a top, of its presses as they are settled (`scored`) and as
/// the content order's own play has them (`content`: the same presses, and those only the content order lands).
///
/// The settling thins the presses one flight at a time: a press's own flight, a neighbour's, a run-up's rest that differs
/// between the orders claims the less. The choice over what is left ([`chosen`]) can then end on another press than the
/// content order's own choice, and on one priced higher: the width the centre rule reads is cut where a lead's flight was
/// unsettled, and a press at the end of its run wins with every bit of its own. level_05 TDM (40.38, 8.43, 13.16) ->
/// (39.88, 9.29, 13.16): the content order's press (the slow press of 4 steps at lead 0.3, 7 of 14 neighbours) gave way to the
/// slow press of 2 steps at lead 0 with 11, the link came out cheaper than the one beside it that both orders agree on, the
/// routes moved onto it, and the bots' jump failed before its press (17 of 29 tries).
///
/// So: the settled choice stands where it is the content order's press, or is priced no higher than it
/// ([`gap::Mask::priced`]). Where it is priced higher, the link is the content order's press with its settled bits; and
/// where that press did not survive the settling (its own flights land otherwise in the other order, or its rest is off the
/// take-off's floor there while another press rests on it), no link: an order refuses the press the content order makes
/// the link with, and no order chose the other.
fn pinned(scored: &[Cand], content: &[Cand]) -> Option<Cand> {
    kept(chosen(scored, true)?, chosen(content, false)?, &pool(scored))
}

/// [tie-safe] [`pinned`]'s rule over a settled press and the content order's own, however each was taken (a top's best
/// press; a sprint link's walking press, [`made_of`]): the settled one where it is the content order's or is priced no
/// higher; else the content order's press as `among` has it settled, or none.
fn kept(settled: Cand, own: Cand, among: &[Cand]) -> Option<Cand> {
    let same = |a: &Cand, b: &Cand| a.0 == b.0 && a.1.to_bits() == b.1.to_bits();
    let priced = |c: &Cand| gap::Mask::of_bits(c.3).map_or(0, gap::Mask::priced);
    if same(&settled, &own) || priced(&settled) <= priced(&own) {
        return Some(settled);
    }
    among.iter().copied().find(|c| same(c, &own))
}

/// [press rest] A scored press as the choice reads it: its gait, lead, landing count, landing bits, and where its run-up's rest
/// is ([`Scored::rest`]).
type Cand = (Kind, f32, u8, u16, Rest);

/// [press rest] Where a scored press's run-up rests ([`WalkGrid::rest_on_takeoff`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rest {
    /// Not judged: [`super::Body::press_rest_centre`] is off, and the press is chosen as before.
    Unjudged,
    /// On the take-off's own floor, or no rest (a run-up walked in).
    On,
    /// Off the take-off's floor: a slow press whose walk-up starts on another floor.
    Off,
}

/// [incremental grids (a)] The end of [`finish_onto`]: the best of `scored`.
///
/// [press rest] A press whose rest is not on the take-off's floor is not chosen while another is ([`WalkGrid::rest_on_takeoff`]),
/// and a usable press ([`super::narrow::usable`]) in the middle of the widest run of landing leads of its gait comes first
/// ([`centre_key`]): the motor presses from a rest, with the body's error around it. With no usable press the order is as
/// before. level_03 day 2's 2.13 m climb (8.41, 1.68, -21.26) -> (7.91, 3.81, -21.01) stored the slow press of 4 steps 0.2 m
/// out, at the end of its run of 0.0-0.2 (the exe lands it at 0.0-0.1; at 0.2 a take-off 3 mm over tips it either way), and
/// its rest lay 0.29 m under the take-off, where the bots' rests ended (rig_real_v3, nav-pocket `l03-A-exe-v1.tsv`). With
/// [`super::Body::press_rest_centre`] off every press rests on the floor and no press is centred: the choice before.
#[cfg(test)]
fn finish_scored(to: NodeId, scored: &[Cand]) -> Made {
    made_of(to, scored, scored, chosen(scored, true).expect("a scored press"))
}

/// [press rest] The presses a choice is made among: those whose rest is not off the take-off's floor, or all where none
/// rests on it.
fn pool(scored: &[Cand]) -> Vec<Cand> {
    let on: Vec<Cand> = scored.iter().copied().filter(|s| s.4 != Rest::Off).collect();
    if on.is_empty() { scored.to_vec() } else { on }
}

/// A top's choice: the best of `scored`'s [`pool`], by the centre rule where a press's rest was judged; None
/// with no press. `note`: counted for the build log ([`press_choice`]).
fn chosen(scored: &[Cand], note: bool) -> Option<Cand> {
    let centred = scored.iter().any(|s| s.4 != Rest::Unjudged);
    let best = best_scored(&pool(scored), None, centred)?;
    if note && centred {
        let old = best_scored(scored, None, false).expect("a scored press");
        if (old.0, old.1.to_bits()) != (best.0, best.1.to_bits()) {
            press_choice::note(if old.4 == Rest::Off { press_choice::REST } else { press_choice::CENTRE });
        }
    }
    Some(best)
}

/// The link onto `to` by the press `pick` of `scored`: its press and share, a sprint's best walking press, and whether a
/// walker's press lands.
///
/// [tie-safe] The walking press is pinned as the link's own press is ([`kept`]): the best walking press of the settled
/// presses where it is the content order's own (`content`: the presses as its play has them) or is priced no higher; else
/// the content order's walking press with its settled bits; none where that press did not settle, or where the content
/// order's play has no walking press there. A body with no sprint takes the link by it, and a plain Jump link gives way to
/// a flown link that carries one ([`WalkGrid::fly_rim_todo`]): the settling may take it away, not move it to a press
/// priced over the content order's.
fn made_of(to: NodeId, scored: &[Cand], content: &[Cand], pick: Cand) -> Made {
    let (kind, lead, _, bits, _) = pick;
    let walk_of = |of: &[Cand]| best_scored(&pool(of), Some(Kind::Walk), of.iter().any(|s| s.4 != Rest::Unjudged));
    // [S2] A sprint climb carries one too: a body with no sprint takes the link by it (S6's reach).
    let walk = matches!(kind, Kind::Sprint | Kind::SprintHeld | Kind::Climb)
        .then(|| kept(walk_of(scored)?, walk_of(content)?, &pool(scored)))
        .flatten()
        .map(|(_, l, _, b, _)| (PressLead::from_metres(l), share_of(b)));
    let press = match kind {
        Kind::Walk => Takeoff::Press(PressLead::from_metres(lead)),
        Kind::Sprint => Takeoff::Sprint(PressLead::from_metres(lead)),
        Kind::SprintHeld => Takeoff::SprintHeld(PressLead::from_metres(lead)),
        Kind::Slow(steps) => Takeoff::Slow { lead: PressLead::from_metres(lead), steps },
        Kind::Climb => Takeoff::Climb,
    };
    let walker_lands = scored.iter().any(|s| matches!(s.0, Kind::Walk | Kind::Slow(_)));
    Made { to, press, share: share_of(bits), walk, aim: Aim::STRAIGHT, walker_lands }
}

/// [press rest] The best of `scored` of `kind` (any with None): the priced count, the count, the gait, the lead nearest its
/// gait's middle (the last on a tie); with `centred`, [`centre_key`] first.
fn best_scored(scored: &[Cand], kind: Option<Kind>, centred: bool) -> Option<Cand> {
    let of: Vec<&Cand> = scored.iter().filter(|s| kind.is_none_or(|k| s.0 == k)).collect();
    let order = cand_order(scored, centred);
    of.into_iter().copied().max_by(|p, q| order(p, q))
}

/// [builder cuts 3] [`best_scored`]'s order of two presses of `scored` (the greater the better): with `centred`,
/// [`centre_key`] first; the priced count, the count, the gait ([`rank`], the lower the better), the lead nearest its gait's
/// middle (the mean of that gait's leads in `scored`). Without `centred` it reads a press's gait, lead and bits, and of the
/// others their gaits and leads alone.
fn cand_order(scored: &[Cand], centred: bool) -> impl Fn(&Cand, &Cand) -> std::cmp::Ordering + '_ {
    let mid = move |k: Kind| {
        let ls: Vec<f32> = scored.iter().filter(|s| s.0 == k).map(|s| s.1).collect();
        ls.iter().sum::<f32>() / ls.len().max(1) as f32
    };
    // [knife edge] The priced count first ([`gap::Mask::priced`]): a press with width across the way before a knife edge.
    let priced = |bits: u16| gap::Mask::of_bits(bits).map_or(0, gap::Mask::priced);
    let centre = move |p: &Cand| if centred { centre_key(scored, p) } else { (false, 0, 0) };
    move |p, q| {
        centre(p)
            .cmp(&centre(q))
            .then(priced(p.3).cmp(&priced(q.3)))
            .then(p.2.cmp(&q.2))
            .then(rank(q.0).cmp(&rank(p.0)))
            .then((q.1 - mid(q.0)).abs().total_cmp(&(p.1 - mid(p.0)).abs()))
    }
}

/// [press rest] A press's place in the centre rule, the higher first: usable ([`super::narrow::usable`]), then the width of the
/// run of leads of its gait through it whose own flights land (bit 0; leads [`gap::GAP_PRESS_STEP_M`] apart), then its nearness
/// to the run's middle; in centimetres. A press not usable has no place.
fn centre_key(scored: &[Cand], p: &Cand) -> (bool, i32, i32) {
    if !gap::Mask::of_bits(p.3).is_some_and(super::narrow::usable) {
        return (false, 0, 0);
    }
    let mut leads: Vec<f32> = scored.iter().filter(|s| s.0 == p.0 && s.3 & 1 != 0).map(|s| s.1).collect();
    leads.sort_by(f32::total_cmp);
    let step = 1.5 * gap::GAP_PRESS_STEP_M;
    let at = leads.iter().position(|&l| (l - p.1).abs() < 1e-4).unwrap_or(0);
    let (mut lo, mut hi) = (at, at);
    while lo > 0 && leads[lo] - leads[lo - 1] <= step {
        lo -= 1;
    }
    while hi + 1 < leads.len() && leads[hi + 1] - leads[hi] <= step {
        hi += 1;
    }
    let (a, b) = (leads.get(lo).copied().unwrap_or(p.1), leads.get(hi).copied().unwrap_or(p.1));
    let cm = |m: f32| (m * 100.0).round() as i32;
    (true, cm(b - a), -cm((p.1 - 0.5 * (a + b)).abs()))
}

/// [press rest] Counts of the scorer's choices the rest rule and the centre rule changed, process-wide since the last
/// [`press_choice::take`] (the build log's line; decides nothing).
pub mod press_choice {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    /// The rest test's work: rests settled, rests read from the cache, nanoseconds settling.
    static RESTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub(super) fn rest_settled(took: std::time::Duration) {
        RESTS[0].fetch_add(1, Relaxed);
        RESTS[2].fetch_add(u64::try_from(took.as_nanos()).unwrap_or(u64::MAX), Relaxed);
    }

    pub(super) fn rest_hit() {
        RESTS[1].fetch_add(1, Relaxed);
    }

    /// The rest test's work since the last take (rests settled, cache hits, seconds settling, summed over threads), zeroed.
    pub fn take_rests() -> (u64, u64, f64) {
        (RESTS[0].swap(0, Relaxed), RESTS[1].swap(0, Relaxed), RESTS[2].swap(0, Relaxed) as f64 * 1e-9)
    }
    /// The press the old order chose rests off the take-off's floor: another is chosen.
    pub(super) const REST: usize = 0;
    /// The press the old order chose rests on the floor: the centre rule chose another.
    pub(super) const CENTRE: usize = 1;

    pub(super) fn note(what: usize) {
        COUNTS[what].fetch_add(1, Relaxed);
    }

    /// The counts (rest rejections, centre picks) since the last take, zeroed.
    pub fn take() -> (u64, u64) {
        (COUNTS[REST].swap(0, Relaxed), COUNTS[CENTRE].swap(0, Relaxed))
    }
}

/// [press rest] A rest's key in [`REST_CACHE`]: the world's number, the take-off's and the rest point's bits, the yaw's bits.
type RestKey = (u64, [u32; 3], [u32; 3], u32, u8);

/// [press rest] A kept rest: whether the body came to rest on the take-off's floor, and the box its settling's queries of the world
/// covered (`query_bound::recorded`; x0, z0, x1, z1, none: no query).
type KeptRest = (bool, Option<[f32; 4]>, bool);

thread_local! {
    /// [press rest] The rests settled on this thread ([`WalkGrid::rest_on_takeoff`]), cleared at [`REST_CACHE_MAX`] entries.
    static REST_CACHE: std::cell::RefCell<std::collections::HashMap<RestKey, KeptRest>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// [press rest] The most rests [`REST_CACHE`] keeps on a thread before it starts again.
const REST_CACHE_MAX: usize = 1 << 20;

/// [press rest] The run-up back from a slow press's press point to its rest, for each walk-up step count (`walk_up_length` on a
/// flat floor at the walk cap `cap`), NaN where none rests.
/// Kept per thread for each cap (the scans of a build share the build's settings; the walk-up is played on its own flat floor).
pub(super) fn slow_backs(s: &Settings, cap: f32) -> [f32; jump::SLOW_STEPS_MAX as usize + 1] {
    thread_local! {
        static BACKS: std::cell::RefCell<Vec<(u32, [f32; jump::SLOW_STEPS_MAX as usize + 1])>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    BACKS.with(|b| {
        if let Some(&(_, backs)) = b.borrow().iter().find(|(c, _)| *c == cap.to_bits()) {
            return backs;
        }
        let backs = std::array::from_fn(|k| {
            crate::motion::flights::walk_up_length(s, crate::motion::keys::FORWARD, k as u32, cap).unwrap_or(f32::NAN)
        });
        b.borrow_mut().push((cap.to_bits(), backs));
        backs
    })
}

impl WalkGrid {
    /// [press rest] Whether a press of `kind` `lead` m before `takeoff` along `way`, aimed by `aim`, rests on the take-off's own
    /// floor before its run-up: a slow press ([`Kind::Slow`]) is pressed from rest, its walk-up `backs[steps]` m back along its
    /// heading from its press point, and the client's body put there at the take-off's height comes to rest
    /// ([`crate::motion::ClientBody::at_rest`]) within [`LAND_HEIGHT_M`] of it; a press with a run-up walked in (walk, sprint,
    /// climb) has no rest and does. The body, not the grid's floors: on level_03 day 2's slope under the 2.13 m climb the rest of
    /// slow 4 steps 0.2 m out, (8.76, -21.61), lies in a cell whose floor is 0.18 m under the take-off and 0.38 m across from one
    /// at its height, while the body comes to rest there 0.29 m under it (rig_real_v3, the run-up's settle steps).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rest_on_takeoff(
        &self,
        world: &Collision,
        s: &Settings,
        takeoff: Vec3,
        way: (f32, f32),
        aim: Aim,
        kind: Kind,
        lead: f32,
        backs: &[f32],
    ) -> bool {
        let Kind::Slow(steps) = kind else { return true };
        let n = Neighbour { side: aim.side_m(), turn: aim.turn_rad(), ..jump::neighbourhood()[0] };
        let at = jump::press_point(takeoff, way, lead, n);
        let (c, sn) = (n.turn.cos(), n.turn.sin());
        let heading = (way.0 * c - way.1 * sn, way.0 * sn + way.1 * c);
        let back = backs.get(usize::from(steps)).copied().unwrap_or(f32::NAN);
        let rest = Vec3::new(at.x - heading.0 * back, takeoff.y, at.z - heading.1 * back);
        if !rest.is_finite() {
            return false;
        }
        let yaw = crate::motion::yaw_of(heading);
        // Each distinct rest settled once on a thread: keyed by the world, the take-off, the rest point and the yaw, bit for bit
        // (the same answer as settling again; `s` is not in the key: a world is built and scanned with one settings set, its
        // build's). A hit asks the settling's queries again as their box (`query_bound::replay`), so a memo job that takes a kept
        // rest is marked out of its box as one that settles it.
        let bits = |v: Vec3| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()];
        // [tie-safe] The key holds the order and the watch (`ties::kept_key`); a kept rest gives its tie back.
        let key = (world.id(), bits(takeoff), bits(rest), yaw.to_bits(), crate::controller::ties::kept_key());
        if let Some((on, covered, tied)) = REST_CACHE.with(|c| c.borrow().get(&key).copied()) {
            crate::controller::query_bound::replay(world.id(), covered);
            crate::controller::ties::replay(tied);
            press_choice::rest_hit();
            return on;
        }
        let pass = crate::motion::Pass { world, settings: s };
        let started = std::time::Instant::now();
        let ((on, covered), tied) = crate::controller::ties::kept(|| {
            crate::controller::query_bound::recorded(world.id(), || {
                crate::motion::ClientBody::at_rest(&pass, rest, yaw).is_some_and(|b| (b.feet().y - takeoff.y).abs() <= LAND_HEIGHT_M)
            })
        });
        press_choice::rest_settled(started.elapsed());
        REST_CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() >= REST_CACHE_MAX {
                c.clear();
            }
            c.insert(key, (on, covered, tied));
        });
        on
    }
}

/// [F1b] The share of a neighbourhood's landing bits.
fn share_of(bits: u16) -> Share {
    Share::of_mask(gap::Mask::of_bits(bits).expect("a bit a neighbour"))
}

/// [A385] The presses flown, with their leads: the walk and the sprint at the gap links' `leads`, and the slow presses
/// ([`Kind::Slow`], each walk-up step count) from the take-off floor's centre to the last of `leads` by
/// [`gap::GAP_PRESS_STEP_M`] (a standing or slow press is pressed nearer the edge: Mamayev Kurgan R89, 0.1-0.4 m before the
/// take-off, owner-5 `a385-lost-links-client-truth.md` §1).
pub(super) fn presses(leads: &[f32]) -> Vec<(Kind, Vec<f32>)> {
    let last = leads.last().copied().unwrap_or(gap::GAP_PRESS_MAX_M);
    let n = (last / gap::GAP_PRESS_STEP_M).round() as usize;
    let near: Vec<f32> = (0..=n).map(|i| gap::GAP_PRESS_STEP_M * i as f32).collect();
    let mut out = vec![(Kind::Walk, leads.to_vec()), (Kind::Sprint, leads.to_vec())];
    out.extend((0..=jump::SLOW_STEPS_MAX).map(|k| (Kind::Slow(k), near.clone())));
    // [S1] The sprint climb, its run-up ending at each lead and the sprint held on (a take-off within the capsule's radius of
    // the face cannot be run up to: the body is held off it).
    out.push((Kind::Climb, leads.to_vec()));
    out
}

/// [item 10b] The rim link of a jump the aimed sweep made (`aimed`) or the held sweep (`held`): the higher share; the aimed
/// on a tie (a let-go press: no key held after the landing). The held sweep runs beside a made aimed press only where its
/// share is 0 (`fly_rim_todo`).
fn aimed_or_held(aimed: Option<Made>, held: Option<Made>) -> Option<Made> {
    match (aimed, held) {
        (Some(a), Some(h)) if h.share.rank() > a.share.rank() => Some(h),
        (Some(a), _) => Some(a),
        (None, h) => h,
    }
}

/// [A385, S1] A press's place on a tie of shares, the lower first: a sprint climb (nothing is pressed, so no press timing to
/// miss: owner-5 `railings-design.md` §2, S2), a walking press, a slow one (fewer steps first), then a sprint jump (it costs
/// stamina and needs the speed test).
fn rank(kind: Kind) -> u8 {
    match kind {
        Kind::Climb => 0,
        Kind::Walk => 1,
        Kind::Slow(k) => 2 + k,
        Kind::Sprint => 3 + jump::SLOW_STEPS_MAX,
        // [item 10] Last: it also needs the key held on after the landing.
        Kind::SprintHeld => 4 + jump::SLOW_STEPS_MAX,
    }
}

/// The leads a gap link may carry: [`gap::GAP_PRESS_MIN_M`] to [`gap::GAP_PRESS_MAX_M`] by [`gap::GAP_PRESS_STEP_M`] (the built
/// file's range, `PressLead::is_valid`).
pub(super) fn gap_leads() -> Vec<f32> {
    let n = ((gap::GAP_PRESS_MAX_M - gap::GAP_PRESS_MIN_M) / gap::GAP_PRESS_STEP_M).round() as usize;
    (0..=n).map(|i| gap::GAP_PRESS_MIN_M + gap::GAP_PRESS_STEP_M * i as f32).collect()
}

/// The farthest a rim gap's landing face is searched from the take-off floor's centre, metres: the sprint clip's travel to its
/// apex (2.65 m, frame 14, PROVEN, the clip) from the nearest press a gap link makes ([`gap::GAP_PRESS_MIN_M`] 0.6), and the
/// capsule's radius (0.38, it meets the face with its side): a face farther is not met before the clip comes down. Only bounds
/// the search; each link is flown.
pub const RIM_GAP_ACROSS_M: f32 = 2.65 - gap::GAP_PRESS_MIN_M + 0.38;

/// [body physics S5d, rule A] How many floors a rim jump's take-off may be back from its edge along a way down a slope
/// ([`super::Body::rim_walk_on`]): each walked by a Walk link along the way and lower than the last by [`WALK_ON_DROP_M`].
/// Tarakanovsky TDM's ramp (0.12 m a cell): its floors one and two back from the edge land onto the wall top, the edge does not.
/// Only bounds the search; each link is flown.
pub const WALK_ON_CELLS: usize = 3;
/// [rule A] A floor walked on is lower than the one before by at least this, m: a way down to the edge (a level floor's edge is
/// the plain search's).
pub const WALK_ON_DROP_M: f32 = 0.05;
/// [rule A] The top rises more than this over the last floor walked, m: the edge's own press is marginal there (from the
/// ramp's edge, 1.30 m under the top, no press lands).
pub const WALK_ON_EDGE_RISE_M: f32 = 1.0;
/// [rule A] … and no more than this over the take-off, m: a sprint's apex (1.35, the clip) less the room a top a run down to
/// it is jumped onto needs (from 0.61-0.84 m under, all six variants land in the exe). Only bounds the search.
pub const WALK_ON_RISE_M: f32 = 1.3;

impl WalkGrid {
    /// The edges up from each floor (A364 C2 rows 11/12, S1): along each way whose side has no link up (none, or a drop), across
    /// cells with no floor within a step of it, the first cell no farther than [`RIM_GAP_ACROSS_M`] with a floor rising more
    /// than `low` and no more than `high` (a floor higher than `high` is a wall and ends the search), as (from, to, way); none
    /// where `from` has an off-mesh link to `to` already.
    /// [body physics S5d, rule A] With [`super::Body::rim_walk_on`], also from a floor whose side has a Walk link down a slope
    /// to the edge ([`Self::walked_on`]): across the cells past a floor walked on, the first floor rising more than
    /// [`WALK_ON_EDGE_RISE_M`] (and a step) over that floor and no more than [`WALK_ON_RISE_M`] over the take-off.
    fn edges_up(&self, wide: &Wide, solids: &super::Solids, low: f32, high: f32) -> Vec<(u32, u32, usize)> {
        let mut todo: Vec<(u32, u32, usize)> = Vec::new();
        let mut push = |a: usize, b: u32, d: usize| {
            if wide.off.binary_search_by_key(&(a as u32, b), |l| (l.from, l.to)).is_err() {
                todo.push((a as u32, b, d));
            }
        };
        for a in 0..self.height.len() {
            let ha = self.height[a];
            for d in 0..DIRS.len() {
                if wide.links[a][d] == NONE || wide.kinds[a][d] == LinkKind::Drop || self.flown_jump(wide, a, d) {
                    if let Some(b) = self.top_across(solids, a, d, ha, |y| y - ha > low && y - ha <= high, high) {
                        push(a, b, d);
                    }
                    continue;
                }
                // [rule A] From the floors walked on down to the edge, the first that finds a top.
                for e in self.walked_on(wide, a, d) {
                    let he = self.height[e as usize];
                    let over = WALK_ON_EDGE_RISE_M.max(self.body.step);
                    if let Some(b) = self.top_across(solids, e as usize, d, he, |y| y - he > over && y - ha <= WALK_ON_RISE_M, high) {
                        push(a, b, d);
                        break;
                    }
                }
            }
        }
        todo
    }

    /// Across the cells past `from` along `d` with no floor within a step of `h`, the first cell no farther than
    /// [`RIM_GAP_ACROSS_M`] holding a floor whose height `takes`: that floor. A floor within a step of `h`, or one higher than
    /// `high` over it, ends the search (no gap; a wall). [row 31] Not a floor overhead with room under it (`gap_flown`'s
    /// `overhead`): a deck the jump passes beneath.
    fn top_across(&self, solids: &super::Solids, from: usize, d: usize, h: f32, takes: impl Fn(f32) -> bool, high: f32) -> Option<u32> {
        let step = self.body.step;
        let (i, k) = self.cell_xz(self.cell_of[from] as usize);
        let (di, dk) = DIRS[d];
        let stride = self.cell * ((di * di + dk * dk) as f32).sqrt();
        let mut g = 1;
        while g as f32 * stride <= RIM_GAP_ACROSS_M + 1e-4 {
            let cell = self.cell_index(i + g * di, k + g * dk)?;
            let floors = self.start[cell]..self.start[cell + 1];
            if let Some(b) = floors.clone().find(|&f| takes(self.height[f as usize])) {
                return Some(b);
            }
            if floors.clone().any(|f| {
                let rise = self.height[f as usize] - h;
                rise.abs() <= step || (rise > high && !self.overhead(solids, cell, f, h, high))
            }) {
                return None;
            }
            g += 1;
        }
        None
    }

    /// [body physics S5d, rule A] The floors walked on from `a` along `d` down to an edge ([`super::Body::rim_walk_on`]): up to
    /// [`WALK_ON_CELLS`], each by a Walk link along `d` and lower than the one before by [`WALK_ON_DROP_M`]. None without the
    /// switch.
    fn walked_on(&self, wide: &Wide, a: usize, d: usize) -> Vec<u32> {
        let mut out = Vec::new();
        if !self.body.rim_walk_on {
            return out;
        }
        let mut e = a;
        for _ in 0..WALK_ON_CELLS {
            let n = wide.links[e][d];
            if n == NONE || wide.kinds[e][d] != LinkKind::Walk || self.height[e] - self.height[n as usize] < WALK_ON_DROP_M {
                break;
            }
            e = n as usize;
            out.push(n);
        }
        out
    }

    /// [rule A] The height a rim jump from `a` along `d` to `b` lands up from ([`Self::rim_lands_on`]): the take-off's, or for a
    /// jump from back down a slope ([`Self::walked_on`]) the lowest floor walked on more than a step under `b`: the edge the jump
    /// is pressed over.
    pub(super) fn rim_base(&self, wide: &Wide, a: u32, b: u32, d: usize) -> f32 {
        let hb = self.height[b as usize];
        self.walked_on(wide, a as usize, d)
            .into_iter()
            .map(|e| self.height[e as usize])
            .filter(|&he| hb - he > self.body.step)
            .fold(self.height[a as usize], f32::min)
    }

    /// [C2 rows 11/12, S2] Whether `a`'s side `d` is a plain Jump link: flown as a rim jump too. Over
    /// [`MARGINAL_JUMP_M`](super::MARGINAL_JUMP_M) (C2: a School crate's +0.99 m was priced by a fixed penalty with no client
    /// basis; the client's walking jump from a run-up gets onto a rim to apex 0.998 + 0.66 m, exactness `notes-mapflights.md`
    /// §2), and [S2] from a step up (0.80-0.95 m: a sprinting body climbs it with no jump, owner-5 `railings-design.md` §2, S2;
    /// two ways for one pair, chosen per state by S6's reach, `WalkGrid::link_cost_reaching`).
    fn flown_jump(&self, wide: &Wide, a: usize, d: usize) -> bool {
        let b = wide.links[a][d];
        b != NONE && wide.kinds[a][d] == LinkKind::Jump && self.height[b as usize] - self.height[a] > self.body.step
    }

    /// [`Body::rim_jumps`]: every edge up from a floor whose side has no link up ([`Self::edges_up`]: across cells with no floor
    /// within a step, the first floor more than a step up and no higher than [`RIM_REACH_M`]; a Jump link up a ledge takes the
    /// side), flown over the presses ([`Self::best_press`]: the jumps and, [S1], the sprint climb) and made a GapJump with the
    /// press that lands. After the gap links (`wide.off`, kept sorted). Returns the stats and the jumps no press made, as
    /// (take-off, landing) (none was a link before).
    /// [C2 rows 11/12/14] Also the plain Jump links no press lands on the top of, as (take-off, way, 0) for the caller's cut, which
    /// keeps a floor's only way in or back (`cut_keeping_reach`).
    pub(super) fn fly_rim_jumps(
        &self,
        wide: &mut Wide,
        world: &Collision,
        s: &Settings,
        solids: &super::Solids,
        memo: &mut Memo,
    ) -> RimFlown {
        // [S1] From a step up: a sprinting body climbs an edge from 0.80 to 1.15 m with no jump ([`Kind::Climb`]), and an
        // edge there whose side has no link (no Jump link) is the builder's to fly.
        let todo = self.edges_up(wide, solids, self.body.step, RIM_REACH_M);
        self.fly_rim_todo(wide, world, s, todo, memo)
    }

    /// [`Self::fly_rim_jumps`] over the jumps `todo` (take-off, top, way): each flown over the presses and made a GapJump with
    /// the press that lands and stays. [S4] Also the Jump links the landing carry rule took away ([`super::Body::landing_carry`]):
    /// whether a body stays on a short top is the flight's to say, priced by its share, not a width's.
    pub(super) fn fly_rim_todo(
        &self,
        wide: &mut Wide,
        world: &Collision,
        s: &Settings,
        todo: Vec<(u32, u32, usize)>,
        memo: &mut Memo,
    ) -> RimFlown {
        let body = &self.body;
        let leads = gap_leads();
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: body.fastest_walk_cap };
        // The floors `a` has a link to already (its sides and its off-mesh links): a landing there makes no link.
        let linked = |a: NodeId| {
            let mut linked: Vec<NodeId> = wide.links[a as usize].iter().copied().filter(|&n| n != NONE).collect();
            let off = wide.off.partition_point(|o| o.from < a);
            linked.extend(wide.off[off..].iter().take_while(|o| o.from == a).map(|o| o.to));
            linked
        };
        // [C2 rows 11/12] A plain Jump link's own top is no link yet for its flight: the flown link may replace it.
        let plain: Vec<bool> =
            todo.iter().map(|&(a, b, d)| self.flown_jump(wide, a as usize, d) && wide.links[a as usize][d] == b).collect();
        // [incremental grids PR 5] The line's flights through the job memo (site `rim.line`, [`rim_line_job`]): each jump's item
        // carries what the job reads of the links (the floors `a` links to, less a plain Jump link's own top) and the digest of
        // the floors in its window; with the memo off (the default), `parallel` over the same job.
        // [rule A] The height each jump's presses land up from: the take-off's, or the edge's down a slope.
        let bases: Vec<f32> = todo.iter().map(|&(a, b, d)| self.rim_base(wide, a, b, d)).collect();
        let flown = self.fly_rim_line(world, s, &todo, &plain, &bases, &leads, kits, &linked, memo);
        // [R83] The aimed presses (`R83-FORMAT.md`, the bounded sweep): at the jumps no press on the line made, one of whose
        // flights came near the top, the walk and the sprint at [`AIMED_LEADS`] at each of [`AIMS`]; the best share wins.
        // [item 10] With whether a let-go sprint of the line's presses came to rest under the top (the held sweep's bound with
        // the aimed sweep's: Rudnya day 2's rest is the line's sprint at 1.6 m, a lead the aimed sweep does not fly; owner-5
        // `owner-5-pr1980-review-20261115.md` §3).
        let near: Vec<NearJump> = todo
            .iter()
            .zip(&flown)
            .zip(&plain)
            .zip(&bases)
            .filter(|(((_, p), _), _)| opens_sweeps(p))
            .map(|(((&t, p), &plain), &base)| (t, plain, p.under, base))
            .collect();
        // [incremental grids PR 6] Through the job memo (site `rim.aimed`, [`rim_aimed_job`]), as the line's flights above; with
        // the memo off (the default), `parallel` over the same job.
        let aimed = self.fly_rim_aimed(world, s, &near, kits, &linked, memo);
        let mut stats = RimStats { tried: todo.len(), aimed_tried: near.len(), ..RimStats::default() };
        let aimed_of: std::collections::HashMap<(u32, u32), Made> = near
            .iter()
            .zip(&aimed)
            .filter_map(|(&((a, b, _), _, _, _), (sweep, held))| aimed_or_held(sweep.made, held.and_then(|(m, _)| m)).map(|m| ((a, b), m)))
            .collect();
        stats.aimed_made = aimed.iter().filter(|(sweep, _)| sweep.made.is_some()).count();
        stats.aimed_flights = aimed.iter().map(|(sweep, _)| sweep.flights).sum();
        stats.held_tried = aimed.iter().filter(|(_, held)| held.is_some()).count();
        // [item 10b] The links the held sprint makes: where nothing else made the jump, or over a share-0 aimed press.
        stats.held_made = aimed
            .iter()
            .filter(|(sweep, held)| held.and_then(|(m, _)| m).is_some_and(|h| aimed_or_held(sweep.made, Some(h)) == Some(h)))
            .count();
        let share0 = |sweep: &AimedSweep| sweep.made.is_some_and(|m| m.share == Share::landed(0));
        stats.aimed_share0 = aimed.iter().filter(|(sweep, _)| share0(sweep)).count();
        stats.held_over_share0 = aimed.iter().filter(|(sweep, held)| share0(sweep) && held.is_some()).count();
        stats.held_replaced = aimed
            .iter()
            .filter(|(sweep, held)| share0(sweep) && held.and_then(|(m, _)| m).is_some_and(|h| aimed_or_held(sweep.made, Some(h)) == Some(h)))
            .count();
        stats.held_flights = aimed.iter().filter_map(|(_, held)| held.map(|(_, f)| f)).sum();
        stats.flights += stats.aimed_flights + stats.held_flights;
        let mut none = Vec::new();
        let mut replaced: Vec<(usize, usize)> = Vec::new();
        let mut cut: Vec<(u32, usize, f32)> = Vec::new();
        let first = wide.off.len();
        for ((&(a, b, d), p), &plain) in todo.iter().zip(&flown).zip(&plain) {
            stats.flights += p.flights;
            let aimed = aimed_of.get(&(a, b)).copied();
            // [C2 rows 11/12/14] A plain Jump link ([`Self::flown_jump`]) goes once flown: where a press lands on its top the flown
            // link (its press and share) is the way up; where none does, straight or aimed, no client press makes it and it is
            // not made, as a rim jump no press lands is not (the plain link's fixed price was a GUESS). Either way it is reported
            // with the jumps no press made when no flown link lands on its top. [S2] Where every press that lands on its top needs
            // the sprint with no walking press beside it ([`Takeoff::sprint_run_m`], [`Made::walk`]), it stays beside the flown
            // link: a body with no sprint keeps the Jump link, a sprinting one has both (S6's reach chooses). Only where a press
            // such a body plays lands on that top ([`Made::walker_lands`]: a slow press, which [`Made::walk`] cannot carry);
            // where none does, it goes and the flown sprint link is the one way up (owner-5's review: the flights show none for
            // that body, and S6 prices the sprint link at infinity for it).
            if plain {
                stats.jumps_flown += 1;
                let onto: Vec<&Made> = p.made.iter().chain(aimed.as_ref()).filter(|m| m.to == b).collect();
                if onto.iter().any(|m| m.press.sprint_run_m().is_none() || m.walk.is_some()) {
                    replaced.push((a as usize, d));
                } else if onto.iter().any(|m| m.walker_lands) {
                    stats.jumps_beside += 1;
                } else if !onto.is_empty() {
                    stats.jumps_sprint_only += 1;
                    replaced.push((a as usize, d));
                } else {
                    cut.push((a, d, 0.0));
                    if !(p.made.is_empty() && aimed.is_none()) {
                        none.push((a, b));
                    }
                }
            }
            if p.made.is_empty() && aimed.is_none() {
                none.push((a, b));
            }
            for &Made { to, press, share, walk, aim, .. } in p.made.iter().chain(aimed.as_ref()).chain(&p.others) {
                match press {
                    Takeoff::Press(_) => stats.walked += 1,
                    Takeoff::Slow { .. } => stats.slowed += 1,
                    Takeoff::Climb => stats.climbed += 1,
                    _ => stats.sprinted += 1,
                }
                stats.retargeted += usize::from(to != b);
                stats.with_walk += usize::from(walk.is_some());
                stats.by_share[share.class()] += 1;
                wide.off.push(OffLink { from: a, to, kind: LinkKind::GapJump, press, share, walk, aim, way: Some(GridWay::of_dir(d)) });
            }
        }
        stats.jumps_replaced = replaced.len();
        for (a, d) in replaced {
            wide.links[a][d] = NONE;
        }
        self.reanchor_crouched(wide, world, s, first, &leads, &mut stats, memo);
        // Two candidates of one take-off may land on the same floor: one link (the first, by the way's order).
        wide.off.sort_by_key(|l| (l.from, l.to));
        wide.off.dedup_by_key(|l| (l.from, l.to));
        (stats, none, cut)
    }

    /// [row 5] The rim links from `first` on whose take-off floor only a crouched body fits, moved to the standing floor behind
    /// it on their line ([`Self::standing_behind`]) and flown again from there ([`Self::best_press`] along the line from that
    /// floor to the link's top, the line the motor plays: `motor.rs` `jump_ahead` takes the way from the take-off to the
    /// landing). The client presses no jump from a crouch (the jump's gate 0x2FBDC0 -> 0x2FC230 reads `on_ground` 0x7EF90,
    /// false for a crouched capsule) and a standing body does not enter such a floor; rule (e) refuses a press POINT over one,
    /// but a press 1.6 m back from a crouch-only take-off was kept, and a route walked the body into the take-off and stalled
    /// there (Vector Laboratory pit ledge (4.5, 16.8, 6.3): 189 of 218 give-ups on the walk into (4.51, 17.00, 5.96), headroom
    /// 1.29 m; 654 such pressed links on that map's grid at 9694ea576). A link no press from the standing floor lands stays
    /// where it was (teach, do not cut), counted.
    #[allow(clippy::too_many_arguments)]
    fn reanchor_crouched(
        &self,
        wide: &mut Wide,
        world: &Collision,
        s: &Settings,
        first: usize,
        leads: &[f32],
        stats: &mut RimStats,
        memo: &mut Memo,
    ) {
        let back = leads.last().copied().unwrap_or(gap::GAP_PRESS_MAX_M);
        let crouched: Vec<usize> = (first..wide.off.len()).filter(|&i| !self.can_stand(wide.off[i].from)).collect();
        stats.crouched_takeoffs += crouched.len();
        let jobs: Vec<(usize, NodeId, NodeId)> = crouched
            .iter()
            .filter_map(|&i| {
                let l = wide.off[i];
                self.standing_behind(l.from, l.to, back).map(|a| (i, a, l.to))
            })
            .collect();
        // [memo floor] [`Self::best_press`] at the gap leads ([`gap_leads`], as `leads`) from each standing floor, through the memo's
        // press sites: the flights land as [`Self::rim_lands_on`] above the floor's height, on no floor it is linked to (its sides
        // and its off-mesh links, the pass's own links included), which the request carries.
        debug_assert_eq!(leads, &gap_leads()[..], "the press sites fly the gap leads");
        let ground = self.fall_ground();
        let reqs: Vec<super::narrow::PressReq> = jobs
            .iter()
            .map(|&(_, a, b)| {
                let (p, q) = (self.position(a), self.position(b));
                let len = p.distance_xz(q).max(1e-4);
                let mut linked: Vec<NodeId> = wide.links[a as usize].iter().copied().filter(|&n| n != NONE).collect();
                linked.extend(wide.off.iter().filter(|o| o.from == a).map(|o| o.to));
                linked.sort_unstable();
                linked.dedup();
                super::narrow::PressReq {
                    a,
                    b,
                    way: ((q.x - p.x) / len, (q.z - p.z) / len),
                    presses: super::narrow::PressSet::GapLeads,
                    aim: Aim::STRAIGHT,
                    ground,
                    lands: super::narrow::PressLands::RimLanding { linked: linked.into() },
                }
            })
            .collect();
        let flown = self.best_presses_memo(world, s, &reqs, memo);
        let mut moved = 0;
        // [retarget] Only a press onto the link's own landing: this flight's line is the one from the standing floor to it, which
        // is the moved link's own line (no grid way), so a press resting on another floor of the top would be pressed on a line
        // it was not flown on.
        for (&(i, a, b), p) in jobs.iter().zip(&flown) {
            stats.flights += p.flights;
            if let Some(&Made { to, press, share, walk, aim, .. }) = p.made.iter().find(|m| m.to == b) {
                wide.off[i] = OffLink { from: a, to, kind: LinkKind::GapJump, press, share, walk, aim, way: None };
                moved += 1;
            }
        }
        stats.reanchored += moved;
        stats.reanchor_kept += crouched.len() - moved;
    }

    /// [row 5] The first floor a standing body fits ([`Self::can_stand`]) back from the take-off `a` along its line to `b`, a
    /// cell at a time to `back` m, within a step of `a`'s height ([`super::Body::step`]): where the run-up of a press from `a`
    /// stands. None when there is none.
    pub(super) fn standing_behind(&self, a: NodeId, b: NodeId, back: f32) -> Option<NodeId> {
        let (p, q) = (self.position(a), self.position(b));
        let len = p.distance_xz(q).max(1e-4);
        let way = ((q.x - p.x) / len, (q.z - p.z) / len);
        (1..)
            .map(|k| k as f32 * self.cell)
            .take_while(|&m| m <= back + 1e-4)
            .filter_map(|m| self.floor_under(Vec3::new(p.x - way.0 * m, p.y, p.z - way.1 * m)))
            .find(|&f| f != a && self.can_stand(f) && (self.height[f as usize] - p.y).abs() <= self.body.step)
    }

    /// [S1] Where a flight with no jump (a sprint climb, [`jump::climb_flight`]) ends: its last two steps on the ground
    /// (`on_ground` 0x7EF90), over the floor under the last ([`Self::floor_under`]).
    fn climb_end(&self, steps: &[FlightStep]) -> Option<NodeId> {
        let [.., before, last] = steps else { return None };
        (before.on_ground && last.on_ground && !steps.iter().any(|f| f.in_jump)).then(|| self.floor_under(last.feet)).flatten()
    }

    /// [A385 rule (d)] The risers' presses ([`Riser`]): every Walk link rising [`super::Body::walked_step`] or more, flown over the rim jumps' presses ([`Self::best_press`], landing on the
    /// riser's top, [`Self::riser_lands_on`]) into `wide.riser`, sorted; `stats` counts them.
    pub(super) fn fly_risers(&self, wide: &mut Wide, world: &Collision, s: &Settings, stats: &mut RimStats, memo: &mut Memo) {
        let walked = self.body.walked_step();
        let mut todo: Vec<(u32, u32, usize)> = Vec::new();
        for a in 0..self.height.len() {
            for d in 0..DIRS.len() {
                let b = wide.links[a][d];
                if b != NONE && wide.kinds[a][d] == LinkKind::Walk && self.height[b as usize] - self.height[a] >= walked {
                    todo.push((a as u32, b, d));
                }
            }
        }
        // [incremental grids] [`Self::best_press`] at the gap leads of each riser, through the memo's press sites.
        let ground = self.fall_ground();
        let reqs: Vec<super::narrow::PressReq> = todo
            .iter()
            .map(|&(a, b, d)| super::narrow::PressReq {
                a,
                b,
                way: rim_way(d),
                presses: super::narrow::PressSet::GapLeads,
                aim: Aim::STRAIGHT,
                ground,
                lands: super::narrow::PressLands::Riser,
            })
            .collect();
        let flown = self.best_presses_memo(world, s, &reqs, memo);
        stats.risers += todo.len();
        for (&(a, b, _), p) in todo.iter().zip(&flown) {
            stats.flights += p.flights;
            // A riser's presses all land on its top ([`Self::riser_lands_on`]): one floor, so one press at most.
            let riser = match p.made.first().copied() {
                Some(Made { press, share, .. }) => {
                    match press {
                        Takeoff::Sprint(_) => stats.risers_sprinted += 1,
                        Takeoff::Slow { .. } => stats.risers_slowed += 1,
                        Takeoff::Climb => stats.risers_climbed += 1,
                        _ => stats.risers_walked += 1,
                    }
                    stats.risers_by_share[share.class()] += 1;
                    Riser::Pressed { press, share }
                }
                None => Riser::NoPress,
            };
            wide.riser.push((a, b, riser));
        }
        wide.riser.sort_by_key(|&(a, b, _)| (a, b));
        wide.riser.dedup_by_key(|&mut (a, b, _)| (a, b));
    }
}


/// [incremental grids PR 5] One job of the rim line site: the jump (take-off `a`, top `b`, way `d`), whether it is a plain
/// Jump link's own top ([C2 rows 11/12]), the floors `a` has a link to already (a landing there makes no link; less `b` for a
/// plain Jump link), and the digest of the floors in its window ([`Windows::of_floors`]).
#[derive(Clone, Debug)]
pub(super) struct RimLineItem {
    a: NodeId,
    b: NodeId,
    d: usize,
    plain: bool,
    /// [rule A] The height its presses land up from ([`WalkGrid::rim_base`]).
    base: f32,
    linked: Vec<NodeId>,
    window: super::memo::Window,
}

/// [incremental grids] A job's box: its window's.
impl super::memo::Placed for RimLineItem {
    fn bound(&self) -> Option<crate::controller::query_bound::WorldBox> {
        self.window.bound
    }
}

crate::memo_ctx! {
    /// [incremental grids PR 5] The rim line site's context: the leads, [incremental grids (a)] the grid body's walk cap (not the
    /// fastest kit's: its flights are the rim line fast site's), the reach and the window (hashed), and the grid, the world and the
    /// tick's settings, read through the items' windows and the memo's global inputs.
    pub(super) struct RimLineCtx<'a> {
        leads: Vec<f32>,
        body_cap: f32,
        reach_m: f32,
        window_cells: i64,
    } through {
        grid: &'a WalkGrid,
        world: &'a Collision,
        s: &'a Settings,
    }
}

/// [incremental grids PR 5] A rim line job's result: [incremental grids (a)] the press's scan ([`WalkGrid::scan_press_with`]: its
/// flights at the body's cap) and how far from the take-off its flights went (the window's check).
#[derive(Clone, Debug, Default)]
pub(super) struct RimLineOut {
    scan: PressScan,
    reach_m: f32,
}

impl Default for PressScan {
    fn default() -> Self {
        PressScan { aim: Aim::STRAIGHT, made: Vec::new(), others: Vec::new(), flights: 0, near: false, under: false, fast: Vec::new() }
    }
}

/// [incremental grids (a)] One job of a rim fast site (`rim.line.fast`, `rim.aimed.fast`): a rim job's jump as its scan site's
/// item has it (take-off `a`, top `b`, way `d`, the base and the floors linked already, which its landings read), the digest of
/// the floors in its window (the fastest kit's reach), and the fastest kit's flights its scans left ([`PressScan::fast`]), each
/// scan with its aim.
#[derive(Clone, Debug)]
pub(super) struct RimFastItem {
    a: NodeId,
    b: NodeId,
    d: usize,
    base: f32,
    linked: Vec<NodeId>,
    window: super::memo::Window,
    scans: Vec<(Aim, Vec<FastReq>)>,
}

/// [incremental grids] A job's box: its window's.
impl super::memo::Placed for RimFastItem {
    fn bound(&self) -> Option<crate::controller::query_bound::WorldBox> {
        self.window.bound
    }
}

crate::memo_ctx! {
    /// [incremental grids (a)] A rim fast site's context: the walk caps (the fastest kit's with them), the reach and the window
    /// (hashed), and the grid, the world and the tick's settings, read through the items' windows and the memo's global inputs.
    pub(super) struct RimFastCtx<'a> {
        kits: Kits,
        reach_m: f32,
        window_cells: i64,
    } through {
        grid: &'a WalkGrid,
        world: &'a Collision,
        s: &'a Settings,
    }
}

/// [incremental grids (a)] A rim fast job's result: each scan's fastest kit's flights ([`WalkGrid::fly_fast`]), in the item's
/// order, and how far from the take-off they went.
#[derive(Clone, Debug, Default)]
pub(super) struct RimFastOut {
    fast: Vec<Vec<FastOut>>,
    reach_m: f32,
}

/// [incremental grids (a)] A rim fast site's key of a job: its floors by their stable ids, its way and base, the floors it has
/// links to, its window, and each scan's aim and fastest kit's flights (gait, lead, top).
fn rim_fast_key(_: &RimFastCtx<'_>, ids: &StableIds, item: &RimFastItem) -> u128 {
    let mut d = Digest128::default();
    ids.id(item.a).feed(&mut d);
    ids.id(item.b).feed(&mut d);
    d.u64(item.d as u64);
    d.u32(item.base.to_bits());
    d.u64(item.linked.len() as u64);
    for &n in &item.linked {
        ids.id(n).feed(&mut d);
    }
    d.u64(item.scans.len() as u64);
    for (aim, reqs) in &item.scans {
        d.u32(aim.side_m().to_bits());
        d.u32(aim.turn_rad().to_bits());
        d.u64(reqs.len() as u64);
        for r in reqs {
            fast_req_feed(r, ids, &mut d);
        }
    }
    d.finish()
}

/// [incremental grids (a)] A fastest kit's flight in a key: its gait, lead and top (by its stable id).
pub(super) fn fast_req_feed(r: &FastReq, ids: &StableIds, d: &mut Digest128) {
    kind_feed(r.kind, d);
    d.u32(r.lead.to_bits());
    ids.id(r.to).feed(d);
}

/// [incremental grids (a)] A press's gait in a key.
pub(super) fn kind_feed(kind: Kind, d: &mut Digest128) {
    match kind {
        Kind::Walk => d.u32(0),
        Kind::Slow(steps) => {
            d.u32(1);
            d.u32(u32::from(steps));
        }
        Kind::Climb => d.u32(2),
        Kind::Sprint => d.u32(3),
        Kind::SprintHeld => d.u32(4),
    }
}

/// [incremental grids (a)] A rim fast site's job: the fastest kit's flight of each scored press its scans left, landing as the
/// rim job's own flights do ([`WalkGrid::rim_lands_on`]), and the farthest any step of them went from the take-off.
fn rim_fast_job(ctx: &RimFastCtx<'_>, item: &RimFastItem) -> RimFastOut {
    let grid = ctx.grid;
    let takeoff = grid.position(item.a);
    let reach = std::cell::Cell::new(0.0f32);
    let lands = |st: &[FlightStep]| {
        for f in st {
            reach.set(reach.get().max(f.feet.distance_xz(takeoff)));
        }
        grid.rim_lands_on(st, item.base, &item.linked)
    };
    let way = rim_way(item.d);
    let fast = item
        .scans
        .iter()
        .map(|(aim, reqs)| reqs.iter().map(|&r| grid.fly_fast(ctx.world, ctx.s, item.a, way, *aim, r, &lands, ctx.kits, grid.fall_ground())).collect())
        .collect();
    RimFastOut { fast, reach_m: reach.get() }
}

impl WalkGrid {
    /// [incremental grids (a)] The rim fast site `id` ([`rim_fast_job`]) over `items`, with the fastest kit's window: each item's
    /// flights, in order. With the memo on, a flight past [`WalkGrid::flight_reach_m`] stops the build, as for the scans.
    fn fly_rim_fast(&self, world: &Collision, s: &Settings, id: &'static str, items: &[RimFastItem], kits: Kits, memo: &mut Memo) -> Vec<RimFastOut> {
        let on = memo.mode() != Mode::Off;
        let (reach_m, window_cells) = (self.flight_reach_m(), self.rim_window_cells(self.flight_reach_m()));
        let ctx = RimFastCtx { kits, reach_m, window_cells, grid: self, world, s };
        let site = Site { id, source: crate::source::site(id) };
        let out = memo.run(site, self, &ctx, items, rim_fast_key, rim_fast_job);
        if on {
            let farthest = out.iter().map(|o| o.reach_m).fold(0.0f32, f32::max);
            eprintln!(
                "memo: {id}: {} jumps, {} fastest kit's flights, the farthest {farthest:.2} m from its take-off (window {reach_m} m, \
                 {window_cells} cells)",
                out.len(),
                items.iter().flat_map(|i| &i.scans).map(|(_, r)| r.len()).sum::<usize>()
            );
            assert!(
                farthest <= reach_m,
                "memo: ERROR site {id}: a flight went {farthest} m from its take-off, past the window's {reach_m} m (WalkGrid::flight_reach_m)"
            );
        }
        out
    }

    /// [incremental grids (a)] A rim site's window for flights that go at most `reach_m` from their take-off: the reach, then a
    /// landing's floor ([`Self::floor_under`]: the body's radius about the feet) and its own top ([`OWN_TOP_FLAT_M`] about it),
    /// and a cell for the feet's place in theirs.
    pub(super) fn rim_window_cells(&self, reach_m: f32) -> i64 {
        ((reach_m + self.body.radius + OWN_TOP_FLAT_M + self.cell) / self.cell).ceil() as i64
    }
}

/// [incremental grids PR 5] The rim line site's key of a job: its floors by their stable ids, its way, whether it is a plain
/// Jump link's own top, the floors it has links to, and its window.
fn rim_line_key(_: &RimLineCtx<'_>, ids: &StableIds, item: &RimLineItem) -> u128 {
    let mut d = Digest128::default();
    ids.id(item.a).feed(&mut d);
    ids.id(item.b).feed(&mut d);
    d.u64(item.d as u64);
    item.plain.feed(&mut d);
    d.u32(item.base.to_bits());
    d.u64(item.linked.len() as u64);
    for &n in &item.linked {
        ids.id(n).feed(&mut d);
    }
    d.finish()
}

/// [incremental grids PR 5] The rim line site's job: the line's presses from `a` toward `b` ([`WalkGrid::best_press`] at the
/// gap leads), as `fly_rim_todo` flew them, and the farthest any step of its flights went from the take-off.
fn rim_line_job(ctx: &RimLineCtx<'_>, item: &RimLineItem) -> RimLineOut {
    let grid = ctx.grid;
    let takeoff = grid.position(item.a);
    let reach = std::cell::Cell::new(0.0f32);
    let lands = |st: &[FlightStep]| {
        for f in st {
            reach.set(reach.get().max(f.feet.distance_xz(takeoff)));
        }
        grid.rim_lands_on(st, item.base, &item.linked)
    };
    let scan = grid.scan_press_with(ctx.world, ctx.s, item.a, item.b, rim_way(item.d), &presses(&ctx.leads), Aim::STRAIGHT, &lands, ctx.body_cap, grid.fall_ground(), None);
    RimLineOut { scan, reach_m: reach.get() }
}

/// The unit vector of direction `d` ([`DIRS`]) on the ground, as `fly_rim_todo`'s `way`.
pub(super) fn rim_way(d: usize) -> (f32, f32) {
    let (di, dk) = DIRS[d];
    let l = ((di * di + dk * dk) as f32).sqrt();
    (di as f32 / l, dk as f32 / l)
}

impl WalkGrid {
    /// [incremental grids PR 5] `fly_rim_todo`'s line flights through the memo's site `rim.line` ([`rim_line_job`]), each
    /// result at its jump's place. With the memo on, a press point or a flight past [`WalkGrid::flight_reach_m`] stops the build: its
    /// window would not hold every floor its job read, and a stored result could outlive a change there.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fly_rim_line(
        &self,
        world: &Collision,
        s: &Settings,
        todo: &[(u32, u32, usize)],
        plain: &[bool],
        bases: &[f32],
        leads: &[f32],
        kits: Kits,
        linked: &impl Fn(NodeId) -> Vec<NodeId>,
        memo: &mut Memo,
    ) -> Vec<RimPress> {
        let on = memo.mode() != Mode::Off;
        // [incremental grids (a)] The window of the scan: its flights' reach at the body's cap ([`Self::flight_reach_at`]).
        let reach_m = self.flight_reach_at(kits.body);
        let window_cells = self.rim_window_cells(reach_m);
        let windows = on.then(|| Windows::of_floors(self));
        // [memo windows in parallel] Each jump's window, made on the machine's threads.
        let wins = super::memo::windows_each(windows.as_ref(), todo, |w, &(a, _, _)| {
            w.around_in(world, self.cell_of[a as usize] as usize, window_cells)
        });
        let items: Vec<RimLineItem> = todo
            .iter()
            .zip(plain)
            .zip(bases)
            .zip(wins)
            .map(|(((&(a, b, d), &plain), &base), window)| {
                let mut linked = linked(a);
                if plain {
                    linked.retain(|&n| n != b);
                }
                // [rule A fix] A jump from back down a slope lands up from the edge, under its take-off: the take-off itself may
                // be a step over the edge, and a flight back down onto it no link (it made a GapJump from a floor to itself,
                // which a grid's read refuses). A jump from its edge's own height lands over its take-off: nothing to add.
                if base < self.height[a as usize] {
                    linked.push(a);
                }
                RimLineItem { a, b, d, plain, base, linked, window }
            })
            .collect();
        if on {
            // The press points: the last lead, and the neighbours' lead and side about it.
            let n = jump::neighbourhood();
            let press_m = leads.iter().copied().fold(0.0f32, f32::max)
                + n.iter().map(|n| n.lead.abs()).fold(0.0f32, f32::max)
                + n.iter().map(|n| n.side.abs()).fold(0.0f32, f32::max);
            assert!(
                press_m <= reach_m,
                "memo: ERROR site rim.line: a press point {press_m} m from its take-off, past the window's {reach_m} m"
            );
        }
        let ctx = RimLineCtx { leads: leads.to_vec(), body_cap: kits.body, reach_m, window_cells, grid: self, world, s };
        let site = Site { id: "rim.line", source: crate::source::site("rim.line") };
        let out = memo.run(site, self, &ctx, &items, rim_line_key, rim_line_job);
        if on {
            let farthest = out.iter().map(|o| o.reach_m).fold(0.0f32, f32::max);
            eprintln!(
                "memo: rim.line: {} jumps, the farthest flight {farthest:.2} m from its take-off (window {reach_m} m, \
                 {window_cells} cells)",
                out.len()
            );
            assert!(
                farthest <= reach_m,
                "memo: ERROR site rim.line: a flight went {farthest} m from its take-off, past the window's {reach_m} m \
                 (WalkGrid::flight_reach_at)"
            );
        }
        // [incremental grids (a)] The fastest kit's flights the scans left, in the fast site's window.
        let fast_cells = self.rim_window_cells(self.flight_reach_m());
        // [memo windows in parallel] Each jump's fast window, made on the machine's threads.
        let fast_wins = super::memo::windows_each(windows.as_ref(), &items, |w, i| {
            w.around_in(world, self.cell_of[i.a as usize] as usize, fast_cells)
        });
        let fast_items: Vec<RimFastItem> = items
            .iter()
            .zip(&out)
            .zip(fast_wins)
            .map(|((i, o), window)| RimFastItem {
                a: i.a,
                b: i.b,
                d: i.d,
                base: i.base,
                linked: i.linked.clone(),
                window,
                scans: vec![(o.scan.aim, o.scan.fast.clone())],
            })
            .collect();
        let fast = self.fly_rim_fast(world, s, "rim.line.fast", &fast_items, kits, memo);
        out.iter().zip(&fast).map(|(o, f)| finish_press(&o.scan, &f.fast[0])).collect()
    }
}

/// [incremental grids PR 6] What `fly_rim_todo` keeps of a jump's aimed and held sweeps: the aimed sweep, and the held one
/// (its press, its flights) where it was flown.
/// [R83] A jump the aimed sweep flies: the jump (take-off, top, way), whether it is a plain Jump link's own top, whether a
/// let-go sprint of the line's presses came to rest under the top, and [rule A] the height its presses land up from.
pub(super) type NearJump = ((u32, u32, usize), bool, bool, f32);

pub(super) type AimedAndHeld = (AimedSweep, Option<(Option<Made>, usize)>);

/// [incremental grids PR 6] One job of the rim aimed site: a jump no press on the line made, one of whose line flights came
/// near its top ([`RimPress::near`]): the jump (take-off `a`, top `b`, way `d`), whether it is a plain Jump link's own top,
/// whether a let-go sprint of the line's presses came to rest under the top ([`RimPress::under`], the held sweep's bound), the
/// floors `a` has a link to already (less `b` for a plain Jump link), and the digest of the floors in its window.
#[derive(Clone, Debug)]
pub(super) struct RimAimedItem {
    a: NodeId,
    b: NodeId,
    d: usize,
    plain: bool,
    line_under: bool,
    /// [rule A] The height its presses land up from ([`WalkGrid::rim_base`]).
    base: f32,
    linked: Vec<NodeId>,
    window: super::memo::Window,
}

/// [incremental grids] A job's box: its window's.
impl super::memo::Placed for RimAimedItem {
    fn bound(&self) -> Option<crate::controller::query_bound::WorldBox> {
        self.window.bound
    }
}

crate::memo_ctx! {
    /// [incremental grids PR 6] The rim aimed site's context: [incremental grids (a)] the grid body's walk cap (the fastest kit's
    /// flights are the rim aimed fast site's), the reach and the window (hashed), and the grid, the world and the tick's
    /// settings, read through the items' windows and the memo's global inputs.
    pub(super) struct RimAimedCtx<'a> {
        body_cap: f32,
        reach_m: f32,
        window_cells: i64,
    } through {
        grid: &'a WalkGrid,
        world: &'a Collision,
        s: &'a Settings,
    }
}

/// [incremental grids PR 6] A rim aimed job's result: [incremental grids (a)] the aimed sweep's scans, one an aim
/// ([`aimed_aims`]), the held sweep's where it may be flown ([`rim_aimed_job`]), and how far from the take-off their flights went
/// (the window's check).
#[derive(Clone, Debug, Default)]
pub(super) struct RimAimedOut {
    aimed: Vec<PressScan>,
    held: Option<Vec<PressScan>>,
    reach_m: f32,
}

/// [incremental grids (a)] Whether the rim aimed job flies the held sprints after the aimed `sweep` ([item 10], [item 10b]): no
/// aimed press made the jump, or the best one made it at share 0, and a let-go sprint of the line or the sweep came to rest
/// under the top.
///
/// [tie-safe] And the content order's own aimed sweep would fly it too ([`AimedSweep::own`]): an aimed link the settling
/// took away opens no held sweep the content order never flew.
fn held_flown(sweep: &AimedSweep, line_under: bool) -> bool {
    let none_or_bare = |m: Option<Made>| m.is_none_or(|m| m.share == Share::landed(0));
    none_or_bare(sweep.made) && none_or_bare(sweep.own) && (line_under || sweep.under)
}

/// [incremental grids (a)] Whether the rim aimed job scans the held sweep after the aimed `sweep` finished with no fastest
/// kit's flight landing: wherever [`held_flown`] may hold of the real sweep, so with either of its two results alone
/// ([tie-safe] the settled one, the content order's own).
fn held_scanned(sweep: &AimedSweep, line_under: bool) -> bool {
    let none_or_bare = |m: Option<Made>| m.is_none_or(|m| m.share == Share::landed(0));
    (none_or_bare(sweep.made) || none_or_bare(sweep.own)) && (line_under || sweep.under)
}

/// [incremental grids PR 6] The rim aimed site's key of a job: its floors by their stable ids, its way, the plain-top and
/// under flags, the floors it has links to, and its window.
fn rim_aimed_key(_: &RimAimedCtx<'_>, ids: &StableIds, item: &RimAimedItem) -> u128 {
    let mut d = Digest128::default();
    ids.id(item.a).feed(&mut d);
    ids.id(item.b).feed(&mut d);
    d.u64(item.d as u64);
    item.plain.feed(&mut d);
    item.line_under.feed(&mut d);
    d.u32(item.base.to_bits());
    d.u64(item.linked.len() as u64);
    for &n in &item.linked {
        ids.id(n).feed(&mut d);
    }
    d.finish()
}

/// [incremental grids PR 6] The rim aimed site's job, as `fly_rim_todo` flew it: the aimed sweep from `a` toward `b`, then
/// [item 10] the held sprints (`Kind::SprintHeld`) where neither the line's presses nor the aimed ones made the jump, or
/// [item 10b] the aimed press made it at share 0 (one exact press no neighbour backs: a bot's press error fails it), and a
/// let-go sprint came to rest under the top; and the farthest any step of their flights went from the take-off.
fn rim_aimed_job(ctx: &RimAimedCtx<'_>, item: &RimAimedItem) -> RimAimedOut {
    let grid = ctx.grid;
    let takeoff = grid.position(item.a);
    let reach = std::cell::Cell::new(0.0f32);
    let lands = |st: &[FlightStep]| {
        for f in st {
            reach.set(reach.get().max(f.feet.distance_xz(takeoff)));
        }
        grid.rim_lands_on(st, item.base, &item.linked)
    };
    let way = rim_way(item.d);
    let scan = |presses: &[(Kind, Vec<f32>)], aim: Aim, bar: &SweepBar| {
        grid.scan_press_with(ctx.world, ctx.s, item.a, item.b, way, presses, aim, &lands, ctx.body_cap, grid.fall_ground(), Some(bar))
    };
    let aimed_p = aimed_presses();
    // [builder cuts 3] Each sweep's scans share its bar ([`SweepBar`]): the aimed sweep's, then the held sweep's own.
    let bar = SweepBar::default();
    let aimed: Vec<PressScan> = aimed_aims().into_iter().map(|aim| scan(&aimed_p, aim, &bar)).collect();
    // [incremental grids (a)] The held sweep is flown when the aimed sweep with no fastest kit's flight landing would fly it:
    // whenever the real sweep flies it, so does this one. Its best press's share is 0 only when every aim's best is, and a
    // fastest kit's bit only raises a press over share 0; whether any aim made the jump and the rests under the top are the body
    // flights' alone. [`WalkGrid::fly_rim_aimed`] keeps it only where the real sweep flies it.
    let none = aimed_of(aimed.iter().map(|s| finish_press(s, &vec![FastOut::default(); s.fast.len()])).collect());
    let held_p = held_presses();
    let bar = SweepBar::default();
    let held = held_scanned(&none, item.line_under).then(|| held_aims().into_iter().map(|aim| scan(&held_p, aim, &bar)).collect());
    RimAimedOut { aimed, held, reach_m: reach.get() }
}

impl WalkGrid {
    /// [incremental grids PR 6] `fly_rim_todo`'s aimed and held sweeps through the memo's site `rim.aimed`
    /// ([`rim_aimed_job`]), each result at its jump's place. With the memo on, a press point or a flight past
    /// [`WalkGrid::flight_reach_m`] stops the build, as for the line's flights ([`Self::fly_rim_line`]).
    pub(super) fn fly_rim_aimed(
        &self,
        world: &Collision,
        s: &Settings,
        near: &[NearJump],
        kits: Kits,
        linked: &impl Fn(NodeId) -> Vec<NodeId>,
        memo: &mut Memo,
    ) -> Vec<AimedAndHeld> {
        let on = memo.mode() != Mode::Off;
        // [incremental grids (a)] The window of the scan: its flights' reach at the body's cap.
        let reach_m = self.flight_reach_at(kits.body);
        let window_cells = self.rim_window_cells(reach_m);
        let windows = on.then(|| Windows::of_floors(self));
        // [memo windows in parallel] Each jump's window, made on the machine's threads.
        let wins = super::memo::windows_each(windows.as_ref(), near, |w, &((a, _, _), ..)| {
            w.around_in(world, self.cell_of[a as usize] as usize, window_cells)
        });
        let items: Vec<RimAimedItem> = near
            .iter()
            .zip(wins)
            .map(|(&((a, b, d), plain, line_under, base), window)| {
                // [C2 rows 11/12] As in the line's flights: a plain Jump link's own top is no link yet.
                let mut linked = linked(a);
                if plain {
                    linked.retain(|&n| n != b);
                }
                // [rule A fix] As the line's flights: the take-off is no landing for a jump from back down a slope.
                if base < self.height[a as usize] {
                    linked.push(a);
                }
                RimAimedItem { a, b, d, plain, line_under, base, linked, window }
            })
            .collect();
        if on {
            // The press points: either sweep's last lead, the neighbours' lead and side about it, and the widest aim's side.
            let n = jump::neighbourhood();
            let aim_m = AIMS
                .iter()
                .map(|&(side, turn)| Aim::new(side, turn).expect("an aim in range").side_m().abs())
                .fold(0.0f32, f32::max);
            let press_m = AIMED_LEADS.iter().chain(&HELD_LEADS).copied().fold(0.0f32, f32::max)
                + n.iter().map(|n| n.lead.abs()).fold(0.0f32, f32::max)
                + n.iter().map(|n| n.side.abs()).fold(0.0f32, f32::max)
                + aim_m;
            assert!(
                press_m <= reach_m,
                "memo: ERROR site rim.aimed: a press point {press_m} m from its take-off, past the window's {reach_m} m"
            );
        }
        let ctx = RimAimedCtx { body_cap: kits.body, reach_m, window_cells, grid: self, world, s };
        let site = Site { id: "rim.aimed", source: crate::source::site("rim.aimed") };
        let out = memo.run(site, self, &ctx, &items, rim_aimed_key, rim_aimed_job);
        if on {
            let farthest = out.iter().map(|o| o.reach_m).fold(0.0f32, f32::max);
            eprintln!(
                "memo: rim.aimed: {} jumps, the farthest flight {farthest:.2} m from its take-off (window {reach_m} m, \
                 {window_cells} cells)",
                out.len()
            );
            assert!(
                farthest <= reach_m,
                "memo: ERROR site rim.aimed: a flight went {farthest} m from its take-off, past the window's {reach_m} m \
                 (WalkGrid::flight_reach_at)"
            );
        }
        // [incremental grids (a)] The fastest kit's flights of every scan, the aimed sweep's then the held one's.
        let fast_cells = self.rim_window_cells(self.flight_reach_m());
        // [memo windows in parallel] Each jump's fast window, made on the machine's threads.
        let fast_wins = super::memo::windows_each(windows.as_ref(), &items, |w, i| {
            w.around_in(world, self.cell_of[i.a as usize] as usize, fast_cells)
        });
        let fast_items: Vec<RimFastItem> = items
            .iter()
            .zip(&out)
            .zip(fast_wins)
            .map(|((i, o), window)| RimFastItem {
                a: i.a,
                b: i.b,
                d: i.d,
                base: i.base,
                linked: i.linked.clone(),
                window,
                scans: o.aimed.iter().chain(o.held.iter().flatten()).map(|s| (s.aim, s.fast.clone())).collect(),
            })
            .collect();
        let fast = self.fly_rim_fast(world, s, "rim.aimed.fast", &fast_items, kits, memo);
        let mut extra_held = 0usize;
        let result: Vec<AimedAndHeld> = items
            .iter()
            .zip(out.iter().zip(&fast))
            .map(|(i, (o, f))| {
                let (fa, fh) = f.fast.split_at(o.aimed.len());
                let sweep = aimed_of(o.aimed.iter().zip(fa).map(|(s, b)| finish_press(s, b)).collect());
                let held = held_flown(&sweep, i.line_under).then(|| {
                    let scans = o.held.as_ref().expect("the held sweep is scanned wherever the aimed sweep flies it (rim_aimed_job)");
                    held_of(scans.iter().zip(fh).map(|(s, b)| finish_press(s, b)).collect())
                });
                extra_held += usize::from(held.is_none() && o.held.is_some());
                (sweep, held)
            })
            .collect();
        if on {
            eprintln!("memo: rim.aimed: {extra_held} held sweeps scanned that the fastest kit's flights then left unflown");
        }
        result
    }
}

/// [incremental grids PR 5] The memo's codecs of the rim line site's results: every field, the floors by their stable ids.
impl MemoCodec for Made {
    const TAG: u32 = 0x4d41_4401;
    fn encode(&self, out: &mut Codec<'_>) {
        out.put_node(self.to);
        self.press.encode(out);
        self.share.encode(out);
        match self.walk {
            None => out.put_u8(0),
            Some((lead, share)) => {
                out.put_u8(1);
                lead.encode(out);
                share.encode(out);
            }
        }
        self.aim.encode(out);
        self.walker_lands.encode(out);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        let to = input.node()?;
        let press = Takeoff::decode(input)?;
        let share = Share::decode(input)?;
        let walk = match input.u8()? {
            0 => None,
            1 => Some((PressLead::decode(input)?, Share::decode(input)?)),
            _ => return None,
        };
        let aim = Aim::decode(input)?;
        let walker_lands = bool::decode(input)?;
        Some(Made { to, press, share, walk, aim, walker_lands })
    }
}

impl MemoCodec for RimPress {
    const TAG: u32 = 0x5250_5203;
    fn encode(&self, out: &mut Codec<'_>) {
        self.made.encode(out);
        self.others.encode(out);
        out.put_u32(u32::try_from(self.flights).expect("a press's flights fit 32 bits"));
        self.near.encode(out);
        self.under.encode(out);
        self.own.encode(out);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(RimPress {
            made: Vec::<Made>::decode(input)?,
            others: Vec::<Made>::decode(input)?,
            flights: input.u32()? as usize,
            near: bool::decode(input)?,
            under: bool::decode(input)?,
            own: Vec::<Made>::decode(input)?,
        })
    }
}

impl MemoCodec for RimLineOut {
    const TAG: u32 = 0x524c_4f02;
    fn encode(&self, out: &mut Codec<'_>) {
        self.scan.encode(out);
        out.put_f32(self.reach_m);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(RimLineOut { scan: PressScan::decode(input)?, reach_m: input.f32()? })
    }
}

/// [incremental grids (a)] A press's gait.
impl MemoCodec for Kind {
    const TAG: u32 = 0x4b49_4e01;
    fn encode(&self, out: &mut Codec<'_>) {
        match *self {
            Kind::Walk => out.put_u8(0),
            Kind::Slow(steps) => {
                out.put_u8(1);
                out.put_u8(steps);
            }
            Kind::Climb => out.put_u8(2),
            Kind::Sprint => out.put_u8(3),
            Kind::SprintHeld => out.put_u8(4),
        }
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(match input.u8()? {
            0 => Kind::Walk,
            1 => Kind::Slow(input.u8()?),
            2 => Kind::Climb,
            3 => Kind::Sprint,
            4 => Kind::SprintHeld,
            _ => return None,
        })
    }
}

/// [incremental grids (a)] The scans' results: every field, the floors by their stable ids.
impl MemoCodec for Scored {
    const TAG: u32 = 0x5343_4f04;
    fn encode(&self, out: &mut Codec<'_>) {
        self.kind.encode(out);
        out.put_f32(self.lead);
        out.put_u32(u32::from(self.bits));
        // 0: no fastest kit's flight; else its index and one.
        out.put_u32(self.fast.map_or(0, |f| f + 1));
        self.rest.encode(out);
        out.put_u32(u32::from(self.content));
        self.content_rest.encode(out);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(Scored {
            kind: Kind::decode(input)?,
            lead: input.f32()?,
            bits: u16::try_from(input.u32()?).ok()?,
            fast: input.u32()?.checked_sub(1),
            rest: Rest::decode(input)?,
            content: u16::try_from(input.u32()?).ok()?,
            content_rest: Rest::decode(input)?,
        })
    }
}

impl MemoCodec for Rest {
    const TAG: u32 = 0x5253_5401;
    fn encode(&self, out: &mut Codec<'_>) {
        out.put_u32(match self {
            Rest::Unjudged => 0,
            Rest::On => 1,
            Rest::Off => 2,
        });
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        match input.u32()? {
            0 => Some(Rest::Unjudged),
            1 => Some(Rest::On),
            2 => Some(Rest::Off),
            _ => None,
        }
    }
}

impl MemoCodec for Lost {
    const TAG: u32 = 0x4c4f_5301;
    fn encode(&self, out: &mut Codec<'_>) {
        self.kind.encode(out);
        out.put_f32(self.lead);
        out.put_u32(u32::from(self.bits));
        out.put_u32(self.fast);
        self.rest.encode(out);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(Lost { kind: Kind::decode(input)?, lead: input.f32()?, bits: u16::try_from(input.u32()?).ok()?, fast: input.u32()?, rest: Rest::decode(input)? })
    }
}

impl MemoCodec for OntoScan {
    const TAG: u32 = 0x4f4e_5402;
    fn encode(&self, out: &mut Codec<'_>) {
        out.put_node(self.to);
        self.scored.encode(out);
        self.lost.encode(out);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(OntoScan { to: input.node()?, scored: Vec::<Scored>::decode(input)?, lost: Vec::<Lost>::decode(input)? })
    }
}

impl MemoCodec for FastReq {
    const TAG: u32 = 0x4652_5101;
    fn encode(&self, out: &mut Codec<'_>) {
        self.kind.encode(out);
        out.put_f32(self.lead);
        out.put_node(self.to);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(FastReq { kind: Kind::decode(input)?, lead: input.f32()?, to: input.node()? })
    }
}

impl MemoCodec for PressScan {
    const TAG: u32 = 0x5053_4301;
    fn encode(&self, out: &mut Codec<'_>) {
        self.aim.encode(out);
        self.made.encode(out);
        self.others.encode(out);
        out.put_u32(u32::try_from(self.flights).expect("a scan's flights fit 32 bits"));
        self.near.encode(out);
        self.under.encode(out);
        self.fast.encode(out);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        let scan = PressScan {
            aim: Aim::decode(input)?,
            made: Vec::<OntoScan>::decode(input)?,
            others: Vec::<OntoScan>::decode(input)?,
            flights: input.u32()? as usize,
            near: bool::decode(input)?,
            under: bool::decode(input)?,
            fast: Vec::<FastReq>::decode(input)?,
        };
        // Every scored press's fastest kit's flight is one of its scan's.
        let n = scan.fast.len();
        let tops = || scan.made.iter().chain(&scan.others);
        (tops().flat_map(|o| &o.scored).all(|s| s.fast.is_none_or(|f| (f as usize) < n)) && tops().flat_map(|o| &o.lost).all(|l| (l.fast as usize) < n)).then_some(scan)
    }
}

/// [incremental grids (a)] The fast sites' results: every field.
impl MemoCodec for FastOut {
    const TAG: u32 = 0x464f_5502;
    fn encode(&self, out: &mut Codec<'_>) {
        self.lands.encode(out);
        out.put_u32(u32::try_from(self.flights).expect("a press's flights fit 32 bits"));
        self.content.encode(out);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(FastOut { lands: bool::decode(input)?, flights: input.u32()? as usize, content: bool::decode(input)? })
    }
}

impl MemoCodec for RimFastOut {
    const TAG: u32 = 0x5246_4f01;
    fn encode(&self, out: &mut Codec<'_>) {
        self.fast.encode(out);
        out.put_f32(self.reach_m);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(RimFastOut { fast: Vec::<Vec<FastOut>>::decode(input)?, reach_m: input.f32()? })
    }
}

/// [incremental grids PR 6] The rim aimed site's results: every field.
impl MemoCodec for AimedSweep {
    const TAG: u32 = 0x5241_5302;
    fn encode(&self, out: &mut Codec<'_>) {
        self.made.encode(out);
        out.put_u32(u32::try_from(self.flights).expect("a sweep's flights fit 32 bits"));
        self.under.encode(out);
        self.own.encode(out);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        Some(AimedSweep {
            made: Option::<Made>::decode(input)?,
            flights: input.u32()? as usize,
            under: bool::decode(input)?,
            own: Option::<Made>::decode(input)?,
        })
    }
}

/// [incremental grids (a)] The scans of the aimed sweep and, where scanned, of the held one (an aim each, in [`aimed_aims`]' and
/// [`held_aims`]' order: a count that is not theirs reads as no result).
impl MemoCodec for RimAimedOut {
    const TAG: u32 = 0x5241_4f02;
    fn encode(&self, out: &mut Codec<'_>) {
        self.aimed.encode(out);
        self.held.encode(out);
        out.put_f32(self.reach_m);
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        let aimed = Vec::<PressScan>::decode(input)?;
        let held = Option::<Vec<PressScan>>::decode(input)?;
        let counts = aimed.len() == aimed_aims().len() && held.as_ref().is_none_or(|h| h.len() == held_aims().len());
        counts.then_some(())?;
        Some(RimAimedOut { aimed, held, reach_m: input.f32()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Body, BuildStats, OffMeshLinks, STANDING_JUMP_M};
    use crate::{Triangle, WalkerBehaviour};

    /// [press rest] The choice with the rules judged: the usable press in the middle of a run of three landing leads is taken
    /// over the run's end with more landing neighbours (with the rules unjudged, the end, as before); a slow press resting off
    /// the take-off's floor is passed over for one resting on it, and taken when it is the only one.
    #[test]
    fn a_press_is_chosen_resting_on_the_take_off_and_in_the_middle_of_its_run() {
        let slow = |steps: u8, lead: f32| Takeoff::Slow { lead: PressLead::from_metres(lead), steps };
        let cand = |kind: Kind, lead: f32, bits: u16, rest: Rest| (kind, lead, bits.count_ones() as u8, bits, rest);
        // Leads 0.0, 0.1, 0.2 of slow 4: each usable, the last with its sides too.
        let run = |rest: Rest| {
            vec![cand(Kind::Slow(4), 0.0, 0b1_1001, rest), cand(Kind::Slow(4), 0.1, 0b0_1101, rest), cand(Kind::Slow(4), 0.2, 0b110_0111, rest)]
        };
        assert_eq!(finish_scored(0, &run(Rest::Unjudged)).press, slow(4, 0.2), "unjudged: the most neighbours, as before");
        assert_eq!(finish_scored(0, &run(Rest::On)).press, slow(4, 0.1), "judged: the middle of the run");
        let behind = vec![cand(Kind::Slow(4), 0.2, 0b110_0111, Rest::Off), cand(Kind::Slow(1), 0.3, 0b0_0111, Rest::On)];
        assert_eq!(finish_scored(0, &behind).press, slow(1, 0.3), "the rest behind the step is passed over");
        let only = vec![cand(Kind::Slow(4), 0.2, 0b110_0111, Rest::Off)];
        assert_eq!(finish_scored(0, &only).press, slow(4, 0.2), "no other press: the link keeps it");
    }

    /// [tie-safe] A tie may take away, never promote ([`pinned`]). Slow presses of 4 steps at leads 0.0 to 0.4, each usable,
    /// the one at 0.3 with two more neighbours: the content order takes the middle of the run, 0.2. With the press at 0.1
    /// lost to the settling the run is cut, the settled choice is 0.3 and it is priced higher: the link is the content
    /// order's press, with the bits it has settled. With 0.2 lost too, no link. A settled choice that is another press but
    /// priced no higher stands, and so does the content order's own.
    #[test]
    fn a_press_the_settling_promoted_gives_way_to_the_content_orders_own() {
        let cand = |lead: f32, bits: u16| -> Cand { (Kind::Slow(4), lead, bits.count_ones() as u8, bits, Rest::On) };
        let (five, seven) = (0b110_0111, 0b1_1110_0111);
        let leads = [0.0, 0.1, 0.2, 0.3, 0.4];
        let content: Vec<Cand> = leads.iter().map(|&l| cand(l, if l == 0.3 { seven } else { five })).collect();
        let without = |lost: &[f32]| content.iter().copied().filter(|c| !lost.contains(&c.1)).collect::<Vec<Cand>>();
        let lead = |c: Option<Cand>| c.map(|c| c.1);
        assert_eq!(lead(pinned(&content, &content)), Some(0.2), "nothing unsettled: the middle of the run");
        assert_eq!(lead(chosen(&without(&[0.1]), false)), Some(0.3), "the run cut at 0.1: the settled choice moves");
        assert_eq!(lead(pinned(&without(&[0.1]), &content)), Some(0.2), "promoted: the content order's press");
        assert_eq!(lead(pinned(&without(&[0.1, 0.2]), &content)), None, "promoted, and the content order's press lost: no link");
        // The content order's press survives with fewer bits: the link carries those.
        let thinned: Vec<Cand> = without(&[0.1]).into_iter().map(|c| if c.1 == 0.2 { cand(0.2, 0b100_0111) } else { c }).collect();
        assert_eq!(pinned(&thinned, &content).map(|c| (c.1, c.3)), Some((0.2, 0b100_0111)));
        // Another press, priced no higher: the settled choice stands.
        let level: Vec<Cand> = leads.iter().map(|&l| cand(l, five)).collect();
        let cut: Vec<Cand> = level.iter().copied().filter(|c| c.1 != 0.1).collect();
        assert_eq!(lead(pinned(&cut, &level)), Some(0.3));
        // The content order's press resting off the take-off's floor in the other order is no press of the link.
        let off: Vec<Cand> = without(&[0.1]).into_iter().map(|c| if c.1 == 0.2 { (c.0, c.1, c.2, c.3, Rest::Off) } else { c }).collect();
        assert_eq!(lead(pinned(&off, &content)), None);
        // A top's scan with a lost press ([`finish_onto`]): the fastest kit's flight lands in the content order alone.
        let scored = |lead: f32, bits: u16, fast: u32| Scored { kind: Kind::Slow(4), lead, bits, fast: Some(fast), rest: Rest::On, content: bits, content_rest: Rest::On };
        let onto = OntoScan {
            to: 3,
            scored: vec![scored(0.0, five, 0), scored(0.2, five, 1), scored(0.3, seven, 2), scored(0.4, five, 3)],
            lost: vec![Lost { kind: Kind::Slow(4), lead: 0.1, bits: five, fast: 4, rest: Rest::On }],
        };
        let fast = vec![FastOut { lands: false, flights: 1, content: true }; 5];
        let made = finish_onto(&onto, &fast).expect("the content order's press survives");
        assert_eq!((made.to, made.press, made.share), (3, Takeoff::Slow { lead: PressLead::from_metres(0.2), steps: 4 }, share_of(five)));
        let gone = OntoScan { scored: onto.scored.iter().copied().filter(|s| s.lead != 0.2).collect(), lost: vec![onto.lost[0], Lost { lead: 0.2, fast: 1, ..onto.lost[0] }], ..onto };
        assert_eq!(finish_onto(&gone, &fast), None);
        // [tie-safe] A link the settling took away opens no sweep ([`opens_sweeps`], [`RimPress::own`]): the scan's line has
        // no link, a flight came near, and the content order's own play made the link (its press at 0.2).
        let req = |lead: f32| FastReq { kind: Kind::Slow(4), lead, to: 3 };
        let scan = |made: Vec<OntoScan>| PressScan { aim: Aim::STRAIGHT, made, others: Vec::new(), flights: 9, near: true, under: false, fast: [0.0, 0.2, 0.3, 0.4, 0.1].map(req).to_vec() };
        let dropped = finish_press(&scan(vec![gone.clone()]), &fast);
        assert!(dropped.made.is_empty() && dropped.near, "{dropped:?}");
        assert_eq!(dropped.own.iter().map(|m| (m.to, m.press)).collect::<Vec<_>>(), vec![(3, Takeoff::Slow { lead: PressLead::from_metres(0.2), steps: 4 })]);
        assert!(!opens_sweeps(&dropped), "the content order's play made the line's link: no sweep");
        // A top only the content order's play lands on (every press a lost one) makes no link and counts as its own.
        let only_own = finish_press(&scan(vec![OntoScan { scored: Vec::new(), ..gone }]), &fast);
        assert!(only_own.made.is_empty() && only_own.own.len() == 1 && !opens_sweeps(&only_own), "{only_own:?}");
        // No link in either play: the sweep is flown, as before.
        let bare = finish_press(&scan(Vec::new()), &fast);
        assert!(bare.own.is_empty() && opens_sweeps(&bare));
        assert!(!opens_sweeps(&RimPress { near: false, ..bare.clone() }), "no flight came near");
        // The held sweep after an aimed one ([`held_flown`]): flown where the aimed sweep made nothing or a bare press, in
        // the content order's own play too; scanned where either says so ([`held_scanned`]).
        let aimed = |share: Share| Made { to: 3, press: Takeoff::Sprint(PressLead::from_metres(1.2)), share, walk: None, aim: Aim::STRAIGHT, walker_lands: false };
        let sweep = |made: Option<Made>, own: Option<Made>| AimedSweep { made, flights: 0, under: true, own };
        assert!(held_flown(&sweep(None, None), false));
        assert!(held_flown(&sweep(Some(aimed(Share::landed(0))), Some(aimed(Share::landed(0)))), false));
        assert!(!held_flown(&sweep(None, Some(aimed(share_of(five)))), false), "the aimed link was taken away: no held sweep");
        assert!(held_scanned(&sweep(None, Some(aimed(share_of(five)))), false));
        assert!(!held_flown(&sweep(Some(aimed(share_of(five))), Some(aimed(share_of(five)))), false));
        assert!(!held_flown(&AimedSweep { under: false, ..sweep(None, None) }, false), "no rest under the top");
    }

    /// [tie-safe] A sprint link's walking press is pinned as its own press is ([`made_of`], [`kept`]). Walking presses at
    /// leads 0.0 to 0.4, the one at 0.3 with two more neighbours: the content order's is the middle of the run, 0.2. With
    /// 0.1 lost to the settling the settled one would be 0.3, priced higher: the link carries the content order's, with the
    /// bits it has settled; with 0.2 lost too it carries none. One priced no higher stands. A link by a walking or slow
    /// press carries none, and neither does one whose content order's play has no walking press.
    #[test]
    fn a_sprint_links_walking_press_is_not_moved_over_the_content_orders() {
        let walk = |lead: f32, bits: u16| -> Cand { (Kind::Walk, lead, bits.count_ones() as u8, bits, Rest::On) };
        let sprint: Cand = (Kind::Sprint, 1.2, 14, 0x3fff, Rest::On);
        let (five, seven) = (0b110_0111, 0b1_1110_0111);
        let leads = [0.0, 0.1, 0.2, 0.3, 0.4];
        let content: Vec<Cand> = leads.iter().map(|&l| walk(l, if l == 0.3 { seven } else { five })).chain([sprint]).collect();
        let without = |lost: &[f32]| content.iter().copied().filter(|c| !(c.0 == Kind::Walk && lost.contains(&c.1))).collect::<Vec<Cand>>();
        let at = |lead: f32, bits: u16| Some((PressLead::from_metres(lead), share_of(bits)));
        let carried = |scored: &[Cand], content: &[Cand]| made_of(7, scored, content, sprint).walk;
        assert_eq!(carried(&content, &content), at(0.2, five), "nothing unsettled: the middle of the run");
        assert_eq!(best_scored(&pool(&without(&[0.1])), Some(Kind::Walk), true).map(|c| c.1), Some(0.3), "the run cut at 0.1: the settled one moves");
        assert_eq!(carried(&without(&[0.1]), &content), at(0.2, five), "promoted: the content order's walking press");
        let thinned: Vec<Cand> = without(&[0.1]).into_iter().map(|c| if c.0 == Kind::Walk && c.1 == 0.2 { walk(0.2, 0b100_0111) } else { c }).collect();
        assert_eq!(carried(&thinned, &content), at(0.2, 0b100_0111), "with its settled bits");
        assert_eq!(carried(&without(&[0.1, 0.2]), &content), None, "the content order's walking press lost: none");
        let level: Vec<Cand> = leads.iter().map(|&l| walk(l, five)).chain([sprint]).collect();
        let cut: Vec<Cand> = level.iter().copied().filter(|c| !(c.0 == Kind::Walk && c.1 == 0.1)).collect();
        assert_eq!(carried(&cut, &level), at(0.3, five), "priced no higher: it stands");
        assert_eq!(made_of(7, &content, &content, walk(0.2, five)).walk, None, "a walking press's link carries none");
        assert_eq!(carried(&content, &[sprint]), None, "no walking press in the content order's play");
    }

    fn quad(tris: &mut Vec<Triangle>, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        tris.push(Triangle { v: [a, b, c], walker: WalkerBehaviour::BySlope });
        tris.push(Triangle { v: [a, c, d], walker: WalkerBehaviour::BySlope });
    }

    fn body(rim_jumps: bool) -> Body {
        Body { rim_jumps, exe_collision: true, start_witness: true, max_jump: STANDING_JUMP_M, ..Body::client() }
    }

    /// Ground at 0 for x < 5 and a block from x 5 to 12 whose top is `top` high, 6 m wide; a body starts at x 1: the grid, its
    /// rim stats and whether the top is reached.
    fn onto(top: f32, rim_jumps: bool) -> (WalkGrid, RimStats, bool) {
        let b = body(rim_jumps);
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(5.0, 0.0, 6.0));
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (grid, stats) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps);
        let up = grid.locate(Vec3::new(9.0, top, 3.0), 0.3).is_some_and(|n| grid.reached(n));
        (grid, stats.rim, up)
    }

    /// [body physics S5d, rule A] A ramp down along +x to an edge at x 2 (1.1 m over 4 m: 0.07 m a cell), a 1 m gap (its floor
    /// 3 m down) and a top 1.3 m over the edge (Tarakanovsky TDM's ramp onto the wall top: from its edge 1.30 m under the top no
    /// press lands, from 0.61-0.84 m under all six sprint variants land in the exe): the grid, its rim stats, the edge's height,
    /// and whether the top is reached.
    fn down_a_ramp(rim_walk_on: bool) -> (WalkGrid, RimStats, f32, bool) {
        let b = Body { rim_walk_on, ..body(true) };
        let (edge, top) = (0.0, 1.3);
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, edge + 1.1, 0.0), Vec3::new(-2.0, edge + 1.1, 6.0), Vec3::new(2.0, edge, 6.0), Vec3::new(2.0, edge, 0.0));
        quad(&mut tris, Vec3::new(-6.0, edge + 1.1, 0.0), Vec3::new(-6.0, edge + 1.1, 6.0), Vec3::new(-2.0, edge + 1.1, 6.0), Vec3::new(-2.0, edge + 1.1, 0.0));
        quad(&mut tris, Vec3::new(2.0, edge, 0.0), Vec3::new(2.0, -3.0, 0.0), Vec3::new(2.0, -3.0, 6.0), Vec3::new(2.0, edge, 6.0));
        quad(&mut tris, Vec3::new(2.0, -3.0, 0.0), Vec3::new(2.0, -3.0, 6.0), Vec3::new(3.0, -3.0, 6.0), Vec3::new(3.0, -3.0, 0.0));
        quad(&mut tris, Vec3::new(3.0, -3.0, 0.0), Vec3::new(3.0, top, 0.0), Vec3::new(3.0, top, 6.0), Vec3::new(3.0, -3.0, 6.0));
        quad(&mut tris, Vec3::new(3.0, top, 0.0), Vec3::new(3.0, top, 6.0), Vec3::new(10.0, top, 6.0), Vec3::new(10.0, top, 0.0));
        let start = [Vec3::new(-4.0, edge + 1.1, 3.0)];
        let (grid, stats) = WalkGrid::build_kept_with_links(&tris, [-6.0, 0.0, 10.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps);
        let up = grid.locate(Vec3::new(7.0, top, 3.0), 0.3).is_some_and(|n| grid.reached(n));
        (grid, stats.rim, edge, up)
    }

    /// [body physics S5d, rule A] With `rim_walk_on` the rim jumps are searched from the floors back down the ramp: a link onto
    /// the top is made from a floor over the edge's own (walked on to it), its presses landing up from the edge, and the top is
    /// reached; without it no rim link starts back up the ramp.
    #[test]
    fn a_rim_jump_is_searched_from_back_down_a_slope_to_its_edge() {
        let (grid, rim, edge, up) = down_a_ramp(true);
        let back = |g: &WalkGrid| g.off_links().iter().filter(|l| l.kind == LinkKind::GapJump && g.position(l.from).y > edge + 0.1).count();
        assert!(back(&grid) > 0 && up, "{rim:?}");
        let (grid_off, rim_off, _, _) = down_a_ramp(false);
        assert_eq!(back(&grid_off), 0, "{rim_off:?}");
        assert!(rim.tried > rim_off.tried, "{rim:?} {rim_off:?}");
    }

    /// [body physics S5b] Every stored rim press with a run-up has its stored run-in (`WalkGrid::run_in_of`, RunIn::of): the gait of
    /// its stored press, the moving steps its own run-up plays again, the stored lead and aim; the file keeps them, every field.
    #[test]
    fn a_stored_press_has_the_run_in_it_was_flown_with() {
        use crate::motion::RunGait;
        for top in [1.30, 1.40] {
            let (grid, _, _) = onto(top, true);
            assert_eq!(grid.run_ins.len(), grid.off.len(), "{top}: one run-in a link");
            let (caster, s) = body(true).controller();
            let mut tris = Vec::new();
            quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
            quad(&mut tris, Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
            quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(5.0, 0.0, 6.0));
            let world = crate::controller::Collision::build(&tris).with_caster(caster);
            let mut with_run_in = 0;
            for l in grid.off_links() {
                let Some(run_in) = grid.run_in_of(l, false) else {
                    assert!(matches!(l.press, Takeoff::Climb | Takeoff::WalkOff | Takeoff::WalkOffCrouched | Takeoff::Release { .. }), "{top}: {l:?}");
                    continue;
                };
                with_run_in += 1;
                let own = Neighbour { lead: 0.0, side: l.aim.side_m(), turn: l.aim.turn_rad(), dy: 0.0, fastest: false };
                let way = l.press_way(grid.position(l.from), grid.position(l.to));
                let moving = super::super::run_ins::press_moving(&world, &s, grid.position(l.from), way, l.press, own, jump::WALK_CAP_MS)
                    .expect("its run-up plays again");
                let (gait_ok, lead) = match (l.press, run_in.gait) {
                    (Takeoff::Press(lead), RunGait::Walk { ramp }) | (Takeoff::Slow { lead, .. }, RunGait::Walk { ramp }) => (ramp == u32::from(moving), lead),
                    (Takeoff::Sprint(lead) | Takeoff::SprintHeld(lead), RunGait::Sprint { steps, .. }) => (steps == u32::from(moving), lead),
                    _ => (false, PressLead::from_metres(0.0)),
                };
                assert!(gait_ok, "{top}: {l:?} {run_in:?} moving {moving}");
                assert_eq!((run_in.lead, run_in.side), (lead.metres(), l.aim.side_m()), "{top}: {l:?}");
            }
            assert!(with_run_in > 0, "{top}: some stored press has a run-up");
            let path = std::env::temp_dir().join(format!("srp-runin-{}-{top}.bin", std::process::id()));
            grid.write(&path, 11).unwrap();
            let back = WalkGrid::read(&path, 11, body(true)).unwrap();
            std::fs::remove_file(&path).ok();
            assert_eq!(back.run_ins, grid.run_ins, "{top}: the file keeps them");
            for l in grid.off_links() {
                assert_eq!(back.run_in_of(l, false), grid.run_in_of(l, false), "{top}: {l:?}");
                assert_eq!(back.run_in_of(l, true), grid.run_in_of(l, true), "{top}: {l:?}");
            }
            assert_eq!(back.digest(), grid.digest());
        }
    }

    /// A 1.30 m top (over the sprint jump's lowest top, 1.28) and a 1.40 m one are got onto by some client press: rim jumps are
    /// made with the press that lands (a gap link's, in the built file too) and the tops are reached; without rim jumps they are
    /// not. A 2.10 m top no press gets onto: no rim jump is made, and the build reports every one it flew.
    #[test]
    fn a_rim_jump_is_made_with_a_press_that_lands_and_not_where_none_does() {
        for top in [1.30, 1.40] {
            let (grid, rim, up) = onto(top, true);
            assert!(rim.walked + rim.slowed + rim.sprinted + rim.climbed > 0 && up, "{top}: {rim:?}");
            assert_eq!(grid.rim_unmade().len(), rim.tried - rim.walked - rim.slowed - rim.sprinted - rim.climbed, "{top}");
            let path = std::env::temp_dir().join(format!("srp-rim-{}-{top}.bin", std::process::id()));
            grid.write(&path, 11).unwrap();
            let back = WalkGrid::read(&path, 11, body(true)).unwrap();
            std::fs::remove_file(&path).ok();
            assert_eq!(back.digest(), grid.digest());
            let (_, _, up_off) = onto(top, false);
            assert!(!up_off, "{top}: no rim jumps, over the old cap");
        }
        let (grid, rim, up) = onto(2.10, true);
        assert!(rim.tried > 0 && rim.walked + rim.slowed + rim.sprinted + rim.climbed == 0 && !up, "2.10: {rim:?}");
        assert_eq!(grid.rim_unmade().len(), rim.tried);
    }

    /// [walk-face chain] Vector Laboratory day_2 (8.01, 11.59, -17.04): a box top 1 m up beside a 10 m pillar, all `walk`, the
    /// pillar's side vertical and in the same cells as the box top's edge. With `walk_face_stands` a body on the box top in those
    /// cells is not named on the pillar's top (the pillar's side is no way up: `WALK_FACE_CLIMB_NORMAL_Y`); climbing `walk`
    /// pieces chained up to a top still name a body down them (A389), `walk_chain_low`.
    #[test]
    fn a_box_top_beside_a_pillar_is_not_named_on_the_pillars_top() {
        let walk = WalkerBehaviour::Walk;
        let t = |v: [Vec3; 3]| Triangle { v, walker: walk };
        let rect = |x0: f32, x1: f32, y: f32| [t([Vec3::new(x0, y, 0.0), Vec3::new(x0, y, 10.0), Vec3::new(x1, y, 10.0)]), t([Vec3::new(x0, y, 0.0), Vec3::new(x1, y, 10.0), Vec3::new(x1, y, 0.0)])];
        let mut tris = Vec::new();
        tris.extend(rect(0.0, 10.0, 0.0));
        tris.extend(rect(3.0, 5.2, 1.0));
        // The pillar: its side at x 5.1 from 0 to 10 m, its top from x 5.1.
        tris.push(t([Vec3::new(5.1, 0.0, 0.0), Vec3::new(5.1, 0.0, 10.0), Vec3::new(5.1, 10.0, 10.0)]));
        tris.push(t([Vec3::new(5.1, 0.0, 0.0), Vec3::new(5.1, 10.0, 10.0), Vec3::new(5.1, 10.0, 0.0)]));
        tris.extend(rect(5.1, 7.0, 10.0));
        let body = Body { walk_face_stands: true, ..Body::default() };
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 10.0, 10.0], 0.25, body);
        for x in [5.05f32, 5.15] {
            let named = grid.floor_under(Vec3::new(x, 1.0, 5.0)).map(|f| grid.height[f as usize]);
            assert!(named.is_none_or(|h| (h - 1.0).abs() < 0.2), "a body on the box top at x {x}: named on {named:?}");
        }
        assert_eq!(grid.floor_under(Vec3::new(6.0, 10.0, 5.0)).map(|f| grid.height[f as usize]), Some(10.0), "the pillar's top");
        // The chain itself: pieces (low, high) of a merged span under its top.
        assert_eq!(super::super::walk_chain_low(10.0, &mut [(1.0, 1.0), (10.0, 10.0)]), 10.0, "a box top under the pillar's top: not chained");
        assert_eq!(super::super::walk_chain_low(1.0, &mut [(0.0, 0.6), (0.55, 1.0)]), 0.0, "a climbing face up to the top: chained down");
        assert_eq!(super::super::walk_chain_low(3.0, &mut [(0.0, 0.5), (1.0, 3.0)]), 1.0, "a piece under a gap: not chained");
        assert_eq!(super::super::walk_chain_low(3.0, &mut [(0.0, 0.5)]), f32::INFINITY, "no climbing piece at the top: no naming down");
    }

    /// [row 5] The 1.30 m block's top reaches out 0.5 m over the ground as a lip (as the Vector Laboratory pit's rim over its
    /// ledge): the ground under the lip is a floor only a crouched body fits. Rim links made from it are moved to the standing
    /// floor behind on their line and flown again from there; none pressed from a crouch-only floor is left but those counted
    /// kept, and the top is reached.
    #[test]
    fn a_rim_jump_from_under_a_lip_is_pressed_from_the_standing_floor_behind() {
        let b = body(true);
        let (top, lip) = (1.30, 4.5);
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(lip, top, 0.0), Vec3::new(lip, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top - 0.1, 0.0), Vec3::new(5.0, top - 0.1, 6.0), Vec3::new(5.0, 0.0, 6.0));
        quad(&mut tris, Vec3::new(lip, top - 0.1, 0.0), Vec3::new(5.0, top - 0.1, 0.0), Vec3::new(5.0, top - 0.1, 6.0), Vec3::new(lip, top - 0.1, 6.0));
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (grid, stats) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps);
        let rim = stats.rim;
        let under = grid.locate(Vec3::new(4.85, 0.0, 3.0), 0.3).expect("a floor under the lip");
        assert!(!grid.can_stand(under), "the floor under the lip is crouch-only");
        let pressed = |l: &&OffLink| !matches!(l.press, Takeoff::WalkOff | Takeoff::Release { .. });
        let left = grid.off_links().iter().filter(pressed).filter(|l| !grid.can_stand(l.from)).count();
        println!("{rim:?}; left {left}");
        assert!(rim.crouched_takeoffs > 0 && rim.reanchored > 0, "{rim:?}");
        assert_eq!(rim.crouched_takeoffs, rim.reanchored + rim.reanchor_kept);
        assert!(left <= rim.reanchor_kept, "{left} pressed links from a crouch-only floor, {} kept", rim.reanchor_kept);
        let up = grid.locate(Vec3::new(9.0, top, 3.0), 0.3).is_some_and(|n| grid.reached(n));
        assert!(up, "the top is reached");
    }

    /// [memo floor] The lip of [`a_rim_jump_from_under_a_lip_is_pressed_from_the_standing_floor_behind`]'s test.
    fn lip_tris() -> Vec<Triangle> {
        let (top, lip) = (1.30, 4.5);
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(lip, top, 0.0), Vec3::new(lip, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top - 0.1, 0.0), Vec3::new(5.0, top - 0.1, 6.0), Vec3::new(5.0, 0.0, 6.0));
        quad(&mut tris, Vec3::new(lip, top - 0.1, 0.0), Vec3::new(5.0, top - 0.1, 0.0), Vec3::new(5.0, top - 0.1, 6.0), Vec3::new(lip, top - 0.1, 6.0));
        tris
    }

    /// [memo floor] A re-anchored take-off's flights through the press sites (a request landing as [`WalkGrid::rim_lands_on`]) are
    /// [`WalkGrid::best_press`]'s at the gap leads, memo off, written and used, with no floor linked and with the top linked; the
    /// linked request takes none of the unlinked one's stored results (the linked floors are in the press sites' keys).
    #[test]
    fn a_reanchored_takeoff_through_the_press_sites_is_best_press() {
        use crate::grid::memo::{Memo, Mode};
        let b = body(true);
        let tris = lip_tris();
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (grid, _) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps);
        // The pass runs before the build packs the grid: its tables empty, as a memo site sees them.
        let grid = grid.memo_unpacked();
        let (caster, s) = b.controller();
        let world = Collision::build(&tris).with_caster(caster);
        let under = grid.locate(Vec3::new(4.85, 0.0, 3.0), 0.3).expect("a floor under the lip");
        let top = grid.locate(Vec3::new(5.4, 1.30, 3.0), 0.3).expect("a floor on the top");
        let leads = gap_leads();
        let a = grid.standing_behind(under, top, leads.last().copied().unwrap_or(gap::GAP_PRESS_MAX_M)).expect("a standing floor behind");
        let (p, q) = (grid.position(a), grid.position(top));
        let len = p.distance_xz(q).max(1e-4);
        let way = ((q.x - p.x) / len, (q.z - p.z) / len);
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: grid.body.fastest_walk_cap };
        let dir = std::env::temp_dir().join(format!("srp-memo-reanchor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for linked in [vec![], vec![top]] {
            let own = grid.best_press(&world, &s, a, top, way, &leads, |st| grid.rim_lands_on(st, grid.height[a as usize], &linked), kits, grid.fall_ground());
            assert!(own.flights > 0, "flown");
            let req = super::super::narrow::PressReq {
                a,
                b: top,
                way,
                presses: super::super::narrow::PressSet::GapLeads,
                aim: Aim::STRAIGHT,
                ground: grid.fall_ground(),
                lands: super::super::narrow::PressLands::RimLanding { linked: linked.clone().into() },
            };
            if !linked.is_empty() {
                // The store holds only the unlinked request's results: the linked floors are in the key, so none is taken.
                let mut memo = Memo::new(Mode::Use, dir.clone(), 31);
                let got = grid.best_presses_memo(&world, &s, std::slice::from_ref(&req), &mut memo);
                assert_eq!(format!("{:?}", got[0]), format!("{own:?}"), "linked {linked:?}, use over the unlinked store");
                assert!(memo.stats.iter().any(|st| st.items > 0), "{:?}", memo.stats);
                assert!(memo.stats.iter().all(|st| st.hits == 0 && st.misses == st.items), "linked in the key: {:?}", memo.stats);
            }
            for (mode, what) in [(Mode::Off, "off"), (Mode::WriteOnly, "write-only"), (Mode::Use, "use")] {
                let mut memo = if mode == Mode::Off { Memo::off() } else { Memo::new(mode, dir.clone(), 31) };
                let got = grid.best_presses_memo(&world, &s, std::slice::from_ref(&req), &mut memo);
                assert_eq!(format!("{:?}", got[0]), format!("{own:?}"), "linked {linked:?}, {what}");
                if mode == Mode::Use {
                    assert!(memo.stats.iter().all(|st| st.hits == st.items && st.errors == 0), "linked {linked:?}: {:?}", memo.stats);
                }
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [memo floor] The lip's build through the memo is the full build (the re-anchoring's flights in the press sites), written,
    /// used and verified.
    #[test]
    fn a_lip_build_through_the_memo_is_the_full_build() {
        use crate::grid::memo::{Memo, Mode, SiteStats};
        let b = body(true);
        let tris = lip_tris();
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let dir = std::env::temp_dir().join(format!("srp-memo-lip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let build = |memo: &mut Memo| WalkGrid::build_kept_memo(&tris, None, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps, memo);
        let (full, full_stats) = build(&mut Memo::off());
        assert!(full_stats.rim.reanchored > 0, "{:?}", full_stats.rim);
        let check = |memo: &Memo, (grid, stats): (WalkGrid, BuildStats), what: &str, ok: &dyn Fn(&SiteStats) -> bool| {
            assert_eq!(grid.digest_full(), full.digest_full(), "{what}");
            assert_eq!(grid.off_links(), full.off_links(), "{what}: the off links in memory, every field");
            assert_eq!(stats.rim.reanchored, full_stats.rim.reanchored, "{what}");
            assert!(memo.stats.iter().any(|s| s.site == "press.scan" && s.items > 0), "{what}: {:?}", memo.stats);
            for s in &memo.stats {
                assert!(ok(s), "{what}: {s:?}");
            }
        };
        let mut written = Memo::new(Mode::WriteOnly, dir.clone(), 37);
        let g = build(&mut written);
        check(&written, g, "write-only", &|s| s.hits == 0 && s.written == s.items);
        let mut used = Memo::new(Mode::Use, dir.clone(), 37);
        let g = build(&mut used);
        check(&used, g, "use", &|s| s.misses == 0 && s.hits == s.items && s.errors == 0);
        let mut verified = Memo::new(Mode::Verify { per_million: 1_000_000 }, dir.clone(), 37);
        let g = build(&mut verified);
        check(&verified, g, "verify=1", &|s| s.verified == s.hits && s.errors == 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [A385 §4] The share's classes and price: every neighbour lands, no extra try; 7 of 14, one; none, 14 (the largest, kept);
    /// not flown, none; owner-5's classes at 0.2 and 0.6 of 14; a built byte over 14 that is not the unflown mark is refused.
    /// [S1] A sprinting body climbs an edge to 1.15 m with no jump (owner-5 F3): the rim links of a block 1.00 m high carry the
    /// sprint climb (on a tie of shares it goes first: nothing is pressed), and kept through the built file; tops of 0.90 and
    /// 1.10 m are reached (by the climb or a press of a higher share); a 1.30 m top is no climb.
    #[test]
    fn an_edge_to_1_15_m_is_climbed_at_a_sprint() {
        for top in [0.90, 1.00, 1.10, 1.30] {
            let (grid, rim, up) = onto(top, true);
            let climbs = grid.off_links().iter().filter(|l| l.press == Takeoff::Climb).count();
            assert!(up, "{top}: {rim:?}");
            assert_eq!(climbs, rim.climbed, "{top}");
            if top == 1.00 {
                assert!(climbs > 0, "{rim:?}");
                let path = std::env::temp_dir().join(format!("srp-climb-{}.bin", std::process::id()));
                grid.write(&path, 11).unwrap();
                let back = WalkGrid::read(&path, 11, body(true)).unwrap();
                std::fs::remove_file(&path).ok();
                assert_eq!(back.digest(), grid.digest());
                assert_eq!(back.off_links().iter().filter(|l| l.press == Takeoff::Climb).count(), climbs);
            }
            if top > jump::SPRINT_CLIMB_MAX_M {
                assert_eq!(climbs, 0, "{top}");
            }
        }
    }

    /// [item 10b] Over a share-0 aimed press the held sprint's link wins only at a higher share; on a tie the aimed one; with no
    /// aimed press the held one.
    #[test]
    fn a_held_sprint_replaces_an_aimed_press_only_at_a_higher_share() {
        let made = |press: Takeoff, n: u8| Made {
            to: 7,
            press,
            share: Share::landed(n),
            walk: None,
            aim: Aim::new(-3, 6).unwrap(),
            walker_lands: false,
        };
        let aimed0 = made(Takeoff::Sprint(PressLead::from_metres(1.2)), 0);
        let held = |n| made(Takeoff::SprintHeld(PressLead::from_metres(1.6)), n);
        assert_eq!(aimed_or_held(Some(aimed0), Some(held(2))), Some(held(2)));
        assert_eq!(aimed_or_held(Some(aimed0), Some(held(0))), Some(aimed0));
        assert_eq!(aimed_or_held(Some(aimed0), None), Some(aimed0));
        assert_eq!(aimed_or_held(None, Some(held(0))), Some(held(0)));
        assert_eq!(aimed_or_held(None, None), None);
    }

    /// [F1] A link's own landing top: its landing floor, and a floor of the same top within [`OWN_TOP_FLAT_M`] across and a step
    /// in height; not a floor of that top farther off, nor the ground under the top's edge within reach across.
    #[test]
    fn the_own_top_is_the_landing_and_the_floors_beside_it() {
        let (grid, _, _) = onto(1.4, false);
        let at = |x: f32, y: f32| grid.locate(Vec3::new(x, y, 3.0), 0.3).expect("a floor");
        let to = at(5.3, 1.4);
        assert!(grid.own_top(to, to));
        assert!(grid.own_top(to, at(6.0, 1.4)), "beside it on the top");
        assert!(!grid.own_top(to, at(7.5, 1.4)), "2 m on");
        let ground = at(4.4, 0.0);
        assert!(grid.position(ground).distance_xz(grid.position(to)) <= OWN_TOP_FLAT_M, "within reach across");
        assert!(!grid.own_top(to, ground), "the ground under the edge");
    }

    /// [F1b] A flown share keeps which neighbours land and gives the take-off window: the lead run through the press's own,
    /// each side and turn whose flight lands, the fastest kit; no window when the press itself does not land; a record's
    /// count and its mask must agree.
    #[test]
    fn a_share_keeps_its_neighbours_and_gives_the_window() {
        // The press, leads -0.1 / +0.1 / +0.2 (not -0.2), the right side, the counter-clockwise turn, the fastest kit.
        let bits = 1 | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 6) | (1 << 8) | (1 << (jump::NEIGHBOURS - 1));
        let share = Share::of_mask(gap::Mask::of_bits(bits).unwrap());
        assert_eq!(share.flown(), Some(7));
        let w = share.window(Takeoff::Press(PressLead::from_metres(1.0)), Aim::STRAIGHT).expect("a window");
        assert!((w.lead_m.0 - 0.9).abs() < 1e-4 && (w.lead_m.1 - 1.2).abs() < 1e-4, "{w:?}");
        assert_eq!((w.side_m, w.turn_rad, w.speed, w.fastest_kit), ((0.0, jump::NEIGHBOUR_SIDE_M), (jump::NEIGHBOUR_TURN_RAD, 0.0), gap::SpeedBand::Walk, true));
        // A gap in the lead row ends the run: +0.2 lands but not +0.1.
        let gapped = Share::of_mask(gap::Mask::of_bits(1 | (1 << 4)).unwrap());
        let w = gapped.window(Takeoff::Slow { lead: PressLead::from_metres(0.4), steps: 2 }, Aim::STRAIGHT).unwrap();
        assert_eq!((w.lead_m, w.speed), ((0.4, 0.4), gap::SpeedBand::SlowWalk { steps: 2 }));
        // The press itself must land.
        assert_eq!(Share::of_mask(gap::Mask::of_bits(bits & !1).unwrap()).window(Takeoff::Press(PressLead::from_metres(1.0)), Aim::STRAIGHT), None);
        assert_eq!(Share::UNFLOWN.window(Takeoff::WalkOff, Aim::STRAIGHT), None);
        assert_eq!(gap::Mask::of_bits(1 << jump::NEIGHBOURS), None);
        // The masks table against a record's count.
        assert_eq!(Share::landed(7).with_bits(bits), Some(share));
        assert_eq!(Share::landed(6).with_bits(bits), None);
        assert_eq!(Share::UNFLOWN.with_bits(0), Some(Share::UNFLOWN));
        assert_eq!(Share::UNFLOWN.with_bits(1), None);
    }

    /// [F1b] A rim link's share keeps its neighbours' bits through the grid file.
    #[test]
    fn a_rim_links_mask_is_kept_in_the_file() {
        let (grid, _, up) = onto(1.4, true);
        assert!(up && grid.off_links().iter().any(|l| l.share.mask().is_some()), "{:?}", grid.off_links());
        let path = std::env::temp_dir().join(format!("srp-masks-{}.bin", std::process::id()));
        grid.write(&path, 12).unwrap();
        let back = WalkGrid::read(&path, 12, body(true)).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(back.digest(), grid.digest());
        assert_eq!(back.off_links(), grid.off_links());
    }

    #[test]
    fn a_share_prices_the_tries_that_fail() {
        assert_eq!(Share::FULL.failed_tries(), 0.0);
        assert_eq!(Share::landed(7).failed_tries(), 1.0);
        assert_eq!(Share::landed(0).failed_tries(), jump::NEIGHBOURS as f32);
        assert_eq!(Share::UNFLOWN.failed_tries(), 0.0);
        // [knife edge] The press and every lead, height and the kit land, no side or turn: priced as the press alone (13), and
        // ranked under a press with one side landing and fewer neighbours.
        let knife = Share::of_mask(gap::Mask::of_bits(0b11_1110_0001_1111).unwrap());
        assert_eq!(knife.flown(), Some(10));
        assert!(knife.mask().unwrap().knife_edge());
        assert_eq!(knife.failed_tries(), jump::NEIGHBOURS as f32 - 1.0);
        let wide = Share::of_mask(gap::Mask::of_bits(0b10_0001).unwrap());
        assert!(!wide.mask().unwrap().knife_edge() && wide.failed_tries() == jump::NEIGHBOURS as f32 / 2.0 - 1.0);
        assert!(wide.rank() > knife.rank() && knife.rank() > Share::UNFLOWN.rank());
        // A press that misses itself is no knife edge (its window is None): priced by its count.
        let off = Share::of_mask(gap::Mask::of_bits(0b1_1110).unwrap());
        assert!(!off.mask().unwrap().knife_edge() && off.failed_tries() == jump::NEIGHBOURS as f32 / 4.0 - 1.0);
        // aimed_or_held: the held sweep's wider press wins over the aimed knife edge.
        let made = |share| Made { to: 0, press: Takeoff::Press(PressLead::from_metres(0.1)), share, walk: None, aim: Aim::STRAIGHT, walker_lands: true };
        assert_eq!(aimed_or_held(Some(made(knife)), Some(made(wide))).map(|m| m.share), Some(wide));
        let classes: Vec<usize> = (0..=14).map(|n| Share::landed(n).class()).collect();
        assert_eq!(classes, [0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2]);
        assert_eq!(Share::UNFLOWN.class(), 2);
        assert_eq!(Share::from_byte(14), Some(Share::FULL));
        assert_eq!(Share::from_byte(u8::MAX), Some(Share::UNFLOWN));
        assert_eq!(Share::from_byte(15), None);
    }

    /// [A385 rule (d)] A riser's record parses only as a riser's: a press a riser flies (walking or sprint at a lead of
    /// `gap_leads`, slow, a climb: [`Riser::flies`]) with a flown share, or
    /// no press with a share of 0.
    #[test]
    fn a_riser_record_parses_only_as_a_riser() {
        let walk = Takeoff::Press(PressLead::from_metres(1.0));
        let sprint = Takeoff::Sprint(PressLead::from_metres(0.8));
        let standing = Takeoff::Slow { lead: PressLead::from_metres(0.0), steps: 0 };
        let slow = Takeoff::Slow { lead: PressLead::from_metres(1.6), steps: jump::SLOW_STEPS_MAX };
        for r in [
            Riser::Pressed { press: walk, share: Share::landed(9) },
            Riser::Pressed { press: sprint, share: Share::landed(0) },
            Riser::Pressed { press: standing, share: Share::landed(14) },
            Riser::Pressed { press: slow, share: Share::landed(3) },
            Riser::NoPress,
        ] {
            let (cm, share) = r.bytes();
            assert_eq!(Riser::from_bytes(cm, share), Some(r));
        }
        assert_eq!(Riser::from_bytes(0, 3), None, "no press with a share");
        assert_eq!(Riser::from_bytes(walk.centimetres(), u8::MAX), None, "not flown");
        assert_eq!(Riser::from_bytes(walk.centimetres(), 15), None, "over the neighbourhood");
        assert_eq!(Riser::from_bytes(30, 5), None, "a walking press under the built range");
        // [phase 2] A rim link's aimed lead (0.3, `AIMED_LEADS`) is valid on a rim link, never on a riser (flown straight).
        assert!(Takeoff::from_centimetres(30).is_valid());
        assert_eq!(Riser::from_bytes(Takeoff::Sprint(PressLead::from_metres(0.3)).centimetres(), 5), None, "a sprint under the built range");
        assert_eq!(Riser::from_bytes(Takeoff::SprintHeld(PressLead::from_metres(1.0)).centimetres(), 5), None, "a held sprint");
        assert_eq!(Riser::from_bytes(0x4000 | (6 << 10), 5), None, "a slow press of more walk-up steps than a slow press has");
    }

    /// [A385 rule (d)] A 0.78 m riser (walked from 0.76, climbed by a sprint or a jump): its Walk links up are flown and carry
    /// a press or none ([`WalkGrid::riser`]), priced by its share, kept through the built file; without rim jumps none.
    #[test]
    fn a_riser_is_flown_priced_and_kept_in_the_file() {
        let (grid, rim, up) = onto(0.78, true);
        assert!(up && rim.risers > 0 && grid.riser_count() > 0, "{rim:?}");
        let (a, b, r) = grid.riser[0];
        assert_eq!(grid.link_gait(a, b), Some(super::super::WalkGait::SprintOrJump));
        let base = (grid.position(b) - grid.position(a)).length() + LinkKind::Walk.penalty();
        let extra = r.share().failed_tries() * ((grid.position(b) - grid.position(a)).length() + r.run_up_m());
        let lips = grid.link_cost(a, b, LinkKind::Walk) - base - extra;
        assert!((-1e-3..=super::super::FALL_EDGE_PENALTY.max(super::super::LIP_PENALTY) + 1e-3).contains(&lips), "{lips}");
        assert_eq!(rim.risers_walked + rim.risers_slowed + rim.risers_sprinted + rim.risers_climbed, rim.risers_by_share.iter().sum::<usize>());
        let path = std::env::temp_dir().join(format!("srp-riser-{}.bin", std::process::id()));
        grid.write(&path, 11).unwrap();
        let back = WalkGrid::read(&path, 11, body(true)).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(back.digest(), grid.digest());
        assert_eq!(back.riser(a, b), Some(r));
        let (off, rim_off, _) = onto(0.78, false);
        assert_eq!((off.riser_count(), rim_off.risers), (0, 0));
    }

    /// [give-back ids] With floors given back beside a wall in the first rows ([`Body::wall_give_back`]: a 2 m wall at x 2.22 over
    /// z 0-2, the floor centred 0.345 m off it, as `wall_give_back`'s own test; the give-back runs after the risers are flown
    /// and gives each floor a new id, the cells' order), every riser still names a Walk link up the block's 0.78 m face: each
    /// rises [`Body::walked_step`] or more, as the pass made it. Before, the risers kept the old ids, so past the first
    /// given-back floor each named whichever floors took those ids (School day_2: 109 of 114 level links).
    #[test]
    fn the_risers_name_their_links_when_floors_are_given_back() {
        let b = Body { erosion: super::super::Erosion::Exact, wall_give_back: true, ..body(true) };
        let top = 0.78;
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(5.0, 0.0, 6.0));
        quad(&mut tris, Vec3::new(2.22, 0.0, 0.0), Vec3::new(2.22, 0.0, 2.0), Vec3::new(2.22, 2.0, 2.0), Vec3::new(2.22, 2.0, 0.0));
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (grid, stats) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps);
        assert!(stats.wall_given_back > 0 && grid.riser_count() > 0, "given back {}, risers {}", stats.wall_given_back, grid.riser_count());
        // The build's log: the risers' table moved with the floors and names links only.
        let risers = stats.give_back_tables.risers;
        assert!(risers.entries > 0 && risers.moved > 0 && risers.not_links == 0, "{:?}", stats.give_back_tables);
        for &(a, c, _) in &grid.riser {
            let rise = grid.height[c as usize] - grid.height[a as usize];
            assert!(rise >= b.walked_step() - 1e-3, "riser {:?} -> {:?} rises {rise}", grid.position(a), grid.position(c));
            assert_eq!(grid.link_gait(a, c), Some(super::super::WalkGait::SprintOrJump), "{:?} -> {:?}", grid.position(a), grid.position(c));
        }
    }

    /// One rim jump on a real map, every press's outcome printed: `RIM_MAP` (a format 6 map), `RIM_FROM` and `RIM_TO` ("x z y",
    /// the take-off and landing floors). `cargo test -- --ignored --nocapture fly_one`.
    #[test]
    #[ignore]
    fn fly_one() {
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
        let map = crate::MapData::from_bytes(&std::fs::read(var("RIM_MAP")).unwrap()).unwrap();
        let world = Collision::build_exe(&map).unwrap();
        let s = body(true).controller().1;
        let p = |k: &str| {
            let v: Vec<f32> = var(k).split_whitespace().map(|x| x.parse().unwrap()).collect();
            Vec3::new(v[0], v[2], v[1])
        };
        let (from, to) = (p("RIM_FROM"), p("RIM_TO"));
        let l = (to.x - from.x).hypot(to.z - from.z);
        let way = ((to.x - from.x) / l, (to.z - from.z) / l);
        // Every press at the press itself and at each neighbour: its flights' landings and ends.
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: jump::WALK_CAP_MS };
        for (kind, leads) in presses(&gap_leads()) {
            for lead in leads {
                for (i, n) in jump::neighbourhood().into_iter().enumerate() {
                    let Some(fl) = crate::motion::flights::press_flights_stay(&world, &s, from, way, kind, lead, n, kits) else {
                        println!("{kind:?} lead {lead:.1} n{i}: no run-up");
                        continue;
                    };
                    for steps in fl {
                        let e = steps.last().unwrap().feet;
                        let land = jump::landing_and_rest(&steps, |_| true).map(|(l, _)| l.feet);
                        // Each step's feet and the client's flags: J in the jump, G on the ground (`on_ground` 0x7EF90).
                        let trace: Vec<String> = steps
                            .iter()
                            .map(|f| {
                                let flags = format!("{}{}", if f.in_jump { "J" } else { "" }, if f.on_ground { "G" } else { "" });
                                format!("{:.2},{:.2},{:.2}{flags}", f.feet.x, f.feet.y, f.feet.z)
                            })
                            .collect();
                        println!("{kind:?} lead {lead:.1} n{i}: land {land:?} end ({:.3} {:.3} {:.3}) | {}", e.x, e.y, e.z, trace.join(" "));
                    }
                }
            }
        }
    }

    /// Vector Laboratory's shelf, made: ground at 0 for x < 5, a pit 3 m deep across `gap` m, then a top 1.10 m up (over the
    /// standing jump, so no gap link reaches it). With rim jumps and the gap links: the rim stats and whether the top is reached.
    fn over_a_gap(gap: f32, rim_jumps: bool) -> (RimStats, bool) {
        let (x1, top) = (5.0 + gap, 1.10);
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(5.0, -3.0, 0.0), Vec3::new(5.0, -3.0, 6.0), Vec3::new(x1, -3.0, 6.0), Vec3::new(x1, -3.0, 0.0));
        quad(&mut tris, Vec3::new(5.0, -3.0, 0.0), Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, -3.0, 6.0));
        quad(&mut tris, Vec3::new(x1, top, 0.0), Vec3::new(x1, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(x1, -3.0, 0.0), Vec3::new(x1, top, 0.0), Vec3::new(x1, top, 6.0), Vec3::new(x1, -3.0, 6.0));
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (grid, stats) = WalkGrid::build_kept_with_links(&tris, [-2.0, 0.0, 12.0, 6.0], 0.25, body(rim_jumps), &start, &start, OffMeshLinks::Gaps);
        let up = grid.locate(Vec3::new(9.0, top, 3.0), 0.3).is_some_and(|n| grid.reached(n));
        (stats.rim, up)
    }

    /// A 1.10 m top across a 1.25 m pit (the shelf's, 1.26 m and 1.1 m) is got onto: the rim gap pass makes links with a press
    /// that lands, and the top is reached; without rim jumps it is not.
    #[test]
    fn a_top_over_a_gap_higher_than_the_standing_jump_is_reached_by_its_flown_press() {
        let (rim, up) = over_a_gap(1.25, true);
        assert!(rim.walked + rim.slowed + rim.sprinted + rim.climbed > 0 && up, "{rim:?}");
        let (_, up_off) = over_a_gap(1.25, false);
        assert!(!up_off, "no rim jumps: no gap link reaches 1.10 m");
    }

    /// [incremental grids PR 5, PR 6] The rim sites through the memo (`rim.line`, `rim.aimed`) build the full build's grid, byte
    /// for byte ([`WalkGrid::digest_full`]) and in memory (every field of every off link: the file keeps a walking press's share
    /// as a count only, so equal bytes alone would not show a lost share bit): a memo written by one build (`write-only`), taken
    /// whole by the next (`use`: every job of every site a hit), and run again and compared at every hit (`verify=1`), on the
    /// 1.30 m top the rim jumps get onto.
    #[test]
    fn a_rim_line_memo_build_is_the_full_build() {
        let b = body(true);
        let top = 1.30;
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(5.0, 0.0, 6.0));
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let dir = std::env::temp_dir().join(format!("srp-memo-rim-line-{}", std::process::id()));
        let build = |memo: &mut Memo| {
            WalkGrid::build_kept_memo(&tris, None, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps, memo).0
        };
        let full_grid = build(&mut Memo::off());
        let (full, full_off) = (full_grid.digest_full(), full_grid.off_links().to_vec());
        let same = |grid: WalkGrid, what: &str| {
            assert_eq!(grid.digest_full(), full, "{what}");
            assert_eq!(grid.off_links(), &full_off[..], "{what}: the off links in memory, every field");
        };
        let site = |memo: &Memo| memo.stats.iter().find(|s| s.site == "rim.line").cloned().expect("the rim line site ran");
        // Every call of every site (`fly_rim_todo` runs twice: the rim jumps, the landing carry).
        let all = |memo: &Memo, what: &str, ok: &dyn Fn(&crate::grid::memo::SiteStats) -> bool| {
            assert!(memo.stats.iter().any(|s| s.site == "rim.aimed"), "{what}: the rim aimed site ran");
            for s in &memo.stats {
                assert!(ok(s), "{what}: {s:?}");
            }
        };
        let mut written = Memo::new(Mode::WriteOnly, dir.clone(), 7);
        same(build(&mut written), "write-only");
        let w = site(&written);
        assert!(w.items > 0 && w.written == w.items, "{w:?}");
        all(&written, "write-only", &|s| s.written == s.items && s.hits == 0);
        let mut used = Memo::new(Mode::Use, dir.clone(), 7);
        same(build(&mut used), "use");
        let u = site(&used);
        assert!(u.hits == u.items && u.misses == 0 && u.errors == 0, "{u:?}");
        all(&used, "use", &|s| s.hits == s.items && s.misses == 0 && s.errors == 0);
        let mut verified = Memo::new(Mode::Verify { per_million: 1_000_000 }, dir.clone(), 7);
        same(build(&mut verified), "verify=1");
        assert_eq!(site(&verified).verified, u.items);
        all(&verified, "verify=1", &|s| s.verified == s.items && s.errors == 0);
        let mut other_world = Memo::new(Mode::Use, dir.clone(), 8);
        same(build(&mut other_world), "another world's global inputs");
        assert_eq!(site(&other_world).hits, 0, "a key of another world takes nothing");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [incremental grids (a)] A change of the bots' fastest kit (the game data's: rev 56's 1.166 to rev 75's 1.1647 of the walk
    /// cap) flies only the rim fast sites again: every job of the scans (`rim.line`, `rim.aimed`) is a hit, every fast job a
    /// miss, and the grid is the full build's at the new cap, byte for byte and every off link's field.
    #[test]
    fn a_fastest_kit_change_flies_only_the_rim_fast_sites_again() {
        let top = 1.30;
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(5.0, 0.0, 6.0));
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let dir = std::env::temp_dir().join(format!("srp-memo-rim-fastest-{}", std::process::id()));
        let at = |level: f32| Body { fastest_walk_cap: jump::WALK_CAP_MS * level, ..body(true) };
        let build = |b: Body, memo: &mut Memo| {
            WalkGrid::build_kept_memo(&tris, None, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps, memo).0
        };
        let (old, new) = (at(1.166), at(1.164_666_7));
        let full = build(new, &mut Memo::off());
        let mut written = Memo::new(Mode::WriteOnly, dir.clone(), 9);
        build(old, &mut written);
        let mut used = Memo::new(Mode::Use, dir.clone(), 9);
        let g = build(new, &mut used);
        assert_eq!(g.digest_full(), full.digest_full(), "the grid at the new cap");
        assert_eq!(g.off_links(), full.off_links(), "the off links in memory, every field");
        let of = |id: &str| used.stats.iter().filter(|s| s.site == id).cloned().collect::<Vec<_>>();
        for id in ["rim.line", "rim.aimed"] {
            let s = of(id);
            assert!(!s.is_empty() && s.iter().all(|s| s.items > 0 && s.hits == s.items && s.errors == 0), "{id}: every scan job a hit: {s:?}");
        }
        for id in ["rim.line.fast", "rim.aimed.fast"] {
            let s = of(id);
            assert!(!s.is_empty() && s.iter().all(|s| s.hits == 0 && s.misses == s.items), "{id}: every fast job flown again: {s:?}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [read-set keys] The perturb-unread-cells audit: over a world of 1 m floor tiles (a low floor, a riser, a high floor), a
    /// memo written once; then one tile at a time (a seeded roll) raised 3 cm and the grid built through the memo at verify=1.
    /// Every job taken (its read set held: none of its cells, none of its box's faces changed) is run again on the changed
    /// world and gives its stored result, and the build is the full build's: no job read a cell its read set left out.
    #[test]
    fn a_tile_no_read_set_holds_changes_no_taken_job() {
        let top = 1.30;
        let tiles = |raised: Option<(i32, i32)>| {
            let mut tris = Vec::new();
            for (x0, x1, y) in [(-2, 5, 0.0), (5, 12, top)] {
                for x in x0..x1 {
                    for z in 0..6 {
                        let y = if raised == Some((x, z)) { y + 0.03 } else { y };
                        let (x, z) = (x as f32, z as f32);
                        quad(&mut tris, Vec3::new(x, y, z), Vec3::new(x, y, z + 1.0), Vec3::new(x + 1.0, y, z + 1.0), Vec3::new(x + 1.0, y, z));
                    }
                }
            }
            quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(5.0, 0.0, 6.0));
            tris
        };
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let b = Body { jump_window_cut: true, window_leads_flown: true, ..body(true) };
        let dir = std::env::temp_dir().join(format!("srp-memo-audit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let build = |tris: &[Triangle], memo: &mut Memo| {
            WalkGrid::build_kept_memo(tris, None, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps, memo).0
        };
        let mut written = Memo::new(Mode::WriteOnly, dir.clone(), 29);
        build(&tiles(None), &mut written);
        assert!(written.stats.iter().filter(|s| s.items > 0).count() >= 4, "the sites ran: {:?}", written.stats);
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let (mut taken, mut flown) = (0usize, 0usize);
        for _ in 0..8 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let (x, z) = ((seed % 14) as i32 - 2, ((seed >> 8) % 6) as i32);
            let tris = tiles(Some((x, z)));
            let full = build(&tris, &mut Memo::off());
            // Each perturbation against the first memo alone: a copy, so the misses one writes do not serve the next.
            let copy = dir.with_extension(format!("{x}-{z}"));
            let _ = std::fs::remove_dir_all(&copy);
            std::fs::create_dir_all(&copy).unwrap();
            for e in std::fs::read_dir(&dir).unwrap() {
                let e = e.unwrap();
                std::fs::copy(e.path(), copy.join(e.file_name())).unwrap();
            }
            let mut used = Memo::new(Mode::Verify { per_million: 1_000_000 }, copy.clone(), 29);
            let g = build(&tris, &mut used);
            assert_eq!(g.digest_full(), full.digest_full(), "tile ({x}, {z}) raised: the full build");
            assert_eq!(g.off_links(), full.off_links(), "tile ({x}, {z}) raised: the off links");
            assert!(
                used.stats.iter().all(|s| s.errors == 0 && s.verified == s.hits),
                "tile ({x}, {z}) raised: every taken job run again and equal: {:?}",
                used.stats
            );
            taken += used.stats.iter().map(|s| s.hits).sum::<usize>();
            flown += used.stats.iter().map(|s| s.misses).sum::<usize>();
            let _ = std::fs::remove_dir_all(copy);
        }
        assert!(taken > 0 && flown > 0, "some jobs taken, some flown again: {taken} taken, {flown} flown");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [incremental grids] A memo build's keys move with what its jobs read only: written for one body and world, a build with a
    /// switch no site's jobs name flipped (`keep_last_resorts`) and a build with a post far out of every window grown taller take
    /// every job from the memo; a face added near the jump misses some. Each is that body's and world's full build, byte for byte and
    /// every off link's field. Every site keys only the body fields its jobs name: the tables the build packs last are empty at
    /// each site.
    #[test]
    fn a_memo_build_moves_only_with_what_its_jobs_read() {
        use crate::grid::memo::SiteStats;
        let top = 1.30;
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 6.0), Vec3::new(5.0, 0.0, 0.0));
        quad(&mut tris, Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(12.0, top, 6.0), Vec3::new(12.0, top, 0.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 6.0), Vec3::new(5.0, 0.0, 6.0));
        quad(&mut tris, Vec3::new(60.0, 0.0, 0.0), Vec3::new(60.0, 2.0, 0.0), Vec3::new(60.0, 2.0, 6.0), Vec3::new(60.0, 0.0, 6.0));
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let b = Body { jump_window_cut: true, window_leads_flown: true, ..body(true) };
        let dir = std::env::temp_dir().join(format!("srp-memo-moves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let build = |tris: &[Triangle], b: Body, memo: &mut Memo| {
            WalkGrid::build_kept_memo(tris, None, [-2.0, 0.0, 12.0, 6.0], 0.25, b, &start, &start, OffMeshLinks::Gaps, memo).0
        };
        // [read-set keys] At verify=1: every job taken from the memo is run again and must give the stored result.
        let same = |tris: &[Triangle], b: Body, what: &str| {
            let full = build(tris, b, &mut Memo::off());
            let mut used = Memo::new(Mode::Verify { per_million: 1_000_000 }, dir.clone(), 23);
            let g = build(tris, b, &mut used);
            assert_eq!(g.digest_full(), full.digest_full(), "{what}: the full build");
            assert_eq!(g.off_links(), full.off_links(), "{what}: the off links in memory, every field");
            assert!(used.stats.iter().all(|s| !s.whole_body && s.off.is_none()), "{what}: every site keys its own body fields: {:?}", used.stats);
            used.stats
        };
        let misses = |stats: &[SiteStats]| stats.iter().map(|s| s.misses).sum::<usize>();
        let mut written = Memo::new(Mode::WriteOnly, dir.clone(), 23);
        build(&tris, b, &mut written);
        assert!(written.stats.iter().filter(|s| s.items > 0).count() >= 4, "the sites ran: {:?}", written.stats);
        // A switch no site's jobs name.
        let flipped = Body { keep_last_resorts: !b.keep_last_resorts, ..b };
        let st = same(&tris, flipped, "keep_last_resorts flipped");
        assert_eq!(misses(&st), 0, "keep_last_resorts flipped: every job taken: {st:?}");
        // A post far out of every window grown taller (the play area ends at x 12; the windows reach under 30 m past it). The
        // faces' tree splits at the median of its faces' centres, so the windows' faces keep their order: a face added or taken
        // away moves the faces across the splits, the order a window offers them in, and that is in its key (ties keep the
        // earlier face).
        let mut far = tris[..tris.len() - 2].to_vec();
        quad(&mut far, Vec3::new(60.0, 0.0, 0.0), Vec3::new(60.0, 3.0, 0.0), Vec3::new(60.0, 3.0, 6.0), Vec3::new(60.0, 0.0, 6.0));
        let st = same(&far, b, "a post far away grown taller");
        assert_eq!(misses(&st), 0, "a post far away grown taller: every job taken: {st:?}");
        // A post by the jump's take-off.
        let mut near = tris.clone();
        quad(&mut near, Vec3::new(4.4, 0.0, 2.0), Vec3::new(4.4, 2.0, 2.0), Vec3::new(4.4, 2.0, 2.3), Vec3::new(4.4, 0.0, 2.3));
        let st = same(&near, b, "a face by the jump");
        assert!(misses(&st) > 0, "a face by the jump: jobs flown again: {st:?}");
        // [read-set keys] The upper floor in two pieces (z 0 to 4.5 and 4.5 to 6), and then its far piece raised 2 cm: the jobs
        // that read its floors (or meet its faces) fly again, the rest are taken and run again, every one equal, and the build is
        // the full build's.
        let split = |far: f32| {
            let mut tris: Vec<Triangle> = tris.iter().enumerate().filter(|&(i, _)| i != 2 && i != 3).map(|(_, t)| *t).collect();
            quad(&mut tris, Vec3::new(5.0, top, 0.0), Vec3::new(5.0, top, 4.5), Vec3::new(12.0, top, 4.5), Vec3::new(12.0, top, 0.0));
            quad(&mut tris, Vec3::new(5.0, far, 4.5), Vec3::new(5.0, far, 6.0), Vec3::new(12.0, far, 6.0), Vec3::new(12.0, far, 4.5));
            tris
        };
        same(&split(top), b, "the upper floor in two pieces");
        let st = same(&split(top + 0.02), b, "the upper floor's far piece raised");
        let taken: usize = st.iter().map(|s| s.hits).sum();
        assert!(misses(&st) > 0 && taken > 0, "the far piece raised: some jobs flown again, some taken: {st:?}");
        assert!(st.iter().all(|s| s.errors == 0 && s.verified == s.hits), "every taken job run again and equal: {st:?}");
        // [read-set keys] The post by the take-off moved 0.3 m: the same over a world changed in place.
        let mut moved = tris.clone();
        quad(&mut moved, Vec3::new(4.7, 0.0, 2.0), Vec3::new(4.7, 2.0, 2.0), Vec3::new(4.7, 2.0, 2.3), Vec3::new(4.7, 0.0, 2.3));
        let st = same(&moved, b, "the post moved");
        let taken: usize = st.iter().map(|s| s.hits).sum();
        assert!(taken > 0, "the post moved: some jobs taken: {st:?}");
        assert!(st.iter().all(|s| s.errors == 0 && s.verified == s.hits), "the post moved: every taken job equal: {st:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [builder cuts 3] The bound of step 3 changes no choice: over random step-1 landings and neighbour outcomes (five gaits,
    /// eleven leads, lead rows read from step 1), the top's link chosen from the scan with the bound is the one chosen from the
    /// scan with every press scored in full, for the fastest kit's flights not landing, all landing, and landing by the press;
    /// and the bound flies fewer neighbours.
    #[test]
    fn the_score_bound_keeps_every_choice() {
        let hood = jump::neighbourhood();
        let fast_bit = fastest_bit();
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut roll = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let kinds = [Kind::Walk, Kind::Sprint, Kind::Slow(0), Kind::Slow(3), Kind::Climb];
        let (to, other): (NodeId, NodeId) = (7, 9);
        let (mut skipped, mut scans, mut beaten_scans) = (0usize, 0usize, 0usize);
        for trial in 0..6000 {
            // Step 1: each gait at the leads 0.6 to 1.6 lands on the top, on another floor or nowhere.
            let mut flown: Vec<(Kind, f32, Vec<Option<NodeId>>)> = Vec::new();
            let mut landings: Vec<Landing> = Vec::new();
            let misses = roll() % 4;
            for &kind in &kinds {
                if roll() % 3 == 0 {
                    continue;
                }
                for i in 0..11 {
                    let lead = 0.6 + 0.1 * i as f32;
                    let variants = if kind == Kind::Sprint { 6 } else { 1 };
                    let floors: Vec<Option<NodeId>> = (0..variants)
                        .map(|_| match roll() % (misses + 2) {
                            0 => None,
                            1 if roll() % 4 == 0 => Some(other),
                            _ => Some(to),
                        })
                        .collect();
                    if floors.contains(&Some(to)) {
                        landings.push(Landing { kind, lead, to });
                    }
                    flown.push((kind, lead, floors));
                }
            }
            // Each neighbour's outcome, and the fastest kit's, by the press and the neighbour.
            let (salt, lands_of_7) = (roll(), 1 + roll() % 7);
            let truth = |kind: Kind, lead: f32, i: usize| -> bool {
                let mut h = salt ^ (u64::from(lead.to_bits()) << 8) ^ (i as u64) ^ (u64::from(rank(kind)) << 44);
                h ^= h >> 33;
                h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
                h ^= h >> 33;
                h % 7 < lands_of_7
            };
            let calls = std::cell::Cell::new(0usize);
            let fly_land = |kind: Kind, lead: f32, n: Neighbour, _: &dyn Fn(&[FlightStep]) -> bool| {
                calls.set(calls.get() + 1);
                let i = hood.iter().position(|h| *h == n).expect("a neighbour of the neighbourhood");
                // No tie: the content order's play is the settled one.
                (Some(crate::motion::flights::Landed { all: truth(kind, lead, i), flights: 1, after_fail: 0, flown: 1 }), truth(kind, lead, i))
            };
            let lands = |_: &[FlightStep]| None;
            let flies = Flies { land: &fly_land, content: &|_, _, _, _| unreachable!("no press is lost"), rest: &|_, _| (Rest::Unjudged, Rest::Unjudged), rest_content: &|_, _| Rest::Unjudged };
            let content: Vec<Vec<Option<NodeId>>> = flown.iter().map(|f| f.2.clone()).collect();
            let scan = |bound: bool| {
                calls.set(0);
                let (mut flights, mut fast) = (0, Vec::new());
                let own_plays = OwnPlays { flown: &flown, content: &content };
                let (onto, _) = press_onto(own_plays, &landings, &landings, to, &|g| g == to, &lands, &flies, bound, None, &mut flights, &mut fast);
                assert_eq!(flights, calls.get());
                (onto, fast, calls.get())
            };
            let (whole, whole_fast, whole_calls) = scan(false);
            let (cut, cut_fast, cut_calls) = scan(true);
            assert_eq!(whole.scored.len(), cut.scored.len());
            if landings.is_empty() {
                continue;
            }
            scans += 1;
            assert!(cut_calls <= whole_calls && cut_fast.len() <= whole_fast.len(), "trial {trial}");
            skipped += whole_calls - cut_calls;
            beaten_scans += usize::from(cut_fast.len() < whole_fast.len());
            for outcome in 0..5 {
                let lands_fast = |r: &FastReq| match outcome {
                    0 => false,
                    1 => true,
                    _ => truth(r.kind, r.lead, fast_bit + outcome),
                };
                let outs = |reqs: &[FastReq]| reqs.iter().map(|r| FastOut { lands: lands_fast(r), flights: 1, content: lands_fast(r) }).collect::<Vec<_>>();
                assert_eq!(finish_onto(&whole, &outs(&whole_fast)), finish_onto(&cut, &outs(&cut_fast)), "trial {trial} outcome {outcome}");
            }
        }
        assert!(scans > 3000 && beaten_scans > scans / 4 && skipped > 0, "{scans} scans, {beaten_scans} with a beaten press, {skipped} skipped");
    }

    /// [builder cuts 3] A sweep's bar changes no choice: over random aims (a walk and a sprint at the aimed leads, each aim its
    /// own landings and neighbour outcomes), the sweep's link ([`aimed_of`]: the best share, the first aim on a tie) from the
    /// scans flown with the bar is the one from the scans scored in full, for the fastest kit's flights not landing, all
    /// landing, and landing by the press; and the bar flies fewer neighbours.
    #[test]
    fn a_sweeps_bar_keeps_the_sweeps_choice() {
        let hood = jump::neighbourhood();
        let fast_bit = fastest_bit();
        let mut seed = 0xD1B5_4A32_D192_ED03u64;
        let mut roll = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let aims = aimed_aims();
        let to: NodeId = 7;
        let (mut whole_calls, mut cut_calls, mut made, mut barred) = (0usize, 0usize, 0usize, 0usize);
        for trial in 0..3000 {
            let n_aims = 2 + (roll() % 7) as usize;
            let (salt, lands_of_7, misses) = (roll(), 2 + roll() % 6, roll() % 5);
            // Each aim's step 1: a walk and a sprint at the aimed leads, landing on the top or nowhere.
            // An aim's step 1: each press's floors, and the presses that land.
            type Step1 = (Vec<(Kind, f32, Vec<Option<NodeId>>)>, Vec<Landing>);
            let step1: Vec<Step1> = (0..n_aims)
                .map(|_| {
                    let (mut flown, mut landings) = (Vec::new(), Vec::new());
                    for kind in [Kind::Walk, Kind::Sprint] {
                        for lead in AIMED_LEADS {
                            let variants = if kind == Kind::Sprint { 6 } else { 1 };
                            let floors: Vec<Option<NodeId>> = (0..variants).map(|_| (roll() % (misses + 2) != 0).then_some(to)).collect();
                            if floors.contains(&Some(to)) {
                                landings.push(Landing { kind, lead, to });
                            }
                            flown.push((kind, lead, floors));
                        }
                    }
                    (flown, landings)
                })
                .collect();
            let truth = |aim: usize, kind: Kind, lead: f32, i: usize| -> bool {
                let mut h = salt ^ (u64::from(lead.to_bits()) << 8) ^ (i as u64) ^ (u64::from(rank(kind)) << 44) ^ ((aim as u64) << 52);
                h ^= h >> 33;
                h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
                h ^= h >> 33;
                h % 7 < lands_of_7
            };
            let calls = std::cell::Cell::new(0usize);
            let lands = |_: &[FlightStep]| None;
            let rest_on = |_: Kind, _: f32| (Rest::Unjudged, Rest::Unjudged);
            let sweep = |with_bar: bool| -> Vec<PressScan> {
                let mut bar: Option<(u8, u8)> = None;
                (0..n_aims)
                    .map(|a| {
                        let fly_land = |kind: Kind, lead: f32, n: Neighbour, _: &dyn Fn(&[FlightStep]) -> bool| {
                            calls.set(calls.get() + 1);
                            let i = hood.iter().position(|h| *h == n).expect("a neighbour of the neighbourhood");
                            (Some(crate::motion::flights::Landed { all: truth(a, kind, lead, i), flights: 1, after_fail: 0, flown: 1 }), truth(a, kind, lead, i))
                        };
                        let (flown, landings) = &step1[a];
                        let content: Vec<Vec<Option<NodeId>>> = flown.iter().map(|f| f.2.clone()).collect();
                        let flies = Flies { land: &fly_land, content: &|_, _, _, _| unreachable!("no press is lost"), rest: &rest_on, rest_content: &|_, _| Rest::Unjudged };
                        let (mut flights, mut fast) = (0, Vec::new());
                        let over = if with_bar { bar } else { None };
                        let own_plays = OwnPlays { flown, content: &content };
                        let (onto, place) = press_onto(own_plays, landings, landings, to, &|g| g == to, &lands, &flies, with_bar, over, &mut flights, &mut fast);
                        if with_bar && place.is_some_and(|p| bar.is_none_or(|b| p > b)) {
                            bar = place;
                        }
                        let made = if onto.scored.is_empty() { Vec::new() } else { vec![onto] };
                        PressScan { aim: aims[a], made, others: Vec::new(), flights, near: false, under: false, fast }
                    })
                    .collect()
            };
            calls.set(0);
            let whole = sweep(false);
            whole_calls += calls.get();
            calls.set(0);
            let cut = sweep(true);
            cut_calls += calls.get();
            barred += usize::from(cut.iter().zip(&whole).any(|(c, w)| c.fast.len() < w.fast.len()));
            for outcome in 0..5 {
                let of = |scans: &[PressScan]| {
                    let ps = scans
                        .iter()
                        .enumerate()
                        .map(|(a, scan)| {
                            let outs: Vec<FastOut> = scan
                                .fast
                                .iter()
                                .map(|r| {
                                    let lands = match outcome {
                                        0 => false,
                                        1 => true,
                                        _ => truth(a, r.kind, r.lead, fast_bit + outcome),
                                    };
                                    FastOut { lands, flights: 1, content: lands }
                                })
                                .collect();
                            finish_press(scan, &outs)
                        })
                        .collect();
                    aimed_of(ps).made
                };
                let (w, c) = (of(&whole), of(&cut));
                assert_eq!(w, c, "trial {trial} outcome {outcome}");
                made += usize::from(w.is_some());
            }
        }
        assert!(made > 5000 && barred > 1000 && cut_calls * 10 < whole_calls * 8, "{made} made, {barred} barred, {cut_calls} of {whole_calls} neighbours flown");
    }

    /// [incremental grids PR 5] A rim line result reads back as it was written: every press kind, a sprint link's walking
    /// press, an aim, the flags and the reach.
    #[test]
    fn a_rim_line_result_reads_back() {
        let (grid, _, _) = onto(1.30, true);
        let ids = StableIds::of(&grid).expect("stable floor names");
        let lead = PressLead::from_metres(1.2);
        let presses = [
            Takeoff::Press(lead),
            Takeoff::WalkOff,
            Takeoff::WalkOffCrouched,
            Takeoff::Sprint(lead),
            Takeoff::Slow { lead, steps: 2 },
            Takeoff::Climb,
            Takeoff::Release { at: PressLead::from_metres(0.4), crouched: true },
            Takeoff::SprintHeld(lead),
        ];
        let made: Vec<Made> = presses
            .iter()
            .enumerate()
            .map(|(i, &press)| Made {
                to: (i * 7 % grid.len()) as NodeId,
                press,
                share: if i % 2 == 0 { Share::landed(i as u8) } else { Share::UNFLOWN },
                walk: (i % 3 == 0).then_some((PressLead::from_metres(0.6), Share::FULL)),
                aim: Aim::new(-3, 2).expect("an aim in range"),
                walker_lands: i % 2 == 1,
            })
            .collect();
        let others = made.iter().rev().take(2).copied().collect();
        let own = made.iter().take(1).copied().collect();
        let out = RimPress { made, others, flights: 123_456, near: true, under: false, own };
        let mut w = Codec::writer(&ids);
        out.encode(&mut w);
        let bytes = w.into_bytes();
        let mut r = Codec::reader(&ids, &bytes);
        let back = RimPress::decode(&mut r).expect("reads back");
        assert!(r.done());
        assert_eq!(format!("{back:?}"), format!("{out:?}"));
        // [incremental grids (a)] A rim line job's result (its scan) and a fast job's: every gait, the scored bits and the
        // fastest kit's flights they name, the flags, the reach.
        let kinds = [Kind::Walk, Kind::Slow(3), Kind::Climb, Kind::Sprint, Kind::SprintHeld];
        let node = |i: usize| (i * 5 % grid.len()) as NodeId;
        let fast: Vec<FastReq> = kinds.iter().enumerate().map(|(i, &kind)| FastReq { kind, lead: 0.3 * i as f32, to: node(i) }).collect();
        let onto = |i: usize| OntoScan {
            to: node(i),
            scored: kinds
                .iter()
                .enumerate()
                .map(|(k, &kind)| Scored {
                    kind,
                    lead: 0.1 * k as f32,
                    bits: 0b1_0101_0011_0001 >> k,
                    fast: (k != 1).then_some(((i + k) % kinds.len()) as u32),
                    rest: [Rest::Unjudged, Rest::On, Rest::Off][k % 3],
                    content: 0b1_0111_0011_0101 >> k,
                    content_rest: [Rest::On, Rest::Off, Rest::Unjudged][k % 3],
                })
                .collect(),
            lost: vec![Lost { kind: kinds[i % kinds.len()], lead: 0.7, bits: 0b11_0001 << i, fast: (i % kinds.len()) as u32, rest: [Rest::On, Rest::Off, Rest::Unjudged][i % 3] }],
        };
        let scan = PressScan { aim: Aim::new(2, -1).expect("an aim in range"), made: vec![onto(0), onto(1)], others: vec![onto(2)], flights: 4321, near: false, under: true, fast };
        let out = RimLineOut { scan, reach_m: 6.25 };
        let mut w = Codec::writer(&ids);
        out.encode(&mut w);
        let bytes = w.into_bytes();
        let mut r = Codec::reader(&ids, &bytes);
        let back = RimLineOut::decode(&mut r).expect("reads back");
        assert!(r.done());
        assert_eq!(format!("{back:?}"), format!("{out:?}"));
        let out = RimFastOut { fast: vec![vec![FastOut { lands: true, flights: 6, content: false }, FastOut::default()], vec![]], reach_m: 3.5 };
        let mut w = Codec::writer(&ids);
        out.encode(&mut w);
        let bytes = w.into_bytes();
        let mut r = Codec::reader(&ids, &bytes);
        let back = RimFastOut::decode(&mut r).expect("reads back");
        assert!(r.done());
        assert_eq!(format!("{back:?}"), format!("{out:?}"));
    }

    /// [incremental grids PR 6] A rim aimed result reads back as it was written: the sweep with and without a press, the held
    /// sweep flown with and without one and not flown, the flags and the reach; the shares' masks are not the lowest bits (a
    /// walking press's too), which the memo keeps whole.
    #[test]
    fn a_rim_aimed_result_reads_back() {
        let (grid, _, _) = onto(1.30, true);
        let ids = StableIds::of(&grid).expect("stable floor names");
        let lead = PressLead::from_metres(1.2);
        let scattered = Share::landed(3).with_bits(0b1010_0001).expect("three bits of the neighbourhood");
        let made = |i: usize, press: Takeoff| Made {
            to: (i * 7 % grid.len()) as NodeId,
            press,
            share: scattered,
            walk: i.is_multiple_of(2).then_some((PressLead::from_metres(0.6), Share::landed(2).with_bits(0b0100_0100).expect("two bits"))),
            aim: Aim::new(4, -2).expect("an aim in range"),
            walker_lands: i % 2 == 1,
        };
        let sweeps = [
            AimedSweep { made: Some(made(0, Takeoff::Sprint(lead))), flights: 4_321, under: true, own: Some(made(1, Takeoff::Sprint(lead))) },
            AimedSweep { made: None, flights: 17, under: false, own: None },
            AimedSweep { made: Some(made(2, Takeoff::SprintHeld(lead))), flights: 0, under: false, own: None },
        ];
        for out in sweeps {
            let mut w = Codec::writer(&ids);
            out.encode(&mut w);
            let bytes = w.into_bytes();
            let mut r = Codec::reader(&ids, &bytes);
            let back = AimedSweep::decode(&mut r).expect("reads back");
            assert!(r.done());
            assert_eq!(format!("{back:?}"), format!("{out:?}"));
        }
        // [incremental grids (a)] The scans: an aim each, the held ones scanned or not.
        let scan = |i: usize| PressScan {
            aim: aimed_aims()[i % aimed_aims().len()],
            made: vec![OntoScan { to: (i * 3 % grid.len()) as NodeId, scored: vec![Scored { kind: Kind::Sprint, lead: 1.2, bits: 0b11 << (i % 12), fast: Some(0), rest: Rest::On, content: 0b111 << (i % 12), content_rest: Rest::Off }], lost: Vec::new() }],
            others: Vec::new(),
            flights: i * 11,
            near: i.is_multiple_of(2),
            under: i.is_multiple_of(3),
            fast: vec![FastReq { kind: Kind::Sprint, lead: 1.2, to: (i * 3 % grid.len()) as NodeId }],
        };
        let outs = [
            RimAimedOut { aimed: (0..aimed_aims().len()).map(scan).collect(), held: None, reach_m: 7.5 },
            RimAimedOut { aimed: (0..aimed_aims().len()).map(scan).collect(), held: Some((0..held_aims().len()).map(scan).collect()), reach_m: 3.25 },
        ];
        for out in outs {
            let mut w = Codec::writer(&ids);
            out.encode(&mut w);
            let bytes = w.into_bytes();
            let mut r = Codec::reader(&ids, &bytes);
            let back = RimAimedOut::decode(&mut r).expect("reads back");
            assert!(r.done());
            assert_eq!(format!("{back:?}"), format!("{out:?}"));
        }
    }

    /// [press rest] A rest kept on the thread ([`REST_CACHE`]) gives its settling's box again on a hit (`query_bound::replay`): a
    /// memo job that takes a kept rest covers the box of the one that settled it ([read-set keys]: its read set holds the world
    /// there), inside another kept answer too.
    #[test]
    fn a_kept_rest_covers_its_settling_s_box() {
        use crate::controller::query_bound::recorded;
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-8.0, 0.0, -4.0), Vec3::new(-8.0, 0.0, 4.0), Vec3::new(8.0, 0.0, 4.0), Vec3::new(8.0, 0.0, -4.0));
        let b = body(false);
        let (caster, s) = b.controller();
        let world = Collision::build(&tris).with_caster(caster);
        let grid = WalkGrid::build(&tris, [-8.0, -4.0, 8.0, 4.0], 0.25, b);
        let takeoff = Vec3::new(4.0, 0.0, 0.0);
        // A slow press whose rest is 3 m back from its press point, about x 1.
        let backs = [3.0f32; jump::SLOW_STEPS_MAX as usize + 1];
        let rest = || grid.rest_on_takeoff(&world, &s, takeoff, (1.0, 0.0), Aim::STRAIGHT, Kind::Slow(1), 0.0, &backs);
        REST_CACHE.with(|c| c.borrow_mut().clear());
        let (settled, settled_box) = recorded(world.id(), rest);
        assert!(settled, "the body rests on the take-off's floor");
        assert!(settled_box.is_some_and(|b| b[0] < 3.5), "its settling queries behind the take-off: {settled_box:?}");
        // The kept verdict turned over in the table, so the second answer tells that it was taken from there.
        REST_CACHE.with(|c| {
            let mut c = c.borrow_mut();
            assert_eq!(c.len(), 1, "the first job keeps its rest");
            c.values_mut().for_each(|kept| kept.0 = !kept.0);
        });
        let (taken, taken_box) = recorded(world.id(), rest);
        assert!(!taken, "the second job takes the kept rest");
        assert_eq!(taken_box, settled_box, "a job that takes the kept rest covers its settling's box");
        // A kept rest taken while another kept answer is worked out (`query_bound::recorded`) gives that answer its box too.
        let kept_box = REST_CACHE.with(|c| c.borrow().values().next().and_then(|kept| kept.1));
        assert!(kept_box.is_some(), "the kept rest holds its settling's box");
        let (_, outer) = recorded(world.id(), || recorded(world.id(), rest));
        assert_eq!(outer, kept_box, "the outer answer's box takes in the kept rest's");
    }
}

#[cfg(test)]
mod tie_tests {
    use super::*;
    use crate::grid::tie_fixture::{ground_y, twin_ground, AREA};
    use crate::grid::{Body, OffMeshLinks, STANDING_JUMP_M};

    const TILT: f32 = 0.1;

    /// The grid of the ground laid once with a 1 m top, the world of the ground laid twice, the tick's settings, a take-off
    /// floor by the top and a floor on it.
    fn fixture() -> (WalkGrid, Collision, Settings, NodeId, NodeId) {
        let body = Body { rim_jumps: true, exe_collision: true, start_witness: true, max_jump: STANDING_JUMP_M, ..Body::client() };
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        let (grid, _) = WalkGrid::build_kept_with_links(&twin_ground(TILT, 1.0, false), AREA, 0.25, body, &start, &start, OffMeshLinks::Gaps);
        let grid = grid.memo_unpacked();
        let (caster, s) = body.controller();
        let world = Collision::build(&twin_ground(TILT, 1.0, true)).with_caster(caster);
        let a = grid.locate(Vec3::new(4.6, ground_y(TILT, 3.1), 3.1), 0.3).expect("a floor by the top");
        let top = grid.locate(Vec3::new(5.4, 1.0, 3.1), 0.3).expect("a floor on the top");
        assert!(grid.position(a).y < 0.2 && grid.position(top).y > 0.9);
        (grid, world, s, a, top)
    }

    /// [tie-safe] A press scanned from a ground laid twice (`tie_fixture`) onto a 1 m top: the run-up is the client's on the
    /// face it walks on, and none on the one it does not, by which the sweeps down met first. One order alone makes a link
    /// and the other none; the settled scan has no settled press on any top: each press's own flights are played again and
    /// land nowhere. What the content order's own play made of the line is kept beside ([`RimPress::own`]): its link there
    /// opens no sweep.
    #[test]
    fn a_scan_that_lands_in_one_order_of_a_tie_makes_no_link() {
        let (grid, world, s, a, top) = fixture();
        let lands = |st: &[FlightStep]| grid.rim_lands_on(st, grid.height[a as usize], &[]);
        let all = presses(&gap_leads());
        let scan = || grid.scan_press_with(&world, &s, a, top, (1.0, 0.0), &all, Aim::STRAIGHT, &lands, jump::WALK_CAP_MS, grid.fall_ground(), None);
        let plays = [0u8, 1].map(|order| ties::raw(order, scan));
        assert!(plays.iter().any(|p| !p.made.is_empty()) && plays.iter().any(|p| p.made.is_empty()), "the orders part: {plays:?}");
        let (settled, again, decided) = ties::counted(ties::Site::Scan, scan);
        assert!(settled.made.iter().all(|o| o.scored.is_empty()) && settled.others.is_empty(), "{settled:?}");
        assert!(again >= 1 && decided == again, "every press flown again lands in one order alone: {again} {decided}");
        let line = finish_press(&settled, &vec![FastOut { lands: true, flights: 0, content: true }; settled.fast.len()]);
        assert!(line.made.is_empty() && line.others.is_empty(), "{line:?}");
        let content_lands = !plays[0].made.is_empty();
        assert_eq!(!line.own.is_empty(), content_lands, "the content order's own play of the line: {line:?}");
        assert_eq!(settled.fast.is_empty(), !content_lands, "only its presses leave a fastest kit's flight");
        assert!(!content_lands || !opens_sweeps(&line), "a link the settling took away opens no sweep");
        // A sweep's bar is as the scan found it: an unsettled scan raises none.
        let bar = SweepBar::default();
        let barred = grid.scan_press_with(&world, &s, a, top, (1.0, 0.0), &all, Aim::STRAIGHT, &lands, jump::WALK_CAP_MS, grid.fall_ground(), Some(&bar));
        assert!(barred.made.iter().all(|o| o.scored.is_empty()) && bar.0.get().is_none(), "{barred:?} {bar:?}");
    }

    /// [tie-safe] The fastest kit's flight of a press from the same ground: it lands in one order alone; settled, it does not
    /// land.
    #[test]
    fn a_fastest_kits_flight_that_lands_in_one_order_of_a_tie_does_not_land() {
        let (grid, world, s, a, top) = fixture();
        let lands = |st: &[FlightStep]| grid.rim_lands_on(st, grid.height[a as usize], &[]);
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: grid.body.fastest_walk_cap };
        let fly = |r: FastReq| grid.fly_fast(&world, &s, a, (1.0, 0.0), Aim::STRAIGHT, r, &lands, kits, grid.fall_ground());
        // The first press whose flight the orders part on.
        let reqs = presses(&gap_leads()).into_iter().flat_map(|(kind, leads)| leads.into_iter().map(move |lead| FastReq { kind, lead, to: top }));
        let req = reqs
            .into_iter()
            .find(|&r| {
                let plays = [0u8, 1].map(|order| ties::raw(order, || fly(r).lands));
                plays[0] != plays[1]
            })
            .expect("a press whose fastest kit's flight lands in one order alone");
        let (flown, again, decided) = ties::counted(ties::Site::Fast, || fly(req));
        assert_eq!((flown.lands, again, decided), (false, 1, 1), "{req:?}");
    }

    /// [tie-safe] A press's own flights of two plays that differ ([`OwnFlown::unsettled`]).
    #[test]
    fn own_flights_that_differ_land_only_where_both_land() {
        let flown = |floors: &[Option<NodeId>], near: bool| Some(OwnFlown { floors: floors.to_vec(), near, under: false });
        assert_eq!(OwnFlown::unsettled(flown(&[Some(7), Some(7), Some(8)], false), flown(&[Some(7), None, Some(9)], true)), flown(&[Some(7), None, None], true));
        assert_eq!(OwnFlown::unsettled(flown(&[Some(7)], false), flown(&[Some(7), Some(7)], false)), flown(&[None, None], false));
        assert_eq!(OwnFlown::unsettled(flown(&[Some(7), Some(7)], false), flown(&[Some(7)], false)), flown(&[None, None], false));
        assert_eq!(OwnFlown::unsettled(flown(&[Some(7), Some(7)], true), None), flown(&[None, None], true));
        assert_eq!(OwnFlown::unsettled(None, flown(&[Some(7)], false)), flown(&[None], false));
        assert_eq!(OwnFlown::unsettled(None, None), None);
    }
}
