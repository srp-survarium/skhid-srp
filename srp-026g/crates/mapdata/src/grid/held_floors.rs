//! [A389] Floors only where the client's capsule is held, and the way down from the last held floor as one drop, priced by the
//! client's fall damage ([`super::Body::held_floors`]).
//!
//! The rasteriser makes a floor from any piece of a walkable face in a cell, so a broken edge leaves small floors no body stands
//! on, joined to the ground's last floors by Walk links and leaving by a Drop measured from their own height. Chemical Plant
//! (68, 64), the broken ramp's end (PROVEN): 7 floors on a broken slab (9.56 down
//! to 8.04) behind the ramp's last floors, then Drops of 4.2-5.0 m to the ground at 3.83. In the exe's tick none of the 7 holds
//! a body (7 of 7 end on the ground); walked off at 1 m/s or more the body passes over them and falls 5.3-6.1 m from the
//! ramp's edge; bot 12 fell 6.5 m by the client's count and lost 0.334 of each leg (`fall_damage` 0x2D8220 at 6.5 m). Players
//! go down there too (100 of 126 player worlds at the ramp's end are followed by one 1.5 m+ lower).
//!
//! The rule:
//! 1. A floor at an edge (a side with no Walk link) is kept only where the client's walk tick holds a standing body
//!    ([`crate::motion::rest::holds`]: come down onto its centre from 0.6 m over it, no keys, 2 s): once landed it never drops
//!    more than a step (`Body::step`, `cc_step_height`) off the ground (a body sliding down a steep walked slope stays on the
//!    ground: held). A floor a body falls off is our grid's only, no client's place.
//! 2. The way down stays, as one drop: from each kept floor that had a link onto a taken one, the client's body walked at the
//!    taken floor ([`super::drop_check::walk_drop`]) comes to stand on a floor lower down; the take-off gets an off-mesh drop
//!    walked off ([`LinkKind::GapDrop`], no key) to it, its height the true one (the take-off's to the landing's).
//! 3. A drop is priced by what the client's fall takes ([`fall_damage`], [`FALL_DAMAGE_M`] a pool's loss in the search's
//!    metres, the bots' zone search's own price): a drop the harmless height or less costs nothing more; deeper, the route takes
//!    it only when it pays.

use super::controlled::parallel;
use super::controlled::Stance;
use super::drop_check::{walk_drop, walk_drop_as, DropWalk};
use super::gap::{OffLink, Share, Takeoff};
use super::rest_floors::NAME_HEIGHT_M;
use crate::motion::rest::{held, rest_spot, Hold};
use super::*;
use crate::controller::tick::{LandingGround, Settings};
use crate::controller::ties;
use crate::controller::Collision;

/// `fall_params.harmless_height`, m: a fall no higher hurts nothing (`docs/notes/fall_damage.md`, PROVEN; the bots' drops'
/// own limit, `Body::max_drop`).
pub const HARMLESS_HEIGHT_M: f32 = 5.0;
/// `fall_params.fatal_height`, m: a fall this high or more deals `fatal_damage` whole (`docs/notes/fall_damage.md`, PROVEN).
pub const FATAL_HEIGHT_M: f32 = 10.0;
/// `fall_params.fatal_damage` (the content patch's 1.0, `scripts/content-edit/character.tsv`; `docs/notes/fall_damage.md`).
pub const FATAL_DAMAGE: f32 = 1.0;
/// `fall_params.gravity`, m/s^2 (`docs/notes/fall_damage.md`, PROVEN).
const GRAVITY: f32 = 9.8;
/// The share of a foot's blunt hit that goes to pain (`docs/notes/fall_damage.md`: foot blunt -> leg x 1, pain x 0.8; PROVEN on
/// bot 12's fall: 0.5348 pain = 2 x 0.3342 x 0.8).
const PAIN_PER_FOOT: f32 = 0.8;
/// A pool's loss in the route search's metres: the bots' zone search's price of damage (`bots::zone_search::DAMAGE_M`, "any
/// damage outweighs any detour the grid has"), so a hurting drop is taken only where no harmless way is near.
pub const FALL_DAMAGE_M: f32 = 1_000.0;

/// The client's fall damage to each foot for a fall of `height` m (`fall_damage` 0x2D8220, `docs/notes/fall_damage.md`): the
/// landing speed v = sqrt(2 g h); nothing up to the harmless height's speed, `fatal_damage` at the fatal height's, linear in v
/// between.
pub fn fall_damage(height: f32) -> f32 {
    let v = |h: f32| (2.0 * GRAVITY * h.max(0.0)).sqrt();
    let (safe, fatal) = (v(HARMLESS_HEIGHT_M), v(FATAL_HEIGHT_M));
    (FATAL_DAMAGE * (v(height) - safe) / (fatal - safe)).clamp(0.0, FATAL_DAMAGE)
}

/// [S6] The speed a body walked off a ledge lands at after a drop of `height` m, m/s: the client's whole ticks
/// (`step_down` 0x7E1B0, PROVEN, `docs/notes/fall_damage.md` "One tick is 0.05 s"; the split ticks fixed by patch 72): while
/// slower than `on_ground_max_vertical_speed` (2.0 m/s, `startup.cfg`) a tick goes down `additional_down_speed` (0.05 m),
/// else by its speed for the tick; each tick adds `gravity` x 0.05 s; the landing is the tick that reaches the floor, at the
/// speed it started with. A drop of 8 m lands at 12.74 m/s (the note's table). A jump off a ledge lands faster (its clip's
/// end speed, the note's "a jump off a ledge"): this is the walk-off's, the least a drop's fall is.
pub fn walk_off_landing_speed(height: f32) -> f32 {
    let s = Settings::LIVE;
    let (mut speed, mut fallen) = (0.0f32, 0.0f32);
    // At most fatal_height's ticks and some (a drop past it lands over the fatal speed).
    for _ in 0..200 {
        let down = if speed < s.on_ground_max_vertical_speed { s.additional_down_speed } else { speed * FALL_TICK_S };
        if fallen + down >= height {
            return speed;
        }
        fallen += down;
        speed += GRAVITY * FALL_TICK_S;
    }
    speed
}

