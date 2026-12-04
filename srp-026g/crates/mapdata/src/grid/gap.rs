//! Off-mesh gap links (step 4 of the module documentation, after erosion): a jump across
//! a gap to a floor two or more cells on, which no neighbour link makes.
//!
//! Root cause they remove: [`WalkGrid::link`] joins a floor only to the
//! floors of its 8 adjacent cells, and erosion's retargeting only moves
//! links that exist, so a floor across an empty gap gets no link of any
//! kind. Players take such jumps: in the live matches with 12 or more
//! humans, 9,800 samples stood on floors no spawn reached over the grid's
//! links, half of them across a short gap (`reach-record.md`, 2026-10-26).
//!
//! How (Unity's off-mesh link generator walks the mesh's edges and tests
//! a jump's trajectory and its landing; Detour keeps such links apart
//! from the mesh as two-ended connections): from every floor with room to
//! stand, along each of the 8 directions with no walk or jump link and no
//! floor within a step in the next cell, the body is flown along the
//! client's short jump clip ([`SHORT_JUMP_AHEAD`], [`SHORT_JUMP_RISE`]),
//! pressed at each of a range of points behind the take-off's centre, as
//! the bench's stand-in flies it (`air_move`): the body goes to the clip's
//! root unless a face stands across its front edge (a solid between
//! [`AIR_FEET_M`] and [`AIR_HEAD_M`] over the feet), and then stays where
//! it is while the clip lifts it, going on once over the face (so a jump
//! from against a riser is made, as players make it); it lands on the
//! highest floor it comes down to once past the apex, or after the clip
//! falls straight down. A link is made for each
//! window of presses that all land on one level, at least
//! [`GAP_PRESS_SPREAD_M`] either side of its middle (where the motor
//! presses it: [`OffLink::press`]), when the landing has room on along the
//! direction ([`WalkGrid::lands`]) and the run-up behind the take-off is
//! floor. Then, as Recast and Unity sample an edge: one link per metre of
//! edge, direction and level, and only those that save [`GAP_SAVING_M`]
//! or more against the grid's own way (or reach floors it does not).
//!
//! The sprint jump's gaps are not made: no bot sprints into a jump yet
//! (the motor lets go of sprint lining up); they come with it.

use super::*;
use crate::controller::jump;

/// The client's short jump (`on_site_fwd`, codes 5-12): how far ahead of
/// the press its root is, every 2 of its 24 frames, m. PROVEN (the stock
/// clip's root curve, the jump study; the bench stand-in's `SHORT_CLIP`
/// holds the same numbers, a test there checks it).
pub const SHORT_JUMP_AHEAD: [f32; 13] = [
    0.0, 0.22, 0.44, 0.67, 0.89, 1.11, 1.33, 1.56, 1.78, 2.00, 2.22, 2.44, 2.67,
];
/// … and how high over the floor it left, m (the same frames).
pub const SHORT_JUMP_RISE: [f32; 13] = [
    0.0, 0.0, 0.0, 0.0, 0.36, 0.64, 0.84, 0.96, 1.00, 0.94, 0.77, 0.46, 0.0,
];
/// The root's highest point, m ahead of the press (frame 16).
const APEX_AHEAD_M: f32 = 1.78;
/// [A364 P6] A short forward jump's share of its clip's travel at a press at `speed` m/s: min(max(1, speed) / 4, 0.99)
/// (`initialize_weight_for_on_site_animation` 0x337280: 1 - that is the on-site clip's weight, 4 the forward
/// `jump_on_site_landing_fwd`, 0.99 at 0xA2D9D4; 100 of 100 traced short jumps within 5 mm/s,
/// `private/grid/rig/notes-jump-state.md` 2.5 and 8.4, #1666). The short clip goes 2.67 m in 0.8 s, so a press at 3.5 m/s
/// carries 2.92 m/s: the press's speed is not frozen into the air.
pub fn short_jump_carry(speed: f32) -> f32 {
    (speed.max(1.0) / 4.0).min(0.99)
}

/// The presses looked at, m before the take-off floor's centre: from
/// [`GAP_PRESS_MIN_M`] (the body leaves the floor 0.67 m on, at the clip's
/// jump event: still on the take-off) to [`GAP_PRESS_MAX_M`], every
/// [`GAP_PRESS_STEP_M`]. The clip's root starts at the press (PROVEN, the
/// jump study: root motion), so where the body comes down follows from
/// where it pressed; the motor presses at the link's own
/// ([`OffLink::press`]).
pub const GAP_PRESS_MIN_M: f32 = 0.6;
/// [R83] The lowest lead a walking press is kept at, m: a press at the take-off's centre (R98's walk at lead 0.0), one
/// centimetre on, since a lead of 0 is the walk-off's code ([`Takeoff::centimetres`]).
pub const PRESS_LEAD_LOWEST_M: f32 = 0.01;
pub const GAP_PRESS_MAX_M: f32 = 1.6;
pub const GAP_PRESS_STEP_M: f32 = 0.1;
/// A gap link holds for a press this much earlier or later than its own,
/// m. GUESS: about the bots' reckoning error and a tick's walk at a
/// lined-up approach; the client test (J0 `gap` tries) sets it.
pub const GAP_PRESS_SPREAD_M: f32 = 0.2;
/// Floor walked to behind the press, m: the motor's run-up for a gap link
/// starts there (`motor.rs`).
pub const GAP_RUN_UP_M: f32 = 0.4;

/// Where a gap link is pressed: this many centimetres before its take-off
/// floor's centre, along the way to its landing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PressLead(u16);

impl PressLead {
    pub fn from_metres(m: f32) -> Self {
        Self((m * 100.0).round().clamp(0.0, f32::from(u16::MAX)) as u16)
    }

    pub fn metres(self) -> f32 {
        f32::from(self.0) / 100.0
    }

    pub(super) fn centimetres(self) -> u16 {
        self.0
    }

    pub(super) fn from_centimetres(cm: u16) -> Self {
        Self(cm)
    }

    /// Within the presses a build looks at: [R83] from [`PRESS_LEAD_LOWEST_M`] (an aimed press at the take-off's centre) to
    /// [`GAP_PRESS_MAX_M`].
    pub(super) fn is_valid(self) -> bool {
        let m = self.metres();
        (PRESS_LEAD_LOWEST_M - 1e-3..=GAP_PRESS_MAX_M + 1e-3).contains(&m)
    }
}

/// How a gap link leaves its take-off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Takeoff {
    /// The short jump, pressed this far before the take-off's centre.
    Press(PressLead),
    /// Walked off the edge, no key: the body keeps its ground speed over
    /// the edge and falls ([`WALK_OFF_SPEEDS`]).
    WalkOff,
    /// [taught presses] Walked off the edge crouched, at the crouched walk, the forward key held over the edge and through the
    /// fall: the drop check's crouched walk-off (`drop_check`, a drop only it takes down; the standing walk-off does not).
    WalkOffCrouched,
    /// The sprint jump, pressed this far before the take-off's centre at a
    /// sprint, facing the link's way ([`SPRINT_RUN_UP_M`] of floor run
    /// before the press, turning onto the line at most square to it).
    Sprint(PressLead),
    /// [A385] The short jump pressed this far before the take-off's centre `steps` steps into the walk-up (0: a standing jump;
    /// at most [`jump::SLOW_STEPS_MAX`]): [`jump::Kind::Slow`].
    Slow { lead: PressLead, steps: u8 },
    /// [S1] No jump: the edge is climbed at a sprint (a sprinting body climbs an edge to [`jump::SPRINT_CLIMB_MAX_M`]), the
    /// sprint run up to the take-off's centre and held on ([`jump::climb_flight`]).
    Climb,
    /// [A1b] Walked off at the link's walk, crouched or standing: the walk key goes (no jump, the stance kept) once the body's
    /// centre is `at` m along the link's way past the take-off floor's centre, and nothing is pressed until it rests
    /// ([`super::drop_check`]'s release flight; exactness `mapflights` §2 A1b: a steady walk overshoots a shallow ledge below,
    /// a let-go body lands on it).
    Release { at: PressLead, crouched: bool },
    /// [item 10] The sprint jump as [`Self::Sprint`], with the forward key held on [`jump::HELD_STEPS`] ground steps after the
    /// landing (at the walk cap: the sprint flag is down through a sprint jump's landing, owner-5
    /// `owner-5-sprint-after-landing-20261115.md` §1), then let go ([`jump::Kind::SprintHeld`]): the held steps walk the body from
    /// where the jump comes down up onto the top (Rudnya day 2's (39.43, 18.50, 53.10) -> 20.61, owner-5
    /// `owner-5-item10-old-runup-edges-20261115.md` §2).
    SprintHeld(PressLead),
}

/// [A1b] The farthest a release is past the take-off floor's centre, m: the body leaves a floor within 0.6 m.
pub const RELEASE_AT_MAX_M: f32 = 1.0;

/// A sprint link's press in a built file: this bit over its centimetres.
const SPRINT_BIT: u16 = 0x8000;
/// [A385] A slow press in a built file: this bit, its walk-up steps from [`SLOW_STEPS_SHIFT`] (3 bits), its centimetres under
/// them (10 bits: a lead under 10.24 m).
const SLOW_BIT: u16 = 0x4000;
const SLOW_STEPS_SHIFT: u16 = 10;
const SLOW_CM_MASK: u16 = (1 << SLOW_STEPS_SHIFT) - 1;
/// [S1] A sprint climb in a built file: the sprint and the slow bit together, nothing else.
const CLIMB_CODE: u16 = SPRINT_BIT | SLOW_BIT;
/// [A1b] A release in a built file: the sprint and the slow bit, this bit when crouched, and its centimetres plus one under
/// them (1..0x1FFF, never 0, so never [`CLIMB_CODE`]).
const RELEASE_CROUCH_BIT: u16 = 0x2000;
const RELEASE_CM_MASK: u16 = RELEASE_CROUCH_BIT - 1;
/// [taught presses] A crouched walk-off in a built file: the release's code with the crouch bit and no centimetres (a release's
/// are never 0), which no release writes.
const WALK_OFF_CROUCHED_CODE: u16 = CLIMB_CODE | RELEASE_CROUCH_BIT;
/// [item 10] A held sprint in a built file: the sprint bit, this bit (not the slow bit: never a climb or a release), its
/// centimetres under them.
const HELD_BIT: u16 = 0x2000;
const HELD_CODE_MASK: u16 = SPRINT_BIT | SLOW_BIT | HELD_BIT;

impl Takeoff {
    /// [R83] Whether a press of this kind may be aimed ([`Aim::fits`]): a walking, a sprint or a held sprint press.
    pub fn takes_aim(self) -> bool {
        matches!(self, Self::Press(_) | Self::Sprint(_) | Self::SprintHeld(_))
    }

    /// In a built file: a press's centimetres, a walk-off 0 (no press is
    /// under [`GAP_PRESS_MIN_M`]), a sprint press's with [`SPRINT_BIT`].
    /// [A385] A slow press's: [`SLOW_BIT`], its steps and its centimetres (a standing press at lead 0 is [`SLOW_BIT`] alone, not 0).
    pub(super) fn centimetres(self) -> u16 {
        match self {
            Takeoff::Press(lead) => lead.centimetres(),
            Takeoff::WalkOff => 0,
            Takeoff::WalkOffCrouched => WALK_OFF_CROUCHED_CODE,
            Takeoff::Sprint(lead) => SPRINT_BIT | lead.centimetres(),
            Takeoff::SprintHeld(lead) => SPRINT_BIT | HELD_BIT | lead.centimetres(),
            Takeoff::Slow { lead, steps } => SLOW_BIT | (u16::from(steps) << SLOW_STEPS_SHIFT) | (lead.centimetres() & SLOW_CM_MASK),
            Takeoff::Climb => CLIMB_CODE,
            Takeoff::Release { at, crouched } => {
                CLIMB_CODE | if crouched { RELEASE_CROUCH_BIT } else { 0 } | (at.centimetres().min(RELEASE_CM_MASK - 1) + 1)
            }
        }
    }

    pub(super) fn from_centimetres(cm: u16) -> Self {
        match cm {
            0 => Takeoff::WalkOff,
            CLIMB_CODE => Takeoff::Climb,
            WALK_OFF_CROUCHED_CODE => Takeoff::WalkOffCrouched,
            cm if cm & CLIMB_CODE == CLIMB_CODE => Takeoff::Release {
                at: PressLead::from_centimetres((cm & RELEASE_CM_MASK).saturating_sub(1)),
                crouched: cm & RELEASE_CROUCH_BIT != 0,
            },
            cm if cm & HELD_CODE_MASK == SPRINT_BIT | HELD_BIT => {
                Takeoff::SprintHeld(PressLead::from_centimetres(cm & !(SPRINT_BIT | HELD_BIT)))
            }
            cm if cm & SPRINT_BIT != 0 => Takeoff::Sprint(PressLead::from_centimetres(cm & !SPRINT_BIT)),
            cm if cm & SLOW_BIT != 0 => Takeoff::Slow {
                lead: PressLead::from_centimetres(cm & SLOW_CM_MASK),
                steps: ((cm & !SLOW_BIT) >> SLOW_STEPS_SHIFT) as u8,
            },
            cm => Takeoff::Press(PressLead::from_centimetres(cm)),
        }
    }

    pub(super) fn is_valid(self) -> bool {
        match self {
            Takeoff::Press(lead) => lead.is_valid(),
            Takeoff::WalkOff | Takeoff::WalkOffCrouched => true,
            Takeoff::Sprint(lead) | Takeoff::SprintHeld(lead) => (0.0..=SPRINT_PRESS_MAX_M + 1e-3).contains(&lead.metres()),
            Takeoff::Slow { lead, steps } => lead.metres() <= GAP_PRESS_MAX_M + 1e-3 && steps <= jump::SLOW_STEPS_MAX,
            Takeoff::Climb => true,
            // On its own metres, not `PressLead::is_valid` (whose floor is a walking press's).
            Takeoff::Release { at, .. } => at.metres() <= RELEASE_AT_MAX_M + 1e-3,
        }
    }

    /// The link's cost over [`gap_cost`]: a sprint jump's run-up and its
    /// lower success ([`SPRINT_GAP_PENALTY`]).
    pub fn penalty(self) -> f32 {
        match self {
            Takeoff::Press(_) | Takeoff::WalkOff | Takeoff::WalkOffCrouched | Takeoff::Slow { .. } | Takeoff::Climb | Takeoff::Release { .. } => 0.0,
            Takeoff::Sprint(_) | Takeoff::SprintHeld(_) => SPRINT_GAP_PENALTY,
        }
    }

    /// The sprint a link takes, metres run at a sprint before its press
    /// (none for a walking jump or a walk-off): what the body's stamina
    /// must hold, with the jump's own cost (the owner's A56 rule).
    pub fn sprint_run_m(self) -> Option<f32> {
        match self {
            Takeoff::Press(_) | Takeoff::WalkOff | Takeoff::WalkOffCrouched | Takeoff::Slow { .. } | Takeoff::Release { .. } => None,
            Takeoff::Sprint(_) | Takeoff::SprintHeld(_) | Takeoff::Climb => Some(SPRINT_RUN_UP_M),
        }
    }

    /// [A385] The run a failed try of this press walks again before the next, m (A385-FORMAT §4): a walking press the motor's
    /// back-off [`GAP_RUN_UP_M`] and the flyer's walk-up to the cap ([`jump::blend_m`]); a sprint press [`SPRINT_RUN_UP_M`];
    /// a walk-off none.
    pub fn run_up_m(self) -> f32 {
        match self {
            Takeoff::Press(_) => GAP_RUN_UP_M + jump::blend_m(jump::WALK_CAP_MS),
            Takeoff::Slow { steps, .. } => GAP_RUN_UP_M + jump::blend_steps_m(jump::WALK_CAP_MS, steps),
            Takeoff::Climb => SPRINT_RUN_UP_M,
            Takeoff::Sprint(_) | Takeoff::SprintHeld(_) => SPRINT_RUN_UP_M,
            Takeoff::WalkOff | Takeoff::WalkOffCrouched => 0.0,
            // [A1b] The walk-up to its walk cap.
            Takeoff::Release { .. } => jump::blend_m(jump::WALK_CAP_MS),
        }
    }

    /// [taught presses] Whether the body walks off the edge with the forward key held through the fall (standing or crouched):
    /// no jump is pressed and no key let go.
    pub fn is_walk_off(self) -> bool {
        matches!(self, Takeoff::WalkOff | Takeoff::WalkOffCrouched)
    }

    /// [taught presses] Whether the body walks off crouched: [`Self::WalkOffCrouched`], or a crouched release.
    pub fn walks_off_crouched(self) -> bool {
        matches!(self, Takeoff::WalkOffCrouched | Takeoff::Release { crouched: true, .. })
    }
}

/// The client's sprint jump (`sprint_from_left_leg`, `_right_leg`; codes
/// 2-4): its root's way ahead of the clip's start, every 2 of its 24
/// frames, m, and its rise over the start's height for each leg (PROVEN,
/// the stock clips' roots, `sprint-jump-re/FINDINGS.md` §5). The leg is the
/// gait's, not the bot's to choose.
pub const SPRINT_JUMP_AHEAD: [f32; 13] = [
    0.0, 0.38, 0.76, 1.15, 1.54, 1.92, 2.29, 2.65, 3.01, 3.36, 3.71, 4.06, 4.42,
];
pub const SPRINT_JUMP_RISE: [[f32; 13]; 2] = [
    [0.0, 0.0, 0.0, 0.0, 0.57, 1.08, 1.24, 1.28, 1.23, 1.01, 0.70, 0.35, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.56, 1.03, 1.29, 1.35, 1.25, 1.05, 0.77, 0.42, 0.0],
];
/// The clip's root at its jump event (frame 6), m: the body leaves the
/// ground there (PROVEN, FINDINGS §3).
const SPRINT_LEAVES_M: f32 = 1.17;
/// The sprint clips' rate (5 / 5.5, PROVEN, FINDINGS §3) and their frames
/// a second.
const SPRINT_CLIP_RATE: f32 = 0.909;
const CLIP_FPS: f32 = 30.0;
/// The prepare phase's travel before the clip starts, m: 0-1.64 by the
/// gait's phase at the press, which no bot sees (PROVEN, FINDINGS §3.2;
/// `re-sprint-prepare.md`). A sprint link holds for every one of these.
/// The ends first: a flight that misses misses there.
pub const SPRINT_PREPARE_M: [f32; 5] = [0.0, 1.64, 0.82, 0.41, 1.23];
/// The prepare's root speed, m/s of clip time (5.455, PROVEN), and the
/// body's speed meanwhile: the walk cap (3.5 m/s, PROVEN, FINDINGS §3.2).
const SPRINT_PREPARE_ROOT_MS: f32 = 5.455;
const WALK_CAP_MS: f32 = crate::controller::jump::WALK_CAP_MS;
/// After a jump's clip ends over a gap the body keeps going forward while
/// it falls, m/s: a walking jump 3.0-3.6 (PROVEN, J0 g2b 2026-10-26, two
/// tries: 3.1-3.6 m/s through a 6 m fall; the owner's 4fdb062b 195.8 s,
/// 3.4), a sprint jump 3.5-5.3 (LIKELY: the 8f flights off the woodbox
/// 4.1-5.3 m/s, the owner's 5dbc6cee 331.2 s about 5; the landing clip's
/// root 5.3). A link holds for both ends.
pub const WALK_JUMP_AFTER_CLIP_MS: [f32; 2] = [3.0, 3.6];
pub const SPRINT_JUMP_AFTER_CLIP_MS: [f32; 2] = [3.5, 5.3];
/// The sprint presses looked at, m before the take-off floor's centre:
/// from at the centre to [`SPRINT_PRESS_MAX_M`], every
/// [`SPRINT_PRESS_STEP_M`] (the prepare's 1.64 m spread is far wider).
pub const SPRINT_PRESS_MAX_M: f32 = 3.0;
pub const SPRINT_PRESS_STEP_M: f32 = 0.2;
/// The farthest a sprint jump comes down past its take-off's edge, m: the
/// clip (4.42) from the farthest prepare (1.64) and a fall on of the
/// harmless drop at the fastest speed after the clip (about 2.6). A
/// take-off with no floor in reach there gets no flight.
pub(super) const SPRINT_REACH_M: f32 = 8.7;
/// A sprint gap link is made over a gap this wide or more with nothing
/// within the harmless drop in it, m: a narrower one the walking jump and
/// the walk-off take, and over ground within the drop the body drops in
/// and walks on.
pub const SPRINT_GAP_MIN_M: f32 = 1.0;
/// A sprint jump comes down where its descent first meets floor, from
/// prepares 1.64 m apart: the landing's floor, walked on from cell to
/// cell, runs on this far or more along its way, m (and [`WalkGrid::lands`]
/// asks two floors more).
const SPRINT_LANDING_RUN_M: f32 = 0.75;
/// A sprint jump takes this much floor run at a sprint before its press,
/// m: a sprint from rest is at speed by 1-2 m (J0 8e, PROVEN); the grid's
/// sprint-jump links ask the same (A55).
pub const SPRINT_RUN_UP_M: f32 = 1.5;
/// A sprint gap link's cost over a walking one's, m of walk. GUESS: the
/// run-up, the stamina and the landing's spread (benched).
pub const SPRINT_GAP_PENALTY: f32 = 3.0;
/// A fall that lands at this vertical speed or more hurts too much, m/s
/// (A86: 12.2 m/s kills; harmless under 9.9, `docs/notes/fall_damage.md`).
pub const FALL_HURTS_MS: f32 = 11.9;

