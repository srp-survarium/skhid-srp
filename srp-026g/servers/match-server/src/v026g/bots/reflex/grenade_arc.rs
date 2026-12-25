//! Where a grenade comes down: the throw's view traced on the map, weighed by the blast of the thrower and his teammates, and the
//! search for one that lands at the place.

use mapdata::Vec3;

use super::super::arc;
use super::super::kin::forward;
use super::super::tuning::CombatTuning;
use super::super::view::{MatchView, Place, PlaceView, SparedThing};

/// [play 20] The bots' grenade's fuse (`loadouts::BOT_GRENADE`'s
/// `ttl_ms`, from the throw to the blast), ms; none without its config,
/// and then no throw.
pub(super) fn grenade_fuse_ms() -> Option<u32> {
    survarium::v026g::weapons::grenade_named(survarium::v026g::loadouts::BOT_GRENADE.name)
        .map(|g| g.ttl_ms)
}

/// [play 20] A teammate of `me` within `grenade_friend_m` of `at`, now or
/// on his way there: along his velocity for `grenade_lead_s`.
pub(super) fn friend_in_blast(me: &PlaceView, view: &MatchView, at: Vec3, c: &CombatTuning) -> Option<Place> {
    view.spared_by(me.side)
        .filter(|p| p.place != me.place)
        .find(|p| {
            let walk = Vec3::new(p.velocity[0], 0.0, p.velocity[1]) * c.grenade_lead_s;
            nearest_xz(p.feet, p.feet + walk, at) < c.grenade_friend_m
        })
        .map(|p| p.place)
}

/// A thing that `me`'s side spares within the blast of a grenade at `at`.
pub(super) fn thing_in_blast(me: &PlaceView, view: &MatchView, at: Vec3, c: &CombatTuning) -> bool {
    view.things_spared_by(me.side).any(|thing| thing.foot.distance_xz(at) < c.grenade_friend_m)
}

/// The ground distance from `at` to the segment `a`-`b`.
fn nearest_xz(a: Vec3, b: Vec3, at: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let length = dx * dx + dz * dz;
    let s = if length > 0.0 {
        (((at.x - a.x) * dx + (at.z - a.z) * dz) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Vec3::new(a.x + s * dx, at.y, a.z + s * dz).distance_xz(at)
}

/// Bounded lateral step-out out of cover before pulling the grenade pin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ThrowStep {
    pub(super) at: Vec3,
    pub(super) deadline: u32,
}

/// [play 20] Why a throw is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refuse {
    /// No pitch lands it at the place.
    Reach,
    /// The arc meets no ground before the blast.
    Nowhere,
    /// The first contact is on a steep wall beyond the thrower's blast and
    /// nearer than `grenade_wall_m`.
    Wall,
    /// The first contact (a floor, a wall, a ceiling) is within the
    /// thrower's blast.
    Thrower,
    /// The first contact is far from the place.
    Off,
    /// A teammate may be in the blast: his place, and how far his feet are from the landing zone, decimetres (none for
    /// a check that measures no zone).
    Mate(Place, Option<u16>),
    /// A thing that the thrower's side spares may be in the blast.
    Thing,
}

impl Refuse {
    /// The note's reason ("holds a grenade back at (x, y, z): <reason>").
    pub(super) fn why(self) -> String {
        match self {
            Self::Reach => "out of reach".to_owned(),
            Self::Nowhere => "lands nowhere before the blast".to_owned(),
            Self::Wall => "hits a wall near the thrower".to_owned(),
            Self::Thrower => "lands in the thrower's blast".to_owned(),
            Self::Off => "lands off the place".to_owned(),
            Self::Thing => "a thing of its side".to_owned(),
            Self::Mate(mate, None) => format!("teammate {mate}"),
            Self::Mate(mate, Some(dm)) => format!("teammate {mate} ({:.1} m from the landing zone)", f32::from(dm) / 10.0),
        }
    }

    /// The reason's place in [`GrenadeStats::refused`].
    pub(super) fn index(self) -> usize {
        match self {
            Self::Thrower => 0,
            Self::Wall => 1,
            Self::Mate(..) | Self::Thing => 2,
            Self::Reach => 3,
            Self::Nowhere => 4,
            Self::Off => 5,
        }
    }
}