/// [S6] The walk speeds a held floor's drop is also walked off at for its landing's speed ([`walk_drop`] walks the client's
/// cap, 3.5 m/s): the exe review of #1969's slow run (1.4 m/s: a 0.05 m slide over a 2 m ledge's rim on 3 ticks that still
/// find ground, against 0.008 m on one at 3.5 m/s). The least landing is kept.
pub const LANDING_WALKS_MPS: [f32; 1] = [1.4];

/// [S6] A drop's landing speed as stored ([`WalkGrid::drop_landings`]): cm/s down, rounded down, so it never overstates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LandingSpeed(u16);

impl LandingSpeed {
    pub fn of_mps(speed: f32) -> Self {
        Self((speed.max(0.0) * 100.0).floor().min(f32::from(u16::MAX)) as u16)
    }

    pub fn mps(self) -> f32 {
        f32::from(self.0) / 100.0
    }

    pub(super) fn centimetres(self) -> u16 {
        self.0
    }

    pub(super) fn from_centimetres(cm: u16) -> Self {
        Self(cm)
    }
}

/// [S6] The pain of a fall that lands at `speed` m/s ([`fall_hit`] by the stored landing, [`PAIN_PER_FOOT`] of each foot's).
pub fn landing_pain(speed: f32, fall_scale: f32) -> f32 {
    2.0 * PAIN_PER_FOOT * fall_hit(speed, fall_scale)
}

/// [S6] Whether a landing at `speed` m/s hurts at all: over the harmless height's speed ([`fall_hit`]'s lower bound; the scale
/// only multiplies the hit, so this holds for every body).
pub fn landing_hurts(speed: f32) -> bool {
    fall_hit(speed, 1.0) > 0.0
}

/// [S6] The landings of a walk-off that hurt the body, m/s down: the hardest (`most`, stored even when it hurts nothing), and a
/// second landing of the same walk that hurts too (`also`). The client deals each landing its own two foot hits
/// (`on_physical_controller_landing` 0x2D8220 runs on every landing), and nothing gives the pain back between them: a pool
/// regenerates only after its delay since its last damaging hit (`damage_model.md`, 0x32A547..0x32A551: `regeneration_timeout`
/// 8 s, at least 3.5 s with Metabolism's 2.5 s and the Regeneration booster's 2 s off), and a walk's landings all lie within
/// [`super::drop_check::walk_drop`]'s landing window (2 s after the feet leave the take-off's level). So the pains add up.
/// [item 2] A landing on ground too steep to stand on keeps the body's speed along the face (`docs/notes/fall_damage.md`
/// "steep slopes": a steep roof can hurt twice, and the slide's bottom again), so a walk may land hurting three times; the two
/// hardest are kept and a third's pain is left out, which can only leave a drop open, never close one. (Off walkable ground
/// alone a third cannot fit the window: a hurting fall from rest takes 22 of the client's ticks, a fall of 5 m landing on the
/// 21st at 9.80 m/s under the harmless 9.90 m/s, and the window is 47 ticks from the first fall's start, 7 to go 0.4 m down
/// then 40.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landings {
    pub most: f32,
    pub also: Option<f32>,
}

impl Landings {
    /// No landing yet.
    pub const NONE: Self = Self { most: 0.0, also: None };

    /// One landing's speed.
    pub fn one(speed: f32) -> Self {
        Self { most: speed, also: None }
    }

    /// With a landing at `speed` m/s added: the hardest stays `most`; of the others, the hardest that hurts is `also`.
    pub fn and(self, speed: f32) -> Self {
        let (most, other) = if speed > self.most { (speed, self.most) } else { (self.most, speed) };
        let also = [self.also, landing_hurts(other).then_some(other)].into_iter().flatten().reduce(f32::max);
        Self { most, also }
    }

    /// The landings a body's fall is judged by: both when `second` lets the second add ([`super::SecondLanding::Adds`]), else
    /// the hardest alone.
    pub fn judged(self, second: super::SecondLanding) -> Self {
        match second {
            super::SecondLanding::Adds => self,
            super::SecondLanding::HardestOnly => Self { also: None, ..self },
        }
    }

    /// The landings' pain for a body: [`landing_pain`] of each of the [`Self::judged`] ones, summed.
    pub fn pain(self, fall_scale: f32, second: super::SecondLanding) -> f32 {
        let judged = self.judged(second);
        landing_pain(judged.most, fall_scale) + judged.also.map_or(0.0, |v| landing_pain(v, fall_scale))
    }

    /// The lesser of two walks' landings: by the summed hit (scale-free, [`fall_hit`] at scale 1), then by the hardest
    /// landing.
    pub fn least(self, other: Self) -> Self {
        let key = |l: Self| (fall_hit(l.most, 1.0) + l.also.map_or(0.0, |v| fall_hit(v, 1.0)), l.most);
        if key(other) < key(self) { other } else { self }
    }

    /// The speeds as stored ([`LandingSpeed`], rounded down): one row, or two when a second landing hurts.
    pub(super) fn rows(self) -> impl Iterator<Item = LandingSpeed> {
        std::iter::once(LandingSpeed::of_mps(self.most)).chain(self.also.map(LandingSpeed::of_mps))
    }

