//! The stand-in game: the body and the match around it (`Game`), as the module doc of
//! `tests/mod.rs` describes. A change here moves what the bots meet, so every result of the
//! bench with it: a model change is one visible edit of this file, and one of the switches
//! below when it should not move everyone's numbers.
//!
//! The game-model switches (the environment, read by [`bench_settings`]; `settings.rs` is the
//! list with what each does) and what each is when unset:
//!
//! | switch | when unset |
//! |---|---|
//! | `SRP_BENCH_USE_LINE` | off: a use needs no clear line |
//! | `SRP_BENCH_TAKE_M` | [`BATTERY_M`], 0.2 m |
//! | `SRP_BENCH_UNTAKEABLE` | 0 |
//! | `SRP_BENCH_CAMP` | no camping carrier |
//! | `SRP_BENCH_NUDGE` | no nudged battery |
//! | `SRP_BENCH_SPREAD` | off: no shot spread |
//! | `SRP_BENCH_SPRINT_GATE` | off: a shot and the aim-in right after a sprint |
//! | `SRP_BENCH_JUMP_GATE` | off: a shot and the aim-in in a jump |
//! | `SRP_BENCH_HIT_MODEL` ([`standin_hitbox`](super::standin_hitbox)) | off: the old 0.45 m disc about the chest, the centre ray, no scatter; `on`: a shot is a ray against the 19 hit shapes, a shotgun's ten pellets rays, and a bot's line starts off its eye by its own-position error at its world's age (the drift lab's rows; the stand-in human's and the camper's start at their eye) |
//! | `SRP_BENCH_BATTERIES` | one battery at every spawner |
//! | `SRP_BENCH_START` | 0,0: every battery lying |
//! | `SRP_BENCH_ZONE_DAMAGE` | off: zones do not hurt the bodies |
//! | `SRP_BENCH_ZONE_INTENSITY` | on: a zone's hit is the client's rule (its hit curve at the body's place in it, the interval included); `0`: the full hit wherever a body stands in it |
//! | `SRP_BENCH_PUT_MS` | [`PUT_MS`], 600 ms |
//! | `SRP_BENCH_DRAW_TIME` | `weapon` (live): its `show_time`; `off`: [`DRAW_MS`], 800 ms for every weapon |
//! | `SRP_BENCH_BODY_BLOCK_M` | `0.76` (live): enemy bodies block (friends never); `off`: bodies pass through each other |
//! | `SRP_BENCH_JUMP_AHEAD_M` ([`standin_jump`](super::standin_jump)) | `STANDING_JUMP.ahead_m` |
//! | `SRP_BENCH_STAND_IN` | the honest jump (the client's clips); `old`: the lift up any floor |
//! | `SRP_BENCH_STAGGER_MODEL` ([`standin_stagger`](super::standin_stagger)) | on: a hit slows by the weapon's `stopping_power`; `off`: 0.75 for 0.5 s |
//! | `SRP_BENCH_HEAL_MODEL` ([`standin_heal`](super::standin_heal)) | on: the drugs and their stock; `off`: none |
//! | `SRP_BENCH_TRAPS_MODEL` ([`standin_traps`](super::standin_traps)) | on: the bear traps; `off`: none |
//! | `SRP_BENCH_STAND_IN_LEGS` | on: a body walks at the client's legs term of its speed factor ([`stand_in_legs`]); `off`: legs never slow it |
//!
//! The model's constants stay here: `RESPAWN_BATTERIES_MS`, `RESPAWN_TDM_MS`,
//! `DRAW_MS`, `PUT_MS`, `STAND_IN_LEG_*`, `STAND_IN_STAGGER*`.

use super::*;
use mapdata::{DamageShare, FaceArmor, Load};
use super::super::pitch::Pitch;

/// How the stand-in's body pitch unit maps to elevation: unit tests default to radians, bench runs to the client's unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PitchScale {
    Radian,
    Client,
}

/// [A313] Whether a stand-in body walks at the client's legs term of its speed factor (`SRP_BENCH_STAND_IN_LEGS`, on unless `off`):
/// the client slows a body 0.1 a leg under 20 % of its pool and 0.2 a leg at 0 (`mapdata::controller::speed`, read from the 0.26g
/// exe). Benches before it moved hurt bodies at full speed, so they overrate them.
pub(crate) fn stand_in_legs() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| bench_settings().var("SRP_BENCH_STAND_IN_LEGS").map_or(true, |v| v != "off"))
}

/// [A313] The client's legs term of the speed factor, `max(0, 1 + each leg's term)`: -0.2 a leg at exactly 0, -0.1 a leg over 0 and
/// under 20 % of its 0.5 pool (A364 P11: the last matching threshold, 0x32A9C0).
pub(crate) fn stand_in_legs_factor(legs: [f32; 2]) -> f32 {
    let term = |pool: f32| -> f32 {
        if pool <= 0.0 {
            -0.2
        } else if pool < 0.2 * 0.5 {
            -0.1
        } else {
            0.0
        }
    };
    (1.0 + term(legs[0]) + term(legs[1])).max(0.0)
}

/// The patched client's take of a battery under the feet: its ray and the
/// distance across (patch 11, `client_patch.md`).
const PATCHED_REACH_M: f32 = 4.0;
const PATCHED_ACROSS_M: f32 = 1.0;
const PATCHED_BELOW_M: f32 = 0.2;

/// Where a battery dropped by a body at `feet` lies, its position: the box's centre, 0.12 m over the floor. The client's
/// battery is a plain box collision object of half sizes 0.30 x 0.12 x 0.16 m with no offset (the Chemical Plant memory
/// capture `level_04_2-case15.bwc`: implicit 0.288 x 0.108 x 0.148 + margin 0.012), so a battery lying flat rests with its
/// origin 0.12 m over the floor, and a world's saved position is that origin (`docs/notes/using_the_world.md`: hits from
/// above land a median 0.114 m over it).
pub(crate) fn dropped_at(feet: Vec3) -> Vec3 {
    feet + Vec3::new(0.0, 0.12, 0.0)
}

/// How near the use ray must pass a lying battery's position, the centre of its box (`docs/notes/using_the_world.md`: the
/// saved position is the box's centre, 0.12 m over its floor; the box's half sizes are 0.30 x 0.12 x 0.16 m).
pub(crate) const BATTERY_M: f32 = 0.2;

/// A container's use box: its middle over the use point
/// (`Container::use_point`), and how near the ray must pass it.
pub(crate) const USE_BOX_UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

pub(crate) const USE_BOX_M: f32 = 0.6;

/// How long a put-in takes, ms: the battery's put state lasts
/// `states[2].put_time`, 0.6 s (`gameplay/victory_items/default.options`,
/// `docs/notes/battery_pickup.md`), and the battery goes in at its end
/// if the carrier still uses that container, else it is dropped (PROVEN:
/// `deactivate` 0x300F40, 0x30102D..0x301046; s6-use `notes-use.md` 1.2).
/// `SRP_BENCH_PUT_MS=<ms>` sets another (0: in at the press, as before).
pub(crate) const PUT_MS: u32 = 600;

/// The respawn after a death in the battery modes, ms: `respawn_time` 10 s
/// in every mode-2 and mode-3 config since revision 28 (content edit
/// `battery-respawn-1`, `docs/notes/battery_respawn.md`), less the radio's
/// 20 % (`respawn_booster`, the stand-in's bodies carry one), PROVEN from
/// the client's code (the respawn rule 0x316700, the death 0x316AA0). The
/// player's respawn, not a battery's: a battery never goes home.
pub(crate) const RESPAWN_BATTERIES_MS: u32 = 8_000;

/// The same in Team Deathmatch: 8 s, less the radio's 20 %.
pub(crate) const RESPAWN_TDM_MS: u32 = 6_400;

/// A respawn point is taken while a living body stands within this of it, m (1.0 m across, 2 m in height, any team). Not
/// the client's rule: `respawn_point_core::is_free` 0x2F4800 takes a point when a body in the world (a dead one too, +33Fh,
/// 0x3168D9) is nearer in 3D than the point's `ally_check_radius` (a mate) or `enemy_check_radius` (an enemy), 0x2F48A8;
/// the data's radii are 0.8 / 1.2 m on 3,433 of 4,065 points, every stock map's (`client_project` `respawn_points`). PROVEN,
/// exactness `routes-readings` 1.1; kept as the stand-in's model until changed (register G21).
const SPAWN_FREE_M: f32 = 1.0;

/// Whether a spawn goes onto a free point of the team's, as the game's respawn rule does (`SRP_BENCH_SPAWN_POINTS`, on unless `random`: the old draw).
/// The highest rise the stand-in body walks up with no jump: the client's step (`startup.cfg` 0.80, the grid's
/// `Body::step`), whatever the grid links. With `grid.capsule_steps` the grid's Walk links climb up to the capsule's edge
/// step (0.96 m, `Body::walk_climb`), but the owner's client held walking bodies at those ledges for 5-16 s (A283: Vector
/// Laboratory L1, Cologne C1, Vostok Radar Station V1; only bodies at a sprint got up, which the sprint lift models). A
/// stand-in that walked them hid those holds from the bench (A286).
pub(crate) fn client_step(grid: &mapdata::WalkGrid) -> f32 {
    grid.body().step
}

/// The stand-in's walk on the lattice, one rule for every walking tick (the walk, and the walk before a jump's take-off): with
/// [`stand_in_edge`] the supported slide with the stand-in's bridge rule and wall slide ([`stand_in_bridges`], [`stand_in_walls`]),
/// else the old capped slide; the rise is [`client_step`].
pub(crate) fn walk_slide(grid: &mapdata::WalkGrid, node: NodeId, from: Vec3, to: Vec3) -> (NodeId, Vec3, bool) {
    if stand_in_edge() {
        body::slide_supported_with(grid, node, from, to, client_step(grid), body::SUPPORT_M, stand_in_bridges())
    } else {
        slide_capped(grid, node, from, to, client_step(grid))
    }
}

pub(crate) fn spawn_on_free_points() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| bench_settings().var("SRP_BENCH_SPAWN_POINTS").map_or(true, |v| v != "random"))
}

/// The respawn delay of a death, ms, as the game gives it: the mode's
/// `respawn_time` times `max(0, 1 + the radio's respawn_time_modifier)`
/// (the respawn rule 0x316AA0 through the getter 0x2D5AE0, PROVEN), up to
/// the 50 ms grid. The `- 1e-3` keeps an exact multiple of the grid on it
/// (0.8 is not exact in f32: 8000.0001 would round up to 8050).
pub(crate) fn respawn_ms_of(respawn_time_s: u32, radio_modifier: f32) -> u32 {
    let ms = respawn_time_s as f32 * 1000.0 * (1.0 + radio_modifier).max(0.0);
    (ms / 50.0 - 1e-3).ceil() as u32 * 50
}

/// What `place`'s body fills `gun` from: its bot's kit when that kit's weapon
/// is `gun` ([`Game::kits`]), else a guess by the weapon's name.
fn fill_of(
    kits: &[Option<&'static Arms>],
    place: Place,
    gun: &'static Gun,
    tier: survarium::v026g::loadouts::BotTier,
) -> standin_weapon::Fill {
    match kits.get(place).copied().flatten() {
        Some(arms) if arms.primary.0.item == gun.item => standin_weapon::Fill::kit(arms),
        _ => standin_weapon::Fill::guess(tier, gun),
    }
}

/// The respawn delay in the map's mode, ms, read from the game data the
/// process runs on (the mode's `respawn_time`, the radio's modifier): the
/// live game's with `SRP_GAME_DATA`, so the constants above cannot go
/// stale when a content edit changes the time.
pub(crate) fn respawn_ms_from_data(level: u8, weather: u8, mode: survarium::v026g::maps::RuleMode) -> Option<u32> {
    let (time_s, modifier) = respawn_rule_from_data(level, weather, mode)?;
    Some(respawn_ms_of(time_s, modifier))
}

/// The mode's `respawn_time` (s) and the radio's `respawn_time_modifier`, from the game data: a body that carries the radio waits
/// [`respawn_ms_of`] of both, one that does not waits the time itself (the radio works by being carried, `loadouts::BOT_RADIO`).
pub(crate) fn respawn_rule_from_data(level: u8, weather: u8, mode: survarium::v026g::maps::RuleMode) -> Option<(u32, f32)> {
    let row = survarium::v026g::maps::find(level, weather, mode.into())?;
    let radio = survarium::v026g::dictionary::Dictionary::shared()
        .item_named("respawn_booster")?
        .dict_id;
    let modifier = survarium::v026g::loadouts::default_modifier(radio, "respawn_time_modifier");
    Some((row.respawn_time, modifier))
}

/// The radio's modifier when the data is not read: -20 %, which with the modes' 10 s (batteries) and 8 s (Team Deathmatch) is
/// [`RESPAWN_BATTERIES_MS`] and [`RESPAWN_TDM_MS`].
pub(crate) const RADIO_MODIFIER: f32 = -0.2;
/// The modes' respawn times when the data is not read, s (lone players': Team Deathmatch's, `docs/notes/ffa.md`).
pub(crate) const RESPAWN_BATTERIES_S: u32 = 10;
pub(crate) const RESPAWN_TDM_S: u32 = 8;

/// How long after a carrier lets go of the battery his weapon fires again,
/// ms, when the stand-in does not read it from the weapon: the weapon's show
/// time, 0.8 s for 73 of the 83 weapons (the stand-in's bodies hold their
/// primary). The stand-in frees the battery at the press and starts the show
/// then. Not the client's order: a living carrier keeps the battery through
/// the put-down, `states[2].put_time` 0.6 s, then the battery is freed and
/// the weapon activated on the same tick, so the gun is usable at press +
/// 0.6 s + `show_time` / max(0, 1 + S22) (PROVEN: 0x301B30, 0x301270,
/// 0x338F00 -> 0x30D750, 0x2D76D0..0x2D772F; a dead carrier skips the
/// put-down; exactness `routes-readings` 1.2, one link open: that the
/// weapon's first state is `show`). Kept as the stand-in's model until
/// changed (register G22).
pub(crate) const DRAW_MS: u32 = 800;

/// [`draw_ms`] with the choice made: the weapon's `show_time`
/// ([`Gun::show_ms`], read from its config) when `from_weapon`, else
/// [`DRAW_MS`]. Of the 83 weapons of the live data 73 show in 0.8 s; the
/// TT-33, PM, APS, Fort-17, Magnum, TOZ-66, SVD and PP-2000 in 0.5 s and the
/// RPD and PKP in 1.0 s (PROVEN in the configs), so the weapon's time moves
/// the stand-in for the bodies that hold those.
pub(crate) fn draw_ms_of(gun: &Gun, from_weapon: bool) -> u32 {
    if from_weapon { gun.show_ms } else { DRAW_MS }
}

/// How long after a carrier drops a battery his weapon fires again, ms:
/// the weapon's own `show_time` with `SRP_BENCH_DRAW_TIME=weapon`, else
/// [`DRAW_MS`] for every weapon (`off`: the stand-in as it was; `weapon` is the
/// default, the game's own timing).
pub(crate) fn draw_ms(gun: &Gun) -> u32 {
    static FROM_WEAPON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let from_weapon = *FROM_WEAPON
        .get_or_init(|| bench_settings().var("SRP_BENCH_DRAW_TIME").as_deref() == Ok("weapon"));
    draw_ms_of(gun, from_weapon)
}

/// A carrier's use at his container in the stand-in: when, from where, how
/// far its ray passed the use box's middle, whether it began a put, and
/// whether one was going on already.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PutPress {
    pub(crate) place: usize,
    pub(crate) tick: u32,
    pub(crate) feet: Vec3,
    pub(crate) miss: f32,
    pub(crate) began: bool,
    pub(crate) putting: bool,
    /// How far along the use ray the container's box is entered, if it is
    /// ([`mapdata::stands::ray_distance`]): the length of use the press
    /// needed.
    pub(crate) reach: Option<f32>,
}

/// Whose body a kill is: an enemy's, a teammate's (the game has friendly
/// fire), or the killer's own (a grenade at one's feet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kill {
    Enemy,
    Mate,
    Own,
}

/// What a kill is made with, for who asks it: the count of the teammates' deaths, and Arms Race's ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KillWith {
    /// The gun in the killer's hands.
    Gun,
    /// A grenade's blast.
    Blast,
    /// The strike of a battery in his hands ([`super::standin_race`]).
    Strike,
}

/// A teammate's death, for the owner counts of the team kills (`tallies/owner/team_kills.rs`): when, who, by what.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TeamKill {
    pub(crate) tick: u32,
    pub(crate) killer: Place,
    pub(crate) target: Place,
    /// A grenade's blast; else a bullet.
    pub(crate) frag: bool,
    pub(crate) killer_feet: Vec3,
    pub(crate) target_feet: Vec3,
}

/// A bullet or pellet that met a body's hit shape: the body, the distance along the ray, the hit box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BoxStrike {
    pub(crate) body: Place,
    pub(crate) along: f32,
    pub(crate) param: standin_hitbox::HitParam,
    /// What the bullet carries at the body, its damage and its pierce, after the distance and the surfaces it crossed to
    /// get there (`mapdata::RayTree::fly`: the client's penetration), and the share of the damage that is of what an
    /// empty line would give.
    pub(crate) load: Load,
    pub(crate) share: DamageShare,
}

/// What the bullets' lines met in the stand-in: the strikes' lines by verdict and the armor that stopped them, and the
/// bots' shots at their target whose ray met the world short of him by the share the bullet kept. For the
/// `owner-test pierce` counts ([`super::tallies`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct PierceStats {
    /// A strike line (a bullet's way to a body it would hit): nothing in the way or only free armor, through cover
    /// that took some of it, stopped.
    pub(crate) strikes_open: u32,
    pub(crate) strikes_partial: u32,
    pub(crate) strikes_stopped: u32,
    /// Front faces the strikes' bullets crossed, in all.
    pub(crate) faces_crossed: u32,
    /// The stopped strikes by the face that stopped them (the bits of [`FaceArmor::to_wire`]; the one NaN is a face
    /// with no material).
    pub(crate) stopped_by: std::collections::BTreeMap<u32, u32>,
    /// By crew of the shooter, the walled shots by share kept: stopped, up to 0.25, up to 0.5, under 1, all.
    pub(crate) walled_bands: [[u32; 5]; 2],
}

impl PierceStats {
    pub(crate) fn band(share: DamageShare) -> usize {
        match share.value() {
            s if s <= 0.0 => 0,
            s if s <= 0.25 => 1,
            s if s <= 0.5 => 2,
            s if s < 1.0 => 3,
            _ => 4,
        }
    }

    pub(crate) fn strike(&mut self, line: &mapdata::Followed) {
        self.faces_crossed += line.crossed;
        match line.share.value() {
            s if s <= 0.0 => {
                self.strikes_stopped += 1;
                if let Some(face) = line.stopped_by {
                    *self.stopped_by.entry(face.to_wire().to_bits()).or_default() += 1;
                }
            }
            s if s < 1.0 => self.strikes_partial += 1,
            _ => self.strikes_open += 1,
        }
    }
}

/// A body of the stand-in game.
#[derive(Clone, Debug)]
pub(crate) struct Body {
    /// The weapon in hand (the bot's, as its last input was made), its
    /// kick and its trigger.
    pub(crate) gun: &'static Gun,
    pub(crate) recoil: Recoil,
    pub(crate) cadence: Cadence,
    /// The bot's mirror of the kick as its last input was made: the kick after the turn, before the shots (pitch units), and
    /// the shots it counted ([`Reflex::seen`]); read against `recoil` at the shot ([`KickPair`], counts only).
    pub(crate) mirror: Option<(f32, u8)>,
    /// Whom it plays for: a mate is a body of the same side.
    pub(crate) side: Side,
    /// The column of every count kept by crew ([`Seat::crew`]).
    pub(crate) crew: Crew,
    pub(crate) feet: Vec3,
    pub(crate) node: Option<NodeId>,
    pub(crate) yaw: f32,
    /// [spot suite trace] The walk the client makes of this tick's keys (the blended local velocity at its step cap, turned by
    /// the moving yaw), m over the tick, map frame (x, z), and the client's sprint state: what the game's own controller gets
    /// as its walk, wherever the lattice then puts the feet. Read by the suite's trace only.
    pub(crate) client_walk: ([f32; 2], bool),
    /// The eye and the direction of the use ray this tick ([`Game::use_ray`]), kept at the tick's start; none before
    /// the first tick.
    pub(crate) use_ray: Option<(Vec3, Vec3)>,
    /// The base pitch (`m_look_pitch`, as the worlds give it); the view is
    /// it and the kick.
    pub(crate) pitch: f32,
    /// How the pitch unit relates to the elevation the shots and the eye go along (`SRP_BENCH_PITCH_SCALE`).
    pub(crate) scale: PitchScale,
    pub(crate) blend: Blend,
    /// The calm walk of a man whom a mission's rule calls calm.
    pub(crate) calm: body::Calm,
    /// [landing walk] A flown jump just landed, its travel (m/s): the next tick still walks at it whatever its keys (the client's
    /// landing substate), as the reckoning's `Estimate::landing_walk`.
    pub(crate) landing_walk: Option<f32>,
    pub(crate) keys: u32,
    /// [A318] With `kin.step_input = previous` (the client's order, fx-review A336): the keys and yaw (after its turn) of the input
    /// before `keys`, which move the body on this tick; none on its first tick of a life (then `keys` and `yaw`).
    pub(crate) held: Option<(u32, f32)>,
    /// A mission's player who was hit dead and has not died of it: the squad's rule says what he does ([`standin_mission`]).
    pub(crate) hit_dead: bool,
    /// [A318] Under the client's order (`kin.step_input = previous`): a jump pressed at a tick, with the press's keys, facing,
    /// speed (m/s) and sprint gate. The press tick still walks with the input before; the flight starts at the next tick's input
    /// from the feet that walk left, its clip timed from the press (a new clip has weight 0 on its own tick, fx-review A336).
    pub(crate) jump_due: Option<(u32, u32, f32, f32, bool)>,
    pub(crate) health: f32,
    /// Its other pools ([`standin_damage::Pools`]): `health` is the body's.
    pub(crate) pools: standin_damage::Pools,
    /// Its weapon's rounds and ammo ([`standin_weapon`]).
    pub(crate) stock: standin_weapon::Stock,
    /// Its stamina bar ([`standin_stamina`]).
    pub(crate) stamina: standin_stamina::Stamina,
    pub(crate) alive: bool,
    pub(crate) dead_at: u32,
    pub(crate) spawned: u32,
    /// [Gap 8, patch 179] Its damage model's protection (`standin_protection.rs`).
    pub(crate) shield: standin_protection::Shield,
    /// Whether each of its three kits carries the radio (`respawn_booster`): the respawn booster works by being carried, so the delay
    /// of a death is the mode's time less the radio's only in a kit that has one ([`Game::set_radio_kits`]).
    pub(crate) radio: [bool; 3],
    /// What each of its kits wears against a zone's hits, by kit ([`Game::set_zone_armours`]): its profile's, priced as the
    /// live server prices a bot (`game::zone_armour_of`: the items and the kit's skills). None for a body with no profile,
    /// which wears nothing against them.
    pub(crate) zone_armour: Vec<Arc<crate::v026g::bots::zone_cost::ZoneArmour>>,
    pub(crate) carrying: Option<usize>,
    /// Arms Race: whether it holds up the battery of the last rung, its own and never a lying one (`standin_race.rs`), as of the tick's
    /// start. None in a match of another rule.
    pub(crate) rung_battery: Option<bool>,
    /// Artifact Hunt: it carries the artefact, which adds this to the sum of its speed factor and takes its sprint, and leaves it its
    /// weapons (`standin_hunt.rs`), as of the tick's start.
    pub(crate) artefact: Option<f32>,
    /// No shot before this tick: the weapon coming up after a drop
    /// ([`draw_ms`]).
    pub(crate) drawn_at: u32,
    pub(crate) moved: f32,
    /// Until when a jump pressed keeps the body in the air, ms
    /// ([`STAND_IN_AIR_MS`]; the old stand-in).
    pub(crate) air_until: u32,
    /// The jump under way (the honest stand-in, [`Flight`]), and the
    /// ground distance moved at the last tick, m.
    pub(crate) flight: Option<Flight>,
    pub(crate) step_m: f32,
    /// The ground displacement of the last tick, m (`SRP_BENCH_HIT_FLIGHT`: where a bullet in the air will find it).
    pub(crate) step_vec: Vec3,
    /// The tick a sprint run came to the face of a jump link up and was held there ([`lift_to`]); the lift takes
    /// [`LIFT_HOLD_MS`] of it.
    pub(crate) lift_since: Option<(u32, Option<f32>)>,
    /// [A364 P9] The client's controller kept across its ground steps (`SRP_BENCH_STAND_IN_CLIENT_STEP=kept`,
    /// [`standin_jump::stand_in_kept`]).
    pub(crate) kept: Option<super::body::KeptBody>,
    /// [body physics S2] The shared model's body (`SRP_BENCH_STAND_IN_BODY=client`, [`standin_jump::stand_in_client_body`]): its kept
    /// controller owns the feet, their height included. None until the body's first step after a spawn.
    pub(crate) client: Option<client_body::ClientBody>,
    /// The game's +205h `m_colliding_with_player`: set on both bodies of an enemy pair the world put back for coming within the
    /// two radii (`bullet_physics_world::tick` 0x75811, 0x75848; the enemy block, `body_block_m`), cleared only by the controller's
    /// `initialize` (a spawn; the exe's writers and 18 live recordings, `collision_world.md` §3). The body's world carries it in its
    /// controller block, as the client's does, so the bots' view reads a
    /// point-blank contact as the game reports it (`view::close_fix_contact`).
    pub(crate) colliding_with_player: bool,
    /// [body physics S2] A shared-model body is in the air (in a jump, or falling: see [`Body::in_air`]) after its last step.
    pub(crate) client_air: bool,
    /// [body physics S2] Where a shared-model body last left the ground not in a jump (a walk off an edge): the route tallies read
    /// it as a walk-off's edge until the body is down again.
    pub(crate) client_fall_from: Option<Vec3>,
    /// [body physics S2] The forward press a shared-model body is flying (its tick, feet, keys, yaw and speed), for the jump log;
    /// [jump start] the speed read (the step ending a tick before the press) and the press tick's own step's, m/s.
    pub(crate) client_press: Option<(u32, Vec3, u32, f32, f32, f32)>,
    /// The tick its walk last went down past a ledge's edge with no drop link ahead ([`standin_jump::past_edge`]): the falls
    /// probe tells such a fall from one down a drop link.
    pub(crate) past_edge_down: Option<u32>,
    /// The speed of the slide off steep ground it is on, m/s ([`standin_slide`], `SRP_BENCH_STAND_IN_SLIDE=on`); none: not sliding.
    pub(crate) slide_mps: Option<f32>,
    /// The leg pools (0.5 full; a hip's or a foot's hit takes its share, `standin_damage::wound_leg`), until when an empty
    /// one is broken (no jump at all, PROVEN), and the last hit's tick (0: none this life).
    pub(crate) legs: [f32; 2],
    /// [legs] Each leg's last damaging hit (its pool's regeneration waits its delay from it, `standin_damage::regenerate`), and
    /// each leg's own `leg_damage` wound end (the client's affect is a leg's: `damage_model.md`, the damage model's +388h
    /// counts the wounded legs; [`Self::leg_damage`]). One end for both legs before: the second leg's wound was no wound of its
    /// own, and the both-legs stand never came.
    pub(crate) leg_hit_at: [Option<u32>; 2],
    pub(crate) leg_wounds: [Option<u32>; 2],
    pub(crate) last_hit: u32,
    /// [Gap 14] Its received damage from enemies so far, as its statistics' `received_damage` (the stand-in adds one a hit
    /// by an enemy's bullet or grenade: the bots read only whether it grew).
    pub(crate) received: f32,
    /// The hits of the last half second and their stopping power ([`standin_stagger`]).
    pub(crate) stagger: standin_stagger::Stagger,
    /// [2e] Until when the sights are still coming down after AIM went up, ms ([`stand_in_sprint_gates`]).
    pub(crate) aim_out_until: u32,
    /// The movement level of the body's kit ([`standin_level`], `SRP_BENCH_STAND_IN_LEVEL`): 1.0, the nominal speed, unless set.
    pub(crate) speed_level: f32,
    /// The bot's target as its last input was made (the reflex's).
    pub(crate) target: Option<Place>,
    /// Its shots' spread ([`bench_spread`]).
    pub(crate) spread: bench_spread::Spread,
    /// Its stretch of zone damage under way ([`ZoneSpell`]).
    pub(crate) zone_spell: Option<ZoneSpell>,
    /// At its last tick it stood in a zone's shape with no zone there on ([`ZoneNow`]).
    pub(crate) zone_prev_off: bool,
    /// Its feet height at each tick of the last second, by the tick mod 20 (how far it came down into a zone).
    pub(crate) zone_ys: [f32; 20],
    /// Its bot's motives at its last tick (`Probe::why`).
    pub(crate) why_now: u16,
    /// Its drugs, and the pools the fields above lack ([`standin_heal`]).
    pub(crate) heal: standin_heal::Heal,
    pub(crate) rest: standin_heal::Rest,
    /// Its frag grenades: the store a spawn fills the hand from ([`standin_grenade::Stock`]).
    pub(crate) grenades: standin_grenade::Stock,
    /// Its traps and the catch's slowing ([`standin_traps`]).
    pub(crate) trap: standin_traps::Rig,
}

