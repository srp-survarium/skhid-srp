//! The smokes a bot plans: the rule a plan came from and what it is refused for ([`OverOwnBase`]), where the cloud goes
//! on a threat's line ([`smoke_aimed`], [`smoke_on`], [`smoke_to_cross`]), the view that throws it ([`Reach`]), and the
//! hold for it ([`CloudWait`]).

use mapdata::Vec3;

use super::super::side::Side;
use super::super::view::Place;
use super::{Cloud, CloudShape, Clouds, Forming, MatchMs, Placed, SmokeGrenade, Veil, floor_under};

/// [own base] The rule of `think::smoke_uses` a smoke plan came from, in the order they are tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SmokeRule {
    /// A sniper that outranges the bot's weapon.
    AntiSniper,
    /// A known camper's lane (`smoke.threat_lane`).
    KnownCamper,
    /// The first held lane its route enters (the cross-lane and the objective smoke of its own route).
    HeldLane,
    /// Our carrier's way home (`smoke.objective`).
    OurCarrier,
}

impl SmokeRule {
    pub(crate) const ALL: [Self; 4] = [Self::AntiSniper, Self::KnownCamper, Self::HeldLane, Self::OurCarrier];

    pub(crate) fn index(self) -> usize {
        self as usize
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::AntiSniper => "anti-sniper",
            Self::KnownCamper => "known camper",
            Self::HeldLane => "held lane",
            Self::OurCarrier => "our carrier",
        }
    }
}

/// [own base] A thing of the team's own a cloud may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnSpot {
    /// The team's container.
    Container,
    /// A battery of ours taken from home (`TeamKnowledge::thefts`) and lying loose where the team knows it lies (its HUD
    /// or a bot's sight, `TeamKnowledge::battery`), by number.
    Battery(usize),
}

impl std::fmt::Display for OwnSpot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Container => write!(f, "container"),
            Self::Battery(n) => write!(f, "battery {n} lying loose"),
        }
    }
}

/// [own base] A planned cloud that would hold the team's own container, or a battery of ours lying loose, while the
/// shooter it is thrown against is within the take's own `exposed_m` (Collect's, 25 m) of it: the plan is refused. A
/// cloud takes nothing from a thief (the game reads no cloud: he uses the container and picks a battery up through it;
/// the HUD tells the defenders of the theft, the container's count, though a battery he drops is on his own team's HUD
/// only), and it takes the defenders' sight of him. On Tarakanovsky Fort a defender smoked his own container (the
/// crossing 0.4 m from it, the cloud at rest 4.1 m from it) against a player 14 m from it, who took 3 batteries under
/// the cloud and killed 6 defenders there at 0.8-3.8 m; 3 clouds by one team in 5 matches were decided so, all refused
/// by this, none with the shooter farther than 25 m. A shooter farther out is no threat to the spot that a cloud there
/// would answer.
///
/// For when `smoke.objective` (OFF) goes on: our carrier's smoke for his last metres home ([`SmokeRule::OurCarrier`])
/// is refused too under a camper within 25 m of the container (20-25 m out, say), which may be the smoke he needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OverOwnBase {
    pub(crate) spot: OwnSpot,
    /// Where the spot is.
    pub(crate) at: Vec3,
    /// The shooter's and the thrower's distance from it across the ground, metres.
    pub(crate) shooter_m: f32,
    pub(crate) thrower_m: f32,
}

impl OverOwnBase {
    /// The first of `own` (each spot and where it is) that a cloud of `shape` resting at `cloud` holds while the shooter
    /// at `shooter` is within `exposed_m` of it (the thrower at `thrower`, for the note); none: the plan stands.
    pub(crate) fn of(
        shape: &CloudShape,
        cloud: Vec3,
        shooter: Vec3,
        thrower: Vec3,
        own: &[(OwnSpot, Vec3)],
        exposed_m: f32,
    ) -> Option<Self> {
        own.iter().find_map(|&(spot, at)| {
            let (shooter_m, thrower_m) = (shooter.distance_xz(at), thrower.distance_xz(at));
            (shape.holds_full(cloud, at) && shooter_m <= exposed_m).then_some(Self { spot, at, shooter_m, thrower_m })
        })
    }
}

/// [own base] The smoke plans a bot refused for [`OverOwnBase`], by [`SmokeRule`]: each run of thinks that refuses the
/// same plan (its rule, spot and shooter) is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OwnBaseRefusals {
    pub(super) by_rule: [u32; SmokeRule::ALL.len()],
    /// The last think's refusal: the same one again is not counted again.
    last: Option<(SmokeRule, OwnSpot, Option<Place>)>,
}

impl OwnBaseRefusals {
    /// A think's refusals: whether `refused` (the rule, the spot, the shooter) is new, counted if so. `None`: this
    /// think refused none.
    pub(crate) fn think(&mut self, refused: Option<(SmokeRule, OwnSpot, Option<Place>)>) -> bool {
        let new = refused.is_some_and(|r| self.last != Some(r));
        if let (true, Some((rule, ..))) = (new, refused) {
            self.by_rule[rule.index()] += 1;
        }
        self.last = refused;
        new
    }

    /// The sum of `bots`' counts.
    pub(crate) fn sum<'a>(bots: impl IntoIterator<Item = &'a Self>) -> [u32; SmokeRule::ALL.len()] {
        let mut by_rule = [0; SmokeRule::ALL.len()];
        for bot in bots {
            for (sum, n) in by_rule.iter_mut().zip(bot.by_rule) {
                *sum += n;
            }
        }
        by_rule
    }
}

/// A smoke is thrown against an enemy the thrower's team sensed (saw or heard) within this, ms: the fairness rule
/// of BENCH-DECISIONS (no decision on an enemy not seen or heard within 15 s).
pub(crate) const FAIR_SENSED_MS: u32 = 15_000;