/// [G2] The arc a throw at a place takes: the flat one to it, another pitch
/// at the yaw of the place (a lob, or an arc under what is in the way), or
/// another yaw (an offset of the view from the bearing to the place) with a
/// pitch: what the search found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ArcPick {
    Flat,
    Pitch { pitch: f32 },
    Yawed { dyaw: f32, pitch: f32 },
    /// [A260] A throw that can no longer be taken back, sent away from its place ([`away_arc`]): weighed for the thrower
    /// and the teammates only, not for where it lands.
    Away { dyaw: f32, pitch: f32 },
}

impl ArcPick {
    /// The yaw offset of the view from the bearing to the place.
    pub(super) fn dyaw(self) -> f32 {
        match self {
            Self::Flat | Self::Pitch { .. } => 0.0,
            Self::Yawed { dyaw, .. } | Self::Away { dyaw, .. } => dyaw,
        }
    }

    /// The kind's place in [`GrenadeStats::passed`]: 0 the flat arc, 1 another
    /// pitch at the yaw of the place, 2 another yaw (an arc away from the place too).
    pub(super) fn kind(self) -> usize {
        match self {
            Self::Flat => 0,
            Self::Pitch { .. } => 1,
            Self::Yawed { .. } | Self::Away { .. } => 2,
        }
    }
}

/// [play 20] `me` as the thrower of a throw it plans: its feet and stance now, its grenade leaving the hand after the
/// throw's own hold, drawn at its roll (`grenade_hold`, [`arc::launch_after_ms`]).
pub(super) fn planned_thrower(me: &PlaceView, hold_ms: u32) -> arc::Thrower {
    arc::Thrower { feet: me.feet, crouched: me.throw_crouched(), launch_ms: arc::launch_after_ms(hold_ms) }
}

/// Real frag tap reach from `me` over `target_y` with `grenade` (the bot's, at its kit's throw power), at least
/// `c.grenade_m.1`.
pub(super) fn frag_max_reach(me: &PlaceView, target_y: f32, c: &CombatTuning, grenade: &arc::Grenade) -> f32 {
    let thrower =
        arc::Thrower { feet: me.feet, crouched: me.throw_crouched(), launch_ms: arc::launch_after_ms(0) };
    thrower
        .max_range(grenade, target_y.min(thrower.release_y()))
        .unwrap_or(c.grenade_m.1)
        .max(c.grenade_m.1)
}

/// [play 20] The yaw and pitch of the view that throws at `at`: the yaw whose line from the release point meets the
/// place, and the pitch whose flight from there comes down at it ([`arc::Thrower::pitch_for`], the flat arc), none when
/// no pitch does. `grenade`: the bot's, at its kit's throw power ([`arc::Grenade::thrown_with`]).
pub(super) fn throw_view(me: &PlaceView, at: Vec3, _c: &CombatTuning, hold_ms: u32, grenade: &arc::Grenade) -> Option<(f32, f32)> {
    planned_thrower(me, hold_ms).pitch_for(grenade, at)
}

/// The yaw of a throw over `at` from `me`'s release point ([`arc::Thrower::aim`]).
pub(super) fn bearing_to(me: &PlaceView, at: Vec3, hold_ms: u32) -> f32 {
    planned_thrower(me, hold_ms).aim(at).0
}

/// [G2] The view of `pick` at `at`: the flat arc's ([`throw_view`]), or the
/// search's pitch with its yaw offset from the bearing to the place.
pub(super) fn throw_view_of(
    me: &PlaceView,
    at: Vec3,
    c: &CombatTuning,
    hold_ms: u32,
    pick: ArcPick,
    grenade: &arc::Grenade,
) -> Option<(f32, f32)> {
    match pick {
        ArcPick::Flat => throw_view(me, at, c, hold_ms, grenade),
        ArcPick::Pitch { pitch } => Some((bearing_to(me, at, hold_ms), pitch)),
        ArcPick::Yawed { dyaw, pitch } | ArcPick::Away { dyaw, pitch } => Some((bearing_to(me, at, hold_ms) + dyaw, pitch)),
    }
}

/// [play 20] The point `d` metres out along the view (`yaw`, `pitch`) from `eye`: the look the driver turns to.
pub(super) fn throw_point(eye: Vec3, yaw: f32, pitch: f32, d: f32) -> Vec3 {
    let [x, z] = forward(yaw);
    Vec3::new(eye.x + x * d, eye.y + pitch.tan() * d, eye.z + z * d)
}

