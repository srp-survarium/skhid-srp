//! Smoke grenades (`rdg-m`): the clouds in the match, and what they hide from a bot's eyes.
//!
//! - **One owner.** The view's keeper ([`super::view::Tracker`]) sees every throw key, a human's as relayed
//!   and a bot's as made ([`super::live_grenades`]): a key that throws a smoke from a pocket becomes a
//!   [`SmokeThrow`], in the hand until its launch, then a [`Cloud`] where the arc model puts the grenade to
//!   rest (`arc.rs`, the frag's code with the smoke's own throw speed). The view carries the clouds
//!   ([`super::view::MatchView::smoke`]); nothing else makes or changes one.
//! - **A cloud** has a centre on the ground where the grenade rests, a time it begins to pour, and a shape over
//!   time from the game's data ([`CloudShape`]): it grows to its full radius, holds, then thins away. Times
//!   are match ms ([`MatchMs`]), parsed once from the tracker's clock.
//! - **Sight.** A sight line that runs through a live cloud for `SmokeTuning::thin_m` or more sees nothing past
//!   it ([`Veil::hides`]); a line that grazes the edge sees through. Bullets are not stopped: only the bots'
//!   eyes read the veil (noticing an enemy, `sense`; the aim's look at his parts, `aimpoint`), never the shot's
//!   wall test. A team whose tuning has `smoke.sight` off is given [`Veil::Clear`] and sees as before.
//! - **What a bot knows.** Every bot's eyes are blocked by every cloud: that is the cloud, not knowledge of it.
//!   Acting on a cloud (watching its edges, crossing under it) is for what a human knows: the clouds he saw, heard
//!   pop or was told of ([`KnownClouds`], the one home of that rule).

mod plan;

use mapdata::Vec3;

use survarium::v026g::match_msgs::grenades::GrenadeId;

use super::arc::Grenade;
use super::side::Side;
use super::view::Place;
#[cfg(test)]
pub(super) use plan::{Height, Landing, NoPlan, PlacedBy};
pub(super) use plan::{
    CloudWait, HoldEnd, OverOwnBase, OwnBaseRefusals, OwnSpot, Reach, SmokeAim, SmokeLine, SmokePlan, SmokeRule, SmokeUse,
    WaitsFor, FAIR_SENSED_MS, PLAN_MARGIN_M, died_since, enemy_container_smoke_target, smoke_aimed, smoke_assault_close,
    smoke_assault_fast, smoke_landing_ok, smoke_on, smoke_on_shooter, smoke_to_cross,
};

/// A match time, ms: the tracker's clock. Times of a cloud are of this kind, never a bare number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub(super) struct MatchMs(pub(super) u32);

impl MatchMs {
    /// `ms` later (saturating).
    pub(super) fn plus(self, ms: u32) -> Self {
        Self(self.0.saturating_add(ms))
    }

    /// How long after `earlier` this is, ms (0 when it is not after it).
    fn since(self, earlier: Self) -> u32 {
        self.0.saturating_sub(earlier.0)
    }
}

/// A cloud's shape over its life (`fx-smoke-data.md`, each number marked there). The client draws it from the
/// particle effect `fx/explosions/smoke_grenade`: 50 puffs of about 5 m (3.6-6.6) placed at once 0.2 s after the
/// blast, their centres in a cylinder of radius 8 m and height 2 m raised 1.5 m over the rest point, still, no
/// wind and no growth (PROVEN as read); each fades in over 1.9 s, holds to 17.5 s and fades out by 29 s (PROVEN,
/// the alpha keys; seconds PROVEN: the particle world steps by the frame's time capped at 1/15 s,
/// 0x13D1CD..0x13D21D). The model: a vertical cylinder of the puffs' centres' radius, hiding once
/// the overlapping puffs are dense enough, its radius shrinking as they fade (the rim, with fewer puffs on a
/// line, clears first).
///
/// These are code constants read off the content (`particles/fx/explosions/smoke_grenade.particle`, which the server's
/// game data does not hold): a content patch that changes that effect must change them with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CloudShape {
    /// From the press to the blast, ms: the grenade's fuse (`ttl_ms` 4000, PROVEN; from the press LIKELY, as the
    /// frag's, which is PROVEN).
    pub(super) fuse_ms: u32,
    /// From the blast until it hides, ms: the puffs appear at 0.2 s and fade in to 1.9 s; with four or more on a
    /// line through it, a quarter of their full opacity already hides (GUESS from the alpha keys: 0.7 s).
    pub(super) forming_ms: u32,
    /// From the blast to the start of its fading, ms (17.5 s, the alpha keys).
    pub(super) full_ms: u32,
    /// From the blast until it hides nothing, ms: the radius shrinks from full at `full_ms` to nothing here
    /// (GUESS: the puffs at a quarter of their opacity, 26 s of their 29).
    pub(super) gone_ms: u32,
    /// The radius across the ground, metres: the puffs' centres' (8 m, PROVEN as read). The puffs reach about
    /// 2.5 m more, a thin rim seen through (`SmokeTuning::thin_m`).
    pub(super) radius_m: f32,
    /// The cloud's top over the floor under the rest point, metres: the centres to 2.5-3.5 m and a puff's half
    /// size over them (LIKELY 5 m).
    pub(super) height_m: f32,
    /// Client patch 180's Toxic Smoke (441) of its thrower: what the cloud does to whoever's eyes are in it, none
    /// without the skill ([`CloudShape::thrown_by`]).
    pub(super) toxic: Option<Toxic>,
    /// How far under that floor it reaches, metres: the lowest centres at +0.5 m less a puff's half size (1.8-3.3
    /// m) reach 1.3-2.8 m under it; the least, 1.3 m (LIKELY: the cylinder's centring is a GUESS, `fx-smoke-data.md`
    /// section 2). A body on a slope below the cloud is still in it, as the client draws it.
    pub(super) below_m: f32,
}