/// Whether the kill feed (`deaths`, `MatchView::deaths`) showed `who` dead since he was sensed at `sensed`, or within
/// `window_ms` before it (the sensing's lag): a human reads the feed and smokes no dead man's line. A death longer before
/// is an earlier life of his.
pub(crate) fn died_since(deaths: &[super::super::view::Death], who: Place, sensed: u32, window_ms: u32) -> bool {
    deaths.iter().any(|d| d.place == who && d.time >= sensed.saturating_sub(window_ms))
}

/// What a smoke throw is for: the uses of part 2, each its own switch (`SmokeTuning`), and the plays that call the
/// API (fx-threat-obj's Breach and spawn-exit breakout: `Breach`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SmokeUse {
    /// A bot or group about to cross a lane a held spot covers (#703's K1): between the holder and the crossing.
    CrossLane,
    /// Hit from beyond its weapon's reach: on the sniper's sightline, as near him as it reaches.
    AntiSniper,
    /// An objective actor's exposed crossing (the carrier now; a capturer entering a zone later, MODES-READY 2).
    ObjectiveActor,
    /// A Breach job's thrower (`design-p1c.md` 1), or the spawn-exit breakout.
    Breach,
}

impl SmokeUse {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 4] = [Self::CrossLane, Self::AntiSniper, Self::ObjectiveActor, Self::Breach];

    #[cfg(test)]
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::CrossLane => 0,
            Self::AntiSniper => 1,
            Self::ObjectiveActor => 2,
            Self::Breach => 3,
        }
    }
}

/// Where to put a smoke, and why: where the throw's arc comes to rest on the map (the cloud's floor), the view that
/// throws it, and how much smoke that cloud puts on the line it is for (metres, at its full radius).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SmokePlan {
    pub(crate) at: Vec3,
    pub(crate) aim: SmokeAim,
    pub(crate) for_use: SmokeUse,
    pub(crate) covers_m: f32,
    /// The line the cloud is for.
    pub(crate) line: SmokeLine,
    /// [A302] The rule that chose the landing, for the plan's note.
    pub(crate) placed_by: PlacedBy,
}

/// [A302] The rule that chose a smoke's landing (the plan's note says it: the owner's logs could not tell a `best_cover`
/// landing from a `shooter_spot` one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlacedBy {
    /// `smoke_between`: the landing nearest the shooter's end that covers the line (also the fallback of the two below).
    Between,
    /// `smoke.aim_point` `mid_line`.
    MidLine,
    /// `smoke.aim_point` `near_shooter`.
    NearShooter,
    /// `smoke.aim_point` `best_cover`.
    BestCover,
    /// `smoke.shooter_spot`: on the shooter's own spot, no landing covering his line.
    ShooterSpot,
    /// `smoke_on`: on a held spot (the sniper smoke).
    OnSpot,
}

impl PlacedBy {
    /// Its name in the tuning and the notes.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Between => "between",
            Self::MidLine => "mid_line",
            Self::NearShooter => "near_shooter",
            Self::BestCover => "best_cover",
            Self::ShooterSpot => "shooter_spot",
            Self::OnSpot => "on_spot",
        }
    }
}

/// The line a smoke is for: the threat's eye to the chest over the crossing, and the crossing (the route's first point
/// in his sight, where the bot would step into it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SmokeLine {
    pub(crate) eye: Vec3,
    pub(crate) target: Vec3,
    pub(crate) crossing: Vec3,
}

/// [A208 `smoke.wait_for_cloud`] Whose cloud a hold is for: the bot's own smoke, by its use, or a mate's in the air
/// (`CloudWaiters::Crossers`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WaitsFor {
    Own(SmokeUse),
    Mates,
}

impl WaitsFor {
    /// The counters' columns: the uses in [`SmokeUse::ALL`]'s order, then the mates'.
    #[cfg(test)]
    pub(crate) const COUNT: usize = SmokeUse::ALL.len() + 1;

    #[cfg(test)]
    pub(super) const fn index(self) -> usize {
        match self {
            Self::Own(u) => u.index(),
            Self::Mates => SmokeUse::ALL.len(),
        }
    }
}

/// [A208 `smoke.wait_for_cloud`] Why a hold for a cloud ended (`Reflex::cloud_holding`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HoldEnd {
    /// The clouds hid the line.
    Hidden,
    /// A target that is not the line's threat took the bot.
    Fight,
    /// Hit since the hold began.
    Hit,
    /// An enemy its own senses put within `close_m` lately.
    Close,
    /// The cap ran out.
    Cap,
    /// Client patch 180: the bot's eyes are in a toxic cloud ([`Clouds::toxic_at`]): it takes the cloud's damage while it
    /// stands, so it walks on. The bench's tally counts it as a hit (it is one, a gas zone's, and a world would show it).
    Toxic,
}

/// [A208 `smoke.wait_for_cloud`] A hold short of a crossing until a cloud hides its line: what `Reflex::start_smoke`
/// takes for a thrower (from the launch on) and `Reflex::hold_for_cloud` for a bot crossing under a mate's cloud. The
/// bot walks its route on to `hold` and stands there, looking at the threat's eye, until the clouds (its team's
/// forming rule) hide the line, or a fight, a hit, an enemy sensed close or the cap ends it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CloudWait {
    pub(crate) waits_for: WaitsFor,
    pub(crate) line: SmokeLine,
    /// The enemy the line is against, when known: his being its target is no fight that ends the hold (the reflex
    /// holds the sniper that outranges it as its target, seen or not: `Reflex::outranged_by`).
    pub(crate) threat: Option<Place>,
    /// Where it holds: the last point of its route short of the crossing that the threat's eyes do not see (its feet
    /// when there is none ahead of it).
    pub(crate) hold: Vec3,
    /// The latest end, ms after the hold's start (the press for its own smoke, the hold's begin for a mate's): the
    /// grenade's fuse, the forming and `margin_ms`.
    pub(crate) cap_ms: u32,
    thin_m: f32,
    forming: Forming,
    pub(crate) close_m: f32,
    pub(crate) close_sensed_ms: u32,
}