/// One clip's flight, for [`WalkGrid::fly_clip`]: its root's way ahead and
/// rise per sample, the root's way at the jump event, and the root's
/// downward speed at its end (from its last two samples).
struct Clip<'a> {
    ahead: &'a [f32; 13],
    rise: &'a [f32; 13],
    leaves: f32,
    /// Seconds between two samples (2 frames at the clip's rate).
    sample_s: f32,
    /// The clip's frame at the first air step ([`TAKEOFF_FRAME`] for the short jump, [`SPRINT_TAKEOFF_FRAME`] for the sprint
    /// jumps): [`air_end`].
    takeoff: f32,
}

/// [A364 P6] The short clip's `jump` event: the first of the game's air steps, frame.
const TAKEOFF_FRAME: f32 = 6.0;
/// [A364 P6] A sprint clip's frame at the first air step: 6.6 (the game, 16 traced sprint jumps, `jump-fit-jumps2.tsv`: 9 of
/// 16 in 6.57-6.63, the rest up to 7.44; the bots' `jump_arc` since #1662). In the air every clip advances 1.5 frames a step,
/// the sprint's too (116 of 116): its time scale (0.909) is the run-up's, not the air's.
const SPRINT_TAKEOFF_FRAME: f32 = 6.6;
/// [A364 P6] The game's air phase: this many steps of 50 ms from the take-off frame, 1.5 frames a step for every clip
/// (PROVEN, 116 of 116 traced jumps of the game's own bodies, `private/grid/rig/jump-fit-jumps2.tsv`; the bots' `jump_arc::AIR_STEPS`).
const AIR_STEPS: f32 = 12.0;
const AIR_STEP_S: f32 = 0.05;

/// [A364 P6] A clip's root (ahead, rise) at `frame`, linear between its samples (every 2 frames).
fn root_at(ahead: &[f32; 13], rise: &[f32; 13], frame: f32) -> (f32, f32) {
    let f = (frame / 2.0).clamp(0.0, 12.0);
    let i = (f.floor() as usize).min(11);
    let t = f - i as f32;
    (ahead[i] + (ahead[i + 1] - ahead[i]) * t, rise[i] + (rise[i + 1] - rise[i]) * t)
}

/// [A364 P6] Where the game's air phase ends on a clip whose first air step reads frame `takeoff`
/// ([`crate::Body::jump_air_steps`]): the root's (ahead, rise) at its last air step, frame `takeoff` + 11 x 1.5 (22.5 for the
/// short jump: 2.50 m on, 0.35 m up; 23.1 for a sprint jump; the clip's frame 24 is never played in the air), and the speed it
/// falls at from there, m/s down: the root's descent over that last step (`end_jump` 0x7F050 keeps the downward part of the
/// air branch's root speed, as `jump_arc::Clip::end_descent`).
fn air_end(ahead: &[f32; 13], rise: &[f32; 13], takeoff: f32) -> (f32, f32, f32) {
    let step = 1.5;
    let end = takeoff + (AIR_STEPS - 1.0) * step;
    let (on, up) = root_at(ahead, rise, end);
    let (_, before) = root_at(ahead, rise, end - step);
    (on, up, ((before - up) / AIR_STEP_S).max(0.0))
}

impl Clip<'_> {
    fn rise_at(&self, ahead: f32) -> Option<f32> {
        let end = self.ahead[12];
        if !(0.0..=end).contains(&ahead) {
            return None;
        }
        let i = self.ahead.partition_point(|&a| a <= ahead).clamp(1, 12);
        let (a0, a1) = (self.ahead[i - 1], self.ahead[i]);
        let t = ((ahead - a0) / (a1 - a0)).clamp(0.0, 1.0);
        Some(self.rise[i - 1] + (self.rise[i] - self.rise[i - 1]) * t)
    }

    fn end_fall_ms(&self) -> f32 {
        (self.rise[11] - self.rise[12]) / self.sample_s
    }
}

/// [A293] Whether a jump's flight went over a face that had held the body: held at a face across its way, it rose with the clip
/// and, once its feet were over the face, took the clip's travel on past it (the chase rule, `sprint-jump-re/FINDINGS.md` §5,
/// LIKELY for a top it lands on). Over a rail or a parapet with nothing to stand on, the client does not carry the body over: at
/// Vector Laboratory's spawn exits (a 0.9 m rail at the edge, the landing 2.5-4.4 m under it) the live bodies stayed on top in
/// every one of their tries ([`crate::Body::gap_no_vaults`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    /// No face held the body, or it came down where a face held it.
    Clear,
    /// A face held the body, and it went on past it.
    Vaulted,
}

/// [A293] Where a sprint press comes down ([`WalkGrid::sprint_landing`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SprintLanding {
    /// On this floor, one level whatever the prepare, leg and speed after the clip.
    Lands(u32),
    /// Nowhere it can be kept (no level, hurt, short of the edge, sunk).
    Misses,
    /// Over a face that held it, more than a step down (only with [`crate::Body::gap_no_vaults`]).
    VaultsDown,
}

/// [A293] What the walking presses found at a take-off's edge along a way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Edge {
    /// No press vaulted down over a face (always so without [`crate::Body::gap_no_vaults`]).
    Open,
    /// A press vaulted down over a face: no press or sprint link along this way.
    VaultsDown,
}

/// Where a jump's clip leaves a body: come down on a floor during it (the
/// floor, where along, the speed it came down at), or over no floor at the
/// clip's end (where along, the feet's height and its height a sample
/// before, falling at `down` m/s): it falls on from there at a speed
/// after the clip ([`WalkGrid::fall_on`]).
#[derive(Clone, Copy)]
enum Flight {
    Landed(u32, f32, f32),
    Over { body: f32, y: f32, last: f32, down: f32 },
}

/// Seconds from a sprint press to the jump event for a prepare of `prepare`
/// metres: the prepare (`rem / r`, r = 0.5 (s + rem / 0.1), PROVEN,
/// FINDINGS §3.2) and the clip's frames to the event at its rate (6 of the
/// stock clip, less the [`CUT_FRAMES`] the game no longer plays).
fn sprint_press_to_leave_s(prepare: f32) -> f32 {
    let rem = prepare / SPRINT_PREPARE_ROOT_MS;
    let r = 0.5 * (SPRINT_CLIP_RATE + rem / 0.1);
    let prep = if rem > 0.0 { rem / r } else { 0.0 };
    prep + (TAKEOFF_FRAME - CUT_FRAMES) / (CLIP_FPS * SPRINT_CLIP_RATE)
}

/// The frames `jump-takeoff-1.json` cuts from the start of every take-off clip (the tables here are the stock clips').
const CUT_FRAMES: f32 = crate::controller::jump::CUT_FRAMES as f32;

/// A body walked off an edge keeps its ground speed over it while it
/// falls (PROVEN, J0 g2a, 2026-10-26: 3.5-3.6 m/s through a 1.2 m fall,
/// 7 of 7 onto the bridge where a jump at the edge overshot 7 of 7). A
/// walk-off link is kept only where every one of these speeds, m/s, comes
/// down on one level: a walk (3.0-3.5) and a sprint (4.9587), so the
/// bot walks it at whatever pace it has, no key.
///
/// [A364 C2 row 28] The body's own steady speeds at the movement factor 1: walk 3.5, sprint 4.9587 (the config's desired speed
/// x the clip's root speed / its default, PROVEN on 10,909 of 11,214 traced steady sprint steps, exactness F5 2026-11-12T14:24Z,
/// `bots::kin` since #1749; the walk forward is exact); 3.0 is `cc_min_walk_speed` (`startup.cfg`:24). A body moves at these x
/// its kit's factor F (`kin.rs`): taking each body's F is the exactness verdicts' row 10. Were 3.6 and 5.1 (J0's measured
/// speeds, over the body's at F 1).
pub const WALK_OFF_SPEEDS: [f32; 3] = [3.0, 3.5, 4.9587];
/// Floor walked behind a walk-off's take-off, m: the walk's speed is
/// reached in 0.25-0.5 s. GUESS.
pub const WALK_OFF_RUN_UP_M: f32 = 1.0;
/// `fall_params.gravity`, m/s² (PROVEN, `docs/notes/fall_damage.md`).
const GRAVITY: f32 = 9.8;
/// [2a] How far under the feet a ground top must be before a fall counts it as passed ([`crate::Body::fall_stops_on_solids`]):
/// the take-off's own surface, which [`WalkGrid::walk_off_edge`] follows within this much, is not a top the body falls past.
const TOP_PASSED_M: f32 = 0.06;

/// [2a] What a falling body comes down on between two heights of its feet ([`WalkGrid::come_down`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Down {
    /// Nothing: it falls on.
    Air,
    /// A floor.
    On(u32),
    /// A ground top with no floor at it (an eroded slab, a rail's top): the client's capsule rests there, so the flight ends
    /// with no link ([`crate::Body::fall_stops_on_solids`]).
    Held,
}
/// The heights over the feet at which a face holds a body in the air: its
/// feet (a little over) and its head, m (the stand-in's rays, 0.1 and
/// 1.7).
pub const AIR_FEET_M: f32 = 0.1;
pub const AIR_HEAD_M: f32 = 1.7;
/// A gap link is kept only when the grid's own way from its take-off to
/// its landing costs this much more than the link, or there is none, m.
/// GUESS: players jump where it saves a walk round, not to cut a corner
/// (benched against the reach census).
pub const GAP_SAVING_M: f32 = 10.0;
/// A gap link's cost over its length and the kind's penalty, per metre
/// across, m: a miss falls into the gap. GUESS.
pub const GAP_PENALTY_PER_M: f32 = 1.0;
/// At most this many gap links land on one floor: the way back a search
/// keeps holds the link's place among them in 5 bits.
pub const GAP_LINKS_IN_MAX: usize = 32;

/// What the gap pass of a build looked at and why it kept or refused
/// each try (one a floor and a direction with no walk or jump link), for
/// the build's counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GapStats {
    /// Directions tried (no walk or jump link that way, room to stand).
    pub tried: usize,
    /// A floor within a step in the next cell: no gap.
    pub no_gap: usize,
    /// No floor walked to behind for the run-up.
    pub no_run_up: usize,
    /// Held by a face, or nothing under the body within the drop.
    pub no_landing: usize,
    /// Landing in the next cell (the grid's own link).
    pub adjacent: usize,
    /// A press earlier or later lands elsewhere.
    pub narrow_window: usize,
    /// No room to stand or land on.
    pub no_room: usize,
    /// Higher than the body jumps, or within the clip's marginal top.
    pub too_high: usize,
    /// Made; then one a metre of edge kept …
    pub made: usize,
    /// … of the made, sprint jumps …
    pub sprint: usize,
    /// … dropped: no way back from the landing to the take-off …
    pub one_way: usize,
    pub sampled: usize,
    /// … and of those, kept for the walk round they save.
    pub kept: usize,
    /// [A389] With `gap_flights`: the gaps flown (`gap_flown`), the flights of the client's jump they took, and the made links by
    /// share (under 0.2, 0.2 to 0.6, 0.6 and over).
    pub flown: usize,
    pub flights: usize,
    /// … the gaps found and their groups (a metre of edge, way, levels; at most two of a group flown).
    pub gaps: usize,
    pub groups: usize,
    /// … and the clip pass's pressed links kept where no flown press covers their group, unflown (0 with `gap_flights`: each
    /// is proven first, [F1]).
    pub clip_kept: usize,
    /// [F1] With `gap_flights`: the groups of clip pass presses no flown link covers, flown over every client press as a flown
    /// group is (`gap_flown`'s `prove_clip_presses`) …
    pub clip_tried: usize,
    /// … kept with a flown press that lands across (the gap pass's own landing rule) …
    pub clip_proven: usize,
    /// … of their links, those going to another floor than the clip's (where the flights rest) …
    pub clip_retargeted: usize,
    /// … left with no pressed link: no client press lands across …
    pub clip_unlanded: usize,
    /// … in this many flights (not in [`Self::flights`]).
    pub clip_flights: usize,
    /// [R83] Groups no press on the line made, one of whose flights came near the landing, flown again aimed
    /// ([`WalkGrid::best_aimed`]) …
    pub aimed_tried: usize,
    /// … made by an aimed press …
    pub aimed_made: usize,
    /// … in this many flights (in [`Self::flights`] too).
    pub aimed_flights: usize,
    /// [S4] Of the gaps flown, those over a thin top (a rail, a railing, a sill: [`WalkGrid::over_thin_top`]) …
    pub over_thin: usize,
    /// … and the links made over one.
    pub over_thin_made: usize,
    pub by_share: [usize; 3],
}

impl GapStats {
    /// Adds another's counts (a run of floors of [`WalkGrid::gap_links`]).
    fn add(&mut self, o: &GapStats) {
        self.tried += o.tried;
        self.no_gap += o.no_gap;
        self.no_run_up += o.no_run_up;
        self.no_landing += o.no_landing;
        self.adjacent += o.adjacent;
        self.narrow_window += o.narrow_window;
        self.no_room += o.no_room;
        self.too_high += o.too_high;
        self.made += o.made;
        self.sprint += o.sprint;
        self.flown += o.flown;
        self.gaps += o.gaps;
        self.clip_kept += o.clip_kept;
        self.clip_tried += o.clip_tried;
        self.clip_proven += o.clip_proven;
        self.clip_unlanded += o.clip_unlanded;
        self.clip_retargeted += o.clip_retargeted;
        self.clip_flights += o.clip_flights;
        self.groups += o.groups;
        self.flights += o.flights;
        for (m, o) in self.by_share.iter_mut().zip(o.by_share) {
            *m += o;
        }
        self.one_way += o.one_way;
        self.sampled += o.sampled;
        self.kept += o.kept;
    }
}

/// The floors one thread of [`WalkGrid::gap_links`] takes at a time.
const GAP_RUN: usize = 2048;

/// Which off-mesh links a build makes
/// ([`WalkGrid::build_kept_with_links`]). Without them a grid is the one
/// built before they were made: the same key, digest and file
/// ([`crate::grid_key_with_links`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OffMeshLinks {
    #[default]
    None,
    /// The gap links of this module.
    Gaps,
}

/// [F1b] Which flights of a press's neighbourhood ([`jump::neighbourhood`], in its order) land on the link's own top: bit `i` for
/// neighbour `i` (the press itself, the leads -0.2 / -0.1 / +0.1 / +0.2, the sides -0.15 / +0.15, the turns -0.1 / +0.1, the
/// world's heights, the fastest kit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mask(u16);

impl Mask {
    /// Every neighbour.
    const ALL: u16 = (1 << jump::NEIGHBOURS) - 1;

    /// The mask of these bits; None with a bit past the neighbourhood.
    pub fn of_bits(bits: u16) -> Option<Self> {
        (bits & !Self::ALL == 0).then_some(Self(bits))
    }

    /// The mask's bits.
    pub fn bits(self) -> u16 {
        self.0
    }

    /// Whether neighbour `i` lands.
    pub fn lands(self, i: usize) -> bool {
        i < jump::NEIGHBOURS && self.0 & (1 << i) != 0
    }

    /// The neighbours that land.
    pub fn count(self) -> u8 {
        self.0.count_ones() as u8
    }

    /// [knife edge] Whether the press lands and none of its sides or turns does ([`jump::neighbourhood`]'s order: 0 the press,
    /// 1-4 the leads, 5-6 the sides, 7-8 the turns): its window ([`Share::window`]) has no width across the way, so a motor that
    /// eases onto the line lands only at the exact press.
    pub fn knife_edge(self) -> bool {
        self.lands(0) && !LATERAL.into_iter().any(|i| self.lands(i))
    }

    /// [knife edge] The landing neighbours a press is priced and chosen by: a knife edge's ([`Self::knife_edge`]) is the press
    /// alone, 1, whatever its leads, heights or kit land; else every landing neighbour.
    pub fn priced(self) -> u8 {
        if self.knife_edge() { 1 } else { self.count() }
    }
}

/// [knife edge] The neighbours across the way ([`jump::neighbourhood`]: the two sides, the two turns).
const LATERAL: std::ops::RangeInclusive<usize> = 5..=8;

/// [A385] A flown link's robustness (A385-FORMAT §2): of its press's [`jump::NEIGHBOURS`] neighbourhood flights (the motor's
/// spread of lead, side and heading, the world 1-2 cm off, the bots' fastest kit; every sprint variant), which land and stay
/// ([F1b] the [`Mask`], whose count prices the link and whose bits give its [`TakeoffWindow`]); or not flown (a link no pass
/// has scored yet: no price of its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Share(Option<Mask>);

impl Share {
    /// A link not scored ([`OffLink`]s of the gap and drop passes until A389).
    pub const UNFLOWN: Self = Self(None);
    /// Every neighbour lands.
    pub const FULL: Self = Self(Some(Mask(Mask::ALL)));

    /// `n` of the neighbourhood land, the first `n` in its order: for a share known by its count only (a riser no press gets
    /// up, 0; the tests).
    pub fn landed(n: u8) -> Self {
        assert!(usize::from(n) <= jump::NEIGHBOURS, "{n} of {} neighbours", jump::NEIGHBOURS);
        Self(Some(Mask(((1u32 << n) - 1) as u16)))
    }

    /// [F1b] The share of the neighbours `mask` lands.
    pub fn of_mask(mask: Mask) -> Self {
        Self(Some(mask))
    }

    /// [F1b] Which neighbours land, None when not flown.
    pub fn mask(self) -> Option<Mask> {
        self.0
    }

    /// The neighbours that land, None when not flown.
    pub fn flown(self) -> Option<u8> {
        self.0.map(Mask::count)
    }

    /// [knife edge] How two flown presses of one link compare, the better the greater: the count it is priced by
    /// ([`Mask::priced`]: a knife edge's is 1), then every landing neighbour; None when not flown. A press with width across the
    /// way wins over a knife edge however many of the knife edge's leads land: the wider client move, not a cut.
    pub fn rank(self) -> Option<(u8, u8)> {
        self.0.map(|m| (m.priced(), m.count()))
    }

    /// owner-5's classes (rim-score): 0 under 0.2 (knife edge), 1 from 0.2 to under 0.6, 2 at 0.6 and over (robust); an unflown
    /// link in 2.
    pub fn class(self) -> usize {
        match self.flown() {
            Some(n) if f32::from(n) < 0.2 * jump::NEIGHBOURS as f32 => 0,
            Some(n) if f32::from(n) < 0.6 * jump::NEIGHBOURS as f32 => 1,
            _ => 2,
        }
    }

    /// The tries a press of this share fails for each that lands, reading the share as the chance a press within the motor's
    /// spread lands (each neighbour an equally likely press): `NEIGHBOURS / landed - 1`; a link none of whose neighbours lands
    /// (a riser no press gets up) `NEIGHBOURS`; an unflown one 0 (A385-FORMAT §4). [knife edge] `landed` is the priced count
    /// ([`Mask::priced`]): a knife edge, whose sides and turns all miss, is priced as the press alone (13 tries), so a route
    /// takes it only where nothing robust goes.
    pub fn failed_tries(self) -> f32 {
        match self.0.map(Mask::priced) {
            None => 0.0,
            Some(0) => jump::NEIGHBOURS as f32,
            Some(n) => jump::NEIGHBOURS as f32 / f32::from(n) - 1.0,
        }
    }

    /// In a built file's record: the count, [`u8::MAX`] when not flown (the mask is in the masks table, [`Self::mask_bits`]).
    pub(super) fn byte(self) -> u8 {
        self.flown().unwrap_or(u8::MAX)
    }

    /// From a built file's byte: None when it is neither a count of the neighbourhood nor not flown. A count reads as its
    /// first neighbours ([`Self::landed`]) until the masks table gives the bits ([`Self::with_bits`]).
    pub(super) fn from_byte(b: u8) -> Option<Self> {
        match b {
            u8::MAX => Some(Self::UNFLOWN),
            b if usize::from(b) <= jump::NEIGHBOURS => Some(Self::landed(b)),
            _ => None,
        }
    }

    /// [F1b] In a built file's masks table: the bits, 0 when not flown (no flown mask's bits are read back for one).
    pub(super) fn mask_bits(self) -> u16 {
        self.0.map_or(0, Mask::bits)
    }

    /// [F1b] This share (read from a record's count) with the masks table's `bits`: None when they disagree (another count,
    /// bits on an unflown share, a bit past the neighbourhood).
    pub(super) fn with_bits(self, bits: u16) -> Option<Self> {
        match self.flown() {
            None => (bits == 0).then_some(self),
            Some(n) => Mask::of_bits(bits).filter(|m| m.count() == n).map(Self::of_mask),
        }
    }