/// A toxic cloud's damage (client patch 180, Toxic Smoke 441, `technical_skills::smoke`): `per_s` to the face of
/// every living player whose eyes are in it, the thrower and its team too (`vostok/technical_smoke.rs`: no team
/// test), from [`technical_skills::smoke::TOXIC_FROM_MS`] after the blast to the cloud's end, into the infection pool
/// (a gas zone's hit). PROVEN (patch code).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Toxic {
    pub(super) per_s: f32,
}

impl CloudShape {
    /// The cloud of a smoke whose thrower's kit has the technical `skills` (client patch 180, the thrower's real ranks:
    /// every game plays them from the profiles, and what a player sees is their effect, the cloud held longer and a
    /// toxic one tinted green). Dense Smoke (402) pauses the played particle instance from
    /// [`technical_skills::smoke::HOLD_FROM_MS`] (2 s) after the blast for its rank x 2.9 s
    /// (`Skills::smoke_extra_ms`), when the puffs, still and full from 1.9 s, hold as they are: the whole later timeline
    /// (fading from `full_ms`, gone at `gone_ms`) comes that much later. PROVEN (patch code,
    /// `docs/notes/technical-skills.md`). Toxic Smoke gives it [`Toxic`].
    pub(super) fn thrown_by(self, skills: technical_skills::Skills) -> Self {
        let extra = skills.smoke_extra_ms();
        let rate = skills.toxic_rate();
        Self {
            full_ms: self.full_ms + extra,
            gone_ms: self.gone_ms + extra,
            toxic: (rate > 0.0).then_some(Toxic { per_s: rate }),
            ..self
        }
    }

    /// The time Dense Smoke adds to its stock timeline, ms (0 for the stock cloud).
    pub(super) fn held_ms(&self) -> u32 {
        self.gone_ms.saturating_sub(SmokeGrenade::RDG_M.cloud.gone_ms)
    }

    /// [own base] Whether a cloud of this shape at its full size, resting at `rest` (the floor under its centre), holds
    /// `point`: within [`Self::radius_m`] of it across the ground, from [`Self::below_m`] under that floor to
    /// [`Self::height_m`] over it.
    fn holds_full(&self, rest: Vec3, point: Vec3) -> bool {
        point.distance_xz(rest) <= self.radius_m && point.y >= rest.y - self.below_m && point.y <= rest.y + self.height_m
    }

    /// The whole life from the blast, ms.
    fn life_ms(&self) -> u32 {
        self.gone_ms
    }

    /// The radius `ms` after the blast that hides, the cloud hiding from `forming_ms` on ([`Forming`]): none before that and once
    /// it is gone, full, then shrinking.
    fn radius_after_formed(&self, ms: u32, forming_ms: u32) -> Option<f32> {
        let full = self.radius_m;
        if ms < forming_ms || ms >= self.gone_ms {
            None
        } else if ms < self.full_ms {
            Some(full)
        } else {
            let left = self.gone_ms - ms;
            Some(full * left as f32 / (self.gone_ms - self.full_ms).max(1) as f32)
        }
    }
}

/// The smoke grenade: how it flies (the arc model's numbers) and its cloud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SmokeGrenade {
    /// For the arc: the throw speed, and the fuse as the time it may fly.
    pub(super) flight: Grenade,
    pub(super) cloud: CloudShape,
}

/// The game data's smoke grenade.
const SMOKE_ITEM: &str = "rdg-m";

impl SmokeGrenade {
    /// This smoke thrown by a kit of grenade throw power `power` (modifier 27's sum): it flies at `throw_power x max(0,
    /// 1 + S27)` as a frag does ([`Grenade::thrown_with`]); the cloud is the same.
    pub(super) fn thrown_with(self, power: f32) -> Self {
        Self { flight: self.flight.thrown_with(power), ..self }
    }

    /// The 0.26g RDG-M (`fx-smoke-data.md`): the RGD-5's grenade class with no damage (fuse 4000 ms, throw
    /// power 17, PROVEN), and the cloud of its particle effect ([`CloudShape`]).
    pub(super) const RDG_M: SmokeGrenade = SmokeGrenade {
        flight: Grenade {
            speed: 17.0,
            fuse_s: 4.0,
            splash_m: 0.0,
            most: 0.0,
            least: 0.0,
        },
        cloud: CloudShape {
            fuse_ms: 4_000,
            forming_ms: 700,
            full_ms: 17_500,
            gone_ms: 26_000,
            radius_m: 8.0,
            height_m: 5.0,
            below_m: 1.3,
            toxic: None,
        },
    };

    /// The smoke grenade of the game data: its config's fuse and throw power (a patched item flies and goes off
    /// by its own), the cloud the RDG-M's (the client draws it from a particle effect the server's data does
    /// not hold). Read once.
    pub(super) fn of_game_data() -> &'static SmokeGrenade {
        static SHARED: std::sync::OnceLock<SmokeGrenade> = std::sync::OnceLock::new();
        SHARED.get_or_init(|| match survarium::v026g::weapons::grenade_named(SMOKE_ITEM) {
            Some(params) => {
                let mut smoke = Self::RDG_M;
                smoke.flight.speed = params.throw_power;
                smoke.flight.fuse_s = params.ttl_ms as f32 / 1000.0;
                smoke.cloud.fuse_ms = params.ttl_ms;
                smoke
            }
            None => {
                log::error!("the game data has no smoke grenade {SMOKE_ITEM}: the 0.26g RDG-M's numbers stand in");
                Self::RDG_M
            }
        })
    }
}