impl CloudWait {
    /// The hold for `plan` by a bot of a team whose tuning is `tuning` (None with `smoke.wait_for_cloud` off), with
    /// `grenade` thrown: its own smoke's, or with `mates` a mate's cloud in the air (only with
    /// `CloudWaiters::Crossers`). Every `start_smoke` caller (the lanes, the sniper, an objective actor's, a Breach
    /// thrower's) takes its wait from here.
    pub(crate) fn of(
        tuning: &super::super::tuning::SmokeTuning,
        grenade: &SmokeGrenade,
        line: SmokeLine,
        threat: Option<Place>,
        waits_for: WaitsFor,
        hold: Vec3,
    ) -> Option<Self> {
        let w = tuning.wait_for_cloud;
        if waits_for == WaitsFor::Mates && w.who != super::super::tuning::CloudWaiters::Crossers {
            return None;
        }
        let forming = Forming::of(tuning);
        Some(Self {
            waits_for,
            line,
            threat,
            hold,
            cap_ms: grenade.cloud.fuse_ms + forming.ms(&grenade.cloud) + w.margin_ms,
            thin_m: tuning.thin_m.get(),
            forming,
            close_m: w.close_m.get(),
            close_sensed_ms: w.close_sensed_ms,
        })
    }

    /// Whether the clouds `clouds` hide its line at `now`.
    pub(crate) fn hidden(&self, clouds: &Clouds, now: u32) -> bool {
        Veil::Smoke { clouds: clouds.all(), at: MatchMs(now), thin_m: self.thin_m, forming: self.forming }.hides(self.line.eye, self.line.target)
    }
}

/// The view a smoke is thrown with from the thrower's eye (`arc::Flight::thrown_by`'s yaw and pitch), and where its
/// arc comes to rest on the bullet mesh (`arc::Flight::landing`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SmokeAim {
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) rest: Vec3,
}

/// A planned cloud covers its line with this much more smoke than the sight rule, metres: the arc lands a throw
/// within a few metres of its point (median 2 m from the view's prediction, `arc.rs`), and a line half a metre over
/// the rule still hides with the cloud a little off.
pub(crate) const PLAN_MARGIN_M: f32 = 1.5;

/// The points tried along a line, metres apart.
const PLAN_STEP_M: f32 = 1.0;

/// What a smoke plan reads of the map and the thrower: whether a throw by `thrower` reaches `at` (the arc's flat throw
/// from his release point, `arc::Thrower::aim` and `arc::Grenade::pitch_for_after`, with the smoke's throw power), and
/// the floor under a point.
pub(crate) struct Reach<'a> {
    pub(crate) mesh: &'a mapdata::RayTree,
    pub(crate) grenade: SmokeGrenade,
    pub(crate) thrower: super::super::arc::Thrower,
    /// Whose throw it is: the planned cloud's side.
    pub(crate) side: Side,
}

/// Minimum horizontal clearance from the thrower's feet for a planned or re-verified smoke landing
/// when the intended target itself is not within this distance, metres.
const SMOKE_MIN_CLEAR_M: f32 = SMOKE_ON_MIN_CLEAR_M;

/// Maximum horizontal distance between a planned smoke's landing and its intended screen point,
/// rejecting arcs that bounce off a wall/doorframe near the thrower and land far short, metres.
const SMOKE_PLAN_MAX_ERR_M: f32 = SMOKE_ON_MAX_ERR_M;

/// Whether a smoke landing at `rest` for an intended screen point `intended` thrown from `feet`
/// stayed clear of near-thrower obstacles and did not fall far short of `intended`.
/// Deliberate close self-feet defensive targets (`intended` within [`SMOKE_MIN_CLEAR_M`] of
/// `feet`) are allowed to land close to `feet` as long as they land near `intended`.
pub(crate) fn smoke_landing_ok(feet: Vec3, intended: Vec3, rest: Vec3) -> bool {
    let clear_ok = rest.distance_xz(feet) >= SMOKE_MIN_CLEAR_M
        || intended.distance_xz(feet) < SMOKE_MIN_CLEAR_M;
    let err_ok = rest.distance_xz(intended) <= SMOKE_PLAN_MAX_ERR_M;
    clear_ok && err_ok
}