impl Body {
    /// Who it is.
    pub(crate) fn seat(&self) -> Seat {
        Seat { side: self.side, crew: self.crew }
    }

    /// Whether it has a battery in its hands: one it carries, or Arms Race's last. It cannot sprint then, and goes at
    /// [`Self::carrier_factor`].
    pub(crate) fn holds_battery(&self) -> bool {
        self.carrying.is_some() || self.rung_battery == Some(true)
    }

    /// Whether what it carries takes its sprint: a battery in its hands, or Artifact Hunt's artefact.
    fn carries_a_load(&self) -> bool {
        self.holds_battery() || self.artefact.is_some()
    }

    /// The share of its speed a battery in its hands leaves it.
    fn carrier_factor(&self) -> f32 {
        if self.holds_battery() { 0.95 } else { 1.0 }
    }

    /// The speed factor its kit and what it carries leave it. A battery takes a share of it, the artefact is a term of its sum.
    fn carried_level(&self) -> f32 {
        match self.artefact {
            Some(term) => (self.speed_level + term).max(0.0),
            None => self.carrier_factor() * self.speed_level,
        }
    }

    /// [legs] The legs' `leg_damage` wounds at `now` as the client counts them, by the bots' own port of the rule
    /// (`legs::LegDamage`): one leg wounded refuses the sprint and the jump, both the move too (crouched, a move key still
    /// moves: F42).
    /// [body physics S2] Whether the body is in the air at `tick`, for the tallies: a clip flight or the old stand-in's air window, or a
    /// shared-model body in a jump or falling ([`Body::client_air`]).
    pub(crate) fn in_air(&self, tick: u32) -> bool {
        self.flight.is_some() || self.air_until > tick || self.client_air
    }

    pub(crate) fn leg_damage(&self, now: u32) -> super::super::legs::LegDamage {
        let ends: Vec<u32> = self.leg_wounds.iter().flatten().copied().collect();
        super::super::legs::LegDamage::of(&ends, now)
    }

    /// The elevation the view looks along, radians: the pitch and the weapon's kick (0x2E0F60) through the unit's scale.
    pub(crate) fn view_elevation(&self) -> f32 {
        let p = Pitch::view(self.pitch, self.recoil.y());
        match self.scale {
            PitchScale::Radian => p.units(),
            PitchScale::Client => p.elevation(),
        }
    }
}

/// A bench run has begun (the bench's setup calls it before any game is made): the pitch unit is then the game's unless
/// `SRP_BENCH_PITCH_SCALE` says otherwise. The unit tests' bodies keep the unit as a radian, the geometry their numbers were made in.
pub(crate) fn start_bench_run() {
    BENCH_RUN.store(true, std::sync::atomic::Ordering::Relaxed);
}