/// [play 20] `f` with the ground a grenade meets: the bullet mesh; a level
/// plane at `level` for a reflex never told a map.
pub(super) fn over_ground<R>(
    tree: Option<&mapdata::RayTree>,
    level: f32,
    f: impl FnOnce(&dyn arc::Ground) -> R,
) -> R {
    match tree {
        Some(tree) => f(&arc::Mesh(tree)),
        None => f(&arc::Floor { y: level }),
    }
}

/// [play 20] A teammate of `me` who may be in the blast of `landing`: now
/// and along his velocity for `grenade_lead_s` (none with
/// `grenade_recheck` off), his feet within `grenade_friend_m` of the
/// landing zone of its usual spread. With the nearest his feet come to the
/// zone, metres.
pub(super) fn mate_in_blast(
    me: &PlaceView,
    view: &MatchView,
    landing: &arc::Landing,
    c: &CombatTuning,
) -> Option<(Place, f32)> {
    /// The teammate's line is looked at every this many seconds.
    const SAMPLE_S: f32 = 0.5;
    let lead = c.grenade_lead_s;
    let steps = (lead / SAMPLE_S).ceil().max(1.0) as u32;
    view.spared_by(me.side)
        .filter(|p| p.place != me.place)
        .find_map(|p| {
            let walk = Vec3::new(p.velocity[0], 0.0, p.velocity[1]) * lead;
            let nearest = (0..=steps)
                .map(|k| landing.blast_distance(p.feet + walk * (k as f32 / steps as f32), arc::Spread::Usual))
                .fold(f32::INFINITY, f32::min);
            (nearest < c.grenade_friend_m).then_some((p.place, nearest))
        })
}

/// [play 20] What a throw is weighed from: the thrower and the match about him, the aim's `error` off the view, the key's hold, and
/// the `ground` it is traced on.
#[derive(Clone, Copy)]
pub(super) struct ThrowFrom<'a> {
    pub(super) me: &'a PlaceView,
    pub(super) view: &'a MatchView,
    pub(super) error: (f32, f32),
    pub(super) c: &'a CombatTuning,
    pub(super) hold_ms: u32,
    pub(super) ground: &'a dyn arc::Ground,
    /// The grenade thrown: the bots' frag at the thrower's kit's throw power ([`super::Reflex::frag_grenade`]).
    pub(super) grenade: arc::Grenade,
}

/// [play 20] Whether `me` may throw at `at` with an aim `error` off the
/// view that lands it there: the arc of that view from the hand, traced on
/// `ground` ([`arc::Flight::landing`]), must come down; not within
/// `grenade_land_m` of him (whatever it hits there), not on a steep wall
/// nearer than `grenade_wall_m`, not far from the place; and, with
/// `mates`, with no teammate in the blast. Without
/// `grenade_trace`, only the teammate near the place.
pub(super) fn weigh_throw(from: &ThrowFrom<'_>, at: Vec3, mates: bool) -> Result<(), Refuse> {
    let ThrowFrom { me, c, hold_ms, grenade, .. } = *from;
    let view_yp = throw_view(me, at, c, hold_ms, &grenade).ok_or(Refuse::Reach)?;
    weigh_view(from, at, view_yp, mates, Some(c.grenade_off_m))
}

/// Maximum horizontal coasting speed before pulling the pin on a smoke or frag throw, m/s.
/// Waiting for movement blend to settle prevents releasing while sliding past a doorframe or corner.
pub(super) const THROW_SETTLE_MPS: f32 = 0.5;