/// Where a cloud's centre comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Placed {
    /// A point of a mission's map, where the mission pours smoke.
    Mission,
    /// The arc model's rest from the thrower's view at the launch (`arc.rs`: median 2 m off, P80 8 m).
    Arc,
    /// The grenade's body at rest as a trusted world showed it (`match_msgs::grenades`): the world's time, the body.
    Seen { world_ms: u32, id: GrenadeId },
    /// The grenade's body still moving (flying or rolling) in the latest trusted world that showed it, carried on to its
    /// blast ([`carried_on`]): the world's time, the body. A world comes about every 1.2 s and the blast takes the body
    /// out of the next, so a grenade still rolling in its last world is never seen at rest: in 13 live matches 104 of
    /// 390 clouds were (a median 750 ms before the blast), and the arc's rest kept them 2 m or more from the grenade in
    /// 48. A later sighting at rest wins ([`Placed::Seen`]).
    LastSeen { world_ms: u32, id: GrenadeId },
    /// Where its thrower's body fell: he died with the pin out, before the launch. A smoke runs a frag's fuse (the exe
    /// has one grenade class, `grenade_core`, whose tick 0x303A60 its constructor binds, 0x3036F5; read 2026-11-15) and
    /// so goes off in the dead hand at the press and its fuse, as a frag does there
    /// ([`super::live_grenades::Phase::InDeadHand`]); the smoke's own blast (its vtable +28h, the effect's start
    /// 0x248720) was not read.
    DeadHand,
    /// Client patch 180's Dead Man's Switch (432): a dead thrower's profile input `technical_skills::dead_mans_switch::
    /// INPUT` let one of his smokes go at his body, 0.15 m over its feet with no speed, on the 50 ms grid; it goes off at
    /// its fuse's end (`Tick::fuse_end`), unless his respawn comes first and takes it out unexploded (`before_respawn`).
    /// The body is where the tracker last reckoned him alive. PROVEN (the crate and the patch's notes).
    Switch,
}

/// A world's grenade is a cloud's when its blast is the cloud's within this, ms (the world's blast time is the press
/// plus the fuse on the 50 ms grid; the server's press is the relayed input's time).
pub(super) const BLAST_MATCH_MS: u32 = 100;
/// A world's grenade that no throw's blast takes within [`BLAST_MATCH_MS`] is a cloud's whose blast came up to this much
/// later than its predicted pour time, ms. The server takes a human's press at his first key-down (the 1,250 ms merge
/// of his throw keys); his grenade's blast came 0 to 1,100 ms after the press and the fuse (8 of his clouds in 3 live
/// matches, the latest 1,100 ms: 58a6ff4d, press 247,300 ms, blast 252,400). Which key event starts the client's fuse
/// was not read: the body's own blast is the fact, and only a later blast is taken (the press the server took is the
/// first key-down, never later than the client's). A human's cloud only: a bot's press is the server's own input.
pub(super) const LATE_BLAST_MS: u32 = 1_500;
/// A grenade seen moving that can go at most this much farther before its blast (its speed times the time left) goes
/// off where it was seen, metres; a faster one is flown on from the sighting ([`carried_on`]). The reach is an upper
/// bound on a body that slows (a rolling one, friction): 60 of the 104 rolling-only grenades of the live matches were
/// within it.
const SIGHTING_REACH_M: f32 = 2.0;
/// The worlds a thrown grenade's body is looked for in before a cloud with none is dropped ([`Flown::unseen`]): from
/// the launch to the predicted pour time a thrown grenade flies 3.1 s or more (the 4 s fuse less the 0.9 s of a tap's
/// launch), in two or three worlds at the live 1.2 s cadence; two leave room for a world the server took before the
/// client let go.
const BODY_WORLDS: u32 = 2;
/// A later sighting that moves a cloud this far or more is noted, metres.
pub(super) const BODY_NOTE_M: f32 = 1.0;

/// How [`carried_on`] placed a moving grenade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Carried {
    /// Where it was seen: within [`SIGHTING_REACH_M`] of it at its blast, or no map to fly it on.
    AsSeen,
    /// Flown on from the sighting to its blast by the client's rule ([`super::arc::Flight::rest_at_blast`]).
    Flown,
}

/// [smoke.bodies] Where a smoke grenade seen at `at` moving with `velocity` (the world's body, game frame), `left_ms`
/// before its blast, goes off: where it was seen when it can go no more than [`SIGHTING_REACH_M`] farther, else flown on
/// over `mesh` (the map's bullet mesh) by [`super::arc::Flight::rest_at_blast`], the rule 911 recorded frag flights were
/// counted with from a sighting in the air (3D error P50 0.54 m, P80 4.34 m against the last sighting before the blast,
/// `arc::REST_AHEAD_M`), where the arc's rest from the thrower's view errs by a median 2 m, P80 8 m. The grenade's own
/// numbers do not enter the flight (its start, velocity and time are the world's). No map: where it was seen.
pub(super) fn carried_on(at: Vec3, velocity: Vec3, left_ms: u32, mesh: Option<&mapdata::RayTree>) -> (Vec3, Carried) {
    let left_s = left_ms as f32 / 1000.0;
    match mesh {
        Some(mesh) if velocity.length() * left_s > SIGHTING_REACH_M => {
            let flight = super::arc::Flight {
                start: at,
                velocity,
                grenade: SmokeGrenade::RDG_M.flight,
                max_s: left_s,
            };
            (flight.rest_at_blast(&super::arc::Mesh(mesh)), Carried::Flown)
        }
        _ => (at, Carried::AsSeen),
    }
}