impl Reach<'_> {
    /// The floor under `point`, if there is one within [`FLOOR_BELOW_M`].
    pub(crate) fn floor(&self, point: Vec3) -> Option<Vec3> {
        floor_under(self.mesh, point).map(|y| Vec3::new(point.x, y, point.z))
    }

    /// Re-verifies an already-planned `(yaw, pitch)` from `self.thrower` against the bullet mesh:
    /// checks landing, hand-release / early-flight clearance (`clear_throw`), and floor under rest.
    /// Used at smoke pin-pull so a valid planned arc is never re-aimed at its own rolled `rest`.
    pub(crate) fn check_aim(&self, yaw: f32, pitch: f32) -> Option<SmokeAim> {
        let flight = super::super::arc::Flight::thrown_by(self.grenade.flight, &self.thrower, yaw, pitch);
        let mesh = super::super::arc::Mesh(self.mesh);
        let landing = flight.landing(&mesh)?;
        if !flight.clear_throw(self.thrower.eye(), &landing.contact, &mesh) {
            return None;
        }
        let rest = self.floor(landing.rest + Vec3::new(0.0, 0.5, 0.0))?;
        Some(SmokeAim { yaw, pitch, rest })
    }

    /// The throw at `at`: the flat arc's pitch for its distance and drop, flown against the bullet mesh
    /// (`arc::Flight::landing`: the first contact and the rest the client's flight comes to); its rest on the floor there. None when no
    /// pitch reaches, the flight meets nothing in its time, hand-release or early flight clips nearby geometry, or the rest has no floor under it.
    pub(crate) fn aim(&self, at: Vec3) -> Option<SmokeAim> {
        let (yaw, release) = self.thrower.aim(at);
        let pitch =
            self.grenade.flight.pitch_for_after(release.distance_xz(at), release.y - at.y, self.thrower.launch_ms)?;
        self.check_aim(yaw, pitch)
    }

    /// The smoke a cloud of this grenade at full radius on `floor` puts on the line from `a` to `b`, metres.
    pub(super) fn smoke_on_line(&self, floor: Vec3, a: Vec3, b: Vec3) -> f32 {
        let cloud = Cloud {
            by: 0,
            side: self.side,
            placed: Placed::Arc,
            centre: floor,
            thrown: MatchMs(0),
            pours: MatchMs(0),
            shape: self.grenade.cloud,
        };
        cloud.inside_m(a, b, MatchMs(self.grenade.cloud.forming_ms))
    }
}

/// A smoke between a threat and a crossing (`SmokeUse::CrossLane`, `AntiSniper`, `ObjectiveActor`, `Breach`): the
/// point on the line from the threat's eye to the crossing (a chest over it), as near the threat as the throw reaches,
/// whose cloud covers that line by `thin_m` + [`PLAN_MARGIN_M`]. Near the threat first: "the closer the smoke is
/// placed to the sniper's location, the more effective" (FM 23-10 6-8a(7)); smoke near our own side still helps,
/// so the points go on toward the crossing. None when no point of the line both reaches and covers.
pub(super) fn smoke_between(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    thin_m: f32,
    for_use: SmokeUse,
) -> Option<SmokePlan> {
    let chest = crossing + Vec3::new(0.0, 1.3, 0.0);
    let length = threat_eye.distance_xz(chest);
    let steps = (length / PLAN_STEP_M).floor() as u32;
    (0..=steps).find_map(|k| {
        let t = (k as f32 * PLAN_STEP_M / length.max(1e-3)).min(1.0);
        let on_line = threat_eye + (chest - threat_eye) * t;
        let floor = reach.floor(on_line)?;
        // Judged where the arc rests, not where it was aimed.
        let aim = reach.aim(floor)?;
        if !smoke_landing_ok(reach.thrower.feet, floor, aim.rest) {
            return None;
        }
        let covers_m = reach.smoke_on_line(aim.rest, threat_eye, chest);
        (covers_m > thin_m + PLAN_MARGIN_M).then_some(SmokePlan {
            at: aim.rest,
            aim,
            for_use,
            covers_m,
            line: SmokeLine { eye: threat_eye, target: chest, crossing },
            placed_by: PlacedBy::Between,
        })
    })
}

/// How much of a crossing's stretch a cloud at `rest` hides from `threat_eye`: of the chest points `stretch` (the route
/// from the crossing on that he sees), those its smoke covers by `thin_m` + [`PLAN_MARGIN_M`].
fn stretch_hidden(reach: &Reach<'_>, rest: Vec3, threat_eye: Vec3, stretch: &[Vec3], thin_m: f32) -> usize {
    stretch
        .iter()
        .filter(|&&p| reach.smoke_on_line(rest, threat_eye, p) > thin_m + PLAN_MARGIN_M)
        .count()
}

/// [A291 `smoke.aim_point`] A smoke between a threat and a crossing that lands mid-line: of the points of the line from
/// the threat's eye to the crossing (a chest over it), `rule.step_m` apart, whose throw reaches and whose cloud covers the
/// line by `thin_m` + [`PLAN_MARGIN_M`], the one that (1) leaves the threat outside the cloud by `rule.shooter_clear_m`, then
/// (2) hides the most of the crossing's stretch `stretch` (chest points of the route from the crossing on that the threat
/// sees), then (3) lies nearest the crossing (the wider the cloud looks from the crossing, the more of the threat's moves
/// it still screens). A cloud on the threat's feet lets him step out of it and see the crossing again; one between hides
/// the crossing wherever he steps along his cover. When no point of that line both reaches and covers at its step, the
/// first-point rule ([`smoke_between`], 1 m steps) decides, so the switch never takes a smoke away.
pub(super) fn smoke_mid_line(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    stretch: &[Vec3],
    thin_m: f32,
    for_use: SmokeUse,
    rule: super::super::tuning::MidLine,
) -> Option<SmokePlan> {
    let chest = crossing + Vec3::new(0.0, 1.3, 0.0);
    let length = threat_eye.distance_xz(chest);
    let step = rule.step_m.get();
    let steps = (length / step).floor() as u32;
    let clear_m = reach.grenade.cloud.radius_m + rule.shooter_clear_m.get();
    let best = (0..=steps)
        .filter_map(|k| {
            let t = (k as f32 * step / length.max(1e-3)).min(1.0);
            let on_line = threat_eye + (chest - threat_eye) * t;
            let floor = reach.floor(on_line)?;
            let aim = reach.aim(floor)?;
            if !smoke_landing_ok(reach.thrower.feet, floor, aim.rest) {
                return None;
            }
            let covers_m = reach.smoke_on_line(aim.rest, threat_eye, chest);
            if covers_m <= thin_m + PLAN_MARGIN_M {
                return None;
            }
            let clear = aim.rest.distance_xz(threat_eye) >= clear_m;
            let hidden = stretch_hidden(reach, aim.rest, threat_eye, stretch, thin_m);
            Some(((clear, hidden, k), SmokePlan {
                at: aim.rest,
                aim,
                for_use,
                covers_m,
                line: SmokeLine { eye: threat_eye, target: chest, crossing },
                placed_by: PlacedBy::MidLine,
            }))
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, plan)| plan);
    best.or_else(|| smoke_between(reach, threat_eye, crossing, thin_m, for_use))
}