/// [play 20] The checks of [`weigh_throw`] for the view `(yaw, pitch)` of a
/// throw at `at`, the first contact to be within `off_m` of the place (none: anywhere, [`ArcPick::Away`]).
pub(super) fn weigh_view(from: &ThrowFrom<'_>, at: Vec3, (yaw, pitch): (f32, f32), mates: bool, off_m: Option<f32>) -> Result<(), Refuse> {
    let ThrowFrom { me, view, error, c, hold_ms, ground, grenade } = *from;
    const WALL_BANK_CONTACT_M: f32 = 7.0;
    const WALL_BANK_REST_M: f32 = 8.5;
    const WALL_BOUNCE_REST_MAX_M: f32 = 6.0;
    const FLOOR_ROLL_TOL_M: f32 = 2.0;
    let by = planned_thrower(me, hold_ms);
    let flight = arc::Flight::thrown_by(grenade, &by, yaw + error.0, pitch + error.1);
    let contact = flight.first_contact(ground, flight.max_s).ok_or(Refuse::Nowhere)?;
    let contact_m = (me.chest() - contact.point).length();
    // Decouple wall-bank initial contact clearance (>= 7.0 m) from floor/ledge contacts, while
    // keeping the final rest clearance outside RGD-5 `half_health_m` (>= 8.5 m).
    let pre_land_min_m = if contact.is_wall() {
        WALL_BANK_CONTACT_M.min(c.grenade_land_m)
    } else {
        c.grenade_land_m
    };
    if contact_m < pre_land_min_m {
        return Err(Refuse::Thrower);
    }
    let landing = flight.landing_at(contact, ground);
    let rest_m = (me.chest() - landing.rest).length();
    let glancing_bank =
        landing.contact.is_wall() && landing.rest.distance_xz(contact.point) >= 1.5 && rest_m >= contact_m;
    if glancing_bank {
        if rest_m < WALL_BANK_REST_M.min(c.grenade_land_m) {
            return Err(Refuse::Thrower);
        }
        if c.grenade_wall_m > c.grenade_land_m && rest_m < c.grenade_wall_m {
            return Err(Refuse::Wall);
        }
    } else {
        let thrower = landing.thrower_distance(me.chest());
        // The thrower's own blast first: a wall or a ceiling within it is that
        // (17 of the 19 places a smoke refused for "a steep wall" were).
        if thrower < c.grenade_land_m {
            return Err(Refuse::Thrower);
        }
        if landing.contact.is_wall() && thrower < c.grenade_wall_m {
            return Err(Refuse::Wall);
        }
    }
    if let Some(off_m) = off_m {
        if landing.contact.point.distance_xz(at) > off_m {
            return Err(Refuse::Off);
        }
        let half = flight.grenade.half_health_m();
        let wall_rest_max = if half > 0.0 {
            WALL_BOUNCE_REST_MAX_M.min(half)
        } else {
            WALL_BOUNCE_REST_MAX_M
        };
        if landing.contact.is_wall() {
            if (landing.rest - at).length() > off_m.min(wall_rest_max) {
                return Err(Refuse::Off);
            }
        } else {
            // Non-wall contact: reject throws whose flown rest deflects backward/sideways off
            // another obstacle or ends on a different elevation far from `at`, while tolerating
            // level forward roll along the throw heading (where 60 Hz floor skims can roll far on
            // open flat planes).
            let slide = landing.rest - landing.contact.point;
            let flat_forward_skim = (landing.rest.y - at.y).abs() <= 2.5
                && (landing.rest.y - landing.contact.point.y).abs() <= 1.5
                && landing.heading.dot(landing.heading) > 0.25
                && {
                    let along = slide.x * landing.heading.x + slide.z * landing.heading.z;
                    let side = (slide.x - landing.heading.x * along)
                        .hypot(slide.z - landing.heading.z * along);
                    along >= 0.0 && side <= 1.5
                };
            let rest_limit = off_m + FLOOR_ROLL_TOL_M;
            if !flat_forward_skim && (landing.rest - at).length() > rest_limit {
                return Err(Refuse::Off);
            }
        }
    }
    let mate = mates.then(|| mate_in_blast(me, view, &landing, c));
    if let Some((mate, zone_m)) = mate.flatten() {
        return Err(Refuse::Mate(mate, Some((zone_m * 10.0).round() as u16)));
    }
    let in_blast = |thing: &SparedThing| landing.blast_distance(thing.foot, arc::Spread::Usual) < c.grenade_friend_m;
    if mates && view.things_spared_by(me.side).any(in_blast) {
        return Err(Refuse::Thing);
    }
    if !flight.clear_throw(by.eye(), &landing.contact, ground) {
        return Err(Refuse::Wall);
    }
    Ok(())
}