/// [smoke.bodies] A cloud the arc placed ([`Placed::Arc`]) for a thrown grenade, from its launch until a world shows the
/// grenade: where it left the hand, and the worlds read since that should show its body. The tracker keeps one for each
/// such cloud; it goes with the cloud's first sighting, its drop, or its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Flown {
    pub(super) key: CloudKey,
    /// The launch (the tracker's, from the press and the release) and the thrower's release point then.
    pub(super) launched: MatchMs,
    pub(super) from: Vec3,
    /// From when a world should show the body: the launch; a human's [`LATE_BLAST_MS`] later (the server takes his
    /// press at his first key-down, and the client's launch can come that much later).
    pub(super) body_from: MatchMs,
    /// The cloud's predicted pour time (its blast).
    pub(super) pours: MatchMs,
    /// The trusted worlds read with their time from `body_from` to before the pour time.
    pub(super) worlds: u32,
    /// The worlds that showed a body in the cloud's blast window, whichever throw it was taken for (a frag's, or one not
    /// told from a frag): the cloud's grenade may be among them.
    pub(super) shown: u32,
}

impl Flown {
    /// A world made at `world_ms` was read: one more that should show the body, if made while it flies.
    pub(super) fn world(&mut self, world_ms: u32) {
        if (self.body_from.0..self.pours.0).contains(&world_ms) {
            self.worlds += 1;
        }
    }

    /// Whether the cloud's grenade is proven absent at `now`: its pour time is reached, [`BODY_WORLDS`] or more worlds of
    /// its flight were read (`bodies_read`: this match's worlds carry the grenades' bodies; the bench's do not), none
    /// showed a body in its blast window, and no body paired to it (the caller keeps this only while the cloud is
    /// [`Placed::Arc`]).
    pub(super) fn unseen(&self, now: MatchMs, bodies_read: bool) -> bool {
        bodies_read && now >= self.pours && self.worlds >= BODY_WORLDS && self.shown == 0
    }

    /// How far `body` is across the ground from the throw's path, the line from the release point to the cloud's
    /// predicted rest `rest`, metres: a grenade on its way lies near the line, one at rest near its end.
    pub(super) fn path_m(&self, rest: Vec3, body: Vec3) -> f32 {
        distance_xz_to_segment(body, self.from, rest)
    }
}

/// How far `p` is across the ground from the segment `a`-`b`, metres.
fn distance_xz_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let length2 = dx * dx + dz * dz;
    let t = if length2 > 0.0 {
        (((p.x - a.x) * dx + (p.z - a.z) * dz) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Vec3::new(a.x + dx * t, p.y, a.z + dz * t).distance_xz(p)
}

/// The floor under `at`: the first surface of the bullet mesh straight down from just over it, within
/// [`FLOOR_BELOW_M`].
pub(super) fn floor_under(mesh: &mapdata::RayTree, at: Vec3) -> Option<f32> {
    let from = at + Vec3::new(0.0, 0.2, 0.0);
    super::rays::ray_cast(mesh, from, Vec3::new(0.0, -1.0, 0.0), FLOOR_BELOW_M)
        .map(|t| from.y - t)
}

/// A smoke cloud: where, whose, when it begins to pour, and its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cloud {
    pub(super) by: Place,
    pub(super) side: Side,
    /// Where its centre comes from: the arc's prediction until a world shows the grenade.
    pub(super) placed: Placed,
    /// The floor under where the grenade rests (`SmokeThrow::cloud_at`): the cloud's centre on the ground.
    pub(super) centre: Vec3,
    /// When the grenade was thrown (the key went down), and when the smoke begins.
    pub(super) thrown: MatchMs,
    pub(super) pours: MatchMs,
    pub(super) shape: CloudShape,
}

/// How long a mission's smoke stays full, ms: longer than any match (24 days), so it goes only when the mission ends
/// it, and still far enough from the end of `u32` for a time to be added to it.
const UNTIL_ENDED_MS: u32 = u32::MAX / 2;

impl Cloud {
    /// The `nth` of the smokes that a mission pours at a place until it ends them: a smoke grenade's cloud that stays
    /// full. No place of the match threw it, so it is nobody's, and no bot is told of it.
    pub(super) fn of_mission(nth: usize, centre: Vec3, from: MatchMs) -> Self {
        let by = srp_validate::MAX_PLAYERS + nth;
        let stock = SmokeGrenade::of_game_data().cloud;
        let shape = CloudShape { full_ms: UNTIL_ENDED_MS, gone_ms: UNTIL_ENDED_MS, ..stock };
        Self { by, side: Side::Lone(by), placed: Placed::Mission, centre, thrown: from, pours: from, shape }
    }
}

/// [smoke.forming_client] From the blast until a cloud hides through its middle as the client draws it, ms: 1.24 s,
/// where a line through about 8 of its puffs is 75 % opaque. PROVEN, read: the puffs spawn 0.2 s after the blast and
/// fade in over 6.5 % of their 29 s (`smoke_grenade.particle`, the alpha keys), and one puff's texture
/// (`fx/lighted_smoke/smoke1`, DXT5) averages 0.291 alpha over its disc (max 0.83: none is opaque alone). LIKELY, the
/// layering: 1 - (1 - 0.291 k)^8 >= 0.75 at a fade-in key k of 0.547, 0.2 + 0.547 x 1.9 s
/// (`traces-20261028/fx-smoke-data.md` section 7; the 8 puffs on a line rest on its size GUESSes).
const CLIENT_FORMING_MS: u32 = 1_240;

/// From when a team's eyes take a cloud to hide (`smoke.forming_client`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Forming {
    /// The cloud shape's own `forming_ms` (the RDG-M's 0.7 s, a GUESS from the alpha keys alone).
    OfShape,
    /// [`CLIENT_FORMING_MS`]: as long as the client's puffs let a human see through it, never shorter.
    Client,
}

impl Forming {
    /// The forming time of `shape` under this rule, ms.
    pub(super) fn ms(self, shape: &CloudShape) -> u32 {
        match self {
            Self::OfShape => shape.forming_ms,
            Self::Client => CLIENT_FORMING_MS.max(shape.forming_ms),
        }
    }