static BENCH_RUN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How the stand-in's pitch unit relates to the elevation (`SRP_BENCH_PITCH_SCALE`: `radian` or `client`; unset: `client` in a bench
/// run, `radian` in a unit test).
pub(crate) fn pitch_scale() -> PitchScale {
    static SCALE: std::sync::OnceLock<PitchScale> = std::sync::OnceLock::new();
    *SCALE.get_or_init(|| match bench_settings().var("SRP_BENCH_PITCH_SCALE").as_deref() {
        Ok("radian") => PitchScale::Radian,
        Ok("client") => PitchScale::Client,
        _ if BENCH_RUN.load(std::sync::atomic::Ordering::Relaxed) => PitchScale::Client,
        _ => PitchScale::Radian,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lying {
    /// Where, and the HUD mask as the client keeps it
    /// (`TeamKnowledge::hud_update`): 0 when it appears, the carrier's
    /// team's bit alone when he drops it or dies with it.
    Free(Vec3, u32),
    Carried(Place),
    Home(u8),
}

pub(crate) type Recorded = (u32, Vec<Fix>, Vec<f32>, WorldFacts);

/// An input for a tick: the tick, the keys, the turn, the bot's target
/// and weapon in hand.
pub(crate) type Queued = (u32, u32, (f32, f32), Option<Place>, &'static Gun);

/// A stolen battery: the side it was stolen from, and when (ms) and how
/// (alive) it fell since, if it did.
pub(crate) type StolenMark = (Side, Option<(u32, bool)>);

/// The place of `side`'s team in what the stand-in keeps by team because only a team has it: points, tickets, containers.
pub(crate) fn team_of(side: Side) -> usize {
    side.team().unwrap_or_else(|| panic!("{side} has no team's points, tickets or container")).index()
}

/// Every this long one lying battery is moved (`Game::nudge`), ms.
pub(crate) const NUDGE_EVERY_MS: u32 = 20_000;

/// A carrier killed this soon after his take counts as killed taking it
/// (`Game::taken_killed`), ms.
pub(crate) const TAKEN_KILLED_MS: u32 = 3_000;

/// How long a broken leg lasts: game data, `gameplay/hit_params/human_hit_params.options` `affect_duration_sec/leg_damage`
/// = 8 (s; the affect `leg_damage` 4 of `hit_affects_type_enum`). The live worlds agree (141 broken-leg stretches, most 8.0-8.1 s,
/// sprint-jump RE `FINDINGS.md` §1.8): a check, not the source.
pub(crate) const STAND_IN_LEG_BROKEN_MS: u32 = 8_000;

/// After a hit the stand-in walks at this share of its speed for
/// [2e] Each body's recent hits at a world (when, stopping speed), as `m_recent_hits` ([`Game::hits_at`]).
pub(crate) type BodiesHits = Vec<Vec<(u32, f32)>>;

/// [2e] Whether the stand-in takes the sprint as the client's `can_sprint` 0x2DBF40 does (`SRP_BENCH_STAND_IN_SPRINT=client`): no
/// sprint while its weapon is busy (a reload, an emptying shot's clip), in a stagger, or for its gun's `aim_time` after AIM went up;
/// no sights in a reload (sprint-jump RE `FINDINGS.md` 1.4, 1.8, PROVEN). Unset: as before (the sprint refused for a battery, the
/// bar, a caught leg only), so other benches keep their bases until a re-base takes it on.
pub(crate) fn stand_in_sprint_gates() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| bench_settings().var("SRP_BENCH_STAND_IN_SPRINT").is_ok_and(|v| v == "client"))
}

/// [`STAND_IN_STAGGER_MS`] (the game's stagger: up to half, a rifle hit
/// 15-35 %, PROVEN). The 0.75 is not the client's: a client hit slows by
/// its stopping power for 500 ms (`hit_impl` 0x2D9B90, `standin_stagger.rs`,
/// `stagger_and_legs.md`); kept as the old rule under
/// `SRP_BENCH_STAGGER_MODEL=off` (register G25).
pub(crate) const STAND_IN_STAGGER: f32 = 0.75;

pub(crate) const STAND_IN_STAGGER_MS: u32 = 500;

/// [body physics S2] How far from a shared-model body's feet its node is looked for, m (the reckoning's `LOCATE_M`): the lattice only
/// names where the body is; a body in the air keeps the node it had.
const CLIENT_LOCATE_M: f32 = 1.5;

/// [body physics S2] A shared-model body not in a jump counts as falling (in the air, for the tallies) while its controller goes down
/// faster than this, m/s: `on_ground_max_vertical_speed` (2.0, the step's own limit past which `step_down` stops snapping a body down,
/// `controller::tick::Settings::LIVE`), so a walk down a slope or a stair is not a fall. A tally rule, not the client's.
const CLIENT_FALLING_MS: f32 = 2.0;

/// The stand-in game.
pub(crate) struct Game {
    pub(crate) world: Arc<World>,
    pub(crate) kin: Kinematics,
    /// Per-game override of [`stand_in_sprint_gates`] (defaults to [`stand_in_sprint_gates()`]).
    pub(crate) sprint_gates: bool,
    pub(crate) bodies: Vec<Body>,
    pub(crate) batteries: Vec<Lying>,
    pub(crate) containers: Vec<(Side, Vec3)>,
    pub(crate) stats: Vec<(u32, u32, u32)>,
    /// [Gap 9] By place, the tick of its last kill of an enemy (the statistics' `last_killed_enemy_ms`; 0 none).
    pub(crate) last_kills: Vec<u32>,
    /// Who killed whom, counted as the game counts it (exe patch 165's table).
    pub(crate) deaths: srp_validate::world::death_block::Table,
    pub(crate) points: [u32; 2],
    /// Team Deathmatch's tickets.
    pub(crate) tickets: Option<[u32; 2]>,
    /// Timed batteries: the game's rule ([`super::standin_timed`]).
    pub(crate) timed: Option<super::standin_timed::TimedRule>,
    /// Research: the game's rule ([`super::standin_research`]); its scores are [`Self::points`].
    pub(crate) research: Option<super::standin_research::ResearchRule>,
    /// Artifact Hunt: the game's rule ([`super::standin_hunt`]); its rounds won are [`Self::points`].
    pub(crate) hunt: Option<super::standin_hunt::HuntRule>,
    /// A mission: the game's rule, and the server's commands on their way to it ([`super::standin_mission`]).
    pub(crate) mission: Option<super::standin_mission::MissionRule>,
    /// A match of lone players: its points and what wins it ([`super::standin_ffa`]). None: two teams.
    pub(crate) lone: Option<super::standin_ffa::LoneRule>,
    pub(crate) inputs: Vec<VecDeque<Queued>>,
    /// By place: its bot's kit now (`Reflex::arms`), which a body's weapon is
    /// filled from at a spawn or a switch (A277, [`standin_weapon::Fill`]);
    /// `None` (a driver that does not set it): a guess by the weapon's name.
    pub(crate) kits: Vec<Option<&'static Arms>>,
    /// The worlds of the last two seconds.
    pub(crate) history: VecDeque<Recorded>,
    /// The bodies' hurts in those worlds ([`Game::hurts_at`]).
    pub(crate) hurts: VecDeque<(u32, Vec<Hurt>)>,
    /// [2e] The bodies' recent hits in those worlds, as a world's `m_recent_hits` ([`Game::hits_at`]).
    pub(crate) recent_hits: VecDeque<(u32, BodiesHits)>,
    /// [F1] The bodies' stamina bars at each world tick, as their saved records have them.
    pub(crate) staminas: VecDeque<(u32, Vec<Option<crate::v026g::bots::stamina::Saved>>)>,
    pub(crate) tick: u32,
    pub(crate) rng: Rng,
    /// How a hit hurts ([`standin_damage`]).
    pub(crate) damage: standin_damage::Model,
    pub(crate) shots: u32,
    pub(crate) hits: u32,
    /// By place: shots, and hits on an enemy.
    pub(crate) shots_hits: Vec<(u32, u32)>,
    /// [accuracy] By place, the counts a world's statistics would give the bots' accuracy (`accuracy::PlaceCounts`), as the
    /// stand-in resolves its shots: a bullet each pellet fired, those that landed on an enemy, and the pellets each enemy
    /// took from each shooter in place of its damage (the weight that splits hits on humans and on bots). No weapon block.
    pub(crate) accuracy_counts: Vec<crate::v026g::bots::accuracy::PlaceCounts>,
    /// The places that put a battery in at the last step.
    pub(crate) put_in: Vec<Place>,
    /// The team hits of the last step: shooter, victim, the shot's eye
    /// and direction.
    pub(crate) team_hit_shots: Vec<(Place, Place, Vec3, Vec3, f32, Vec3)>,
    /// Hits on a teammate (the game has friendly fire), and the teammates
    /// killed so.
    pub(crate) team_hits: u32,
    pub(crate) team_kills: u32,
    /// By team hit: the victim's pain pool before it, and whether it killed (the bandage habit's counts).
    pub(crate) team_hit_pains: Vec<(f32, bool)>,
    /// Jumps pressed, and of them those a broken leg refused.
    pub(crate) jumps_pressed: u32,
    pub(crate) jumps_refused: u32,
    /// Shots at the bot's target whose ray met the world short of him, and
    /// those with nothing of him showing.
    pub(crate) walled: u32,
    pub(crate) hidden: u32,
    /// [PR C] The same by the shooter's crew.
    pub(crate) walled_by: [u32; 2],
    /// Of the `walled` shots, those whose bullet the world did not stop at the target's place (it crossed
    /// surfaces that let it through, `RayTree::damage_share` over 0), by the shooter's crew.
    pub(crate) walled_through_by: [u32; 2],
    /// Enemy hits and kills by bullets that had crossed cover on the way (a share under 1), by the shooter's crew.
    pub(crate) cover_hits_by: [u32; 2],
    pub(crate) cover_kills_by: [u32; 2],
    /// What the bullets' lines met: [`PierceStats`] (counted where a line is tested, which takes `&self`).
    pub(crate) pierce_stats: std::cell::RefCell<PierceStats>,
    /// Whether bullets go through cover by the client's rule ([`Self::cover_flight`]); off, the first surface of the mesh
    /// stops them, as it did before the mesh had materials (the bench's all-off arm). On by default.
    pub(crate) pierce: bool,
    pub(crate) hidden_by: [u32; 2],
    /// Rays the counts above cast (not the bots').
    pub(crate) metric_rays: u64,
    pub(crate) delivered: [u32; 2],
    pub(crate) stolen: u32,
    /// Batteries carriers let go of alive: by a fire press, by the drop key.
    pub(crate) drops: [u32; 2],
    /// The damage zones' toll ([`Game::zone_tick`]): deaths in them, health
    /// lost in them; and where batteries were taken from this tick (the
    /// run's loop counts those lying in zones on all match).
    pub(crate) zone_deaths: u32,
    pub(crate) zone_hp: f32,
    /// Zones hurt the pools their hits take from, through the body's armour on the parts they hit
    /// (`HazardTuning::zone_pools` routed, `SRP_BENCH_ZONE_POOLS=routed`: [`Game::zone_tick_routed`]); else
    /// the body pool and the raw hit.
    pub(crate) zone_routed: bool,
    /// A zone's hit is the client's rule (`SRP_BENCH_ZONE_INTENSITY`, on in the bench; [`Hazard::hit_rate_at`],
    /// [`Hazard::client_cost_per_s`] at the body's centre): the hit curve at its place in the zone, the interval included;
    /// else the full hit wherever a body stands in it.
    pub(crate) zone_intensity: bool,
    /// [zones] Each interval zone's last hit, ms, by zone ([`Self::zone_scale`]): the zone's own clock, not a body's (the
    /// client's `last_hit_time` of the zone, 0x319D15). Kept while nobody is inside.
    pub(crate) zone_last_hit: std::collections::HashMap<usize, u32>,
    /// What the routed zones took by pool (body, head, infection, pain) and the deaths in them by the pool
    /// that ran out.
    pub(crate) zone_pool_lost: [f32; 4],
    pub(crate) zone_pool_deaths: [u32; 4],
    /// The anomaly fields of the redesign, made by the bench ([`standin_fields`]); off unless `SRP_BENCH_LIVE_FIELDS`.
    pub(crate) fields: standin_fields::FieldGen,
    /// Zone spells ended ([`ZoneSpell::ended`]): the health the zones took,
    /// the body's health at the end (enemy fire counts; a death, 0) and at
    /// the start, and 1 if in a fight ([`SPELL_FIGHT_MS`]).
    pub(crate) zone_spells: Vec<[f32; 5]>,
    /// The same spells with how they began ([`ZoneNote`]), for the owner topic.
    pub(crate) zone_notes: Vec<ZoneNote>,
    pub(crate) took_from: Vec<Vec3>,
    /// For each take of a lying battery, how far along the use ray its
    /// middle lay (m): the length of use the take needed.
    pub(crate) take_alongs: Vec<f32>,
    /// Carriers' ground distance walked (m) and their living ticks: their
    /// mean speed.
    pub(crate) carry_m: f32,
    pub(crate) carry_ticks: u32,
    /// The places that took a battery out of the enemy's container, in
    /// order (the bench reads them by the thief's play).
    pub(crate) thieves: Vec<Place>,
    /// Carriers killed with a battery: (the shooter, the carrier), in
    /// order, the match's all (the bench reads them by the shooter's play, and the owner topics, each by its own index: nobody
    /// takes them out).
    pub(crate) carrier_kills: Vec<(Place, Place)>,
    /// Test only: one `CARRYKILL` line a carrier killed (where both stood, the time since the pick-up, the distance), for the bench log.
    pub(crate) carry_kill_lines: Vec<String>,
    /// Every kill: (tick, the shooter, the killed), for the bench's
    /// events (`SRP_BENCH_EVENTS`).
    pub(crate) kill_log: Vec<(u32, Place, Place)>,
    /// [A324] The same, kept for the whole match (`kill_log` is taken by the trace writer): the trap lines' placer deaths.
    pub(crate) kills_all: Vec<(u32, Place, Place)>,
    /// Every teammate's death ([`TeamKill`]), for the owner counts.
    pub(crate) team_kill_log: Vec<TeamKill>,
    /// What the next [`Self::kill`] is made with (set around its call where it is not the gun).
    pub(crate) kill_with: KillWith,
    /// Every hit on an enemy: (tick, the shooter, the one hit), for the
    /// bench's hit tally ([`HitTally`]).
    pub(crate) hit_log: Vec<(u32, Place, Place)>,
    /// By battery: stolen from this side's container, and when (ms) and
    /// how (alive: dropped by a live carrier) it fell since, if it did.
    pub(crate) stolen_marks: Vec<Option<StolenMark>>,
    /// A stolen battery that fell, until it was home again: its owners'
    /// container (true) or the thief's side's, ms from the fall, alive.
    pub(crate) stolen_drops: Vec<(bool, u32, bool)>,
    /// What befell stolen batteries, for the bench's log.
    pub(crate) stolen_log: Vec<String>,
    /// Lying batteries taken; by place, when its battery was taken; the
    /// carriers killed within [`TAKEN_KILLED_MS`] of their take.
    pub(crate) taken: u32,
    pub(crate) took: Vec<Option<u32>>,
    pub(crate) taken_killed: u32,
    /// Whether a use's ray stops at the bullet mesh short of a lying
    /// battery (`SRP_BENCH_USE_LINE=1` in the real-map runs). PROVEN as
    /// the client: `detect_usable_object` 0x2D84C0's ray stops at the first
    /// walkable and hittable hit, a wall or a floor (patch 23's battery
    /// below the feet within 1 m across the one exception; s6-use
    /// `notes-use.md` 1.1). Seen in the owner's match of 2026-10-16: a bot
    /// aimed right at a battery 9 times from where the mesh blocks the line,
    /// and took it at once from a side with a clear one.
    pub(crate) use_line: bool,
    /// How near a battery's middle a take's ray must pass, metres
    /// ([`BATTERY_M`]; `SRP_BENCH_TAKE_M` in the real-map runs makes takes
    /// fail as some do in the owner's matches, audit #7).
    pub(crate) take_m: f32,
    /// The length of the client's use ray the stand-in's uses reach, metres: the run's match-wide `SenseTuning::use_ray_m`
    /// (the bots' `Tactics::use_ray_m`), which a run with bots gives it from them; [`mapdata::stands::USE_RAY_M`] (2.0, the
    /// client's compiled default) in a game with no bots.
    pub(crate) use_ray_m: f32,
    /// The mode's respawn time (s) and the radio's modifier, when the run is on the live game data (`SRP_GAME_DATA`:
    /// [`respawn_rule_from_data`]); `None` keeps [`RESPAWN_BATTERIES_S`] / [`RESPAWN_TDM_S`] and [`RADIO_MODIFIER`]. A body's
    /// delay is [`Game::respawn_ms_of_body`]: with the radio of the kit it died in or without it.
    pub(crate) respawn_rule: Option<(u32, f32)>,
    /// [Gap 8, patch 179] The spawn protection rule (`SRP_BENCH_PROTECTION`, on by default: the map's points' time and its
    /// bases); `None` protects nobody. Its counts for the match's end.
    pub(crate) protection: Option<standin_protection::Rule>,
    pub(crate) protection_counts: standin_protection::Counts,
    /// Batteries no use takes off the floor (`SRP_BENCH_UNTAKEABLE=<n>`:
    /// the first n; as the sunk ones of audit #7, which a use never took).
    pub(crate) untakeable: usize,
    /// How long a put-in takes ([`PUT_MS`]), and each place's put under
    /// way: the battery, the container, and when it began. A use pressed
    /// while one is under way does nothing (PROVEN: a use starts only on the
    /// key's down edge with none in progress, player+134h == 0, 0x2D88B1;
    /// s6-use `notes-use.md` 1.1); the put ends unmade if
    /// the body died or no longer carries that battery.
    pub(crate) put_ms: u32,
    /// Enemy bodies block each other on the ground (`SRP_BENCH_BODY_BLOCK_M=<m>`, the two radii: 0.76 m in the game, PROVEN
    /// from the J0 matches' bodies files); none: bodies pass through each other, friends always do.
    pub(crate) body_block_m: Option<f32>,
    pub(crate) putting: Vec<Option<(usize, usize, u32)>>,
    /// Each use a carrier pressed within [`ARRIVED_M`] of his container.
    pub(crate) put_presses: Vec<PutPress>,
    /// Every put-in of the run: who, and the tick it went in (`put_in`
    /// holds only the last step's).
    pub(crate) put_in_log: Vec<(Place, u32)>,
    /// A camping carrier (audit #6, `SRP_BENCH_CAMP=<m>`): the first of
    /// team 0's carriers to come within this of his container stops there,
    /// moves no more and puts nothing in until he dies or no longer
    /// carries (as the owner's match 0x4da3b51d's bot 13, 8 m from his
    /// container for 273 s). The camper and when he began, once.
    pub(crate) camp_m: Option<f32>,
    pub(crate) camper: Option<(Place, u32)>,
    /// [A320 B3g `SRP_BENCH_CAMPER_FLANK_ONLY`] The stand-in camper's place when only the job flankers hurt him (bullets,
    /// blasts; zones and traps never): the isolated flank test (does a route get a flanker to him and kill him).
    pub(crate) flank_only: Option<Place>,
    pub(crate) camp_done: bool,
    /// How the camping ended: (began, ended, he died).
    pub(crate) camp_ended: Option<(u32, u32, bool)>,
    /// A place whose every life starts on a point of its own, not on a spawn point of its team ([`PlacedStart`]).
    pub(crate) placed_start: Option<PlacedStart>,
    /// Batteries moved unseen (audit #7, `SRP_BENCH_NUDGE=<m>`): every
    /// [`NUDGE_EVERY_MS`] one lying battery, in turn, moves this far on its
    /// floor, as one an enemy took and dropped dead a step on (the owner's
    /// match 0x4da3b51d, battery 3: 0.7 m); the next nudge's time, and how
    /// many moved.
    pub(crate) nudge: Option<(f32, u32)>,
    pub(crate) nudged: u32,
    /// Every shot, for the bench's fight tally ([`fight_tally`]).
    pub(crate) shot_facts: Vec<fight_tally::ShotFact>,
    /// The kick of a shooter's first shot of a tick against the bot's mirror of it, and each tick's shots against the mirror's
    /// ([`fight_tally::KickPair`], [`fight_tally::KickTick`]; the owner counts' `kick_gap`).
    pub(crate) kick_pairs: Vec<fight_tally::KickPair>,
    pub(crate) kick_ticks: Vec<fight_tally::KickTick>,
    /// Shots spread as the game's do ([`bench_spread`], `SRP_BENCH_SPREAD`).
    pub(crate) spread: bool,
    /// The client's sprint and jump gates on shots and the aim-in (`SRP_BENCH_SPRINT_GATE`, `SRP_BENCH_JUMP_GATE`).
    pub(crate) gates: bench_spread::ClientGates,
    /// [A241] An aimed automatic's shot leaves toward the larger yaw of the view by the client's aim sway when `Live` (`SRP_BENCH_AIM_SWAY=live`,
    /// [`crate::v026g::bots::recoil::AIM_SWAY_DEG`]); and each crew's shots so turned, with the degrees in all.
    pub(crate) aim_sway: crate::v026g::bots::recoil::ClientSway,
    pub(crate) swayed: [(u32, f32); 2],
    /// What a shot is tested against ([`HitVolume`]): the old disc here; the bench sets its own
    /// ([`HitVolume::bench`], the old disc unless `SRP_BENCH_HIT_MODEL=on`).
    pub(crate) volume: HitVolume,
    /// Each place's shot origin ([`standin_hitbox::ShotOrigin`]): a bot's line is moved by the position scatter, a client's
    /// (the stand-in human's, the stand-in camper's: [`Self::set_shot_origin`]) starts at its eye.
    shot_origins: Vec<standin_hitbox::ShotOrigin>,
    /// When the bots were last handed a world, ms ([`Self::note_world`]): a bot's shot line is scattered by its error at the
    /// age of that world ([`standin_hitbox::Scatter::OwnPosition`]).
    last_world_ms: Option<u32>,
    /// Each bot shot's scatter as drawn: the world's age, ms, and the offset's flat and height parts, metres
    /// ([`Self::scatter_drawn_line`]).
    pub(crate) scatter_drawn: Vec<(u32, f32, f32)>,
    /// The bullet flies the client's path (`SRP_BENCH_HIT_FLIGHT`, A182; [`Self::nearest_shape_flown`]): muzzle speed, drag and
    /// gravity, each body found where its last step carries it by the time, not where it stood at the shot.
    pub(crate) flight: standin_hitbox::BulletPath,
    /// Whether bodies move as the client's do ([`honest_stand_in`]); the
    /// walker mesh a body in the air bumps into (built at the first jump;
    /// the sight's when the map has none, as the tests' fields); every
    /// jump's landing.
    pub(crate) honest: bool,
    pub(crate) walls: Option<Arc<mapdata::RayTree>>,
    /// The walls' horizontal cross-sections for the capsule rule ([`standin_capsule`]), built at the first move.
    pub(crate) sections: Option<Arc<standin_capsule::Sections>>,
    /// The ground of the floors bodies stand on, by face material and slope ([`standin_slide::Grounds`]), built at the first need.
    pub(crate) grounds: Option<standin_slide::Grounds>,
    /// What the bodies slid ([`standin_slide::Slides`]).
    pub(crate) slides: standin_slide::Slides,
    pub(crate) landings: Vec<Landing>,
    /// The height the bodies gained, by way, against what the client's body can climb ([`standin_climb`]).
    pub(crate) climbs: standin_climb::Climbs,
    /// Every press of a quick-use key ([`standin_heal::press_keys`]), and the
    /// bodies' pools and drugs in the worlds of the last two seconds
    /// ([`Game::seen_at`]).
    pub(crate) drug_log: Vec<standin_heal::DrugPress>,
    /// [A217] Every drug a bullet stopped (patch 84, [`standin_heal::stop_on_bullet`]).
    pub(crate) drug_stops: Vec<standin_heal::DrugStop>,
    pub(crate) seen: VecDeque<(u32, Vec<standin_heal::Seen>)>,
    /// The bear traps placed, and what befell them ([`standin_traps`]).
    pub(crate) traps: standin_traps::Traps,
}

/// The soak map: the 80 x 40 m field (a wall across its middle up to
/// z = 25), side 0 spawning at x = 5, side 1 at x = 75, their containers
/// near their spawns and three batteries between.
pub(crate) fn soak_world() -> Arc<World> {
    soak_world_with(&[])
}

/// A container's use box as the maps have them: a metre over its use
/// point (`Container::use_point`), about 2 m by 1.7 m by 1.3 m.
pub(crate) fn use_box(position: Vec3) -> mapdata::Shape {
    mapdata::Shape {
        kind: mapdata::ShapeKind::Box,
        center: position + USE_BOX_UP,
        rotation: mapdata::Rotation::IDENTITY,
        half: Vec3::new(1.0, 0.85, 0.65),
    }
}

/// [`soak_world`] with `solids` (more triangles) in its geometry.
pub(crate) fn soak_world_with(solids: &[mapdata::Triangle]) -> Arc<World> {
    super::tactics::tests::field_with_solids(solids, |map| {
        let container = |team: i32, id: i32, x: f32, z: f32| Container {
            position: Vec3::new(x, 0.0, z),
            team,
            id,
            use_shapes: vec![use_box(Vec3::new(x, 0.0, z))],
        };
        map.containers = vec![container(0, 0, 12.0, 30.0), container(1, 1, 68.0, 30.0)];
        map.stations = vec![mapdata::project::Station::at(Vec3::new(40.0, 0.0, 33.0)), mapdata::project::Station::at(Vec3::new(30.0, 0.0, 5.0))];
        map.battery_spawners = [(40.0, 33.0), (25.0, 12.0), (55.0, 12.0)]
            .iter()
            .map(|&(x, z)| BatterySpawner {
                position: Vec3::new(x, 0.0, z),
                item: Vec3::new(x, 0.3, z),
                layer: "default".into(),
            })
            .collect();
    })
}

/// A place whose every life starts on a point of its own, not on a spawn point of its team: the stand-in camper on his spot
/// (`SRP_BENCH_CAMPER_START=spot`); and how long its next life waits after the respawn, ms: [A239b] his walk from a spawn to that
/// point (`SRP_BENCH_CAMPER_ARRIVE=live`), else 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlacedStart {
    pub(crate) place: Place,
    pub(crate) at: Vec3,
    pub(crate) walk_ms: u32,
}

impl Game {
    /// [A239b] The wait after the respawn of `place` for its walk to its own start point ([`PlacedStart`]), ms; 0 for any other.
    pub(crate) fn placed_walk_ms(&self, place: Place) -> u32 {
        self.placed_start.filter(|s| s.place == place).map_or(0, |s| s.walk_ms)
    }

    /// The respawn delay after the death of `place`, ms: the mode's time times `1 + the radio's modifier` if the kit it died in carries
    /// the radio, the time itself if not.
    pub(crate) fn respawn_ms_of_body(&self, place: Place) -> u32 {
        let (time_s, modifier) = self.respawn_rule.unwrap_or_else(|| {
            // A mission's config is Team Deathmatch's, but for its rule.
            let as_in_tdm = self.tickets.is_some() || self.lone.is_some() || self.mission.is_some();
            (if as_in_tdm { RESPAWN_TDM_S } else { RESPAWN_BATTERIES_S }, RADIO_MODIFIER)
        });
        let body = &self.bodies[place];
        let carries = body.radio.get(body.heal.kit()).copied().unwrap_or(true);
        respawn_ms_of(time_s, if carries { modifier } else { 0.0 })
    }

    /// Which of each bot's three kits carry the radio, from the profiles (by place): a profile whose kit has no `respawn_booster`
    /// pocket waits the whole time. A place with no profile keeps the radio in every kit (today's bots', all of which carry one).
    pub(crate) fn set_radio_kits(&mut self, profiles: &[survarium::v026g::match_msgs::static_info::MatchProfile]) {
        for (body, profile) in self.bodies.iter_mut().zip(profiles) {
            let Some(pockets) = crate::v026g::bots::pockets::ProfilePockets::of_profile(profile, true) else {
                continue;
            };
            for (k, kit) in pockets.kits().iter().enumerate().take(3) {
                body.radio[k] = kit.iter().flatten().any(|pocket| pocket.name == "respawn_booster");
            }
        }
    }

    /// What each bot's kits wear against a zone's hits, from the profiles (by place), as the live server prices its bots
    /// (`game::zone_armour_of`: the kit's items and its skills' modifiers, Resistance and `anomaly_damage`): the routed zones
    /// ([`Self::zone_tick_routed`]) hurt a body through the armour of the kit it is in.
    pub(crate) fn set_zone_armours(&mut self, profiles: &[survarium::v026g::match_msgs::static_info::MatchProfile]) {
        for (body, profile) in self.bodies.iter_mut().zip(profiles) {
            body.zone_armour = (0..profile.kits.len()).map(|kit| Arc::new(crate::v026g::game::zone_armour_of(profile, kit))).collect();
        }
    }

    /// The column of `place`'s crew in a count of two columns; the first for a place with no body.
    pub(crate) fn column(&self, place: Place) -> usize {
        self.bodies.get(place).map_or(0, |body| body.crew.index())
    }

    /// The frag grenades each bot's three kits hold, by place ([`standin_grenade::Stock`]): the first life's hand is filled at
    /// once. A match that does not call this carries a grenade for every throw.
    pub(crate) fn set_grenade_kits(&mut self, kits: &[[standin_grenade::KitGrenades; 3]]) {
        for (body, kits) in self.bodies.iter_mut().zip(kits) {
            body.grenades = standin_grenade::Stock::of(*kits);
            body.grenades.spawn();
        }
    }

    /// The movement level of each place's body ([`standin_level::levels`]); a place with none keeps the nominal speed.
    pub(crate) fn set_speed_levels(&mut self, levels: &[Option<f32>]) {
        for (body, level) in self.bodies.iter_mut().zip(levels) {
            if let Some(level) = *level {
                body.speed_level = level;
            }
        }
    }

    /// The drugs each bot's own profile holds ([`standin_heal::Heal::of_profile`]), by place: the first life's slots are filled
    /// at once. A match that does not call this has the standard kit's, all in store as the old profiles had it.
    pub(crate) fn set_heal_kits(&mut self, profiles: &[survarium::v026g::match_msgs::static_info::MatchProfile]) {
        for (body, profile) in self.bodies.iter_mut().zip(profiles) {
            body.heal = standin_heal::Heal::of_profile(profile);
            body.heal.spawn();
        }
    }

    /// A match of two teams, each place's team (0 or 1) in `teams`.
    pub(crate) fn new(
        world: Arc<World>,
        teams: &[u8],
        seed: u64,
        tickets: Option<u32>,
        timed: Option<super::standin_timed::TimedRule>,
    ) -> Self {
        Self::seated(world, &Seat::of_teams(teams), seed, tickets, timed, None)
    }

    /// A match of `seats`; lone players' by the rule `lone`.
    pub(crate) fn seated(
        world: Arc<World>,
        seats: &[Seat],
        seed: u64,
        tickets: Option<u32>,
        timed: Option<super::standin_timed::TimedRule>,
        lone: Option<super::standin_ffa::LoneRule>,
    ) -> Self {
        let containers = world
            .map
            .containers
            .iter()
            .map(|c| (Side::of_byte(c.team as u8), c.use_point()))
            .collect();
        // Timed batteries start with none lying about.
        let batteries = if timed.is_some() {
            Vec::new()
        } else {
            world
                .map
                .battery_spawners
                .iter()
                .map(|s| Lying::Free(s.item, 0))
                .collect()
        };
        let gun = Arms::fallback().primary.0;
        let body = |Seat { side, crew }| Body {
            gun,
            recoil: Recoil::new(kick_of(gun.item)),
            cadence: Cadence::default(),
            mirror: None,
            side,
            crew,
            feet: Vec3::ZERO,
            node: None,
            yaw: 0.0,
            client_walk: ([0.0, 0.0], false),
            use_ray: None,
            pitch: 0.0,
            scale: pitch_scale(),
            blend: Blend::default(),
            calm: body::Calm::default(),
            landing_walk: None,
            keys: 0,
            held: None,
            hit_dead: false,
            jump_due: None,
            health: 1.0,
            pools: standin_damage::Pools::default(),
            stock: standin_weapon::Stock::new(standin_weapon::Fill::guess(bench_tier(), gun)),
            stamina: {
                let _kit = super::team_kit::scope(side);
                standin_stamina::Stamina::new(0, bench_tier(), gun.item)
            },
            alive: false,
            dead_at: 0,
            spawned: 0,
            shield: standin_protection::Shield::default(),
            radio: [true; 3],
            zone_armour: Vec::new(),
            carrying: None,
            rung_battery: None,
            artefact: None,
            drawn_at: 0,
            moved: 0.0,
            air_until: 0,
            flight: None,
            step_m: 0.0,
            step_vec: Vec3::ZERO,
            lift_since: None,
            kept: None,
            client: None,
            colliding_with_player: false,
            client_air: false,
            client_fall_from: None,
            client_press: None,
            past_edge_down: None,
            slide_mps: None,
            legs: [0.5; 2],
            leg_hit_at: [None; 2],
            leg_wounds: [None; 2],
            last_hit: 0,
            received: 0.0,
            stagger: standin_stagger::Stagger::default(),
            aim_out_until: 0,
            speed_level: 1.0,
            target: None,
            spread: bench_spread::Spread::default(),
            zone_spell: None,
            zone_prev_off: false,
            zone_ys: [f32::NEG_INFINITY; 20],
            why_now: 0,
            heal: standin_heal::Heal::new(),
            rest: standin_heal::Rest::FULL,
            grenades: standin_grenade::Stock::Unlimited,
            trap: standin_traps::Rig::default(),
        };
        let mut game = Self {
            kin: Kinematics::default(),
            sprint_gates: stand_in_sprint_gates(),
            bodies: seats.iter().map(|&seat| body(seat)).collect(),
            batteries,
            containers,
            stats: vec![(0, 0, 0); seats.len()],
            last_kills: vec![0; seats.len()],
            deaths: srp_validate::world::death_block::Table::NONE,
            points: [0, 0],
            tickets: tickets.map(|t| [t, t]),
            timed,
            research: None,
            hunt: None,
            mission: None,
            lone,
            inputs: vec![VecDeque::new(); seats.len()],
            kits: vec![None; seats.len()],
            history: VecDeque::new(),
            hurts: VecDeque::new(),
            recent_hits: VecDeque::new(),
            staminas: VecDeque::new(),
            tick: 0,
            rng: Rng::new(seed),
            damage: standin_damage::Model::default(),
            shots: 0,
            hits: 0,
            shots_hits: vec![(0, 0); seats.len()],
            accuracy_counts: vec![Default::default(); seats.len()],
            put_in: Vec::new(),
            team_hit_shots: Vec::new(),
            team_hits: 0,
            jumps_pressed: 0,
            jumps_refused: 0,
            team_kills: 0,
            team_hit_pains: Vec::new(),
            walled: 0,
            walled_by: [0; 2],
            walled_through_by: [0; 2],
            cover_hits_by: [0; 2],
            cover_kills_by: [0; 2],
            pierce_stats: Default::default(),
            pierce: true,
            hidden_by: [0; 2],
            hidden: 0,
            metric_rays: 0,
            delivered: [0, 0],
            stolen: 0,
            drops: [0, 0],
            zone_deaths: 0,
            zone_hp: 0.0,
            zone_routed: false,
            zone_intensity: false,
            zone_last_hit: std::collections::HashMap::new(),
            zone_pool_lost: [0.0; 4],
            zone_pool_deaths: [0; 4],
            fields: standin_fields::FieldGen::from_env(&world, seed),
            zone_spells: Vec::new(),
            zone_notes: Vec::new(),
            took_from: Vec::new(),
            take_alongs: Vec::new(),
            carry_m: 0.0,
            carry_ticks: 0,
            thieves: Vec::new(),
            carrier_kills: Vec::new(),
            carry_kill_lines: Vec::new(),
            kill_log: Vec::new(),
            kills_all: Vec::new(),
            team_kill_log: Vec::new(),
            kill_with: KillWith::Gun,
            hit_log: Vec::new(),
            stolen_marks: Vec::new(),
            stolen_drops: Vec::new(),
            stolen_log: Vec::new(),
            taken: 0,
            took: vec![None; seats.len()],
            taken_killed: 0,
            use_line: false,
            take_m: BATTERY_M,
            use_ray_m: mapdata::stands::USE_RAY_M,
            respawn_rule: None,
            protection: None,
            protection_counts: standin_protection::Counts::default(),
            untakeable: 0,
            put_ms: bench_settings().number("SRP_BENCH_PUT_MS")
                .unwrap_or(PUT_MS),
            body_block_m: bench_settings().number("SRP_BENCH_BODY_BLOCK_M").filter(|&m: &f32| m > 0.0),
            putting: vec![None; seats.len()],
            put_presses: Vec::new(),
            put_in_log: Vec::new(),
            camp_m: None,
            camper: None,
            flank_only: None,
            camp_done: false,
            camp_ended: None,
            placed_start: None,
            nudge: None,
            nudged: 0,
            shot_facts: Vec::new(),
            kick_pairs: Vec::new(),
            kick_ticks: Vec::new(),
            spread: false,
            gates: bench_spread::ClientGates::default(),
            aim_sway: crate::v026g::bots::recoil::ClientSway::Absent,
            swayed: [(0, 0.0); 2],
            volume: HitVolume::Disc,
            shot_origins: vec![standin_hitbox::ShotOrigin::Reckoned; seats.len()],
            last_world_ms: None,
            scatter_drawn: Vec::new(),
            flight: standin_hitbox::BulletPath::Instant,
            honest: honest_stand_in(),
            walls: None,
            sections: None,
            grounds: None,
            slides: standin_slide::Slides::default(),
            landings: Vec::new(),
            climbs: standin_climb::Climbs::default(),
            drug_log: Vec::new(),
            drug_stops: Vec::new(),
            seen: VecDeque::new(),
            traps: standin_traps::Traps::default(),
            world,
        };
        if game.lone.is_some() {
            game.spawn_lone(&(0..seats.len()).collect::<Vec<_>>());
        } else {
            for place in 0..seats.len() {
                game.spawn(place);
            }
        }
        game
    }

    /// Lone players `due` at this tick spawn, each where the free-for-all's rule puts him ([`super::standin_ffa::LoneRule::choose`]).
    fn spawn_lone(&mut self, due: &[Place]) {
        let living: Vec<Vec3> = self.bodies.iter().filter(|body| body.alive).map(|body| body.feet).collect();
        let tick = self.tick;
        let rule = self.lone.as_mut().expect("a match of lone players");
        let starts = rule.choose(due, &living, tick);
        for (&place, start) in due.iter().zip(starts) {
            let feet = self.floor_of_spawn(start.at, start.at);
            self.revive(place, feet, start.yaw);
        }
    }

    /// The dead lone players whose respawn is due spawn. All of a tick at once: the rule keeps those of one tick apart.
    fn respawn_lone(&mut self, tick: u32) {
        let due: Vec<Place> = (0..self.bodies.len())
            .filter(|&place| !self.bodies[place].alive && tick >= self.bodies[place].dead_at + self.respawn_ms_of_body(place))
            .collect();
        if !due.is_empty() {
            self.spawn_lone(&due);
        }
    }

    /// A body of a team spawns, on a free point of its team's; a mission's player at the mission's own.
    pub(crate) fn spawn(&mut self, place: Place) {
        if let Some(point) = self.mission.as_ref().and_then(|mission| mission.start_of(place)) {
            return self.begin_life_at(place, point);
        }
        let side = i32::from(self.bodies[place].side.byte());
        let spawns: Vec<Vec3> = self
            .world
            .map
            .spawns
            .iter()
            .filter(|s| s.team == side)
            .map(|s| s.position)
            .collect();
        // Where a map has no point of its team, nobody comes in by himself: a mission's map says of no team where it begins.
        if spawns.is_empty() && self.placed_start.is_none() {
            return;
        }
        // The game's respawn rule gives a spawning place a free point of its team and spawns it ON the point (`select_respawn_points` 0x3171D0: a point whose
        // two check volumes meet no body, taken in the rule's random order; 1,809 live bodies in their first 3 s: median 0.01 m from a point, 8 of 1,801 on a
        // point another team-mate stood on, 0 of 790 pairs within 1 m). The bench does too (`SRP_BENCH_SPAWN_POINTS=random` keeps the old draw: a random point of the team with replacement and 2 m of jitter). The old draw is
        // not what puts bots on each other: the overlap in a life's first 10 s is the same with either (A175).
        let (point, at) = if let Some(PlacedStart { at: spot, .. }) = self.placed_start.filter(|s| s.place == place) {
            (spot, spot)
        } else if spawn_on_free_points() {
            let free: Vec<Vec3> = spawns
                .iter()
                .copied()
                .filter(|&s| {
                    !self.bodies.iter().enumerate().any(|(other, b)| {
                        other != place && b.alive && b.feet.distance_xz(s) < SPAWN_FREE_M && (b.feet.y - s.y).abs() < 2.0
                    })
                })
                .collect();
            let pool = if free.is_empty() { &spawns } else { &free };
            let point = pool[self.rng.below(pool.len())];
            (point, point)
        } else {
            let point = spawns[self.rng.below(spawns.len())];
            (point, point + Vec3::new(self.rng.range(-2.0, 2.0), 0.0, self.rng.range(-2.0, 2.0)))
        };
        // Off by up to 2 m, but only onto a floor a walk from a spawn gets
        // to and back from: the offset can land on a floor below or beside
        // the spawn that no way leaves (Rudnya: 0.7 % of offsets, one spawn
        // 12 %), where the game never puts a body (it spawns on the point).
        let feet = self.floor_of_spawn(at, point);
        // Facing the other side.
        let yaw = if side == 0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 };
        self.revive(place, feet, yaw);
    }

    /// The floor a spawn at `at` stands on, and where it is there: one a walk gets to and back from, else the floor of `point`.
    pub(super) fn floor_of_spawn(&self, at: Vec3, point: Vec3) -> (Option<NodeId>, Vec3) {
        let grid = &self.world.grid;
        let node = grid
            .locate(at, 3.0)
            .filter(|&n| grid.reached(n) && grid.returns(n))
            .or_else(|| grid.locate(point, 3.0));
        (node, node.map_or(at, |n| grid.position(n)))
    }

    /// `place` lives again, on the floor `(node, feet)`, looking along `yaw`, with everything of a new life.
    pub(super) fn revive(&mut self, place: Place, (node, feet): (Option<NodeId>, Vec3), yaw: f32) {
        let tick = self.tick;
        let tier = self.damage.tier;
        let body = &mut self.bodies[place];
        // The team's kit switches (`SRP_BENCH_UPGRADES_ONLY`): its arms, ammo and stamina rates are built under them.
        let _kit = super::team_kit::scope(body.side);
        body.feet = feet;
        body.node = node;
        body.yaw = yaw;
        body.pitch = 0.0;
        body.blend = Blend::default();
        body.calm = body::Calm::default();
        body.landing_walk = None;
        body.held = None;
        body.hit_dead = false;
        body.jump_due = None;
        body.health = 1.0;
        body.pools = standin_damage::Pools::default();
        body.legs = [0.5; 2];
        body.leg_hit_at = [None; 2];
        body.leg_wounds = [None; 2];
        body.last_hit = 0;
        body.stagger.reset();
        body.flight = None;
        body.client = None;
        body.colliding_with_player = false;
        body.client_air = false;
        body.client_fall_from = None;
        body.client_press = None;
        body.step_m = 0.0;
        body.step_vec = Vec3::ZERO;
        body.zone_spell = None;
        body.zone_prev_off = false;
        body.zone_ys = [f32::NEG_INFINITY; 20];
        body.alive = true;
        body.spawned = tick;
        if let Some(rule) = &self.protection {
            body.shield = rule.spawn(body.side, tick);
        }
        body.carrying = None;
        body.heal.spawn();
        body.grenades.spawn();
        body.rest = standin_heal::Rest::FULL;
        // Weapon 1 in hand afresh.
        body.gun = Arms::fallback().primary.0;
        body.recoil = Recoil::new(kick_of(body.gun.item));
        body.cadence = Cadence::default();
        body.spread.reset();
        body.stock.spawn(fill_of(&self.kits, place, body.gun, tier));
        body.stamina.spawn(tick, tier, body.gun.item);
        self.race_spawned(place);
    }

    /// Where the game's bullet starts, from the bots' own function
    /// ([`super::view::eye_height`]) at the body's pace and view.
    pub(crate) fn eye(body: &Body) -> Vec3 {
        let speed = body.step_m / TICK_S;
        let pitch = body.view_elevation();
        let up = super::view::eye_height(body.keys & key::CROUCH != 0, speed, pitch);
        body.feet + Vec3::new(0.0, up, 0.0)
    }

    pub(crate) fn chest(body: &Body) -> Vec3 {
        let up = if body.keys & key::CROUCH != 0 {
            0.8
        } else {
            1.3
        };
        body.feet + Vec3::new(0.0, up, 0.0)
    }

    /// An input a bot of `bots` made, to its body's queue, with what the shot it may be has in sight and in hand.
    pub(crate) fn take_input(&mut self, bots: &Bots, made: &Made) {
        self.take_input_of(Some(bots), made.place, made.time, &made.input);
    }

    /// The input of `place` for the tick `time`, to its body's queue. A player, whom none of `bots` plays, has the bots' fallback gun.
    pub(crate) fn take_input_of(&mut self, bots: Option<&Bots>, place: Place, time: u32, input: &PlayerInput) {
        let r = input.rotation;
        let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
        let bot = bots.and_then(|bots| bots.bots[place].as_ref());
        let target = bot.and_then(|bot| bot.reflex.target());
        let gun = bot.map_or(Arms::fallback().primary.0, |bot| bot.reflex.held_gun());
        self.inputs[place].push_back((time, input.actions, turn, target, gun));
    }

    /// One tick: each weapon's kick moves on, each body takes its input
    /// (the world of the tick shows it, before the move; a downward turn
    /// is taken off the kick first), then moves; shots, uses, drops,
    /// deaths, respawns.
    pub(crate) fn step(&mut self) {
        self.tick += TICK_MS;
        let tick = self.tick;
        self.put_in.clear();
        self.team_hit_shots.clear();
        self.catch_tick();
        self.hunt_tick();
        self.mission_tick();
        self.race_kits();
        let n = self.bodies.len();
        let mut pressed = vec![0u32; n];
        let mut released = vec![0u32; n];
        // The use ray of this tick: the view and the eye the tick before left, before this tick's kick, turn and keys.
        for body in &mut self.bodies {
            body.use_ray = Some((Self::eye(body), Self::use_dir(body)));
        }
        for body in &mut self.bodies {
            body.recoil.update(tick);
        }
        let tier = self.damage.tier;
        // Where the bodies stood at the start of the tick, for the enemy block (`body_block_m`).
        let mut standing: Vec<(Vec3, Side, bool)> = if self.body_block_m.is_some() {
            self.bodies.iter().map(|b| (b.feet, b.side, b.alive)).collect()
        } else {
            Vec::new()
        };
        let mut suicides = Vec::new();
        for (place, queue) in self.inputs.iter_mut().enumerate() {
            while let Some(&(at, keys, turn, target, gun)) = queue.front() {
                if at > tick {
                    break;
                }
                assert_eq!(at, tick, "an input for a tick already played");
                queue.pop_front();
                let body = &mut self.bodies[place];
                pressed[place] = keys & !body.keys;
                standin_heal::press_keys(body, place, pressed[place], tick, &mut self.drug_log);
                let mut jump = false;
                if pressed[place] & key::JUMP != 0 {
                    self.jumps_pressed += 1;
                    // A leg's wound refuses it ([`Body::leg_damage`]: the client's gate is the wound, not the pool), and so
                    // does a bar under its cost or the low flag (nothing is spent then).
                    if body.leg_damage(tick).at(tick) == super::super::legs::LegGate::Free && body.stamina.jump() {
                        if self.honest {
                            jump = true;
                        } else {
                            body.air_until = tick + STAND_IN_AIR_MS;
                        }
                    } else {
                        self.jumps_refused += 1;
                    }
                }
                released[place] = body.keys & !keys;
                // The suicide bit (24): the game's own hit on the player's own head, the first input that has it.
                if pressed[place] & key::SUICIDE != 0 && body.alive {
                    suicides.push(place);
                }
                body.keys = keys;
                body.target = target;
                if body.alive && let Some(hunt) = self.hunt.as_mut() {
                    hunt.given(place, keys, turn, tick);
                }
                // Arms Race: the gun its client put in its hands, whatever the bot takes it to hold; drawn when it is another.
                let gun = match self.lone.as_mut().map(|lone| &mut lone.goal) {
                    Some(super::standin_ffa::Goal::Race(rule)) => {
                        rule.count_stale_gun(place, keys, gun);
                        let held = rule.arms_of(place).primary.0;
                        if held.item != body.gun.item {
                            body.drawn_at = tick + draw_ms(held);
                        }
                        held
                    }
                    Some(super::standin_ffa::Goal::Kills { .. } | super::standin_ffa::Goal::Catch(_)) | None => gun,
                };
                // Another weapon taken, or a reload: no kick.
                if gun.item != body.gun.item {
                    let _kit = super::team_kit::scope(body.side);
                    body.gun = gun;
                    body.recoil = Recoil::new(kick_of(gun.item));
                    // [A307] The client's kick takes the kit's recoil modifier (`SRP_BENCH_CLIENT_KIT_RECOIL`, off for now).
                    if bench_settings().is_on("SRP_BENCH_CLIENT_KIT_RECOIL") {
                        body.recoil.scaled(gun.recoil_scale);
                    }
                    body.recoil.update(tick);
                    body.cadence = Cadence::default();
                    body.spread.reset();
                    body.stock.switch(fill_of(&self.kits, place, gun, tier));
                    body.stamina.switch(tier, gun.item);
                } else if pressed[place] & key::RELOAD != 0 {
                    body.recoil.reset();
                    body.stock.reload_key(tick);
                }
                body.yaw += turn.0;
                let taken = body.recoil.turn(turn.1);
                body.pitch = (body.pitch + turn.1 + taken).clamp(-1.0, 1.0);
                // The honest stand-in's jump: the keys and the facing at
                // the press pick its clip and way; in the air only the
                // air control steers (`SRP_BENCH_STAND_IN_AIR`).
                let late = super::standin_jump::stand_in_previous_step_input();
                if late && jump && body.alive && body.node.is_some() && body.flight.is_none() && !body.client.is_some_and(|c| c.flying()) {
                    let staggered = body.last_hit != 0 && tick < body.last_hit + STAND_IN_STAGGER_MS;
                    // [2e] With the client's sprint gates, a busy weapon or the sights coming down take the sprint jump too.
                    let gated = self.sprint_gates && (body.stock.busy() || (keys & key::AIM == 0 && tick < body.aim_out_until));
                    body.jump_due = Some((tick, keys, body.yaw, body.step_m / TICK_S, !body.carries_a_load() && !staggered && !gated));
                } else if jump && body.alive && body.node.is_some() && body.flight.is_none() {
                    let staggered =
                        body.last_hit != 0 && tick < body.last_hit + STAND_IN_STAGGER_MS;
                    let gated = self.sprint_gates && (body.stock.busy() || (keys & key::AIM == 0 && tick < body.aim_out_until));
                    let may_sprint = !body.carries_a_load() && !staggered && !gated;
                    let (clip, dir) = jump_of(keys, body.yaw, body.step_m / TICK_S, may_sprint);
                    let u = press_draw(tick, place);
                    let prepare = if std::ptr::eq(clip, &SPRINT_CLIP) {
                        (SPRINT_PREPARE_MS * u, SPRINT_PREPARE_M * u)
                    } else {
                        (0.0, 0.0)
                    };
                    body.flight = Some(Flight {
                        at: tick,
                        from: body.feet,
                        dir,
                        clip,
                        prepare,
                        base: None,
                        fall: None,
                        air: [0.0; 2],
                        carry: [0.0; 2],
                        arc: client_clip(keys, body.step_m / TICK_S, may_sprint),
                        speed: body.step_m / TICK_S,
                        flown: super::standin_jump::controller_flight(
                            &self.world.grid,
                            body.kept,
                            body.feet,
                            keys,
                            body.step_m / TICK_S,
                            body.carried_level(),
                            may_sprint,
                        ),
                        kept_fall: false,
                    });
                }
            }
        }
        // [A318] The jumps pressed a tick ago under the client's order take off now, from where the press tick's walk left them.
        for (place, body) in self.bodies.iter_mut().enumerate() {
            // A press of this tick waits for the next; one older than a tick is dropped.
            let Some((at, keys, yaw, speed, may_sprint)) = body.jump_due.filter(|due| due.0 < tick) else { continue };
            body.jump_due = None;
            if at + TICK_MS != tick || !body.alive || body.node.is_none() || body.flight.is_some() || body.client.is_some_and(|c| c.flying()) {
                continue;
            }
            // [body physics S2] A forward press of a shared-model body flies by that body (the client's flight, from where the press
            // tick's step left it); a side or back press goes on to the clip below.
            // [jump start] Its speed is `speed`, the move of the step ending a tick before the press (player+334h when
            // `player_logic_stand_jump_state::initialize` 0x337040 reads it at 0x33705A): the jump state is in force for the press
            // tick's own step (its sprint flag is down), so that step is not the one read. The census of 116 traced jumps
            // (`notes-jump-state.md` §8.3): that step gives the traced kind in 116 of 116, the press tick's own step in 114.
            let level = body.carried_level();
            if super::standin_jump::stand_in_client_body()
                && self.world.grid.has_client_walker()
                && let Some(client) = body.client.as_mut()
            {
                let keys = if may_sprint { keys } else { keys & !key::SPRINT };
                let kin = client_body::Kin { level, legs_broken: false };
                let (leg, frame) = (mapdata::controller::jump::Leg::Left, mapdata::controller::jump::SPRINT_FIRST_AIR_FRAMES[0]);
                if client.press_forward(keys, speed, kin, leg, frame).is_ok() {
                    super::standin_jump::client_moves::count(super::standin_jump::client_moves::Kind::Flown);
                    body.client_press = Some((at, body.feet, keys, body.yaw, speed, body.step_m / TICK_S));
                    continue;
                }
                super::standin_jump::client_moves::count(super::standin_jump::client_moves::Kind::Clip);
            }
            let (clip, dir) = jump_of(keys, yaw, speed, may_sprint);
            let u = press_draw(at, place);
            let prepare = if std::ptr::eq(clip, &SPRINT_CLIP) { (SPRINT_PREPARE_MS * u, SPRINT_PREPARE_M * u) } else { (0.0, 0.0) };
            body.flight = Some(Flight {
                at,
                from: body.feet,
                dir,
                clip,
                prepare,
                base: None,
                fall: None,
                air: [0.0; 2],
                carry: [0.0; 2],
                arc: client_clip(keys, speed, may_sprint),
                // [A364] The press tick's last move (player +0x334): the short jump's carry.
                speed,
                // [stand-in jump] The client's own flight from where the press tick's walk left the body (the reckoning's press, after
                // that tick's step): its kept controller, the press's keys, and player+334h when the jump state starts ([jump start]:
                // `speed`, the step ending a tick before the press, not `body.step_m`, the press tick's own step; the reckoning's
                // `FlownJump::pressed` reads the same step).
                flown: super::standin_jump::controller_flight(
                    &self.world.grid,
                    body.kept,
                    body.feet,
                    keys,
                    speed,
                    level,
                    may_sprint,
                ),
                kept_fall: false,
            });
        }
        // A death, a ticket, the battery dropped, and the respawn of the mode: as the game's, no one's kill.
        for place in suicides {
            self.kill(place, place, Kill::Own, tick);
        }
        if self.walls.is_none() && (self.bodies.iter().any(|b| b.flight.is_some()) || (stand_in_edge() && stand_in_fall())) {
            let walker = self.world.map.walker_triangles();
            self.walls = Some(if walker.is_empty() {
                self.world.sight.clone()
            } else {
                Arc::new(mapdata::RayTree::build(&walker))
            });
        }
        for (body, &pressed) in self.bodies.iter_mut().zip(&pressed) {
            if body.alive {
                body.spread.tick(body.gun, body.keys, pressed, tick, TICK_S);
            }
        }
        self.record();
        self.protect(tick);
        self.trap_place(&released, tick);
        self.trap_tick(tick);
        self.camp(tick, &mut pressed);
        // The shots of the tick leave from where the world of the tick
        // shows the bodies, before this tick's move (a bullet starts at
        // the world's position of its own tick, PROVEN live: 0.08 +-0.03
        // tick of travel, `fact-own-eye.md` 4), as `lead_own` reckons.
        self.shoot(tick);
        let mut segs: Vec<standin_capsule::Seg> = Vec::new();
        // The enemy pairs the block put back this tick (the body, the enemy in its way): both are flagged after the moves.
        let mut contacts: Vec<(usize, usize)> = Vec::new();
        for place in 0..n {
            if self.camper.is_some_and(|(p, _)| p == place) {
                continue;
            }
            if !self.bodies[place].alive {
                let respawn = self.respawn_ms_of_body(place) + self.placed_walk_ms(place);
                // Lone players respawn together, after every body's move (`respawn_lone`); Artifact Hunt's before the step (`hunt_tick`).
                if self.lone.is_none() && self.hunt.is_none() && self.may_respawn(place) && tick >= self.bodies[place].dead_at + respawn {
                    self.spawn(place);
                }
                continue;
            }
            let body = &mut self.bodies[place];
            // [legs] A leg's wound ends at its end; its pool stays as it is and regenerates by the client's rule (0.03 / s up to
            // 20 % of 0.5, `standin_damage::regenerate`). An empty leg was put back to a full 0.5 before.
            for wound in &mut body.leg_wounds {
                if wound.is_some_and(|end| tick >= end) {
                    *wound = None;
                }
            }
            standin_heal::advance(body, tick);
            let mut level = body.carried_level();
            if standin_stagger::model_on() {
                // [A364 P11] The client takes the stagger off the factor (`F = 1 + S4 - stagger`), not as a share of it.
                level = (level - body.stagger.share(tick)).max(0.0);
            } else if body.last_hit != 0 && tick < body.last_hit + STAND_IN_STAGGER_MS {
                level *= STAND_IN_STAGGER;
            }
            // A body whose legs a trap took does not sprint and walks slower
            // ([`standin_traps`]).
            let caught = body.trap.slowed(tick);
            if caught {
                level *= standin_traps::SLOW;
            } else if stand_in_legs() {
                // [A313] The client's legs term of the speed factor (the leg's speed node 0x32A9C0, `notes-speed.md`): -0.1 a leg
                // under 20 % of its pool, -0.2 a leg at 0. A trap's catch is both legs at 0 already ([`standin_traps::SLOW`], 0.6).
                level *= stand_in_legs_factor(body.legs);
            }
            // A carrier cannot sprint: the sprint check asks the item in
            // hand, and the battery's answer is no (0x397C20), PROVEN; seen
            // in 0x60aeff4f, the owner held sprint carrying at 3.35 m/s.
            // A body with the low flag set, or over its capacity, walks at
            // its walk speed with the sprint keys held; the bar is spent on
            // the keys all the same.
            // [A318] The client moves a tick with the input before the one it takes on that tick (`kin.step_input`).
            let prev = super::standin_jump::stand_in_previous_step_input();
            let (moving, moving_yaw) = match (prev, body.held) {
                (true, Some(held)) => held,
                _ => (body.keys, body.yaw),
            };
            body.held = prev.then_some((body.keys, body.yaw));
            // [A364 P11] A leg's `leg_damage` affect (8 s) takes the sprint as it takes the jump: `can_sprint` 0x2DBF40 (PROVEN,
            // `docs/notes/stagger_and_legs.md`), and what the bench's worlds show the bots. [legs] Both legs' take the move too
            // (`legs::LegGate::keys`, the bots' port: F42).
            let gate = body.leg_damage(tick).at(tick);
            let leg_affect = gate != super::super::legs::LegGate::Free;
            let moving = gate.keys(moving);
            let mut keys = if body.carries_a_load() || caught || leg_affect || !body.stamina.may_sprint() {
                moving & !key::SPRINT
            } else {
                moving
            };
            // [2e] The client's `can_sprint` (`SRP_BENCH_STAND_IN_SPRINT=client`, [`stand_in_sprint_gates`]): a reload takes the sights
            // down and the sprint, a busy weapon, a stagger and the sights' time after AIM went up take the sprint.
            if self.sprint_gates {
                if moving & key::AIM != 0 {
                    body.aim_out_until = tick + body.stock.aim_ms();
                }
                if body.stock.reloading() {
                    keys &= !(key::AIM | key::SPRINT);
                }
                if body.stock.busy() || body.stagger.share(tick) > 1e-5 || (keys & key::AIM == 0 && tick < body.aim_out_until) {
                    keys &= !key::SPRINT;
                }
            }
            // [A364 P10] The client's sprint state, for the bar (`player_stamina::tick` 0x329790 spends only in it): the newest input's
            // keys (the flag is one input ahead of the walk vector), `can_sprint` letting them (no carrier, no trap, the flag clear,
            // and with the client's gates no reload, busy weapon, stagger or aim's way out), and not in a jump: the state ends at the
            // jump's PRESS (a JUMP new against the input before) and the jump state holds it off through the air. [A364 P11] JUMP merely
            // held is no exit (`sprint_predicate` 0x2FBC90 does not test it): a carry holding the press keys after the landing
            // sprints again.
            let refused = self.sprint_gates
                && (body.stock.reloading()
                    || body.stock.busy()
                    || body.stagger.share(tick) > 1e-5
                    || (body.keys & key::AIM == 0 && tick < body.aim_out_until));
            let sprint_state = Kinematics::sprints(body.keys)
                && !body.carries_a_load()
                && !caught
                && !leg_affect
                && body.stamina.may_sprint()
                && !refused
                && !(body.keys & key::JUMP != 0 && moving & key::JUMP == 0)
                && body.flight.is_none()
                && !body.client.is_some_and(|c| c.flying())
                && tick >= body.air_until;
            // [landing walk] The tick after a flown jump's landing walks at the jump's travel, its keys aside.
            let target = match body.landing_walk.take() {
                Some(travel) => [travel, 0.0],
                None => self.kin.target_local(keys, level),
            };
            let flies = body.flight.is_some() || body.client.is_some_and(|client| client.flying());
            let calm = if flies { None } else { body.calm.step(keys, level, &mut body.blend, &self.kin) };
            let local = calm.unwrap_or_else(|| body.blend.tick(target, self.kin.blend_ticks));
            // [A364 P11] The client's step cap (`max_speed` 0x2DC010 in 0x2D9060: the sprint's 5.0 x F in the sprint state, else the
            // walk's 3.5 x F), not in a jump: a change of F (a stagger, a released sprint) reaches a gait at its cap at once, and the
            // 0.3 s blend only the gaits under it and the way back (PROVEN, `docs/notes/stagger_and_legs.md`: walking forward 0.664 of
            // the speed on the step ending 50-99 ms after the hit). With the client's sprint gates ([`stand_in_sprint_gates`]).
            let local = if self.sprint_gates && body.flight.is_none() && tick >= body.air_until {
                use mapdata::controller::speed::{Gait, Heading, Stance, cap};
                let gait = if sprint_state { Gait::Sprint } else { Gait::Move { stance: Stance::Stand, heading: Heading::Forward, aiming: false } };
                let most = cap(gait, level);
                let len = local[0].hypot(local[1]);
                if len > most { [local[0] * most / len, local[1] * most / len] } else { local }
            } else {
                local
            };
            let v = to_world(local, moving_yaw);
            body.client_walk = ([v[0] * TICK_S, v[1] * TICK_S], sprint_state);
            let to = Vec3::new(
                body.feet.x + v[0] * TICK_S,
                body.feet.y,
                body.feet.z + v[1] * TICK_S,
            );
            if let Some(node) = body.node {
                let grid = &self.world.grid;
                let before = body.feet;
                self.climbs.alive_ticks += 1;
                if !self.honest {
                    let (mut node, mut feet, _) = slide(grid, node, body.feet, to);
                    // In the air, walking into a floor the jump clears: up
                    // on it (once a jump).
                    if tick < body.air_until
                        && feet.distance_xz(to) > 1e-3
                        && let Some(up) = stand_in_jump(grid, node, feet, to, standing_jump())
                    {
                        node = up;
                        feet = grid.position(up);
                        body.air_until = 0;
                    }
                    body.node = Some(node);
                    body.feet = feet;
                } else if super::standin_jump::stand_in_client_body() && grid.has_client_walker() && body.flight.is_none() {
                    // [body physics S2] The shared model of the client's body (`client_body::ClientBody`): the newest input's keys as the
                    // client's sprint state and gates let them (above), its walk blend and cap, and its kept controller, which owns the
                    // feet. The lattice only names the node the feet are on (for the rest of the game: zones, traps, records). A body
                    // whose feet another rule moved (a spawn, a nudge) is placed anew where they are.
                    let mut client = match body.client {
                        Some(c) if c.feet().distance_xz(body.feet) <= body::KEPT_SAME_M && (c.feet().y - body.feet.y).abs() <= body::KEPT_SAME_M => c,
                        _ => {
                            super::standin_jump::client_moves::count(super::standin_jump::client_moves::Kind::Placed);
                            client_body::ClientBody::placed(body.feet, body.yaw)
                        }
                    };
                    let held = client;
                    let mut newest = gate.keys(body.keys);
                    if !sprint_state {
                        newest &= !key::SPRINT;
                    }
                    if self.sprint_gates && body.stock.reloading() {
                        newest &= !key::AIM;
                    }
                    let kin = client_body::Kin { level, legs_broken: gate == super::super::legs::LegGate::Stand };
                    let walker = super::standin_jump::GridWalker(grid);
                    let now = client_body::Input { keys: newest, yaw: body.yaw };
                    let t = match calm.filter(|_| !client.flying()) {
                        Some(local) => client.tick_walking(&walker, kin, now, local),
                        None => client.tick(&walker, kin, now),
                    };
                    // An enemy body in the way: the move that closes on it within the two radii is not made (the world sets both back).
                    let blocker = self.body_block_m.and_then(|m| {
                        standing.iter().enumerate().position(|(other, &(at, side, alive))| {
                            other != place
                                && alive
                                && side != body.side
                                && (at.y - body.feet.y).abs() < 1.5
                                && t.feet.distance_xz(at) < m
                                && t.feet.distance_xz(at) < body.feet.distance_xz(at)
                        })
                    });
                    contacts.extend(blocker.map(|other| (place, other)));
                    let blocked = blocker.is_some();
                    if blocked {
                        super::standin_jump::client_moves::count(super::standin_jump::client_moves::Kind::Blocked);
                        client = held;
                    } else {
                        super::standin_jump::client_moves::count(super::standin_jump::client_moves::Kind::Stepped);
                        self.climbs.note(standin_climb::Way::Walk, tick, place, body.side, body.feet, t.feet);
                        let falling = !t.in_jump && client.controller().velocity.y < -CLIENT_FALLING_MS;
                        body.client_fall_from = match (falling, body.client_fall_from) {
                            (true, None) => Some(body.feet),
                            (true, edge) => edge,
                            (false, _) => None,
                        };
                        body.client_air = t.in_jump || falling;
                        if !client.flying()
                            && let Some((at, from, press_keys, yaw, speed, own_step)) = body.client_press.take()
                        {
                            // [body physics S2] The flight's end is the jump's landing for the tallies, as a clip's
                            // (`standin_jump::Landing`: the press's tick, where it came down, the kind; its fall speed when it is not
                            // on the ground, as a clip's free fall).
                            let sprint = client_body::sprints(press_keys) && speed >= mapdata::controller::jump::WALK_CAP_MS * kin.level;
                            let fall_v = (!t.on_ground).then(|| (-client.controller().velocity.y).max(0.0));
                            let way = if sprint { standin_climb::Way::SprintJump } else { standin_climb::Way::ShortJump };
                            self.climbs.note(way, tick, place, body.side, from, t.feet);
                            self.landings.push(super::standin_jump::Landing { place, at, to: t.feet, sprint, fall_v });
                            if super::bench_settings().flag("SRP_BENCH_STAND_IN_JUMP_LOG") {
                                eprintln!(
                                    "stand-in client jump: place {place} pressed {at} at ({:.3}, {:.3}, {:.3}) keys {press_keys:#x} yaw {yaw:.4} speed {speed:.3} (the step ending {}; the press tick's own step {own_step:.3}); down {tick} at ({:.3}, {:.3}, {:.3}), on the ground {}",
                                    from.x, from.y, from.z, at.saturating_sub(TICK_MS), t.feet.x, t.feet.y, t.feet.z, t.on_ground
                                );
                            }
                        }
                        body.feet = t.feet;
                        body.node = grid.locate(t.feet, CLIENT_LOCATE_M).or(Some(node));
                        if let Some(stood) = standing.get_mut(place) {
                            stood.0 = t.feet;
                        }
                    }
                    body.client = Some(client);
                } else if body.flight.is_some() {
                    // Keys held in the air steer it only with `SRP_BENCH_STAND_IN_AIR` (`standin_jump::air_control`).
                    let walls = self.walls.as_deref().expect("built at the press");
                    let took_off = body.flight.map(|f| (f.from, f.base));
                    let sections = stand_in_corner().then(|| {
                        self.sections
                            .get_or_insert_with(|| Arc::new(standin_capsule::Sections::new(&self.world.map.walker_triangles(), grid.body().min_ground_normal_y)))
                            .clone()
                    });
                    let wall = sections.as_deref().map(|sections| standin_jump::JumpWall {
                        sections,
                        hold: stand_in_jump_wall(),
                        ticks: &mut self.climbs.prewalk_ticks,
                        held: &mut self.climbs.prewalk_held,
                    });
                    let walk = Vec3::new(to.x - body.feet.x, 0.0, to.z - body.feet.z);
                    if let Some(landing) = fly(grid, walls, wall, body, place, tick, standin_jump::FlyWalk { heading: moving_yaw, walk }) {
                        if let Some((from, base)) = took_off {
                            // The rise is from the floor the body left (the walk before the jump is the walk's), not from the press.
                            let from = Vec3::new(from.x, base.unwrap_or(from.y), from.z);
                            let way = if landing.sprint { standin_climb::Way::SprintJump } else { standin_climb::Way::ShortJump };
                            self.climbs.note(way, tick, place, body.side, from, landing.to);
                        }
                        self.landings.push(landing);
                    }
                } else {
                    // The client's capsule against the walls (A191): the move the walker mesh lets it make, the lattice walks the rest.
                    let target = if stand_in_corner() {
                        let sections = self.sections.get_or_insert_with(|| {
                            Arc::new(standin_capsule::Sections::new(&self.world.map.walker_triangles(), grid.body().min_ground_normal_y))
                        });
                        let mv = (to.x - body.feet.x, to.z - body.feet.z);
                        let reach = mv.0.hypot(mv.1) + standin_capsule::RADIUS_M + 0.6;
                        sections.near((body.feet.x, body.feet.z), body.feet.y, body.keys & key::CROUCH != 0, reach, &mut segs);
                        let held = standin_capsule::client_move(&segs, (body.feet.x, body.feet.z), mv, standin_capsule::RADIUS_M);
                        standin_capsule::counts::note(&held, mv.0.hypot(mv.1) > 1e-4);
                        Vec3::new(held.to.0, to.y, held.to.1)
                    } else {
                        to
                    };
                    // The rise a walk climbs is the client's step ([`client_step`]), not the grid's: with `capsule_steps` the grid walks
                    // 0.96 m ledges the client's body is held at (A286).
                    let (mut node, mut feet, _) = if stand_in_edge() {
                        let slid = walk_slide(grid, node, body.feet, target);
                        // Past a ledge's edge with no drop link ahead: on, or down, as the client's capsule (`stand_in_fall`).
                        let walls = self.walls.as_deref().filter(|_| stand_in_fall());
                        match walls.and_then(|walls| past_edge(grid, walls, slid.0, slid.1, target)) {
                            Some((n, f)) => {
                                if f.y < grid.position(slid.0).y - grid.body().step {
                                    body.past_edge_down = Some(tick);
                                }
                                (n, f, false)
                            }
                            None => slid,
                        }
                    } else {
                        slide_capped(grid, node, body.feet, target, client_step(grid))
                    };
                    // [A318] A step the lattice has rising or blocked goes as far as the client's own walk tick takes the body
                    // (`WalkGrid::client_step`), the lattice walking to that point: the old reckoning's rule (`kin.client_step = client`).
                    // [A364 P9] With `kept`, every ground step is the client's own controller kept across the body's steps (the
                    // reckoning's kept controller): the lattice walks to where it ends.
                    // [stand-in fidelity] The kept controller's step that left the ground for a floor below ([`body::KeptOff::Left`]):
                    // where it ended and its own rise, for a walk-off that falls by it (`SRP_BENCH_STAND_IN_KEPT_FALL`).
                    let mut kept_left: Option<Vec3> = None;
                    let mut kept_climbed = false;
                    if super::standin_jump::stand_in_kept() {
                        let by = Vec3::new(to.x - body.feet.x, 0.0, to.z - body.feet.z);
                        if let Some(step) = body::kept_step(grid, &mut body.kept, body.feet, by, body::crouch_input(keys, false), sprint_state, body::kept_clock::Of::StandIn) {
                            // [A388 step 2] Where its kept controller leaves the ground (`step_down` finds none under the capsule),
                            // the body leaves its floor there and falls (the walk-off below), not held by the lattice to
                            // `body::SUPPORT_M` past its floor's centre (`SRP_BENCH_STAND_IN_KEPT_EDGE`).
                            let off = (step.airborne && super::standin_jump::stand_in_kept_edge())
                                .then(|| body::kept_off_ground(grid, step.to, body.feet.y))
                                .inspect(|&off| body::kept_edges::count(off));
                            (node, feet, _) = match off {
                                Some(body::KeptOff::Left(down, at)) => {
                                    if super::standin_jump::stand_in_kept_fall() {
                                        kept_left = Some(step.to);
                                    } else {
                                        body.kept = None;
                                    }
                                    (down, at, false)
                                }
                                Some(body::KeptOff::WalkerGround | body::KeptOff::NoFloor | body::KeptOff::NoWalker) | None => {
                                    walk_slide(grid, body.node.unwrap_or(node), body.feet, step.to)
                                }
                            };
                            // [stand-in fidelity] A climb the client's controller made on this step (a sprint up an edge over the client
                            // step, `SRP_BENCH_STAND_IN_KEPT_CLIMB`): the body goes on the floor at the controller's height.
                            if super::standin_jump::stand_in_kept_climb()
                                && let Some(top) = body.kept.map(|kept| kept.height())
                                && let Some((up, at)) = super::standin_jump::kept_climb(grid, step.to, top, feet, step.airborne)
                            {
                                super::standin_jump::kept_moves::count(super::standin_jump::kept_moves::Kind::Climbed);
                                (node, feet) = (up, at);
                                kept_climbed = true;
                            }
                        }
                    } else if super::standin_jump::stand_in_client_step()
                        && (feet.y - body.feet.y > body::STEP_UP_RISE_M || feet.distance_xz(target) > body::CLIENT_BLOCKED_M)
                    {
                        let by = Vec3::new(target.x - body.feet.x, 0.0, target.z - body.feet.z);
                        if by.x.hypot(by.z) > 1e-4
                            && let Some((from, end)) = grid.client_step(body.feet, by)
                        {
                            let walked = Vec3::new(body.feet.x + end.x - from.x, body.feet.y, body.feet.z + end.z - from.z);
                            (node, feet, _) = walk_slide(grid, body.node.unwrap_or(node), body.feet, walked);
                        }
                    }
                    // The client's sprint lift: a sprint run held at the face of a low top is carried up it.
                    let pushing = keys & key::SPRINT != 0 && keys & key::FORWARD != 0 && feet.distance_xz(to) > 1e-3;
                    if !pushing {
                        if let Some((_, rise)) = body.lift_since.take() {
                            lift_count(rise, LiftOutcome::Released);
                        }
                    } else if body.lift_since.is_none() && stand_in_lift() {
                        let rise = lift_probe(grid, node, feet, to);
                        if body.step_m / TICK_S >= LIFT_MIN_SPEED_MS {
                            body.lift_since = Some((tick, rise));
                        } else if rise.is_some() {
                            lift_count(rise, LiftOutcome::SlowContact);
                        }
                    }
                    let mut lifted = kept_climbed;
                    if let Some((since, rise)) = body.lift_since
                        && tick >= since + LIFT_HOLD_MS
                    {
                        match lift_check(grid, node, feet, to) {
                            Ok(up) => {
                                lift_count(rise, LiftOutcome::Made);
                                lifted = true;
                                node = up;
                                feet = grid.position(up);
                            }
                            Err(NoLift::NoLink) => lift_count(rise, LiftOutcome::NoLink),
                            Err(NoLift::TooHigh) => lift_count(rise, LiftOutcome::TooHigh),
                            Err(NoLift::TopShort) => lift_count(rise, LiftOutcome::TopShort),
                        }
                        body.lift_since = None;
                    }
                    // An enemy body in the way: the move that closes on it within the two radii is not made.
                    let blocker = self.body_block_m.and_then(|m| {
                        standing.iter().enumerate().position(|(other, &(at, side, alive))| {
                            other != place
                                && alive
                                && side != body.side
                                && (at.y - body.feet.y).abs() < 1.5
                                && feet.distance_xz(at) < m
                                && feet.distance_xz(at) < body.feet.distance_xz(at)
                        })
                    });
                    contacts.extend(blocker.map(|other| (place, other)));
                    let blocked = blocker.is_some();
                    // A walk off an edge (the move ends a step or more down, not a lift): with `SRP_BENCH_STAND_IN_WALKOFF` it falls from
                    // where the walk took it, keeping the walk's speed across (`standin_jump::stand_in_walk_off`), instead of being put
                    // on the floor below in one tick.
                    let walk_off = !blocked
                        && !lifted
                        && standin_jump::stand_in_walk_off()
                        && self.walls.is_some()
                        && feet.y < body.feet.y - grid.body().step;
                    if walk_off {
                        standin_jump::walk_off_started();
                        let carry = [(target.x - body.feet.x) / TICK_S, (target.z - body.feet.z) / TICK_S];
                        // [stand-in fidelity] Left by its kept controller: it falls by it, from where that controller's step ended.
                        let kept_fall = kept_left.is_some() && body.kept.is_some();
                        if kept_fall {
                            super::standin_jump::kept_moves::count(super::standin_jump::kept_moves::Kind::FallStarted);
                        }
                        body.flight = Some(Flight {
                            at: tick,
                            from: body.feet,
                            dir: [0.0, 0.0],
                            clip: &SHORT_CLIP,
                            prepare: (0.0, 0.0),
                            base: Some(body.feet.y),
                            fall: Some(0.0),
                            air: [0.0; 2],
                            carry,
                            arc: None,
                            speed: 0.0,
                            flown: None,
                            kept_fall,
                        });
                        body.feet = match (kept_left.filter(|_| kept_fall), body.kept) {
                            (Some(end), Some(kept)) => Vec3::new(end.x, kept.height(), end.z),
                            _ => Vec3::new(target.x, body.feet.y, target.z),
                        };
                        if let Some(stood) = standing.get_mut(place) {
                            stood.0 = body.feet;
                        }
                    } else if !blocked {
                        let way = if lifted { standin_climb::Way::Lift } else { standin_climb::Way::Walk };
                        self.climbs.note(way, tick, place, body.side, body.feet, feet);
                        body.node = Some(node);
                        body.feet = feet;
                        if let Some(stood) = standing.get_mut(place) {
                            stood.0 = feet;
                        }
                    }
                    // A step its kept controller left the ground on that started no fall by it: the controller is let go, as before.
                    if kept_left.is_some() && !body.flight.is_some_and(|f| f.kept_fall) {
                        body.kept = None;
                    }
                }
                body.step_m = body.feet.distance_xz(before);
                body.step_vec = Vec3::new(body.feet.x - before.x, 0.0, body.feet.z - before.z);
                body.moved += body.step_m;
                // C14: the ground the client slides a body off, counted when the body stands still, and slid down with
                // `SRP_BENCH_STAND_IN_SLIDE=on` (the client's still test is on the body's speed: no move key and slower than STILL_MS).
                let moving = body.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0;
                let still = !moving && body.step_m / TICK_S < standin_climb::STILL_MS;
                if body.flight.is_none()
                    && tick >= body.air_until
                    && let (Some(node), Some(walls)) = (body.node, self.walls.as_ref())
                {
                    let walker = || self.world.map.walker_triangles();
                    let ground = self
                        .grounds
                        .get_or_insert_with(|| standin_slide::Grounds::new(&walker(), walls.clone()))
                        .at(node, body.feet);
                    if still {
                        self.climbs.still.note(ground);
                    }
                    body.slide_mps = match ground {
                        Some(ground) if standin_slide::stand_in_slide() && ground.slides(still || body.slide_mps.is_some()) => {
                            let speed = body.slide_mps.unwrap_or(0.0) + standin_slide::gain_mps(ground);
                            let step = standin_slide::slide_step(&self.world.grid, node, body.feet, speed);
                            self.slides.note(body.slide_mps.is_none(), body.feet, step.map(|(_, feet)| feet));
                            step.map(|(to, feet)| {
                                body.node = Some(to);
                                body.feet = feet;
                                speed
                            })
                        }
                        _ => None,
                    };
                }
                if body.carrying.is_some() || body.artefact.is_some() {
                    self.carry_m += body.step_m;
                    self.carry_ticks += 1;
                }
            }
            let sprint_keys = Kinematics::sprints(body.keys);
            body.stamina.tick(tick, sprint_state, sprint_keys);
        }
        for (a, b) in contacts {
            self.bodies[a].colliding_with_player = true;
            self.bodies[b].colliding_with_player = true;
        }
        if self.lone.is_some() {
            self.respawn_lone(tick);
        }
        standin_damage::regenerate(&self.damage, &mut self.bodies, tick);
        self.strikes(tick);
        self.use_and_drop(&pressed);
        self.catch_keys(&pressed);
        self.hunt_keys(&pressed);
        self.mission_deaths();
        self.resupply(&pressed);
        if let Some((m, next)) = self.nudge
            && tick >= next
        {
            self.nudge = Some((m, next + NUDGE_EVERY_MS));
            self.nudge_one(m, tick);
        }
        // Timed batteries: the game's rule.
        let placed = self.batteries.len();
        if let Some(at) = self.timed.as_mut().and_then(|timed| timed.tick(tick, placed)) {
            self.batteries.push(Lying::Free(at, 0));
        }
        // Research: the game's rule on the bodies the tick left, its scores the points.
        if let Some(rule) = self.research.as_mut() {
            let bodies = self.bodies.iter().map(|body| {
                body.alive.then_some(super::standin_research::Living {
                    side: body.side,
                    feet: body.feet,
                    crouched: body.keys & key::CROUCH != 0,
                })
            });
            rule.tick(bodies, tick, TICK_MS);
            self.points = rule.scores();
        }
    }

    /// A lying battery, the next in turn, moved `m` on its floor (`nudge`).
    pub(crate) fn nudge_one(&mut self, m: f32, tick: u32) {
        let lying: Vec<usize> = (0..self.batteries.len())
            .filter(|&b| matches!(self.batteries[b], Lying::Free(..)))
            .collect();
        if lying.is_empty() {
            return;
        }
        let k = (tick / NUDGE_EVERY_MS) as usize;
        let battery = lying[k % lying.len()];
        let Lying::Free(at, mask) = self.batteries[battery] else {
            return;
        };
        let grid = &self.world.grid;
        let a = k as f32 * 2.4;
        let to = Vec3::new(at.x + m * a.cos(), at.y, at.z + m * a.sin());
        let (Some(from_floor), Some(to_floor)) = (grid.locate(at, 0.6), grid.locate(to, 0.6)) else {
            return;
        };
        let (from_floor, to_floor) = (grid.position(from_floor), grid.position(to_floor));
        if to_floor.distance_xz(to) > 0.3 || (to_floor.y - from_floor.y).abs() > 0.5 {
            return;
        }
        let up = at.y - from_floor.y;
        self.batteries[battery] = Lying::Free(Vec3::new(to.x, to_floor.y + up, to.z), mask);
        self.nudged += 1;
    }

    /// The camping carrier (`camp_m`): the first of team 0's carriers
    /// within `camp_m` of his container becomes him; he presses no use
    /// (and `step` does not move him) until he dies or no longer carries.
    pub(crate) fn camp(&mut self, tick: u32, pressed: &mut [u32]) {
        let Some(camp_m) = self.camp_m else {
            return;
        };
        if let Some((place, began)) = self.camper {
            let body = &self.bodies[place];
            if body.alive && body.carrying.is_some() {
                pressed[place] &= !key::USE;
                return;
            }
            self.camp_ended = Some((began, tick, !body.alive));
            self.camper = None;
            self.camp_done = true;
        }
        if self.camp_done {
            return;
        }
        let Some(&(_, home)) = self.containers.iter().find(|(side, _)| *side == Side::FIRST) else {
            return;
        };
        if let Some(place) = (0..self.bodies.len()).find(|&p| {
            let body = &self.bodies[p];
            body.alive
                && body.side == Side::FIRST
                && body.carrying.is_some()
                && body.feet.distance_xz(home) <= camp_m
        }) {
            self.camper = Some((place, tick));
            pressed[place] &= !key::USE;
        }
    }

    /// Shots, each along the view (the base pitch and the kick) and each
    /// kicking it: a hit on the nearest chest within 0.45 m of the ray, a
    /// teammate's too (the game has friendly fire).
    pub(crate) fn shoot(&mut self, tick: u32) {
        for shooter in 0..self.bodies.len() {
            let carrying = self.bodies[shooter].carrying.is_some() || self.battery_in_hands(shooter);
            let body = &mut self.bodies[shooter];
            body.stock.tick(tick, body.keys, body.alive);
            let held = body.alive
                && body.keys & key::FIRE != 0
                && !carrying
                && tick >= body.drawn_at
                && body.stock.may_fire(tick)
                && !body.spread.gated(tick, self.gates);
            // The rest of a burst ends with the body.
            if !body.alive {
                body.cadence = Cadence::default();
            }
            let mut times = Vec::new();
            body.cadence
                .tick(tick, held, Repeat::of(body.gun), body.gun.shot_ms(), |t| times.push(t));
            // [counts only] Why the trigger was not down for the weapon this tick (`kick_gap`'s `REFUSALS`).
            let why = if !body.alive {
                1
            } else if body.keys & key::FIRE == 0 {
                2
            } else if carrying {
                3
            } else if tick < body.drawn_at {
                4
            } else {
                body.stock.why_not(tick).unwrap_or(8)
            };
            let mut fired = 0u8;
            for at in times {
                if self.bodies[shooter].stock.fired(at) {
                    self.shot(shooter, at);
                    fired = fired.saturating_add(1);
                }
            }
            if let Some((_, counted)) = self.bodies[shooter].mirror
                && (fired > 0 || counted > 0)
            {
                self.kick_ticks.push(fight_tally::KickTick { shooter, tick, fired, counted, why });
            }
        }
    }

    /// The line of a shot: its origin and direction. **The one place a shot line is scattered.** The view's direction
    /// is turned by the weapon's cone (`SRP_BENCH_SPREAD`), as the game's `get_dispersed_bullet_direction` turns
    /// it; with the whole hit cut on ([`HitVolume::Boxes`] with a [`standin_hitbox::Scatter`]) a bot's origin is moved
    /// off its eye: by one draw of the bots' own-position error at the age of their last world
    /// ([`standin_hitbox::own_position_offset`]), or by the Gaussian of the diagnosis. A client's (`shooter` of
    /// [`standin_hitbox::ShotOrigin::Own`]) starts at its eye, as the game's bullet does, its offset drawn all the same so
    /// that the bots' draws stay as they were. The origin is where the hit tests start their rays; the eye stays where
    /// the bullet starts for the world's blocking. With the old disc, nothing moves and nothing is drawn beyond the cone.
    pub(crate) fn shot_line(&mut self, shooter: Place, eye: Vec3, dir: Vec3, cone: f32) -> (Vec3, Vec3) {
        let dir = if self.spread {
            bench_spread::deflect(dir, cone, &mut self.rng)
        } else {
            dir
        };
        let HitVolume::Boxes { scatter: Some(scatter) } = self.volume else {
            return (eye, dir);
        };
        let age_ms = self.world_age_ms();
        let offset = match scatter {
            standin_hitbox::Scatter::OwnPosition => {
                let rng = &mut self.rng;
                standin_hitbox::own_position_offset(age_ms, || rng.unit())
            }
            standin_hitbox::Scatter::Gaussian { sigma_m } => {
                // Two Gaussian offsets across the line (Box-Muller from two draws): along the horizontal across it
                // and along the line's own up.
                let u1 = self.rng.unit().max(1e-9);
                let u2 = self.rng.unit();
                let radius = sigma_m * (-2.0 * u1.ln()).sqrt();
                let angle = std::f32::consts::TAU * u2;
                let side = dir.cross(Vec3::Y);
                let side = if side.length() < 1e-4 {
                    Vec3::new(1.0, 0.0, 0.0)
                } else {
                    side * (1.0 / side.length())
                };
                let up = side.cross(dir);
                side * (radius * angle.cos()) + up * (radius * angle.sin())
            }
        };
        match self.shot_origins.get(shooter).copied().unwrap_or_default() {
            standin_hitbox::ShotOrigin::Reckoned => {
                self.scatter_drawn.push((age_ms, offset.x.hypot(offset.z), offset.y));
                (eye + offset, dir)
            }
            standin_hitbox::ShotOrigin::Own => (eye, dir),
        }
    }

    /// The bots were handed a world at `at_ms`: their shots' scatter is drawn at its age from then on.
    pub(crate) fn note_world(&mut self, at_ms: u32) {
        self.last_world_ms = Some(at_ms);
    }

    /// The age of the bots' last world now, ms (since the match began before the first).
    fn world_age_ms(&self) -> u32 {
        self.tick.saturating_sub(self.last_world_ms.unwrap_or(0))
    }

    /// The match's line of the bots' scatter as drawn: the shots, the world's age and the offset's flat part by quantile, and
    /// the share at [`standin_hitbox::TAIL_M`] or more. None with no scattered shot.
    pub(crate) fn scatter_drawn_line(&self) -> Option<String> {
        if self.scatter_drawn.is_empty() {
            return None;
        }
        let q = |mut v: Vec<f32>, p: f32| {
            v.sort_by(f32::total_cmp);
            v[((v.len() - 1) as f32 * p).round() as usize]
        };
        let ages: Vec<f32> = self.scatter_drawn.iter().map(|&(a, _, _)| a as f32).collect();
        let flats: Vec<f32> = self.scatter_drawn.iter().map(|&(_, f, _)| f).collect();
        let heights: Vec<f32> = self.scatter_drawn.iter().map(|&(_, _, h)| h.abs()).collect();
        let tail = flats.iter().filter(|&&f| f >= standin_hitbox::TAIL_COUNT_M).count();
        Some(format!(
            "bench hit scatter drawn: {} bot shots; world age P10/P50/P90 {:.0}/{:.0}/{:.0} ms; flat offset P50/P75/P90/P95 \
             {:.3}/{:.3}/{:.3}/{:.3} m, {:.1} % at {} m or more; height P50/P90 {:.3}/{:.3} m",
            flats.len(),
            q(ages.clone(), 0.1),
            q(ages.clone(), 0.5),
            q(ages, 0.9),
            q(flats.clone(), 0.5),
            q(flats.clone(), 0.75),
            q(flats.clone(), 0.9),
            q(flats.clone(), 0.95),
            100.0 * tail as f32 / flats.len() as f32,
            standin_hitbox::TAIL_M,
            q(heights.clone(), 0.5),
            q(heights, 0.9),
        ))
    }

    /// `place` stands for a client (the stand-in human, the stand-in camper): its shot lines start at its eye
    /// ([`standin_hitbox::ShotOrigin::Own`]).
    pub(crate) fn set_shot_origin(&mut self, place: Place, origin: standin_hitbox::ShotOrigin) {
        if let Some(slot) = self.shot_origins.get_mut(place) {
            *slot = origin;
        }
    }

    /// One shot of `shooter` at `at` ms (within the tick).
    pub(crate) fn shot(&mut self, shooter: Place, at: f32) {
        self.shots += 1;
        self.shots_hits[shooter].0 += 1;
        // [patch 179] A gun's shot ends the shooter's protection (`standin_protection.rs`); counted when it still protected.
        let tick = self.tick;
        let shield = &mut self.bodies[shooter].shield;
        if shield.factor(tick) > 0.0 {
            self.protection_counts.ended_by_shot += 1;
        }
        shield.fired();
        let body = &self.bodies[shooter];
        let eye = Self::eye(body);
        // [A241] Down the sights an automatic's shot leaves toward the larger yaw of the view by the client's aim sway, as the
        // live bullets do (`recoil::AIM_SWAY_DEG`).
        let sway_deg = if self.aim_sway == crate::v026g::bots::recoil::ClientSway::Live && crate::v026g::bots::recoil::sways(body.gun) {
            body.spread.aimed_ms(body.keys, at).map_or(0.0, crate::v026g::bots::recoil::aim_sway_deg)
        } else {
            0.0
        };
        if sway_deg > 0.0 {
            let swayed = &mut self.swayed[body.crew.index()];
            swayed.0 += 1;
            swayed.1 += sway_deg;
        }
        let body = &self.bodies[shooter];
        let [fx, fz] = forward(body.yaw + sway_deg.to_radians());
        let pitch = body.view_elevation();
        let (c, s) = (pitch.cos(), pitch.sin());
        let dir = Vec3::new(fx * c, s, fz * c);
        let kick = body.recoil.kick();
        let top = kick.top(self.rng.unit());
        let (gun, keys) = (body.gun, body.keys);
        let truth = body.recoil.y();
        let mirror = body.mirror.map(|m| m.0);
        self.bodies[shooter].recoil.shot_with(at, top, 0.0, super::recoil::hold_of(keys));
        let (aim_state, cone) = self.bodies[shooter].spread.shot(gun, keys, at, self.gates);
        let view_dir = dir;
        let (origin, dir) = self.shot_line(shooter, eye, dir, cone);
        let tick = self.tick;
        let body = &self.bodies[shooter];
        // A shot at the bot's target with nothing of him showing
        // (`aimpoint`'s parts), or whose ray meets the world short of
        // him.
        if let Some(target) = body.target.map(|t| &self.bodies[t])
            && target.alive
        {
            let before = super::aimpoint::rays_cast();
            let crouched = target.keys & key::CROUCH != 0;
            let crew = body.crew.index();
            if !super::aimpoint::shows(eye, super::aimpoint::BodyAt { feet: target.feet, crouched, yaw: target.yaw }, &self.world.sight, || true) {
                self.hidden += 1;
                self.hidden_by[crew] += 1;
            }
            let reach = (Self::chest(target) - eye).length() - 0.5;
            if self.world.sight.ray_cast(eye, dir, reach).is_some() {
                self.walled += 1;
                self.walled_by[crew] += 1;
                let kept = self.cover_flight(shooter, eye, dir, reach).share;
                if kept > DamageShare::NONE {
                    self.walled_through_by[crew] += 1;
                }
                self.pierce_stats.borrow_mut().walled_bands[crew][PierceStats::band(kept)] += 1;
            }
            self.metric_rays += super::aimpoint::rays_cast() - before;
        }
        // What the shot's bullets met: the old disc's nearest chest, or the hit shapes of each pellet's ray.
        let ammo = standin_damage::ammo_of(&self.damage, gun);
        let pellet_cone = standin_damage::pellet_cone_deg(gun, ammo);
        let (disc, boxes) = match self.volume {
            HitVolume::Disc => (self.strike_disc_pellets(shooter, eye, dir, ammo.buck_shot, pellet_cone), Vec::new()),
            HitVolume::Boxes { .. } => (Vec::new(), self.strikes_boxes(shooter, eye, origin, dir, ammo, pellet_cone)),
        };
        // [G35] Every body the disc's pellets met, nearest first, each with its own pellets (1 for a bullet).
        let disc_strikes = disc;
        let disc = disc_strikes.first().map(|&(body, along, _)| (body, along));
        let best: Option<(Place, f32)> = disc.or_else(|| {
            boxes
                .iter()
                .min_by(|a, b| a.along.total_cmp(&b.along))
                .map(|s| (s.body, s.along))
        });
        // The bullet meets a bear trap's cylinder before any body: it is disarmed.
        self.trap_shot(shooter, eye, dir, best.map(|b| b.1), tick);
        let shooter_body = &self.bodies[shooter];
        let side = shooter_body.side;
        let (moving, aimed, crouched) = fight_tally::stance(shooter_body.keys);
        let aimed_at = shooter_body
            .target
            .filter(|&t| self.bodies[t].alive)
            .map(|t| {
                let (d, off) = fight_tally::aim_off(origin, dir, Self::chest(&self.bodies[t]));
                (t, d, off)
            });
        // [counts only] Where the shot line passed the target's chest, for the owner counts' `shot_offsets`.
        let offset = aimed_at.map(|(t, distance, _)| {
            let target = &self.bodies[t];
            super::tallies::shot_offset::ShotOffset::of(
                origin,
                dir,
                Self::chest(target),
                distance,
                super::tallies::shot_offset::ShotClass::of(gun.class()),
                target.keys & key::CROUCH != 0,
            )
        });
        // [counts only] The bullets or pellets fired, those that landed on an enemy and the parts the shapes gave.
        let mut landed = fight_tally::Landed {
            fired: ammo.buck_shot.clamp(1, 255) as u8,
            ..Default::default()
        };
        for &(_, _, pellets) in disc_strikes.iter().filter(|s| self.bodies[s.0].side != side) {
            landed.on_enemy = landed.on_enemy.saturating_add(pellets.min(255) as u8);
        }
        for strike in boxes.iter().filter(|s| self.bodies[s.body].side != side) {
            landed.on_enemy += 1;
            landed.parts[strike.param.part().index()] += 1;
        }
        // [accuracy] The same, as the game's statistics count them.
        {
            let enemy_pellets: Vec<(Place, u32)> = disc_strikes
                .iter()
                .map(|&(body, _, pellets)| (body, pellets))
                .chain(boxes.iter().map(|s| (s.body, 1)))
                .filter(|&(body, _)| self.bodies[body].side != side)
                .collect();
            let counts = &mut self.accuracy_counts;
            counts[shooter].fired += u32::from(landed.fired);
            counts[shooter].hits += u32::from(landed.on_enemy);
            for (body, pellets) in enemy_pellets {
                if let Some(from) = counts[body].received_from.get_mut(shooter) {
                    *from += pellets as f32;
                }
            }
        }
        // The enemy the shot hit: the shooter's target if a bullet landed on it, else the nearest enemy hit.
        let hit = {
            let enemies = || {
                disc_strikes
                    .iter()
                    .map(|&(body, along, _)| (body, along))
                    .chain(boxes.iter().map(|s| (s.body, s.along)))
                    .filter(|&(body, _)| self.bodies[body].side != side)
            };
            aimed_at
                .map(|(t, ..)| t)
                .filter(|&t| enemies().any(|(body, _)| body == t))
                .or_else(|| {
                    enemies()
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(body, _)| body)
                })
        };
        // [counts only] A shooter's first shot of the tick: its kick against the mirror's (a second shot of the tick has the first's).
        if let Some(mirror) = mirror
            && !self.shot_facts.iter().rev().take_while(|f| f.tick == tick).any(|f| f.shooter == shooter)
        {
            self.kick_pairs.push(fight_tally::KickPair {
                shooter,
                tick,
                truth,
                mirror,
                distance: aimed_at.map(|(_, distance, _)| distance),
            });
        }
        self.shot_facts.push(fight_tally::ShotFact {
            shooter,
            tick,
            hit,
            target: aimed_at,
            moving,
            aimed,
            crouched,
            aim_state,
            cone,
            offset,
            rise: aimed_at.map(|(t, ..)| fight_tally::Rise::of(eye, view_dir, Self::chest(&self.bodies[t]))),
            landed,
        });
        match self.volume {
            HitVolume::Disc => {
                // Every body a pellet met takes its own pellets; the shot counts as one hit on an enemy if any landed on one
                // (as `land_boxes`).
                let mut enemy_hit = false;
                for &strike in &disc_strikes {
                    enemy_hit |= self.land_disc(shooter, strike, [eye, dir, view_dir], cone, tick);
                }
                if enemy_hit {
                    self.hits += 1;
                    self.shots_hits[shooter].1 += 1;
                }
            }
            HitVolume::Boxes { .. } => self.land_boxes(shooter, &boxes, [eye, dir, view_dir], cone, tick),
        }
    }

    /// The old rule ([`HitVolume::Disc`]): the nearest body, within 100 m along the line, whose chest the line
    /// passes within [`standin_hitbox::DISC_M`] and sees (a clear line from the eye to the chest, not a clear shot ray).
    /// [G35] [`Self::strike_disc`] for a whole shot: a bullet's one ray; a shotgun's `buck_shot` pellets each turned from
    /// `dir` in the game's pellet cone (`pellet_cone_deg` degrees, [`bench_spread::deflect`]) and met against the disc on
    /// its own. Every body a pellet met, nearest first, with its distance along the line (its nearest pellet's) and how many
    /// pellets met it: each pellet lands on the body it met, as the box model's do. #1895 landed them on the nearest body
    /// alone (a pellet that met a farther body was dropped).
    fn strike_disc_pellets(&mut self, shooter: Place, eye: Vec3, dir: Vec3, buck_shot: u32, cone_deg: f32) -> Vec<(Place, f32, u32)> {
        if buck_shot <= 1 {
            return self.strike_disc(shooter, eye, dir).map(|(body, along)| (body, along, 1)).into_iter().collect();
        }
        let mut struck: Vec<(Place, f32, u32)> = Vec::new();
        for _ in 0..buck_shot {
            let pellet = bench_spread::deflect(dir, cone_deg, &mut self.rng);
            if let Some((body, along)) = self.strike_disc(shooter, eye, pellet) {
                match struck.iter_mut().find(|s| s.0 == body) {
                    Some(s) => {
                        s.1 = s.1.min(along);
                        s.2 += 1;
                    }
                    None => struck.push((body, along, 1)),
                }
            }
        }
        struck.sort_by(|a, b| a.1.total_cmp(&b.1));
        for &(body, along, landed) in &struck {
            log::debug!(
                "stand-in shotgun shot of {shooter} at {}: {landed} of {buck_shot} pellets on {body} at {along:.1} m (cone {cone_deg:.2} deg)",
                self.tick
            );
        }
        struck
    }

    fn strike_disc(&self, shooter: Place, eye: Vec3, dir: Vec3) -> Option<(Place, f32)> {
        let mut best: Option<(Place, f32)> = None;
        for (target, other) in self.bodies.iter().enumerate() {
            if !other.alive || target == shooter {
                continue;
            }
            let to = Self::chest(other) - eye;
            let along = to.dot(dir);
            if along <= 0.0 || along > 100.0 {
                continue;
            }
            let miss = (to - dir * along).length();
            if miss < standin_hitbox::DISC_M
                && best.is_none_or(|(_, d)| along < d)
                && self.world.sight.visible(eye, Self::chest(other))
            {
                best = Some((target, along));
            }
        }
        best
    }

    /// The nearest body hit shape on the ray from `origin` along `dir`, within the stand-in's 100 m, if the
    /// bullet mesh (the world) does not meet the ray from `eye` first (`origin` is `eye` moved across the line
    /// by the position scatter, [`Game::shot_line`]). With [`Game::flight`] the bullet flies instead
    /// ([`Self::nearest_shape_flown`]).
    fn nearest_shape(&self, shooter: Place, eye: Vec3, origin: Vec3, dir: Vec3) -> Option<BoxStrike> {
        if self.flight != standin_hitbox::BulletPath::Instant {
            return self.nearest_shape_flown(shooter, eye, origin, dir);
        }
        let mut best: Option<BoxStrike> = None;
        for (body, other) in self.bodies.iter().enumerate() {
            if !other.alive || body == shooter {
                continue;
            }
            let reach = best.map_or(super::tallies::shot_offset::REACH_M, |b| b.along);
            let hit = standin_hitbox::ray_at_body(
                other.feet,
                forward(other.yaw),
                other.keys & key::CROUCH != 0,
                other.keys & key::AIM != 0,
                origin,
                dir,
                reach,
            );
            if let Some((along, param)) = hit
                && best.is_none_or(|b| along < b.along)
            {
                best = Some(BoxStrike { body, along, param, load: Load { damage: 0.0, pierce: 0.0 }, share: DamageShare::ALL });
            }
        }
        // The bullet goes through the surfaces on the way that its pierce gets through, with the share they leave.
        best.and_then(|b| {
            let line = self.cover_flight(shooter, eye, dir, b.along);
            self.pierce_stats.borrow_mut().strike(&line);
            (line.share > DamageShare::NONE).then_some(BoxStrike { load: line.load, share: line.share, ..b })
        })
    }

    /// [`Self::nearest_shape`] for a bullet in flight (`SRP_BENCH_HIT_FLIGHT`): the client's path
    /// ([`standin_hitbox::bullet_at`]: the muzzle speed, the drag, gravity) in 10 ms steps, each chord tested against the
    /// bodies where their last step carries them at the step's time (the bodies move on at that velocity; the client moves
    /// them tick by tick), the first chord that meets a shape wins; then the world's blocking from the eye to that point
    /// ([`Self::cover_flight`]). The shot's direction is not corrected for the drop: nothing in the bots reads it.
    fn nearest_shape_flown(&self, shooter: Place, eye: Vec3, origin: Vec3, dir: Vec3) -> Option<BoxStrike> {
        const STEP_S: f32 = 0.01;
        let ammo = standin_damage::ammo_of(&self.damage, self.bodies[shooter].gun);
        let end = standin_hitbox::flight_end_s(ammo);
        let (mut t, mut travelled, mut from) = (0.0_f32, 0.0_f32, origin);
        while t < end && travelled < super::tallies::shot_offset::REACH_M {
            let next = (t + STEP_S).min(end);
            let to = standin_hitbox::bullet_at(origin, dir, ammo, next);
            let chord = to - from;
            let length = chord.length();
            if length > 1e-4 {
                let direction = chord * (1.0 / length);
                let mid = (t + next) / 2.0;
                let mut hit: Option<(Place, f32, standin_hitbox::HitParam)> = None;
                for (body, other) in self.bodies.iter().enumerate() {
                    if !other.alive || body == shooter {
                        continue;
                    }
                    let feet = match self.flight {
                        standin_hitbox::BulletPath::FlownBodiesStill => other.feet,
                        _ => other.feet + other.step_vec * (mid / TICK_S),
                    };
                    let reach = hit.map_or(length, |h| h.1);
                    if let Some((along, param)) = standin_hitbox::ray_at_body(
                        feet,
                        forward(other.yaw),
                        other.keys & key::CROUCH != 0,
                        other.keys & key::AIM != 0,
                        from,
                        direction,
                        reach,
                    ) && hit.is_none_or(|h| along < h.1)
                    {
                        hit = Some((body, along, param));
                    }
                }
                if let Some((body, along, param)) = hit {
                    let to_point = from + direction * along - eye;
                    let distance = to_point.length().max(1e-3);
                    let line = self.cover_flight(shooter, eye, to_point * (1.0 / distance), distance);
                    self.pierce_stats.borrow_mut().strike(&line);
                    return (line.share > DamageShare::NONE).then_some(BoxStrike {
                        body,
                        along: travelled + along,
                        param,
                        load: line.load,
                        share: line.share,
                    });
                }
                travelled += length;
            }
            from = to;
            t = next;
        }
        None
    }

    /// `shooter`'s bullet `along` m down the line from `eye`: the client's penetration over the bullet mesh's materials,
    /// the bullet flown from the muzzle ([`mapdata::RayTree::fly`]: the pierce and the damage it has at each wall, what
    /// each crossing takes off). Without [`Self::pierce`], or for a gun the data does not know, the old rule: the
    /// first surface stops it (`ray_cast`, faces within a centimetre of the end included).
    fn cover_flight(&self, shooter: Place, eye: Vec3, dir: Vec3, along: f32) -> mapdata::Followed {
        let sight = &self.world.sight;
        let gun = self.bodies[shooter].gun;
        let flight = standin_damage::flight_of(&self.damage, gun);
        if let Some(flight) = flight.as_ref().filter(|_| self.pierce) {
            return sight.fly(eye, eye + dir * along, flight, 0.0, 0.0);
        }
        let share = if sight.ray_cast(eye, dir, along).is_none() { DamageShare::ALL } else { DamageShare::NONE };
        let load = match &flight {
            Some(flight) if share > DamageShare::NONE => flight(along),
            _ => Load { damage: 0.0, pierce: 0.0 },
        };
        mapdata::Followed {
            share,
            load,
            stopped_by: (share == DamageShare::NONE).then_some(FaceArmor::Unknown),
            crossed: 0,
        }
    }

    /// [`HitVolume::Boxes`]: a bullet is one ray along `dir`; a shotgun's shot is its `buck_shot` pellets, each
    /// its own ray, the shot's direction turned again in the game's pellet cone (`cone_deg`,
    /// `standin_damage::pellet_cone_deg`: the weapon's `base_dispersion` x the ammo's `buck_dispersion`, as the game's
    /// `get_dispersed_buckshot_direction` 0x2E2120 turns it; [G35] the base was left out before, so the pellets flew in
    /// 0.8 to 2.0 times too narrow or wide a cone). One strike per ray that met a body.
    fn strikes_boxes(
        &mut self,
        shooter: Place,
        eye: Vec3,
        origin: Vec3,
        dir: Vec3,
        ammo: &survarium::v026g::damage::AmmoParams,
        cone_deg: f32,
    ) -> Vec<BoxStrike> {
        if ammo.buck_shot <= 1 {
            return self.nearest_shape(shooter, eye, origin, dir).into_iter().collect();
        }
        (0..ammo.buck_shot)
            .filter_map(|_| {
                let pellet = bench_spread::deflect(dir, cone_deg, &mut self.rng);
                self.nearest_shape(shooter, eye, origin, pellet)
            })
            .collect()
    }

    /// The old rule's hit: `shooter`'s shot hit `target` at `along` m; its part drawn by chance, a leg hit by
    /// a hash. `line` is the eye, the shot's direction and the view's.
    /// `strike`: the body hit, its distance along the line and the pellets that met it ([`Self::strike_disc_pellets`]).
    /// Whether it landed on an enemy (the caller counts the shot's hit once, as [`Self::land_boxes`]).
    fn land_disc(&mut self, shooter: Place, strike: (Place, f32, u32), line: [Vec3; 3], cone: f32, tick: u32) -> bool {
        let (target, along, pellets) = strike;
        if !self.hurts(shooter, target, tick) {
            return false;
        }
        let [eye, dir, view_dir] = line;
        let gun = self.bodies[shooter].gun;
        let team_hit = self.bodies[target].side == self.bodies[shooter].side;
        if team_hit {
            self.team_hits += 1;
            self.team_hit_shots.push((shooter, target, eye, dir, cone, view_dir));
        } else {
            self.hit_log.push((tick, shooter, target));
        }
        // [Gap 8] A protected body: the hit dropped whole, or its damage times `1 - factor` (`standin_protection.rs`).
        let Some(scale) = self.protected_scale(target, tick) else {
            return !team_hit;
        };
        let pain_before = self.bodies[target].pools.pain;
        let other = &mut self.bodies[target];
        let before = standin_heal::health_of(other);
        let stamina = standin_damage::hit(&self.damage, other, gun, along, pellets, scale, &mut self.rng, tick);
        standin_heal::stop_on_bullet(other, target, before, tick, &mut self.drug_stops);
        other.stamina.hit(stamina);
        other.last_hit = tick;
        other.received += if team_hit { 0.0 } else { 1.0 };
        other.stagger.hit(tick, standin_stagger::power_of(&self.damage, gun));
        self.settle(shooter, target, team_hit, pain_before, tick);
        !team_hit
    }

    /// [`HitVolume::Boxes`]' hits: every body a bullet or pellet landed on takes them together, each with the
    /// hit box its shape is; a leg shape hurts that leg (once for the shot). The shot counts as one hit on an
    /// enemy if any landed on one. `line` is the eye, the shot's direction and the view's.
    /// [A320 B3g] Whether `shooter`'s hit hurts `target`: always, but for the stand-in camper of an isolated flank test, whom
    /// only a bot on a job's flank hurts.
    pub(crate) fn hurts(&self, shooter: Place, target: Place, tick: u32) -> bool {
        if self.is_held(target) {
            return false;
        }
        self.flank_only != Some(target) || crate::v026g::bots::plays::flank::flanking(shooter, tick)
    }

    fn land_boxes(&mut self, shooter: Place, strikes: &[BoxStrike], line: [Vec3; 3], cone: f32, tick: u32) {
        let [eye, dir, view_dir] = line;
        let Body { gun, side, crew, .. } = self.bodies[shooter];
        let mut bodies: Vec<Place> = Vec::new();
        let mut enemy_hit = false;
        for strike in strikes {
            if bodies.contains(&strike.body) {
                continue;
            }
            let target = strike.body;
            bodies.push(target);
            if !self.hurts(shooter, target, tick) {
                continue;
            }
            let landed: Vec<(standin_hitbox::HitParam, Load)> =
                strikes.iter().filter(|s| s.body == target).map(|s| (s.param, s.load)).collect();
            let through_cover = strikes.iter().any(|s| s.body == target && s.share < DamageShare::ALL);
            let team_hit = self.bodies[target].side == side;
            if team_hit {
                self.team_hits += 1;
                self.team_hit_shots.push((shooter, target, eye, dir, cone, view_dir));
            } else {
                enemy_hit = true;
                self.hit_log.push((tick, shooter, target));
                if through_cover {
                    self.cover_hits_by[crew.index()] += 1;
                }
            }
            // [Gap 8] A protected body: the hit dropped whole, or its damage times `1 - factor` (`standin_protection.rs`).
            let Some(scale) = self.protected_scale(target, tick) else {
                continue;
            };
            let pain_before = self.bodies[target].pools.pain;
            let other = &mut self.bodies[target];
            let before = standin_heal::health_of(other);
            standin_damage::hit_boxes(&self.damage, other, gun, &landed, scale, tick);
            standin_heal::stop_on_bullet(other, target, before, tick, &mut self.drug_stops);
            other.last_hit = tick;
            other.received += if team_hit { 0.0 } else { 1.0 };
            // Every pellet that landed is a bullet of its own.
            other.stagger.hit(tick, standin_stagger::power_of(&self.damage, gun) * landed.len() as f32);
            let was_alive = self.bodies[target].alive;
            self.settle(shooter, target, team_hit, pain_before, tick);
            if through_cover && !team_hit && was_alive && !self.bodies[target].alive {
                self.cover_kills_by[crew.index()] += 1;
            }
        }
        if enemy_hit {
            self.hits += 1;
            self.shots_hits[shooter].1 += 1;
        }
    }

    /// [Gap 8, patch 179] Each living body's tick in its own team's bases (`standin_protection::Rule::tick`).
    fn protect(&mut self, tick: u32) {
        let Some(rule) = &self.protection else {
            return;
        };
        for body in self.bodies.iter_mut().filter(|body| body.alive) {
            rule.tick(&mut body.shield, body.side, body.feet, tick);
        }
    }

    /// [Gap 8] What a hit on `target` at `tick` keeps of its damage (`None`: dropped whole), counted.
    pub(crate) fn protected_scale(&mut self, target: Place, tick: u32) -> Option<f32> {
        let scale = self.bodies[target].shield.scale(tick);
        match scale {
            None => self.protection_counts.dropped += 1,
            Some(scale) if scale < 1.0 => self.protection_counts.scaled += 1,
            Some(_) => {}
        }
        scale
    }

    /// Whether `place` comes back after a death: not when his team is out of tickets, and never a mission's body.
    fn may_respawn(&self, place: Place) -> bool {
        self.tickets.is_none_or(|tickets| tickets[team_of(self.bodies[place].side)] > 0)
            && self.mission.as_ref().is_none_or(|mission| mission.comes_back(place))
    }

    /// After a hit on `target`: a team hit's pain is noted, and a lethal one is a kill.
    fn settle(&mut self, shooter: Place, target: Place, team_hit: bool, pain_before: f32, tick: u32) {
        let lethal = self.bodies[target].health <= 1e-3;
        if team_hit {
            self.team_hit_pains.push((pain_before, lethal));
        }
        if lethal {
            let kind = if team_hit { Kill::Mate } else { Kill::Enemy };
            self.kill(target, shooter, kind, tick);
        }
    }

    /// A lethal hit on `target` at `tick`: he dies of it, unless a mission's squad puts his death off.
    pub(crate) fn kill(&mut self, target: Place, killer: Place, kind: Kill, tick: u32) {
        if !self.squad_puts_off(target, killer) {
            self.dies(target, killer, kind, tick);
        }
    }

    /// `target` dies at `tick`, `killer`'s shot or blast the cause: it
    /// stays where it fell, its battery drops there, the kill is written
    /// down and counted as the kinds of [`Kill`] say, and its team loses a
    /// ticket.
    pub(super) fn dies(&mut self, target: Place, killer: Place, kind: Kill, tick: u32) {
        let killer_feet = self.bodies.get(killer).map(|b| b.feet);
        let other = &mut self.bodies[target];
        other.alive = false;
        other.dead_at = tick;
        if let Some(battery) = other.carrying.take() {
            if self.took[target].is_some_and(|at| tick <= at + TAKEN_KILLED_MS) {
                self.taken_killed += 1;
            }
            self.batteries[battery] = Lying::Free(dropped_at(other.feet), 1 << other.side.byte());
            if kind != Kill::Own {
                self.carrier_kills.push((killer, target));
                let (c, k) = (other.feet, killer_feet.unwrap_or(other.feet));
                self.carry_kill_lines.push(format!(
                    "CARRYKILL t={tick} carrier={target} team={} at=({:.1},{:.1},{:.1}) killer={killer} from=({:.1},{:.1},{:.1}) dist={:.1} carried_ms={}",
                    other.side.byte(),
                    c.x,
                    c.y,
                    c.z,
                    k.x,
                    k.y,
                    k.z,
                    c.distance_xz(k),
                    self.took[target].map_or("-".to_owned(), |at| tick.saturating_sub(at).to_string())
                ));
            }
            if let Some(Some((_, fell @ None))) = self.stolen_marks.get_mut(battery) {
                *fell = Some((tick, false));
                self.stolen_log.push(format!(
                    "{tick} battery {battery} fell at its carrier's death"
                ));
            }
        }
        if kind != Kill::Own {
            self.kill_log.push((tick, killer, target));
        }
        self.kills_all.push((tick, killer, target));
        // The match's kills are counted up to the end of it (`standin_ffa::LoneRule::won`).
        if self.lone.as_ref().is_some_and(|lone| lone.won.is_some()) {
            return;
        }
        self.book_death(target, Some(killer));
        match kind {
            Kill::Mate => {
                self.team_kills += 1;
                self.team_kill_log.push(TeamKill {
                    tick,
                    killer,
                    target,
                    frag: self.kill_with == KillWith::Blast,
                    killer_feet: self.bodies[killer].feet,
                    target_feet: self.bodies[target].feet,
                });
            }
            Kill::Enemy => {
                self.stats[killer].0 += 1;
                self.last_kills[killer] = tick;
                self.stats[killer].2 += 1;
                if let Some(lone) = self.lone.as_mut() {
                    lone.kill(killer, target, self.kill_with, self.stats[killer].0, tick);
                }
                // Research: the invader's kill, by the rule's state before this tick's.
                let sides = (self.bodies[killer].side, self.bodies[target].side);
                if let Some(rule) = self.research.as_mut() {
                    rule.kill(killer, target, sides.0, sides.1);
                }
            }
            Kill::Own => {}
        }
    }

    /// `victim` died at `by`'s hand (its own too), or the world's: its statistics, off its team's tickets, and the table by the game's
    /// own count.
    fn book_death(&mut self, victim: Place, by: Option<Place>) {
        self.stats[victim].1 += 1;
        self.stats[victim].2 = 0;
        if by.is_none_or(|by| by == victim) {
            self.race_died_alone(victim);
        }
        if let Some(tickets) = self.tickets.as_mut() {
            let left = &mut tickets[team_of(self.bodies[victim].side)];
            *left = left.saturating_sub(1);
        }
        let place = |place: Place| u8::try_from(place).ok().and_then(srp_validate::Place::new);
        if let Some(victim) = place(victim) {
            self.deaths.count(victim, srp_validate::world::Death { killer: by.and_then(place), ..Default::default() });
        }
    }

    /// The damage zones' hits on the living, the bench's model of the game's
    /// (`mapdata::Damage`): a body on a floor inside a zone's own shape
    /// (`inside`, marked with no margin) loses the zone's hit a second
    /// ([`Hazard::hit_per_s`], full intensity, before armour) over the tick
    /// while the zone is on (`on`: the bots' zones, their timing); at no
    /// health it dies where it stands and its battery falls there.
    ///
    /// `baked`: the map's zones hurt (`SRP_BENCH_ZONE_DAMAGE=1`); the anomaly fields of the generator
    /// ([`Game::fields`]) hurt whenever it runs, whatever the bots know of them.
    pub(crate) fn zone_tick(&mut self, inside: &Hazards, on: &Hazards, baked: bool) {
        if self.zone_routed {
            return self.zone_tick_routed(inside, on, baked);
        }
        let tick = self.tick;
        // [zones] The interval zones that hit somebody this tick: their clocks restart after the loop.
        let mut struck: Vec<usize> = Vec::new();
        for place in 0..self.bodies.len() {
            let body = &mut self.bodies[place];
            if !body.alive {
                if let Some(spell) = body.zone_spell.take() {
                    self.zone_spells.push(spell.ended(body));
                    self.zone_notes.push(ZoneNote::of(place, &spell, body, None));
                }
                continue;
            }
            let Some(node) = self.world.grid.locate(body.feet, 1.0) else {
                continue;
            };
            let centre = self.body_dose_point(place);
            let now = self.zone_now(node, inside, on, tick);
            let was_off = std::mem::replace(&mut self.bodies[place].zone_prev_off, now.in_shape && !now.any_active);
            let drop_m = {
                let body = &mut self.bodies[place];
                let slot = (tick / 50 % 20) as usize;
                let hi = body.zone_ys.iter().copied().fold(body.feet.y, f32::max);
                body.zone_ys[slot] = body.feet.y;
                hi - body.feet.y
            };
            // [zones] The zones' hit a second where the body stands (`per_baked`: the spells and the log read it) and what
            // lands this tick, as a second's worth (`baked_now`: [`Self::zone_scale`], an interval zone's one hit when its
            // clock lets it).
            let (mut per_baked, mut baked_now) = (0.0, 0.0);
            if baked {
                for zone in inside
                    .zones_at(node)
                    .filter(|zone| on.zones.iter().find(|o| o.zone == zone.zone).is_some_and(|o| o.activity.active(tick)))
                {
                    let (rate, scale) = (self.zone_hit(zone, centre), self.zone_scale(zone, tick));
                    per_baked += rate;
                    baked_now += rate * scale;
                    if Self::zone_fires(zone, scale) {
                        struck.push(zone.zone);
                    }
                }
            }
            let per_live = self.fields.hit_per_s_at(node);
            if self.flank_only == Some(place) {
                continue;
            }
            let body = &mut self.bodies[place];
            let per_s = (per_baked + per_live) * body.heal.toxic_factor(tick);
            let now_s = (baked_now + per_live) * body.heal.toxic_factor(tick);
            if per_s <= 0.0 {
                if let Some(spell) = body.zone_spell
                    && tick >= spell.last + SPELL_GAP_MS
                {
                    self.zone_spells.push(spell.ended(body));
                    self.zone_notes.push(ZoneNote::of(place, &spell, body, None));
                    body.zone_spell = None;
                }
                continue;
            }
            let hit = (now_s * TICK_S).min(body.health.max(0.0));
            if per_live > 0.0 {
                self.fields.stats.hp += hit * per_live / (baked_now + per_live);
            }
            let spell = body.zone_spell.get_or_insert(ZoneSpell {
                start: tick,
                health: body.health,
                lost: 0.0,
                last: tick,
                why: 0,
                restored: false,
                unmarked: false,
                came_on: was_off,
                fixed: now.fixed,
                at: body.feet,
                drop_m,
                zone: now.zone,
            });
            spell.restored |= now.restored;
            spell.unmarked |= now.unmarked;
            spell.why |= body.why_now;
            spell.lost += hit;
            spell.last = tick;
            body.health -= hit;
            self.zone_hp += hit;
            if body.health > 1e-3 {
                continue;
            }
            // What took the rest: the spell, and the enemy hits in it.
            let spell = body.zone_spell.take().expect("just set");
            self.zone_spells.push(spell.ended(body));
            self.zone_notes.push(ZoneNote::of(place, &spell, body, Some(0)));
            eprintln!(
                "  zone death: at {:.1} s, in zones {:.1} s at {:.2} a second, health {:.2} then, \
                 the zones took {:.2}, last enemy hit {}",
                f64::from(tick) / 1000.0,
                f64::from(tick - spell.start) / 1000.0,
                per_s,
                spell.health,
                spell.lost,
                if body.last_hit == 0 {
                    "none this life".to_string()
                } else {
                    format!("{:.1} s before", f64::from(tick - body.last_hit) / 1000.0)
                }
            );
            body.alive = false;
            body.dead_at = tick;
            if let Some(battery) = body.carrying.take() {
                self.batteries[battery] = Lying::Free(dropped_at(body.feet), 1 << body.side.byte());
            }
            self.zone_deaths += 1;
            self.fields.stats.deaths += u32::from(per_live >= per_baked);
            self.book_death(place, None);
        }
        self.restart_zone_clocks(&struck, tick);
    }

    /// The point the client takes a zone's distance at for the body at `place`: its feet (the owner's recordings, 159 of
    /// 159 touching pairs; `owner-5/zone-price-design.md` 1.1, PROVEN).
    fn body_dose_point(&self, place: usize) -> Vec3 {
        self.bodies[place].feet
    }

    /// What the floor `node` is to the damage zones at `tick` ([`ZoneNow`]): `inside` holds the zones' own shapes, `on` the bots' marks and timing.
    fn zone_now(&self, node: NodeId, inside: &Hazards, on: &Hazards, tick: u32) -> ZoneNow {
        let active = |zone: &Hazard| on.zones.iter().find(|o| o.zone == zone.zone).is_some_and(|o| o.activity.active(tick));
        let (mut in_shape, mut any_active, mut fixed, mut unmarked, mut first) = (false, false, true, false, None);
        for zone in inside.zones_at(node) {
            in_shape = true;
            if active(zone) {
                any_active = true;
                first.get_or_insert(zone.zone);
                fixed &= !zone.switches();
                unmarked |= !on.zones_at(node).any(|m| m.zone == zone.zone);
            }
        }
        ZoneNow { restored: !self.world.grid.can_stand(node), unmarked, fixed: any_active && fixed, in_shape, any_active, zone: first }
    }

    /// [zones] How much of `zone`'s hit a second lands at `tick`, as a share of a second over the tick (the zone tick multiplies
    /// by [`TICK_S`]), by the client's `damage_zone_core::hit_objects` 0x319AF0 (PROVEN, `drugs_zones_artefacts.md`; the
    /// zone's `continuous_hit`, its [+13Ch]):
    /// - a continuous zone hits every tick its rate's share (`max_hit x intensity x tick / interval`): 1;
    /// - an interval zone acts only when its last hit + its interval has come (0x319B01..0x319B1B; none before: the first
    ///   on entry), and then hits each body in it once, `max_hit x intensity` (its rate times its interval: `interval / tick`);
    ///   else nothing (0). Its clock is the zone's own ([`Self::zone_last_hit`], [`Self::restart_zone_clocks`]).
    ///
    /// Before, every zone hurt by its rate every tick.
    fn zone_scale(&self, zone: &Hazard, tick: u32) -> f32 {
        match zone.damage.as_ref() {
            Some(damage) if !damage.continuous => {
                let interval = damage.interval_ms.max(1);
                let due = self.zone_last_hit.get(&zone.zone).is_none_or(|&last| last + interval <= tick);
                if due { interval as f32 / 1000.0 / TICK_S } else { 0.0 }
            }
            _ => 1.0,
        }
    }

    /// [zones] Whether `zone` (an interval zone) acts this tick at `scale` ([`Self::zone_scale`]).
    fn zone_fires(zone: &Hazard, scale: f32) -> bool {
        scale > 0.0 && zone.damage.as_ref().is_some_and(|damage| !damage.continuous)
    }

    /// [zones] The interval zones that hit somebody at `tick` take it as their last hit (the zone's `last_hit_time` := now,
    /// 0x319D0E..0x319D15); a zone nobody was in keeps its own.
    fn restart_zone_clocks(&mut self, struck: &[usize], tick: u32) {
        for &zone in struck {
            if self.zone_last_hit.insert(zone, tick) != Some(tick) {
                log::debug!("stand-in zone {zone} hits at {tick} ms (an interval zone: its clock restarts)");
            }
        }
    }

    /// What `zone` takes a second from a body whose dose point ([`Self::body_dose_point`]) is `centre`, before armour: the client's rule under
    /// [`Self::zone_intensity`], else the full hit.
    fn zone_hit(&self, zone: &Hazard, centre: Vec3) -> f32 {
        if self.zone_intensity { zone.hit_rate_at(centre) } else { zone.hit_per_s() }
    }

    /// [`Self::zone_hit`] in the pools that kill under `armour`.
    fn zone_cost(&self, zone: &Hazard, armour: &crate::v026g::bots::zone_cost::ZoneArmour, centre: Vec3) -> crate::v026g::bots::zone_cost::Cost {
        if self.zone_intensity { zone.client_cost_per_s(armour, centre) } else { zone.cost_per_s(armour) }
    }

    /// [`Self::zone_tick`] with the zones' hits going where the client sends them (`zone_cost.rs`): each zone's
    /// hit a second, worked out for the armour the body wears (its kit's, [`Self::set_zone_armours`]), goes to the body, the head, the
    /// infection (no regeneration) and the pain pools; the anomaly fields still hurt the body pool by their raw
    /// hit. A body dies where it stands when any of those pools runs out (the client kills at 0 in each).
    fn zone_tick_routed(&mut self, inside: &Hazards, on: &Hazards, baked: bool) {
        use crate::v026g::bots::zone_cost::Cost;
        let tick = self.tick;
        // [zones] The interval zones that hit somebody this tick: their clocks restart after the loop.
        let mut struck: Vec<usize> = Vec::new();
        for place in 0..self.bodies.len() {
            let body = &mut self.bodies[place];
            if !body.alive {
                if let Some(spell) = body.zone_spell.take() {
                    self.zone_spells.push(spell.ended(body));
                    self.zone_notes.push(ZoneNote::of(place, &spell, body, None));
                }
                continue;
            }
            let Some(node) = self.world.grid.locate(body.feet, 1.0) else {
                continue;
            };
            let armour = body.zone_armour.get(body.heal.kit()).cloned().unwrap_or_default();
            let centre = self.body_dose_point(place);
            let now = self.zone_now(node, inside, on, tick);
            let was_off = std::mem::replace(&mut self.bodies[place].zone_prev_off, now.in_shape && !now.any_active);
            let drop_m = {
                let body = &mut self.bodies[place];
                let slot = (tick / 50 % 20) as usize;
                let hi = body.zone_ys.iter().copied().fold(body.feet.y, f32::max);
                body.zone_ys[slot] = body.feet.y;
                hi - body.feet.y
            };
            // [zones] As [`Self::zone_tick`]: the rate (`baked_cost`) and what lands this tick (`baked_now`).
            let (mut baked_cost, mut baked_now) = (Cost::ZERO, Cost::ZERO);
            if baked {
                for zone in inside
                    .zones_at(node)
                    .filter(|zone| on.zones.iter().find(|o| o.zone == zone.zone).is_some_and(|o| o.activity.active(tick)))
                {
                    let (rate, scale) = (self.zone_cost(zone, &armour, centre), self.zone_scale(zone, tick));
                    baked_cost = baked_cost + rate;
                    baked_now = baked_now + rate * scale;
                    if Self::zone_fires(zone, scale) {
                        struck.push(zone.zone);
                    }
                }
            }
            let per_live = self.fields.hit_per_s_at(node);
            if self.flank_only == Some(place) {
                continue;
            }
            let body = &mut self.bodies[place];
            // The antitoxin halves a toxic hit: the infection pool's.
            let factor = body.heal.toxic_factor(tick);
            let cost = Cost {
                body: baked_cost.body + per_live * factor,
                infection: baked_cost.infection * factor,
                ..baked_cost
            };
            let landing = Cost {
                body: baked_now.body + per_live * factor,
                infection: baked_now.infection * factor,
                ..baked_now
            };
            if cost.most() <= 0.0 {
                if let Some(spell) = body.zone_spell
                    && tick >= spell.last + SPELL_GAP_MS
                {
                    self.zone_spells.push(spell.ended(body));
                    self.zone_notes.push(ZoneNote::of(place, &spell, body, None));
                    body.zone_spell = None;
                }
                continue;
            }
            let per_s = cost.body + cost.head + cost.infection + cost.pain;
            let take = |pool: &mut f32, per_s: f32| {
                let hit = (per_s * TICK_S).min(pool.max(0.0));
                *pool -= hit;
                hit
            };
            let lost = [
                take(&mut body.health, landing.body),
                take(&mut body.pools.head, landing.head),
                take(&mut body.rest.infection, landing.infection),
                take(&mut body.pools.pain, landing.pain),
            ];
            let hit: f32 = lost.iter().sum();
            for (total, each) in self.zone_pool_lost.iter_mut().zip(lost) {
                *total += each;
            }
            if per_live > 0.0 {
                self.fields.stats.hp += lost[0].min(per_live * factor * TICK_S);
            }
            let spell = body.zone_spell.get_or_insert(ZoneSpell {
                start: tick,
                health: body.health,
                lost: 0.0,
                last: tick,
                why: 0,
                restored: false,
                unmarked: false,
                came_on: was_off,
                fixed: now.fixed,
                at: body.feet,
                drop_m,
                zone: now.zone,
            });
            spell.restored |= now.restored;
            spell.unmarked |= now.unmarked;
            spell.why |= body.why_now;
            spell.lost += hit;
            spell.last = tick;
            self.zone_hp += hit;
            let empty = [
                body.health <= 1e-3,
                body.pools.head <= 1e-3,
                body.rest.infection <= 1e-3,
                body.pools.pain <= 1e-3,
            ];
            let Some(which) = empty.iter().position(|&e| e) else {
                continue;
            };
            let spell = body.zone_spell.take().expect("just set");
            self.zone_spells.push(spell.ended(body));
            self.zone_notes.push(ZoneNote::of(place, &spell, body, Some(which as u8)));
            eprintln!(
                "  zone death ({}): at {:.1} s, in zones {:.1} s at {:.2} a second, health {:.2} then, the zones took {:.2}",
                ["body", "head", "infection", "pain"][which],
                f64::from(tick) / 1000.0,
                f64::from(tick - spell.start) / 1000.0,
                per_s,
                spell.health,
                spell.lost,
            );
            body.alive = false;
            body.dead_at = tick;
            if let Some(battery) = body.carrying.take() {
                self.batteries[battery] = Lying::Free(dropped_at(body.feet), 1 << body.side.byte());
            }
            self.zone_deaths += 1;
            self.zone_pool_deaths[which] += 1;
            self.fields.stats.deaths += u32::from(per_live > 0.0 && baked_cost.most() <= 0.0);
            self.book_death(place, None);
        }
        self.restart_zone_clocks(&struck, tick);
    }

    /// The direction of `body`'s use ray: its yaw and the view's elevation, the pitch WITH the weapon's kick. The client's
    /// use ray (`detect_usable_object` 0x2D84C0) runs along the pose's "Item" bone transform (player+44Ch, rows +46Ch and
    /// +47Ch, written only by 0x2DA4B0), whose pitch is `look_pitch` 0x2E0F60 = clamp(the look's pitch + the weapon's kick
    /// +478h, -1, 1): the kick is in it (exe review of #2013).
    /// The eye and the direction `body`'s use ray has this tick: the view the tick before left, kept at the start of the
    /// tick ([`Body::use_ray`]), as the client's ray runs along the pose the frame before computed and `apply_new_input`
    /// tests the use's down edge (0x2D88B1 -> 0x2D8900) before it applies the input's rotation (0x2D89D5 -> 0x2D8AD0; the
    /// exe review of #2013 and #2017). A body no tick has kept one for (a unit test's) uses its view as it is.
    pub(crate) fn use_ray(body: &Body) -> (Vec3, Vec3) {
        body.use_ray.unwrap_or_else(|| (Self::eye(body), Self::use_dir(body)))
    }

    pub(crate) fn use_dir(body: &Body) -> Vec3 {
        let [fx, fz] = forward(body.yaw);
        let (c, s) = { let e = body.view_elevation(); (e.cos(), e.sin()) };
        Vec3::new(fx * c, s, fz * c)
    }

    /// Whether the view's ray from `body`'s eye ([`Self::use_dir`]) comes
    /// within `radius` of `point` no farther than the use's ray ([`Self::use_ray_m`]).
    pub(crate) fn uses(&self, body: &Body, point: Vec3, radius: f32) -> bool {
        Self::uses_reach(body, point, radius, self.use_ray_m)
    }

    /// [`Self::uses`] with a ray of `reach` m.
    fn uses_reach(body: &Body, point: Vec3, radius: f32, reach: f32) -> bool {
        let (eye, dir) = Self::use_ray(body);
        let to = point - eye;
        let along = to.x * dir.x + to.y * dir.y + to.z * dir.z;
        if !(0.0..=reach).contains(&along) {
            return false;
        }
        (to - dir * along).length() <= radius
    }

    /// How far along `body`'s view ray from the eye `point` lies (m).
    pub(crate) fn ray_along(body: &Body, point: Vec3) -> f32 {
        let (eye, dir) = Self::use_ray(body);
        (point - eye).dot(dir)
    }

    /// How far `body`'s use ray (from the eye, [`Self::use_ray_m`] long)
    /// passes `point`.
    pub(crate) fn ray_miss(&self, body: &Body, point: Vec3) -> f32 {
        let (eye, dir) = Self::use_ray(body);
        let along = (point - eye).dot(dir).clamp(0.0, self.use_ray_m);
        (eye + dir * along - point).length()
    }

    /// How far along the view's ray from `body`'s eye container `id`'s use
    /// box is entered, if it is.
    pub(crate) fn container_box_reach(&self, body: &Body, id: usize) -> Option<f32> {
        let shape = self
            .world
            .map
            .containers
            .iter()
            .find(|c| c.id == id as i32)
            .and_then(|c| c.use_shapes.first())?;
        let (eye, dir) = Self::use_ray(body);
        mapdata::stands::ray_distance(eye, dir, shape)
    }

    /// Whether the view's ray from `body`'s eye meets container `id`'s use
    /// box by the game's rule: within the use's 2 m, nothing of the bullet
    /// mesh short of it ([`mapdata::stands::ray_meets`]). A container with
    /// no use box cannot be used.
    pub(crate) fn uses_container_box(&self, body: &Body, id: usize) -> bool {
        let Some(shape) = self
            .world
            .map
            .containers
            .iter()
            .find(|c| c.id == id as i32)
            .and_then(|c| c.use_shapes.first())
        else {
            return false;
        };
        self.uses_shape(body, shape)
    }

    /// Whether the view's ray from `body`'s eye meets `shape` by the game's
    /// use rule ([`Self::uses_container_box`]).
    pub(crate) fn uses_shape(&self, body: &Body, shape: &mapdata::Shape) -> bool {
        let (eye, dir) = Self::use_ray(body);
        mapdata::stands::ray_meets(&self.world.sight, eye, dir, shape, self.use_ray_m)
    }

    /// [`Self::uses`] a lying battery, the ray clear of the bullet mesh up
    /// to it when [`Game::use_line`].
    pub(crate) fn uses_battery(&self, body: &Body, at: Vec3) -> bool {
        let point = at;
        // The patched client's take (patch 11): a battery whose origin is
        // under the feet, within 1 m across, is taken along a 4 m ray that
        // passes floors (`client_patch.md`), so no line of the bullet mesh.
        // Only for one sunk by [`PATCHED_BELOW_M`] or more: the feet over a
        // floor battery's origin differ by less, and those takes keep the
        // line (the bench's A sides are made with it).
        if at.y + PATCHED_BELOW_M <= body.feet.y
            && body.feet.distance_xz(at) <= PATCHED_ACROSS_M
            && Self::uses_reach(body, point, self.take_m, PATCHED_REACH_M)
        {
            return true;
        }
        if !self.uses(body, point, self.take_m) {
            return false;
        }
        if !self.use_line {
            return true;
        }
        let (eye, dir) = Self::use_ray(body);
        let to = point - eye;
        let along = to.x * dir.x + to.y * dir.y + to.z * dir.z;
        along <= 0.15 || self.world.sight.ray_cast(eye, dir, along - 0.15).is_none()
    }

    pub(crate) fn use_and_drop(&mut self, pressed: &[u32]) {
        // The puts whose time is up go in.
        for place in 0..self.bodies.len() {
            let Some((battery, id, began)) = self.putting[place] else {
                continue;
            };
            let body = &self.bodies[place];
            if !body.alive || body.carrying != Some(battery) {
                self.putting[place] = None;
            } else if self.tick >= began + self.put_ms {
                self.putting[place] = None;
                self.put_into(place, battery, id);
            }
        }
        for place in 0..self.bodies.len() {
            let body = self.bodies[place].clone();
            if !body.alive {
                continue;
            }
            // The drop key held, or a new fire press, lets go of it: the
            // input handler takes the same branch for both (0x2D8E73..
            // 0x2D8EC8, `inventory::drop_carried_item` 0x2FC810), PROVEN;
            // 653 fire-press drops in 129 public battery matches.
            let by_fire = pressed[place] & key::FIRE != 0;
            if (body.keys & key::DROP != 0 || by_fire)
                && let Some(battery) = body.carrying
            {
                self.batteries[battery] = Lying::Free(dropped_at(body.feet), 1 << body.side.byte());
                self.bodies[place].carrying = None;
                self.bodies[place].drawn_at = self.tick + draw_ms(body.gun);
                self.drops[usize::from(!by_fire)] += 1;
                self.stolen_fell(battery, self.tick, true);
            }
            if pressed[place] & key::USE == 0 {
                continue;
            }
            let side = body.side;
            match body.carrying {
                Some(battery) => {
                    let home = self.containers.iter().position(|(owner, _)| *owner == side);
                    let was_putting = self.putting[place].is_some();
                    let began = !was_putting
                        && home.is_some_and(|id| {
                            self.uses_container_box(&body, id)
                        });
                    if began && let Some(id) = home {
                        if self.put_ms == 0 {
                            self.put_into(place, battery, id);
                        } else {
                            self.putting[place] = Some((battery, id, self.tick));
                        }
                    }
                    if let Some(id) = home
                        && body.feet.distance_xz(self.containers[id].1) <= ARRIVED_M
                    {
                        self.put_presses.push(PutPress {
                            place,
                            tick: self.tick,
                            feet: body.feet,
                            miss: self.ray_miss(&body, self.containers[id].1 + USE_BOX_UP),
                            began,
                            putting: was_putting,
                            reach: self.container_box_reach(&body, id),
                        });
                    }
                }
                None => {
                    let free = self.batteries.iter().enumerate().position(|(i, b)| {
                        i >= self.untakeable
                            && matches!(b, Lying::Free(at, _) if self.uses_battery(&body, *at))
                    });
                    let theirs = self.containers.iter().position(|(owner, at)| {
                        *owner != side && self.uses(&body, *at + USE_BOX_UP, USE_BOX_M)
                    });
                    if let Some(battery) = free {
                        if let Lying::Free(at, _) = self.batteries[battery] {
                            self.took_from.push(at);
                            self.take_alongs.push(Self::ray_along(&body, at));
                        }
                        self.batteries[battery] = Lying::Carried(place);
                        self.bodies[place].carrying = Some(battery);
                        self.taken += 1;
                        self.took[place] = Some(self.tick);
                    } else if let Some(id) = theirs
                        && let Some(battery) = self
                            .batteries
                            .iter()
                            .position(|b| *b == Lying::Home(id as u8))
                    {
                        self.batteries[battery] = Lying::Carried(place);
                        self.bodies[place].carrying = Some(battery);
                        let robbed = self.containers[id].0;
                        self.points[team_of(robbed)] -= 1;
                        self.stolen += 1;
                        self.thieves.push(place);
                        if self.stolen_marks.len() <= battery {
                            self.stolen_marks.resize(battery + 1, None);
                        }
                        self.stolen_marks[battery] = Some((robbed, None));
                    }
                }
            }
        }
    }

    /// The bodies' use of their own team's resupply box
    /// ([`standin_weapon::Stock::resupply`]).
    pub(crate) fn resupply(&mut self, pressed: &[u32]) {
        let tick = self.tick;
        for place in 0..self.bodies.len() {
            let body = &self.bodies[place];
            let team = i32::from(body.side.byte());
            let shape = self
                .world
                .map
                .zones
                .iter()
                .find(|z| z.kind == mapdata::ZoneKind::Resupply && z.team == team)
                .and_then(|z| z.shapes.first());
            let meets = shape.is_some_and(|shape| self.uses_shape(body, shape));
            let free = body.alive && body.carrying.is_none();
            let (edge, held) = (pressed[place] & key::USE != 0, body.keys & key::USE != 0);
            self.bodies[place].stock.resupply(tick, edge, held, meets, free);
        }
    }

    /// `place`'s battery goes into container `id`.
    pub(crate) fn put_into(&mut self, place: Place, battery: usize, id: usize) {
        let side = self.bodies[place].side;
        self.batteries[battery] = Lying::Home(id as u8);
        self.bodies[place].carrying = None;
        self.stolen_home(battery, side);
        self.points[team_of(side)] += 1;
        self.delivered[team_of(side)] += 1;
        self.put_in.push(place);
        self.put_in_log.push((place, self.tick));
    }

    /// A stolen battery fell (its first fall since the theft counts).
    pub(crate) fn stolen_fell(&mut self, battery: usize, tick: u32, alive: bool) {
        if let Some(Some((_, fell @ None))) = self.stolen_marks.get_mut(battery) {
            *fell = Some((tick, alive));
            self.stolen_log.push(format!(
                "{tick} battery {battery} fell {}",
                if alive { "alive" } else { "at death" }
            ));
        }
    }

    /// A battery was put into `side`'s container.
    pub(crate) fn stolen_home(&mut self, battery: usize, side: Side) {
        if let Some(mark) = self.stolen_marks.get_mut(battery).and_then(Option::take)
            && let (owner, Some((fell, alive))) = mark
        {
            self.stolen_drops
                .push((owner == side, self.tick.saturating_sub(fell), alive));
            self.stolen_log.push(format!(
                "{} battery {battery} home with {}, {} ms after it fell",
                self.tick,
                if owner == side {
                    "its owners"
                } else {
                    "the thieves"
                },
                self.tick.saturating_sub(fell)
            ));
        }
    }

    pub(crate) fn record(&mut self) {
        let fixes = self
            .bodies
            .iter()
            .enumerate()
            .map(|(place, body)| {
                // [body physics S2] A shared-model body's world carries its controller block, as the client's does (`serialize`
                // 0x7F7F0, which the reckoning deserializes: `game/driven.rs`), and its fall speed.
                let saved = body
                    .client
                    .filter(|_| body.alive && body.flight.is_none() && super::standin_jump::stand_in_world_controller())
                    .map(|c| {
                        let mut saved = c.save();
                        saved.colliding_with_player |= body.colliding_with_player;
                        saved
                    });
                Fix { fall: saved.map(|s| -s.velocity.y), controller: saved, gates: None, jump: None,
                // Arms Race's battery has its place's own number.
                carried: body.rung_battery.map(|has| has.then_some(place).into()),
                time: self.tick,
                alive: body.alive,
                inserted: body.spawned,
                feet: body.alive.then_some(body.feet),
                yaw: body.yaw,
                pitch: body.pitch,
                keys: body.keys,
                speed: Some(if body.flight.is_some() || saved.is_some() {
                    body.step_m / TICK_S
                } else {
                    let [a, l] = body.blend.now(self.kin.blend_ticks);
                    a.hypot(l)
                }),
            }})
            .collect();
        let health = self.bodies.iter().map(|b| b.health).collect();
        // [Gap 13] The dead bodies that will respawn and when, as the client's respawn rule holds them.
        let respawns = match &self.hunt {
            Some(hunt) => hunt.waiting(),
            None => (0..self.bodies.len())
                .filter(|&place| {
                    !self.bodies[place].alive && self.may_respawn(place)
                })
                .map(|place| (place, self.bodies[place].dead_at + self.respawn_ms_of_body(place) + self.placed_walk_ms(place)))
                .collect(),
        };
        let facts = WorldFacts {
            // [Gap 2] Who carries a battery, as each place's inventory says it (`m_carried_item`).
            holders: (0..self.bodies.len())
                .map(|place| Some(self.batteries.iter().position(|b| *b == Lying::Carried(place)).into()))
                .collect(),
            respawns: Some(respawns),
            kill_times: self.last_kills.clone(),
            // [fix-team logging] The stand-in books no kill kinds: the death record says the kind was not read.
            kill_kinds: Vec::new(),
            time: self.tick,
            stats: self.stats.clone(),
            kills: Some(self.deaths.places().iter().take(self.bodies.len()).copied().collect()),
            // The two teams' of the score display; a match of lone players has none, nor has a mission.
            points: (self.lone.is_none() && self.mission.is_none()).then(|| self.tickets.unwrap_or(self.points)),
            can_respawn: self.lone.is_none().then(|| match &self.hunt {
                Some(hunt) => [hunt.deaths_respawn(); 2],
                None => self.tickets.map_or([true, true], |t| [t[0] > 0, t[1] > 0]),
            }),
            battery_clock: self.timed.as_ref().and_then(|timed| timed.clock(self.batteries.len())),
            // Research: what the HUD shows of the rule's state, as the server makes it from a world's rule.
            research: self.research.as_ref().map(super::standin_research::ResearchRule::shown),
            // Artifact Hunt: the same of its rule.
            hunt: self.hunt.as_ref().map(|hunt| hunt.shown(self.tick)),
            lone: self.lone.as_ref().and_then(super::standin_ffa::LoneRule::shown),
            batteries: self
                .batteries
                .iter()
                .map(|b| match b {
                    Lying::Free(at, _) => BatteryState::Free(*at),
                    Lying::Carried(_) => BatteryState::Carried(None),
                    Lying::Home(id) => BatteryState::Home(*id),
                })
                .collect(),
            marks: self
                .batteries
                .iter()
                .map(|b| match b {
                    Lying::Free(_, mask) => *mask,
                    Lying::Carried(_) | Lying::Home(_) => 0,
                })
                .collect(),
            container_counts: (0..self.containers.len())
                .map(|id| {
                    self.batteries
                        .iter()
                        .filter(|b| **b == Lying::Home(id as u8))
                        .count()
                })
                .collect(),
        };
        self.history.push_back((self.tick, fixes, health, facts));
        while self.history.len() > 40 {
            self.history.pop_front();
        }
        let tick = self.tick;
        let hurts = self
            .bodies
            .iter()
            // [A364 P11] With the legs' `leg_damage` affects, as a live world carries them (`game/driven.rs`): the bots' jump gate is
            // the affect, not the pool. [legs] Each leg's own ([`Body::leg_damage`]): one or both.
            .map(|b| {
                // The stand-in's limb pools are the native 0.5 (no Strong Bones in its model, `stand_in_pools`).
                Hurt::of(b.legs.map(Some), crate::v026g::bots::pools::LimbMax::NATIVE, b.last_hit, tick).with_leg_damage(b.leg_damage(tick))
            })
            .collect();
        self.hurts.push_back((tick, hurts));
        while self.hurts.len() > 40 {
            self.hurts.pop_front();
        }
        let hits = self.bodies.iter().map(|b| b.stagger.hits().to_vec()).collect();
        self.recent_hits.push_back((tick, hits));
        while self.recent_hits.len() > 40 {
            self.recent_hits.pop_front();
        }
        let staminas = self.bodies.iter().map(|b| b.stamina.saved(tick)).collect();
        self.staminas.push_back((tick, staminas));
        while self.staminas.len() > 40 {
            self.staminas.pop_front();
        }
        self.trap_record();
        // [Gap 9] With each body's enemy hits so far: its statistics' event 23, the bots' hit marker.
        let seen = self
            .bodies
            .iter()
            .zip(&self.shots_hits)
            .map(|(body, &(_, hits))| standin_heal::Seen { enemy_hits: hits, ..standin_heal::seen(body) })
            .collect();
        self.seen.push_back((tick, seen));
        while self.seen.len() > 40 {
            self.seen.pop_front();
        }
    }

    /// The bodies' hurts in the world of `tick` ([`Self::world_at`]).
    /// [Gap 14] The bodies' received damage from enemies in the world of `tick` ([`Body::received`]).
    pub(crate) fn received_at(&self, tick: u32) -> Option<Vec<f32>> {
        self.seen_at(tick).map(|seen| seen.iter().map(|seen| seen.received).collect())
    }

    pub(crate) fn hurts_at(&self, tick: u32) -> Option<Vec<Hurt>> {
        let (_, hurts) = self.hurts.iter().find(|(t, _)| *t == tick)?;
        Some(hurts.clone())
    }

    /// [2e] The bodies' recent hits at a world of `tick`.
    pub(crate) fn hits_at(&self, tick: u32) -> Option<BodiesHits> {
        let (_, hits) = self.recent_hits.iter().find(|(t, _)| *t == tick)?;
        Some(hits.clone())
    }

    /// [F1] The bodies' saved stamina records at a world of `tick`.
    pub(crate) fn staminas_at(&self, tick: u32) -> Option<Vec<Option<crate::v026g::bots::stamina::Saved>>> {
        let (_, staminas) = self.staminas.iter().find(|(t, _)| *t == tick)?;
        Some(staminas.clone())
    }

    pub(crate) fn world_at(&self, tick: u32) -> Option<Recorded> {
        self.history.iter().find(|(t, ..)| *t == tick).cloned()
    }
}