/// [G2] Where the flat arc to `at` is refused for the thrower's blast, a
/// steep wall near him or a landing off the place, other arcs: pitches from
/// the bots' limit down to up, nearest the flat arc's first (a lob over what
/// is in the way, an arc under it), at the yaw of the place and then turned
/// by 6, 12, 20 and 30 degrees either way (coarser pitches), at most
/// `grenade_search_traces` traces. The first whose first contact is within
/// `grenade_search_off_m` of the place and which passes every check of
/// [`weigh_view`]. A pitch is clamped at [`arc::PITCH_HIGH`]: a lob that
/// clears cover lands 22-29 m out and no nearer.
fn search_arc(from: &ThrowFrom<'_>, at: Vec3) -> Option<ArcPick> {
    let ThrowFrom { me, c, hold_ms, grenade, .. } = *from;
    const DYAWS_DEG: [f32; 9] = [0.0, 6.0, -6.0, 12.0, -12.0, 20.0, -20.0, 30.0, -30.0];
    const LOW_DEG: f32 = -10.0;
    const ZERO_YAW_FIRST_WAVE: usize = 4;
    if c.grenade_search_traces == 0 {
        return None;
    }
    let (bearing, flat) = planned_thrower(me, hold_ms)
        .pitch_for(&grenade, at)
        .unwrap_or((bearing_to(me, at, hold_ms), 0.0));
    let top = arc::PITCH_HIGH.to_degrees();
    let columns: [Vec<f32>; DYAWS_DEG.len()] = std::array::from_fn(|i| {
        let step = if DYAWS_DEG[i] == 0.0 { 3.0 } else { 6.0 };
        let mut pitches: Vec<f32> = (0..)
            .map(|k| LOW_DEG + step * k as f32)
            .take_while(|p| *p <= top)
            .collect();
        pitches.sort_by(|a, b| {
            (a.to_radians() - flat)
                .abs()
                .total_cmp(&(b.to_radians() - flat).abs())
        });
        pitches
    });
    let mut next_idx = [0usize; DYAWS_DEG.len()];
    let mut traces = 0u32;
    let mut try_candidate = |dyaw_deg: f32, pitch_deg: f32| -> Option<Option<ArcPick>> {
        if traces >= c.grenade_search_traces {
            return Some(None);
        }
        traces += 1;
        let dyaw = dyaw_deg.to_radians();
        let pitch = pitch_deg.to_radians();
        let pick = if dyaw_deg == 0.0 {
            ArcPick::Pitch { pitch }
        } else {
            ArcPick::Yawed { dyaw, pitch }
        };
        weigh_view(from, at, (bearing + dyaw, pitch), true, Some(c.grenade_search_off_m))
        .is_ok()
        .then_some(Some(pick))
    };
    // Spread traces across both central loft pitches (`dyaw = 0`, up to 4) and 1st pitch per
    // yaw offset (`±6, ±12, ±20, ±30 deg`) so a 12-trace budget probes every yaw direction.
    for &pitch_deg in columns[0].iter().take(ZERO_YAW_FIRST_WAVE) {
        next_idx[0] += 1;
        if let Some(res) = try_candidate(DYAWS_DEG[0], pitch_deg) {
            return res;
        }
    }
    for i in 1..DYAWS_DEG.len() {
        if let Some(&pitch_deg) = columns[i].first() {
            next_idx[i] = 1;
            if let Some(res) = try_candidate(DYAWS_DEG[i], pitch_deg) {
                return res;
            }
        }
    }
    loop {
        let mut progressed = false;
        for i in 0..DYAWS_DEG.len() {
            let idx = next_idx[i];
            if let Some(&pitch_deg) = columns[i].get(idx) {
                next_idx[i] += 1;
                progressed = true;
                if let Some(res) = try_candidate(DYAWS_DEG[i], pitch_deg) {
                    return res;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    None
}

/// Conservative yaw angle a bot of `skill` can complete turning through in `remaining_ms`
/// before grenade launch (accounting for one tick of input latency, motor turn acceleration,
/// skill turn-speed cap, and ease-out settling), radians.
pub(super) fn reachable_away_yaw_rad(remaining_ms: u32, skill: f32) -> f32 {
    let feel = super::super::motor::Feel::default();
    let cap = feel.max_turn_speed
        + skill.clamp(0.0, 1.0) * (feel.max_turn_speed_top - feel.max_turn_speed).max(0.0);
    let accel = feel.max_turn_accel.max(1.0);
    let eff_s = (remaining_ms as f32 / 1000.0 - 0.05).max(0.0);
    if eff_s <= 0.0 {
        return 0.0;
    }
    let t_ramp = cap / accel;
    let raw = if eff_s <= t_ramp {
        0.5 * accel * eff_s * eff_s
    } else {
        0.5 * accel * t_ramp * t_ramp + cap * (eff_s - t_ramp)
    };
    (raw * 0.8).min(std::f32::consts::PI)
}

/// [A260] An arc away from the place, for a throw that can no longer be taken back (`grenade_commit`) and whose place no
/// arc reaches now: the first view turned 0, ±20, ±45, ±90, ±135 or 180 degrees from the bearing to the place (plus the
/// bot's current yaw when already turned), restricted to yaws reachable from `me.yaw` within `max_yaw_rad` before launch
/// so a cooked frag is never released mid-turn into a wall, at pitches of 35, 20, 10 then 0 degrees (flat/low pitches keep
/// indoor redirects under 2.5-3.0 m ceilings from bouncing back), whose landing passes [`weigh_view`] with no place (the
/// thrower out of his own blast, no steep wall near him, no teammate in it).
pub(super) fn away_arc(from: &ThrowFrom<'_>, at: Vec3, max_yaw_rad: f32) -> Option<ArcPick> {
    let ThrowFrom { me, error, hold_ms, .. } = *from;
    const DYAWS_DEG: [f32; 10] = [0.0, 20.0, -20.0, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0];
    const PITCHES_DEG: [f32; 4] = [35.0, 20.0, 10.0, 0.0];
    let bearing = bearing_to(me, at, hold_ms);
    let current_dyaw = super::super::kin::wrap(me.yaw - bearing - error.0);
    let candidates = std::iter::once(current_dyaw)
        .chain(DYAWS_DEG.iter().map(|d| d.to_radians()))
        .filter(|&dyaw| super::super::kin::wrap(bearing + dyaw + error.0 - me.yaw).abs() <= max_yaw_rad + 1e-4);
    for dyaw in candidates {
        for &pitch_deg in &PITCHES_DEG {
            let pitch = pitch_deg.to_radians();
            if weigh_view(from, at, (bearing + dyaw, pitch), true, None).is_ok() {
                return Some(ArcPick::Away { dyaw, pitch });
            }
        }
    }
    None
}

/// [play 20] The arc for one place: the flat arc if it passes every check;
/// with `grenade_search` the others ([`search_arc`]) where the flat arc is
/// refused for what is in the way (not for a teammate, nor a place out of
/// reach), else why it was refused.
pub(super) fn weigh_place(from: &ThrowFrom<'_>, at: Vec3) -> Result<ArcPick, Refuse> {
    match weigh_throw(from, at, true) {
        Ok(()) => Ok(ArcPick::Flat),
        Err(why @ (Refuse::Thrower | Refuse::Wall | Refuse::Off)) => {
            search_arc(from, at).ok_or(why)
        }
        Err(why) => Err(why),
    }
}

/// [play 20] The place to throw at: the first of `places` (nearest first,
/// at most `grenade_places` of them) whose arc [`weigh_place`] finds, every
/// check as for one place. When none does, the nearest place and why it was
/// refused. One ground for all the places: the mesh; for a reflex never told
/// a map, a level plane at the nearest place's height.
#[cfg(test)]
pub(super) fn pick_place(from: &ThrowFrom<'_>, places: &[Vec3]) -> Result<Vec3, (Vec3, Refuse)> {
    pick_place_noting(from, places, |_, _| {}).map(|(at, _)| at)
}

/// [`pick_place`], with the arc, telling `weighed` each place it weighs (its
/// index in `places`) and the verdict, for the bench's counts.
pub(super) fn pick_place_noting(
    from: &ThrowFrom<'_>,
    places: &[Vec3],
    mut weighed: impl FnMut(usize, Result<ArcPick, Refuse>),
) -> Result<(Vec3, ArcPick), (Vec3, Refuse)> {
    let mut first = None;
    for (i, &at) in places.iter().take(from.c.grenade_places.max(1) as usize).enumerate() {
        let verdict = weigh_place(from, at);
        weighed(i, verdict);
        match verdict {
            Ok(pick) => return Ok((at, pick)),
            Err(why) => {
                first.get_or_insert((at, why));
            }
        }
    }
    Err(first.expect("a place was weighed"))
}