    /// The team's rule by its smoke tuning (always [`Forming::Client`]).
    pub(super) fn of(_tuning: &super::tuning::SmokeTuning) -> Self {
        Self::Client
    }
}

impl Cloud {
    /// When it is gone.
    pub(super) fn ends(&self) -> MatchMs {
        self.pours.plus(self.shape.life_ms())
    }

    /// Its radius that hides at `at`: none before it hides (in the air, forming) and once gone.
    pub(super) fn radius_at(&self, at: MatchMs) -> Option<f32> {
        self.radius_formed(at, Forming::OfShape)
    }

    /// [`Self::radius_at`] under the forming rule `forming`.
    fn radius_formed(&self, at: MatchMs, forming: Forming) -> Option<f32> {
        if at < self.pours {
            return None;
        }
        self.shape.radius_after_formed(at.since(self.pours), forming.ms(&self.shape))
    }

    /// Whether it is (or will be) there at `at`: not yet ended.
    pub(super) fn live_at(&self, at: MatchMs) -> bool {
        at < self.ends()
    }

    /// Whether `point` is inside it at `at`.
    #[cfg(test)]
    pub(super) fn holds(&self, point: Vec3, at: MatchMs) -> bool {
        let (bottom, top) = self.span();
        self.radius_at(at)
            .is_some_and(|r| point.distance_xz(self.centre) <= r && point.y >= bottom && point.y <= top)
    }

    /// Its bottom and top, metres.
    fn span(&self) -> (f32, f32) {
        (self.centre.y - self.shape.below_m, self.centre.y + self.shape.height_m)
    }

    /// The length of the line from `a` to `b` inside it at `at`, metres: a vertical cylinder of its radius
    /// then, from `below_m` under its centre to its top.
    fn inside_m(&self, a: Vec3, b: Vec3, at: MatchMs) -> f32 {
        self.inside_formed(a, b, at, Forming::OfShape)
    }

    /// Parameter interval `[t0, t1] ⊆ [0, 1]` of the line `a -> b` inside this cloud at `at`
    /// under `forming`, or `None` when the line does not cross it.
    fn inside_interval(&self, a: Vec3, b: Vec3, at: MatchMs, forming: Forming) -> Option<(f32, f32)> {
        let r = self.radius_formed(at, forming).filter(|r| *r > 0.0)?;
        let d = b - a;
        let length = d.length();
        if !length.is_finite() || length <= 0.0 {
            return None;
        }
        // The part of the line (0..1) within the cloud's height.
        let (bottom, top) = self.span();
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        if d.y.abs() < 1e-6 {
            if a.y < bottom || a.y > top {
                return None;
            }
        } else {
            let (ta, tb) = ((bottom - a.y) / d.y, (top - a.y) / d.y);
            t0 = t0.max(ta.min(tb));
            t1 = t1.min(ta.max(tb));
        }
        if t0 >= t1 {
            return None;
        }
        // And within its radius across the ground: |(a - c) + t d| <= r on x, z.
        let (px, pz) = (a.x - self.centre.x, a.z - self.centre.z);
        let qa = d.x * d.x + d.z * d.z;
        let qb = 2.0 * (px * d.x + pz * d.z);
        let qc = px * px + pz * pz - r * r;
        if qa < 1e-9 {
            // A vertical line: inside wholly or not at all.
            return (qc <= 0.0).then_some((t0, t1));
        }
        let disc = qb * qb - 4.0 * qa * qc;
        if disc <= 0.0 {
            return None;
        }
        let root = disc.sqrt();
        let (c0, c1) = ((-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa));
        let (t0, t1) = (t0.max(c0), t1.min(c1));
        (t0 < t1).then_some((t0, t1))
    }

    /// [`Self::inside_m`] under the forming rule `forming`.
    fn inside_formed(&self, a: Vec3, b: Vec3, at: MatchMs, forming: Forming) -> f32 {
        let Some((t0, t1)) = self.inside_interval(a, b, at, forming) else {
            return 0.0;
        };
        (t1 - t0) * (b - a).length()
    }
}

/// The clouds in the match at one moment (the view's): those not yet ended, in the order thrown.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Clouds(Vec<Cloud>);

impl Clouds {
    /// [planning] The clouds a smoke plan of `side`'s counts at `clock`, each at its full size from now (the owner: "they
    /// shouldnt throw smoke if smoke is already there"): every cloud live or forming, of either team (a puff is seen by
    /// all), and the team's own still in the air (thrown, and told: its thrower's mates know it), until it ends.
    /// Full under the team's forming rule `forming` (`smoke.forming_client`).
    pub(super) fn planning(&self, clock: u32, side: Side, forming: Forming) -> Self {
        let at = MatchMs(clock);
        Self(
            self.0
                .iter()
                .filter(|c| at < c.ends() && (at >= c.pours || c.side == side))
                // Full now: poured at least its forming time ago (one already older keeps its age).
                .map(|c| Cloud { pours: MatchMs(c.pours.0.min(clock.saturating_sub(forming.ms(&c.shape)))), ..*c })
                .collect(),
        )
    }

    pub(super) fn new(clouds: Vec<Cloud>) -> Self {
        Self(clouds)
    }

    pub(super) fn all(&self) -> &[Cloud] {
        &self.0
    }

