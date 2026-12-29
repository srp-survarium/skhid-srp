//! What a bot senses at a think (`player_bots_behaviour.md` §2): the only
//! way enemy facts come to it besides its team's callouts and the cheats.
//!
//! - **Sight:** an enemy inside the view's width and within the range there
//!   ([`SightShape`]), with a clear line from the bot's eyes to some part of
//!   his body on the bullet mesh (`aimpoint`: chest, head, belly, thighs, the
//!   chest's edges, shins; the first that shows ends the test). The rays come from a
//!   budget shared by all bots of the match, and the enemies longest
//!   unchecked go first (research B5).
//! - **Hearing:** the sounds that came since the last think (shots, sprinting, a reload
//!   or switch, a use) within their ranges ([`Hearing`]), placed
//!   with an error that grows with the distance.
//!
//! The noticing delay is not here: it is the memory's (`know::Memory`), so
//! that no layer can skip it. Nor is what leaves hide: whoever asks for the
//! percepts says of each man in a clear line whether the bot notices him
//! ([`sense_looks`]), and one not noticed is heard as a man out of sight.

mod unalarmed;

use mapdata::{RayTree, Vec3};
use night_sight::Way;

use super::kin::{forward, wrap};
use super::aimpoint::{Part, PartsLook};
use super::know::{KnownBattery, LookOutcome, Miss, Percept, Source, TeamKnowledge};
use super::smoke::Veil;
use super::rng::Rng;
use super::tuning::{CheatTuning, Parts, SenseTuning};
use super::view::{MatchView, Place, PlaceView, Sound, SoundKind};
pub(super) use unalarmed::figure;

/// A step's and a sprint's cull in the data, metres (`steps.spl`, where its
/// gain reaches 0: PROVEN, the file).
const STEP_CULL_M: f32 = 17.0;
/// A reload's cull, metres (`weapons_reloading.spl`: PROVEN, the file).
pub(super) const RELOAD_CULL_M: f32 = 9.0;

#[cfg(test)]
thread_local! {
    static SHOTS_HEARD: std::cell::Cell<[u64; 3]> = const { std::cell::Cell::new([0; 3]) };
}

/// A bot's hearing of a shot, for the tests' counts: by the weapon's reach
/// from the table, at the fallback range of an unknown weapon, and from
/// farther than the flat range (`SenseTuning::shot_m`).
#[cfg(test)]
fn shot_heard(table: bool, unknown: bool, far: bool) {
    SHOTS_HEARD.with(|c| {
        let mut n = c.get();
        n[0] += u64::from(table);
        n[1] += u64::from(unknown);
        n[2] += u64::from(far);
        c.set(n);
    });
}

/// The shots heard so far: by the table, at the fallback, from over the flat range.
#[cfg(test)]
pub(super) fn shots_heard() -> [u64; 3] {
    SHOTS_HEARD.with(|c| c.get())
}

/// How far from `from` a sound at `at` is, in 3D.
fn hearing_distance(from: Vec3, at: Vec3) -> f32 {
    (from - at).length()
}

/// The range a sound of `kind` carries: `base` times the hearing cheat,
/// capped at the sound's cull distance in the game data.
fn sound_range(kind: SoundKind, base: f32, hearing: f32) -> f32 {
    let range = hearing * base;
    match kind {
        SoundKind::Sprint | SoundKind::Jump | SoundKind::Trap => range.min(STEP_CULL_M),
        SoundKind::Reload | SoundKind::Switch | SoundKind::PinPull => range.min(RELOAD_CULL_M),
        _ => range,
    }
}

/// How far one sound carries to a bot, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Carries {
    pub(super) to_m: f32,
    /// What it would be on the ground, had the sound no cull and its maker no quiet steps ([`HeardCounts`]); none for a shot, which
    /// carries by its weapon's reach.
    flat_m: Option<f32>,
}

/// Which hearing profile a bot uses: PvP (`Senses::of`) stays bit-for-bit untouched; mission bots use `Unalarmed` or `Searching`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HearingMode {
    Pvp,
    Unalarmed,
    Searching,
}

/// How far the sounds of others carry to a bot, metres ([`SenseTuning`]'s names).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hearing {
    mode: HearingMode,
    /// Every range but a shot's times this.
    keen: f32,
    sprint_m: f32,
    reload_m: f32,
    use_m: f32,
    door_m: f32,
    /// 0: he does not make it out.
    stock_blow_m: f32,
    trap_m: f32,
    step_m: f32,
    crouch_step_m: f32,
    unknown_shot_m: f32,
    /// A quiet shot carries no farther than this; none: as far as the gun's own sound.
    quiet_shot_m: Option<f32>,
    /// A loud shot carries no farther than this in mission modes; none: full weapon reach.
    loud_shot_m: Option<f32>,
}

impl Hearing {
    fn of(tuning: &SenseTuning, cheats: &CheatTuning) -> Self {
        Self {
            mode: HearingMode::Pvp,
            keen: cheats.hearing.max(1.0),
            sprint_m: tuning.sprint_m,
            reload_m: tuning.reload_m,
            use_m: tuning.use_m,
            door_m: tuning.use_m,
            stock_blow_m: 0.0,
            trap_m: tuning.step_m,
            step_m: tuning.step_m,
            crouch_step_m: tuning.ranges.crouch_step_m,
            unknown_shot_m: tuning.shots.unknown_m,
            quiet_shot_m: None,
            loud_shot_m: None,
        }
    }

    /// How far `sound` of `enemy` carries. A shot by its weapon's reach (never farther: the cheat adds none past the game's); quiet
    /// steps (mods 1412 to 1414) soften a sprint and a landing only (floored in mission shapes so close sprints stay audible).
    pub(super) fn sound(&self, sound: &Sound, enemy: &PlaceView) -> Carries {
        let mission = self.mode != HearingMode::Pvp;
        let quiet = if mission { enemy.quiet_steps.min(0.35) } else { enemy.quiet_steps };
        let (base, quiet) = match sound.kind {
            SoundKind::Shot => return Carries { to_m: self.shot(sound), flat_m: None },
            SoundKind::Sprint | SoundKind::Jump => (self.sprint_m, quiet),
            SoundKind::Reload | SoundKind::Switch | SoundKind::PinPull => (self.reload_m, 0.0),
            SoundKind::Use => (self.use_m, 0.0),
            SoundKind::Door => (self.door_m, 0.0),
            SoundKind::StockBlow => (self.stock_blow_m, 0.0),
            SoundKind::Trap => (self.trap_m, 0.0),
        };
        self.carries(sound.kind, base, quiet)
    }

    fn shot(&self, shot: &Sound) -> f32 {
        let carries = shot.reach_m.unwrap_or(self.unknown_shot_m);
        if shot.is_quiet_shot() {
            match self.quiet_shot_m {
                Some(most) => carries.min(most),
                None => carries,
            }
        } else {
            match self.loud_shot_m {
                Some(most) => carries.min(most),
                None => carries,
            }
        }
    }

    /// How far the steps of `enemy` on the move carry, upright or crouched; none: this bot hears no steps.
    fn steps(&self, enemy: &PlaceView) -> Option<Carries> {
        let base = if enemy.crouched() { self.crouch_step_m } else { self.step_m };
        let quiet = if self.mode != HearingMode::Pvp && !enemy.crouched() {
            enemy.quiet_steps.min(0.35)
        } else {
            enemy.quiet_steps
        };
        (self.step_m > 0.0).then(|| self.carries(SoundKind::Sprint, base, quiet))
    }

    fn carries(&self, kind: SoundKind, base: f32, quiet: f32) -> Carries {
        Carries { to_m: sound_range(kind, base, self.keen) * (1.0 - quiet), flat_m: Some(self.keen * base) }
    }
}

/// Places whose starved rays are counted one by one; later ones in the last.
pub(super) const STARVED_PLACES: usize = 32;

/// What a bot's hearing did (A122: the game's ranges, `sense.ranges`, change who hears what but leave
/// no mark in a score, so these say whether they ran).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HeardCounts {
    /// Steps heard: an enemy upright and moving, and a crouched one (heard only under the game's ranges).
    pub(super) steps: u64,
    pub(super) steps_crouched: u64,
    /// Sounds (not a shot heard by its weapon's reach) and steps the flat ranges would have carried to the bot and the
    /// game's did not: past the 3D distance, or past the sound's cull. Always 0 with the flat ranges.
    pub(super) sounds_refused: u64,
    pub(super) steps_refused: u64,
}

impl HeardCounts {
    pub(super) fn add(&mut self, other: &HeardCounts) {
        self.steps += other.steps;
        self.steps_crouched += other.steps_crouched;
        self.sounds_refused += other.sounds_refused;
        self.steps_refused += other.steps_refused;
    }
}

/// The rays a poll may still cast, all bots together, and those refused it. Three looks take from it:
/// - at a battery or a spawner's spot farther than `battery_near_m` ([`sense_batteries`]);
/// - at the floors a carrier's dot may be on (`know::carrier_dot`, Catch the Artifact);
/// - from the eye and the route's next corners to an enemy's last place (`reflex::SightsUp`), after the think's share
///   ([`Self::allow`]) is lifted.
///
/// The looks at the enemies in view ([`sense_looks`]) and at what lies near are cast outside it and only counted
/// ([`Self::exempt`]): no bot goes blind because the others took the rays.
#[derive(Clone, Copy, Debug)]
pub(super) struct RayBudget {
    pub(super) left: u32,
    /// The rays cast outside the budget this poll, at enemies in view and at
    /// batteries and spots within `battery_near_m`: the tally of them.
    pub(super) exempt: u32,
    /// The thinks due in this poll that have not run, the one in turn
    /// included: counted before any ray is cast ([`fair_share`]); 0: not
    /// counted, no limit.
    pub(super) thinks_left: u32,
    /// What the think in turn may still take (`allow`); none: all that is
    /// left.
    allowance: Option<u32>,
    /// Rays asked after the budget ran out or the allowance was spent, by
    /// place (`player_bots_research.md` B5: a starved look is counted, not
    /// recorded as "unseen").
    pub(super) starved_by_place: [u32; STARVED_PLACES],
    /// What the hearing of the think in turn did, until its bot takes it (`BotMeasured::heard`).
    pub(super) heard: HeardCounts,
}

impl RayBudget {
    pub(super) fn new(left: u32) -> Self {
        Self {
            left,
            exempt: 0,
            thinks_left: 0,
            allowance: None,
            starved_by_place: [0; STARVED_PLACES],
            heard: HeardCounts::default(),
        }
    }

    /// One ray for the bot `place`; refused, it is counted.
    pub(super) fn take(&mut self, place: Place) -> bool {
        if self.left == 0 || self.allowance == Some(0) {
            self.starved_by_place[place.min(STARVED_PLACES - 1)] += 1;
            return false;
        }
        self.left -= 1;
        if let Some(allowed) = &mut self.allowance {
            *allowed -= 1;
        }
        true
    }

    /// The rays refused so far.
    pub(super) fn starved(&self) -> u32 {
        self.starved_by_place.iter().sum()
    }

    /// The think in turn may take at most `rays` more ([`fair_share`]);
    /// none: no limit but what is left.
    pub(super) fn allow(&mut self, rays: Option<u32>) {
        self.allowance = rays;
    }
}

/// The most rays one look at a live sight casts: one for each part of the
/// sight's order.
const LOOK_RAYS: u32 = Part::SIGHT_ORDER.len() as u32;

/// The least rays a think's battery looks keep when the poll's budget binds
/// (one look at the nearest battery, its three heights).
const BATTERY_FLOOR_RAYS: u32 = BATTERY_HEIGHTS.len() as u32;

/// The most rays one think's battery looks take from the poll's budget:
/// `battery_rays` looks at a battery's heights. The share is reckoned by
/// them alone; the other looks that take from it ([`RayBudget`]) are few.
pub(super) fn think_most(battery_rays: u32) -> u32 {
    battery_rays * BATTERY_HEIGHTS.len() as u32
}

/// What one think may take from a binding poll's budget: the budget's
/// `left` rays shared by `thinks_left` thinks (the one in turn and those
/// after it, counted before any ray is cast), each of which takes `most` at
/// the most, but never under the floor ([`BATTERY_FLOOR_RAYS`]). Fair across
/// the bot index: without it the first thinks take what they want and the
/// last get none, every poll. `None` while the budget cannot bind, so a poll
/// that does not bind is decided as it was.
pub(super) fn fair_share(left: u32, thinks_left: u32, most: u32) -> Option<u32> {
    let thinks = thinks_left.max(1);
    if u64::from(left) >= u64::from(thinks) * u64::from(most) {
        return None;
    }
    Some((left / thinks).max(BATTERY_FLOOR_RAYS.min(left)))
}