    /// From a drop's stored rows (one or two, [`Self::rows`]); `None` with none.
    pub(super) fn of_rows(rows: impl Iterator<Item = LandingSpeed>) -> Option<Self> {
        let mut speeds = rows.map(LandingSpeed::mps);
        let first = speeds.next()?;
        Some(speeds.fold(Self::one(first), |l, v| {
            let (most, other) = if v > l.most { (v, l.most) } else { (l.most, v) };
            Self { most, also: Some(l.also.map_or(other, |a| a.max(other))) }
        }))
    }
}

/// [item 2] A walk-off's landings ([`super::drop_check::DropWalk::LandsAt`]): every landing the client counts (`all`, on
/// walkable ground and on steep ground, [`LandingGround`]), and of them those on walkable ground (`walkable`), all a build counted
/// before DROP 0x5067_0009, kept for the build's log of the drops a steep landing closes ([`SteepClosed`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landed {
    pub all: Landings,
    pub walkable: Landings,
}

impl Landed {
    /// No landing yet.
    pub const NONE: Self = Self { all: Landings::NONE, walkable: Landings::NONE };

    /// With a landing on `ground` at `speed` m/s added.
    pub fn and(self, ground: LandingGround, speed: f32) -> Self {
        let walkable = match ground {
            LandingGround::Walkable => self.walkable.and(speed),
            LandingGround::Steep | LandingGround::Stopped => self.walkable,
        };
        Self { all: self.all.and(speed), walkable }
    }

    /// The lesser of two walks' landings, by what counts ([`Landings::least`] of `all`; `self` on a tie).
    pub fn least(self, other: Self) -> Self {
        if self.all.least(other.all) == self.all { self } else { other }
    }
}

/// [item 2] A full pain pool (`docs/notes/damage_model.md`: the pain pool 1.0, lethal at 0): what the build's log of the
/// drops a steep landing closes judges by ([`SteepClosed`]); the route search judges each body by its own pool.
const FULL_POOL: f32 = 1.0;

/// [item 2] A held floor's drop that its steep landings close for a full pool ([`FULL_POOL`], the stock fall scale, both
/// landings added): lethal by every landing the walk counts, not by its walkable landings alone. For the build's log, with
/// what re-walks it from data: the take-off, the point the walk aimed at (the taken floor next to it, which the built grid no
/// longer holds), and the landing floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteepClosed {
    pub from: Vec3,
    pub aim: Vec3,
    pub to: Vec3,
    pub landed: Landed,
}

impl SteepClosed {
    /// The drop when its steep landings close it ([`Self`]).
    pub(super) fn of(from: Vec3, aim: Vec3, to: Vec3, landed: Landed) -> Option<Self> {
        let pain = |l: Landings| l.pain(1.0, super::SecondLanding::Adds);
        (pain(landed.all) >= FULL_POOL && pain(landed.walkable) < FULL_POOL).then_some(Self { from, aim, to, landed })
    }
}

/// [S6] The client's tick, s (`docs/notes/fall_damage.md`, PROVEN: the lockstep's 50 ms).
const FALL_TICK_S: f32 = 0.05;

/// [S6] The hit to each foot of a landing at `speed` m/s (`on_physical_controller_landing` 0x2D8220): over the fatal height's
/// speed `fatal_damage` x the scale, over the harmless height's linear in the speed up to it, else nothing (the speeds
/// `sqrt(2 g h)` of `harmless_height` and `fatal_height`, the loader 0x2D6600). `fall_scale`: `max(0, 1 + modifier 30)`
/// (`apply_modifier` 0x2D5AE0, called at 0x2D82C8 with `fatal_damage` +314h and index 30).
pub fn fall_hit(speed: f32, fall_scale: f32) -> f32 {
    let v = |h: f32| (2.0 * GRAVITY * h).sqrt();
    let (safe, fatal) = (v(HARMLESS_HEIGHT_M), v(FATAL_HEIGHT_M));
    let whole = FATAL_DAMAGE * fall_scale;
    if speed > fatal {
        whole
    } else if speed > safe {
        whole * (speed - safe) / (fatal - safe)
    } else {
        0.0
    }
}

/// [S6] The pain a walk-off drop of `height` m takes at the least ([`walk_off_landing_speed`], [`fall_hit`]): two foot hits,
/// each blunt, of which [`PAIN_PER_FOOT`] goes to pain (`human_hit_params` feet `bdb_coeff`, `docs/notes/hand-kill.md`; the
/// hits right foot then left foot through the player's hit 0x2D9AE0, type 1 at 0x2D8348, no source; no armour stops a blunt
/// hit, `docs/notes/armour-params.md`: no piece lists `blunt`). A pain pool emptied is death (`on_affect` 0x2DA480; `hurt >=
/// pain` the exe's own clamp, 0x32A25A..0x32A28B). The fall is counted from [`RIM_SLIDE_M`] under the ledge: the body slides
/// that far over the rim on ticks that still find ground before it falls, so a drop just past a tick's boundary lands a
/// tick's speed slower than the ledge's height alone gives (the exe review of #1969's run); counting from there never
/// overstates the pain.
pub fn fall_pain(height: f32, fall_scale: f32) -> f32 {
    2.0 * PAIN_PER_FOOT * fall_hit(walk_off_landing_speed((height - RIM_SLIDE_M).max(0.0)), fall_scale)
}