    /// The toxic cloud a body standing at `feet` has its eyes in at `at`, if any: a cloud of a thrower with Toxic Smoke,
    /// from [`technical_skills::smoke::TOXIC_FROM_MS`] after it pours until it ends, its eyes
    /// ([`technical_skills::smoke::EYE_HEIGHT`] over the feet) within its shape ([`CloudShape::holds_full`]: the
    /// crate's 8 m, 1.3 m under and 5 m over). Whoever's cloud: it poisons its thrower's team too (patch 180).
    pub(super) fn toxic_at(&self, feet: Vec3, at: MatchMs) -> Option<Toxic> {
        let eye = feet + Vec3::new(0.0, technical_skills::smoke::EYE_HEIGHT, 0.0);
        self.0.iter().find_map(|c| {
            let toxic = c.shape.toxic?;
            let from = c.pours.plus(technical_skills::smoke::TOXIC_FROM_MS);
            (at >= from && at < c.ends() && c.shape.holds_full(c.centre, eye)).then_some(toxic)
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether smoke covers `point` from `eye` at `clock` for a team whose tuning is `tuning`: the one home of
    /// "does smoke hide this" for every query that gives a bot knowledge by looking (noticing, the aim, a spot
    /// or lane checked by looking, a threat spot cleared as seen empty). Planning queries that predict cover from
    /// the map alone do not call it.
    pub(super) fn covers(&self, clock: u32, tuning: &super::tuning::SmokeTuning, eye: Vec3, point: Vec3) -> bool {
        self.veil(clock, tuning).hides(eye, point)
    }

    /// What a team's eyes go by at `clock` (match ms): the clouds if one has smoke now,
    /// else [`Veil::Clear`] (no line is tested).
    pub(super) fn veil(&self, clock: u32, tuning: &super::tuning::SmokeTuning) -> Veil<'_> {
        let at = MatchMs(clock);
        let forming = Forming::of(tuning);
        if !self.0.iter().any(|c| c.radius_formed(at, forming).is_some()) {
            return Veil::Clear;
        }
        Veil::Smoke {
            clouds: &self.0,
            at,
            thin_m: tuning.thin_m.get(),
            forming,
        }
    }
}

/// What a bot's eyes go by: no smoke to read, or the clouds at a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Veil<'a> {
    /// No cloud is read: the sight is the bullet mesh's alone (the switch off, or no smoke in the match now).
    #[default]
    Clear,
    Smoke {
        clouds: &'a [Cloud],
        at: MatchMs,
        /// A line inside a cloud for this long or more hides, metres (`SmokeTuning::thin_m`).
        thin_m: f32,
        /// From when a cloud hides (`SmokeTuning::forming_client`).
        forming: Forming,
    },
}

/// Total length of the segment `a -> b` covered by the 1D union of `[t0, t1]` intervals across
/// `clouds` (optionally excluding `except`), metres. Uses a stack buffer for up to 16 clouds
/// (zero heap allocation in normal matches) and guarantees the result never exceeds `a.distance(b)`
/// even when multiple smoke clouds overlap.
fn union_inside_m(
    clouds: &[Cloud],
    a: Vec3,
    b: Vec3,
    at: MatchMs,
    forming: Forming,
    except: Option<CloudKey>,
) -> f32 {
    let len = (b - a).length();
    if !len.is_finite() || len <= 0.0 {
        return 0.0;
    }
    let mut stack = [(0.0f32, 0.0f32); 16];
    let mut count = 0usize;
    let mut overflow: Option<Vec<(f32, f32)>> = None;
    for cloud in clouds {
        if except.is_some_and(|key| cloud.key() == key) {
            continue;
        }
        let Some(span) = cloud.inside_interval(a, b, at, forming) else {
            continue;
        };
        if let Some(vec) = &mut overflow {
            vec.push(span);
        } else if count < stack.len() {
            stack[count] = span;
            count += 1;
        } else {
            let mut vec = Vec::with_capacity(stack.len() * 2);
            vec.extend_from_slice(&stack);
            vec.push(span);
            overflow = Some(vec);
        }
    }
    let spans: &mut [(f32, f32)] = match &mut overflow {
        Some(vec) => vec.as_mut_slice(),
        None => &mut stack[..count],
    };
    if spans.is_empty() {
        return 0.0;
    }
    if spans.len() == 1 {
        return (spans[0].1 - spans[0].0) * len;
    }
    // Insertion sort on the small interval slice by start parameter `t0`.
    for i in 1..spans.len() {
        let mut j = i;
        while j > 0 && spans[j].0 < spans[j - 1].0 {
            spans.swap(j - 1, j);
            j -= 1;
        }
    }
    let mut covered = 0.0f32;
    let (mut cur0, mut cur1) = spans[0];
    for &(t0, t1) in &spans[1..] {
        if t0 <= cur1 {
            cur1 = cur1.max(t1);
        } else {
            covered += cur1 - cur0;
            cur0 = t0;
            cur1 = t1;
        }
    }
    covered += cur1 - cur0;
    covered * len
}

impl Veil<'_> {
    /// Whether smoke hides `b` from `a`: the 1D union of the line's intervals inside active clouds
    /// exceeds `thin_m` (never double-counting overlapping clouds, so `a.distance(b) <= thin_m` is
    /// always visible). No ray is cast.
    pub(super) fn hides(&self, a: Vec3, b: Vec3) -> bool {
        match *self {
            Veil::Clear => false,
            Veil::Smoke { clouds, at, thin_m, forming } => {
                if (b - a).length() <= thin_m {
                    return false;
                }
                // Strictly more, as Valve's `IsLineBlockedBySmoke`.
                union_inside_m(clouds, a, b, at, forming, None) > thin_m
            }
        }
    }

    /// [`Self::hides`] by every cloud but `except` (a line to that cloud itself: is it seen past the others).
    fn hides_except(&self, a: Vec3, b: Vec3, except: CloudKey) -> bool {
        match *self {
            Veil::Clear => false,
            Veil::Smoke { clouds, at, thin_m, forming } => {
                if (b - a).length() <= thin_m {
                    return false;
                }
                union_inside_m(clouds, a, b, at, forming, Some(except)) > thin_m
            }
        }
    }

    /// The `thin_m` threshold when smoke is active, or `None` for [`Veil::Clear`].
    pub(super) fn thin_m(&self) -> Option<f32> {
        match *self {
            Veil::Clear => None,
            Veil::Smoke { thin_m, .. } => Some(thin_m),
        }
    }