/// How far a bot sees, and what of a man has to show ([`SenseTuning`]'s names).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SightShape {
    view_deg: f32,
    touch_m: f32,
    sight_m: f32,
    edge_m: f32,
    /// How fast he goes before an eye in the dark takes him to walk, and to sprint, m/s.
    step_mps: f32,
    sprint_mps: f32,
    parts: Parts,
    /// Minimum peripheral range at the edge of the view when night-limited, metres (`0.0` = proportional PvP scaling).
    night_edge_floor_m: f32,
    /// When true (unalarmed mission eyes), compute `far` against `range.max(25.0)` instead of night-shrunk `range`.
    decouple_far: bool,
}

impl SightShape {
    fn of(tuning: &SenseTuning) -> Self {
        let &SenseTuning { view_deg, touch_m, sight_m, edge_m, parts, step_speed, sprint_body_mps, .. } = tuning;
        Self {
            view_deg,
            touch_m,
            sight_m,
            edge_m,
            step_mps: step_speed,
            sprint_mps: sprint_body_mps,
            parts,
            night_edge_floor_m: 0.0,
            decouple_far: false,
        }
    }

    /// Whether `enemy` stands where `me` can see a man at the yaw it has now, before any ray. Within `touch_m` he does whatever the yaw.
    /// If so how far off he is: 0 within `touch_m`, 1 as far as it sees in his direction. By a mission's night the
    /// ranges are those that the light where he stands leaves ([`Self::ranges`]).
    fn reaches(&self, me: &PlaceView, enemy: &PlaceView) -> Result<f32, Miss> {
        let distance = enemy.feet.distance_xz(me.feet);
        let (sight_m, edge_m) = self.ranges(me, enemy);
        if distance > sight_m {
            return Err(Miss::Range);
        }
        if distance <= self.touch_m {
            return Ok(0.0);
        }
        let (off, edge) = (off_view(me.feet, me.yaw, enemy.feet), half_view(self.view_deg));
        if off <= edge {
            let range = sight_m + (edge_m - sight_m) * (off / edge);
            if distance <= range {
                // For unalarmed mission guards, stop dividing close distance by a night-shrunk cap (prevents 8-16 s stares at 3-8 m).
                let far = if self.decouple_far {
                    (distance / range.max(25.0)).min(1.0)
                } else {
                    distance / range
                };
                Ok(far)
            } else {
                Err(Miss::Range)
            }
        } else {
            Err(Miss::Cone)
        }
    }

    /// How far `me` sees `enemy` straight ahead and at the edge of the view: its own ranges, and by a mission's night
    /// no farther than the light where he stands lets such eyes. Mission shapes keep a minimum peripheral floor in
    /// metres (`night_edge_floor_m`) so wide-near stealth still reads cleanly.
    fn ranges(&self, me: &PlaceView, enemy: &PlaceView) -> (f32, f32) {
        let within = me.by_night.eyes.zip(enemy.by_night.lit).and_then(|(eyes, lit)| {
            let base = lit.seen_within_m(eyes, self.way(enemy), [me.feet.x, me.feet.z], [enemy.feet.x, enemy.feet.z])?;
            // Mission elevated/lookout bonus (`S-21`): PvP keeps `night_edge_floor_m == 0.0`.
            let elevated = self.night_edge_floor_m > 0.0 && me.feet.y - enemy.feet.y >= 2.5;
            Some(if elevated { base * 1.3 } else { base })
        });
        match within.map(|within| within.max(self.touch_m)) {
            Some(within) if within < self.sight_m => {
                let scaled = self.edge_m * within / self.sight_m;
                let edge = if self.night_edge_floor_m > 0.0 {
                    scaled.max(self.night_edge_floor_m.min(within * 0.65))
                } else {
                    scaled
                };
                (within, edge.min(within))
            }
            _ => (self.sight_m, self.edge_m),
        }
    }

    /// How `him` goes, for an eye in the dark.
    fn way(&self, him: &PlaceView) -> Way {
        let speed = him.speed();
        match (him.crouched(), speed > self.step_mps) {
            (true, false) => Way::CrouchedStill,
            (true, true) => Way::CrouchedWalk,
            (false, false) => Way::Still,
            (false, true) if him.keys & crate::v026g::drive::key::SPRINT != 0 && speed >= self.sprint_mps => Way::Sprint,
            (false, true) => Way::Walk,
        }
    }
}

/// Why `enemy`, seen at `since` (or never) by `me`, cannot be seen now,
/// before any ray: dead, gone, or another life than the one seen
/// (`PlaceView::spawned`); out of the range or outside the view of
/// [`SightShape`].
pub(super) fn gate(
    me: &PlaceView,
    enemy: &PlaceView,
    since: u32,
    tuning: &SenseTuning,
) -> Result<(), Miss> {
    if !enemy.alive || !enemy.present || enemy.spawned > since {
        return Err(Miss::Dead);
    }
    SightShape::of(tuning).reaches(me, enemy).map(|_| ())
}

/// One look at `enemy`, whose sight began at `since`: [`gate`], then rays
/// from `rays` to the parts in [`Part::SIGHT_ORDER`] (as [`sense`] tests a
/// new enemy), the first that shows ends it. Pure: no random draw, no
/// memory. The ray budget running out before any part showed is
/// [`LookOutcome::Untested`], not a negative. A think's tests of the
/// enemies in view give it their own [`RayBudget::new`]`(`[`LOOK_RAYS`]`)`
/// ([`sense_looks`]), so they are never starved.
#[cfg(test)]
fn look(
    me: &PlaceView,
    enemy: &PlaceView,
    since: u32,
    sight: &RayTree,
    tuning: &SenseTuning,
    rays: &mut RayBudget,
) -> LookOutcome {
    if let Err(miss) = gate(me, enemy, since, tuning) {
        return LookOutcome::Failed(miss);
    }
    ray_test(me, enemy, tuning.parts, me.known_at.max(enemy.known_at), sight, Veil::Clear, rays).0
}

/// [`look`]'s rays at the parts of `enemy` that have to show, through `veil` (`smoke.rs`): a part the smoke hides is not
/// looked at, and a look that found none showing with one hidden so is lost to smoke ([`Miss::Smoke`]). When dead-reckoning drifted two
/// colliding point-blank enemies apart past `thin_m` inside smoke, re-tests against their fresh
/// authoritative world-fix positions (still casting full bullet-mesh wall rays) and returns the
/// enemy's world-fix feet when that fallback saw them.
fn ray_test(
    me: &PlaceView,
    enemy: &PlaceView,
    parts: Parts,
    clock: u32,
    sight: &RayTree,
    veil: Veil<'_>,
    rays: &mut RayBudget,
) -> (LookOutcome, Option<(Vec3, Vec3)>) {
    let mut starved = false;
    let looked = super::aimpoint::look_parts(parts, me.eye(), enemy, sight, veil, || {
        let given = rays.take(me.place);
        starved |= !given;
        given
    });
    let outcome = match (looked, starved) {
        (PartsLook::Shows, _) => LookOutcome::Seen,
        (_, true) => LookOutcome::Untested,
        (PartsLook::Smoke, false) => LookOutcome::Failed(Miss::Smoke),
        (PartsLook::Hidden, false) => LookOutcome::Failed(Miss::Blocked),
    };
    if outcome == LookOutcome::Failed(Miss::Smoke)
        && let Some(thin_m) = veil.thin_m()
        && let Some((my_fix, their_fix)) = super::view::close_fix_contact(me, enemy, clock, thin_m)
    {
        let fix_eye = super::view::still_eye(my_fix, me.crouched());
        let fix_enemy = PlaceView { feet: their_fix, ..enemy.clone() };
        let mut fix_starved = false;
        let fix_looked = super::aimpoint::look_parts(parts, fix_eye, &fix_enemy, sight, veil, || {
            let given = rays.take(me.place);
            fix_starved |= !given;
            given
        });
        let fix_outcome = match (fix_looked, fix_starved) {
            (PartsLook::Shows, _) => LookOutcome::Seen,
            (_, true) => LookOutcome::Untested,
            (PartsLook::Smoke, false) => LookOutcome::Failed(Miss::Smoke),
            (PartsLook::Hidden, false) => LookOutcome::Failed(Miss::Blocked),
        };
        return (fix_outcome, (fix_outcome == LookOutcome::Seen).then_some((fix_eye, their_fix)));
    }
    (outcome, None)
}

/// Whether `to` lies within the view of a body facing `yaw` (`view_deg`
/// wide).
pub(super) fn in_view(from: Vec3, yaw: f32, to: Vec3, view_deg: f32) -> bool {
    off_view(from, yaw, to) <= half_view(view_deg)
}

/// How far off the middle of the view of a body facing `yaw` `to` lies, radians.
fn off_view(from: Vec3, yaw: f32, to: Vec3) -> f32 {
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    if dx.abs() + dz.abs() < 1e-3 {
        return 0.0;
    }
    let facing = forward(yaw);
    wrap(super::kin::yaw_of([dx, dz]) - super::kin::yaw_of(facing)).abs()
}

/// How far off its middle a view `view_deg` wide ends, radians.
fn half_view(view_deg: f32) -> f32 {
    view_deg.to_radians() * 0.5
}

/// Whether the view of `him` lies within `within_deg` of the line from his eye to `at`.
pub(super) fn aims_at(him: &PlaceView, at: Vec3, within_deg: f32) -> bool {
    let to = at - him.eye();
    let ([x, z], (up, level)) = (forward(him.yaw), him.pitch.sin_cos());
    let along = to.x * x * level + to.y * up + to.z * z * level;
    along >= to.length() * within_deg.to_radians().cos()
}

/// The enemies to look at in turn: those whose sight is live first (a
/// re-test of what is seen comes before a search for a new enemy), and each
/// group the longest unchecked first (`tested`: when a ray test of him last
/// came to an answer; 0 for one never tested), ties in the order given.
pub(super) fn look_order(
    enemies: &[Place],
    live: impl Fn(Place) -> bool,
    tested: impl Fn(Place) -> u32,
) -> Vec<Place> {
    let mut order = enemies.to_vec();
    order.sort_by_key(|&who| (!live(who), tested(who)));
    order
}

/// How far a bot's senses reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Senses {
    sight: SightShape,
    pub(super) hearing: Hearing,
}

impl Senses {
    /// The tuning's, with the hearing cheat in them.
    pub(super) fn of(tuning: &SenseTuning, cheats: &CheatTuning) -> Self {
        Self { sight: SightShape::of(tuning), hearing: Hearing::of(tuning, cheats) }
    }
}

/// What a bot looks by: itself, the match, the bullet mesh, the smoke over it ([`Veil::Clear`]: none), and the tuning.
#[derive(Clone, Copy)]
pub(super) struct LookFrom<'a> {
    pub(super) me: &'a PlaceView,
    pub(super) view: &'a MatchView,
    pub(super) sight: &'a RayTree,
    pub(super) veil: Veil<'a>,
    pub(super) tuning: &'a SenseTuning,
}

/// The percepts of [`sense_looks_through`].
#[cfg(test)]
pub(super) fn sense(
    from: &LookFrom<'_>,
    cheats: &CheatTuning,
    order: &[Place],
    rays: &mut RayBudget,
    rng: &mut Rng,
) -> Vec<Percept> {
    sense_looks_through(from, cheats, order, rays, rng).0
}

/// [`sense_looks`] of a bot that notices every man at once and to whom every sound is new.
#[cfg(test)]
pub(super) fn sense_looks_through(
    from: &LookFrom<'_>,
    cheats: &CheatTuning,
    order: &[Place],
    rays: &mut RayBudget,
    rng: &mut Rng,
) -> (Vec<Percept>, Vec<(Place, LookOutcome)>) {
    sense_looks(from, &Senses::of(from.tuning, cheats), &from.view.sounds, order, |_, _, _| true, rays, rng)
}