/// [A291 `AimPoint::NearShooter`] A smoke a few metres in front of the threat: of the points of the line from his eye to
/// the crossing within `rule.min_m`..`rule.max_m` of him (1 m steps), whose throw reaches and whose cloud covers the line by
/// `thin_m` + [`PLAN_MARGIN_M`], the one whose rest is nearest `rule.short_m` from him, then the one hiding the most of the
/// crossing's stretch. When none reaches there (he is beyond the throw), the first-point rule ([`smoke_between`]): as near
/// him as the throw goes.
pub(super) fn smoke_near_shooter(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    stretch: &[Vec3],
    thin_m: f32,
    for_use: SmokeUse,
    rule: super::super::tuning::NearShooter,
) -> Option<SmokePlan> {
    let chest = crossing + Vec3::new(0.0, 1.3, 0.0);
    let length = threat_eye.distance_xz(chest).max(1e-3);
    let (min_m, max_m, short_m) = (rule.min_m.get(), rule.max_m.get().min(length), rule.short_m.get());
    let first = min_m.ceil() as u32;
    let last = max_m.floor() as u32;
    let best = (first..=last)
        .filter_map(|m| {
            let on_line = threat_eye + (chest - threat_eye) * (m as f32 / length).min(1.0);
            let floor = reach.floor(on_line)?;
            let aim = reach.aim(floor)?;
            if !smoke_landing_ok(reach.thrower.feet, floor, aim.rest) {
                return None;
            }
            let off = aim.rest.distance_xz(threat_eye);
            if off < min_m {
                return None;
            }
            let covers_m = reach.smoke_on_line(aim.rest, threat_eye, chest);
            if covers_m <= thin_m + PLAN_MARGIN_M {
                return None;
            }
            let hidden = stretch_hidden(reach, aim.rest, threat_eye, stretch, thin_m);
            // Nearest `short_m` in decimetres first (smaller is better), then the most hidden.
            let miss_dm = ((off - short_m).abs() * 10.0).round() as u32;
            Some(((std::cmp::Reverse(miss_dm), hidden), SmokePlan {
                at: aim.rest,
                aim,
                for_use,
                covers_m,
                line: SmokeLine { eye: threat_eye, target: chest, crossing },
                placed_by: PlacedBy::NearShooter,
            }))
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, plan)| plan);
    best.or_else(|| smoke_between(reach, threat_eye, crossing, thin_m, for_use))
}

/// [A291 `AimPoint::BestCover`] The smoke whose cloud covers the most of the threat's line over the crossing, in 3D: of the
/// points of the line from his eye to the crossing (a chest over it), `rule.step_m` apart, each projected to the floor under
/// it and flown there ([`Reach::aim`]: the arc against the bullet mesh, its rest), those whose cloud (the server's cylinder:
/// radius 8 m, 1.3 m under its floor to 5 m over it) covers the line by `thin_m` + [`PLAN_MARGIN_M`]; the one hiding the
/// most of the crossing's stretch, then one at least `rule.avoid_m` from him, then the most smoke on the line. A raised
/// shooter's line passes over a cloud on the ground in front of him and that point never covers; one below sees up over a
/// cloud on a floor beneath his line. None when no landing covers the line: no smoke for that crossing.
pub(super) fn smoke_best_cover(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    stretch: &[Vec3],
    thin_m: f32,
    for_use: SmokeUse,
    rule: super::super::tuning::BestCover,
) -> Option<SmokePlan> {
    let chest = crossing + Vec3::new(0.0, 1.3, 0.0);
    let length = threat_eye.distance_xz(chest);
    let step = rule.step_m.get();
    let steps = (length / step).floor() as u32;
    (0..=steps)
        .filter_map(|k| {
            let t = (k as f32 * step / length.max(1e-3)).min(1.0);
            let on_line = threat_eye + (chest - threat_eye) * t;
            let floor = reach.floor(on_line)?;
            let aim = reach.aim(floor)?;
            if !smoke_landing_ok(reach.thrower.feet, floor, aim.rest) {
                return None;
            }
            let covers_m = reach.smoke_on_line(aim.rest, threat_eye, chest);
            if covers_m <= thin_m + PLAN_MARGIN_M {
                return None;
            }
            let hidden = stretch_hidden(reach, aim.rest, threat_eye, stretch, thin_m);
            let apart = aim.rest.distance_xz(threat_eye) >= rule.avoid_m.get();
            let covers_dm = (covers_m * 10.0).round() as u32;
            Some(((hidden, apart, covers_dm), SmokePlan {
                at: aim.rest,
                aim,
                for_use,
                covers_m,
                line: SmokeLine { eye: threat_eye, target: chest, crossing },
                placed_by: PlacedBy::BestCover,
            }))
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, plan)| plan)
}