    /// [F1b] The take-off window of `press` aimed by `aim` with this share ([`TakeoffWindow`]); None when not flown or when the
    /// press itself (neighbour 0) does not land: no point of the window is proven.
    pub fn window(self, press: Takeoff, aim: Aim) -> Option<TakeoffWindow> {
        let m = self.mask().filter(|m| m.lands(0))?;
        // The lead row (neighbours 1-4: -0.2, -0.1, +0.1, +0.2 m of lead), the run of landing leads through the press's own.
        let leads = jump::NEIGHBOUR_LEADS_M;
        let earlier = (2..=3).take_while(|&i| m.lands(i + 1)).map(|i| leads[i]).fold(0.0f32, f32::max);
        let later = (0..=1).rev().take_while(|&i| m.lands(i + 1)).map(|i| leads[i]).fold(0.0f32, f32::min);
        let side = |i: usize| if m.lands(i) { jump::NEIGHBOUR_SIDE_M } else { 0.0 };
        let turn = |i: usize| if m.lands(i) { jump::NEIGHBOUR_TURN_RAD } else { 0.0 };
        let (lead_m, speed) = match press {
            Takeoff::Press(lead) => ((lead.metres() + later, lead.metres() + earlier), SpeedBand::Walk),
            Takeoff::Slow { lead, steps: 0 } => ((lead.metres() + later, lead.metres() + earlier), SpeedBand::Stand),
            Takeoff::Slow { lead, steps } => ((lead.metres() + later, lead.metres() + earlier), SpeedBand::SlowWalk { steps }),
            Takeoff::Sprint(lead) | Takeoff::SprintHeld(lead) => ((lead.metres() + later, lead.metres() + earlier), SpeedBand::Sprint),
            Takeoff::Climb => ((later, earlier), SpeedBand::Sprint),
            // A release's neighbour `lead` lets go that much earlier: its `at` less the lead.
            Takeoff::Release { at, .. } => ((at.metres() - earlier, at.metres() - later), SpeedBand::Walk),
            Takeoff::WalkOff | Takeoff::WalkOffCrouched => ((0.0, 0.0), SpeedBand::Walk),
        };
        Some(TakeoffWindow {
            lead_m,
            side_m: (side(5), side(6)),
            turn_rad: (turn(8), turn(7)),
            aim_side_m: aim.side_m(),
            aim_turn_rad: aim.turn_rad(),
            speed,
            fastest_kit: m.lands(jump::NEIGHBOURS - 1),
        })
    }
}

/// [F1b] The gait a press is made from ([`TakeoffWindow::speed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeedBand {
    /// At rest (a standing jump, [`Takeoff::Slow`] with no steps).
    Stand,
    /// The short jump this many steps into the walk-up ([`jump::Kind::Slow`]).
    SlowWalk { steps: u8 },
    /// At the walk cap (a walking press, a release).
    Walk,
    /// At a sprint (a sprint jump, a held sprint, a sprint climb).
    Sprint,
}

/// [F1b] Where a press of a flown link lands from (agreed with the motor's session, 2026-11-18): the neighbourhood's offsets whose
/// flights land on the link's own top ([`Share::window`]), as the motor's entry gate reads them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TakeoffWindow {
    /// The leads (m before the take-off floor's centre along the way; a release's: m past it, where the key goes) the window
    /// spans, (least, most): the run of landing lead neighbours through the press's own.
    pub lead_m: (f32, f32),
    /// How far the press point may lie to the left and to the right of the press's line (the aimed line), m: the
    /// neighbourhood's side offset where that side's flight lands, else 0.
    pub side_m: (f32, f32),
    /// How far the heading may turn counter-clockwise and clockwise of the press's heading, rad: the neighbourhood's turn where
    /// that turn's flight lands, else 0.
    pub turn_rad: (f32, f32),
    /// The press's aim off the link's line ([`Aim`]): its line's side, m to the way's right, and its heading's turn, rad.
    pub aim_side_m: f32,
    pub aim_turn_rad: f32,
    /// The press's gait.
    pub speed: SpeedBand,
    /// Whether the bots' fastest kit's flight lands too.
    pub fastest_kit: bool,
}

/// A link that is no neighbour link (an off-mesh connection): from a
/// floor to one 2 or more cells away, of an off-mesh kind
/// ([`LinkKind::is_off_mesh`]).
/// [R83] Where a press is aimed off its link's line (`R83-FORMAT.md`): the press point moved `side` steps to the way's right and
/// the heading turned `turn` steps (counter-clockwise seen from above), each a signed count of [`Aim::STEP`] from -7 to 7.
/// Byte 9 of the off-link record: the side in the low nibble, the turn in the high one (0: on the line, as every file before).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Aim {
    side: i8,
    turn: i8,
}

impl Aim {
    /// On the link's line.
    pub const STRAIGHT: Self = Self { side: 0, turn: 0 };
    /// One step of the side (m) and of the turn (rad).
    pub const STEP: f32 = 0.05;
    /// The most steps either way.
    pub const MAX: i8 = 7;

    /// The aim of `side` and `turn` steps; None out of -[`Self::MAX`]..=[`Self::MAX`].
    pub fn new(side: i8, turn: i8) -> Option<Self> {
        (side.abs() <= Self::MAX && turn.abs() <= Self::MAX).then_some(Self { side, turn })
    }

    /// The press point's move to the way's right, m.
    pub fn side_m(self) -> f32 {
        f32::from(self.side) * Self::STEP
    }

    /// The heading's turn, counter-clockwise, rad.
    pub fn turn_rad(self) -> f32 {
        f32::from(self.turn) * Self::STEP
    }

    pub fn is_straight(self) -> bool {
        self == Self::STRAIGHT
    }

    /// [R83] Whether a link of `kind` pressed with `press` may carry this aim: straight, or a jump's press (a rim jump's or a gap
    /// link's: a GapJump or a GapDrop pressed at a walk or a sprint, the only presses the aimed sweep flies). The built file's
    /// one rule: [`super::WalkGrid::read`] reads any other as no link, and the build checks it
    /// ([`super::WalkGrid::off_links_problem`]).
    pub fn fits(self, kind: super::LinkKind, press: Takeoff) -> bool {
        self.is_straight() || (matches!(kind, super::LinkKind::GapJump | super::LinkKind::GapDrop) && press.takes_aim())
    }

    /// The record's byte.
    pub fn byte(self) -> u8 {
        (self.side as u8 & 0x0F) | ((self.turn as u8 & 0x0F) << 4)
    }

    /// The aim of a record's byte; None for a nibble of -8 (no aim's).
    pub fn from_byte(byte: u8) -> Option<Self> {
        let nibble = |n: u8| ((n << 4) as i8) >> 4;
        Self::new(nibble(byte & 0x0F), nibble(byte >> 4))
    }
}

/// [retarget] One of the grid's 8 ways (`DIRS`): the line a jump link's press was flown along. The rim and the gap passes fly
/// every press along a grid way from the take-off and keep the link to the floor its flight rests on ([F1] the link's own
/// top), which can lie off that way (Vector Laboratory day_2: 4,327 of 15,045 pressed links 1 deg or more off it, 1,938 of them
/// 15-22.5 deg), so the line from the take-off to the landing is not the line the press was proven on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GridWay(u8);

impl GridWay {
    /// Every grid way, in `DIRS`'s order: for a caller outside the build (a motor's test) that needs a way of its own.
    pub const ALL: [Self; 8] = [Self(0), Self(1), Self(2), Self(3), Self(4), Self(5), Self(6), Self(7)];

    /// The way `DIRS[d]`.
    pub(crate) fn of_dir(d: usize) -> Self {
        assert!(d < DIRS.len(), "a grid way: {d}");
        Self(d as u8)
    }

    /// The way's unit vector on the ground (x, z).
    pub fn unit(self) -> (f32, f32) {
        let (di, dk) = DIRS[usize::from(self.0)];
        let len = ((di * di + dk * dk) as f32).sqrt();
        (di as f32 / len, dk as f32 / len)
    }

    /// A record's nibble: 0 for none (the link's own line, as every file before), else the way's index + 1.
    pub(crate) fn nibble(way: Option<Self>) -> u8 {
        way.map_or(0, |w| w.0 + 1)
    }