/// The respawn delay is the mode's time times the radio's `1 + modifier`
/// (not below 0), up to the 50 ms grid: the live battery modes' 10 s and
/// Team Deathmatch's 8 s, less 20 %, are the constants; a time that is not on
/// the grid goes up to it; a modifier past -1 gives none.
#[test]
fn the_respawn_delay_is_the_modes_time_less_the_radio_on_the_50_ms_grid() {
    assert_eq!(respawn_ms_of(10, -0.2), RESPAWN_BATTERIES_MS);
    assert_eq!(respawn_ms_of(8, -0.2), RESPAWN_TDM_MS);
    assert_eq!(respawn_ms_of(8, 0.0), 8_000, "no radio");
    // 9 s less 17 % is 7.47 s: the next 50 ms is 7.5 s (not 7.47, not 7.55).
    assert_eq!(respawn_ms_of(9, -0.17), 7_500);
    assert_eq!(respawn_ms_of(8, -1.5), 0, "a modifier past -1 gives no delay");
}

/// The stand-in reads the respawn from the data it runs on: on the built-in
/// test archive every playable mode has the stock 8 s (the maps test), so
/// the radio's -20 % gives 6.4 s in the battery modes too, not the live 8 s
/// the constant holds. That is why the live bench reads it from
/// `SRP_GAME_DATA`, and the constants stay the default on the built-in one.
#[test]
fn the_respawn_is_read_from_the_data_the_run_is_on() {
    use survarium::v026g::maps::{RuleMode, weather};
    let batteries = respawn_ms_from_data(1, weather::DAY, RuleMode::Batteries);
    let tdm = respawn_ms_from_data(1, weather::DAY, RuleMode::TeamDeathmatch);
    assert_eq!(batteries, Some(6_400), "the built-in archive's 8 s less the radio");
    assert_eq!(tdm, Some(RESPAWN_TDM_MS));
    assert_ne!(batteries, Some(RESPAWN_BATTERIES_MS));
    // A map that does not exist has none.
    assert_eq!(respawn_ms_from_data(99, weather::DAY, RuleMode::Batteries), None);
}