/// The percepts of the bot `from.me` now by `senses`, `sounds` being those new to it (`order` gives the enemies to look at first,
/// [`look_order`]), and with them what each enemy looked at came to: seen, or failed (past the sight's range, outside the view, dead,
/// or no part showing). An enemy of the bot's own team is not looked at. An enemy whose parts are behind smoke is not seen
/// (`smoke.rs`), and a look that found him so is [`Miss::Smoke`]. `notices` is asked of each man some part of whom shows, with the
/// percept he would be and how far off he is ([`SightShape::reaches`]): one it refuses is not seen, his look [`Miss::Leaves`]. The rays
/// are counted in `rays.exempt`, not taken from it.
pub(super) fn sense_looks(
    from: &LookFrom<'_>,
    senses: &Senses,
    sounds: &[Sound],
    order: &[Place],
    mut notices: impl FnMut(&PlaceView, &Percept, f32) -> bool,
    rays: &mut RayBudget,
    rng: &mut Rng,
) -> (Vec<Percept>, Vec<(Place, LookOutcome)>) {
    let LookFrom { me, view, sight, veil, tuning } = *from;
    let mut out = Vec::new();
    let mut looks = Vec::new();
    if !me.alive {
        return (out, looks);
    }
    for &who in order {
        let Some(enemy) = view.place(who) else {
            continue;
        };
        if !view.is_foe(me.side, enemy) {
            continue;
        }
        if !enemy.alive || !enemy.present {
            looks.push((who, LookOutcome::Failed(Miss::Dead)));
            continue;
        }
        let far = match senses.sight.reaches(me, enemy) {
            Ok(far) => far,
            Err(miss) => {
                let smoke_contact = miss == Miss::Cone
                    && veil
                        .thin_m()
                        .and_then(|thin_m| super::view::close_fix_contact(me, enemy, view.clock, thin_m))
                        .is_some();
                if !smoke_contact {
                    looks.push((who, LookOutcome::Failed(miss)));
                    continue;
                }
                0.0
            }
        };
        // [aimpoint] Seen when some part of him shows, not only the eyes
        // or the chest: legs on a stair, a head over a wall. An enemy in
        // the view and in range is tested whole, whatever the poll's budget
        // has left (at most [`LOOK_RAYS`], one test a think): a bot that
        // cannot see what is in front of it, because the others took the
        // rays, is no fair bot.
        let mut own = RayBudget::new(LOOK_RAYS);
        let (outcome, fix_at) = ray_test(me, enemy, senses.sight.parts, view.clock, sight, veil, &mut own);
        rays.exempt += LOOK_RAYS - own.left;
        if outcome == LookOutcome::Seen {
            let mut percept = seen_percept(enemy, view);
            if let Some((_, at)) = fix_at {
                percept.at = at;
            }
            if !notices(enemy, &percept, far) {
                looks.push((who, LookOutcome::Failed(Miss::Leaves)));
                continue;
            }
            out.push(percept);
            #[cfg(test)]
            if let Some((fix_eye, their_fix)) = fix_at {
                super::smoke::tally::looked_seen(
                    me.place,
                    enemy.place,
                    super::smoke::tally::SeenLook {
                        time: view.clock,
                        eye: fix_eye,
                        feet: their_fix,
                        crouched: enemy.crouched(),
                        yaw: enemy.yaw,
                    },
                );
            } else {
                super::smoke::tally::record_seen(me, enemy, view.clock);
            }
        }
        looks.push((who, outcome));
    }
    for sound in sounds {
        let Some(enemy) = view.place(sound.from) else {
            continue;
        };
        if !view.is_foe(me.side, enemy) {
            continue;
        }
        let Carries { to_m: range, flat_m } = senses.hearing.sound(sound, enemy);
        let distance = hearing_distance(me.feet, sound.at);
        if distance > range && flat_m.is_some_and(|flat_m| me.feet.distance_xz(sound.at) <= flat_m) {
            rays.heard.sounds_refused += 1;
            if sound.kind == SoundKind::Switch {
                log::debug!(
                    "switch sound from place {} refused for player {} at {:.1} m (cull {:.1} m)",
                    sound.from,
                    me.place,
                    distance,
                    range
                );
            }
        }
        let wall_occludes = senses.hearing.mode != HearingMode::Pvp;
        let wall_capped = |base: f32, target: Vec3, loud_shot: bool| {
            // Dual-ray check: low cover (crates, barrels, fenders) lets the upper ray pass with 1.0x hearing;
            // only solid full-height walls/ceilings blocking both rays attenuate sound.
            if !wall_occludes || sight.visible(me.eye(), target) || sight.visible(me.eye(), target + Vec3::new(0.0, 1.0, 0.0)) {
                base
            } else if loud_shot {
                base * 0.75
            } else {
                base * 0.65
            }
        };
        let eff_range = wall_capped(range, sound.at + Vec3::new(0.0, 1.0, 0.0), sound.kind == SoundKind::Shot && !sound.is_quiet_shot());
        if distance > eff_range
            || out
                .iter()
                .any(|p| p.who == sound.from && p.source == Source::Seen)
        {
            continue;
        }
        #[cfg(test)]
        if sound.kind == SoundKind::Shot {
            shot_heard(
                sound.reach_m.is_some(),
                sound.reach_m.is_none(),
                distance > tuning.shot_m,
            );
        }
        let error = distance * tuning.heard_error;
        let (dx, dz) = (rng.range(-error, error), rng.range(-error, error));
        out.push(Percept {
            who: sound.from,
            at: Vec3::new(sound.at.x + dx, sound.at.y, sound.at.z + dz),
            error_m: error,
            time: sound.time,
            source: Source::Heard,
            busy: sound.kind == SoundKind::Shot,
        });
    }
    // Footsteps (`SenseTuning::step_m`): an enemy walking upright near by,
    // not seen and not heard otherwise at this think.
    for enemy in &view.places {
        if !enemy.alive
            || !enemy.present
            || !view.is_foe(me.side, enemy)
            || enemy.speed() <= tuning.step_speed
            || out.iter().any(|p| p.who == enemy.place)
        {
            continue;
        }
        let Some(Carries { to_m: range, flat_m }) = senses.hearing.steps(enemy) else {
            continue;
        };
        let distance = hearing_distance(me.feet, enemy.feet);
        let heard = &mut rays.heard;
        let wall_occludes = senses.hearing.mode != HearingMode::Pvp;
        let eff_range = if wall_occludes
            && !sight.visible(me.eye(), enemy.chest())
            && !sight.visible(me.eye(), enemy.chest() + Vec3::new(0.0, 1.0, 0.0))
        {
            range * 0.65
        } else {
            range
        };
        if distance > eff_range {
            heard.steps_refused += u64::from(flat_m.is_some_and(|flat_m| me.feet.distance_xz(enemy.feet) <= flat_m));
            continue;
        }
        let crouched = enemy.crouched();
        heard.steps += u64::from(!crouched);
        heard.steps_crouched += u64::from(crouched);
        let error = distance * tuning.heard_error;
        let (dx, dz) = (rng.range(-error, error), rng.range(-error, error));
        out.push(Percept {
            who: enemy.place,
            at: Vec3::new(enemy.feet.x + dx, enemy.feet.y, enemy.feet.z + dz),
            error_m: error,
            time: view.clock,
            source: Source::Heard,
            busy: false,
        });
    }
    (out, looks)
}

/// The percept of an enemy found by a ray test at `view`'s clock.
fn seen_percept(enemy: &PlaceView, view: &MatchView) -> Percept {
    Percept {
        who: enemy.place,
        at: enemy.feet,
        error_m: 0.0,
        time: view.clock,
        source: Source::Seen,
        busy: enemy.speed() > 1.0 || enemy.keys & crate::v026g::drive::key::FIRE != 0,
    }
}

/// Where a lying battery is looked at, metres over its position: just over the top, the middle and near the foot. The
/// client's battery (`gameplay/victory_items/default.options`, model `item/quest/electrobox`) collides as a box of half
/// sizes 0.3 x 0.12 x 0.16 m set 0.12 m up from the model (`!victory_item_collision!`, read from resources.db): 0.24 m high.
/// A world's saved position of a lying battery is that box's CENTRE, 0.12 m over its floor (`docs/notes/using_the_world.md`:
/// hits from above land a median 0.114 m over it, a standing capsule's centre 0.784 m over it), so the box spans -0.12 to
/// +0.12 m about the position: the same three points as before (0.01 m over the top, the middle, 0.04 m over the floor),
/// measured from the centre and not from the foot.
const BATTERY_HEIGHTS: [f32; 3] = [0.13, 0.0, -0.08];


/// What a bot may look at for its team's battery knowledge.
#[derive(Clone, Copy, Debug, PartialEq)]
enum BatteryLook {
    /// A battery lying where the team does not know it.
    Battery(usize, Vec3),
    /// A spot where the team believes a battery lies and it does not.
    Gone(usize, Vec3),
    /// A battery spawner's spot worth a look.
    Spawner(usize, Vec3),
}

/// With the battery cheat off: what the bot `me` sees of the batteries for
/// its team (`player_bots_behaviour.md` §2: "a battery a bot sees becomes
/// known to its team"). A battery lying in the view, within
/// `battery_sight_m`, in a clear line on the bullet mesh (or within
/// `battery_near_m`) becomes known where it lies, and is put right when it
/// lies over `battery_moved_m` from the spot known: a take aims at that
/// spot, and the use's ray must meet the box (half sizes 0.3 x 0.12 x
/// 0.16 m). With 1.5 m there, a battery an enemy took and dropped dead
/// 0.7 m on, unseen, stayed known where it had been, and team 0's bots
/// aimed at the empty spot from a metre for two minutes (the owner's match
/// 0x4da3b51d, battery 3, 135-262 s: 7 "took no battery" stands, their
/// views 0.5-10 degrees off the old spot in the worlds, 23-55 off the
/// battery; team 1's bot, on its HUD's spot, took it at its first use).
/// A spot believed to hold one, so seen empty, is forgotten; a spawner's
/// spot so seen is checked.
/// Nearest first, at most `battery_rays` rays from the poll's budget.
/// `worth(spawner)` says which spawners are worth a look.
/// Through `veil`: a battery, or a spawner's spot seen empty, behind smoke is not seen (`smoke.rs`, no ray cast for
/// a line it hides).
pub(super) fn sense_batteries(
    from: &LookFrom<'_>,
    spawners: &[mapdata::BatterySpawner],
    team: &mut TeamKnowledge,
    worth: impl Fn(usize) -> bool,
    rays: &mut RayBudget,
) {
    use super::view::BatteryState;
    let LookFrom { me, view, sight, veil, tuning } = *from;
    if !me.alive {
        return;
    }
    let eye = me.eye();
    let near = |at: Vec3| {
        at.distance_xz(me.feet) <= tuning.battery_near_m && (at.y - me.feet.y).abs() < 2.0
    };
    let lying_at = |battery: usize, at: Vec3| matches!(view.batteries.get(battery), Some(BatteryState::Free(real)) if real.distance_xz(at) <= 1.5);
    let mut looks: Vec<(f32, BatteryLook)> = Vec::new();
    let mut consider = |look: BatteryLook, at: Vec3| {
        let distance = (at - eye).length();
        if near(at)
            || (distance <= tuning.battery_sight_m && in_view(me.feet, me.yaw, at, tuning.view_deg))
        {
            looks.push((distance, look));
        }
    };
    for (battery, state) in view.batteries.iter().enumerate() {
        if let BatteryState::Free(at) = *state
            && team
                .battery(battery)
                .is_none_or(|k| (k.at - at).length() > tuning.battery_moved_m)
        {
            consider(BatteryLook::Battery(battery, at), at);
        }
    }
    for (battery, known) in team.loose.batteries.iter().enumerate() {
        if let Some(known) = known
            && !known.hud
            && !lying_at(battery, known.at)
        {
            consider(BatteryLook::Gone(battery, known.at), known.at);
        }
    }
    for (index, spawner) in spawners.iter().enumerate() {
        if worth(index) {
            consider(BatteryLook::Spawner(index, spawner.item), spawner.item);
        }
    }
    let sees_near = |at: Vec3, heights: &[f32], rays: &mut RayBudget| {
        for &up in heights {
            let point = at + Vec3::new(0.0, up, 0.0);
            if veil.hides(eye, point) {
                continue;
            }
            rays.exempt += 1;
            if super::aimpoint::sight_line(sight, eye, point) {
                return true;
            }
        }
        false
    };
    // A spot where an enemy carrier died is looked at once a bot of the
    // team stands by it with a clear unsmoked line of sight: what lies
    // there it sees within `battery_near_m`.
    team.loose.looks
        .retain(|look| !(near(look.at) && sees_near(look.at, &BATTERY_HEIGHTS, rays)));
    if looks.is_empty() {
        return;
    }
    looks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cast = 0;
    // `cast` counts only the looks tried by ray, not every look.
    #[allow(clippy::explicit_counter_loop)]
    'looks: for (_, look) in looks {
        let at = match look {
            BatteryLook::Battery(_, at)
            | BatteryLook::Gone(_, at)
            | BatteryLook::Spawner(_, at) => at,
        };
        // A battery, and a spot believed to hold one, are tried at the
        // box's top, middle and foot (0.24 m high about its position, the box's centre, `BATTERY_HEIGHTS`): a
        // ledge or a nook may hide one and show another, and a take's
        // stand has its line to the middle (a spot on a crate seen empty
        // from below is forgotten, not tried at every stand). A spawner's
        // spot only at the top, as before.
        let heights: &[f32] = match look {
            BatteryLook::Battery(..) | BatteryLook::Gone(..) => &BATTERY_HEIGHTS,
            BatteryLook::Spawner(..) => &BATTERY_HEIGHTS[..1],
        };
        // How it was seen, for the note: near, or the height of the first
        // clear line (the ones before it blocked).
        let seen = if near(at) {
            sees_near(at, heights, rays).then(|| "near".to_string())
        } else {
            if cast >= tuning.battery_rays {
                break;
            }
            cast += 1;
            let mut seen = None;
            for (k, &up) in heights.iter().enumerate() {
                if !rays.take(me.place) {
                    break 'looks;
                }
                let point = at + Vec3::new(0.0, up, 0.0);
                if !veil.hides(eye, point) && super::aimpoint::sight_line(sight, eye, point) {
                    seen = Some(format!("a clear line at +{up:.2} m, {k} blocked before it"));
                    break;
                }
            }
            seen
        };
        let Some(how) = seen else {
            continue;
        };
        let by = |what: &str| {
            format!(
                "{what} by player {} from [{:.1}, {:.1}, {:.1}], {how}",
                me.place, eye.x, eye.y, eye.z
            )
        };
        match look {
            BatteryLook::Battery(battery, at) => team.change_battery(
                battery,
                Some(KnownBattery {
                    at,
                    time: view.clock,
                    hud: false,
                }),
                || by("seen"),
            ),
            BatteryLook::Gone(battery, _) => {
                team.change_battery(battery, None, || by("seen empty"))
            }
            BatteryLook::Spawner(index, _) => team.saw_spawner(index, view.clock),
        }
    }
}