    /// Whether any cloud is read.
    #[cfg(test)]
    fn is_clear(&self) -> bool {
        matches!(self, Veil::Clear)
    }
}

/// A smoke thrown and not yet a cloud: the key is down, the grenade in the hand (the view may still turn).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SmokeThrow {
    pub(super) by: Place,
    pub(super) side: Side,
    pub(super) press: MatchMs,
    /// The throw keys that began it, and when one of them went up, once seen: the launch is `arc::launch_at` of the
    /// press and it.
    pub(super) keys: u32,
    pub(super) release: Option<MatchMs>,
    pub(super) grenade: SmokeGrenade,
}

/// How far under a rest point the floor is looked for, metres: a grenade that stopped on a wall (20 of 45 recorded
/// first contacts, `arc.rs`) comes down to the floor under it.
const FLOOR_BELOW_M: f32 = 30.0;

impl SmokeThrow {
    /// The cloud of this throw once the arc put the grenade to rest at `rest`: centred on the floor under it
    /// (`floor`: the first surface of the bullet mesh straight down from just over the rest, none for no map or
    /// none within [`FLOOR_BELOW_M`]: the rest itself). The arc's rest keeps its first contact's height, a wall's
    /// or a slope's; the grenade falls to the floor (the client's physics body), and its particles are placed there.
    pub(super) fn cloud_at(&self, rest: Vec3, floor: impl FnOnce(Vec3) -> Option<f32>) -> Cloud {
        let centre = floor(rest).map_or(rest, |y| Vec3::new(rest.x, y, rest.z));
        Cloud {
            by: self.by,
            side: self.side,
            placed: Placed::Arc,
            centre,
            thrown: self.press,
            pours: self.press.plus(self.grenade.cloud.fuse_ms),
            shape: self.grenade.cloud,
        }
    }
}

/// What the tracker made of a place's smoke throws (a counter, for the logs and the benches).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SmokeCounts {
    /// Smoke throw keys seen.
    pub(super) thrown: u32,
    /// Clouds placed (the arc found a rest).
    pub(super) clouds: u32,
    /// Dropped: the arc found no ground, or the thrower died before the launch with his body never placed (a dead
    /// thrower's smoke is otherwise a cloud in his hand, [`Placed::DeadHand`]).
    pub(super) dropped: u32,
    /// Client patch 180: clouds held longer by their thrower's Dense Smoke, clouds of a thrower with Toxic Smoke, and
    /// clouds a dead thrower's Dead Man's Switch dropped at his body.
    pub(super) held: u32,
    pub(super) toxic: u32,
    pub(super) switch: u32,
    /// Clouds whose grenade a world showed, and how far the first sighting moved them from the arc's rest, decimetres
    /// summed (the arc's error, measured live).
    pub(super) bodies_seen: u32,
    pub(super) moved_dm: u32,
    /// [smoke.bodies] Clouds whose grenade a world first showed moving ([`Placed::LastSeen`]), and how far that moved them
    /// from the arc's rest, decimetres summed; of those, the ones a later world showed at rest.
    pub(super) last_seen: u32,
    pub(super) last_seen_dm: u32,
    pub(super) last_rested: u32,
    /// Clouds paired with a grenade whose blast came after the predicted pour time by more than [`BLAST_MATCH_MS`]
    /// ([`LATE_BLAST_MS`]).
    pub(super) late_paired: u32,
    /// Thrown clouds dropped at their pour time: no world of the flight showed their grenade ([`Flown::unseen`]).
    pub(super) no_grenade: u32,
    /// Clouds poured in a dead thrower's hand ([`Placed::DeadHand`]).
    pub(super) dead_hand: u32,
}

impl std::ops::AddAssign for SmokeCounts {
    fn add_assign(&mut self, other: Self) {
        let Self {
            thrown, clouds, dropped, held, toxic, switch, bodies_seen, moved_dm,
            last_seen, last_seen_dm, last_rested, late_paired, no_grenade, dead_hand,
        } = other;
        self.thrown += thrown;
        self.clouds += clouds;
        self.dropped += dropped;
        self.held += held;
        self.toxic += toxic;
        self.switch += switch;
        self.bodies_seen += bodies_seen;
        self.moved_dm += moved_dm;
        self.last_seen += last_seen;
        self.last_seen_dm += last_seen_dm;
        self.last_rested += last_rested;
        self.late_paired += late_paired;
        self.no_grenade += no_grenade;
        self.dead_hand += dead_hand;
    }
}

/// A cloud's name: who threw it and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CloudKey {
    pub(super) by: Place,
    thrown: MatchMs,
}

impl Cloud {
    pub(super) fn key(&self) -> CloudKey {
        CloudKey {
            by: self.by,
            thrown: self.thrown,
        }
    }
}

/// How a bot came to know a cloud: as a player does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CloudSource {
    /// It saw the cloud: smoking, its middle in the view cone within `smoke.see_m`, a clear line on the map that no
    /// other cloud hides.
    Seen,
    /// It heard the pop: within `smoke.heard_m` while the grenade begins to pour (`smoke.heard_ms`).
    Heard,
    /// Its team's: the thrower knows his own from the pop, his mates `smoke.told_ms` after it (a callout; the
    /// justified-cheat ledger's "own smoke told" row, as `avoid.told_ms` for a mate's frag).
    Told,
}

impl CloudSource {
    #[cfg(test)]
    pub(super) const ALL: [Self; 3] = [Self::Seen, Self::Heard, Self::Told];
}

/// The bot that knows: its place, team and eyes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Watcher {
    pub(super) me: Place,
    pub(super) side: Side,
    pub(super) eye: Vec3,
}