/// The bench's weapons follow the data it runs on: on the live file
/// (`SRP_GAME_DATA`) the PP-2000 fires 680 rounds a minute (not the stock 750),
/// the SR-3M 800 (not 900), and the SVD holds 5 (not 10), the content edits of
/// revisions 21 and 27 (`weapon-balance-1`). A measurement of the plumbing;
/// needs the live file.
#[test]
#[ignore = "needs SRP_GAME_DATA, the server's game data"]
fn the_bench_guns_follow_the_live_data() {
    if bench_settings().var_os("SRP_GAME_DATA").is_none() {
        eprintln!("skipping: SRP_GAME_DATA is not set");
        return;
    }
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
    let gun = |item: &str| super::super::guns::gun(item).unwrap_or_else(|| panic!("{item}"));
    eprintln!(
        "pp2000 {} rpm, sr3m {} rpm, svd {} rounds, ak_74u {} rpm",
        gun("pp2000").rpm,
        gun("sr3m").rpm,
        gun("svd").magazine,
        gun("ak_74u").rpm
    );
    assert_eq!(gun("pp2000").rpm, 680);
    assert_eq!(gun("sr3m").rpm, 800);
    assert_eq!(gun("svd").magazine, 5);
}

/// The delay of a death is by the kit the body died in: the mode's time less the radio's 20 % with the radio, the whole time without
/// it; every kit the bots carry today has the radio, so a match that sets nothing waits as it did.
#[test]
fn a_body_without_the_radio_waits_the_whole_respawn_time() {
    let mut game = Game::new(soak_world(), &[0, 1], 1, None, None);
    assert_eq!(game.respawn_ms_of_body(0), RESPAWN_BATTERIES_MS, "radio in every kit, as the bodies start");
    game.bodies[0].radio = [false; 3];
    assert_eq!(game.respawn_ms_of_body(0), 10_000, "no radio: the batteries modes' 10 s");
    assert_eq!(game.respawn_ms_of_body(1), RESPAWN_BATTERIES_MS, "the other body keeps its radio");
    let mut tdm = Game::new(soak_world(), &[0, 1], 1, Some(60), None);
    assert_eq!(tdm.respawn_ms_of_body(0), RESPAWN_TDM_MS);
    tdm.bodies[0].radio = [false; 3];
    assert_eq!(tdm.respawn_ms_of_body(0), 8_000);
    // The kit in use decides: radio in kit 0 only.
    game.bodies[0].radio = [true, false, false];
    game.bodies[0].heal.kit_next = 1;
    game.bodies[0].heal.spawn();
    assert_eq!(game.respawn_ms_of_body(0), 10_000, "died in kit 1, which has none");
}