/// [S6] The pain of a drop `height` m below the take-off taken by a jump whose clip ends at `end` ([`super::JumpEnd`]), at the
/// least the client takes: the fall starts at the clip's end, `end.rise` over the take-off, at its descent `end.descent`
/// (`end_jump` 0x7F050 keeps the downward speed; the jump's own landing never hurts, `step_jump_down` 0x7D0F0 has no
/// callback: a drop the clip's end is not over is no fall). Two readings of the air after a jump's end: the reckoning's
/// whole ticks (gravity after the move, `step_down` 0x7E1B0) and the note's air step (`(|v| + 0.49) x 0.05` a tick, 91 of 91
/// traced, `docs/notes/fall_damage.md`), the landing at the tick's starting speed; the lower landing speed of the two is
/// taken, so the pain is never overstated.
pub fn jumped_fall_pain(height: f32, end: super::JumpEnd, fall_scale: f32) -> f32 {
    let fall = height + end.rise;
    if fall <= 0.0 {
        return 0.0;
    }
    let s = Settings::LIVE;
    let land = |gravity_first: bool| {
        let (mut speed, mut fallen) = (end.descent.max(0.0), 0.0f32);
        for _ in 0..200 {
            let down = if gravity_first {
                (speed + GRAVITY * FALL_TICK_S) * FALL_TICK_S
            } else if speed < s.on_ground_max_vertical_speed {
                s.additional_down_speed
            } else {
                speed * FALL_TICK_S
            };
            if fallen + down >= fall {
                return speed;
            }
            fallen += down;
            speed += GRAVITY * FALL_TICK_S;
        }
        speed
    };
    2.0 * PAIN_PER_FOOT * fall_hit(land(false).min(land(true)), fall_scale)
}

/// [S6] How far a body walked off a ledge slides down over its rim on ticks that still find ground, before its fall begins,
/// m: the most of the exe review of #1969's two runs of a 2 m ledge (0.05 m on 3 ticks walked off at 1.4 m/s; 0.008 m on one
/// at 3.5 m/s). It depends on the walk-off speed; the larger slide errs open: at the walk cap a drop of 8.01-8.04 m that
/// kills from a full pool stays open.
const RIM_SLIDE_M: f32 = 0.05;

/// What a drop of `height` m costs a route, m: the pain the fall takes (both feet, [`PAIN_PER_FOOT`] of each foot's hit) at
/// [`FALL_DAMAGE_M`] a pool's loss; 0 for a harmless one.
pub fn fall_cost_m(height: f32) -> f32 {
    2.0 * PAIN_PER_FOOT * fall_damage(height) * FALL_DAMAGE_M
}

/// [R2 F3] How far off a floor's centre the ring's starts are, m: the exe check's ring (Mamayev Kurgan R2, 2026-11-15).
const RING_M: f32 = 0.15;
/// The ring's starts.
const RING_WAYS: usize = 8;
/// [tie-safe] How many orders of the world's parts and faces a held floor's test and its way down are played in where they
/// meet a tie that turns on the order ([`ties::settled`]): the content's, that turned round, and six fixed shuffles of it.
/// The pass is seconds of a build; the two orders the other passes play reached 72-76 % of the floors that another order
/// (the trees') held otherwise on level_08 and level_04.
const HELD_ORDERS: u8 = 8;

/// What [`WalkGrid::drop_unheld`] did ([`super::BuildStats`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldStats {
    /// Edge floors tested (the rest are held at the centre: by a rest there, or by a jam, the body held still where it was put:
    /// [`WalkGrid::drop_unheld`]) …
    pub tested: usize,
    /// … and taken: no body stays on them.
    pub taken: usize,
    /// … kept by the ring alone: a body come down on the centre falls, one come down a little off it rests on the floor.
    pub by_ring: usize,
    /// The drops made from the last held floors (rule 2) …
    pub drops: usize,
    /// … of them deeper than the harmless height (priced by the fall's damage).
    pub hurting: usize,
    /// … and not made: their take-off is a floor no body gets to from the seeds or spawns (a roof's edge).
    pub unreached: usize,
    /// [item 2] The drops a steep landing closes for a full pool ([`SteepClosed`], each logged).
    pub steep_closed: usize,
}

/// One play of an edge floor's test ([`WalkGrid::held_floor`]) in one order of the world's parts and faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeldPlay {
    /// A body stays on the floor: come down on its centre, or (`by_ring`) only come down a little off it.
    Held { by_ring: bool },
    /// The body is kept still where it was put, on no ground ([`Hold::Jammed`]), and no ring start rests on the floor.
    Jammed,
    /// The body falls off ([`Hold::Fell`]), and no ring start rests on the floor.
    Fell,
}

impl HeldPlay {
    fn holds(self) -> bool {
        matches!(self, HeldPlay::Held { .. })
    }

    /// Whether the orders differ on the floor: one holds a body and another does not.
    fn differ(plays: &ties::Plays<HeldPlay>) -> bool {
        plays.others.iter().any(|o| o.holds() != plays.first.holds())
    }

    /// The floor's answer over its plays (held, and whether by the ring alone), and for a floor the orders differ on
    /// whether it is kept. Where no order plays otherwise the answer is the play's: held, or not (a jam with no order
    /// holding the body is no floor's hold). Where they differ, a floor is taken only for a fall: not held where a body
    /// falls off it in any order, held where the orders that do not hold it only keep the body still where it was put
    /// (by the ring alone where every order that holds it does so).
    fn settled(plays: &ties::Plays<HeldPlay>) -> ((bool, bool), Option<bool>) {
        if !Self::differ(plays) {
            return match plays.first {
                HeldPlay::Held { by_ring } => ((true, by_ring), None),
                HeldPlay::Jammed | HeldPlay::Fell => ((false, false), None),
            };
        }
        let all = || std::iter::once(&plays.first).chain(&plays.others);
        match all().any(|p| *p == HeldPlay::Fell) {
            true => ((false, false), Some(false)),
            false => ((true, all().all(|p| *p != HeldPlay::Held { by_ring: false })), Some(true)),
        }
    }
}