#[cfg(test)]
thread_local! {
    static LAST_ASSAULT_FAST_PROBES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn last_assault_fast_probes() -> u32 {
    LAST_ASSAULT_FAST_PROBES.with(std::cell::Cell::get)
}

#[derive(Clone, Copy)]
struct AssaultRule {
    fracs: &'static [f32],
    min_threat_m: f32,
}

/// Bounded assault smoke along `chest -> threat_eye`: tries each `rule.fracs` in order,
/// pre-filtered to `6..=25 m` from `me_feet`, requiring `rest` at least `rule.min_threat_m`
/// from `threat_eye`, `6.5 m` from `me_feet`, and covering `> thin_m + PLAN_MARGIN_M`.
fn smoke_assault_along(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    me_feet: Vec3,
    thin_m: f32,
    for_use: SmokeUse,
    rule: AssaultRule,
) -> Option<SmokePlan> {
    let chest = crossing + Vec3::new(0.0, 1.3, 0.0);
    if chest.distance_xz(threat_eye) < 4.0 {
        return None;
    }
    rule.fracs.iter().copied().find_map(|frac| {
        let on_line = chest + (threat_eye - chest) * frac;
        if !(6.0..=25.0).contains(&me_feet.distance_xz(on_line)) {
            return None;
        }
        #[cfg(test)]
        LAST_ASSAULT_FAST_PROBES.with(|c| c.set(c.get() + 1));
        let floor = reach.floor(on_line)?;
        let aim = reach.aim(floor)?;
        let rest = aim.rest;
        if rest.distance_xz(threat_eye) < rule.min_threat_m || rest.distance_xz(me_feet) < 6.5 {
            return None;
        }
        let covers_m = reach.smoke_on_line(rest, threat_eye, chest);
        (covers_m > thin_m + PLAN_MARGIN_M).then_some(SmokePlan {
            at: rest,
            aim,
            for_use,
            covers_m,
            line: SmokeLine { eye: threat_eye, target: chest, crossing },
            placed_by: PlacedBy::MidLine,
        })
    })
}

/// Bounded 3-probe assault smoke along `chest -> threat_eye` (`[0.50, 0.35, 0.65]`) for Breach
/// and Push escorts, avoiding full-line `smoke_best_cover` ray scans.
pub(crate) fn smoke_assault_fast(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    me_feet: Vec3,
    thin_m: f32,
    for_use: SmokeUse,
) -> Option<SmokePlan> {
    #[cfg(test)]
    LAST_ASSAULT_FAST_PROBES.with(|c| c.set(0));
    smoke_assault_along(
        reach,
        threat_eye,
        crossing,
        me_feet,
        thin_m,
        for_use,
        AssaultRule { fracs: &[0.50, 0.35, 0.65], min_threat_m: 9.0 },
    )
}

/// Close-range assault fallback (`[0.25, 0.15, 0.35]`, `>= 3.0 m` threat clearance) when
/// `smoke_assault_fast` (`>= 9.0 m`) and `smoke_on` both fail on short back-walled lines.
pub(crate) fn smoke_assault_close(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    me_feet: Vec3,
    thin_m: f32,
    for_use: SmokeUse,
) -> Option<SmokePlan> {
    smoke_assault_along(
        reach,
        threat_eye,
        crossing,
        me_feet,
        thin_m,
        for_use,
        AssaultRule { fracs: &[0.25, 0.15, 0.35], min_threat_m: 3.0 },
    )
}

/// [A291 `smoke.shooter_spot`] A smoke on the threat's own spot: the floor under his eye, flown there, kept when it rests
/// within `rule.rest_within_m` of him across the ground AND its poured cloud holds his eye (radius and height: 1.3 m under
/// its floor to 5 m over it). Without the height test, 140 of 296 level lanes with no covering landing rested near him on a
/// floor under him (a crate, a sill, a ledge's foot) and its cloud passed under his line: a smoke on nobody (A291 spot
/// bench, `smoke_no_plan_by_height` "no cover on him"). Its `covers_m` is the smoke on his line to the crossing, which may
/// be under the sight rule's: the cloud is on HIM.
pub(crate) fn smoke_on_shooter(reach: &Reach<'_>, threat_eye: Vec3, crossing: Vec3, for_use: SmokeUse, rule: super::super::tuning::ShooterSpot) -> Option<SmokePlan> {
    let chest = crossing + Vec3::new(0.0, 1.3, 0.0);
    let floor = reach.floor(threat_eye)?;
    let aim = reach.aim(floor)?;
    if aim.rest.distance_xz(threat_eye) > rule.rest_within_m.get() {
        return None;
    }
    let cloud = reach.grenade.cloud;
    if threat_eye.y < aim.rest.y - cloud.below_m || threat_eye.y > aim.rest.y + cloud.height_m {
        return None;
    }
    Some(SmokePlan {
        at: aim.rest,
        aim,
        for_use,
        covers_m: reach.smoke_on_line(aim.rest, threat_eye, chest),
        line: SmokeLine { eye: threat_eye, target: chest, crossing },
        placed_by: PlacedBy::ShooterSpot,
    })
}

/// [A291] Why a held lane got no covering landing, judged at the shooter's own spot (the scan's first point).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoPlan {
    /// No floor under his eye within reach of the floor test.
    NoFloor,
    /// No throw's pitch reaches his spot (beyond the flat throw), or its flight meets nothing in its time.
    OutOfReach,
    /// The throw comes to rest farther than `ShooterSpot`'s default 4 m from him (it bounced or rolled off his ledge).
    Bounced,
    /// It rests on him, but its cloud does not put the sight rule's smoke on his line (a steep line leaves its bottom).
    NoCover,
}

#[cfg(test)]
impl NoPlan {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 4] = [Self::NoFloor, Self::OutOfReach, Self::Bounced, Self::NoCover];

    #[cfg(test)]
    pub(super) const fn index(self) -> usize {
        match self {
            Self::NoFloor => 0,
            Self::OutOfReach => 1,
            Self::Bounced => 2,
            Self::NoCover => 3,
        }
    }

    /// The reason for a lane from `threat_eye` to `crossing` that no landing covered.
    #[cfg(test)]
    pub(crate) fn of(reach: &Reach<'_>, threat_eye: Vec3, crossing: Vec3) -> Self {
        let Some(floor) = reach.floor(threat_eye) else {
            return Self::NoFloor;
        };
        let Some(aim) = reach.aim(floor) else {
            return Self::OutOfReach;
        };
        if aim.rest.distance_xz(threat_eye) > super::super::tuning::ShooterSpot::default().rest_within_m.get() {
            Self::Bounced
        } else {
            let _ = crossing;
            Self::NoCover
        }
    }
}