    /// The way of a record's nibble: Some(None) for 0, None for a nibble that is no way.
    pub(crate) fn from_nibble(nibble: u8) -> Option<Option<Self>> {
        match nibble {
            0 => Some(None),
            n if usize::from(n) <= DIRS.len() => Some(Some(Self(n - 1))),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OffLink {
    pub from: NodeId,
    pub to: NodeId,
    pub kind: LinkKind,
    /// How it leaves its take-off: pressed, or walked off.
    pub press: Takeoff,
    /// [A385] How robust its press is ([`Share::UNFLOWN`] for a link no pass has scored).
    pub share: Share,
    /// [A385] A sprint link's best walking press onto the same floor and its share, for a body the client refuses the sprint
    /// (A385-FORMAT §5); None for a walking link or where no walking press lands.
    pub walk: Option<(PressLead, Share)>,
    /// [R83] Where its press is aimed ([`Aim::STRAIGHT`] for every link but a rim jump made only off the line).
    pub aim: Aim,
    /// [retarget] The grid way its press was flown along ([`GridWay`]); None: along its own line, from the take-off to the
    /// landing (every link no grid way flew, and every file before). Read it through [`Self::press_way`].
    pub way: Option<GridWay>,
}

impl OffLink {
    /// [F1b] Where its press lands from ([`Share::window`]); None for a link not flown or whose own press does not land.
    pub fn window(&self) -> Option<TakeoffWindow> {
        self.share.window(self.press, self.aim)
    }

    /// [retarget] The line its press is flown along, a unit vector on the ground (x, z), given its take-off's and landing's
    /// positions: the grid way it was flown along ([`Self::way`]), else the line from the take-off to the landing. The press
    /// point and heading are on this line (`controller::jump::press_point`, with [`Self::aim`]), not on the take-off to the
    /// landing where the two differ.
    pub fn press_way(&self, from: Vec3, to: Vec3) -> (f32, f32) {
        self.way.map_or_else(
            || {
                let (dx, dz) = (to.x - from.x, to.z - from.z);
                let len = (dx * dx + dz * dz).sqrt().max(1e-6);
                (dx / len, dz / len)
            },
            GridWay::unit,
        )
    }
}

/// The short jump's root height `ahead` metres from the press (linear
/// between the clip's samples); `None` past the clip's end.
pub fn short_jump_rise(ahead: f32) -> Option<f32> {
    let end = SHORT_JUMP_AHEAD[SHORT_JUMP_AHEAD.len() - 1];
    if !(0.0..=end).contains(&ahead) {
        return None;
    }
    let i = SHORT_JUMP_AHEAD
        .partition_point(|&a| a <= ahead)
        .clamp(1, SHORT_JUMP_AHEAD.len() - 1);
    let (a0, a1) = (SHORT_JUMP_AHEAD[i - 1], SHORT_JUMP_AHEAD[i]);
    let t = ((ahead - a0) / (a1 - a0)).clamp(0.0, 1.0);
    Some(SHORT_JUMP_RISE[i - 1] + (SHORT_JUMP_RISE[i] - SHORT_JUMP_RISE[i - 1]) * t)
}

/// The cost of an off-mesh link over `across` metres on the ground that
/// falls `descent` metres: its length, the kind's penalty, the gap's
/// ([`GAP_PENALTY_PER_M`]) and, down, the drop's per metre.
pub(super) fn gap_cost(kind: LinkKind, length: f32, across: f32, descent: f32) -> f32 {
    let down = if kind == LinkKind::GapDrop {
        DROP_DESCENT_PENALTY * descent.max(0.0)
    } else {
        0.0
    };
    length + kind.penalty() + GAP_PENALTY_PER_M * across + down
}

impl WalkGrid {
    /// [retarget] The grid way from floor `a` to floor `b`, when `b`'s cell lies on one of the 8 ways from `a`'s (a walk-off
    /// link of the gap pass, walked along its way to its landing); None off every way, or in one cell.
    pub(super) fn grid_way_of(&self, a: NodeId, b: NodeId) -> Option<GridWay> {
        let (i, k) = self.cell_xz(self.cell_of[a as usize] as usize);
        let (ti, tk) = self.cell_xz(self.cell_of[b as usize] as usize);
        let (dx, dz) = (ti - i, tk - k);
        let on_way = (dx, dz) != (0, 0) && (dx == 0 || dz == 0 || dx.abs() == dz.abs());
        on_way.then(|| DIRS.iter().position(|&w| w == (dx.signum(), dz.signum())).map(GridWay::of_dir)).flatten()
    }

    /// The cell holding the ground point (`x`, `z`), if in the grid.
    fn cell_at(&self, x: f32, z: f32) -> Option<usize> {
        let i = ((x - self.x0) / self.cell).floor() as i32;
        let k = ((z - self.z0) / self.cell).floor() as i32;
        self.cell_index(i, k)
    }

    /// Whether solid lies within `r` of the ground point (`x`, `z`) (the
    /// cells overlapping that square) between heights `low` and `high`.
    pub(super) fn solid_within(&self, solids: &Solids, x: f32, z: f32, r: f32, low: f32, high: f32) -> bool {
        let lo_i = ((x - r - self.x0) / self.cell).floor() as i32;
        let hi_i = ((x + r - self.x0) / self.cell).floor() as i32;
        let lo_k = ((z - r - self.z0) / self.cell).floor() as i32;
        let hi_k = ((z + r - self.z0) / self.cell).floor() as i32;
        (lo_k..=hi_k).any(|k| {
            (lo_i..=hi_i).any(|i| {
                self.cell_index(i, k).is_some_and(|c| {
                    solids.spans[solids.start[c] as usize..solids.start[c + 1] as usize]
                        .iter()
                        .any(|&(lo, hi)| lo < high && hi > low)
                })
            })
        })
    }

    /// [2a] Where under a body centred at (`x`, `z`) a top holds it: its centre and 8 points at each of [`Body::hold_radius`]
    /// and half of it (a rail's 0.1 m top between the outer ones is under an inner one).
    fn hold_points(&self, x: f32, z: f32) -> impl Iterator<Item = (f32, f32)> + use<> {
        let r = self.body.hold_radius();
        let ring = (0..16).map(move |i| {
            let t = (i % 8) as f32 * std::f32::consts::FRAC_PI_4;
            let r = if i < 8 { r } else { 0.5 * r };
            (x + r * t.cos(), z + r * t.sin())
        });
        std::iter::once((x, z)).chain(ring)
    }

    /// [2a] The cells of [`Self::hold_points`] around (`x`, `z`), for the floors a held body is on.
    fn hold_cells(&self, x: f32, z: f32) -> impl Iterator<Item = usize> + '_ {
        self.hold_points(x, z).filter_map(|(px, pz)| self.cell_at(px, pz))
    }

    /// [2a] The highest ground top under [`Self::hold_points`] around (`x`, `z`) that feet going down from `high` to `low`
    /// pass (at least [`TOP_PASSED_M`] under `high`, not under `low`): a ray down the ground faces from there, where the
    /// point's cell has a piece of them in that band at all (the cells as a cheap first test: a ray's hit is on a piece of its
    /// cell, so the test leaves no hit out).
    fn ground_top_passed(&self, solids: &Solids, x: f32, z: f32, low: f32, high: f32) -> Option<f32> {
        self.ground_tops(solids, x, z, low, high).into_iter().flatten().max_by(f32::total_cmp)
    }

    /// [2a] Per point of [`Self::hold_points`] (the centre, the outer ring, the inner ring, each ring in turn round), the
    /// highest ground top under it at least [`TOP_PASSED_M`] under `high` and not under `low`.
    fn ground_tops(&self, solids: &Solids, x: f32, z: f32, low: f32, high: f32) -> [Option<f32>; 17] {
        let mut tops = [None; 17];
        let (Some(ground), top) = (solids.ground.as_ref(), high - TOP_PASSED_M) else { return tops };
        if top <= low {
            return tops;
        }
        for (slot, (px, pz)) in tops.iter_mut().zip(self.hold_points(x, z)) {
            let solid = self.cell_at(px, pz).is_some_and(|c| {
                solids.ground_spans[solids.ground_start[c] as usize..solids.ground_start[c + 1] as usize]
                    .iter()
                    .any(|&(lo, hi)| lo <= top && hi >= low - 1e-4)
            });
            if solid {
                *slot = ground.ray_cast(Vec3::new(px, top, pz), Vec3::new(0.0, -1.0, 0.0), top - low + 1e-4).map(|t| top - t);
            }
        }
        tops
    }

    /// The highest floor in `cell` between `low` and `high` (and up to 0.05 m over it: a top just over the feet).
    fn floor_between(&self, cell: usize, low: f32, high: f32) -> Option<u32> {
        (self.start[cell]..self.start[cell + 1])
            .filter(|&f| {
                let fy = self.height[f as usize];
                fy <= high + 0.05 && fy >= low - 1e-4
            })
            .max_by(|&p, &q| self.height[p as usize].total_cmp(&self.height[q as usize]))
    }

    /// What a body centred at (`x`, `z`) comes down on while its feet go from `high` to `low`: the highest floor in its cell
    /// in that range; with [`Body::fall_stops_on_solids`], a ground top it passes more than a step over that floor holds it:
    /// the highest floor in [`Self::hold_cells`] at most a step under that top (the body steps down off a crate's or a curb's
    /// edge onto the ground beside it, as off a slope's higher cell), or none ([`Down::Held`]).
    fn come_down(&self, solids: &Solids, (x, z): (f32, f32), low: f32, high: f32) -> Down {
        let centre = self.cell_at(x, z).and_then(|c| self.floor_between(c, low, high));
        let top = if self.body.fall_stops_on_solids { self.ground_top_passed(solids, x, z, low, high) } else { None };
        let step = self.body.step;
        match (top, centre) {
            (Some(top), centre) if centre.is_none_or(|f| self.height[f as usize] < top - step) => self
                .hold_cells(x, z)
                .filter_map(|c| self.floor_between(c, top - step, top))
                .max_by(|&p, &q| self.height[p as usize].total_cmp(&self.height[q as usize]))
                .map_or(Down::Held, Down::On),
            (_, Some(f)) => Down::On(f),
            (_, None) => Down::Air,
        }
    }

    /// [2a] The Drop links of `wide` whose landing a ground top holds the body over ([`Body::fall_stops_on_solids`]), within
    /// [`Body::hold_radius`] of the landing's centre, so the body comes down there or never leaves the take-off's level, not
    /// on the landing. As (take-off, direction, rank 0) for `cut_keeping_reach`:
    /// - a top over the landing by more than a step (off a lower one the body steps down onto the landing) and under the
    ///   take-off by more than a step (a step down the client walks) with no floor at it ([`Down::Held`]): a slab whose floors
    ///   the erosion took, where the body stays with no way on. A top with a floor is a ledge partway down: the body did go
    ///   down, walks on from there, and the link stays (`drop_check`'s rule, A313: asking for the landing itself made
    ///   fx-bench's drift worse);
    /// - tops at the take-off's level on opposite sides of the landing: a crack narrower than the body (School's one-cell pits
    ///   2.3-3.9 m under the road). One side only is the take-off's own edge, which the body walks off and comes down past
    ///   (the landing's centre is a cell or more from it, the capsule lands further out).
    pub(super) fn drops_under_solids(&self, wide: &Wide, solids: &Solids) -> Vec<(u32, usize, f32)> {
        let step = self.body.step;
        let mut failing = Vec::new();
        for a in 0..self.len() {
            for d in 0..DIRS.len() {
                let b = wide.links[a][d];
                if b == NONE || wide.kinds[a][d] != LinkKind::Drop {
                    continue;
                }
                let (ha, hb) = (self.height[a], self.height[b as usize]);
                if ha - hb <= step + SAME_TOP {
                    continue;
                }
                let p = self.position(b);
                let slab = ha - hb > 2.0 * step + SAME_TOP
                    && self.come_down(solids, (p.x, p.z), hb + step + SAME_TOP, ha - step + TOP_PASSED_M) == Down::Held;
                let crack = || {
                    let level = (ha - step).max(hb + step + SAME_TOP);
                    let tops = self.ground_tops(solids, p.x, p.z, level, ha + SAME_TOP + TOP_PASSED_M);
                    // The rings' points 4 apart are opposite.
                    (1..17).any(|i| {
                        let ring = (i - 1) / 8;
                        let opposite = 1 + ring * 8 + ((i - 1) % 8 + 4) % 8;
                        tops[i].is_some() && tops[opposite].is_some()
                    })
                };
                if slab || crack() {
                    failing.push((a as u32, d, 0.0));
                }
            }
        }
        failing
    }

    /// Whether a face stands across the body's front edge at `front`
    /// (its centre; `u` the way it moves), between [`AIR_FEET_M`] and
    /// [`AIR_HEAD_M`] over its feet at `y`: the stand-in's rays ahead
    /// (`air_move`), taken across the body's width so a gap narrower than
    /// the body holds it.
    fn face_ahead(&self, solids: &Solids, front: (f32, f32), u: (f32, f32), y: f32) -> bool {
        let r = self.body.radius;
        let across = (-u.1, u.0);
        let steps = (2.0 * r / (0.5 * self.cell)).ceil() as i32;
        (0..=steps).any(|i| {
            let o = -r + 2.0 * r * i as f32 / steps as f32;
            self.solid_within(solids, front.0 + across.0 * o, front.1 + across.1 * o, 0.0, y + AIR_FEET_M, y + AIR_HEAD_M)
        })
    }

    /// Where a short jump from floor `a` along direction `d`, pressed
    /// `lead` metres before `a`'s centre, comes down: the floor and how far
    /// from `a`'s centre (module documentation). As the bench's stand-in
    /// flies it (`air_move`): the body goes to the clip's root each sample
    /// unless a face across its width is in the way, and then stays where
    /// it is while the clip lifts it, to go on once it is over the face.
    /// After the clip it falls on ([`Flight::Over`], [`Self::fall_on`]).
    ///
    /// [A364 P6] With [`crate::Body::jump_air_steps`] and the walk's `speed` at the press: the body travels the clip's way
    /// scaled by [`short_jump_carry`] of that speed, and the flight ends at the game's last air step (frame 22.5) and falls
    /// from there.
    fn fly(&self, a: usize, d: usize, lead: f32, speed: Option<f32>, solids: &Solids) -> Option<(Flight, Over)> {
        let from = self.position(a as NodeId);
        let h = self.height[a];
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let ds = 0.5 * self.cell;
        // [A364 P6] With `jump_air_steps` the flight ends at the game's last air step, not at the clip's end, and with the
        // press's speed the body travels the clip's way scaled by [`short_jump_carry`] (the rise at a point is the clip's
        // at that point unscaled).
        let carry = speed.filter(|_| self.body.jump_air_steps).map_or(1.0, short_jump_carry);
        let rise_at = |ahead: f32| short_jump_rise(ahead / carry).unwrap_or(0.0);
        let past_apex = |ahead: f32| ahead / carry >= APEX_AHEAD_M;
        let clip_end = carry
            * if self.body.jump_air_steps {
                air_end(&SHORT_JUMP_AHEAD, &SHORT_JUMP_RISE, TAKEOFF_FRAME).0
            } else {
                SHORT_JUMP_AHEAD[SHORT_JUMP_AHEAD.len() - 1]
            };
        // The game starts the clip at its frame CUT_FRAMES (`jump-takeoff-1.json`): the travel from the press is the root's
        // way from there.
        let cut = carry * root_at(&SHORT_JUMP_AHEAD, &SHORT_JUMP_RISE, CUT_FRAMES).0;
        let end = clip_end - lead - cut;
        let at = |s: f32| (from.x + ux * s, from.z + uz * s);
        // What the body at `s` comes down on between `y` and `top`.
        let landing = |s: f32, y: f32, top: f32| self.come_down(solids, at(s), y, top);
        let mut last = h;
        // Where the body is along the way (held behind the root by faces).
        let mut body = 0.0f32;
        let (mut was_held, mut over) = (false, Over::Clear);
        let mut x = ds;
        loop {
            if x > end {
                // After the clip: on at `after` while it falls, from the
                // clip's last downward speed (J0 g2b). [A364 P6] With
                // `jump_air_steps`, from the air phase's end.
                if self.body.jump_air_steps {
                    let (_, up, down) = air_end(&SHORT_JUMP_AHEAD, &SHORT_JUMP_RISE, TAKEOFF_FRAME);
                    return Some((Flight::Over { body, y: h + up, last, down }, over));
                }
                let n = SHORT_JUMP_RISE.len();
                let down = (SHORT_JUMP_RISE[n - 2] - SHORT_JUMP_RISE[n - 1]) * CLIP_FPS / 2.0;
                return Some((Flight::Over { body, y: h, last, down }, over));
            }
            let ahead = x + lead + cut;
            let y = h + rise_at(ahead);
            // Coming down onto a floor at the root: landed (before the
            // faces: its own top is under the feet), only while no face
            // holds the body back: the root runs on past a wall the body
            // stands at (a wall thinner than a cell is no landing beyond).
            if past_apex(ahead) && body + ds + 1e-3 >= x {
                match landing(x, y, last) {
                    Down::On(f) => return Some((Flight::Landed(f, x, 0.0), over)),
                    Down::Held => return None,
                    Down::Air => {}
                }
            }
            // To the root, unless a face anywhere across the body's width
            // is in the way.
            let mut s = body + ds;
            let held = loop {
                if s > x + 1e-4 {
                    break false;
                }
                if self.face_ahead(solids, at(s + self.body.radius), (ux, uz), y) {
                    break true;
                }
                s += ds;
            };
            if !held {
                if was_held {
                    over = Over::Vaulted;
                }
                body = x;
            } else {
                // Held, coming down where it is.
                match if past_apex(ahead) { landing(body, y, last) } else { Down::Air } {
                    Down::On(f) => return Some((Flight::Landed(f, body, 0.0), Over::Clear)),
                    Down::Held => return None,
                    Down::Air => was_held = true,
                }
            }
            last = y;
            x += ds;
        }
    }

    /// A body in the air `body` metres along `d` from floor `a`'s centre,
    /// its feet at `y` and falling at `down` m/s, going on at `speed`: the
    /// first floor it comes down to (no higher than `last`, the feet's
    /// height a sample before), where along, and the speed it comes down
    /// at. Held by a face ahead, it falls where it is. `None` past the
    /// harmless drop under `top` (the take-off's height).
    #[allow(clippy::too_many_arguments)]
    fn fall_on(
        &self,
        a: usize,
        d: usize,
        body: f32,
        y: f32,
        down: f32,
        speed: f32,
        top: f32,
        last: f32,
        solids: &Solids,
    ) -> Option<(u32, f32, f32)> {
        let from = self.position(a as NodeId);
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let ds = 0.5 * self.cell;
        let at = |s: f32| (from.x + ux * s, from.z + uz * s);
        let bottom = top - self.body.max_drop;
        let (mut x, mut last, mut t) = (body, last, 0.0f32);
        loop {
            // Where it is: a floor it is coming down onto.
            let fy = y - down * t - 0.5 * GRAVITY * t * t;
            match self.come_down(solids, at(x), fy.max(bottom), last) {
                Down::On(f) => {
                    let fall = (last.max(y) - self.height[f as usize]).max(0.0);
                    return Some((f, x, (down * down + 2.0 * GRAVITY * fall).sqrt()));
                }
                Down::Held => return None,
                Down::Air => {}
            }
            if fy < bottom {
                return None;
            }
            // Held by a face ahead: straight down where it is.
            if speed <= 0.0 || self.face_ahead(solids, at(x + self.body.radius), (ux, uz), fy) {
                let Down::On(f) = self.come_down(solids, at(x), bottom, fy) else {
                    return None;
                };
                let fall = (y - self.height[f as usize]).max(0.0);
                return Some((f, x, (down * down + 2.0 * GRAVITY * fall).sqrt()));
            }
            last = fy;
            t += ds / speed;
            x += ds;
        }
    }

    /// Where a [`Flight`] from floor `a` along `d` comes down when the body
    /// goes on at `after` m/s after the clip: the floor, where along, the
    /// speed it comes down at.
    fn land(&self, a: usize, d: usize, flight: Flight, after: f32, solids: &Solids) -> Option<(u32, f32, f32)> {
        match flight {
            Flight::Landed(f, at, speed) => Some((f, at, speed)),
            Flight::Over { body, y, last, down } => self.fall_on(a, d, body, y, down, after, self.height[a], last, solids),
        }
    }

    /// How far along `d` from floor `a`'s centre the surface of `a`'s
    /// height goes on under a body's centre (past the floors erosion took
    /// from the edge), up to 2 m.
    fn edge_ahead(&self, a: usize, d: usize, solids: &Solids) -> f32 {
        let from = self.position(a as NodeId);
        let h = self.height[a];
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let ds = 0.5 * self.cell;
        let surface_under = |s: f32| {
            self.cell_at(from.x + ux * s, from.z + uz * s).is_some_and(|c| {
                solids.spans[solids.start[c] as usize..solids.start[c + 1] as usize]
                    .iter()
                    .any(|&(_, hi)| (hi - h).abs() <= 0.06)
            })
        };
        let mut edge = 0.0f32;
        while edge < 2.0 && surface_under(edge + ds) {
            edge += ds;
        }
        edge
    }

    /// One flight of a jump `clip` whose root starts `start` metres along
    /// `d` from floor `a`'s centre, the body `pre` along when the clip's
    /// jump event lifts it and `sunk` under `a`'s height (fallen off the
    /// edge before it: the rise is then over the fallen height, J0 g2b and
    /// the owner's 5dbc6cee): held by faces as [`Self::fly`] holds it.
    #[allow(clippy::too_many_arguments)]
    fn fly_clip(
        &self,
        a: usize,
        d: usize,
        clip: &Clip,
        start: f32,
        pre: f32,
        sunk: f32,
        solids: &Solids,
    ) -> Option<(Flight, Over)> {
        let from = self.position(a as NodeId);
        let h = self.height[a] - sunk;
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let ds = 0.5 * self.cell;
        let at = |s: f32| (from.x + ux * s, from.z + uz * s);
        let apex = clip.ahead[(0..13).max_by(|&i, &j| clip.rise[i].total_cmp(&clip.rise[j])).unwrap_or(0)];
        let landing = |s: f32, y: f32, top: f32| self.come_down(solids, at(s), y, top);
        // [A364 P6] With `jump_air_steps` the flight ends at the game's last air step.
        let air = self.body.jump_air_steps.then(|| air_end(clip.ahead, clip.rise, clip.takeoff));
        let end = start + air.map_or(clip.ahead[12], |(on, _, _)| on);
        let mut last = h;
        let mut body = pre;
        let (mut was_held, mut over) = (false, Over::Clear);
        let mut x = start + clip.leaves;
        loop {
            if x > end {
                return Some(match air {
                    Some((_, up, down)) => (Flight::Over { body, y: h + up, last, down }, over),
                    None => (Flight::Over { body, y: h, last, down: clip.end_fall_ms() }, over),
                });
            }
            let ahead = x - start;
            let y = h + clip.rise_at(ahead).unwrap_or(0.0);
            let fall = |f: u32| ((last.max(y) - self.height[f as usize]).max(0.0) * 2.0 * GRAVITY).sqrt();
            // Coming down at the root onto a floor (a riser's top under the
            // feet), only while no face holds the body back: the sprint
            // clip's root runs far past a wall the body stands at.
            if ahead >= apex && body + ds + 1e-3 >= x {
                match landing(x, y, last) {
                    Down::On(f) => return Some((Flight::Landed(f, x, fall(f)), over)),
                    Down::Held => return None,
                    Down::Air => {}
                }
            }
            let mut s = body + ds;
            let held = loop {
                if s > x + 1e-4 {
                    break false;
                }
                if self.face_ahead(solids, at(s + self.body.radius), (ux, uz), y) {
                    break true;
                }
                s += ds;
            };
            if !held {
                if was_held {
                    over = Over::Vaulted;
                }
                body = x;
            } else {
                match if ahead >= apex { landing(body, y, last) } else { Down::Air } {
                    Down::On(f) => return Some((Flight::Landed(f, body, fall(f)), Over::Clear)),
                    Down::Held => return None,
                    Down::Air => was_held = true,
                }
            }
            last = y;
            x += ds;
        }
    }

    /// Where a sprint jump from floor `a` along `d`, pressed `lead` metres
    /// before `a`'s centre, comes down, when it is one level for every
    /// prepare of [`SPRINT_PREPARE_M`], both legs and both speeds after the
    /// clip ([`SPRINT_JUMP_AFTER_CLIP_MS`]), and no landing hurts
    /// ([`FALL_HURTS_MS`]). Between the press and the jump event the body
    /// walks at the walk cap while the root runs ahead (FINDINGS §3.2); past
    /// the edge (`edge` along) it falls meanwhile.
    /// [A293] With [`crate::Body::gap_no_vaults`], a flight that vaults down ([`Self::vaults_down`]) is
    /// [`SprintLanding::VaultsDown`].
    fn sprint_landing(&self, a: usize, d: usize, lead: f32, edge: f32, solids: &Solids) -> SprintLanding {
        let sample_s = 2.0 / (CLIP_FPS * SPRINT_CLIP_RATE);
        let mut level: Option<(u32, f32)> = None;
        for prepare in SPRINT_PREPARE_M {
            let to_leave = sprint_press_to_leave_s(prepare);
            // Where the stock clip's frame 0 would be: the game starts it at CUT_FRAMES, its root that far on.
            let start = -lead + prepare - root_at(&SPRINT_JUMP_AHEAD, &SPRINT_JUMP_RISE[0], CUT_FRAMES).0;
            let pre = self.walk_until_face(a, d, -lead, (-lead + WALK_CAP_MS * to_leave).min(start + SPRINT_LEAVES_M), solids);
            let sunk = if pre > edge {
                let air = to_leave - (edge + lead).max(0.0) / WALK_CAP_MS;
                0.5 * GRAVITY * air * air
            } else {
                0.0
            };
            if sunk > self.body.step {
                return SprintLanding::Misses;
            }
            for rise in &SPRINT_JUMP_RISE {
                let clip = Clip { ahead: &SPRINT_JUMP_AHEAD, rise, leaves: SPRINT_LEAVES_M, sample_s, takeoff: SPRINT_TAKEOFF_FRAME };
                let Some((flight, over)) = self.fly_clip(a, d, &clip, start, pre, sunk, solids) else {
                    return SprintLanding::Misses;
                };
                for after in SPRINT_JUMP_AFTER_CLIP_MS {
                    let Some((to, along, speed)) = self.land(a, d, flight, after, solids) else {
                        return SprintLanding::Misses;
                    };
                    if self.vaults_down(a, to, over) {
                        return SprintLanding::VaultsDown;
                    }
                    // Across the gap, unhurt.
                    if along <= edge || speed >= FALL_HURTS_MS {
                        return SprintLanding::Misses;
                    }
                    let y = self.height[to as usize];
                    match level {
                        None => level = Some((to, y)),
                        Some((_, l)) if (y - l).abs() <= SAME_TOP => {}
                        Some(_) => return SprintLanding::Misses,
                    }
                }
            }
        }
        level.map_or(SprintLanding::Misses, |(to, _)| SprintLanding::Lands(to))
    }

    /// How far a body walking along `d` from `from` towards `to` metres
    /// (along from floor `a`'s centre, on its height) gets before a face
    /// holds it.
    fn walk_until_face(&self, a: usize, d: usize, from: f32, to: f32, solids: &Solids) -> f32 {
        let p = self.position(a as NodeId);
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let ds = 0.5 * self.cell;
        let mut s = from;
        while s + ds <= to {
            let f = s + ds + self.body.radius;
            if self.face_ahead(solids, (p.x + ux * f, p.z + uz * f), (ux, uz), self.height[a]) {
                return s;
            }
            s += ds;
        }
        to.max(from)
    }

    /// Whether [`SPRINT_RUN_UP_M`] of floor runs to `press` from behind or
    /// beside its way `d` (a run that turns onto the line at most square to
    /// it): walked over walk links on its level, never ahead of the press.
    fn sprint_run_up(&self, wide: &Wide, press: usize, d: usize) -> bool {
        let p = self.position(press as NodeId);
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        // Straight back first (most run-ups).
        let back = d ^ 1;
        let step = self.cell * len;
        let (mut f, mut run) = (press, 0.0f32);
        while run + 1e-3 < SPRINT_RUN_UP_M {
            let b = wide.links[f][back];
            if b == NONE || wide.kinds[f][back] != LinkKind::Walk || (self.height[b as usize] - p.y).abs() > self.body.step {
                break;
            }
            run += step;
            f = b as usize;
        }
        if run + 1e-3 >= SPRINT_RUN_UP_M {
            return true;
        }
        let mut dist: Vec<(usize, f32)> = vec![(press, 0.0)];
        let mut open: Vec<(usize, f32)> = vec![(press, 0.0)];
        while let Some(i) = (0..open.len()).min_by(|&i, &j| open[i].1.total_cmp(&open[j].1)) {
            let (f, at) = open.swap_remove(i);
            if at + 1e-3 >= SPRINT_RUN_UP_M {
                return true;
            }
            for e in 0..8 {
                let b = wide.links[f][e];
                if b == NONE || wide.kinds[f][e] != LinkKind::Walk {
                    continue;
                }
                let b = b as usize;
                let q = self.position(b as NodeId);
                if (q.y - p.y).abs() > self.body.step || (q.x - p.x) * ux + (q.z - p.z) * uz > 0.25 * self.cell {
                    continue;
                }
                let (ei, ek) = DIRS[e];
                let next = at + self.cell * ((ei * ei + ek * ek) as f32).sqrt();
                match dist.iter_mut().find(|(g, _)| *g == b) {
                    Some((_, old)) if *old <= next => {}
                    Some((_, old)) => {
                        *old = next;
                        open.push((b, next));
                    }
                    None => {
                        dist.push((b, next));
                        open.push((b, next));
                    }
                }
            }
        }
        false
    }

    /// The sprint gap links from floor `a` along `d`, where the walking
    /// jumps and the walk-off made none: for each window of presses
    /// [`SPRINT_PRESS_STEP_M`] apart, from `a`'s centre back over the floor
    /// walked to behind it (`behind` metres) up to [`SPRINT_PRESS_MAX_M`],
    /// that all come down on one level two or more cells on
    /// ([`Self::sprint_landing`]), at least [`GAP_PRESS_SPREAD_M`] either
    /// side of its middle, with a run-up to the middle's floor
    /// ([`Self::sprint_run_up`]), a link pressed there.
    #[allow(clippy::too_many_arguments)]
    fn sprint_gap_link(
        &self,
        wide: &Wide,
        a: usize,
        d: usize,
        behind: f32,
        solids: &Solids,
        stats: &mut GapStats,
        out: &mut Vec<OffLink>,
    ) {
        let h = self.height[a];
        let (i, k) = self.cell_xz(self.cell_of[a] as usize);
        let (di, dk) = DIRS[d];
        let step = self.cell * ((di * di + dk * dk) as f32).sqrt();
        let edge = self.edge_ahead(a, d, solids);
        // A deep gap: nothing to come down on within the harmless drop for
        // [`SPRINT_GAP_MIN_M`] past the edge (else the body drops in and
        // walks on), and a floor in reach past that.
        let from = self.position(a as NodeId);
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let (low, high) = (h - self.body.max_drop, h + self.body.max_jump.min(MARGINAL_JUMP_M));
        let floors_at = |x: f32| {
            self.cell_at(from.x + ux * x, from.z + uz * x).map(|c| {
                (self.start[c]..self.start[c + 1])
                    .map(|f| self.height[f as usize])
                    .filter(|y| (low..=high).contains(y))
            })
        };
        // The landing's level runs on along the way as far as the prepare
        // spreads the landings ([`SPRINT_LANDING_RUN_M`]).
        let ds = 0.5 * self.cell;
        let mut runs: Vec<(f32, f32, f32)> = Vec::new();
        let mut x = edge;
        let in_reach = loop {
            x += ds;
            if x > edge + SPRINT_REACH_M {
                break false;
            }
            let Some(ys) = floors_at(x + self.body.radius) else {
                break false;
            };
            let mut any = false;
            for y in ys {
                any = true;
                // Walked on from the cell before (a ramp's floor too).
                match runs.iter_mut().find(|(l, _, last)| (y - *l).abs() <= self.body.step && *last + ds + 1e-3 >= x) {
                    Some((l, _, last)) => (*l, *last) = (y, x),
                    None => runs.push((y, x, x)),
                }
            }
            if any && x <= edge + SPRINT_GAP_MIN_M {
                break false;
            }
            if runs.iter().any(|&(_, first, last)| last - first >= SPRINT_LANDING_RUN_M) {
                break true;
            }
        };
        if !in_reach {
            stats.no_landing += 1;
            return;
        }
        // A run-up to any press behind `a` runs on to `a` (behind or beside
        // it all the way): none to `a`, none to a press.
        if !self.sprint_run_up(wide, a, d) {
            stats.no_run_up += 1;
            return;
        }
        let presses = (SPRINT_PRESS_MAX_M.min(behind) / SPRINT_PRESS_STEP_M + 1e-3).floor() as usize + 1;
        let half = (GAP_PRESS_SPREAD_M / SPRINT_PRESS_STEP_M).round() as usize;
        // A press that vaults down ([`SprintLanding::VaultsDown`]) ends this way's sprint links (as for the walking presses,
        // [`Self::walking_gap_link`]).
        let at = |p: usize| match self.sprint_landing(a, d, p as f32 * SPRINT_PRESS_STEP_M, edge, solids) {
            SprintLanding::Lands(to) => {
                let (ti, tk) = self.cell_xz(self.cell_of[to as usize] as usize);
                Ok(((ti - i).abs().max((tk - k).abs()) >= 2).then_some(to))
            }
            SprintLanding::Misses => Ok(None),
            SprintLanding::VaultsDown => Err(Edge::VaultsDown),
        };
        // Every window of `2 half + 1` presses holds a press of this stride:
        // those first, the rest only next to one that lands.
        let stride = 2 * half + 1;
        let mut landing: Vec<Option<u32>> = vec![None; presses];
        let mut looked = vec![false; presses];
        for p in (0..presses).step_by(stride) {
            let Ok(to) = at(p) else {
                stats.no_landing += 1;
                return;
            };
            landing[p] = to;
            looked[p] = true;
        }
        for p in (0..presses).step_by(stride) {
            if landing[p].is_some() {
                for q in p.saturating_sub(2 * half)..(p + 2 * half + 1).min(presses) {
                    if !looked[q] {
                        let Ok(to) = at(q) else {
                            stats.no_landing += 1;
                            return;
                        };
                        landing[q] = to;
                        looked[q] = true;
                    }
                }
            }
        }
        let mut p = 0;
        while p < presses {
            let Some(first) = landing[p] else {
                p += 1;
                continue;
            };
            let level = self.height[first as usize];
            let mut q = p;
            while q + 1 < presses && landing[q + 1].is_some_and(|t| (self.height[t as usize] - level).abs() <= SAME_TOP) {
                q += 1;
            }
            if q - p >= 2 * half {
                let mid = (p + q) / 2;
                let lead = mid as f32 * SPRINT_PRESS_STEP_M;
                let to = landing[mid].expect("in the window");
                let to_y = self.height[to as usize];
                // The press's floor: walked back from `a` along the way.
                let mut press = a;
                for _ in 0..(lead / step + 1e-3).floor() as usize {
                    match wide.links[press][d ^ 1] {
                        NONE => break,
                        b => press = b as usize,
                    }
                }
                if to_y - h > self.body.max_jump.min(MARGINAL_JUMP_M) {
                    stats.too_high += 1;
                } else if !self.sprint_run_up(wide, press, d) {
                    stats.no_run_up += 1;
                } else if self.ceiling[to as usize] - to_y >= self.body.stand_height && Self::lands(wide, to as usize, d) {
                    out.push(OffLink {
                        from: a as NodeId,
                        to,
                        kind: if to_y - h > -self.body.step { LinkKind::GapJump } else { LinkKind::GapDrop },
                        press: Takeoff::Sprint(PressLead::from_metres(lead)),
                        share: Share::UNFLOWN,
                        walk: None,
                        aim: Aim::STRAIGHT,
                        way: None,
                    });
                    stats.made += 1;
                    stats.sprint += 1;
                } else {
                    stats.no_room += 1;
                }
            } else {
                stats.narrow_window += 1;
            }
            p = q + 1;
        }
    }

    /// Where a body walking off floor `a`'s edge along `d` comes down, when
    /// it is the same level at every speed of [`WALK_OFF_SPEEDS`]: from the
    /// cell's edge it keeps its speed and falls, held by faces as [`Self::fly`]
    /// holds a jump. `None` past the harmless drop or with no common level.
    fn walk_off_landing(&self, a: usize, d: usize, solids: &Solids) -> Option<u32> {
        let mut level: Option<(u32, f32)> = None;
        for speed in WALK_OFF_SPEEDS {
            let to = self.walk_off(a, d, speed, solids)?;
            let y = self.height[to as usize];
            match level {
                None => level = Some((to, y)),
                Some((_, l)) if (y - l).abs() <= SAME_TOP => {}
                Some(_) => return None,
            }
            if speed == WALK_OFF_SPEEDS[1] {
                level = Some((to, y));
            }
        }
        level.map(|(to, _)| to)
    }

    /// How far from `a`'s centre in direction `d` a body walks on `a`'s height before it falls ([`Self::walk_off`]): while a
    /// surface of that height is under its centre (past the floors erosion took from the edge), up to 2 m.
    fn walk_off_edge(&self, a: usize, d: usize, solids: &Solids) -> f32 {
        let from = self.position(a as NodeId);
        let h = self.height[a];
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let ds = 0.5 * self.cell;
        let surface_under = |s: f32| {
            let (px, pz) = (from.x + ux * s, from.z + uz * s);
            self.cell_at(px, pz).is_some_and(|c| {
                solids.spans[solids.start[c] as usize..solids.start[c + 1] as usize]
                    .iter()
                    .any(|&(_, hi)| (hi - h).abs() <= 0.06)
            })
        };
        let mut edge = 0.0f32;
        while edge < 2.0 && surface_under(edge + ds) {
            edge += ds;
        }
        edge
    }

    /// [A238] The floor a body comes down on when it slips off `a`'s edge in direction `d` slower than any walk-off is flown for
    /// (`Body::slip_landings`): it goes over where a walk-off does ([`Self::walk_off_edge`], half a cell on) or where the
    /// capsule stops being held by the edge ([`WALK_OFF_REACH_M`] past the floor's centre), whichever is further, and falls about
    /// straight down, onto the highest floor lower than a step and within the harmless drop whose cell overlaps the square of the
    /// body's radius and half a cell around that point, and whose free space reaches above the take-off ([`Self::open_to`]): the bots'
    /// reckoning's slip (`body::under_edge` from `body::SUPPORT_M` under `kin.walk_off_landing = by_speed`).
    ///
    /// [A247] A floor with a slab, a plate or the take-off's own overhang between it and the edge is not one a falling capsule
    /// comes down on (the client sweeps the capsule straight down, `step_down_sweep_test_impl` 0x7EA80). Taking the highest floor
    /// of the square alone put Vector Laboratory's slips on the floors under the 20.6 walkway and under the 17.78 plate over the
    /// 16.21 pillar top, none of which a body falling past the edge meets.
    fn slip_landing(&self, a: usize, d: usize, solids: &Solids) -> Option<u32> {
        let from = self.position(a as NodeId);
        let h = self.height[a];
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let ds = 0.5 * self.cell;
        let s = (self.walk_off_edge(a, d, solids) + ds).max(WALK_OFF_REACH_M);
        let (px, pz) = (from.x + ux * s, from.z + uz * s);
        let r = self.body.radius + ds;
        self.floors_in([px - r, pz - r, px + r, pz + r])
            .filter(|&f| {
                let fy = self.height[f as usize];
                fy < h - self.body.step && fy >= h - self.body.max_drop && self.open_to(f, h)
            })
            .max_by(|&p, &q| self.height[p as usize].total_cmp(&self.height[q as usize]))
    }

    /// [A238] `Body::slip_landings`: each walk-off gap drop's take-off and the floor a slip off it comes down on
    /// ([`Self::slip_landing`]) where that is not the walk-off's own landing level, by take-off: the reach's floods take them
    /// (`Wide::slips`), no link does.
    pub(super) fn slip_landings(&self, wide: &Wide, solids: &Solids) -> Vec<(u32, u32)> {
        let mut slips: Vec<(u32, u32)> = wide
            .off
            .iter()
            .filter(|l| l.press == Takeoff::WalkOff)
            .filter_map(|l| {
                let (fi, fk) = self.cell_xz(self.cell_of[l.from as usize] as usize);
                let (ti, tk) = self.cell_xz(self.cell_of[l.to as usize] as usize);
                let d = DIRS.iter().position(|&dir| dir == ((ti - fi).signum(), (tk - fk).signum()))?;
                let s = self.slip_landing(l.from as usize, d, solids)?;
                ((self.height[s as usize] - self.height[l.to as usize]).abs() > SAME_TOP).then_some((l.from, s))
            })
            .collect();
        slips.sort_unstable();
        slips.dedup();
        slips
    }

    /// One walk-off at `speed`: the body leaves `a`'s cell at its edge on
    /// `a`'s height and falls; the first floor it comes down to.
    pub(super) fn walk_off(&self, a: usize, d: usize, speed: f32, solids: &Solids) -> Option<u32> {
        let from = self.position(a as NodeId);
        let h = self.height[a];
        let (di, dk) = DIRS[d];
        let len = ((di * di + dk * dk) as f32).sqrt();
        let (ux, uz) = (di as f32 / len, dk as f32 / len);
        let ds = 0.5 * self.cell;
        let at = |s: f32| (from.x + ux * s, from.z + uz * s);
        let edge = self.walk_off_edge(a, d, solids);
        let mut last = h;
        let mut x = edge + ds;
        loop {
            let t = (x - edge) / speed;
            let y = h - 0.5 * GRAVITY * t * t;
            if y < h - self.body.max_drop {
                return None;
            }
            // Coming down onto a floor at `x` (before the faces: its own
            // top is under the feet).
            let (px, pz) = at(x);
            self.cell_at(px, pz)?;
            match self.come_down(solids, (px, pz), y, last) {
                Down::On(f) => return Some(f),
                Down::Held => return None,
                Down::Air => {}
            }
            // Held by a face ahead: it falls where it is.
            if self.face_ahead(solids, at(x + self.body.radius), (ux, uz), y) {
                let (px, pz) = at(x - ds);
                self.cell_at(px, pz)?;
                return match self.come_down(solids, (px, pz), h - self.body.max_drop, y) {
                    Down::On(f) => Some(f),
                    Down::Held | Down::Air => None,
                };
            }
            last = y;
            x += ds;
        }
    }

    /// [A293] With [`crate::Body::gap_no_vaults`]: whether a flight from `a` that went over a face that held the body
    /// ([`Over::Vaulted`]) comes down on `to` more than a step lower: a jump down over a rail or a parapet, which the client
    /// does not make. A vault onto a top, or a landing beyond a face no more than a step lower, is kept.
    fn vaults_down(&self, a: usize, to: u32, over: Over) -> bool {
        self.body.gap_no_vaults && over == Over::Vaulted && self.height[to as usize] < self.height[a] - self.body.step
    }

    /// The gap links from floor `a` along `d` (module documentation): for
    /// each window of presses [`GAP_PRESS_STEP_M`] apart from
    /// [`GAP_PRESS_MIN_M`] to [`GAP_PRESS_MAX_M`] before `a`'s centre that
    /// all come down on one level two or more cells on, at least
    /// [`GAP_PRESS_SPREAD_M`] either side of its middle, a link pressed at
    /// that middle.
    fn gap_link(&self, wide: &Wide, a: usize, d: usize, solids: &Solids, stats: &mut GapStats, out: &mut Vec<OffLink>) {
        stats.tried += 1;
        let h = self.height[a];
        let (i, k) = self.cell_xz(self.cell_of[a] as usize);
        let (di, dk) = DIRS[d];
        // A floor within a step in the next cell: no gap (a walk cut on a
        // slope, or a floor eroded at a wall).
        let Some(next) = self.cell_index(i + di, k + dk) else {
            return;
        };
        if (self.start[next]..self.start[next + 1])
            .any(|b| (self.height[b as usize] - h).abs() <= self.body.step)
        {
            stats.no_gap += 1;
            return;
        }
        let behind = self.behind(wide, a, d);
        // The walking ways first; a sprint jump only where they make none and found no face to vault down over.
        let before = out.len();
        let edge = self.walking_gap_link(wide, a, d, behind, solids, stats, out);
        if out.len() == before && edge == Edge::Open {
            self.sprint_gap_link(wide, a, d, behind, solids, stats, out);
        }
    }

    /// The floor walked to behind `a` against `d`, m, for the run-up (each press needs its distance and [`GAP_RUN_UP_M`] more),
    /// up to the longest run-up a press needs.
    pub(super) fn behind(&self, wide: &Wide, a: usize, d: usize) -> f32 {
        let (di, dk) = DIRS[d];
        let back = d ^ 1;
        let step = self.cell * ((di * di + dk * dk) as f32).sqrt();
        let mut behind = 0.0f32;
        let mut f = a;
        while behind < SPRINT_PRESS_MAX_M.max(GAP_PRESS_MAX_M + GAP_RUN_UP_M) {
            let b = wide.links[f][back];
            if b == NONE || wide.kinds[f][back] != LinkKind::Walk {
                break;
            }
            behind += step;
            f = b as usize;
        }
        behind
    }

    /// The walk-off from floor `a` along `d` ([`Self::walk_off_landing`]) as a gap link, with `behind` metres of floor behind
    /// it: two or more cells on, more than a step down, standing room, a landing to walk on.
    pub(super) fn walk_off_link(&self, wide: &Wide, a: usize, d: usize, behind: f32, solids: &Solids) -> Option<OffLink> {
        let h = self.height[a];
        let (i, k) = self.cell_xz(self.cell_of[a] as usize);
        let to = (behind + 1e-3 >= WALK_OFF_RUN_UP_M).then(|| self.walk_off_landing(a, d, solids)).flatten()?;
        let (ti, tk) = self.cell_xz(self.cell_of[to as usize] as usize);
        let to_y = self.height[to as usize];
        ((ti - i).abs().max((tk - k).abs()) >= 2
            && to_y - h <= -self.body.step
            && self.ceiling[to as usize] - to_y >= self.body.stand_height
            && Self::lands(wide, to as usize, d))
        .then_some(OffLink { from: a as NodeId, to, kind: LinkKind::GapDrop, press: Takeoff::WalkOff, share: Share::UNFLOWN, walk: None, aim: Aim::STRAIGHT, way: None })
    }

    /// The walking gap links from floor `a` along `d` with `behind` metres
    /// of floor walked to behind it ([`Self::gap_link`]): the walk-off, and
    /// each window of short-jump presses.
    #[allow(clippy::too_many_arguments)]
    fn walking_gap_link(
        &self,
        wide: &Wide,
        a: usize,
        d: usize,
        behind: f32,
        solids: &Solids,
        stats: &mut GapStats,
        out: &mut Vec<OffLink>,
    ) -> Edge {
        let h = self.height[a];
        let (i, k) = self.cell_xz(self.cell_of[a] as usize);
        if behind + 1e-3 < GAP_PRESS_MIN_M + GAP_RUN_UP_M {
            stats.no_run_up += 1;
            return Edge::Open;
        }
        // A drop walked off the edge first (J0: where a walk-off lands, a
        // jump overshoots); the presses after it, as for any gap.
        if let Some(link) = self.walk_off_link(wide, a, d, behind, solids) {
            out.push(link);
            stats.made += 1;
        }
        let presses = ((GAP_PRESS_MAX_M - GAP_PRESS_MIN_M) / GAP_PRESS_STEP_M).round() as usize + 1;
        // Each press's landing, two or more cells on, and whether it vaults down ([`Self::vaults_down`]).
        let flown: Vec<(Option<u32>, bool)> = (0..presses)
            .map(|p| {
                let lead = GAP_PRESS_MIN_M + p as f32 * GAP_PRESS_STEP_M;
                if lead + GAP_RUN_UP_M > behind + 1e-3 {
                    return (None, false);
                }
                // One level whatever the body's speed after the clip.
                // [A364 P6] With `jump_air_steps` a flight for each walk speed at the press (its share of the clip's travel in
                // the air, `short_jump_carry`, and the speed after it), else one flight of the clip's own travel and the two
                // speeds after it.
                let [v0, v1] = WALK_JUMP_AFTER_CLIP_MS;
                let ((f0, over), (f1, over2)) = if self.body.jump_air_steps {
                    let (Some(f0), Some(f1)) = (self.fly(a, d, lead, Some(v0), solids), self.fly(a, d, lead, Some(v1), solids)) else {
                        return (None, false);
                    };
                    (f0, f1)
                } else {
                    let Some(one) = self.fly(a, d, lead, None, solids) else {
                        return (None, false);
                    };
                    (one, one)
                };
                let (Some((to, _, _)), Some((other, _, _))) = (self.land(a, d, f0, v0, solids), self.land(a, d, f1, v1, solids)) else {
                    return (None, false);
                };
                if self.vaults_down(a, to, over) || self.vaults_down(a, other, over2) {
                    return (None, true);
                }
                if (self.height[to as usize] - self.height[other as usize]).abs() > SAME_TOP {
                    return (None, false);
                }
                let (ti, tk) = self.cell_xz(self.cell_of[to as usize] as usize);
                (((ti - i).abs().max((tk - k).abs()) >= 2).then_some(to), false)
            })
            .collect();
        // A press that vaults down means a face at this edge: a bot that presses late, or jumps from standing after
        // turning there, is held by it, so no press is kept along this way (the far presses left over would make a
        // link over the same face; A293 bench: 3 of 112 got down on one).
        if flown.iter().any(|&(_, vaulted)| vaulted) {
            stats.no_landing += 1;
            return Edge::VaultsDown;
        }
        let landing: Vec<Option<u32>> = flown.into_iter().map(|(to, _)| to).collect();
        if landing.iter().all(Option::is_none) {
            stats.no_landing += 1;
            return Edge::Open;
        }
        let half = (GAP_PRESS_SPREAD_M / GAP_PRESS_STEP_M).round() as usize;
        let mut p = 0;
        while p < presses {
            let Some(first) = landing[p] else {
                p += 1;
                continue;
            };
            let level = self.height[first as usize];
            let mut q = p;
            while q + 1 < presses
                && landing[q + 1].is_some_and(|t| (self.height[t as usize] - level).abs() <= SAME_TOP)
            {
                q += 1;
            }
            // A window wide enough: a press at its middle.
            if q - p >= 2 * half {
                let mid = (p + q) / 2;
                let to = landing[mid].expect("in the window");
                let to_y = self.height[to as usize];
                // No higher than the body jumps, and kept off the clip's
                // marginal top as the grid's jump links are priced there.
                let rise_ok = to_y - h <= self.body.max_jump.min(MARGINAL_JUMP_M);
                if !rise_ok {
                    stats.too_high += 1;
                } else if self.ceiling[to as usize] - to_y >= self.body.stand_height && Self::lands(wide, to as usize, d) {
                    out.push(OffLink {
                        from: a as NodeId,
                        to,
                        kind: if to_y - h > -self.body.step {
                            LinkKind::GapJump
                        } else {
                            LinkKind::GapDrop
                        },
                        press: Takeoff::Press(PressLead::from_metres(GAP_PRESS_MIN_M + mid as f32 * GAP_PRESS_STEP_M)),
                        share: Share::UNFLOWN,
                        walk: None,
                        aim: Aim::STRAIGHT,
                        way: None,
                    });
                    stats.made += 1;
                } else {
                    stats.no_room += 1;
                }
            } else {
                stats.narrow_window += 1;
            }
            p = q + 1;
        }
        Edge::Open
    }

    /// The gap links of the eroded grid, kept and thinned
    /// (module documentation), sorted by take-off then landing.
    pub(super) fn gap_links(&self, wide: &Wide, solids: &Solids, stats: &mut GapStats) -> Vec<OffLink> {
        // A body that does not jump takes none.
        if self.body.max_jump <= 0.0 {
            return Vec::new();
        }
        let found = self.gap_found(wide, solids, stats);
        self.thin_gap_links(wide, found, stats)
    }

    /// The clip pass's gap links before the thinning (each with its way), in floor order ([`Self::gap_links`]).
    pub(super) fn gap_found(&self, wide: &Wide, solids: &Solids, stats: &mut GapStats) -> Vec<(OffLink, usize)> {
        let n = self.len();
        // The floors in runs on the machine's threads, each run's links in floor order and the runs in order: the links and
        // their order are the serial loop's (the flights read the grid only).
        let runs: Vec<std::ops::Range<usize>> = (0..n).step_by(GAP_RUN).map(|a| a..(a + GAP_RUN).min(n)).collect();
        let per_run = super::controlled::parallel(&runs, |run| {
            let (mut found, mut stats, mut scratch) = (Vec::<(OffLink, usize)>::new(), GapStats::default(), Vec::<OffLink>::new());
            for a in run.clone() {
                if self.ceiling[a] - self.height[a] < self.body.stand_height {
                    continue;
                }
                for d in 0..8 {
                    let b = wide.links[a][d];
                    if b != NONE && wide.kinds[a][d] != LinkKind::Drop {
                        continue;
                    }
                    let before = scratch.len();
                    self.gap_link(wide, a, d, solids, &mut stats, &mut scratch);
                    found.extend(scratch.drain(before..).map(|link| (link, d)));
                }
            }
            (found, stats)
        });
        let mut found: Vec<(OffLink, usize)> = Vec::new();
        for (run, run_stats) in per_run {
            found.extend(run);
            stats.add(&run_stats);
        }
        found
    }

    /// [body physics S5c] The per-metre key of [`Self::thin_gap_links`] (one a metre of edge, direction and level), for a jump one a
    /// landing top (a drop stays one a key): a link is left out only where one kept under its key lands on its own top ([`Self::own_top`]). L1 links a group's
    /// other tops ([`super::rim::RimPress::others`]); a top at the landing's level along the same way had the key of the group's
    /// own link, and the first of the two in `found`'s order was kept alone (Rudnya batteries, human crossing 4837: the Slow 0.6
    /// onto (-43.07, 26.51, 9.35), every variant landing, went for an L1 Press onto (-44.07, 26.55, 8.60) 1.25 m across, and that
    /// floor was left with no way in).
    fn one_a_key_and_top(&self, found: &mut Vec<(OffLink, usize)>) {
        let mut seen: std::collections::HashMap<(i32, i32, i32, usize, i32), Vec<NodeId>> = std::collections::HashMap::new();
        found.retain(|&(link, d)| {
            let (p, q) = (self.position(link.from), self.position(link.to));
            let tops = seen
                .entry((
                    p.x.floor() as i32,
                    p.z.floor() as i32,
                    (2.0 * p.y).round() as i32,
                    if link.kind == LinkKind::GapDrop { usize::MAX } else { d },
                    (2.0 * q.y).round() as i32,
                ))
                .or_default();
            // A drop stays one a metre of edge and level whatever its landing (walked off before pressed: where a walk-off
            // lands, a jump overshoots).
            if tops.iter().any(|&t| link.kind == LinkKind::GapDrop || self.own_top(t, link.to)) {
                return false;
            }
            tops.push(link.to);
            true
        });
    }

    /// The gap links `found` (each with its way) kept and thinned (module documentation), sorted by take-off then landing.
    pub(super) fn thin_gap_links(&self, wide: &Wide, mut found: Vec<(OffLink, usize)>, stats: &mut GapStats) -> Vec<OffLink> {
        let n = self.len();
        // One a metre of edge, direction and level (the first, in floor
        // order) and landing top ([`Self::one_a_key_and_top`]); a drop one a metre of edge and level whatever its way,
        // walked off before pressed (J0: where a walk-off lands, a jump
        // overshoots).
        // [A389] A press flown by the client's jump (it has a share) before the clip pass's in its group: the clip's is kept only
        // where no flown press covers its group (`gap_flights`; with none flown the order is the clip pass's own).
        found.sort_by_key(|&(link, _)| match link.press {
            Takeoff::WalkOff | Takeoff::WalkOffCrouched | Takeoff::Release { .. } => 0,
            _ if link.share.flown().is_some() => 1,
            Takeoff::Press(_) | Takeoff::Slow { .. } => 2,
            Takeoff::Sprint(_) | Takeoff::SprintHeld(_) | Takeoff::Climb => 3,
        });
        self.one_a_key_and_top(&mut found);
        stats.sampled = found.len();
        // Only those that save a walk round.
        let mut cost = vec![f32::INFINITY; n];
        let mut touched: Vec<u32> = Vec::new();
        let mut open = Open::default();
        let mut kept: Vec<(OffLink, f32)> = Vec::new();
        for &(link, _) in &found {
            let own = self.off_cost(link);
            if !self.walks_within(wide, link.from, link.to, own + GAP_SAVING_M, &mut cost, &mut touched, &mut open) {
                kept.push((link, own));
            }
        }
        // At most [`GAP_LINKS_IN_MAX`] onto a floor, the cheapest.
        kept.sort_by(|a, b| a.0.to.cmp(&b.0.to).then(a.1.total_cmp(&b.1)));
        let mut out: Vec<OffLink> = Vec::with_capacity(kept.len());
        let mut run = 0usize;
        for (i, &(link, _)) in kept.iter().enumerate() {
            run = if i > 0 && kept[i - 1].0.to == link.to { run + 1 } else { 0 };
            if run < GAP_LINKS_IN_MAX {
                out.push(link);
            }
        }
        out.sort_by_key(|l| (l.from, l.to));
        // Only those with a way back: a link whose landing leads back to its
        // take-off over the grid's links and the links kept (each dropped one
        // can cut another's way back, so until none is). A one-way drop into
        // a pocket would keep the pocket's floors as reached
        // (`keep_reached` follows links both ways) with no planned way out:
        // on Cologne a deck's drops kept 14,684 floors of a yard.
        let before = out.len();
        loop {
            let links: Vec<(OffLink, usize)> = out.iter().map(|&l| (l, 0)).collect();
            let part = self.parts(wide, &links);
            let len = out.len();
            out.retain(|l| part[l.from as usize] == part[l.to as usize]);
            if out.len() == len {
                break;
            }
        }
        stats.one_way = before - out.len();
        stats.kept = out.len();
        out
    }

    /// Each floor's strongly connected part over the grid's links and the
    /// `found` gap links: two floors share one when each leads to the other
    /// (Tarjan's algorithm, without recursion).
    fn parts(&self, wide: &Wide, found: &[(OffLink, usize)]) -> Vec<u32> {
        let n = self.len();
        let mut off: Vec<(u32, u32)> = found.iter().map(|&(l, _)| (l.from, l.to)).collect();
        off.sort_unstable();
        let mut first = Vec::with_capacity(n + 1);
        let mut to: Vec<u32> = Vec::new();
        let mut o = 0;
        for a in 0..n {
            first.push(to.len() as u32);
            to.extend(wide.links[a].iter().copied().filter(|&b| b != NONE));
            while o < off.len() && off[o].0 as usize == a {
                to.push(off[o].1);
                o += 1;
            }
        }
        first.push(to.len() as u32);
        const UNSEEN: u32 = u32::MAX;
        let mut index = vec![UNSEEN; n];
        let mut low = vec![0u32; n];
        let mut part = vec![UNSEEN; n];
        let mut stack: Vec<u32> = Vec::new();
        let mut calls: Vec<(u32, u32)> = Vec::new();
        let (mut next, mut parts) = (0u32, 0u32);
        for root in 0..n as u32 {
            if index[root as usize] != UNSEEN {
                continue;
            }
            calls.push((root, first[root as usize]));
            index[root as usize] = next;
            low[root as usize] = next;
            next += 1;
            stack.push(root);
            while let Some(&mut (v, ref mut e)) = calls.last_mut() {
                if *e < first[v as usize + 1] {
                    let w = to[*e as usize];
                    *e += 1;
                    if index[w as usize] == UNSEEN {
                        index[w as usize] = next;
                        low[w as usize] = next;
                        next += 1;
                        stack.push(w);
                        calls.push((w, first[w as usize]));
                    } else if part[w as usize] == UNSEEN {
                        low[v as usize] = low[v as usize].min(index[w as usize]);
                    }
                    continue;
                }
                calls.pop();
                if let Some(&(u, _)) = calls.last() {
                    low[u as usize] = low[u as usize].min(low[v as usize]);
                }
                if low[v as usize] == index[v as usize] {
                    while let Some(w) = stack.pop() {
                        part[w as usize] = parts;
                        if w == v {
                            break;
                        }
                    }
                    parts += 1;
                }
            }
        }
        part
    }

    /// An off-mesh link's cost while the grid is built (no lip or edge
    /// marks yet): [`gap_cost`].
    pub(super) fn off_cost(&self, link: OffLink) -> f32 {
        let (p, q) = (self.position(link.from), self.position(link.to));
        gap_cost(link.kind, (q - p).length(), p.distance_xz(q), p.y - q.y) + link.press.penalty()
    }

    /// Whether the neighbour links lead from `from` to `to` for at most
    /// `limit` (length, kind penalty and a drop's descent), searched no
    /// further. `cost`, `touched` and `open` are scratch, left clean.
    #[allow(clippy::too_many_arguments)]
    fn walks_within(
        &self,
        wide: &Wide,
        from: NodeId,
        to: NodeId,
        limit: f32,
        cost: &mut [f32],
        touched: &mut Vec<u32>,
        open: &mut Open,
    ) -> bool {
        open.clear();
        cost[from as usize] = 0.0;
        touched.push(from);
        open.push(Entry(0.0, from));
        let mut found = false;
        while let Some(Entry(c, u)) = open.pop() {
            if c > cost[u as usize] {
                continue;
            }
            if u == to {
                found = true;
                break;
            }
            let pu = self.position(u);
            for d in 0..8 {
                let v = wide.links[u as usize][d];
                if v == NONE {
                    continue;
                }
                let kind = wide.kinds[u as usize][d];
                let pv = self.position(v);
                let descent = if kind == LinkKind::Drop {
                    DROP_DESCENT_PENALTY * (pu.y - pv.y).max(0.0)
                } else {
                    0.0
                };
                let nc = c + (pv - pu).length() + kind.penalty() + descent;
                if nc <= limit && nc < cost[v as usize] {
                    if cost[v as usize].is_infinite() {
                        touched.push(v);
                    }
                    cost[v as usize] = nc;
                    open.push(Entry(nc, v));
                }
            }
        }
        for &t in touched.iter() {
            cost[t as usize] = f32::INFINITY;
        }
        touched.clear();
        found
    }
}


/// [incremental grids PR 5] The memo's codecs of a flown press's parts ([`super::memo::MemoCodec`]): every field exactly, as
/// numbers (not the built file's centimetre codes, which leave out what a file does not hold).
mod memo_codecs {
    use super::super::memo::{Codec, MemoCodec};
    use super::{Aim, Mask, PressLead, Share, Takeoff};

    impl MemoCodec for PressLead {
        const TAG: u32 = 0x5052_4c01;
        fn encode(&self, out: &mut Codec<'_>) {
            out.put_u32(u32::from(self.0));
        }
        fn decode(input: &mut Codec<'_>) -> Option<Self> {
            u16::try_from(input.u32()?).ok().map(Self)
        }
    }

    impl MemoCodec for Share {
        const TAG: u32 = 0x5348_5201;
        fn encode(&self, out: &mut Codec<'_>) {
            match self.0 {
                None => out.put_u8(0),
                Some(Mask(bits)) => {
                    out.put_u8(1);
                    out.put_u32(u32::from(bits));
                }
            }
        }
        fn decode(input: &mut Codec<'_>) -> Option<Self> {
            match input.u8()? {
                0 => Some(Self(None)),
                1 => u16::try_from(input.u32()?).ok().map(|bits| Self(Some(Mask(bits)))),
                _ => None,
            }
        }
    }

    impl MemoCodec for Aim {
        const TAG: u32 = 0x4149_4d01;
        fn encode(&self, out: &mut Codec<'_>) {
            out.put_u8(self.side as u8);
            out.put_u8(self.turn as u8);
        }
        fn decode(input: &mut Codec<'_>) -> Option<Self> {
            Some(Self { side: input.u8()? as i8, turn: input.u8()? as i8 })
        }
    }

    impl MemoCodec for Takeoff {
        const TAG: u32 = 0x544b_4f01;
        fn encode(&self, out: &mut Codec<'_>) {
            match *self {
                Takeoff::Press(lead) => {
                    out.put_u8(0);
                    lead.encode(out);
                }
                Takeoff::WalkOff => out.put_u8(1),
                Takeoff::WalkOffCrouched => out.put_u8(2),
                Takeoff::Sprint(lead) => {
                    out.put_u8(3);
                    lead.encode(out);
                }
                Takeoff::Slow { lead, steps } => {
                    out.put_u8(4);
                    lead.encode(out);
                    out.put_u8(steps);
                }
                Takeoff::Climb => out.put_u8(5),
                Takeoff::Release { at, crouched } => {
                    out.put_u8(6);
                    at.encode(out);
                    crouched.encode(out);
                }
                Takeoff::SprintHeld(lead) => {
                    out.put_u8(7);
                    lead.encode(out);
                }
            }
        }
        fn decode(input: &mut Codec<'_>) -> Option<Self> {
            Some(match input.u8()? {
                0 => Takeoff::Press(PressLead::decode(input)?),
                1 => Takeoff::WalkOff,
                2 => Takeoff::WalkOffCrouched,
                3 => Takeoff::Sprint(PressLead::decode(input)?),
                4 => Takeoff::Slow { lead: PressLead::decode(input)?, steps: input.u8()? },
                5 => Takeoff::Climb,
                6 => Takeoff::Release { at: PressLead::decode(input)?, crouched: bool::decode(input)? },
                7 => Takeoff::SprintHeld(PressLead::decode(input)?),
                _ => return None,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [R83] Every aim's byte reads back as that aim; the straight aim is byte 0 (every file before); a nibble of -8 is no aim.
    #[test]
    fn an_aims_byte_reads_back() {
        assert_eq!(Aim::STRAIGHT.byte(), 0);
        for side in -Aim::MAX..=Aim::MAX {
            for turn in -Aim::MAX..=Aim::MAX {
                let aim = Aim::new(side, turn).unwrap();
                assert_eq!(Aim::from_byte(aim.byte()), Some(aim), "{side} {turn}");
            }
        }
        assert_eq!(Aim::from_byte(0x08), None);
        assert_eq!(Aim::from_byte(0x80), None);
        assert_eq!(Aim::new(8, 0), None);
        let r83 = Aim::new(-6, 4).unwrap();
        assert!((r83.side_m() + 0.3).abs() < 1e-6 && (r83.turn_rad() - 0.2).abs() < 1e-6);
    }

    /// [retarget] A link's flown grid way is its press line, not the line to its landing, and the grid's file reads it back;
    /// with none the line is the one to the landing (every file before). A drop's walk-off keeps its way too (a re-aimed drop
    /// walked along its own way); a way on a link that is no off-mesh kind is refused. Vector Laboratory
    /// day_2's pit-ledge link 210855 (4.51, 17.00, 5.96) -> 211924 (3.76, 18.56, 6.21), flown west, 18.4 deg off that line.
    #[test]
    fn a_links_flown_way_is_its_press_line_and_reads_back() {
        assert_eq!(GridWay::from_nibble(0), Some(None));
        assert_eq!(GridWay::from_nibble(9), None);
        assert_eq!(GridWay::ALL.len(), DIRS.len());
        for d in 0..DIRS.len() {
            let w = GridWay::of_dir(d);
            assert_eq!(GridWay::ALL[d], w);
            assert_eq!(GridWay::from_nibble(GridWay::nibble(Some(w))), Some(Some(w)));
            let (x, z) = w.unit();
            let (di, dk) = DIRS[d];
            assert!((x * x + z * z - 1.0).abs() < 1e-6 && x * dk as f32 == z * di as f32 && x * di as f32 + z * dk as f32 > 0.0);
        }
        let (from, to) = (Vec3::new(4.51, 17.0, 5.96), Vec3::new(3.76, 18.56, 6.21));
        let west = GridWay::of_dir(DIRS.iter().position(|&w| w == (-1, 0)).unwrap());
        let slow = Takeoff::Slow { lead: PressLead::from_metres(1.6), steps: 0 };
        let line = OffLink { from: 0, to: 1, kind: LinkKind::GapJump, press: slow, share: Share::landed(9), walk: None, aim: Aim::STRAIGHT, way: None };
        let (x, z) = line.press_way(from, to);
        assert!((x + 0.9487).abs() < 1e-3 && (z - 0.3162).abs() < 1e-3, "{x} {z}");
        assert_eq!(OffLink { way: Some(west), ..line }.press_way(from, to), (-1.0, 0.0));

        let mut tris = Vec::new();
        tris.extend(quad(0.0, 0.0, 10.0, 10.0, 0.0));
        let file = |link: OffLink, tag: &str| {
            let mut grid = WalkGrid::build(&tris, [0.0, 0.0, 10.0, 10.0], 0.25, Body::default());
            let a = grid.locate(Vec3::new(5.0, 0.0, 5.0), 0.3).unwrap();
            let b = grid.locate(Vec3::new(4.25, 0.0, 5.25), 0.3).unwrap();
            grid.off = vec![OffLink { from: a, to: b, ..link }];
            grid.flags[a as usize] |= OFF_OUT;
            grid.flags[b as usize] |= OFF_IN;
            let path = std::env::temp_dir().join(format!("srp-flown-way-{}-{tag}.bin", std::process::id()));
            // A link the build's own check refuses (`WalkGrid::off_links_problem`) is not written: refused as the reader would.
            grid.write(&path, 7)?;
            let back = WalkGrid::read(&path, 7, Body::default());
            std::fs::remove_file(&path).ok();
            back.map(|g| g.off_links().to_vec())
        };
        for (way, tag) in [(None, "none"), (Some(west), "west")] {
            let back = file(OffLink { way, ..line }, tag).expect("reads back");
            assert_eq!(back[0].way, way);
            assert_eq!(back[0].press, slow);
        }
        let walk_off = OffLink { kind: LinkKind::GapDrop, press: Takeoff::WalkOff, share: Share::UNFLOWN, way: Some(west), ..line };
        assert_eq!(file(walk_off, "walk-off").expect("reads back")[0].way, Some(west));
        assert!(file(OffLink { kind: LinkKind::Jump, ..line }, "jump").is_err());
    }

    fn quad(x0: f32, z0: f32, x1: f32, z1: f32, y: f32) -> [Triangle; 2] {
        let (a, b, c, d) = (
            Vec3::new(x0, y, z0),
            Vec3::new(x1, y, z0),
            Vec3::new(x1, y, z1),
            Vec3::new(x0, y, z1),
        );
        let walker = WalkerBehaviour::BySlope;
        [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
    }

    /// A vertical face across x at `x`, from z0 to z1, from y0 to y1.
    fn face_x(x: f32, z0: f32, z1: f32, y0: f32, y1: f32) -> [Triangle; 2] {
        let (a, b, c, d) = (
            Vec3::new(x, y0, z0),
            Vec3::new(x, y0, z1),
            Vec3::new(x, y1, z1),
            Vec3::new(x, y1, z0),
        );
        let walker = WalkerBehaviour::BySlope;
        [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
    }

    /// A block from x0 to x1 (z 0 to 10), its top at `y`, standing on
    /// `ground`.
    /// [A238] A lip whose walk-off lands 1.8 m out (2 m down), over a ledge 0.75 m past the edge that no link reaches (Vector
    /// Laboratory's 20.6 lip, its 17.80 landing and its 16.22 ledge), with a way back up from the landing: with
    /// `Body::slip_landings` the ledge is reached (a slip off the walk-off's take-off comes down on it) and a pocket, no walk
    /// returning from it; without, it is not; no link leads onto it either way, so no route plans it.
    #[test]
    fn a_ledge_only_a_slip_gets_to_is_reached_with_the_switch() {
        let walker = WalkerBehaviour::BySlope;
        let mut t: Vec<Triangle> = Vec::new();
        t.extend(quad(0.0, 0.0, 10.0, 8.0, 4.0));
        t.extend(quad(10.75, 0.0, 11.0, 4.0, 0.5));
        t.extend(quad(11.8, 0.0, 20.0, 4.0, 2.0));
        t.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 0.0), Vec3::new(24.0, 4.0, 4.0)], walker });
        t.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 4.0), Vec3::new(20.0, 2.0, 4.0)], walker });
        t.extend(quad(24.0, 0.0, 26.0, 8.0, 4.0));
        t.extend(quad(10.0, 6.0, 24.0, 8.0, 4.0));
        let start = [Vec3::new(5.0, 4.0, 2.0)];
        let build = |slip_landings: bool| {
            let body = Body { slip_landings, ..Body::default() };
            WalkGrid::build_kept_with_links(&t, [0.0, -1.0, 27.0, 9.0], 0.25, body, &start, &start, OffMeshLinks::Gaps).0
        };
        let ledge = |grid: &WalkGrid| grid.locate(Vec3::new(10.875, 0.5, 2.0), 0.3).filter(|&n| (grid.position(n).y - 0.5).abs() < 0.05);
        let off = build(false);
        assert!(off.off_links().iter().any(|l| l.press == Takeoff::WalkOff), "the lip's walk-off");
        assert!(ledge(&off).is_none_or(|n| !off.reached(n)), "without the switch the ledge is no floor reached");
        let on = build(true);
        let n = ledge(&on).expect("the ledge is kept");
        assert!(on.reached(n) && !on.returns(n) && on.in_pocket(n), "reached, no way back: a pocket");
        assert!(on.pocket_of(n).is_some());
        // Not a link: no route plans a slip.
        let ledge_floors: Vec<NodeId> = (0..on.len() as NodeId).filter(|&f| (on.position(f).y - 0.5).abs() < 0.05).collect();
        assert!(ledge_floors.iter().all(|&f| !(0..on.len() as NodeId).any(|a| !ledge_floors.contains(&a) && on.links(a).any(|(b, _)| b == f))));
        // The lip itself is as it was: still reached, still returning.
        let lip = on.locate(Vec3::new(9.875, 4.0, 2.0), 0.3).unwrap();
        assert!(on.reached(lip) && on.returns(lip));
    }