impl WalkGrid {
    /// Whether the edge floor `a` holds a body, and whether only by the ring ([`Self::drop_unheld`]'s rule 1).
    ///
    /// [tie-safe] Played in [`HELD_ORDERS`] orders where the test meets a tie that turns on the order ([`ties::played_all`]): a
    /// tied floor is taken only for a fall. One a body falls off in any order ([`HeldPlay::Fell`]) is not held; one it falls
    /// off in none is held where any order holds it, an order that only keeps the body wedged where it was put
    /// ([`HeldPlay::Jammed`]) claiming nothing against it (a jam is no fall, as at the centre: [`Self::drop_unheld`]).
    /// level_05 TDM, the 282 floors the orders differ on: some order falls on 258; on 24 every other order only jams, two of
    /// them the floors of a squeeze at (-15.5, 4.55, 2.5) that 6 % of the map's routes cross.
    fn held_floor(&self, world: &Collision, s: &Settings, a: usize) -> (bool, bool) {
        let plays = ties::played_all(ties::Site::Held, HELD_ORDERS, || self.held_floor_played(world, s, a), HeldPlay::differ);
        let (answer, tied) = HeldPlay::settled(&plays);
        if let Some(kept) = tied {
            ties::note_kept(ties::Site::HeldKept, kept);
        }
        answer
    }

    /// [`Self::held_floor`]'s test as played once, in the thread's order.
    fn held_floor_played(&self, world: &Collision, s: &Settings, a: usize) -> HeldPlay {
        let step = self.body.step;
        let p = self.position(a as NodeId);
        let room = self.ceiling[a] - self.height[a] - self.body.stand_height;
        let not_held = match held(world, s, p, room, step) {
            Hold::Held => return HeldPlay::Held { by_ring: false },
            Hold::Jammed => HeldPlay::Jammed,
            Hold::Fell => HeldPlay::Fell,
        };
        let ring_start = |k: usize| {
            let t = k as f32 * std::f32::consts::TAU / RING_WAYS as f32;
            p + Vec3::new(RING_M * t.cos(), 0.0, RING_M * t.sin())
        };
        // A start that stays inside steep faces is kept in its pose by both ticks and reads as a rest; from 0.6 m over the
        // floor such a rest is refused by the name's height, but under a low roof the start is that close (the exe review of
        // #1914, Mamayev Kurgan F1/F2: 10 and 15 of 16 ring starts inside the rock). No ring there.
        let ring = room >= NAME_HEIGHT_M
            && (0..RING_WAYS).any(|k| {
                rest_spot(world, s, ring_start(k), room).is_some_and(|rest| {
                    let named = self
                        .floors_near(rest, self.body.radius)
                        .filter(|&f| self.stand_gap(f, rest.y) <= NAME_HEIGHT_M)
                        .min_by(|&f, &g| self.position(f).distance_xz(rest).total_cmp(&self.position(g).distance_xz(rest)));
                    named == Some(a as NodeId)
                })
            });
        if ring {
            return HeldPlay::Held { by_ring: true };
        }
        // [tie-safe] A jam at the centre is the floor's only where no start a little off it falls: a body come down beside
        // the wedge that drops off is a fall of this order's, under a low roof too (where the ring above is not asked). No
        // order plays otherwise where this matters not: a jam and a fall alike are not held ([`HeldPlay::settled`]).
        match not_held {
            HeldPlay::Jammed if (0..RING_WAYS).any(|k| held(world, s, ring_start(k), room, step) == Hold::Fell) => HeldPlay::Fell,
            other => other,
        }
    }