/// [A291] How a shooter stands to the crossing he covers: his eye over the chest over it by more than [`LEVEL_M`], within
/// it, or under it by more.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Height {
    Above,
    Level,
    Below,
}

/// [A291] A floor's height, about: a shooter more than this over or under the crossing's chest is on another level.
#[cfg(test)]
const LEVEL_M: f32 = 2.5;

#[cfg(test)]
impl Height {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 3] = [Self::Above, Self::Level, Self::Below];

    #[cfg(test)]
    pub(crate) fn of(eye: Vec3, chest: Vec3) -> Self {
        let up = eye.y - chest.y;
        if up > LEVEL_M {
            Self::Above
        } else if up < -LEVEL_M {
            Self::Below
        } else {
            Self::Level
        }
    }

    #[cfg(test)]
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Above => 0,
            Self::Level => 1,
            Self::Below => 2,
        }
    }
}

/// [A291 `smoke.aim_point`] The smoke on a threat's line to a crossing by `rule`, or by the first-point rule with none.
pub(crate) fn smoke_aimed(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    stretch: &[Vec3],
    thin_m: f32,
    for_use: SmokeUse,
    rule: Option<super::super::tuning::AimPoint>,
) -> Option<SmokePlan> {
    use super::super::tuning::AimPoint;
    match rule {
        None => smoke_between(reach, threat_eye, crossing, thin_m, for_use),
        Some(AimPoint::MidLine(mid)) => smoke_mid_line(reach, threat_eye, crossing, stretch, thin_m, for_use, mid),
        Some(AimPoint::NearShooter(near)) => smoke_near_shooter(reach, threat_eye, crossing, stretch, thin_m, for_use, near),
        Some(AimPoint::BestCover(best)) => smoke_best_cover(reach, threat_eye, crossing, stretch, thin_m, for_use, best),
    }
}

/// [A291] What the landing of a smoke plan did to its line, for the counters (switch on or off): whether its cloud stands
/// on the threat (centre within the cloud's radius + [`ON_SHOOTER_CLEAR_M`] of him), how far it is from him and from the
/// crossing, and how much of the crossing's stretch it hides.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Landing {
    pub(crate) on_shooter: bool,
    pub(super) shooter_m: f32,
    pub(super) crossing_m: f32,
    pub(super) hidden: usize,
    pub(super) stretch: usize,
}

/// [A291] A cloud whose centre is within its radius and this of the threat stands on him (the default `MidLine`'s).
const ON_SHOOTER_CLEAR_M: f32 = 2.0;

#[cfg(test)]
impl Landing {
    #[cfg(test)]
    pub(crate) fn of(reach: &Reach<'_>, plan: &SmokePlan, stretch: &[Vec3], thin_m: f32) -> Self {
        let shooter_m = plan.at.distance_xz(plan.line.eye);
        Self {
            on_shooter: shooter_m < reach.grenade.cloud.radius_m + ON_SHOOTER_CLEAR_M,
            shooter_m,
            crossing_m: plan.at.distance_xz(plan.line.crossing),
            hidden: stretch_hidden(reach, plan.at, plan.line.eye, stretch, thin_m),
            stretch: stretch.len(),
        }
    }
}

/// Maximum horizontal error between a `smoke_on` landing and the aimed spot, m.
const SMOKE_ON_MAX_ERR_M: f32 = 6.0;

/// Minimum horizontal clearance from the thrower's feet for a `smoke_on` landing (unless the
/// aimed spot itself is within [`SMOKE_ON_CLOSE_SPOT_M`]), m.
const SMOKE_ON_MIN_CLEAR_M: f32 = 2.5;

/// Horizontal distance within which a `smoke_on` target is intentionally close to the thrower, m.
const SMOKE_ON_CLOSE_SPOT_M: f32 = 5.0;

/// A smoke on a spot (a held spot, its holder's eye `spot_eye`): the floor under it, if the throw reaches it. Its
/// `covers_m` is the smoke on the line from the spot's eye to `toward` (the thrower's side), its line that one (the
/// crossing at `toward`).
pub(crate) fn smoke_on(reach: &Reach<'_>, spot_eye: Vec3, toward: Vec3, for_use: SmokeUse) -> Option<SmokePlan> {
    let base_floor = reach.floor(spot_eye)?;
    let cloud = reach.grenade.cloud;
    let feet = reach.thrower.feet;
    let dx = spot_eye.x - feet.x;
    let dz = spot_eye.z - feet.z;
    let spot_dist = dx.hypot(dz);
    let close_spot = spot_dist <= SMOKE_ON_CLOSE_SPOT_M;
    // Try aiming directly at the spot first; if flat-ground slide overshoots `SMOKE_ON_MAX_ERR_M`,
    // try landing 2 m or 4 m shorter along the throw line so the roll settles on the spot. Wall
    // bounces fail every offset because every arc hits the same wall and bounces back near feet.
    let offsets = [0.0_f32, 2.0, 4.0];
    let mut last_aim = None;
    for short_m in offsets {
        let floor = if short_m == 0.0 {
            base_floor
        } else if spot_dist <= short_m + SMOKE_ON_MIN_CLEAR_M {
            continue;
        } else {
            let frac = (spot_dist - short_m) / spot_dist;
            let probe = Vec3::new(feet.x + dx * frac, spot_eye.y, feet.z + dz * frac);
            let Some(f) = reach.floor(probe) else {
                continue;
            };
            f
        };
        let Some(aim) = reach.aim(floor) else {
            continue;
        };
        let err_xz = aim.rest.distance_xz(spot_eye);
        let vert_ok = spot_eye.y >= aim.rest.y - cloud.below_m && spot_eye.y <= aim.rest.y + cloud.height_m;
        let clear_ok = aim.rest.distance_xz(feet) >= SMOKE_ON_MIN_CLEAR_M || close_spot;
        if err_xz <= SMOKE_ON_MAX_ERR_M && vert_ok && clear_ok {
            return Some(SmokePlan {
                at: aim.rest,
                aim,
                for_use,
                covers_m: reach.smoke_on_line(aim.rest, spot_eye, toward),
                line: SmokeLine { eye: spot_eye, target: toward, crossing: toward },
                placed_by: PlacedBy::OnSpot,
            });
        }
        last_aim = Some((aim.rest, err_xz, vert_ok, clear_ok));
    }
    if let Some((rest, err_xz, vert_ok, clear_ok)) = last_aim {
        log::debug!(
            "smoke: smoke_on rejected ({:?}) err_xz={:.2} vert_ok={} clear_ok={} rest=({:.1},{:.1},{:.1}) spot=({:.1},{:.1},{:.1})",
            for_use,
            err_xz,
            vert_ok,
            clear_ok,
            rest.x,
            rest.y,
            rest.z,
            spot_eye.x,
            spot_eye.y,
            spot_eye.z
        );
    }
    None
}