    /// [A247] A slip comes down only on a floor open above the take-off: with a shelf under the lip's own top (Vector
    /// Laboratory's floors under the 20.6 walkway and under the 17.78 plate), higher than the ledge and in the square under the
    /// edge, the slip still lands on the ledge past the edge, as a body falling past it does.
    #[test]
    fn a_slip_does_not_come_down_on_a_shelf_under_the_lip() {
        let walker = WalkerBehaviour::BySlope;
        let mut t: Vec<Triangle> = Vec::new();
        // The lip, and a shelf under it reaching to 0.05 m short of its edge, 1.5 m down.
        t.extend(quad(0.0, 0.0, 10.0, 8.0, 4.0));
        t.extend(quad(8.5, 0.0, 9.95, 4.0, 2.5));
        t.extend(quad(10.75, 0.0, 11.0, 4.0, 0.5));
        t.extend(quad(11.8, 0.0, 20.0, 4.0, 2.0));
        t.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 0.0), Vec3::new(24.0, 4.0, 4.0)], walker });
        t.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 4.0), Vec3::new(20.0, 2.0, 4.0)], walker });
        t.extend(quad(24.0, 0.0, 26.0, 8.0, 4.0));
        t.extend(quad(10.0, 6.0, 24.0, 8.0, 4.0));
        let start = [Vec3::new(5.0, 4.0, 2.0)];
        let body = Body { slip_landings: true, ..Body::default() };
        let area = [0.0, -1.0, 27.0, 9.0];
        let at = |grid: &WalkGrid, x: f32, y: f32| grid.locate(Vec3::new(x, y, 2.0), 0.3).filter(|&n| (grid.position(n).y - y).abs() < 0.05);
        // Every floor: the shelf is one, under the lip's top; the ledge is open above it.
        let all = WalkGrid::build_with_links(&t, area, 0.25, body, OffMeshLinks::Gaps);
        let shelf = at(&all, 9.875, 2.5).expect("the shelf is a floor under the lip");
        assert!(!all.open_to(shelf, 4.0), "the lip is over the shelf");
        assert!(all.open_to(at(&all, 10.875, 0.5).expect("the ledge"), 4.0), "nothing is over the ledge");
        // The reached floors: the slip lands on the ledge; the shelf, higher and in the square, is not reached, so not kept.
        let kept = WalkGrid::build_kept_with_links(&t, area, 0.25, body, &start, &start, OffMeshLinks::Gaps).0;
        let ledge = at(&kept, 10.875, 0.5).expect("the ledge is kept");
        assert!(kept.reached(ledge) && kept.in_pocket(ledge), "the slip lands on the ledge");
        assert!(at(&kept, 9.875, 2.5).is_none_or(|n| !kept.reached(n)), "and not on the shelf");
    }

    fn block(x0: f32, x1: f32, y: f32, ground: f32) -> Vec<Triangle> {
        let mut t = quad(x0, 0.0, x1, 10.0, y).to_vec();
        t.extend(face_x(x0, 0.0, 10.0, ground, y));
        t.extend(face_x(x1, 0.0, 10.0, ground, y));
        t
    }

    const AREA: [f32; 4] = [0.0, 0.0, 14.0, 10.0];

    /// Two blocks with tops `a` and `b` high, the gap between them from
    /// x 6 to `6 + gap`, over ground at `ground`; and whatever `extra` adds.
    fn world(a: f32, b: f32, gap: f32, ground: f32, extra: &[Triangle]) -> WalkGrid {
        let mut t = world_triangles(a, b, gap, ground);
        t.extend_from_slice(extra);
        WalkGrid::build_with_links(&t, AREA, 0.25, Body::default(), OffMeshLinks::Gaps)
    }

    /// A way back up from the far block (top `b`) to the near one's (top
    /// `a`) north of the blocks: a ramp of about 30 degrees from z 10 on
    /// the far side, a walk across at `a`, and back onto the near top
    /// between x `near` and `near + 2`. The area it needs.
    fn way_back(a: f32, b: f32, near: f32) -> (Vec<Triangle>, [f32; 4]) {
        let l = 1.8 * (a - b).max(0.5);
        let walker = WalkerBehaviour::BySlope;
        let (p, q, r, t) = (
            Vec3::new(10.0, b, 10.0),
            Vec3::new(12.0, b, 10.0),
            Vec3::new(12.0, a, 10.0 + l),
            Vec3::new(10.0, a, 10.0 + l),
        );
        let mut tris = vec![Triangle { v: [p, q, r], walker }, Triangle { v: [p, r, t], walker }];
        tris.extend(quad(near, 10.0 + l, 12.0, 12.0 + l, a));
        tris.extend(quad(near, 10.0, near + 2.0, 12.0 + l, a));
        (tris, [0.0, 0.0, 14.0, 12.5 + l])
    }

    /// [`world`] with [`way_back`] (no off link is kept without one).
    fn world_back(a: f32, b: f32, gap: f32, ground: f32) -> WalkGrid {
        let mut t = world_triangles(a, b, gap, ground);
        let (back, area) = way_back(a, b, 1.0);
        t.extend(back);
        WalkGrid::build_with_links(&t, area, 0.25, Body::default(), OffMeshLinks::Gaps)
    }

    /// A drop into a yard with no way back up: no link (it would keep the
    /// yard's floors as reached with no planned way out); with a ramp back,
    /// one.
    #[test]
    fn a_drop_with_no_way_back_is_no_link() {
        let grid = world(2.0, 0.5, 1.5, -3.0, &[]);
        assert!(grid.off_links().iter().all(|l| grid.position(l.to).x < 7.5), "{:?}", grid.off_links());
        let grid = world_back(2.0, 0.5, 1.5, -3.0);
        assert!(grid.off_links().iter().any(|l| l.kind == LinkKind::GapDrop && grid.position(l.to).x > 7.5));
    }

    /// [A293] A rail 0.9 m high on the near block's edge, over a drop of 1.5 m to the far block: the flight is held at the rail,
    /// rises with the clip and goes on past it once the feet are over (the chase rule), so a jump link down is made; with
    /// [`Body::gap_no_vaults`] it is not (the client keeps the body on top: Vector Laboratory's spawn exits). Without the rail
    /// the jump down stays a link with the switch too, so only the vault is refused.
    #[test]
    fn a_jump_down_over_a_rail_is_no_link_with_gap_no_vaults() {
        let railed = |rail: bool| {
            let mut t = world_triangles(2.0, 0.5, 1.5, -3.0);
            let (back, area) = way_back(2.0, 0.5, 1.0);
            t.extend(back);
            if rail {
                t.extend(face_x(5.85, 0.0, 10.0, 2.0, 2.9));
                t.extend(face_x(5.95, 0.0, 10.0, 2.0, 2.9));
                t.extend(quad(5.85, 0.0, 5.95, 10.0, 2.9));
            }
            (t, area)
        };
        let jumps_down = |grid: &WalkGrid| {
            grid.off_links()
                .iter()
                .filter(|l| l.press != Takeoff::WalkOff && grid.position(l.from).y > 1.9 && grid.position(l.to).x > 7.4)
                .count()
        };
        let build = |rail: bool, gap_no_vaults: bool| {
            let (t, area) = railed(rail);
            WalkGrid::build_with_links(&t, area, 0.25, Body { gap_no_vaults, ..Body::default() }, OffMeshLinks::Gaps)
        };
        assert!(jumps_down(&build(true, false)) > 0, "the chase rule's vault over the rail is a link without the switch");
        assert_eq!(jumps_down(&build(true, true)), 0, "no vault down over the rail with the switch");
        // The open edge: the switch changes none of its links (a walk-off there, and any press).
        let all_down = |grid: &WalkGrid| {
            let mut v: Vec<(NodeId, NodeId, Takeoff)> = grid
                .off_links()
                .iter()
                .filter(|l| grid.position(l.from).y > 1.9 && grid.position(l.to).x > 7.4)
                .map(|l| (l.from, l.to, l.press))
                .collect();
            v.sort_by_key(|&(a, b, _)| (a, b));
            v
        };
        let open = all_down(&build(false, true));
        assert!(!open.is_empty(), "the open edge is gone down");
        assert_eq!(open, all_down(&build(false, false)), "the switch leaves the open edge's links");
    }

    /// [2a] A slab 0.9 m under the near top, 0.9 m wide between the near block's face and a parapet, its floors all taken by
    /// the erosion, over open ground 2.9 m down (Vector Laboratory's spawn platform: rail top 25.16, slab 24.26, ground
    /// 20.76). A body walking off is held by the parapet and comes down on the slab, where the client keeps it; without
    /// [`Body::fall_stops_on_solids`] the fall asks for floors only and links the near top to the ground under the slab. With
    /// it no link goes under the slab, and the open edge (no slab) keeps every link it had.
    #[test]
    fn a_fall_stops_on_an_eroded_slab_with_fall_stops_on_solids() {
        // With the slab: a deck at 2.9 m (no face down to the ground: the ground under it and under the slab is open), the
        // ground at 0. Without: the near block's open edge over a 1.5 m gap to the far block at 0.5 m.
        let world = |slab: bool| {
            let (mut t, (back, area)) = if slab {
                let mut t = quad(0.0, 0.0, 14.0, 10.0, 0.0).to_vec();
                t.extend(quad(0.0, 0.0, 6.0, 10.0, 2.9));
                t.extend(face_x(6.0, 0.0, 10.0, 2.0, 2.9));
                t.extend(quad(6.0, 0.0, 6.9, 10.0, 2.0));
                t.extend(face_x(6.9, 0.0, 10.0, 2.0, 4.0));
                (t, way_back(2.9, 0.0, 1.0))
            } else {
                (world_triangles(2.0, 0.5, 1.5, -3.0), way_back(2.0, 0.5, 1.0))
            };
            t.extend(back);
            (t, area)
        };
        let build = |slab: bool, fall_stops_on_solids: bool| {
            let (t, area) = world(slab);
            WalkGrid::build_with_links(&t, area, 0.25, Body { fall_stops_on_solids, ..Body::default() }, OffMeshLinks::Gaps)
        };
        let under_slab = |grid: &WalkGrid| {
            grid.off_links()
                .iter()
                .filter(|l| {
                    let (a, b) = (grid.position(l.from), grid.position(l.to));
                    a.y > 2.8 && b.y < 0.1 && (6.0..6.9).contains(&b.x)
                })
                .count()
        };
        let off = build(true, false);
        assert!((0..off.len() as NodeId).all(|f| (off.position(f).y - 2.0).abs() >= 0.05), "the slab has no floor");
        assert!(under_slab(&off) > 0, "without the switch a fall goes through the slab");
        assert_eq!(under_slab(&build(true, true)), 0, "with it no link lands under the slab");
        let all = |grid: &WalkGrid| {
            let mut v: Vec<(NodeId, NodeId, Takeoff)> = grid.off_links().iter().map(|l| (l.from, l.to, l.press)).collect();
            v.sort_by_key(|&(a, b, _)| (a, b));
            v
        };
        let open = all(&build(false, true));
        assert!(!open.is_empty(), "the open edge is gone down");
        assert_eq!(open, all(&build(false, false)), "the switch leaves the open edge's links");
    }

    /// [2a] A plain Drop into a crack a cell wide between two decks at 3 m (thin, the ground open under them): the capsule
    /// rests on both edges, 0.125 m from the crack's centre each side, so with [`Body::fall_stops_on_solids`] the Drop to the
    /// ground under the crack goes (the ground has another way in).
    #[test]
    fn a_drop_through_a_slot_narrower_than_the_body_goes_with_fall_stops_on_solids() {
        let mut t = quad(0.0, 0.0, 14.0, 10.0, 0.0).to_vec();
        t.extend(quad(0.0, 0.0, 6.0, 10.0, 3.0));
        let (back, area) = way_back(3.0, 0.0, 1.0);
        t.extend(back);
        t.extend(quad(6.25, 0.0, 9.0, 10.0, 3.0));
        let build = |fall_stops_on_solids: bool| {
            let body = Body { fall_stops_on_solids, ..Body::default() };
            let start = [Vec3::new(3.0, 3.0, 5.0)];
            WalkGrid::build_kept_with_links(&t, area, 0.25, body, &start, &start, OffMeshLinks::None)
        };
        let into_slot = |grid: &WalkGrid| {
            (0..grid.len() as NodeId)
                .flat_map(|a| grid.links(a).map(move |(b, kind)| (a, b, kind)))
                .filter(|&(a, b, kind)| {
                    kind == LinkKind::Drop && grid.position(a).y > 2.9 && grid.position(b).y < 0.1 && grid.position(b).x < 6.25
                })
                .count()
        };
        let (off, _) = build(false);
        assert!(into_slot(&off) > 0, "without the switch the block drops into the slot");
        let (on, stats) = build(true);
        assert_eq!(into_slot(&on), 0, "with it no drop goes through the deck: {stats:?}");
        assert!(stats.drops_under_solid > 0);
    }

    /// [A304] With [`Body::ramp_faces`] the floors on a 40 deg ramp keep its slope, the flat ground and a stair's flat treads keep
    /// none, and the grid's floors and links are those of the grid built without the switch (a mark only).
    #[test]
    fn a_ramp_face_is_marked_and_a_stair_tread_is_not_with_ramp_faces() {
        let walker = WalkerBehaviour::BySlope;
        let mut t = quad(0.0, 0.0, 18.0, 10.0, 0.0).to_vec();
        // The ramp: x 2-5 rising 40 deg, then a block at its top.
        let rise = 3.0 * 40f32.to_radians().tan();
        let (p, q, r, u) = (Vec3::new(2.0, 0.0, 0.0), Vec3::new(5.0, rise, 0.0), Vec3::new(5.0, rise, 10.0), Vec3::new(2.0, 0.0, 10.0));
        t.push(Triangle { v: [p, q, r], walker });
        t.push(Triangle { v: [p, r, u], walker });
        t.extend(block(5.0, 7.0, rise, 0.0));
        // The stair: treads 0.5 m deep, 0.2 m risers, x 10-13.
        for i in 0..6 {
            let x = 10.0 + 0.5 * i as f32;
            t.extend(block(x, x + 0.5, 0.2 * (i + 1) as f32, 0.0));
        }
        let build = |ramp_faces: bool| {
            WalkGrid::build_with_links(&t, [0.0, 0.0, 18.0, 10.0], 0.25, Body { ramp_faces, ..Body::default() }, OffMeshLinks::None)
        };
        let (off, on) = (build(false), build(true));
        let slopes = |part: &dyn Fn(Vec3) -> bool| {
            (0..on.len() as NodeId).filter(|&n| part(on.position(n))).map(|n| on.ramp_slope_deg(n)).collect::<Vec<_>>()
        };
        let ramp = slopes(&|p: Vec3| p.x > 2.4 && p.x < 4.6 && p.y > 0.3);
        assert!(!ramp.is_empty() && ramp.iter().all(|s| s.is_some_and(|d| (d - 40.0).abs() < 1.5)), "the ramp keeps 40 deg: {ramp:?}");
        let stair = slopes(&|p: Vec3| p.x > 10.1 && p.x < 12.9 && p.y > 0.1);
        assert!(!stair.is_empty() && stair.iter().all(Option::is_none), "the stair's treads keep none: {stair:?}");
        let ground = slopes(&|p: Vec3| p.x > 14.5 && p.y < 0.05);
        assert!(!ground.is_empty() && ground.iter().all(Option::is_none), "the ground keeps none");
        assert!((0..off.len() as NodeId).all(|n| off.ramp_slope_deg(n).is_none()), "nothing is kept without the switch");
        assert_eq!(on.len(), off.len());
        for n in 0..on.len() as NodeId {
            assert_eq!(on.position(n), off.position(n));
            assert_eq!(on.links(n).collect::<Vec<_>>(), off.links(n).collect::<Vec<_>>());
        }
    }

    fn world_triangles(a: f32, b: f32, gap: f32, ground: f32) -> Vec<Triangle> {
        let mut t = quad(0.0, 0.0, 14.0, 10.0, ground).to_vec();
        t.extend(block(0.0, 6.0, a, ground));
        t.extend(block(6.0 + gap, 14.0, b, ground));
        t
    }

    /// The kinds of the links a way from the near block to the far one
    /// takes, if there is a way.
    fn way_across(grid: &WalkGrid, a: f32, b: f32) -> Option<Vec<LinkKind>> {
        let from = grid.locate(Vec3::new(3.0, a, 5.0), 0.5).expect("the near block's floor");
        let to = grid.locate(Vec3::new(11.0, b, 5.0), 0.5).expect("the far block's floor");
        let path = grid.path(from, to)?;
        Some(
            path.nodes
                .windows(2)
                .map(|w| grid.links(w[0]).find(|&(n, _)| n == w[1]).expect("a link").1)
                .collect(),
        )
    }

    /// [A364 P6] The short jump's air phase ends at frame 22.5, 2.50 m on and 0.35 m up (the game's traced jumps, 17 of 17), and
    /// falls from there; the sprint jump's at frame 6.6 + 11 x 1.5 = 23.1 (16 traced sprint jumps; the bots' `jump_arc`, #1662).
    #[test]
    fn a_jump_flight_ends_at_the_games_twelfth_air_step() {
        let (on, up, down) = air_end(&SHORT_JUMP_AHEAD, &SHORT_JUMP_RISE, TAKEOFF_FRAME);
        assert!((on - 2.50).abs() < 0.01 && (up - 0.35).abs() < 0.01, "{on} {up}");
        assert!(down > 3.0 && down < 8.0, "{down}");
        let (on, up, _) = air_end(&SPRINT_JUMP_AHEAD, &SPRINT_JUMP_RISE[0], SPRINT_TAKEOFF_FRAME);
        let (want_on, want_up) = root_at(&SPRINT_JUMP_AHEAD, &SPRINT_JUMP_RISE[0], 23.1);
        assert!((on - want_on).abs() < 1e-3 && (up - want_up).abs() < 1e-3 && on < SPRINT_JUMP_AHEAD[12]);
    }

    /// [A364 P6] A short forward jump carries min(max(1, v) / 4, 0.99) of its clip: a press at 3.5 m/s 2.92 m/s (the clip's
    /// 3.33), the walking jumps' 3.0 and 3.6 m/s 0.75 and 0.90 of it; a standing jump 0.25 (0.83 m/s).
    #[test]
    fn a_short_jump_carries_a_share_of_its_clip_by_the_speed_at_the_press() {
        let clip_mps = SHORT_JUMP_AHEAD[12] / 0.8;
        assert!((short_jump_carry(3.5) * clip_mps - 2.92).abs() < 0.01);
        assert_eq!(short_jump_carry(3.0), 0.75);
        assert!((short_jump_carry(3.6) - 0.9).abs() < 1e-6);
        assert_eq!(short_jump_carry(0.0), 0.25);
        assert_eq!(short_jump_carry(9.0), 0.99);
    }

    #[test]
    fn the_clips_rise_is_read_between_its_samples() {
        assert_eq!(short_jump_rise(1.78), Some(1.0));
        assert_eq!(short_jump_rise(0.5), Some(0.0));
        let r = short_jump_rise(1.89).unwrap();
        assert!((r - 0.97).abs() < 1e-3, "{r}");
        assert_eq!(short_jump_rise(2.7), None);
        assert_eq!(short_jump_rise(-0.1), None);
    }

    /// A level gap of 1 m between blocks 2 m high: the grid's links get a
    /// body down into it and no further; a gap jump gets it across, and a
    /// way takes it.
    #[test]
    fn a_short_gap_between_two_blocks_is_jumped() {
        let grid = world(2.0, 2.0, 1.0, 0.0, &[]);
        assert!(grid.off_links().iter().all(|l| l.kind == LinkKind::GapJump));
        let kinds = way_across(&grid, 2.0, 2.0).expect("a way across");
        assert_eq!(kinds.iter().filter(|k| k.is_off_mesh()).count(), 1, "{kinds:?}");
        assert!(kinds.contains(&LinkKind::GapJump));
        // One link a metre of edge: the blocks are 10 m long.
        let across = grid.off_links().iter().filter(|l| grid.position(l.from).x < 6.0).count();
        assert!((5..=40).contains(&across), "{across}");
    }

    /// Whether a link that is no sprint jump lands past `x`.
    fn walked_past(grid: &WalkGrid, x: f32) -> bool {
        grid.off_links().iter().any(|l| !matches!(l.press, Takeoff::Sprint(_)) && grid.position(l.to).x > x)
    }

    /// [body physics S5c] The per-metre key keeps one jump link a landing top (human crossing 4837's take-off), a drop one a key:
    /// of three links from one
    /// floor along one way to one level, the two onto tops 1.25 m apart are both kept (the group's own and an L1 link), the one a
    /// quarter metre from a kept landing (on its top) is left out.
    #[test]
    fn the_per_metre_key_keeps_a_link_to_each_landing_top() {
        let grid = WalkGrid::build_with_links(&quad(0.0, 0.0, 10.0, 10.0, 0.0), [0.0, 0.0, 10.0, 10.0], 0.25, Body::default(), OffMeshLinks::None);
        let at = |x: f32, z: f32| grid.locate(Vec3::new(x, 0.0, z), 0.2).expect("a floor");
        let link = |to| OffLink {
            from: at(2.125, 5.125),
            to,
            kind: LinkKind::GapJump,
            press: Takeoff::Slow { lead: PressLead::from_metres(0.6), steps: 0 },
            share: Share::FULL,
            walk: None,
            aim: Aim::STRAIGHT,
            way: None,
        };
        let (own, other, beside) = (at(4.125, 5.125), at(5.125, 5.875), at(4.375, 5.125));
        let mut found = vec![(link(own), 2), (link(other), 2), (link(beside), 2)];
        grid.one_a_key_and_top(&mut found);
        let kept: Vec<NodeId> = found.iter().map(|(l, _)| l.to).collect();
        assert_eq!(kept, vec![own, other], "one link a top: {:?} {:?}", grid.position(own), grid.position(other));
        // Another way is another key.
        let mut found = vec![(link(own), 2), (link(beside), 3)];
        grid.one_a_key_and_top(&mut found);
        assert_eq!(found.len(), 2);
        // A drop stays one a key whatever its landing top or way.
        let drop = |to| OffLink { kind: LinkKind::GapDrop, press: Takeoff::WalkOff, share: Share::UNFLOWN, ..link(to) };
        let mut found = vec![(drop(own), 2), (drop(other), 3)];
        grid.one_a_key_and_top(&mut found);
        assert_eq!(found.iter().map(|(l, _)| l.to).collect::<Vec<_>>(), vec![own]);
    }

    /// Wider than the walking clip carries: no walking way across (the
    /// sprint jump's, [`a_wide_gap_down_is_sprint_jumped`]).
    #[test]
    fn a_gap_wider_than_the_jump_is_not_jumped() {
        let grid = world(2.0, 2.0, 2.0, 0.0, &[]);
        assert!(!walked_past(&grid, 8.0));
    }

    /// A post over the gap, higher than the jump's head: held, no link.
    #[test]
    fn a_face_in_the_way_holds_the_jump() {
        let post = face_x(6.5, 0.0, 10.0, 0.0, 6.0);
        let grid = world(2.0, 2.0, 1.0, 0.0, &post);
        assert!(way_across(&grid, 2.0, 2.0).is_none());
    }

    /// A wall thinner than a cell and as tall as the room across level ground (a way round it far off): the
    /// clip's root runs on past the wall and over the floor beyond, but the body is held at the wall's face, so
    /// no link lands beyond it (the Cologne favela's east wall: a link through it kept bots jumping at it).
    #[test]
    fn a_thin_wall_holds_a_jump_whose_root_lands_beyond_it() {
        let area = [0.0, 0.0, 14.0, 30.0];
        // Level ground to x 5.9, a step block 0.5 m up from x 7.3, a way round at z 25-30.
        let mut open = quad(0.0, 0.0, 5.9, 30.0, 0.0).to_vec();
        open.extend(quad(7.3, 0.0, 14.0, 30.0, 0.5));
        open.extend(face_x(7.3, 0.0, 30.0, 0.0, 0.5));
        open.extend(quad(0.0, 25.0, 14.0, 30.0, 0.0));
        let mut walled = open.clone();
        walled.extend(face_x(6.4, 0.0, 25.0, 0.0, 6.0));
        walled.extend(face_x(6.74, 0.0, 25.0, 0.0, 6.0));
        let grid = WalkGrid::build_with_links(&walled, area, 0.25, Body::default(), OffMeshLinks::Gaps);
        assert!(!walked_past(&grid, 7.0), "{}", grid.off_links().len());
        // The same without the wall is jumped (else the wall's test is vacuous).
        let grid = WalkGrid::build_with_links(&open, area, 0.25, Body::default(), OffMeshLinks::Gaps);
        assert!(walked_past(&grid, 7.0), "{}", grid.off_links().len());
    }

    /// A face across z from x0 to x1, from y0 to y1.
    fn face_z(z: f32, x0: f32, x1: f32, y0: f32, y1: f32) -> [Triangle; 2] {
        let (a, b, c, d) = (Vec3::new(x0, y0, z), Vec3::new(x1, y0, z), Vec3::new(x1, y1, z), Vec3::new(x0, y1, z));
        let walker = WalkerBehaviour::BySlope;
        [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
    }

    /// A bot can still jump onto a box and from its top over a wall that is too tall to jump from the ground: the wall
    /// stands 0.5 m over the clips' highest rise (the walking clip's 1.00, the sprint clip's 1.35, read from the
    /// client's animations), the box 0.1 m under the walking apex, beside the wall. No link from the ground over the
    /// wall; a way onto the box; a link from the box top landing beyond the wall.
    #[test]
    fn a_box_beside_a_tall_wall_is_jumped_onto_and_from_over_the_wall() {
        let walking = SHORT_JUMP_RISE.iter().copied().fold(0.0f32, f32::max);
        let sprint = SPRINT_JUMP_RISE.iter().flatten().copied().fold(0.0f32, f32::max);
        let (box_h, wall_h) = (walking - 0.1, sprint + 0.5);
        assert!(wall_h > walking + 0.5 && wall_h - box_h < walking, "the wall clears from the box top only");
        let area = [0.0, 0.0, 14.0, 30.0];
        // Ground; a wall 0.34 m thick across x 4.5 for z 0-25 (a way round at z 25-30); a box beside it on the west
        // at z 5-10 (x 0.5-4.2, so 0.3 m from the wall).
        let mut t = quad(0.0, 0.0, 14.0, 30.0, 0.0).to_vec();
        t.extend(face_x(4.5, 0.0, 25.0, 0.0, wall_h));
        t.extend(face_x(4.84, 0.0, 25.0, 0.0, wall_h));
        t.extend(quad(4.5, 0.0, 4.84, 25.0, wall_h));
        t.extend(quad(0.5, 5.0, 4.2, 10.0, box_h));
        t.extend(face_x(0.5, 5.0, 10.0, 0.0, box_h));
        t.extend(face_x(4.2, 5.0, 10.0, 0.0, box_h));
        t.extend(face_z(5.0, 0.5, 4.2, 0.0, box_h));
        t.extend(face_z(10.0, 0.5, 4.2, 0.0, box_h));
        let grid = WalkGrid::build_with_links(&t, area, 0.25, Body::default(), OffMeshLinks::Gaps);
        let at = |f: NodeId| grid.position(f);
        let off = grid.off_links();
        // From the ground, none lands beyond the wall.
        let over_from_ground = off.iter().filter(|l| at(l.from).y < 0.1 && at(l.to).x > 5.0 && at(l.from).x < 4.4).count();
        assert_eq!(over_from_ground, 0, "{over_from_ground} links over the wall from the ground");
        // The box top is reached: a jump link, or a gap link, from the ground to a floor at the box's height.
        let onto_box = (0..grid.len() as NodeId).filter(|&f| at(f).y < 0.1).any(|f| {
            grid.links(f).any(|(n, k)| (k == LinkKind::Jump || k.is_off_mesh()) && (at(n).y - box_h).abs() < 0.05 && at(n).x > 0.5 && at(n).x < 4.2)
        });
        assert!(onto_box, "no link onto the box");
        // From the box top, a link lands beyond the wall.
        let over_from_box = off.iter().filter(|l| (at(l.from).y - box_h).abs() < 0.05 && at(l.to).x > 5.0 && at(l.to).y < 0.1).count();
        assert!(over_from_box > 0, "no link from the box top over the wall: {:?}", off.iter().map(|l| (at(l.from), at(l.to), l.kind)).take(12).collect::<Vec<_>>());
    }

    /// A wall over the gap with a door narrower than the body (0.5 m):
    /// no way through it; 1.5 m wide (the body and a cell of the solids'
    /// rounding each side): jumped through.
    #[test]
    fn a_door_narrower_than_the_body_holds_the_jump() {
        let door = |w: f32| {
            let mut t = face_x(6.5, 0.0, 5.0 - 0.5 * w, 0.0, 6.0).to_vec();
            t.extend(face_x(6.5, 5.0 + 0.5 * w, 10.0, 0.0, 6.0));
            t
        };
        let grid = world(2.0, 2.0, 1.0, 0.0, &door(0.5));
        assert!(way_across(&grid, 2.0, 2.0).is_none());
        let grid = world(2.0, 2.0, 1.0, 0.0, &door(1.5));
        let kinds = way_across(&grid, 2.0, 2.0).expect("a way through the door");
        assert!(kinds.contains(&LinkKind::GapJump), "{kinds:?}");
    }

    /// A riser 0.8 m high, 0.5 m on from the edge it is jumped from: the
    /// body stands against it while the clip lifts it, then goes on over
    /// it, as the stand-in flies it (and as players jump it).
    #[test]
    fn a_riser_next_to_the_take_off_is_jumped_onto() {
        let grid = world(2.0, 2.8, 0.5, 0.0, &[]);
        let kinds = way_across(&grid, 2.0, 2.8).expect("a way up");
        assert!(kinds.contains(&LinkKind::GapJump), "{kinds:?}");
    }

    /// A lower block across a gap of 1.5 m, 1.5 m down: a gap drop (the
    /// ground 5 m under the near block has no way up to it), pressed early
    /// enough to come down past the gap. Across 2.5 m: none.
    #[test]
    fn a_lower_block_across_a_gap_is_dropped_to() {
        let grid = world_back(2.0, 0.5, 1.5, -3.0);
        let kinds = way_across(&grid, 2.0, 0.5).expect("a way across");
        assert!(kinds.contains(&LinkKind::GapDrop), "{kinds:?}");
        let grid = world_back(2.0, 0.5, 2.5, -3.0);
        assert!(!walked_past(&grid, 8.5));
    }

    /// A lower block 1.2 m down across a 1 m gap: walked off (no key), the
    /// body keeps its speed and comes down on it at a walk and a sprint
    /// alike: a gap drop walked off, made before any pressed one.
    #[test]
    fn a_lower_block_close_across_a_gap_is_walked_off_to() {
        let grid = world_back(2.0, 0.8, 1.0, -3.0);
        let off = grid
            .off_links()
            .iter()
            .filter(|l| l.kind == LinkKind::GapDrop && l.press == Takeoff::WalkOff)
            .count();
        assert!(off > 0, "{:?}", grid.off_links());
        let kinds = way_across(&grid, 2.0, 0.8).expect("a way across");
        assert!(kinds.contains(&LinkKind::GapDrop), "{kinds:?}");
    }

    /// The floor a body walks off an edge from is a lip, as a Drop link's is (a body that strays 0.3 m from it falls), with
    /// `Body::walk_off_lips`: the guards read the lip bits ([`WalkGrid::is_lip`], [`WalkGrid::near_lip`]); a drop shallower
    /// than a lip is none; without the switch the take-offs are no lips (the grid as it was), and a grid read back from its
    /// file is given the switch ([`WalkGrid::read`]).
    #[test]
    fn the_take_off_of_a_walk_off_is_a_lip_with_the_switch() {
        let build = |walk_off_lips: bool| {
            let mut t = world_triangles(2.0, 0.8, 1.0, -3.0);
            let (back, area) = way_back(2.0, 0.8, 1.0);
            t.extend(back);
            let body = Body { walk_off_lips, ..Body::default() };
            (WalkGrid::build_with_links(&t, area, 0.25, body, OffMeshLinks::Gaps), body)
        };
        let (grid, body) = build(true);
        let walk_offs: Vec<_> = grid.off_links().iter().filter(|l| l.press == Takeoff::WalkOff).collect();
        assert!(!walk_offs.is_empty());
        for l in &walk_offs {
            let drop = grid.position(l.from).y - grid.position(l.to).y;
            assert_eq!(grid.is_lip(l.from), drop >= LIP_DROP_M, "{l:?} drops {drop}");
            if drop >= LIP_DROP_M {
                assert!(grid.near_lip(l.from), "{l:?}");
            }
        }
        assert!(walk_offs.iter().any(|l| grid.is_lip(l.from)), "a drop of a lip's height: {walk_offs:?}");
        assert_eq!(grid.hot_mismatches(), 0);
        let path = std::env::temp_dir().join(format!("srp-walk-off-lips-{}.grid", std::process::id()));
        grid.write(&path, 11).unwrap();
        let back = WalkGrid::read(&path, 11, body).unwrap();
        assert!(walk_offs.iter().all(|l| back.is_lip(l.from) == grid.is_lip(l.from)));
        assert_eq!(back.hot_mismatches(), 0);
        let _ = std::fs::remove_file(&path);
        // Without the switch no take-off is a lip, and the key differs.
        let (plain, plain_body) = build(false);
        assert!(plain.off_links().iter().filter(|l| l.press == Takeoff::WalkOff).all(|l| !plain.is_lip(l.from)));
        assert_ne!(plain.digest(), grid.digest(), "the near-lip flags are in the file");
        let key = |body| crate::grid_key_with_links(&[], [0.0, 0.0, 1.0, 1.0], 0.25, body, &[], OffMeshLinks::Gaps);
        assert_ne!(key(body), key(plain_body));
    }

    /// Whether a way from (`x`, `y`, 5) to the far block's floor takes a
    /// sprint gap link.
    fn sprints_across(grid: &WalkGrid, x: f32, y: f32, b: f32) -> bool {
        let from = grid.locate(Vec3::new(x, y, 5.0), 0.5).expect("the near floor");
        let to = grid.locate(Vec3::new(11.0, b, 5.0), 0.5).expect("the far block's floor");
        grid.path(from, to).is_some_and(|path| {
            path.nodes
                .windows(2)
                .any(|w| grid.off_link(w[0], w[1]).is_some_and(|l| matches!(l.press, Takeoff::Sprint(_))))
        })
    }

    /// 3 m across and 1.7 m down over a deep gap (Chemical Plant's rail
    /// end into area C, the owner's sprint jump, ground 8.5 m down): past
    /// the walking jump and the walk-off, within the sprint jump at every
    /// prepare. Over ground within the harmless drop: none (the body drops
    /// in and walks on).
    #[test]
    fn a_wide_gap_down_is_sprint_jumped() {
        let grid = world_back(2.0, 0.3, 3.0, -7.0);
        assert!(!walked_past(&grid, 9.0), "no walking way: {:?}", grid.off_links());
        assert!(sprints_across(&grid, 3.0, 2.0, 0.3), "{:?}", grid.off_links());
        // [S6] A body with no sprint (a carrier) takes a sprint link only by its walking press, priced by that press's share;
        // with none it has no way over. The grid's own body takes it at its own price.
        let no_sprint = crate::grid::Reach::no_sprint(None);
        for l in grid.off_links().iter().filter(|l| matches!(l.press, Takeoff::Sprint(_))) {
            let own = grid.link_cost(l.from, l.to, l.kind);
            assert!(own.is_finite(), "{l:?}");
            assert_eq!(grid.link_cost_reaching(l.from, l.to, l.kind, crate::grid::Reach::FULL), own);
            let walked = grid.link_cost_reaching(l.from, l.to, l.kind, no_sprint);
            match l.walk {
                None => assert!(walked.is_infinite(), "{l:?}: {walked}"),
                Some(_) => assert!(walked.is_finite(), "{l:?}: {walked}"),
            }
        }
        // Too wide even so.
        let grid = world(2.0, 0.3, 6.0, -7.0, &[]);
        assert!(grid.off_links().iter().all(|l| !matches!(l.press, Takeoff::Sprint(_))));
        // Over ground 3 m down.
        let grid = world(2.0, 0.3, 3.0, -1.0, &[]);
        assert!(grid.off_links().iter().all(|l| !matches!(l.press, Takeoff::Sprint(_))));
    }

    /// A ledge 1 m wide across the way but long beside it (a rail's top):
    /// no straight run behind the press, a run along the ledge that turns
    /// onto the line.
    #[test]
    fn a_sprint_jump_is_run_up_along_a_narrow_ledge() {
        let mut t = quad(0.0, 0.0, 14.0, 10.0, -7.0).to_vec();
        t.extend(block(5.0, 6.0, 2.0, -7.0));
        t.extend(block(9.0, 14.0, 0.3, -7.0));
        let (back, area) = way_back(2.0, 0.3, 4.0);
        t.extend(back);
        let grid = WalkGrid::build_with_links(&t, area, 0.25, Body::default(), OffMeshLinks::Gaps);
        assert!(sprints_across(&grid, 5.5, 2.0, 0.3), "{:?}", grid.off_links());
        // A ledge 1 m long beside the way as well: no run-up.
        let mut t = quad(0.0, 0.0, 14.0, 10.0, -7.0).to_vec();
        t.extend(quad(5.0, 4.5, 6.0, 5.5, 2.0));
        t.extend(block(9.0, 14.0, 0.3, -7.0));
        let grid = WalkGrid::build_with_links(&t, AREA, 0.25, Body::default(), OffMeshLinks::Gaps);
        assert!(grid.off_links().iter().all(|l| !matches!(l.press, Takeoff::Sprint(_))), "{:?}", grid.off_links());
    }

    #[test]
    fn a_sprint_press_reads_back_from_its_file_word() {
        for t in [
            Takeoff::WalkOff,
            Takeoff::Press(PressLead::from_metres(1.2)),
            Takeoff::Sprint(PressLead::from_metres(0.0)),
            Takeoff::Sprint(PressLead::from_metres(2.4)),
            Takeoff::Climb,
            Takeoff::Release { at: PressLead::from_metres(0.0), crouched: true },
            Takeoff::Release { at: PressLead::from_metres(0.6), crouched: false },
            Takeoff::Release { at: PressLead::from_metres(RELEASE_AT_MAX_M), crouched: true },
            Takeoff::WalkOffCrouched,
        ] {
            assert_eq!(Takeoff::from_centimetres(t.centimetres()), t);
            assert!(t.is_valid());
        }
        // [taught presses] The crouched walk-off is a walk-off, crouched; the standing one is not crouched; no press is either.
        assert!(Takeoff::WalkOffCrouched.is_walk_off() && Takeoff::WalkOffCrouched.walks_off_crouched());
        assert!(Takeoff::WalkOff.is_walk_off() && !Takeoff::WalkOff.walks_off_crouched());
        assert!(!Takeoff::Press(PressLead::from_metres(1.2)).is_walk_off());
        assert!(!Takeoff::Release { at: PressLead::from_metres(0.6), crouched: true }.is_walk_off());
        assert_eq!(Takeoff::Sprint(PressLead::from_metres(0.3)).sprint_run_m(), Some(SPRINT_RUN_UP_M));
        // [item 10] A held sprint reads back as itself, apart from a sprint, a climb and a release.
        for lead in [0.0, 0.3, 1.6] {
            let held = Takeoff::SprintHeld(PressLead::from_metres(lead));
            assert_eq!(Takeoff::from_centimetres(held.centimetres()), held);
            assert!(held.is_valid());
            assert_eq!(held.sprint_run_m(), Some(SPRINT_RUN_UP_M));
        }
        assert_eq!(Takeoff::WalkOff.sprint_run_m(), None);
    }

    /// Up 0.6 m across 0.75 m: within the arc; up 1.2 m: not.
    #[test]
    fn a_higher_block_across_a_gap_is_jumped_to_within_the_arc() {
        let grid = world(2.0, 2.6, 0.75, 0.0, &[]);
        let kinds = way_across(&grid, 2.0, 2.6).expect("a way across");
        assert!(kinds.contains(&LinkKind::GapJump), "{kinds:?}");
        let grid = world(2.0, 3.2, 0.75, 0.0, &[]);
        assert!(way_across(&grid, 2.0, 3.2).is_none());
    }

    /// The gap links read back from a file as written, and every query
    /// over them agrees: links in and out, the way back of a search.
    #[test]
    fn gap_links_are_written_read_and_walked_both_ways() {
        let grid = world(2.0, 2.0, 1.0, 0.0, &[]);
        assert!(!grid.off_links().is_empty());
        let path = std::env::temp_dir().join(format!("gap-links-{}.grid", std::process::id()));
        grid.write(&path, 5).unwrap();
        let back = WalkGrid::read(&path, 5, Body::default()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(back.digest(), grid.digest());
        assert_eq!(back.off_links(), grid.off_links());
        for l in grid.off_links() {
            assert!(grid.links(l.from).any(|(n, k)| n == l.to && k == l.kind));
            assert!(grid.incoming(l.to).any(|(n, k)| n == l.from && k == l.kind));
            assert!(grid.entered_from(l.to, |n| n == l.from));
            assert!(grid.link_cost(l.from, l.to, l.kind).is_finite());
        }
        // A search's ways back over a gap link lead to its take-off.
        let l = grid.off_links()[0];
        let found = grid.path(l.from, l.to).expect("a way");
        assert_eq!(found.nodes, vec![l.from, l.to]);
    }

    /// Without the gap links (the switch's default) a build is the one
    /// before they were made: no off link, the key of [`crate::grid_key`],
    /// and a file with no table for them, read back as written.
    #[test]
    fn a_build_without_gap_links_is_the_one_before_them() {
        let t = world_triangles(2.0, 2.0, 1.0, 0.0);
        let grid = WalkGrid::build(&t, AREA, 0.25, Body::default());
        assert!(grid.off_links().is_empty());
        assert_eq!(grid.digest(), WalkGrid::build_with_links(&t, AREA, 0.25, Body::default(), OffMeshLinks::None).digest());
        let body = Body::default();
        assert_eq!(
            crate::grid_key(&t, AREA, 0.25, body, &[]),
            crate::grid_key_with_links(&t, AREA, 0.25, body, &[], OffMeshLinks::None)
        );
        assert_ne!(
            crate::grid_key(&t, AREA, 0.25, body, &[]),
            crate::grid_key_with_links(&t, AREA, 0.25, body, &[], OffMeshLinks::Gaps)
        );
        let path = std::env::temp_dir().join(format!("no-gap-links-{}.grid", std::process::id()));
        grid.write(&path, 6).unwrap();
        let back = WalkGrid::read(&path, 6, Body::default()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(back.digest(), grid.digest());
        assert!(back.off_links().is_empty());
    }
}