    /// [`super::Body::held_floors`] (module documentation): takes the edge floors no body stays on and returns the drops from
    /// the last held floors as (take-off, landing) positions, to be made off-mesh links once the floors are renumbered.
    pub(super) fn drop_unheld(&mut self, wide: &mut Wide, world: &Collision, s: &Settings) -> (HeldStats, Vec<(Vec3, Vec3, Landings)>, Vec<SteepClosed>) {
        let n = self.len();
        let step = self.body.step;
        let edge: Vec<usize> = (0..n)
            .filter(|&a| (0..DIRS.len()).any(|d| wide.links[a][d] == NONE || wide.kinds[a][d] != LinkKind::Walk))
            .collect();
        // Held at its centre ([`holds`]), else [R2 F3] where a body brought down a little off the centre rests on the floor: a
        // narrow stand on a rock's edge drops a body come down on its centre but keeps one that lands beside it (the exe's tick,
        // Mamayev Kurgan (-22.851, 32.311, 122.125): from 0.6 m over the centre it falls 1.95 m; from 0.6 m over a point 0.15 m
        // off it rests 0.14 m from the centre and 0.10 m over it, as a body from over the sliver beside does). The ring is the
        // exe check's: [`RING_M`] out, 8 ways; a rest counts for the floor when the floor names it (within the capsule's radius
        // across and [`NAME_HEIGHT_M`] in height) before any other floor does (a start toward a held neighbour lands on that
        // neighbour, which keeps nothing here).
        //
        // Held at the centre includes held by a jam: a body that never comes under its start stays where it was put, and
        // `holds` counts it held (it never falls). That is the exe's: on 20 such floors sampled from the 65,051 the 16 bench maps
        // hold only so, the exe's tick (the exactness rig, its ray on the one object hit) drops a standing body more than a step
        // on none; where this pass's ring fails (14 of them) the exe's body holds on 6, is held still on 6 (a blocked steep-slope
        // or low-ceiling slide) and is lifted onto the surface 0.6 m over on 2 (rig/s7-20261114/heldjam-20261116.tsv; #2102's
        // own-point test on the exe stands 11 of the 14, heldjam-stands-20261116.tsv). So a jam is no fall: it does not go on to
        // the ring, which would take floors the exe's body stays on.
        //
        // [tie-safe] Settled ([`Self::held_floor`]).
        let held: Vec<(bool, bool)> = parallel(&edge, |&a| self.held_floor(world, s, a));
        let mut alive = vec![true; n];
        for (&a, &(ok, _)) in edge.iter().zip(&held) {
            alive[a] = ok;
        }
        let mut stats = HeldStats {
            tested: edge.len(),
            taken: held.iter().filter(|h| !h.0).count(),
            by_ring: held.iter().filter(|h| h.1).count(),
            ..HeldStats::default()
        };
        if stats.taken == 0 {
            return (stats, Vec::new(), Vec::new());
        }
        // Rule 2: from each kept floor with a link onto a taken one, where the client's body walked at it stands.
        let ways: Vec<(usize, usize)> = (0..n)
            .filter(|&a| alive[a])
            .flat_map(|a| (0..DIRS.len()).map(move |d| (a, d)))
            .filter(|&(a, d)| wide.links[a][d] != NONE && !alive[wide.links[a][d] as usize])
            .collect();
        let start = self.body.walk_start();
        // [tie-safe] Settled as the floors are: a way down that lands otherwise in another order of a tie's contacts is no drop.
        let lands_in_order = |a: usize, d: usize| {
            let (from, to) = (self.position(a as NodeId), self.position(wide.links[a][d]));
            match walk_drop(world, s, start, from, to) {
                DropWalk::LandsAt(feet, landings) => self
                    .locate_within(feet, 0.5, 0.2)
                    .filter(|&b| alive[b as usize] && self.height[b as usize] < from.y - step && (self.height[b as usize] - feet.y).abs() <= 0.2)
                    .map(|b| {
                        // [S6] The landings, the least of the walk-offs at the walk's speeds ([`LANDING_WALKS_MPS`],
                        // [`Landings::least`]): a slower walk slides farther over the rim and may land a tick slower.
                        let slow = LANDING_WALKS_MPS
                            .into_iter()
                            .filter_map(|v| match walk_drop_as(world, s, start, Stance::Standing, v, from, to) {
                                DropWalk::LandsAt(_, slower) => Some(slower),
                                _ => None,
                            })
                            .fold(landings, Landed::least);
                        (self.position(b), slow, to)
                    }),
                _ => None,
            }
        };
        let lands = parallel(&ways, |&(a, d)| ties::settled(ties::Site::HeldDrop, HELD_ORDERS, || lands_in_order(a, d), |_, _| None));
        // Each (take-off, landing) pair once, by its least walk ([`Landed::least`]), with the point that walk aimed at.
        let mut walked: Vec<(Vec3, Vec3, Landed, Vec3)> = Vec::new();
        for (&(a, _), to) in ways.iter().zip(lands) {
            if let Some((to, landed, aim)) = to {
                let from = self.position(a as NodeId);
                match walked.iter_mut().find(|(f, t, _, _)| *f == from && *t == to) {
                    Some(drop) => {
                        if drop.2.least(landed) != drop.2 {
                            (drop.2, drop.3) = (landed, aim);
                        }
                    }
                    None => walked.push((from, to, landed, aim)),
                }
            }
        }
        let steep_closed: Vec<SteepClosed> =
            walked.iter().filter_map(|&(from, to, landed, aim)| SteepClosed::of(from, aim, to, landed)).collect();
        stats.steep_closed = steep_closed.len();
        let drops: Vec<(Vec3, Vec3, Landings)> = walked.into_iter().map(|(from, to, landed, _)| (from, to, landed.all)).collect();
        stats.drops = drops.len();
        stats.hurting = drops.iter().filter(|(f, t, _)| f.y - t.y > HARMLESS_HEIGHT_M).count();
        self.held_taken = (0..n).filter(|&a| !alive[a]).map(|a| self.position(a as NodeId)).collect();
        self.compact(wide, &alive);
        (stats, drops, steep_closed)
    }