/// Offset from the enemy container toward the enemy spawn centroid for a steal-cover smoke, m.
pub(super) const STEAL_SMOKE_OFFSET_M: f32 = 4.5;

/// Minimum horizontal distance from enemy container to enemy spawn centroid to offset toward spawn, m.
const STEAL_SMOKE_MIN_SPAWN_M: f32 = 2.0;

/// Computes the spawn-facing smoke landing target for an enemy-container steal (pure O(1) vector
/// math, zero raycasts, zero allocations): `container + unit(enemy_spawn_centroid - container) * 4.5 m`,
/// falling back to `container` when no enemy spawns exist or their centroid is within `2 m`.
pub(crate) fn enemy_container_smoke_target(container: Vec3, enemy_spawns: impl IntoIterator<Item = Vec3>) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let mut count = 0u32;
    for p in enemy_spawns {
        sum = sum + p;
        count += 1;
    }
    if count == 0 {
        return container;
    }
    let n = count as f32;
    let dx = sum.x / n - container.x;
    let dz = sum.z / n - container.z;
    let dist = dx.hypot(dz);
    if dist < STEAL_SMOKE_MIN_SPAWN_M {
        return container;
    }
    Vec3::new(
        container.x + (dx / dist) * STEAL_SMOKE_OFFSET_M,
        container.y,
        container.z + (dz / dist) * STEAL_SMOKE_OFFSET_M,
    )
}

/// Proactive smoke-to-cross against a long-range sniper/camper's held line: chooses a bounded O(1)
/// landing on the crossing choke between the bot and the sniper (`~40-60%` toward the sniper's line,
/// `8-16 m` ahead of the bot) rather than at the sniper's distant feet or behind the bot.
pub(crate) fn smoke_to_cross(
    reach: &Reach<'_>,
    threat_eye: Vec3,
    crossing: Vec3,
    me_feet: Vec3,
    thin_m: f32,
    for_use: SmokeUse,
) -> Option<SmokePlan> {
    let chest = crossing + Vec3::new(0.0, 1.3, 0.0);
    let line_len = chest.distance_xz(threat_eye);
    if line_len < 4.0 {
        return None;
    }
    let fwd_x = crossing.x - me_feet.x;
    let fwd_z = crossing.z - me_feet.z;
    let min_shooter_m = reach.grenade.cloud.radius_m + ON_SHOOTER_CLEAR_M;
    let candidates = [
        0.50_f32,
        0.40,
        0.60,
        (12.0 / line_len).min(0.60),
        (8.0 / line_len).min(0.60),
        (4.0 / line_len).min(0.60),
        0.0,
    ];
    candidates
        .into_iter()
        .filter_map(|frac| {
            let on_line = chest + (threat_eye - chest) * frac;
            let pre_dist = me_feet.distance_xz(on_line);
            if !(6.0..=24.0).contains(&pre_dist) {
                return None;
            }
            let floor = reach.floor(on_line)?;
            let aim = reach.aim(floor)?;
            let rest = aim.rest;
            // Must land ahead of the bot (not behind), outside our immediate feet, and off the sniper's feet.
            let ahead = (rest.x - me_feet.x) * fwd_x + (rest.z - me_feet.z) * fwd_z > 0.0;
            let bot_dist = me_feet.distance_xz(rest);
            if !ahead || bot_dist < 6.5 || rest.distance_xz(threat_eye) < min_shooter_m {
                return None;
            }
            let covers_m = reach.smoke_on_line(rest, threat_eye, chest);
            if covers_m <= thin_m + PLAN_MARGIN_M {
                return None;
            }
            let in_band = (8.0..=16.0).contains(&bot_dist);
            let in_mid = (0.40..=0.60).contains(&frac);
            let mid_err = ((frac - 0.50).abs() * 100.0).round() as u32;
            let covers_dm = (covers_m * 10.0).round() as u32;
            Some((
                (in_band, in_mid, std::cmp::Reverse(mid_err), covers_dm),
                SmokePlan {
                    at: rest,
                    aim,
                    for_use,
                    covers_m,
                    line: SmokeLine { eye: threat_eye, target: chest, crossing },
                    placed_by: PlacedBy::MidLine,
                },
            ))
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, plan)| plan)
}