/// The clouds one bot knows of ([`CloudSource`]): never a cloud it had no way to see, hear or be told of. Kept
/// until the cloud ends, with what the bot did about each (its edge watches). The one home of "which clouds a bot
/// knows".
#[derive(Clone, Debug, Default)]
pub(super) struct KnownClouds {
    known: Vec<Known>,
}

#[derive(Clone, Copy, Debug)]
struct Known {
    key: CloudKey,
    #[cfg_attr(not(test), expect(dead_code, reason = "the tests and the bench read it"))]
    source: CloudSource,
    /// When it may next watch the cloud's edge: `None` before its first watch (the one noted).
    next_watch: Option<MatchMs>,
}

/// What an edge watch came to: where to look (the edge on the cloud's floor; the glance looks a chest's height
/// over it), for which cloud, and whether it is the first for it (a note).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EdgeWatch {
    pub(super) at: Vec3,
    pub(super) key: CloudKey,
    pub(super) first: bool,
}

impl KnownClouds {
    /// At a think: the clouds that ended are forgotten, and a cloud not yet known is learnt if the bot sees it
    /// (`sees` of the cloud's middle a metre over its floor: the caller's view cone and map line, within
    /// `smoke.see_m`; and no other cloud hides that line, `veil`, the team's own), hears it pop, or is told of it
    /// ([`CloudSource`]). What it learnt now, by source ([`CloudSource::ALL`]'s order).
    pub(super) fn update(
        &mut self,
        who: Watcher,
        clouds: &Clouds,
        veil: Veil,
        now: u32,
        t: &super::tuning::SmokeTuning,
        sees: impl Fn(Vec3) -> bool,
    ) -> [u32; 3] {
        let at = MatchMs(now);
        let mut learnt = [0; 3];
        self.known.retain(|k| clouds.all().iter().any(|c| c.key() == k.key && c.live_at(at)));
        for cloud in clouds.all() {
            if at < cloud.pours || !cloud.live_at(at) || self.knows(cloud.key()) {
                continue;
            }
            let middle = cloud.centre + Vec3::new(0.0, 1.0, 0.0);
            let source = if told(cloud, who, at, t) {
                Some(CloudSource::Told)
            } else if who.eye.distance_xz(cloud.centre) <= t.heard_m.get() && at < cloud.pours.plus(t.heard_ms) {
                Some(CloudSource::Heard)
            } else if sees(middle) && !veil.hides_except(who.eye, middle, cloud.key()) {
                Some(CloudSource::Seen)
            } else {
                None
            };
            if let Some(source) = source {
                learnt[source as usize] += 1;
                self.known.push(Known {
                    key: cloud.key(),
                    source,
                    next_watch: None,
                });
            }
        }
        learnt
    }

    /// Whether it knows the cloud `key`.
    fn knows(&self, key: CloudKey) -> bool {
        self.known.iter().any(|k| k.key == key)
    }

    /// How it knows the cloud `key`.
    #[cfg(test)]
    fn source(&self, key: CloudKey) -> Option<CloudSource> {
        self.known.iter().find(|k| k.key == key).map(|k| k.source)
    }

    /// The edge of the nearest cloud it knows and was not told is its team's (a cloud of unknown side is watched as
    /// a possible enemy's), within `smoke.watch_m`, still hiding, facing it: where a man coming through would step
    /// out. Due every `smoke.watch_every_ms` per cloud. The bot is outside it (one inside sees nothing to watch).
    pub(super) fn edge_to_watch(
        &mut self,
        who: Watcher,
        feet: Vec3,
        clouds: &Clouds,
        now: u32,
        t: &super::tuning::SmokeTuning,
    ) -> Option<EdgeWatch> {
        let at = MatchMs(now);
        let watch_m = t.watch_m.get();
        let (index, cloud, radius) = self
            .known
            .iter()
            .enumerate()
            .filter(|(_, k)| k.next_watch.is_none_or(|next| at >= next))
            .filter_map(|(i, k)| {
                let cloud = clouds.all().iter().find(|c| c.key() == k.key)?;
                if told(cloud, who, at, t) {
                    return None;
                }
                let radius = cloud.radius_at(at)?;
                let d = feet.distance_xz(cloud.centre);
                (d > radius && d - radius <= watch_m).then_some((i, *cloud, radius))
            })
            .min_by(|a, b| {
                (feet.distance_xz(a.1.centre) - a.2).total_cmp(&(feet.distance_xz(b.1.centre) - b.2))
            })?;
        let toward = (feet - cloud.centre) * (1.0 / feet.distance_xz(cloud.centre).max(1e-3));
        let edge = cloud.centre + Vec3::new(toward.x * radius, 0.0, toward.z * radius);
        let known = &mut self.known[index];
        let first = known.next_watch.is_none();
        known.next_watch = Some(at.plus(t.watch_every_ms));
        Some(EdgeWatch {
            at: edge,
            key: cloud.key(),
            first,
        })
    }
}

/// Whether `who` knows `cloud` is his team's at `at`: he threw it (from its pop), or a mate did and the callout came
/// (`smoke.told_ms` after the pop).
fn told(cloud: &Cloud, who: Watcher, at: MatchMs, t: &super::tuning::SmokeTuning) -> bool {
    cloud.side == who.side && (cloud.by == who.me || at >= cloud.pours.plus(t.told_ms))
}

/// The bench's counts of what smoke did to the bots' eyes, by the bot's team, on this thread (a bench match
/// runs on one thread; the tally reads the change over the match).
#[cfg(test)]
pub(super) mod tally;

#[cfg(test)]
mod tests;

/// The sight paths through a cloud, as a bot meets one: noticing an enemy (`sense`) and the aim's look at its target
/// (`aimpoint::Sight`), over the cloud's life, at its edge and over its top; and the cost of the test.
#[cfg(test)]
mod scenarios;