    /// The drops of [`Self::drop_unheld`] made off-mesh walk-offs in `wide.off` (kept sorted), where the take-off is a floor a
    /// body gets to from `seeds` or `spawns` over `wide`'s links and has no link to the landing yet. Returns the drops not made
    /// for an unreached take-off: a drop out of a region no body gets into would make the region lead in, and the build would
    /// keep it (School: 12,862 falls of 10 m or more off roofs, 976,594 roof floors kept).
    pub(super) fn add_unheld_drops(&self, wide: &mut Wide, drops: &[(Vec3, Vec3, Landings)], seeds: &[Vec3], spawns: &[Vec3]) -> usize {
        if drops.is_empty() {
            return 0;
        }
        let reached = self.reached_floors(wide, seeds, spawns);
        let mut unreached = 0;
        let mut made: std::collections::HashSet<(NodeId, NodeId)> = std::collections::HashSet::new();
        for &(from, to, landings) in drops {
            let (Some(a), Some(b)) = (self.locate_within(from, 0.01, 0.01), self.locate_within(to, 0.01, 0.01)) else { continue };
            if !reached[a as usize] {
                unreached += 1;
                continue;
            }
            if wide.out(a as usize).any(|x| x == b) {
                continue;
            }
            wide.off.push(OffLink { from: a, to: b, kind: LinkKind::GapDrop, press: Takeoff::WalkOff, share: Share::UNFLOWN, walk: None, aim: super::gap::Aim::STRAIGHT, way: None });
            // [S6] Its landings, for the search's fall gate ([`WalkGrid::drop_landings`]): one row, two when a second hurts. A
            // drop made twice keeps its first rows.
            if made.insert((a, b)) {
                wide.drop_speed.extend(landings.rows().map(|v| (a, b, v)));
            }
        }
        wide.off.sort_by_key(|l| (l.from, l.to));
        wide.off.dedup_by_key(|l| (l.from, l.to));
        wide.drop_speed.sort_by_key(|&(a, b, v)| (a, b, v.centimetres()));
        unreached
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [S6] A walk's landings: the hardest is kept, a second that hurts is kept beside it and its pain added, a harmless one
    /// adds nothing; the least of two walks is the one with the smaller summed hit; the stored rows give the landings back
    /// (rounded down to the cm/s).
    #[test]
    fn a_second_hurting_landing_adds_its_pain() {
        let (soft, hard, harder) = (3.0f32, walk_off_landing_speed(6.0), walk_off_landing_speed(6.5));
        assert!(!landing_hurts(soft) && landing_hurts(hard) && landing_hurts(harder));
        let one = Landings::NONE.and(soft).and(harder);
        assert_eq!(one, Landings { most: harder, also: None }, "a harmless landing is not kept");
        let two = Landings::NONE.and(hard).and(harder).and(soft);
        assert_eq!(two, Landings { most: harder, also: Some(hard) });
        let adds = super::super::SecondLanding::Adds;
        assert!((two.pain(1.0, adds) - (landing_pain(harder, 1.0) + landing_pain(hard, 1.0))).abs() < 1e-6);
        assert!(two.pain(1.0, adds) > one.pain(1.0, adds));
        // [the exe review of #2025] A drug course giving pain back: the hardest alone.
        assert_eq!(two.pain(1.0, super::super::SecondLanding::HardestOnly), landing_pain(harder, 1.0));
        assert_eq!(one.least(two), one);
        assert_eq!(two.least(one), one);
        let back = Landings::of_rows(two.rows()).expect("rows");
        assert!(back.most <= two.most && two.most - back.most < 0.01, "{back:?}");
        assert!(back.also.is_some_and(|v| v <= hard && hard - v < 0.01), "{back:?}");
        assert_eq!(Landings::of_rows(one.rows()).map(|l| l.also), Some(None));
        assert_eq!(Landings::of_rows(std::iter::empty()), None);
    }

    /// [S6] The walk-off fall by the client's whole ticks lands as the note's tick table has it (`docs/notes/fall_damage.md`
    /// "Walking or sprinting off": 4 m 8.8 m/s 0; 6 m 10.8, 0.21; 8 m 12.7, 0.69; 10 m 14.2, 1.0). Counted from the rim's
    /// slide ([`RIM_SLIDE_M`]), a full pain pool (1.0) is emptied from 8.05 m (1.6 x 0.69) and not at 8.00 m (1.6 x 0.57), nor
    /// at 7 m; the fall-damage skill's x0.7 saves the 8.1 m drop.
    #[test]
    fn a_walk_off_fall_hurts_by_the_clients_ticks() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(walk_off_landing_speed(4.0), 8.82) && fall_pain(4.0, 1.0) == 0.0);
        assert!(near(walk_off_landing_speed(6.0), 10.78) && near(fall_hit(walk_off_landing_speed(6.0), 1.0), 0.21));
        assert!(near(walk_off_landing_speed(8.0), 12.74) && near(fall_hit(walk_off_landing_speed(8.0), 1.0), 0.69));
        assert!(near(fall_hit(walk_off_landing_speed(10.0), 1.0), 1.0));
        assert!(fall_pain(8.1, 1.0) >= 1.0 && fall_pain(8.0, 1.0) < 1.0 && fall_pain(7.0, 1.0) < 1.0);
        assert!(fall_pain(8.1, 0.7) < 1.0, "{}", fall_pain(8.1, 0.7));
        // [S6] A jumped drop falls from its clip's end at its descent: the note's "a jump off a ledge" (5.5453 m/s, counted
        // from where the clip ends) is lethal from a full pool from about 7.1 m, where a walk-off is not.
        let end = crate::grid::JumpEnd { rise: 0.0, descent: 5.5453 };
        assert!(jumped_fall_pain(7.3, end, 1.0) >= 1.0 && fall_pain(7.3, 1.0) < 1.0, "{}", jumped_fall_pain(7.3, end, 1.0));
        assert!(jumped_fall_pain(6.5, end, 1.0) < 1.0);
        // Over the clip's end the jump lands in its clip: no fall.
        assert_eq!(jumped_fall_pain(-0.5, crate::grid::JumpEnd { rise: 0.35, descent: 5.5 }, 1.0), 0.0);
    }

    /// The fall rule's table (`docs/notes/fall_damage.md`, fatal_damage 1.0): nothing to 5 m, 0.23 at 6 m, 0.44 at 7 m, 1.0 from
    /// 10 m; bot 12's 6.48 m (v 11.27) 0.334.
    #[test]
    fn a_fall_hurts_as_the_clients_rule_says() {
        assert_eq!(fall_damage(4.9), 0.0);
        assert_eq!(fall_damage(5.0), 0.0);
        assert!((fall_damage(6.0) - 0.23).abs() < 0.01, "{}", fall_damage(6.0));
        assert!((fall_damage(7.0) - 0.44).abs() < 0.01, "{}", fall_damage(7.0));
        assert!((fall_damage(6.48) - 0.334).abs() < 0.003, "{}", fall_damage(6.48));
        assert_eq!(fall_damage(12.0), 1.0);
        assert_eq!(fall_cost_m(5.0), 0.0);
    }

    use crate::grid::{OffMeshLinks, STANDING_JUMP_M};
    use crate::{Triangle, WalkerBehaviour};

    fn quad(x0: f32, x1: f32, y: f32) -> [Triangle; 2] {
        let (a, b, c, d) = (Vec3::new(x0, y, 0.0), Vec3::new(x1, y, 0.0), Vec3::new(x1, y, 4.0), Vec3::new(x0, y, 4.0));
        let walker = WalkerBehaviour::BySlope;
        [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
    }

    fn face_x(x: f32, y0: f32, y1: f32) -> [Triangle; 2] {
        let (a, b, c, d) = (Vec3::new(x, y0, 0.0), Vec3::new(x, y0, 4.0), Vec3::new(x, y1, 4.0), Vec3::new(x, y1, 0.0));
        let walker = WalkerBehaviour::BySlope;
        [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
    }

    /// Ground at 0 (x 0-10), a deck 6 m high to x 4.99, and a strip 0.05 m wide 0.4 m under the deck's edge (x 5-5.05): the
    /// grid walks onto the strip, and the client's body set on it is held by the deck's rim (it rests at 5.975 over the strip's
    /// cell): a floor a body stays on, kept, and no drop is made for it.
    #[test]
    fn a_floor_the_body_is_held_on_stays() {
        let mut t = quad(0.0, 10.0, 0.0).to_vec();
        t.extend(quad(0.0, 4.99, 6.0));
        t.extend(face_x(4.99, 0.0, 6.0));
        t.extend(quad(5.0, 5.05, 5.6));
        let build = |on: bool| {
            let body = Body { held_floors: on, exe_collision: true, start_witness: true, max_jump: STANDING_JUMP_M, ..Body::client() };
            WalkGrid::build_with_links(&t, [0.0, 0.0, 10.0, 4.0], 0.25, body, OffMeshLinks::Gaps)
        };
        let strip = |g: &WalkGrid| g.floors_in([5.0, 0.5, 5.25, 3.5]).filter(|&f| (g.position(f).y - 5.6).abs() < 0.1).count();
        let (off, on) = (build(false), build(true));
        assert!(strip(&off) > 0, "the rasteriser makes the strip a floor");
        assert_eq!(strip(&on), strip(&off), "held, kept");
        assert!(!on.off_links().iter().any(|l| l.press == Takeoff::WalkOff && on.position(l.to).y.abs() < 0.1 && on.position(l.from).y > 5.0));
    }
}

#[cfg(test)]
mod tie_tests {
    use super::*;
    use crate::grid::tie_fixture::{ground_y, twin_ground, AREA};

    const TILT: f32 = 0.1;

    /// [tie-safe] A tied floor is taken only for a fall ([`HeldPlay::settled`]): held where the orders that do not hold it only
    /// jam the body, by the ring alone where no order holds it at its centre; not held where any order drops it; and a play
    /// no order answers otherwise is its own answer (a jam alone is no hold).
    #[test]
    fn a_tied_floor_is_taken_only_for_a_fall() {
        use HeldPlay::{Fell, Held, Jammed};
        let plays = |first: HeldPlay, others: &[HeldPlay]| ties::Plays { first, others: others.to_vec() };
        let centre = Held { by_ring: false };
        let ring = Held { by_ring: true };
        assert_eq!(HeldPlay::settled(&plays(centre, &[centre, Jammed, centre])), ((true, false), Some(true)));
        assert_eq!(HeldPlay::settled(&plays(Jammed, &[centre, ring])), ((true, false), Some(true)), "the first play is one order of them");
        assert_eq!(HeldPlay::settled(&plays(ring, &[Jammed, ring])), ((true, true), Some(true)));
        assert_eq!(HeldPlay::settled(&plays(centre, &[Jammed, Fell, centre])), ((false, false), Some(false)));
        assert_eq!(HeldPlay::settled(&plays(Fell, &[centre])), ((false, false), Some(false)));
        assert_eq!(HeldPlay::settled(&plays(centre, &[])), ((true, false), None));
        assert_eq!(HeldPlay::settled(&plays(ring, &[ring, ring])), ((true, true), None));
        assert_eq!(HeldPlay::settled(&plays(Jammed, &[Jammed, Fell])), ((false, false), None), "no order holds it");
        assert_eq!(HeldPlay::settled(&plays(Jammed, &[])), ((false, false), None));
    }

    /// [tie-safe] A floor on a ground laid twice (`tie_fixture`): the client's tick holds a body on the face it walks on and
    /// slides it off the one it does not, by which of the two its sweep down met first. Each order alone answers its own way;
    /// the settled test says not held, and counts one play played again and decided. On the ground laid once nothing ties.
    #[test]
    fn a_floor_held_in_one_order_of_a_tie_is_not_held() {
        let body = Body { exe_collision: true, start_witness: true, ..Body::client() };
        let grid = WalkGrid::build(&twin_ground(TILT, 1.0, false), AREA, 0.25, body);
        let (caster, s) = body.controller();
        let world = Collision::build(&twin_ground(TILT, 1.0, true)).with_caster(caster);
        let a = grid.locate(Vec3::new(2.1, ground_y(TILT, 3.1), 3.1), 0.3).expect("a floor on the ground") as usize;
        let plays = [0u8, 1].map(|order| ties::raw(order, || grid.held_floor(&world, &s, a)));
        assert_ne!(plays[0].0, plays[1].0, "the orders part: {plays:?}");
        assert_eq!(ties::counted(ties::Site::Held, || grid.held_floor(&world, &s, a)), ((false, false), 1, 1));
        let once = Collision::build(&twin_ground(TILT, 1.0, false)).with_caster(caster);
        assert_eq!(ties::counted(ties::Site::Held, || grid.held_floor(&once, &s, a)), ((true, false), 0, 0));
    }
}