/// The noticing delay for a sight at `distance`: near to far, shorter for
/// a busy enemy, times the skill's factor.
pub(super) fn notice_ms(tuning: &SenseTuning, distance: f32, busy: bool, skill_factor: f32) -> u32 {
    let t = (distance / tuning.notice_far_m).clamp(0.0, 1.0);
    let base = tuning.notice_near_ms as f32
        + (tuning.notice_far_ms as f32 - tuning.notice_near_ms as f32) * t;
    let base = if busy {
        base * tuning.notice_moving
    } else {
        base
    };
    (base * skill_factor) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::side::{Relations, Side};
    use crate::v026g::bots::tuning::Tuning;
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::view::Sound;

    /// The tuning with the owner's options off (the bots as they were): what a test of an option's effect starts from.
    fn off() -> Tuning {
        Tuning::all_off()
    }

    pub(super) fn place(place: Place, team: u8, feet: Vec3, yaw: f32) -> PlaceView {
        PlaceView {
            place,
            side: Side::of_byte(team),
            part: crate::v026g::bots::side::Part::Whole,
            bot: place == 0,
            present: true,
            alive: true,
            feet,
            yaw,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 1.0,
            spawned: 0,
            kills: 0,
            deaths: 0,
            streak: 0,
            carried: Carried::Nothing,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            seat_height_m: None,
            fix_feet: None,
            colliding_with_player: false,
            by_night: Default::default(),
        }
    }

    fn view(places: Vec<PlaceView>, sounds: Vec<Sound>) -> MatchView {
        MatchView { sounds: sounds.into(), ..MatchView::for_test(1_000, places) }
    }

    #[test]
    fn an_enemy_in_view_with_a_clear_line_is_seen_one_behind_is_only_heard() {
        // Facing +z (yaw 0): one enemy ahead, one behind firing.
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let ahead = place(1, 1, Vec3::new(0.0, 0.0, 30.0), 0.0);
        let behind = place(2, 1, Vec3::new(0.0, 0.0, -20.0), 0.0);
        let shot = Sound {
            from: 2,
            kind: SoundKind::Shot,
            at: behind.feet,
            time: 900,
            reach_m: None,
        };
        let view = view(vec![me.clone(), ahead, behind], vec![shot]);
        let sight = RayTree::build(&[]);
        let mut rays = RayBudget::new(10);
        let percepts = sense(
            &LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &off().sense },
            &off().cheats,
            &[1, 2],
            &mut rays,
            &mut Rng::new(1),
        );
        assert_eq!(percepts.len(), 2, "{percepts:?}");
        assert_eq!((percepts[0].who, percepts[0].source), (1, Source::Seen));
        assert_eq!((percepts[1].who, percepts[1].source), (2, Source::Heard));
        assert!(percepts[1].error_m > 0.0 && percepts[1].busy);
        // With the refresh an enemy in view is tested all the same (outside the budget, counted apart),
        // and nothing is starved.
        let mut none = RayBudget::new(0);
        let percepts = sense(
            &LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &refreshed() },
            &off().cheats,
            &[1, 2],
            &mut none,
            &mut Rng::new(1),
        );
        assert!(percepts.iter().any(|p| p.who == 1 && p.source == Source::Seen));
        assert_eq!((none.left, none.starved(), none.exempt), (0, 0, 1));
    }

    /// A man of a party that this one leaves alone is no enemy to its senses, before its eyes and firing; of a party it fights he is.
    #[test]
    fn a_man_of_a_side_at_peace_is_not_sensed() {
        let me = PlaceView { side: Side::party(1), ..place(0, 0, Vec3::ZERO, 0.0) };
        let him = PlaceView { side: Side::party(5), ..place(1, 0, Vec3::new(0.0, 0.0, 30.0), 0.0) };
        let shot = Sound { from: 1, kind: SoundKind::Shot, at: him.feet, time: 900, reach_m: None };
        let sight = RayTree::build(&[]);
        let sensed = |relations: Relations| {
            let view = MatchView { relations, ..view(vec![me.clone(), him.clone()], vec![shot]) };
            let look = LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &off().sense };
            sense(&look, &off().cheats, &[1], &mut RayBudget::new(10), &mut Rng::new(1)).len()
        };
        assert_eq!(sensed(Relations::at_peace_for_test(&[[1, 5]])), 0);
        assert!(sensed(Relations::default()) > 0);
    }

    /// A man aims at a point when his view, up and down too, lies within the angle of the line from his eye to it.
    #[test]
    fn a_man_aims_at_what_his_view_lies_on() {
        // On a roof 6 m up, the bot 10 m before him on the ground.
        let mut him = place(1, 1, Vec3::new(0.0, 6.0, 0.0), 0.0);
        let bot = Vec3::new(0.0, 1.2, 10.0);
        assert!(!aims_at(&him, bot, 6.0), "level, over the bot's head");
        him.pitch = -(him.eye().y - bot.y).atan2(10.0);
        assert!(aims_at(&him, bot, 1.0));
        for (off_deg, at) in [(5.0f32, true), (7.0, false)] {
            assert_eq!(aims_at(&PlaceView { pitch: him.pitch + off_deg.to_radians(), ..him.clone() }, bot, 6.0), at, "{off_deg} degrees up");
        }
        him.yaw = 0.5;
        assert!(!aims_at(&him, bot, 6.0), "beside it");
        him.yaw = std::f32::consts::PI;
        assert!(!aims_at(&him, bot, 6.0), "away from it");
    }

    /// A trap that went off under an enemy is heard like his steps
    /// (`SenseTuning::step_m`): within it, by his enemies only.
    #[test]
    fn a_trap_that_went_off_under_an_enemy_is_heard_at_the_range_of_his_steps() {
        let tuning = SenseTuning::default();
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let hear = |victim: PlaceView| {
            let snap = Sound {
                from: victim.place,
                kind: SoundKind::Trap,
                at: victim.feet,
                time: 900,
                reach_m: None,
            };
            let view = view(vec![me.clone(), victim], vec![snap]);
            sense(
                &LookFrom { me: &me, view: &view, sight: &RayTree::build(&[]), veil: Veil::Clear, tuning: &tuning },
                &CheatTuning::default(),
                &[1],
                &mut RayBudget::new(0),
                &mut Rng::new(1),
            )
        };
        let near = hear(place(1, 1, Vec3::new(0.0, 0.0, -tuning.step_m * 1.1), 0.0));
        assert_eq!(near.len(), 1, "{near:?}");
        assert_eq!((near[0].who, near[0].source, near[0].busy), (1, Source::Heard, false));
        assert!(hear(place(1, 1, Vec3::new(0.0, 0.0, -tuning.step_m * 1.3), 0.0)).is_empty());
        assert!(hear(place(1, 0, Vec3::new(0.0, 0.0, -2.0), 0.0)).is_empty(), "a mate's");
    }

    /// Match 0x6da44bbb at 662-677 s: an enemy at arm's length behind, in a
    /// clear line, is seen (`touch_m`); one farther behind is not, nor one
    /// as near behind a wall, nor any with the rule off.
    #[test]
    fn an_enemy_at_arms_length_behind_is_seen_unless_a_wall_is_between() {
        // Facing +z (yaw 0); both enemies behind.
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let close = place(1, 1, Vec3::new(0.3, 0.0, -1.2), 0.0);
        let farther = place(2, 1, Vec3::new(-0.3, 0.0, -3.0), 0.0);
        let view = view(vec![me.clone(), close, farther], vec![]);
        let seen = |sight: &RayTree, tuning: &SenseTuning| -> Vec<Place> {
            sense(
                &LookFrom { me: &me, view: &view, sight, veil: Veil::Clear, tuning },
                &CheatTuning::default(),
                &[1, 2],
                &mut RayBudget::new(20),
                &mut Rng::new(1),
            )
            .iter()
            .filter(|p| p.source == Source::Seen)
            .map(|p| p.who)
            .collect()
        };
        let open = RayTree::build(&[]);
        let tuning = SenseTuning {
            touch_m: 2.0,
            step_m: 0.0,
            ..SenseTuning::default()
        };
        assert_eq!(seen(&open, &tuning), vec![1]);
        // A wall across z = -0.6, floor to ceiling.
        let (a, b) = (Vec3::new(-5.0, -1.0, -0.6), Vec3::new(5.0, -1.0, -0.6));
        let (c, d) = (Vec3::new(5.0, 4.0, -0.6), Vec3::new(-5.0, 4.0, -0.6));
        let walled = RayTree::from_corners([[a, b, c], [a, c, d]]);
        assert!(seen(&walled, &tuning).is_empty());
        let off = SenseTuning {
            touch_m: 0.0,
            ..tuning
        };
        assert!(seen(&open, &off).is_empty());
    }

    /// Audit issue 4: footsteps, by the flat ranges ([`HearingRanges::Flat`]; the
    /// game's are below). An enemy walking upright behind within `step_m` is
    /// heard; one crouched, one standing, one farther is not.
    #[test]
    fn a_walking_enemy_near_behind_is_heard_by_his_steps() {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let walking = |p: Place, z: f32, keys: u32, speed: f32| PlaceView {
            velocity: [speed, 0.0],
            keys,
            ..place(p, 1, Vec3::new(0.5, 0.0, z), 0.0)
        };
        let view = view(
            vec![
                me.clone(),
                walking(1, -4.0, 0, 3.0),
                walking(2, -3.0, crate::v026g::drive::key::CROUCH, 2.0),
                walking(3, -2.0, 0, 0.0),
                walking(4, -12.0, 0, 3.0),
            ],
            vec![],
        );
        let tuning = SenseTuning {
            step_m: 8.0,
            ranges: crate::v026g::bots::tuning::HearingRanges { crouch_step_m: 0.0 },
            ..off().sense
        };
        let percepts = sense(
            &LookFrom { me: &me, view: &view, sight: &RayTree::build(&[]), veil: Veil::Clear, tuning: &tuning },
            &off().cheats,
            &[1, 2, 3, 4],
            &mut RayBudget::new(10),
            &mut Rng::new(1),
        );
        let heard: Vec<Place> = percepts
            .iter()
            .filter(|p| p.source == Source::Heard)
            .map(|p| p.who)
            .collect();
        assert_eq!(heard, vec![1], "{percepts:?}");
        assert!(percepts[0].at.distance_xz(Vec3::new(0.5, 0.0, -4.0)) <= 4.0 * tuning.heard_error * 1.5);
        // Off (0): nothing.
        let percepts = sense(
            &LookFrom { me: &me, view: &view, sight: &RayTree::build(&[]), veil: Veil::Clear, tuning: &SenseTuning {
                step_m: 0.0,
                ..tuning
            } },
            &off().cheats,
            &[1, 2, 3, 4],
            &mut RayBudget::new(10),
            &mut Rng::new(1),
        );
        assert!(percepts.is_empty(), "{percepts:?}");
    }

    /// The places heard (not seen) by bot 0 at the origin, with
    /// the hearing cheat at `hearing`.
    fn heard_by(crouch_step_m: f32, hearing: f32, view: &MatchView, who: &[Place]) -> Vec<Place> {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let tuning = SenseTuning {
            ranges: crate::v026g::bots::tuning::HearingRanges { crouch_step_m },
            ..SenseTuning::default()
        };
        let cheats = CheatTuning {
            hearing,
            ..CheatTuning::default()
        };
        sense(
            &LookFrom { me: &me, view, sight: &RayTree::build(&[]), veil: Veil::Clear, tuning: &tuning },
            &cheats,
            who,
            &mut RayBudget::new(10),
            &mut Rng::new(1),
        )
        .iter()
        .filter(|p| p.source == Source::Heard)
        .map(|p| p.who)
        .collect()
    }

    /// H1b: a crouched mover is heard within the crouched step's range, by the distance in 3D.
    #[test]
    fn a_crouched_mover_is_heard_within_the_crouched_steps_range_in_3d() {
        let crouch = crate::v026g::drive::key::CROUCH;
        let mover = |p: Place, at: Vec3, keys: u32| PlaceView {
            velocity: [2.5, 0.0],
            keys,
            ..place(p, 1, at, 0.0)
        };
        let view = view(
            vec![
                place(0, 0, Vec3::ZERO, 0.0),
                mover(1, Vec3::new(0.5, 0.0, -4.0), crouch),
                mover(2, Vec3::new(0.5, 0.0, -6.0), crouch),
                // 4 m across and 3.4 m under: 5.2 m in 3D.
                mover(3, Vec3::new(0.5, -3.4, -4.0), crouch),
                mover(4, Vec3::new(0.5, 0.0, -7.0), 0),
                mover(5, Vec3::new(0.5, 0.0, -9.0), 0),
            ],
            vec![],
        );
        let all = [1, 2, 3, 4, 5];
        assert_eq!(heard_by(4.5, 1.0, &view, &all), vec![1, 4]);
    }

    /// A122: the budget's hearing counts say what the game's ranges did: the steps heard (upright, crouched), and the sounds and
    /// steps the flat ranges would have carried that they refused.
    #[test]
    fn the_hearing_counts_say_what_the_game_ranges_did() {
        let crouch = crate::v026g::drive::key::CROUCH;
        let mover = |p: Place, at: Vec3, keys: u32| PlaceView {
            velocity: [2.5, 0.0],
            keys,
            ..place(p, 1, at, 0.0)
        };
        let sprint = Sound { from: 6, kind: SoundKind::Sprint, at: Vec3::new(0.0, 0.0, -17.5), time: 600, reach_m: None };
        let view = view(
            vec![
                place(0, 0, Vec3::ZERO, 0.0),
                mover(1, Vec3::new(0.5, 0.0, -4.0), crouch),
                mover(2, Vec3::new(0.5, 0.0, -6.0), crouch),
                // 4.2 m across and 4.4 m under: 6.1 m in 3D, past the crouched range 4.5 x 1.25 only off the ground.
                mover(3, Vec3::new(0.0, -4.4, -4.2), crouch),
                mover(4, Vec3::new(0.5, 0.0, -7.0), 0),
                mover(5, Vec3::new(0.5, 0.0, -12.0), 0),
                place(6, 1, Vec3::new(0.0, 0.0, -17.5), 0.0),
            ],
            vec![sprint],
        );
        let tuning = SenseTuning {
            ranges: crate::v026g::bots::tuning::HearingRanges { crouch_step_m: 4.5 },
            ..SenseTuning::default()
        };
        let cheats = CheatTuning { hearing: 1.25, ..CheatTuning::default() };
        let mut rays = RayBudget::new(10);
        let me = place(0, 0, Vec3::ZERO, 0.0);
        sense(
            &LookFrom { me: &me, view: &view, sight: &RayTree::build(&[]), veil: Veil::Clear, tuning: &tuning },
            &cheats,
            &[1, 2, 3, 4, 5, 6],
            &mut rays,
            &mut Rng::new(1),
        );
        assert_eq!(
            rays.heard,
            HeardCounts { steps: 1, steps_crouched: 1, sounds_refused: 1, steps_refused: 1 },
            "the upright mover at 7 m, the crouched at 4 m; the sprint at 17.5 m past its 17 m cull, the crouched below the floor"
        );
    }

    /// H1b: the cheat's 1.25 never takes a sound past its cull (a sprint 17 m, a reload 9 m).
    #[test]
    fn the_hearing_cheat_stops_at_the_cull() {
        let sound = |kind: SoundKind, z: f32| Sound {
            from: 1,
            kind,
            at: Vec3::new(0.0, 0.0, z),
            time: 600,
            reach_m: None,
        };
        let view = |sounds: Vec<Sound>| view(vec![place(0, 0, Vec3::ZERO, 0.0), place(1, 1, Vec3::new(0.0, 0.0, -50.0), 0.0)], sounds);
        let heard = |kind, z| !heard_by(4.5, 1.25, &view(vec![sound(kind, z)]), &[1]).is_empty();
        // A sprint at 16.5 m is heard (17 m cull), one at 17.5 is not.
        assert!(heard(SoundKind::Sprint, 16.5));
        assert!(!heard(SoundKind::Sprint, 17.5));
        // A reload at 8.5 m is heard, at 9.5 m is not (9 m cull).
        assert!(heard(SoundKind::Reload, 8.5));
        assert!(!heard(SoundKind::Reload, 9.5));
    }

    /// H1c: a shot is heard as far as its weapon's reach (the cheat adds
    /// none past it), an unknown weapon's at the fallback.
    #[test]
    fn a_shot_is_heard_as_far_as_its_weapons_reach() {
        let shot = |reach_m: Option<f32>, z: f32| Sound {
            from: 1,
            kind: SoundKind::Shot,
            at: Vec3::new(0.0, 0.0, z),
            time: 600,
            reach_m,
        };
        let heard = |unknown_m: f32, reach_m: Option<f32>, z: f32| {
            let view = view(
                vec![place(0, 0, Vec3::ZERO, 0.0), place(1, 1, Vec3::new(0.0, 0.0, -300.0), 0.0)],
                vec![shot(reach_m, z)],
            );
            let me = place(0, 0, Vec3::ZERO, 0.0);
            let tuning = SenseTuning {
                shots: crate::v026g::bots::tuning::ShotRanges { unknown_m },
                ..SenseTuning::default()
            };
            let cheats = CheatTuning {
                hearing: 1.25,
                ..CheatTuning::default()
            };
            !sense(
                &LookFrom { me: &me, view: &view, sight: &RayTree::build(&[]), veil: Veil::Clear, tuning: &tuning },
                &cheats,
                &[1],
                &mut RayBudget::new(10),
                &mut Rng::new(1),
            )
                .is_empty()
        };
        assert!(heard(150.0, Some(150.0), 140.0));
        assert!(!heard(150.0, Some(150.0), 160.0), "the cheat adds none past the reach");
        assert!(!heard(150.0, Some(55.0), 70.0), "a suppressed weapon");
        assert!(heard(150.0, Some(200.0), 190.0), "a bolt rifle");
        assert!(heard(150.0, None, 140.0), "an unknown weapon at the fallback");
        assert!(!heard(150.0, None, 160.0));
    }

    fn spawner(x: f32, z: f32) -> mapdata::BatterySpawner {
        mapdata::BatterySpawner {
            position: Vec3::new(x, 0.0, z),
            item: Vec3::new(x, 0.3, z),
            layer: String::new(),
        }
    }

    /// A wall 4 m high across x = -5..5 at z = 15 (both faces).
    fn wall() -> RayTree {
        let (a, b, c, d) = (
            Vec3::new(-5.0, 0.0, 15.0),
            Vec3::new(5.0, 0.0, 15.0),
            Vec3::new(5.0, 4.0, 15.0),
            Vec3::new(-5.0, 4.0, 15.0),
        );
        RayTree::from_corners([[a, b, c], [a, c, d], [c, b, a], [d, c, a]])
    }

    /// With the battery cheat off: a battery in view in a clear line
    /// becomes the team's, one behind the wall or behind the bot does not
    /// (within the near distance it does at once); a spawner's spot seen
    /// is checked; a spot believed to hold a battery, seen empty, is
    /// forgotten; and no more rays are cast than allowed.
    #[test]
    fn a_bot_sees_batteries_and_spawners_for_its_team_in_a_clear_line() {
        use crate::v026g::bots::view::BatteryState;
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let mut view = view(vec![me.clone()], vec![]);
        view.mode = Mode::Teams(TeamMode::Batteries);
        view.batteries = vec![
            BatteryState::Free(Vec3::new(3.0, 0.3, 10.0)),
            BatteryState::Free(Vec3::new(0.0, 0.3, 25.0)),
            BatteryState::Free(Vec3::new(0.0, 0.3, -10.0)),
            BatteryState::Free(Vec3::new(1.0, 0.3, -2.0)),
            BatteryState::Carried(None),
        ];
        let spawners = [spawner(-4.0, 12.0), spawner(0.0, 30.0)];
        let mut team = TeamKnowledge::default();
        // Battery 4 was seen lying at (6, 0.3, 8); it is gone from there.
        team.set_battery(
            4,
            Some(KnownBattery {
                at: Vec3::new(6.0, 0.3, 8.0),
                time: 0,
                hud: false,
            }),
        );
        let tuning = SenseTuning::default();
        let mut rays = RayBudget::new(100);
        let sight = wall();
        sense_batteries(
            &LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &tuning },
            &spawners,
            &mut team,
            |_| true,
            &mut rays,
        );
        // Three rays at most: battery 3 is near (no ray), then battery 4's
        // spot, battery 0 and spawner 0 by distance.
        assert_eq!(rays.left, 97);
        assert!(team.battery(3).is_some(), "near, behind it");
        assert!(team.battery(4).is_none(), "seen gone");
        assert_eq!(team.battery(0).map(|k| k.hud), Some(false));
        assert_eq!(team.spawner_seen(0), Some(view.clock));
        // Each change is noted, with the bot, its eye and how it saw.
        let notes = std::mem::take(&mut team.loose.battery_notes);
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert!(
            notes[0]
                .starts_with("battery 3 known at [1.0, 0.3, -2.0] seen (seen by player 0 from ["),
            "{notes:?}"
        );
        assert!(notes[0].ends_with("], near)"), "{notes:?}");
        assert!(
            notes[1].starts_with(
                "battery 4 no longer known at [6.0, 0.3, 8.0] seen (seen empty by player 0 from ["
            ),
            "{notes:?}"
        );
        assert!(notes[1].ends_with(", 0 blocked before it)"), "{notes:?}");
        assert!(
            notes[2].starts_with("battery 0 known at [3.0, 0.3, 10.0] seen (seen by player 0"),
            "{notes:?}"
        );
        // The next think: battery 1 and spawner 1 lie behind the wall,
        // battery 2 behind the bot. The battery is tried at its three
        // heights, the spot at one.
        sense_batteries(
            &LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &tuning },
            &spawners,
            &mut team,
            |i| i == 1,
            &mut rays,
        );
        assert_eq!(rays.left, 93);
        assert!(team.battery(1).is_none() && team.battery(2).is_none());
        assert_eq!(team.spawner_seen(1), None);
        // Without the wall both are seen.
        sense_batteries(
            &LookFrom { me: &me, view: &view, sight: &RayTree::build(&[]), veil: Veil::Clear, tuning: &tuning },
            &spawners,
            &mut team,
            |i| i == 1,
            &mut rays,
        );
        assert!(team.battery(1).is_some() && team.battery(2).is_none());
        assert_eq!(team.spawner_seen(1), Some(view.clock));
    }

    /// A battery whose top a low strip hides (a nook's lip) is still seen
    /// by its middle, as a human sees it; so is a spot believed to hold one
    /// that is empty (forgotten).
    #[test]
    fn a_battery_whose_top_is_hidden_is_seen_by_its_middle() {
        use crate::v026g::bots::view::BatteryState;
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let mut view = view(vec![me.clone()], vec![]);
        view.mode = Mode::Teams(TeamMode::Batteries);
        // On the floor: its position, the box's centre, 0.12 m up.
        let at = Vec3::new(0.0, 0.12, 10.0);
        view.batteries = vec![BatteryState::Free(at)];
        // A strip 0.2-0.4 m high just short of it: the ray to the top
        // (0.25 m over the floor) meets it, the one to the middle (0.12 m) passes under.
        let (a, b, c, d) = (
            Vec3::new(-1.0, 0.2, 9.9),
            Vec3::new(1.0, 0.2, 9.9),
            Vec3::new(1.0, 0.4, 9.9),
            Vec3::new(-1.0, 0.4, 9.9),
        );
        let sight = RayTree::from_corners([[a, b, c], [a, c, d], [c, b, a], [d, c, a]]);
        let eye = me.eye();
        assert!(!crate::v026g::bots::aimpoint::sight_line(
            &sight,
            eye,
            at + Vec3::new(0.0, BATTERY_HEIGHTS[0], 0.0)
        ));
        let mut team = TeamKnowledge::default();
        let mut rays = RayBudget::new(100);
        sense_batteries(
            &LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &SenseTuning::default() },
            &[],
            &mut team,
            |_| true,
            &mut rays,
        );
        assert!(team.battery(0).is_some());
        assert_eq!(rays.left, 98, "the top, then the middle");
        // Taken since: the spot, seen empty by its middle, is forgotten.
        view.batteries = vec![BatteryState::Carried(None)];
        sense_batteries(
            &LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &SenseTuning::default() },
            &[],
            &mut team,
            |_| true,
            &mut rays,
        );
        assert!(team.battery(0).is_none());
        assert_eq!(rays.left, 96);
    }

    /// Audit issue 7 (0x4da3b51d, battery 3): a battery the team knows,
    /// taken and dropped 0.7 m on unseen, is put right where it lies when
    /// it is seen (a take's stand is near it: no ray), so the take aims at
    /// it and not at the empty spot. One that lies where it is known (a few
    /// centimetres of settling) costs no look.
    #[test]
    fn a_known_battery_seen_lying_a_little_off_is_put_right() {
        use crate::v026g::bots::view::BatteryState;
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let mut view = view(vec![me.clone()], vec![]);
        view.mode = Mode::Teams(TeamMode::Batteries);
        let known = Vec3::new(0.0, 0.3, 10.0);
        let mut team = TeamKnowledge::default();
        team.set_battery(
            0,
            Some(KnownBattery {
                at: known,
                time: 0,
                hud: false,
            }),
        );
        // Settled 5 cm: no look, nothing changes.
        view.batteries = vec![BatteryState::Free(known + Vec3::new(0.05, 0.0, 0.0))];
        let mut rays = RayBudget::new(100);
        let sight = RayTree::build(&[]);
        let tuning = SenseTuning::default();
        sense_batteries(
            &LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &tuning },
            &[],
            &mut team,
            |_| true,
            &mut rays,
        );
        assert_eq!(rays.left, 100);
        assert_eq!(team.battery(0).map(|k| k.at), Some(known));
        // Taken and dropped 0.7 m on: seen there, the team's spot follows.
        let moved = Vec3::new(0.7, 0.1, 10.0);
        view.batteries = vec![BatteryState::Free(moved)];
        sense_batteries(
            &LookFrom { me: &me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &tuning },
            &[],
            &mut team,
            |_| true,
            &mut rays,
        );
        assert_eq!(team.battery(0).map(|k| k.at), Some(moved));
        // From a take's stand a metre off it, no ray is needed.
        let mut team = TeamKnowledge::default();
        team.set_battery(
            0,
            Some(KnownBattery {
                at: known,
                time: 0,
                hud: false,
            }),
        );
        let stand = place(0, 0, Vec3::new(0.0, 0.0, 9.0), 0.0);
        let mut none = RayBudget::new(0);
        sense_batteries(
            &LookFrom { me: &stand, view: &view, sight: &sight, veil: Veil::Clear, tuning: &tuning },
            &[],
            &mut team,
            |_| true,
            &mut none,
        );
        assert_eq!(team.battery(0).map(|k| k.at), Some(moved));
    }

    #[test]
    fn a_near_battery_behind_a_wall_or_smoke_is_not_seen() {
        use crate::v026g::bots::smoke::{Cloud, Clouds, MatchMs, Placed, SmokeGrenade};
        use crate::v026g::bots::tuning::SmokeTuning;
        use crate::v026g::bots::view::BatteryState;

        let me = place(0, 0, Vec3::ZERO, 0.0);
        let mut v = view(vec![me.clone()], vec![]);
        v.mode = Mode::Teams(TeamMode::Batteries);
        v.clock = 5_000;
        // 2 m ahead: within `battery_near_m` (3 m).
        v.batteries = vec![BatteryState::Free(Vec3::new(0.0, 0.3, 2.0))];
        let tuning = SenseTuning::default();

        // Solid wall at z = 1.0 blocks all three battery heights.
        let (a, b, c, d) = (
            Vec3::new(-2.0, -1.0, 1.0),
            Vec3::new(2.0, -1.0, 1.0),
            Vec3::new(2.0, 3.0, 1.0),
            Vec3::new(-2.0, 3.0, 1.0),
        );
        let near_wall = RayTree::from_corners([[a, b, c], [a, c, d], [c, b, a], [d, c, a]]);
        let mut team = TeamKnowledge::default();
        let mut rays = RayBudget::new(100);
        sense_batteries(
            &LookFrom { me: &me, view: &v, sight: &near_wall, veil: Veil::Clear, tuning: &tuning },
            &[],
            &mut team,
            |_| true,
            &mut rays,
        );
        assert!(team.battery(0).is_none(), "near battery behind wall must not be seen");
        assert_eq!(rays.left, 100, "near checks are exempt from RayBudget");
        assert_eq!(rays.exempt, BATTERY_HEIGHTS.len() as u32);

        // Smoke cloud between eye and battery hides it without casting rays.
        let open = RayTree::build(&[]);
        v.smoke = Clouds::new(vec![Cloud {
            by: 1,
            side: Side::SECOND,
            placed: Placed::Arc,
            centre: Vec3::new(0.0, 0.0, 1.0),
            thrown: MatchMs(0),
            pours: MatchMs(0),
            shape: SmokeGrenade::RDG_M.cloud,
        }]);
        let smoke_tuning = SmokeTuning::default();
        let veil = v.smoke.veil(v.clock, &smoke_tuning);
        let mut team = TeamKnowledge::default();
        let mut rays = RayBudget::new(100);
        sense_batteries(&LookFrom { me: &me, view: &v, sight: &open, veil, tuning: &tuning }, &[], &mut team, |_| true, &mut rays);
        assert!(team.battery(0).is_none(), "near battery behind smoke must not be seen");
        assert_eq!(rays.left, 100);
        assert_eq!(rays.exempt, 0);

        // Clear unsmoked near battery is seen even with an empty RayBudget.
        let mut team = TeamKnowledge::default();
        let mut empty_budget = RayBudget::new(0);
        sense_batteries(
            &LookFrom { me: &me, view: &v, sight: &open, veil: Veil::Clear, tuning: &tuning },
            &[],
            &mut team,
            |_| true,
            &mut empty_budget,
        );
        assert!(team.battery(0).is_some(), "clear near battery is seen");
        assert_eq!((empty_budget.left, empty_budget.exempt), (0, 1));
    }

    #[test]
    fn a_near_look_spot_behind_a_wall_or_smoke_is_not_erased() {
        use crate::v026g::bots::know::LookSpot;
        use crate::v026g::bots::smoke::{Cloud, Clouds, MatchMs, Placed, SmokeGrenade};
        use crate::v026g::bots::tuning::SmokeTuning;

        let me = place(0, 0, Vec3::ZERO, 0.0);
        let mut v = view(vec![me.clone()], vec![]);
        v.mode = Mode::Teams(TeamMode::Batteries);
        v.clock = 5_000;
        let tuning = SenseTuning::default();
        let spot = LookSpot {
            battery: 0,
            at: Vec3::new(0.0, 0.3, 2.0),
            time: 4_000,
            until: 20_000,
            theft: false,
        };

        // Solid wall at z = 1.0 blocks all three battery heights: LookSpot must stay.
        let (a, b, c, d) = (
            Vec3::new(-2.0, -1.0, 1.0),
            Vec3::new(2.0, -1.0, 1.0),
            Vec3::new(2.0, 3.0, 1.0),
            Vec3::new(-2.0, 3.0, 1.0),
        );
        let near_wall = RayTree::from_corners([[a, b, c], [a, c, d], [c, b, a], [d, c, a]]);
        let mut team = TeamKnowledge::default();
        team.add_look(spot);
        let mut rays = RayBudget::new(100);
        sense_batteries(
            &LookFrom { me: &me, view: &v, sight: &near_wall, veil: Veil::Clear, tuning: &tuning },
            &[],
            &mut team,
            |_| false,
            &mut rays,
        );
        assert_eq!(team.loose.looks.len(), 1, "near look spot behind wall must not be erased");
        assert_eq!(rays.left, 100, "near look-spot checks are exempt from RayBudget");
        assert_eq!(rays.exempt, BATTERY_HEIGHTS.len() as u32);

        // Smoke cloud between eye and spot hides it without casting rays: LookSpot must stay.
        let open = RayTree::build(&[]);
        v.smoke = Clouds::new(vec![Cloud {
            by: 1,
            side: Side::SECOND,
            placed: Placed::Arc,
            centre: Vec3::new(0.0, 0.0, 1.0),
            thrown: MatchMs(0),
            pours: MatchMs(0),
            shape: SmokeGrenade::RDG_M.cloud,
        }]);
        let smoke_tuning = SmokeTuning::default();
        let veil = v.smoke.veil(v.clock, &smoke_tuning);
        let mut team = TeamKnowledge::default();
        team.add_look(spot);
        let mut rays = RayBudget::new(100);
        sense_batteries(&LookFrom { me: &me, view: &v, sight: &open, veil, tuning: &tuning }, &[], &mut team, |_| false, &mut rays);
        assert_eq!(team.loose.looks.len(), 1, "near look spot behind smoke must not be erased");
        assert_eq!(rays.left, 100);
        assert_eq!(rays.exempt, 0);

        // Clear unsmoked LOS within battery_near_m erases the LookSpot even with an empty RayBudget.
        let mut team = TeamKnowledge::default();
        team.add_look(spot);
        let mut empty_budget = RayBudget::new(0);
        sense_batteries(
            &LookFrom { me: &me, view: &v, sight: &open, veil: Veil::Clear, tuning: &tuning },
            &[],
            &mut team,
            |_| false,
            &mut empty_budget,
        );
        assert!(team.loose.looks.is_empty(), "clear near look spot must be erased");
        assert_eq!((empty_budget.left, empty_budget.exempt), (0, 1));
    }

    #[test]
    fn noticing_takes_longer_far_away_and_less_for_a_busy_enemy() {
        let tuning = SenseTuning::default();
        assert_eq!(notice_ms(&tuning, 0.0, false, 1.0), 200);
        assert_eq!(notice_ms(&tuning, 100.0, false, 1.0), 500);
        assert!(notice_ms(&tuning, 30.0, true, 1.0) < notice_ms(&tuning, 30.0, false, 1.0));
        assert!(in_view(Vec3::ZERO, 0.0, Vec3::new(1.0, 0.0, 5.0), 90.0));
        assert!(!in_view(Vec3::ZERO, 0.0, Vec3::new(0.0, 0.0, -5.0), 90.0));
    }

    fn refreshed() -> SenseTuning {
        SenseTuning::default()
    }

    fn enemy_ahead(z: f32) -> PlaceView {
        place(1, 1, Vec3::new(0.0, 0.0, z), 0.0)
    }

    /// One look at a live sight: seen in the open, and the ways it fails,
    /// each told apart: range, view, a wall, death, another life.
    #[test]
    fn a_look_tells_seen_from_each_way_it_fails() {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let tuning = SenseTuning::default();
        let open = RayTree::build(&[]);
        let looked = |me: &PlaceView, enemy: &PlaceView, since: u32, sight: &RayTree| {
            let mut rays = RayBudget::new(LOOK_RAYS);
            let outcome = look(me, enemy, since, sight, &tuning, &mut rays);
            assert_eq!(rays.starved(), 0, "a look has its own allowance");
            outcome
        };
        assert_eq!(looked(&me, &enemy_ahead(30.0), 100, &open), LookOutcome::Seen);
        assert_eq!(
            looked(&me, &enemy_ahead(200.0), 100, &open),
            LookOutcome::Failed(Miss::Range)
        );
        // He is behind the bot's view; turning back finds him.
        let behind = enemy_ahead(-30.0);
        assert_eq!(looked(&me, &behind, 100, &open), LookOutcome::Failed(Miss::Cone));
        let turned = place(0, 0, Vec3::ZERO, std::f32::consts::PI);
        assert_eq!(looked(&turned, &behind, 100, &open), LookOutcome::Seen);
        assert_eq!(
            looked(&me, &enemy_ahead(30.0), 100, &wall()),
            LookOutcome::Failed(Miss::Blocked)
        );
        let dead = PlaceView {
            alive: false,
            ..enemy_ahead(30.0)
        };
        assert_eq!(looked(&me, &dead, 100, &open), LookOutcome::Failed(Miss::Dead));
        // Another life than the one seen: spawned after the sight began.
        let respawned = PlaceView {
            spawned: 500,
            ..enemy_ahead(30.0)
        };
        assert_eq!(looked(&me, &respawned, 400, &open), LookOutcome::Failed(Miss::Dead));
        assert_eq!(looked(&me, &respawned, 600, &open), LookOutcome::Seen);
    }

    /// A smoke cloud between hides him from a think's look and a new enemy's sight, both refresh paths, with
    /// no ray cast for a part it hides; one off to the side, or the switch off, leaves the sight as it was.
    #[test]
    fn a_cloud_between_hides_an_enemy_and_one_aside_does_not() {
        use crate::v026g::bots::smoke::{Cloud, Clouds, MatchMs, SmokeGrenade};
        use crate::v026g::bots::tuning::SmokeTuning;
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let enemy = enemy_ahead(30.0);
        let cloud = |x: f32| Cloud {
            by: 1,
            side: Side::SECOND,
            placed: crate::v026g::bots::smoke::Placed::Arc,
            centre: Vec3::new(x, 0.0, 15.0),
            thrown: MatchMs(0),
            pours: MatchMs(0),
            shape: SmokeGrenade::RDG_M.cloud,
        };
        let mut view = view(vec![me.clone(), enemy], vec![]);
        view.clock = 5_000;
        let open = RayTree::build(&[]);
        let looks = |view: &MatchView, smoke: &SmokeTuning, tuning: &SenseTuning| {
            let veil = view.smoke.veil(view.clock, smoke);
            let mut rays = RayBudget::new(10);
            let (percepts, looks) = sense_looks_through(
                &LookFrom { me: &me, view, sight: &open, veil, tuning },
                &off().cheats,
                &[1],
                &mut rays,
                &mut Rng::new(1),
            );
            let seen = percepts.iter().any(|p| p.who == 1 && p.source == Source::Seen);
            (seen, looks.first().map(|l| l.1))
        };
        let on = SmokeTuning::default();
        let tuning = refreshed();
        assert!(looks(&view, &on, &tuning).0, "no cloud: seen");
        view.smoke = Clouds::new(vec![cloud(0.0)]);
        let (seen, look) = looks(&view, &on, &tuning);
        assert!(!seen);
        assert_eq!(look, Some(LookOutcome::Failed(Miss::Smoke)));
        view.smoke = Clouds::new(vec![cloud(12.0)]);
        assert!(looks(&view, &on, &tuning).0, "a cloud 12 m aside: seen");
        view.smoke = Clouds::default();
    }

    /// The range falls evenly from straight ahead to either edge of the view, and at arm's length no yaw matters.
    #[test]
    fn a_bot_sees_less_far_the_farther_off_its_view_a_man_stands() {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let at = |tuning: &SenseTuning, off_deg: f32, distance: f32| {
            let [x, z] = forward(off_deg.to_radians());
            gate(&me, &place(1, 1, Vec3::new(x * distance, 0.0, z * distance), 0.0), 0, tuning)
        };
        let shrinking = SenseTuning { view_deg: 110.0, sight_m: 70.0, edge_m: 15.0, ..SenseTuning::default() };
        for (off_deg, range_m) in [(0.0, 70.0), (30.0, 40.0), (-30.0, 40.0), (50.0, 20.0)] {
            assert_eq!(at(&shrinking, off_deg, range_m - 0.1), Ok(()), "{off_deg} degrees off");
            assert_eq!(at(&shrinking, off_deg, range_m + 0.1), Err(Miss::Range), "{off_deg} degrees off");
        }
        assert_eq!(at(&shrinking, 56.0, 10.0), Err(Miss::Cone));
        assert_eq!(at(&shrinking, 180.0, 1.9), Ok(()));
        for off_deg in [0.0, 30.0, 44.9] {
            assert_eq!(at(&SenseTuning::default(), off_deg, 149.9), Ok(()), "{off_deg} degrees off");
        }
    }

    /// His legs under a gate give a man away to a bot that goes by any part of him, not to one that goes by his chest and head, which
    /// looks twice and no more. A wall that hides only his legs hides him from neither.
    #[test]
    fn legs_alone_show_a_man_only_where_every_part_counts() {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let view = view(vec![me.clone(), enemy_ahead(10.0)], vec![]);
        // Across the line 8 m before the bot, from `low` to `high`.
        let board = |low: f32, high: f32| {
            let corner = |x: f32, y: f32| Vec3::new(x, y, 8.0);
            let (a, b, c, d) = (corner(-5.0, low), corner(5.0, low), corner(5.0, high), corner(-5.0, high));
            RayTree::from_corners([[a, b, c], [a, c, d]])
        };
        let looked = |parts: Parts, sight: &RayTree| {
            let tuning = SenseTuning { parts, ..SenseTuning::default() };
            let from = LookFrom { me: &me, view: &view, sight, veil: Veil::Clear, tuning: &tuning };
            let mut rays = RayBudget::new(0);
            let seen = !sense(&from, &CheatTuning::default(), &[1], &mut rays, &mut Rng::new(1)).is_empty();
            (seen, rays.exempt)
        };
        let (gate, low_wall) = (board(0.65, 3.0), board(0.0, 1.15));
        assert_eq!(looked(Parts::All, &gate), (true, 7));
        assert_eq!(looked(Parts::ChestAndHead, &gate), (false, 2));
        assert_eq!(looked(Parts::All, &low_wall), (true, 1));
        assert_eq!(looked(Parts::ChestAndHead, &low_wall), (true, 1));
    }

    /// How far the default tuning's bot hears each sound, the hearing cheat and the game's culls in it.
    #[test]
    fn each_sound_carries_as_far_as_the_table_says() {
        let hearing = Hearing::of(&SenseTuning::default(), &CheatTuning::default());
        let him = enemy_ahead(5.0);
        let carries = |kind: SoundKind, reach_m: Option<f32>| {
            let sound = Sound { from: 1, kind, at: him.feet, time: 0, reach_m };
            hearing.sound(&sound, &him).to_m
        };
        for (kind, to_m) in [
            (SoundKind::Sprint, 17.0),
            (SoundKind::Jump, 17.0),
            (SoundKind::Reload, 9.0),
            (SoundKind::Switch, 9.0),
            (SoundKind::PinPull, 9.0),
            (SoundKind::Use, 10.0),
            (SoundKind::Trap, 10.0),
        ] {
            assert_eq!(carries(kind, None), to_m, "{kind:?}");
        }
        assert_eq!((carries(SoundKind::Shot, Some(80.0)), carries(SoundKind::Shot, None)), (80.0, 150.0));
        let crouched = PlaceView { keys: crate::v026g::drive::key::CROUCH, ..him.clone() };
        assert_eq!([&him, &crouched].map(|him| hearing.steps(him).map(|steps| steps.to_m)), [Some(10.0), Some(5.625)]);
    }

    /// A look is the sight's test and nothing else: the same rays as a
    /// think's for a new enemy, at most `LOOK_RAYS` of them, none drawn at
    /// random (it takes no random stream), and a starved one is untested,
    /// not a negative.
    #[test]
    fn a_look_casts_at_most_seven_rays_and_a_starved_one_is_untested() {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let enemy = enemy_ahead(30.0);
        let tuning = SenseTuning::default();
        let rays_for = |sight: &RayTree, left: u32| {
            let before = crate::v026g::bots::aimpoint::rays_cast();
            let mut rays = RayBudget::new(left);
            let outcome = look(&me, &enemy, 100, sight, &tuning, &mut rays);
            (outcome, crate::v026g::bots::aimpoint::rays_cast() - before, rays)
        };
        // In the open the chest shows at the first ray.
        let (outcome, cast, _) = rays_for(&RayTree::build(&[]), LOOK_RAYS);
        assert_eq!((outcome, cast), (LookOutcome::Seen, 1));
        // Behind a wall every part is tried, and the allowance is exact.
        let (outcome, cast, rays) = rays_for(&wall(), LOOK_RAYS);
        assert_eq!((outcome, cast), (LookOutcome::Failed(Miss::Blocked), 7));
        assert_eq!((rays.left, rays.starved()), (0, 0));
        // Three rays only: three parts tried, the rest refused and counted.
        let (outcome, cast, rays) = rays_for(&wall(), 3);
        assert_eq!((outcome, cast), (LookOutcome::Untested, 3));
        assert_eq!(rays.starved(), 4);
        assert_eq!(rays.starved_by_place[0], 4);
        // No ray at all: untested too, with a clear line as well.
        assert_eq!(rays_for(&RayTree::build(&[]), 0).0, LookOutcome::Untested);
    }

    #[test]
    fn the_fair_share_splits_what_is_left_among_the_thinks_still_due() {
        let most = think_most(3);
        assert_eq!(most, 9);
        // Nothing binds: no limit (a poll that does not bind is decided as
        // it was).
        assert_eq!(fair_share(400, 4, most), None);
        assert_eq!(fair_share(36, 4, most), None, "exactly enough");
        assert_eq!(fair_share(400, 0, most), None, "no think due: no limit");
        // 7 thinks of 9 want 63 of 30: 4 each.
        assert_eq!(fair_share(30, 7, most), Some(4));
        // The last think of the poll has all that is left.
        assert_eq!(fair_share(5, 1, most), Some(5));
        // Nearly empty: the floor of a battery look is still what it has,
        // as far as there is any.
        assert_eq!(fair_share(5, 4, most), Some(3));
        assert_eq!(fair_share(2, 4, most), Some(2));
    }

    /// The batteries of a match in the open for every bot, behind a wall
    /// (each look at them costs its three rays, three looks a think): the
    /// rays one poll gives each due think, in bot index order, with and
    /// without the fair share. Returns (rays taken by each due think, the
    /// budget after).
    fn stalled_poll(due: &[Place], budget: u32, fair: bool) -> (Vec<u32>, RayBudget) {
        use crate::v026g::bots::view::BatteryState;
        let places: Vec<PlaceView> = (0..20)
            .map(|p| place(p, u8::from(p >= 10), Vec3::new(p as f32 * 0.2, 0.0, 0.0), 0.0))
            .collect();
        let mut view = view(places.clone(), vec![]);
        view.mode = Mode::Teams(TeamMode::Batteries);
        view.batteries = [-3.0, 0.0, 3.0]
            .iter()
            .map(|&x| BatteryState::Free(Vec3::new(x, 0.3, 20.0)))
            .collect();
        let sight = wall();
        let tuning = SenseTuning::default();
        let mut team = TeamKnowledge::default();
        let mut rays = RayBudget::new(budget);
        let mut used = Vec::new();
        for (k, &p) in due.iter().enumerate() {
            let before = rays.left;
            let thinks_left = (due.len() - k) as u32;
            rays.allow(fair.then(|| fair_share(rays.left, thinks_left, think_most(3))).flatten());
            let (me, spawners) = (&places[p], &[]);
            sense_batteries(
                &LookFrom { me, view: &view, sight: &sight, veil: Veil::Clear, tuning: &tuning },
                spawners,
                &mut team,
                |_| false,
                &mut rays,
            );
            rays.allow(None);
            used.push(before - rays.left);
        }
        (used, rays)
    }

    /// A poll 100 to 230 ms late has 6 or 7 thinks due at once: with the
    /// budget in bot index order the last ones get nothing, every poll and
    /// always one team; with the fair share each gets its part, the teams
    /// alike.
    #[test]
    fn a_stalled_poll_shares_its_rays_fairly_across_the_bot_index_and_the_teams() {
        // Three of team 0 and four of team 1 due, 30 rays for 63 wanted.
        let due = [2, 4, 7, 11, 13, 16, 18];
        let (used, rays) = stalled_poll(&due, 30, false);
        assert_eq!(used, [9, 9, 9, 3, 0, 0, 0]);
        // The fixture's places 0-9 are team 0's, 10-19 team 1's.
        let by_team = |rays: &RayBudget| [0..10, 10..20].map(|of_team| rays.starved_by_place[of_team].iter().sum::<u32>());
        assert_eq!(by_team(&rays), [0, 4], "one team starves, always");

        let (used, rays) = stalled_poll(&due, 30, true);
        assert!(used.iter().all(|&n| (BATTERY_FLOOR_RAYS..=5).contains(&n)), "{used:?}");
        assert_eq!(used.iter().sum::<u32>(), 30);
        // Every think was refused something it wanted, the teams alike.
        assert_eq!(by_team(&rays), [3, 4]);
        let places: Vec<usize> = (0..STARVED_PLACES)
            .filter(|&p| rays.starved_by_place[p] > 0)
            .collect();
        assert_eq!(places, due);
    }

    /// A poll that does not bind is decided as it was: the same rays, the
    /// same looks, with the fair share and without.
    #[test]
    fn a_poll_that_does_not_bind_is_decided_as_it_was() {
        let due = [3, 12, 15];
        assert_eq!(fair_share(400, 3, think_most(3)), None);
        let (plain, left_plain) = stalled_poll(&due, 400, false);
        let (fair, left_fair) = stalled_poll(&due, 400, true);
        assert_eq!(plain, fair);
        assert_eq!(plain, [9, 9, 9]);
        assert_eq!((left_plain.left, left_plain.starved()), (left_fair.left, 0));
        assert_eq!(left_fair.starved(), 0);
    }

    /// The enemies in view are tested outside the budget, whole (the ones
    /// the budget starved are the live sights lost to a stalled poll): ten
    /// of them behind a wall cost seven rays each, counted apart, and the
    /// budget is not touched, nor is anyone starved, with 400 rays or none.
    #[test]
    fn the_enemies_in_view_are_tested_outside_the_budget_even_when_it_binds() {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let mut places = vec![me.clone()];
        places.extend((1..=10).map(|p| {
            place(p, 1, Vec3::new(p as f32 * 0.5 - 3.0, 0.0, 30.0), 0.0)
        }));
        let view = view(places, vec![]);
        let order: Vec<Place> = (1..=10).collect();
        for left in [400, 0] {
            let mut rays = RayBudget::new(left);
            rays.allow(Some(0));
            let (percepts, looks) = sense_looks_through(
                &LookFrom { me: &me, view: &view, sight: &wall(), veil: Veil::Clear, tuning: &refreshed() },
                &CheatTuning::default(),
                &order,
                &mut rays,
                &mut Rng::new(1),
            );
            assert!(percepts.is_empty());
            assert_eq!(looks.len(), 10);
            assert!(looks.iter().all(|l| l.1 == LookOutcome::Failed(Miss::Blocked)), "{looks:?}");
            assert_eq!((rays.left, rays.starved(), rays.exempt), (left, 0, 70));
        }
        // ... and the same in the open: a ray each.
        let mut rays = RayBudget::new(0);
        let (percepts, _) = sense_looks_through(
            &LookFrom { me: &me, view: &view, sight: &RayTree::build(&[]), veil: Veil::Clear, tuning: &refreshed() },
            &CheatTuning::default(),
            &order,
            &mut rays,
            &mut Rng::new(1),
        );
        assert_eq!(percepts.len(), 10);
        assert_eq!((rays.starved(), rays.exempt), (0, 10));
    }

    /// The enemies to look at: the live sights first, then the longest
    /// unchecked, ties in the order given. (Every enemy in view is tested
    /// whole, so the order is only that of the percepts.)
    #[test]
    fn the_longest_unchecked_go_first_and_the_live_sights_before_them() {
        let tested = |who: Place| [0, 900, 500, 0, 700][who];
        assert_eq!(look_order(&[1, 2, 3, 4], |_| false, tested), vec![3, 2, 4, 1]);
        // A live sight is a re-test, before a search for a new enemy.
        assert_eq!(look_order(&[1, 2, 3, 4], |who| who == 1, tested), vec![1, 3, 2, 4]);
        assert_eq!(look_order(&[3, 1], |_| false, |_| 0), vec![3, 1], "ties as given");
    }

    /// What each enemy looked at came to, with the percepts: seen, out of
    /// range, behind the bot, dead, blocked; an enemy of its own team is
    /// not looked at.
    #[test]
    fn a_think_knows_what_each_enemy_it_looked_at_came_to() {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let dead = PlaceView {
            alive: false,
            ..place(3, 1, Vec3::new(0.0, 0.0, 10.0), 0.0)
        };
        let places = vec![
            me.clone(),
            enemy_ahead(20.0),
            place(2, 1, Vec3::new(0.0, 0.0, 300.0), 0.0),
            dead,
            place(4, 1, Vec3::new(0.0, 0.0, -20.0), 0.0),
            place(5, 0, Vec3::new(0.0, 0.0, 15.0), 0.0),
        ];
        let view = view(places, vec![]);
        let look = |sight: &RayTree, left: u32| {
            sense_looks_through(
                &LookFrom { me: &me, view: &view, sight, veil: Veil::Clear, tuning: &refreshed() },
                &CheatTuning::default(),
                &[1, 2, 3, 4, 5],
                &mut RayBudget::new(left),
                &mut Rng::new(1),
            )
        };
        let (percepts, looks) = look(&RayTree::build(&[]), 400);
        assert_eq!(percepts.iter().map(|p| p.who).collect::<Vec<_>>(), vec![1]);
        assert_eq!(
            looks,
            vec![
                (1, LookOutcome::Seen),
                (2, LookOutcome::Failed(Miss::Range)),
                (3, LookOutcome::Failed(Miss::Dead)),
                (4, LookOutcome::Failed(Miss::Cone)),
            ]
        );
        let (percepts, looks) = look(&wall(), 400);
        assert!(percepts.is_empty());
        assert_eq!(looks[0], (1, LookOutcome::Failed(Miss::Blocked)));
        // With no rays in the poll the enemy in view is tested all the same.
        let (_, looks) = look(&wall(), 0);
        assert_eq!(looks[0], (1, LookOutcome::Failed(Miss::Blocked)));
    }

    #[test]
    fn switch_and_pin_pull_sounds_are_capped_at_reload_cull_range() {
        assert_eq!(sound_range(SoundKind::Switch, 50.0, 2.0), RELOAD_CULL_M);
        assert_eq!(sound_range(SoundKind::PinPull, 50.0, 2.0), RELOAD_CULL_M);
        assert_eq!(RELOAD_CULL_M, 9.0);

        // PinPull behind `me` is heard at 8.5 m and strictly silent past 9.0 m (even with huge cheat/tuning).
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let tuning = SenseTuning { reload_m: 30.0, ..SenseTuning::default() };
        let cheats = CheatTuning { hearing: 2.0, ..CheatTuning::default() };
        let empty = RayTree::build(&[]);
        for (dist, expect) in [(8.5_f32, true), (9.5_f32, false)] {
            let enemy = place(1, 1, Vec3::new(0.0, 0.0, -dist), 0.0);
            let sound = Sound { from: 1, kind: SoundKind::PinPull, at: enemy.feet, time: 100, reach_m: Some(30.0) };
            let v = view(vec![me.clone(), enemy], vec![sound]);
            let heard = !sense(
                &LookFrom { me: &me, view: &v, sight: &empty, veil: Veil::Clear, tuning: &tuning },
                &cheats,
                &[1],
                &mut RayBudget::new(100),
                &mut Rng::new(1),
            ).is_empty();
            assert_eq!(heard, expect, "dist={dist}");
        }
    }

    #[test]
    fn quiet_steps_shrinks_sprint_jump_and_footsteps_but_not_trap_or_shot() {
        // Place enemy behind `me` (yaw = 0 faces +z, enemy at -z) so sight never triggers.
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let tuning = SenseTuning {
            ranges: crate::v026g::bots::tuning::HearingRanges { crouch_step_m: 10.0 },
            step_m: 17.0,
            sprint_m: 17.0,
            shot_m: 20.0,
            ..SenseTuning::default()
        };
        let cheats = CheatTuning { hearing: 1.0, ..CheatTuning::default() };
        let empty = RayTree::build(&[]);

        let heard_sound = |kind: SoundKind, dist: f32, quiet_steps: f32| {
            let enemy = PlaceView {
                quiet_steps,
                ..place(1, 1, Vec3::new(0.0, 0.0, -dist), 0.0)
            };
            let sound = Sound {
                from: 1,
                kind,
                at: enemy.feet,
                time: 100,
                reach_m: Some(20.0),
            };
            let v = view(vec![me.clone(), enemy], vec![sound]);
            !sense(
                &LookFrom { me: &me, view: &v, sight: &empty, veil: Veil::Clear, tuning: &tuning },
                &cheats,
                &[1],
                &mut RayBudget::new(100),
                &mut Rng::new(1),
            ).is_empty()
        };

        // 17 m * (1 - 0.15) = 14.45 m: at 15.0 m a quiet-steps enemy's sprint/jump is unheard, while q=0 is heard.
        assert!(heard_sound(SoundKind::Sprint, 15.0, 0.0));
        assert!(!heard_sound(SoundKind::Sprint, 15.0, 0.15));
        assert!(heard_sound(SoundKind::Sprint, 14.0, 0.15));
        assert!(heard_sound(SoundKind::Jump, 15.0, 0.0));
        assert!(!heard_sound(SoundKind::Jump, 15.0, 0.15));
        // Trap and Shot are unaffected by quiet_steps.
        assert!(heard_sound(SoundKind::Trap, 15.0, 0.15));
        assert!(heard_sound(SoundKind::Shot, 18.0, 0.15));

        // Continuous walking and crouched footsteps scale by (1 - 0.15) too.
        let heard_step = |dist: f32, crouched: bool, quiet_steps: f32| {
            let enemy = PlaceView {
                velocity: [2.0, 0.0],
                keys: if crouched { crate::v026g::drive::key::CROUCH } else { 0 },
                quiet_steps,
                ..place(1, 1, Vec3::new(0.0, 0.0, -dist), 0.0)
            };
            let v = view(vec![me.clone(), enemy], vec![]);
            !sense(
                &LookFrom { me: &me, view: &v, sight: &empty, veil: Veil::Clear, tuning: &tuning },
                &cheats,
                &[1],
                &mut RayBudget::new(100),
                &mut Rng::new(1),
            ).is_empty()
        };
        // Upright step_m = 17 m -> 14.45 m.
        assert!(heard_step(15.0, false, 0.0));
        assert!(!heard_step(15.0, false, 0.15));
        assert!(heard_step(14.0, false, 0.15));
        // Crouched crouch_step_m = 10 m -> 8.5 m.
        assert!(heard_step(9.0, true, 0.0));
        assert!(!heard_step(9.0, true, 0.15));
        assert!(heard_step(8.0, true, 0.15));
    }

    #[test]
    fn point_blank_colliding_enemy_in_smoke_is_seen_despite_dead_reckoning_drift_unless_walled() {
        use crate::v026g::bots::smoke::{Clouds, Forming, MatchMs, SmokeGrenade, SmokeThrow};
        use crate::v026g::bots::tuning::SmokeTuning;

        let smoke_tuning = SmokeTuning::default();
        let c = SmokeThrow {
            by: 0,
            side: Side::FIRST,
            press: MatchMs(1_000),
            keys: 0,
            release: None,
            grenade: SmokeGrenade::RDG_M,
        }
        .cloud_at(Vec3::ZERO, |_| None);
        let full = c.pours.0 + Forming::of(&smoke_tuning).ms(&c.shape) + 200;
        let clouds = Clouds::new(vec![c]);
        let veil = clouds.veil(full, &smoke_tuning);
        let tuning = SenseTuning::default();
        let cheats = CheatTuning::default();
        let empty = RayTree::build(&[]);

        // Authoritative world-fix positions: 0.78 m apart inside smoke, colliding chest-to-chest.
        // Dead-reckoned feet drifted past each other to 3.8 m apart (and swapped sides!).
        let me = PlaceView {
            feet: Vec3::new(0.0, 0.0, 2.2),
            fix_feet: Some(Vec3::new(0.0, 0.0, 0.0)),
            colliding_with_player: true,
            seen_at: full - 400,
            velocity: [0.0, 3.0],
            ..place(0, 0, Vec3::new(0.0, 0.0, 2.2), 0.0)
        };
        let enemy = PlaceView {
            feet: Vec3::new(0.0, 0.0, -1.6),
            fix_feet: Some(Vec3::new(0.0, 0.0, 0.78)),
            colliding_with_player: true,
            seen_at: full - 400,
            velocity: [0.0, -3.0],
            ..place(1, 1, Vec3::new(0.0, 0.0, -1.6), std::f32::consts::PI)
        };
        let mut v = view(vec![me.clone(), enemy.clone()], vec![]);
        v.clock = full;

        // Open world in smoke: close-fix fallback recovers sight and reports authoritative fix_feet.
        let (percepts, looks) = sense_looks_through(
            &LookFrom { me: &me, view: &v, sight: &empty, veil, tuning: &tuning },
            &cheats,
            &[1],
            &mut RayBudget::new(100),
            &mut Rng::new(1),
        );
        let seen = percepts
            .iter()
            .find(|p| p.source == Source::Seen)
            .unwrap_or_else(|| panic!("colliding enemy 0.78 m away in smoke must be seen: {looks:?} {percepts:?}"));
        assert!((seen.at - Vec3::new(0.0, 0.0, 0.78)).length() < 1e-3);

        // Solid wall at z = 0.4 between their authoritative fix_feet: still blocked (no wallhack).
        let wall_between = RayTree::from_corners(vec![
            [Vec3::new(-5.0, 0.0, 0.4), Vec3::new(5.0, 0.0, 0.4), Vec3::new(5.0, 4.0, 0.4)],
            [Vec3::new(-5.0, 0.0, 0.4), Vec3::new(5.0, 4.0, 0.4), Vec3::new(-5.0, 4.0, 0.4)],
        ]);
        let (walled, walled_looks) = sense_looks_through(
            &LookFrom { me: &me, view: &v, sight: &wall_between, veil, tuning: &tuning },
            &cheats,
            &[1],
            &mut RayBudget::new(100),
            &mut Rng::new(1),
        );
        assert!(
            !walled.iter().any(|p| p.source == Source::Seen),
            "wall between fix_feet must still block sight: {walled_looks:?}"
        );

        // Not colliding and genuinely moving away from each other: no false fallback sight.
        let me_apart = PlaceView {
            feet: Vec3::new(0.0, 0.0, -1.6),
            fix_feet: Some(Vec3::new(0.0, 0.0, 0.0)),
            colliding_with_player: false,
            velocity: [0.0, -3.0],
            ..me.clone()
        };
        let enemy_apart = PlaceView {
            feet: Vec3::new(0.0, 0.0, 2.4),
            fix_feet: Some(Vec3::new(0.0, 0.0, 0.78)),
            colliding_with_player: false,
            velocity: [0.0, 3.0],
            ..enemy.clone()
        };
        let mut v_apart = view(vec![me_apart.clone(), enemy_apart], vec![]);
        v_apart.clock = full;
        let (apart, apart_looks) = sense_looks_through(
            &LookFrom { me: &me_apart, view: &v_apart, sight: &empty, veil, tuning: &tuning },
            &cheats,
            &[1],
            &mut RayBudget::new(100),
            &mut Rng::new(1),
        );
        assert!(
            !apart.iter().any(|p| p.source == Source::Seen),
            "players genuinely running apart in smoke must stay hidden: {apart_looks:?}"
        );
    }
}