/// [A239b] A place with its own start point comes back on it after the respawn and its walk, not at the respawn; another place
/// waits the respawn alone.
#[test]
fn a_placed_start_waits_its_walk_after_the_respawn() {
    let mut game = Game::new(soak_world(), &[0, 1], 1, None, None);
    let at = game.bodies[1].feet;
    game.placed_start = Some(PlacedStart { place: 0, at, walk_ms: 20_000 });
    assert_eq!((game.placed_walk_ms(0), game.placed_walk_ms(1)), (20_000, 0));
    let respawn = game.respawn_ms_of_body(0);
    for body in &mut game.bodies {
        body.alive = false;
        body.dead_at = game.tick;
    }
    let died = game.tick;
    while game.tick < died + respawn {
        game.step();
    }
    assert!(!game.bodies[0].alive, "not at the respawn");
    assert!(game.bodies[1].alive, "the other place at its respawn");
    while game.tick < died + respawn + 20_000 {
        assert!(!game.bodies[0].alive, "dead through his walk ({} ms after the respawn)", game.tick - died - respawn);
        game.step();
    }
    assert!(game.bodies[0].alive, "back after the walk");
    assert!(game.bodies[0].feet.distance_xz(at) < 3.0, "on his point");
}

/// The bots' profiles all carry the radio in every kit (today's decisions: set_radio_kits changes nothing for them).
#[test]
fn the_bots_profiles_carry_the_radio_in_every_kit() {
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
    let mut game = Game::new(soak_world(), &[0, 1], 1, None, None);
    game.bodies[0].radio = [false; 3];
    let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
    let profiles: Vec<_> = [BotRole::Support, BotRole::Rusher].iter().enumerate().map(|(n, &role)| bot_profile(n + 1, n as u8, role, equipment)).collect();
    game.set_radio_kits(&profiles);
    assert_eq!((game.bodies[0].radio, game.bodies[1].radio), ([true; 3], [true; 3]));
}

/// [A313] The stand-in's legs term is the client's: nothing for sound legs or a leg at 20 % of its pool, -0.1 under it, -0.2 at 0,
/// both broken 0.6 (the trap catch's [`standin_traps::SLOW`]).
#[test]
fn the_stand_in_legs_slow_a_body_as_the_client() {
    assert_eq!(stand_in_legs_factor([0.5, 0.5]), 1.0);
    assert_eq!(stand_in_legs_factor([0.5, 0.1]), 1.0);
    assert!((stand_in_legs_factor([0.5, 0.09]) - 0.9).abs() < 1e-6);
    assert!((stand_in_legs_factor([0.0, 0.5]) - 0.8).abs() < 1e-6);
    assert!((stand_in_legs_factor([0.0, 0.0]) - standin_traps::SLOW).abs() < 1e-6);
}
