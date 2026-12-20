//! Patch 109: the artefact tree's skills the exe computes (docs/notes/artefact-skills.md).
//! The data skills (Quick Hands, Forest Protection, Knowledge of Artifacts) are native
//! modifiers 7, 41 and 39; the others travel packed in modifier 40 (`artefact_power`), parsed
//! once here.
#![forbid(unsafe_code)]

use crate::vostok::{
    ArtefactSkillsOnLandingExit, ArtefactSkillsOnOwnLifeboneExit, ArtefactSkillsOnOwnModifierExit,
    ArtefactSkillsOnOwnModifiersExit, ArtefactSkillsOnOwnOnyxExit, ArtefactSkillsOnTrapContactExit,
    Context, Flow, NoExit, artefact_skills, carry_runtime,
    side::{PlayerRecords, Slot},
};

use artefact_carry::keeper;
use srp_validate::world::{ArtefactWear, SharedSpringMovement, WearRate};

use crate::vostok::types::GameTime;

/// A hit's type (the hit +1Ch; 0.26g's seven, `blunt` gone): 4..7 are the anomalous ones
/// (table 0x92075C), against which armour is the card's isolation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Ranged,
    Blunt,
    Slash,
    Explosive,
    Toxic,
    Radiation,
    Fire,
    Shock,
}

impl HitKind {
    pub fn parse(value: u32) -> Option<Self> {
        Some(match value {
            0 => Self::Ranged,
            1 => Self::Blunt,
            2 => Self::Slash,
            3 => Self::Explosive,
            4 => Self::Toxic,
            5 => Self::Radiation,
            6 => Self::Fire,
            7 => Self::Shock,
            _ => return None,
        })
    }

    fn anomalous(self) -> bool {
        matches!(self, Self::Toxic | Self::Radiation | Self::Fire | Self::Shock)
    }
}

/// The match's Keeper of the Artifacts draw, 1..=6, as srp rolls it once a match and writes it
/// into every kit of every player (modifier 40 bits 9..11), with the skill or not: every game
/// knows the kind at the map's load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw(u8);

impl Draw {
    pub const MOST: u8 = 6;

    pub fn parse(draw: u8) -> Option<Self> {
        (1..=Self::MOST).contains(&draw).then_some(Self(draw))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// Resistance's rank, 0..=5.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Resistance(u8);

impl Resistance {
    pub const MOST: u8 = 5;
    /// Armour a rank against the anomalous types: +5 isolation points (the card x100).
    pub const ARMOUR: f32 = 0.05;
}

/// Resonance's reach (metres, between the feet): a carrier's passives to its teammates (the
/// owner, 2026-11-07: 9 m, was 8 m).
pub const RESONANCE_REACH: f32 = 9.0;

/// Cascade's reach (metres): a carrier's actives to its teammates, Larkspur's heal too (patch 94's
/// Medic, which only Cascade grants) (the owner, 2026-11-07: 6 m, was 5 m).
pub const CASCADE_REACH: f32 = 6.0;

/// The packed skills of a kit's modifier 40: its bits, valid ([`Skills::parse`]). Kept packed, each
/// skill a bit test: the aura reads every carrier's at every modifier getter's call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skills(u32);

impl Skills {
    const KEEPER: u32 = 1 << 3;
    const RESONANCE: u32 = 1 << 4;
    const SPRING: u32 = 1 << 5;
    const ONYX: u32 = 1 << 6;
    const LARKSPUR: u32 = 1 << 7;
    const CASCADE: u32 = 1 << 8;
    const SIGHT: u32 = 1 << 12;
    const LATE: u32 = 1 << 13;
    const COURIER: u32 = 1 << 14;
    const COIL_II: u32 = 1 << 15;
    const SENSE_OF_NATURE: u32 = 1 << 16;
    const GIFTS_OF_NATURE: u32 = 1 << 17;
    const SPONGE_II: u32 = 1 << 18;
    const RATTLE_II: u32 = 1 << 19;
    /// One past the highest payload: bits 0..19 (an f32 holds every integer below 2^24 exactly).
    const END: u32 = 1 << 20;

    /// Bits: 0..2 Resistance, 3 Keeper, 4 Resonance, 5 Spring II, 6 Onyx II, 7 Larkspur II,
    /// 8 Cascade, 9..11 the match's Keeper draw 1..6 (0 none; with the skill or not), 12 Artifact
    /// Sight, 13 a late joiner's kit (srp's mark, survarium::v026g::keeper::LATE), 14 Courier, 15
    /// Coil II, 16 Sense of Nature, 17 Gifts of Nature, 18 Sponge II, 19 Rattle II. Anything else
    /// (a fraction, a negative, a rank past 5, a draw of 7, a bit past 19) is no skill at all.
    pub fn parse(value: f32) -> Option<Self> {
        if !(0.0..Self::END as f32).contains(&value) || value != (value as u32) as f32 {
            return None;
        }
        let bits = value as u32;
        let valid = (bits & 7) as u8 <= Resistance::MOST && ((bits >> 9) & 7) as u8 <= Draw::MOST;
        valid.then_some(Self(bits))
    }

    fn has(self, skill: u32) -> bool {
        self.0 & skill != 0
    }

    fn resistance(self) -> Resistance {
        Resistance((self.0 & 7) as u8)
    }

    /// The kit is a late joiner's (srp took it into the match once in process): Keeper's gift
    /// comes after its first death, not at the match's start.
    pub fn late(self) -> bool {
        self.has(Self::LATE)
    }

    /// Artifact Sight (the owner, 2026-11-07): this game shows the leg quarters of passive
    /// artefacts (patch 111's glow), its own player's too.
    pub fn sight(self) -> bool {
        self.has(Self::SIGHT)
    }

    /// Keeper of the Artifacts taken.
    pub fn keeper(self) -> bool {
        self.has(Self::KEEPER)
    }

    /// Coil II (535; the owner, 2026-12-14): its holder's Coils weaken only enemies ([`Weakens`]).
    pub fn coil_ii(self) -> bool {
        self.has(Self::COIL_II)
    }

    /// Sponge II (536) leaves the thrown copy for either team to take.
    pub fn sponge_ii(self) -> bool {
        self.has(Self::SPONGE_II)
    }

    /// Rattle II (543) protects the crouched holder of a passive Rattle and
    /// everyone receiving this holder's active Rattle at any speed.
    pub fn rattle_ii(self) -> bool {
        self.has(Self::RATTLE_II)
    }

    /// Courier taken: at a respawn into another kit, the artefacts of the kit that died come
    /// along into the new kit's empty containers (crate::artefact_courier).
    pub fn courier(self) -> bool {
        self.has(Self::COURIER)
    }

    /// Sense of Nature (503; the owner, 2026-12-17): an anomaly's artefact born reaches this kit's
    /// player's own game three times as large and as far (crate::artefact_sense).
    pub fn sense_of_nature(self) -> bool {
        self.has(Self::SENSE_OF_NATURE)
    }

    /// Gifts of Nature (514; the owner, 2026-12-17): on this kit's player's own game the artefacts
    /// waiting in the anomalies flash every 12 s (crate::artefact_sense).
    pub fn gifts_of_nature(self) -> bool {
        self.has(Self::GIFTS_OF_NATURE)
    }

    /// The match's Keeper draw (srp writes it into every kit of the match), none in the lobby.
    pub fn draw(self) -> Option<Draw> {
        Draw::parse(((self.0 >> 9) & 7) as u8)
    }

    /// Onyx II: no fall damage while one of the player's Onyx is active.
    pub fn onyx(self) -> bool {
        self.has(Self::ONYX)
    }

    /// Spring II (the owner, 2026-11-05): each carried Spring's reload speed (modifier 13),
    /// +5% while its passive is on and +10% more while its active is, as its other nodes:
    /// (passive, active) node values, 0 without the skill.
    pub fn spring_reload(self) -> (f32, f32) {
        if self.has(Self::SPRING) { (0.05, 0.10) } else { (0.0, 0.0) }
    }

    /// Larkspur II: a Larkspur's activation restores all energy.
    pub fn larkspur(self) -> bool {
        self.has(Self::LARKSPUR)
    }

    /// How far (squared metres) this carrier's artefacts give their `phase` to its teammates:
    /// Resonance its passives within [`RESONANCE_REACH`], Cascade its actives within
    /// [`CASCADE_REACH`].
    pub fn reach(self, phase: Phase) -> Option<f32> {
        match phase {
            Phase::Passive => self.has(Self::RESONANCE).then_some(RESONANCE_REACH * RESONANCE_REACH),
            Phase::Active => self.has(Self::CASCADE).then_some(CASCADE_REACH * CASCADE_REACH),
        }
    }

    /// Resistance: the part's armour `native` against a hit of `kind`, +0.05 a rank for the
    /// anomalous types, before the piercing's subtraction and the native clamp.
    pub fn armour(self, native: f32, kind: HitKind) -> f32 {
        if kind.anomalous() {
            native + f32::from(self.resistance().0) * Resistance::ARMOUR
        } else {
            native
        }
    }
}

/// The Coil's reach (docs/notes/coil.md): its config's `data/active/radius`, metres, between the
/// feet as Resonance's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    squared: f32,
}

impl Reach {
    pub fn of(metres: f32) -> Self {
        Self { squared: metres * metres }
    }

    /// Whether a player `distance_squared` (square metres) away is within it.
    pub fn holds(self, distance_squared: f32) -> bool {
        distance_squared <= self.squared
    }
}

/// How long a Coil fired at `power` disables (docs/notes/coil.md): its active's time as its
/// enable_active set it (the config's duration x modifier 39) at that share, as a worn copy of every
/// kind gives its effect.
pub fn disabling_ms(active_ms: u32, power: f32) -> u32 {
    (active_ms as f32 * power) as u32
}

/// Whom a carrier's Coils weaken (its Interference; the owner, 2026-12-14: "and coil II makes it so
/// weaker part is only applied to enemies, not teammates"): every other player, or with Coil II
/// (535, row IV) its enemies alone (in Free for All everyone is an enemy).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weakens {
    Everyone,
    Enemies,
}

impl Weakens {
    /// A carrier's, by its kit's skills.
    pub fn of(skills: Skills) -> Self {
        if skills.coil_ii() { Self::Enemies } else { Self::Everyone }
    }

    /// Whether a carrier's Coils weaken a player who is (or is not) its teammate.
    pub fn reaches(self, teammate: bool) -> bool {
        match self {
            Self::Everyone => true,
            Self::Enemies => !teammate,
        }
    }
}

/// The Coil's Interference (the owner, 2026-12-14: "other players' artefacts within 10 m of you
/// work at 90%, every single new coil stacks those 10%"; "this should work from the same logic we
/// already have for making artifacts weaker"): the share of power the Coils other players carry
/// near a player take off every artefact of its, each copy its config's share (0.1) times its own
/// wear power, at most [`Room::MOST`] copies in all (a carrier's first 4); what the player's copies
/// keep scales their wear power, the one factor of every effect (`vostok::artefact_skills::power`):
/// a copy worn to 90 % near one Coil works at 81 %.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interference {
    room: Room,
    cut: f32,
}

impl Interference {
    pub fn new() -> Self {
        Self { room: Room::after(0), cut: 0.0 }
    }

    /// Whether one more Coil would count.
    pub fn open(&self) -> bool {
        self.room.open()
    }

    /// A carried Coil's share (its config's share at its wear power), if there is room for it.
    pub fn offer(&mut self, share: f32) {
        if self.room.take() {
            self.cut += share;
        }
    }

    /// The share of their power the player's copies keep.
    pub fn kept(self) -> f32 {
        (1.0 - self.cut).clamp(0.0, 1.0)
    }
}

impl Default for Interference {
    fn default() -> Self {
        Self::new()
    }
}

/// The disabling a player's hud was last told of: the Coil (its registry id) and its activation's
/// time; a new activation that reaches it is told again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Nothing,
    Coil { id: u8, since: u32 },
}

/// The disabling the hud tells of (`Told`), its time left and its Coil's reach (data/active/radius,
/// whole metres).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Disabling {
    pub coil: Told,
    pub left_ms: u32,
    pub reach_m: u16,
}

impl Disabling {
    /// A Coil's disabling, its reach in metres as its config gives it, to the nearest metre.
    pub fn new(coil: Told, left_ms: u32, reach: f32) -> Self {
        Self { coil, left_ms, reach_m: (reach + 0.5) as u16 }
    }
}

/// The message a hud owes now: the disabling of its viewed player it has not told of yet; none
/// while it is the one told, or none disables it.
pub fn owed(told: Told, now: Option<Disabling>) -> Option<Disabling> {
    now.filter(|now| now.coil != told && now.left_ms > 0)
}

/// The three kinds whose passives Resonance can share and the leg glow can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Spring,
    Lifebone,
    Onyx,
}

/// A copy that can lend its effects to teammates. Coil changes the area of its own
/// pulse at activation. Throwing a Sponge has no shared activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedKind {
    Both(Kind),
    Rattle,
}

impl SharedKind {
    pub fn of(kind: keeper::Kind) -> Option<Self> {
        match kind {
            keeper::Kind::Spring => Some(Self::Both(Kind::Spring)),
            keeper::Kind::Larkspur => Some(Self::Both(Kind::Lifebone)),
            keeper::Kind::Onyx => Some(Self::Both(Kind::Onyx)),
            keeper::Kind::Rattle => Some(Self::Rattle),
            keeper::Kind::Sponge | keeper::Kind::Coil => None,
        }
    }
}

/// Step and shot volume for a player's own and shared active Rattles. Each worn
/// copy removes its share of the sound a fresh copy would have removed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RattleGains {
    pub steps: f32,
    pub shots: f32,
}

impl RattleGains {
    pub const NORMAL: Self = Self { steps: 1.0, shots: 1.0 };

    pub fn apply(&mut self, steps: f32, shots: f32, power: f32) {
        let worn = |factor: f32| {
            let factor = factor.clamp(0.0, 1.0);
            if power == 1.0 { factor } else { 1.0 - (1.0 - factor) * power }
        };
        self.steps *= worn(steps);
        self.shots *= worn(shots);
    }
}

/// Whether artefact_base::action spends a use. Sponge II spends charge separately on impact.
/// All carried kinds are eligible for Pilgrim restoration while passive.
pub fn wears(kind: keeper::Kind) -> bool {
    match kind {
        keeper::Kind::Spring | keeper::Kind::Larkspur | keeper::Kind::Onyx | keeper::Kind::Rattle | keeper::Kind::Coil => true,
        keeper::Kind::Sponge => false,
    }
}

/// An artefact's state (+280h) as the tree reads it: 3 its passive (ready or cooling), 4 its
/// active; any other (being collected, its holder dead) gives nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Passive,
    Active,
    Other,
}

impl State {
    pub fn parse(value: u32) -> Self {
        match value {
            3 => Self::Passive,
            4 => Self::Active,
            _ => Self::Other,
        }
    }
}

/// What a carried copy shares: its passive (Resonance) or its active (Cascade).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Passive,
    Active,
}

impl SharedKind {
    /// Spring and Lifebone keep their passive while active. Onyx replaces
    /// it with its active. Rattle's passive always stays with its carrier.
    pub fn gives(self, phase: Phase, state: State) -> bool {
        matches!(
            (self, phase, state),
            (_, Phase::Active, State::Active)
                | (Self::Both(_), Phase::Passive, State::Passive)
                | (Self::Both(Kind::Spring | Kind::Lifebone), Phase::Passive, State::Active)
        )
    }
}

/// A player's passive copies of each kind that count for it (artefact-skills.md, "Leg quarters"):
/// its own copies that count ([`Room::counts_own`]) giving their passive and the copies Resonance
/// shares with it, at most [`Room::MOST`] of a kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Copies {
    spring: u8,
    lifebone: u8,
    onyx: u8,
}

impl Copies {
    /// From each kind's (own, shared) count.
    pub fn of(mut count: impl FnMut(Kind) -> (usize, usize)) -> Self {
        let mut of = |kind| {
            let (own, shared) = count(kind);
            own.saturating_add(shared).min(usize::from(Room::MOST)) as u8
        };
        Self { spring: of(Kind::Spring), lifebone: of(Kind::Lifebone), onyx: of(Kind::Onyx) }
    }

    /// The copies of `kind`: 0 to 4.
    pub fn get(self, kind: Kind) -> u8 {
        match kind {
            Kind::Spring => self.spring,
            Kind::Lifebone => self.lifebone,
            Kind::Onyx => self.onyx,
        }
    }
}

/// The shared copies of one kind and phase a recipient still takes (the owner, 2026-11-05: at
/// most 4 effects of one kind in all, its own included): 4 less its own copies of the kind that
/// count ([`Room::counts_own`]); with 4 own, none shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room(u8);

impl Room {
    pub const MOST: u8 = 4;
    /// A recipient that takes none (a dead one).
    pub const NONE: Room = Room(0);

    /// Whether a player's `nth` own copy of a kind (from 0, in container order, of its copies in
    /// their passive or active) counts for it (the owner, 2026-11-07: at most 4 copies of one kind
    /// count, own copies included, passives and actives): the first [`Room::MOST`]. One past them
    /// (a fifth with Artifact Container) gives nothing: no passive where it is applied, and a press
    /// does not fire it.
    pub fn counts_own(nth: usize) -> bool {
        nth < usize::from(Self::MOST)
    }

    pub fn after(own: usize) -> Self {
        Self(usize::from(Self::MOST).saturating_sub(own) as u8)
    }

    /// Whether there is room for one copy more.
    pub fn open(self) -> bool {
        self.0 > 0
    }

    /// One copy more, if there is room for it.
    pub fn take(&mut self) -> bool {
        let room = self.0 > 0;
        self.0 = self.0.saturating_sub(1);
        room
    }
}

/// The kit lists a Spring's nodes are in (the loader 0x33ACF0 and patch 54): movement 4, aim
/// time 49, stamina regeneration 3 and spending 19, stopping power 42, reload 13. The getters'
/// other indices have nothing shared.
pub const SPRING_LISTS: [u32; 6] = [4, 49, 3, 19, 42, 13];
/// The lists the getter sites call their handlers for: the Springs', and
/// Artifact Hunt's carrier's (patch 171: 2 health regeneration, 4 movement).
pub const HOOKED_LISTS: [u32; 7] = [4, 49, 3, 19, 42, 13, 2];

/// The set scales what the copy has left. Wear and restoration themselves
/// stay in the copy's original units, including when it changes hands.
pub fn effective_power(remaining: f32, bonus: f32) -> f32 {
    remaining * (1.0 + bonus)
}

/// What an Onyx does to a hit it protects against (its protect 0x312BF0), read once from a
/// carried Onyx: its passive's or its active's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnyxProtection {
    pub damage_add: f32,
    pub damage_mul: f32,
    pub piercing_add: f32,
    pub piercing_mul: f32,
    /// The active's most off a hit (absorb_total); none for the passive.
    pub absorb: Option<f32>,
}

impl OnyxProtection {
    pub fn at_power(self, power: f32, damage: f32, piercing: f32) -> (f32, f32) {
        let (d, p) = self.protect(damage, piercing);
        if power == 1.0 { (d, p) } else { (damage + (d - damage) * power, piercing + (p - piercing) * power) }
    }

    /// A hit's (damage, piercing) after it: the passive (D + a) x m; the active
    /// D - min(absorb, D - (D + a) x m); the piercing (P + a) x m either way.
    pub fn protect(self, damage: f32, piercing: f32) -> (f32, f32) {
        let reduced = (damage + self.damage_add) * self.damage_mul;
        let damage = match self.absorb {
            None => reduced,
            Some(absorb) => {
                let taken = damage - reduced;
                damage - if absorb > taken { taken } else { absorb }
            }
        };
        (damage, (piercing + self.piercing_add) * self.piercing_mul)
    }
}

/// One part's regeneration tick: its rate a second, the delay after a hit (ms) and the limit
/// (a fraction of the maximum), as body_part::regenerate has them after its own modifiers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regeneration {
    pub rate: f32,
    pub delay_ms: u32,
    pub limit: f32,
}

/// What a Lifebone's passive does to one part's regeneration tick (its callback 0x312590),
/// read once from a carried Lifebone's record for that part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LifeboneRegeneration {
    pub rate_add: f32,
    pub rate_mul: f32,
    /// Seconds.
    pub delay_add: f32,
    pub delay_mul: f32,
    pub limit_add: f32,
    pub limit_mul: f32,
}

impl LifeboneRegeneration {
    /// A used Sponge heals more slowly. Its recovery ceiling and delay stay the same.
    pub fn at_charge(self, charge: f32) -> Self {
        Self { rate_add: self.rate_add * charge, ..self }
    }

    pub fn at_power(self, tick: Regeneration, power: f32) -> Regeneration {
        if power == 0.0 { return tick; }
        let full = self.apply(tick);
        if power == 1.0 { return full; }
        Regeneration {
            rate: tick.rate + (full.rate - tick.rate) * power,
            limit: tick.limit + (full.limit - tick.limit) * power,
            delay_ms: (tick.delay_ms as f32 + (full.delay_ms as f32 - tick.delay_ms as f32) * power) as u32,
        }
    }

    pub fn apply(self, tick: Regeneration) -> Regeneration {
        // As the callback: the delay as an unsigned float, each step a float, truncated to 64
        // bits (fistp, rounding toward 0) of which the low 32 are kept (a negative wraps).
        let delay = (tick.delay_ms as f32 + self.delay_add * 1000.0) * self.delay_mul;
        Regeneration {
            rate: (tick.rate + self.rate_add) * self.rate_mul,
            delay_ms: delay as i64 as u32,
            limit: (tick.limit + self.limit_add) * self.limit_mul,
        }
    }
}

/// Worn power coming back (the Pilgrim container, `SrpModifier::ArtefactRestore`; the owner,
/// 2026-12-06: "1% per 20 seconds?", then "every 15s"; 2026-12-07: 0.08 %/s): a resting copy's
/// power, kept^uses of full (the quick slot's percent), climbs back at the kit's share of full power
/// per second of game time, a whole use at a time. Its level is the time a line rising at that speed takes from no power to its power
/// (`full_ms` x kept^uses), and a use comes back when the line reaches the next level up.
///
/// The world keeps only the count, so the instants are a function of game time: the use from `u`
/// to `u - 1` comes back at the t with t mod P = level(u - 1) mod P, P the longest step (level(0) -
/// level(1), the first use's). After one comes back, the next follows by the levels' difference
/// exactly; only the first after a use or a pause (an active copy, no kit) waits 0 to P. A tick split
/// anywhere, a rollback and re-simulation, a late join or a replay seek give back the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Restoration {
    full_ms: core::num::NonZeroU32,
}

impl Restoration {
    /// A kit's restoration of `share` of full power per second (its items' summed modifier); none
    /// at or below 0.
    pub fn per_second(share: f32) -> Option<Self> {
        if share.is_nan() || share <= 0.0 {
            return None;
        }
        // The time from no power to full in whole ms, to the nearest (no `round` in no_std; `as`
        // saturates: a share too small for u32 ms takes the longest, one too large a ms). 0.0008
        // is 1 250 000 ms exactly, so every level and step after it is whole ms.
        let ms = (1_000.0 / share + 0.5) as u32;
        Some(Self { full_ms: core::num::NonZeroU32::new(ms).unwrap_or(core::num::NonZeroU32::MIN) })
    }

    pub fn full_ms(self) -> u32 {
        self.full_ms.get()
    }

    /// A copy's level at `uses`: full x kept^uses ms, each step rounded down, 0 once below a ms.
    pub fn level(self, uses: u16, rate: WearRate) -> u32 {
        let mut level = self.full_ms.get();
        for _ in 0..uses {
            if level == 0 {
                break;
            }
            level = Self::kept(level, rate);
        }
        level
    }

    /// floor(level x kept), in u32 alone (the arena has no 64-bit division).
    fn kept(level: u32, rate: WearRate) -> u32 {
        let (kept, of) = rate.kept_ratio();
        level / of * kept + level % of * kept / of
    }

    /// The fewest uses whose level is 0 (at most a few hundred).
    fn empty(self, rate: WearRate) -> u16 {
        let (mut level, mut uses) = (self.full_ms.get(), 0);
        while level != 0 {
            level = Self::kept(level, rate);
            uses += 1;
        }
        uses
    }

    /// A resting copy's wear after the tick of `elapsed` ms that ends at `now`, at its holder's
    /// `rate`: the uses that come back at the instants in (now - elapsed, now].
    pub fn restored(self, wear: ArtefactWear, rate: WearRate, now: GameTime, elapsed: u32) -> ArtefactWear {
        if elapsed == 0 {
            return wear;
        }
        let first = now.0.wrapping_sub(elapsed).wrapping_add(1);
        if first <= now.0 {
            self.restored_in(wear, rate, first, now.0)
        } else {
            // The clock wrapped in the tick: up to its top, then from zero.
            self.restored_in(self.restored_in(wear, rate, first, u32::MAX), rate, 0, now.0)
        }
    }

    /// The use a resting copy gets back next, at `now` (its holder's time, every use up to it given
    /// back): its wear once that use is back and the ms from `now` to that use's instant (at least
    /// 1); none for a fresh copy. The quick slot's climb (`vostok::consumable::Strength`) only.
    pub fn next_use(self, wear: ArtefactWear, rate: WearRate, now: GameTime) -> Option<(ArtefactWear, u32)> {
        let uses = wear.uses().min(self.empty(rate) + 1);
        (uses != 0).then(|| (ArtefactWear::new(uses - 1), self.wait(uses, rate, now.0.wrapping_add(1)) + 1))
    }

    /// The ms from `first` to the first instant at or after it at which a copy's `uses`-th use
    /// comes back (`uses` above 0, at most one past `empty`).
    fn wait(self, uses: u16, rate: WearRate, first: u32) -> u32 {
        // In u32 alone (the arena has no 64-bit division).
        let period = self.full_ms.get() - self.level(1, rate);
        let (phase, past) = (self.level(uses - 1, rate) % period, first % period);
        if phase >= past { phase - past } else { phase + (period - past) }
    }

    /// The uses that come back at the instants in first..=last.
    fn restored_in(self, wear: ArtefactWear, rate: WearRate, first: u32, last: u32) -> ArtefactWear {
        // Every count past the first at level 0 comes back at the same instant as that one.
        let uses = wear.uses().min(self.empty(rate) + 1);
        if uses == 0 {
            return wear;
        }
        // Past the clock's top is past `last`.
        let Some(mut at) = first.checked_add(self.wait(uses, rate, first)).filter(|&at| at <= last) else {
            return wear;
        };
        let mut uses = uses - 1;
        while uses != 0 {
            match at.checked_add(self.level(uses - 1, rate) - self.level(uses, rate)) {
                Some(next) if next <= last => at = next,
                _ => break,
            }
            uses -= 1;
        }
        ArtefactWear::new(uses)
    }
}

/// The kit list a Spring's movement nodes are in: movement_speed (0x2DBB50) reads it when the
/// player's animations are selected (select_animations 0x2D9690), not every tick.
pub const MOVEMENT_LIST: u32 = 4;

/// One sample per place, owned by its active kit and player life. The native player snapshot saves and
/// restores the sample for predictions, history rollbacks, replay seeks and joins; a sample the latest
/// load did not give (a place it omits, a kit it switched) is gone (`vostok::side`).
static MOVEMENTS: PlayerRecords<SharedSpringMovement, { srp_validate::MAX_PLAYERS }> = PlayerRecords::new(Slot::Place);

pub fn on_movement_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(tick) = artefact_skills::MovementTick::at(ctx) {
        let key = tick.owner();
        let value = tick.shared();
        let previous = MOVEMENTS.get(ctx.thread(), key);
        MOVEMENTS.set(ctx.thread(), key, value);
        if previous.is_some_and(|previous| previous != value) {
            tick.reselect();
        }
    }
    Flow::Continue
}

pub fn on_movement_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(key) = artefact_skills::saving_player(ctx)
        && let Some(value) = MOVEMENTS.get(ctx.thread(), key)
    {
        artefact_skills::write_movement(ctx, value);
    }
    Flow::Continue
}

pub fn on_movement_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((key, value)) = artefact_skills::loaded_movement(ctx) {
        MOVEMENTS.loaded(ctx.thread(), key, value);
    }
    Flow::Continue
}

pub fn on_player_construct(ctx: &mut Context<'_>) -> Flow<NoExit> {
    MOVEMENTS.constructed(ctx.thread(), carry_runtime::constructed(ctx));
    Flow::Continue
}

/// Resonance and Cascade at apply_modifier (0x2D5AE6): XMM0 the kit's own float of an index,
/// to which the shared Springs' nodes of that list are added.
pub fn on_shared_modifier(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::shared_modifier(ctx);
    crate::artefact_hunt::shared_modifier(ctx);
    Flow::Continue
}

/// The same in apply_modifiers' loop (0x2D5C18), for each of its indices.
pub fn on_shared_modifiers(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::shared_modifiers(ctx);
    crate::artefact_hunt::shared_modifiers(ctx);
    Flow::Continue
}

/// Resonance and Cascade before a part's protectors (0x32A020): the shared Onyx.
pub fn on_shared_protection(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::shared_protection(ctx);
    Flow::Continue
}

/// Only the logic thread visits the pools of a damage model. Kit, team
/// and place selection stay fixed during this one walk. Any standalone
/// call, including one after an empty walk, must consult the live roster.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pools {
    Outside,
    Candidates(srp_validate::Places),
}

impl crate::vostok::GateState for Pools {
    const INACTIVE: Self = Self::Candidates(srp_validate::Places::EMPTY);
    const FIRST_CALL: Option<Self> = Some(Self::Outside);
}

pub fn on_begin_pools(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let scope = Pools::Candidates(artefact_skills::resonance_candidates(ctx));
    crate::vostok::artefact_skills_gate_Pools.transition(ctx.thread(), |_| (scope, ()));
    Flow::Continue
}

pub fn on_end_pools(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::artefact_skills_gate_Pools.transition(ctx.thread(), |_| (Pools::Outside, ()));
    Flow::Continue
}

/// Resonance at a part's regeneration tick (0x32A53F, before patch 94's): the shared Lifebones.
pub fn on_shared_regeneration(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::shared_regeneration(ctx);
    Flow::Continue
}

/// Cascade's places with each active copy a world saves (artefact_base::serialize, after its
/// cooldown): the teammates its activation reached keep its active to its end.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::save(ctx);
    Flow::Continue
}

/// The same read back by a world's load (artefact_base::deserialize): a rollback and a late joiner
/// give the active to the places its activation reached.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::load(ctx);
    Flow::Continue
}

/// The own cap at patch 54's press (its `ready`, for each copy it would fire): a copy past the 4
/// of its kind that count for its holder does not fire and stays ready.
pub fn on_fire(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::fire(ctx);
    Flow::Continue
}

/// The own cap at apply_modifier's list sum (0x2D5B0C): the player's own Springs past the 4 that
/// count add none of their passive's nodes (the loop's sum given at its end, `Summed`).
pub fn on_own_modifier(ctx: &mut Context<'_>) -> Flow<ArtefactSkillsOnOwnModifierExit> {
    if artefact_skills::own_modifier(ctx) { Flow::Exit(ArtefactSkillsOnOwnModifierExit::Summed) } else { Flow::Continue }
}

/// The same in apply_modifiers' loop (0x2D5C46), for each of its indices.
pub fn on_own_modifiers(ctx: &mut Context<'_>, index: u32) -> Flow<ArtefactSkillsOnOwnModifiersExit> {
    if artefact_skills::own_modifiers(ctx, index) { Flow::Exit(ArtefactSkillsOnOwnModifiersExit::Summed) } else { Flow::Continue }
}

/// The own cap at an Onyx's protect (0x312BF0): a passive Onyx past the 4 that count for its
/// holder leaves the hit as it is.
pub fn on_own_onyx(ctx: &mut Context<'_>) -> Flow<ArtefactSkillsOnOwnOnyxExit> {
    if artefact_skills::onyx_uncounted(ctx) { Flow::Exit(ArtefactSkillsOnOwnOnyxExit::Done) } else { Flow::Continue }
}

/// The own cap at a Lifebone's regeneration modifier (0x312590): a Lifebone past the 4 that count
/// for its holder leaves the part's tick as it is.
pub fn on_own_lifebone(ctx: &mut Context<'_>) -> Flow<ArtefactSkillsOnOwnLifeboneExit> {
    if artefact_skills::lifebone_uncounted(ctx) { Flow::Exit(ArtefactSkillsOnOwnLifeboneExit::Done) } else { Flow::Continue }
}

/// Resistance at body_part_parameters::hit_by_type (0x32A083): XMM0 the part's armour.
pub fn on_isolation(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::isolation(ctx);
    Flow::Continue
}

/// Onyx II at the landing's start: the whole landing is its fall damage, skipped when the player
/// has the skill and an active Onyx.
pub fn on_landing(ctx: &mut Context<'_>) -> Flow<ArtefactSkillsOnLandingExit> {
    if artefact_skills::lands_unhurt(ctx) {
        Flow::Exit(ArtefactSkillsOnLandingExit::Done)
    } else {
        Flow::Continue
    }
}

/// The Coil's activation (artefact_base::action 0x313333, after its enable_active): the artefacts
/// of every other living player in its reach disabled to its active's end.
pub fn on_coil(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::coil_activated(ctx);
    Flow::Continue
}

static TOLD: crate::vostok::GameCell<Told> = crate::vostok::GameCell::new(Told::Nothing);

/// Every frame of a match: the viewed player whose artefacts a Coil disables is told once an
/// activation, "Artifacts disabled for everyone within R m for N s." (the Coil's reach, `%1$s`, and
/// the time left, the movie's `%s`), the message on screen for the time left.
pub fn on_coil_message(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(ui) = crate::vostok::GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let viewed = ui.viewed_place().and_then(|place| srp_validate::Place::new(place.get()));
    let now = viewed.and_then(|place| artefact_skills::longest_disabling(thread, place));
    let told = TOLD.get(thread);
    if let Some(owed) = owed(told, now) {
        let Some(movie) = ui.hud_movie() else { return Flow::Continue };
        let (mut text, mut filled) = ([0; 0x200], [0; 0x200]);
        let text = ui.translate(c"st_coil_disabled_message", &mut text);
        let text = crate::mode_welcome::with_number(text.to_bytes(), owed.reach_m, &mut filled);
        if movie.show_message(text, owed.left_ms) {
            TOLD.set(thread, owed.coil);
        }
    } else if now.is_none() && told != Told::Nothing {
        TOLD.set(thread, Told::Nothing);
    }
    Flow::Continue
}

/// Larkspur II at an artefact's actual activation (artefact_base::action 0x313333).
pub fn on_larkspur(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::larkspur(ctx);
    Flow::Continue
}

/// Spring II, patch 54's entry at a Spring's passive link: its reload nodes' values.
pub fn on_spring_reload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::spring_reload(ctx);
    Flow::Continue
}

pub fn on_wear_init(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::wear_init(ctx);
    Flow::Continue
}

pub fn on_wear_spawn(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::wear_spawn(ctx);
    Flow::Continue
}

pub fn on_wear_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::wear_save(ctx);
    Flow::Continue
}

pub fn on_wear_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::wear_load(ctx);
    Flow::Continue
}

pub fn on_wear_use(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::wear_use(ctx);
    Flow::Continue
}

pub fn on_onyx_passive(ctx: &mut Context<'_>) -> Flow<crate::vostok::ArtefactSkillsOnOnyxPassiveExit> {
    if artefact_skills::onyx_passive(ctx) { Flow::Exit(crate::vostok::ArtefactSkillsOnOnyxPassiveExit::Done) } else { Flow::Continue }
}

pub fn on_onyx_active(ctx: &mut Context<'_>) -> Flow<crate::vostok::ArtefactSkillsOnOnyxActiveExit> {
    if artefact_skills::onyx_active(ctx) { Flow::Exit(crate::vostok::ArtefactSkillsOnOnyxActiveExit::Done) } else { Flow::Continue }
}

pub fn on_heal_amount(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::heal_amount(ctx);
    Flow::Continue
}

/// Skip just this body. An unprotected player can enter on the same tick, and a
/// stationary holder becomes a new entrant when the active ends.
pub fn on_trap_contact(ctx: &mut Context<'_>) -> Flow<ArtefactSkillsOnTrapContactExit> {
    if artefact_skills::bypasses_trap(ctx) {
        Flow::Exit(ArtefactSkillsOnTrapContactExit::Ignore)
    } else {
        Flow::Continue
    }
}

/// Patch 59 asks for the gains of the player making a step or firing a shot.
pub fn on_rattle_gains(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::rattle_gains(ctx);
    Flow::Continue
}

pub fn on_wear_glow(ctx: &mut Context<'_>) -> Flow<crate::vostok::ArtefactSkillsOnWearGlowExit> {
    if artefact_skills::wear_glow(ctx) { Flow::Exit(crate::vostok::ArtefactSkillsOnWearGlowExit::Selected) }
    else { Flow::Continue }
}

pub fn on_fall(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::fall(ctx);
    Flow::Continue
}

pub fn on_fatal_fall(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::fatal_fall(ctx);
    Flow::Continue
}

/// The Pilgrim container's restoration at each player's tick ([`Restoration`]).
pub fn on_restore_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    artefact_skills::restore(ctx);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sponge_charge_only_scales_the_added_healing() {
        let passive = LifeboneRegeneration {
            rate_add: 1.0 / 60.0, rate_mul: 1.0, delay_add: 0.0, delay_mul: 0.0, limit_add: 1.5, limit_mul: 1.0,
        };
        let pool = Regeneration { rate: 0.0, delay_ms: 8000, limit: 0.0 };
        for (uses, charge) in [(0, 1.0), (1, 0.7), (2, 0.49), (3, 0.343)] {
            let effect = passive.at_charge(ArtefactWear::new(uses).power(WearRate::Sponge));
            let scaled = effect.apply(pool);
            assert!((scaled.rate - charge / 60.0).abs() < 1e-8);
            assert_eq!((scaled.delay_ms, scaled.limit), (0, 1.5));
            assert_eq!(effect.at_power(pool, 0.0), pool);
        }
    }

    #[test]
    fn pilgrim_scales_remaining_power_and_onyx_protection() {
        let fresh = effective_power(1.0, 0.15);
        assert_eq!(fresh, 1.15);
        assert!((effective_power(0.8, 0.15) - 0.92).abs() < 1e-6);
        assert_eq!(effective_power(0.8, 0.0), 0.8);
        let onyx = OnyxProtection {
            damage_add: 0.0, damage_mul: 0.35, piercing_add: 0.0, piercing_mul: 0.35, absorb: Some(5.0),
        };
        let (damage, piercing) = onyx.at_power(fresh, 1.0, 1.0);
        assert!((damage - 0.2525).abs() < 1e-6);
        assert!((piercing - 0.2525).abs() < 1e-6);
        assert_eq!(disabling_ms(10_000, fresh), 11_500);
    }

    #[test]
    fn a_restoration_brings_power_back_at_its_share_per_second() {
        use WearRate::{Master, Standard};
        let one = Restoration::per_second(0.0008).unwrap();
        assert_eq!(one.full_ms(), 1_250_000);
        assert_eq!(Restoration::per_second(0.0016).unwrap().full_ms(), 625_000);
        for none in [0.0, -1.0, f32::NAN, f32::NEG_INFINITY] {
            assert_eq!(Restoration::per_second(none), None, "{none}");
        }
        assert_eq!(Restoration::per_second(f32::INFINITY).unwrap().full_ms(), 1);
        assert_eq!(Restoration::per_second(1e-9).unwrap().full_ms(), u32::MAX);
        // A level is the time from no power to the copy's: 1250 s x kept^uses.
        let levels = |rate| (0..5).map(|uses| one.level(uses, rate)).collect::<std::vec::Vec<_>>();
        assert_eq!(levels(Standard), [1_250_000, 1_000_000, 800_000, 640_000, 512_000]);
        assert_eq!(levels(WearRate::Sponge), [1_250_000, 875_000, 612_500, 428_750, 300_125]);
        assert_eq!(levels(Master), [1_250_000, 1_125_000, 1_012_500, 911_250, 820_125]);
        // Each tick's uses back, ending at `now`.
        let tick = |rate, uses: u16, now: u32, elapsed| one.restored(ArtefactWear::new(uses), rate, GameTime(now), elapsed).uses();
        // One use spent: back at the multiples of 250 s (the step from 80 % to full), 125 s at the
        // Master's (90 %).
        assert_eq!((tick(Standard, 1, 249_950, 50), tick(Standard, 1, 250_000, 50), tick(Standard, 1, 250_050, 50)), (1, 0, 1));
        assert_eq!((tick(Master, 1, 124_999, 50), tick(Master, 1, 125_049, 50)), (1, 0));
        assert_eq!(tick(Standard, 1, 250_000, 0), 1);
        assert_eq!(tick(Standard, 0, 250_000, 50), 0);
        // Three spent: the first back when the line reaches 64 % (50 s past a multiple of 250 s), the
        // next 200 s later (64 % to 80 %), the last 250 s after that.
        let mut uses = 3;
        let mut changes = std::vec::Vec::new();
        for now in (1_050..=1_000_000).step_by(50) {
            let next = tick(Standard, uses, now, 50);
            if next != uses {
                changes.push((now, next));
            }
            uses = next;
        }
        assert_eq!(changes, [(50_000, 2), (250_000, 1), (500_000, 0)]);
        // Any split of the same time gives back the same: 50 ms ticks, uneven ones, one long one.
        let run = |rate, uses, steps: &[u32]| {
            let mut now = 1_000u32;
            steps.iter().fold(uses, |uses, &step| {
                now += step;
                tick(rate, uses, now, step)
            })
        };
        for total in [49_000, 50_000, 250_000, 1_000_000, 1_700_000] {
            let even = std::vec![50; total as usize / 50];
            let mut uneven = std::vec::Vec::new();
            let mut left = total;
            for step in [33, 17, 50, 1, 49, 7, 4_000].iter().cycle() {
                if left == 0 {
                    break;
                }
                let step = (*step).min(left);
                uneven.push(step);
                left -= step;
            }
            for rate in [Standard, Master, WearRate::Sponge] {
                for uses in [1, 2, 7, 40, 500] {
                    let all = [run(rate, uses, &even), run(rate, uses, &uneven), run(rate, uses, &[total])];
                    assert!(all.iter().all(|&left| left == all[0]), "{total} {rate:?} {uses}: {all:?}");
                }
            }
        }
        // Full within 1250 s plus one period (250 s standard, 125 s Master, 375 s Sponge).
        for rate in [Standard, Master, WearRate::Sponge] {
            let bound = one.full_ms() + (one.full_ms() - one.level(1, rate));
            for uses in [1, 5, 63, 64, 1_000, u16::MAX] {
                assert_eq!(tick(rate, uses, bound, bound), 0, "{rate:?} {uses}");
            }
        }
        // Spent without end: the uses below a ms of the line all come back at once, at the first
        // multiple of 250 s; the next one by the step above them.
        let empty = one.empty(Standard);
        assert_eq!((one.level(empty - 1, Standard) > 0, one.level(empty, Standard)), (true, 0));
        assert_eq!(tick(Standard, 1_000, 249_999, 249_999), 1_000);
        assert_eq!(tick(Standard, 1_000, 250_000, 250_000), empty);
        // The clock's wrap: a tick over it gives back what the two ticks either side do.
        for (uses, now, elapsed) in [(1, 10, 20), (5, 300_000, 900_000), (60, 5, 2_000_000)] {
            let first = elapsed - now - 1;
            let split = tick(Standard, tick(Standard, uses, u32::MAX, first), now, now + 1);
            assert_eq!(tick(Standard, uses, now, elapsed), split, "{uses} {now} {elapsed}");
        }
    }

    #[test]
    fn the_next_use_is_back_at_the_instant_the_restoration_gives_it() {
        use WearRate::{Master, Standard};
        let one = Restoration::per_second(0.0008).unwrap();
        let next = |rate, uses, now| one.next_use(ArtefactWear::new(uses), rate, GameTime(now)).map(|(wear, ms)| (wear.uses(), ms));
        // The 49% and 70% Sponge steps use the same clock as its quick slot.
        assert_eq!(next(WearRate::Sponge, 2, 0), Some((1, 125_000)));
        assert_eq!(next(WearRate::Sponge, 1, 125_000), Some((0, 375_000)));
        // Three spent, back at 50 s, 250 s and 500 s.
        assert_eq!([next(Standard, 3, 0), next(Standard, 3, 49_999)], [Some((2, 50_000)), Some((2, 1))]);
        assert_eq!([next(Standard, 2, 50_000), next(Standard, 2, 249_999)], [Some((1, 200_000)), Some((1, 1))]);
        assert_eq!([next(Standard, 1, 250_000), next(Standard, 0, 250_000)], [Some((0, 250_000)), None]);
        // At 90% the fifth use returns at 820125 mod 125000 = 70125 ms, the fourth a step later.
        assert_eq!(next(Master, 5, 36_250), Some((4, 33_875)));
        let five = ArtefactWear::new(5);
        let before = one.restored(five, Master, GameTime(70_124), 33_874);
        assert_eq!((before.uses(), next(Master, before.uses(), 70_124)), (5, Some((4, 1))));
        let after = one.restored(before, Master, GameTime(70_125), 1);
        assert_eq!((after.uses(), next(Master, after.uses(), 70_125)), (4, Some((3, 911_250 - 820_125))));
        // Spent again at once: the next return is a whole period away.
        assert_eq!(next(Master, 5, 70_125), Some((4, 125_000)));
        // A count past the last level comes back as the last level's.
        assert_eq!(next(Master, u16::MAX, 0).map(|(uses, _)| uses), Some(one.empty(Master)));
        // Ticked and asked together: a use's instant stays put until it is back, at that instant.
        let (mut uses, mut back) = (3, 50_000);
        for now in (50..=500_000).step_by(50) {
            let restored = one.restored(ArtefactWear::new(uses), Standard, GameTime(now), 50).uses();
            if restored != uses {
                assert_eq!((restored, now), (uses - 1, back));
            }
            match next(Standard, restored, now) {
                Some((after, left)) if restored == uses => assert_eq!((after, now + left), (uses - 1, back)),
                Some((_, left)) => back = now + left,
                None => assert_eq!(restored, 0),
            }
            uses = restored;
        }
        assert_eq!(uses, 0);
    }

    #[test]
    fn a_coil_reaches_10_m_and_disables_for_its_power_s_share_of_its_time() {
        let reach = Reach::of(10.0);
        assert!(reach.holds(0.0) && reach.holds(100.0) && !reach.holds(100.01));
        assert!(!reach.holds(f32::NAN) && !Reach::of(f32::NAN).holds(0.0));
        // 10 s fresh, 8 s after a use, 6.4 s after two (each use keeps 80 %), with Knowledge of
        // Artifacts' +25 % in the time enable_active set.
        let fresh = ArtefactWear::FRESH;
        let ms = |uses: u16, active| disabling_ms(active, ArtefactWear::new(uses).power(WearRate::Standard));
        assert_eq!((ms(0, 10_000), ms(1, 10_000), ms(2, 10_000), ms(1, 12_500)), (10_000, 8_000, 6_400, 10_000));
        assert_eq!(disabling_ms(10_000, fresh.power(WearRate::Master)), 10_000);
        assert_eq!(disabling_ms(10_000, 0.0), 0);
    }

    #[test]
    fn interference_takes_10_percent_a_coil_at_most_four_scaled_by_each_one_s_wear() {
        let kept = |shares: &[f32]| {
            let mut taken = Interference::new();
            for &share in shares {
                taken.offer(share);
            }
            taken.kept()
        };
        let worn = |uses: u16| 0.1 * ArtefactWear::new(uses).power(WearRate::Standard);
        assert_eq!(kept(&[]), 1.0);
        assert!((kept(&[0.1]) - 0.9).abs() < 1e-6 && (kept(&[0.1, 0.1]) - 0.8).abs() < 1e-6);
        assert!((kept(&[0.1, 0.1, 0.1]) - 0.7).abs() < 1e-6);
        // At most 4 count, whoever carries them: a fifth takes nothing.
        assert!((kept(&[0.1; 5]) - 0.6).abs() < 1e-6 && (kept(&[0.1; 8]) - 0.6).abs() < 1e-6);
        // A worn Coil's share is its power's share of 10 %: two uses, 6.4 %.
        assert!((kept(&[worn(2)]) - 0.936).abs() < 1e-6);
        // Never below none, whatever the config says.
        assert_eq!(kept(&[0.5, 0.5, 0.5]), 0.0);
        // It scales the wear power: a copy at 90 % near one Coil works at 81 %.
        assert!((0.9 * kept(&[0.1]) - 0.81).abs() < 1e-6);
    }

    #[test]
    fn a_hud_is_told_of_each_disabling_once() {
        let first = Disabling::new(Told::Coil { id: 100, since: 5_000 }, 9_950, 10.0);
        assert_eq!(first.reach_m, 10);
        assert_eq!(owed(Told::Nothing, Some(first)), Some(first));
        // Told: not again while it lasts, nor once it is over.
        assert_eq!(owed(first.coil, Some(Disabling { left_ms: 4_000, ..first })), None);
        assert_eq!(owed(first.coil, None), None);
        // Another activation, of the same Coil or another: told again.
        let again = Disabling::new(Told::Coil { id: 100, since: 70_000 }, 10_000, 10.0);
        assert_eq!(owed(first.coil, Some(again)), Some(again));
        let other = Disabling::new(Told::Coil { id: 101, since: 5_000 }, 3_000, 10.0);
        assert_eq!(owed(first.coil, Some(other)), Some(other));
        // A disabling at its end is nothing to tell.
        assert_eq!(owed(Told::Nothing, Some(Disabling { left_ms: 0, ..first })), None);
    }

    #[test]
    fn coil_ii_s_interference_weakens_enemies_alone() {
        assert!(Weakens::Everyone.reaches(true) && Weakens::Everyone.reaches(false));
        assert!(!Weakens::Enemies.reaches(true) && Weakens::Enemies.reaches(false));
        assert_eq!(Weakens::of(Skills::parse(32768.0).unwrap()), Weakens::Enemies);
        assert_eq!(Weakens::of(Skills::parse(16384.0 + 8.0).unwrap()), Weakens::Everyone);
    }

    #[test]
    fn parses_the_packed_ranks_only_exactly() {
        for bad in [-1.0, 0.5, 6.0, 7.0, 510.0, 7.0 * 512.0, 8.0 + 7.0 * 512.0, 1048576.0, 1048576.0 + 508.0, f32::INFINITY, f32::NAN] {
            assert_eq!(Skills::parse(bad), None, "{bad}");
        }
        assert_eq!(Skills::parse(0.0), Some(Skills::default()));
        let full = Skills::parse(509.0).unwrap();
        assert_eq!(full.resistance(), Resistance(5));
        assert!(full.keeper() && full.draw().is_none());
        assert!(full.has(Skills::RESONANCE) && full.spring_reload() == (0.05, 0.10) && full.onyx() && full.larkspur());
        assert!(full.has(Skills::CASCADE));
        for draw in 1..=6u8 {
            let skills = Skills::parse(8.0 + f32::from(draw) * 512.0).unwrap();
            assert!(skills.keeper() && skills.draw() == Draw::parse(draw));
            // Every kit of the match has the draw, a player without the skill too.
            let skills = Skills::parse(f32::from(draw) * 512.0).unwrap();
            assert!(!skills.keeper() && skills.draw().map(Draw::get) == Some(draw));
        }
        assert!(Skills::parse(508.0 + 6.0 * 512.0).is_some());
        // Artifact Sight, bit 12: alone, with every other bit and a draw.
        assert!(Skills::parse(4096.0).unwrap().sight());
        let all = Skills::parse(4096.0 + 508.0 + 6.0 * 512.0).unwrap();
        assert!(all.sight() && all.keeper() && all.has(Skills::CASCADE) && all.draw().map(Draw::get) == Some(6));
        assert!(!full.sight());
        // A late joiner's kit, bit 13.
        assert!(Skills::parse(8192.0 + 8.0 + 512.0).unwrap().late());
        assert!(!all.late());
        // Courier, bit 14: alone and with every other bit.
        assert!(Skills::parse(16384.0).unwrap().courier());
        let every = Skills::parse(16384.0 + 8192.0 + 4096.0 + 508.0 + 6.0 * 512.0).unwrap();
        assert!(every.courier() && every.late() && every.sight() && every.keeper());
        assert!(!all.courier());
        // Sense of Nature and Gifts of Nature, bits 16 and 17: each alone, both with every other bit.
        let sense = Skills::parse(65536.0).unwrap();
        let gifts = Skills::parse(131072.0).unwrap();
        assert!(sense.sense_of_nature() && !sense.gifts_of_nature() && gifts.gifts_of_nature() && !gifts.sense_of_nature());
        let both = Skills::parse(131072.0 + 65536.0 + 32768.0 + 16384.0 + 8192.0 + 4096.0 + 508.0 + 6.0 * 512.0).unwrap();
        assert!(both.sense_of_nature() && both.gifts_of_nature() && both.coil_ii() && both.courier() && both.sight());
        assert_eq!(both.draw().map(Draw::get), Some(6));
        assert!(!every.sense_of_nature() && !every.gifts_of_nature());
    }

    #[test]
    fn every_valid_payload_keeps_each_bit_and_every_other_is_none() {
        // Kept packed: each skill as its own decode of the payload's bits.
        for bits in 0..Skills::END {
            let parsed = Skills::parse(bits as f32);
            let valid = bits & 7 <= 5 && (bits >> 9) & 7 <= 6;
            assert_eq!(parsed.is_some(), valid, "{bits}");
            let Some(skills) = parsed else { continue };
            let bit = |n: u32| bits & (1 << n) != 0;
            assert_eq!(skills.resistance(), Resistance((bits & 7) as u8));
            assert_eq!(skills.draw().map(Draw::get), Some((bits >> 9) & 7).filter(|&draw| draw != 0).map(|draw| draw as u8));
            assert_eq!([skills.keeper(), skills.onyx(), skills.larkspur(), skills.sight(), skills.late(), skills.courier(), skills.coil_ii(),
                        skills.sense_of_nature(), skills.gifts_of_nature(), skills.sponge_ii(), skills.rattle_ii()],
                       [bit(3), bit(6), bit(7), bit(12), bit(13), bit(14), bit(15), bit(16), bit(17), bit(18), bit(19)], "{bits}");
            assert_eq!(skills.spring_reload(), if bit(5) { (0.05, 0.10) } else { (0.0, 0.0) });
            assert_eq!((skills.reach(Phase::Passive).is_some(), skills.reach(Phase::Active).is_some()), (bit(4), bit(8)));
            assert_eq!(Skills::parse(bits as f32 + 0.5), None);
        }
    }

    #[test]
    fn resistance_adds_isolation_to_the_anomalous_types_only() {
        for rank in 0..=5u8 {
            let skills = Skills::parse(f32::from(rank)).unwrap();
            for value in 0..8 {
                let kind = HitKind::parse(value).unwrap();
                let want = if value >= 4 { 0.3 + 0.05 * f32::from(rank) } else { 0.3 };
                assert!((skills.armour(0.3, kind) - want).abs() < 1e-6, "{rank} {kind:?}");
            }
        }
        assert_eq!(HitKind::parse(8), None);
    }

    #[test]
    fn resonance_reaches_9_m_with_passives_and_cascade_6_m_with_actives() {
        let none = Skills::parse(0.0).unwrap();
        let resonance = Skills::parse(16.0).unwrap();
        let cascade = Skills::parse(256.0).unwrap();
        let both = Skills::parse(16.0 + 256.0).unwrap();
        for phase in [Phase::Passive, Phase::Active] {
            assert_eq!(none.reach(phase), None);
        }
        assert_eq!((resonance.reach(Phase::Passive), resonance.reach(Phase::Active)), (Some(81.0), None));
        assert_eq!((cascade.reach(Phase::Passive), cascade.reach(Phase::Active)), (None, Some(36.0)));
        assert_eq!((both.reach(Phase::Passive), both.reach(Phase::Active)), (Some(81.0), Some(36.0)));
    }

    #[test]
    fn cascade_can_lend_a_rattle_but_never_copies_a_coil_or_sponge() {
        assert_eq!(SharedKind::of(keeper::Kind::Rattle), Some(SharedKind::Rattle));
        assert_eq!(SharedKind::of(keeper::Kind::Coil), None);
        assert_eq!(SharedKind::of(keeper::Kind::Sponge), None);
    }

    #[test]
    fn active_rattles_multiply_their_worn_step_and_shot_gains() {
        let mut gains = RattleGains::NORMAL;
        gains.apply(0.0, 0.5, 0.5);
        assert_eq!(gains, RattleGains { steps: 0.5, shots: 0.75 });
        gains.apply(0.5, 0.0, 0.5);
        assert_eq!(gains, RattleGains { steps: 0.375, shots: 0.375 });
        gains.apply(0.0, 0.0, 0.0);
        assert_eq!(gains, RattleGains { steps: 0.375, shots: 0.375 });
        gains.apply(-0.1, 0.0, 1.0);
        assert_eq!(gains, RattleGains { steps: 0.0, shots: 0.0 });
    }

    #[test]
    fn copies_count_own_and_shared_up_to_four() {
        let copies = Copies::of(|kind| match kind {
            Kind::Spring => (1, 0),
            Kind::Lifebone => (2, 3),
            Kind::Onyx => (6, 0),
        });
        assert_eq!((copies.get(Kind::Spring), copies.get(Kind::Lifebone), copies.get(Kind::Onyx)), (1, 4, 4));
        assert_eq!(Copies::default().get(Kind::Spring), 0);
    }

    #[test]
    fn a_recipient_takes_at_most_four_copies_its_own_first() {
        // Two own Springs and three shared: two of them count.
        let mut room = Room::after(2);
        assert_eq!([room.take(), room.take(), room.take()], [true, true, false]);
        for own in 0..=6 {
            let mut room = Room::after(own);
            let taken = (0..8).filter(|_| room.take()).count();
            assert_eq!(taken, 4usize.saturating_sub(own), "{own}");
        }
        // Own copies count up to 4 too: a fifth (Artifact Container) gives nothing.
        assert_eq!((0..6).filter(|&nth| Room::counts_own(nth)).count(), 4);
        assert!(Room::counts_own(3) && !Room::counts_own(4));
    }

    #[test]
    fn cascade_shares_each_active_and_resonance_only_the_three_passives() {
        use {Kind::*, Phase::*, SharedKind::*};
        for state in [3, 4, 0, 1, 2, 5] {
            let state = State::parse(state);
            for kind in [Spring, Lifebone] {
                assert_eq!(Both(kind).gives(Passive, state), state != State::Other, "{kind:?} {state:?}");
            }
            assert_eq!(Both(Onyx).gives(Passive, state), state == State::Passive);
            assert!(!Rattle.gives(Passive, state));
            for kind in [Both(Spring), Both(Lifebone), Both(Onyx), Rattle] {
                assert_eq!(kind.gives(Active, state), state == State::Active);
            }
        }
    }

    #[test]
    fn onyx_and_lifebone_shares_do_what_their_native_code_does() {
        // The release's Onyx: passive x0.95, active x0.25 taking at most 5.
        let passive = OnyxProtection { damage_add: 0.0, damage_mul: 0.95, piercing_add: 0.0, piercing_mul: 0.95, absorb: None };
        let active = OnyxProtection { damage_mul: 0.25, piercing_mul: 0.25, absorb: Some(5.0), ..passive };
        assert_eq!(passive.protect(100.0, 0.4), (95.0, 0.4 * 0.95));
        assert_eq!(active.protect(4.0, 0.4), (1.0, 0.1));
        assert_eq!(active.protect(100.0, 0.4), (95.0, 0.1));
        let lifebone = LifeboneRegeneration { rate_add: 0.1, rate_mul: 1.0, delay_add: 0.0, delay_mul: 1.0, limit_add: 1.0, limit_mul: 1.0 };
        let tick = Regeneration { rate: 0.03, delay_ms: 8000, limit: 0.5 };
        let once = lifebone.apply(tick);
        assert_eq!((once.rate, once.delay_ms, once.limit), (0.03 + 0.1, 8000, 1.5));
        let sooner = LifeboneRegeneration { delay_add: -2.0, delay_mul: 0.5, ..lifebone };
        assert_eq!(sooner.apply(tick).delay_ms, 3000);
        // Below 0 wraps, as the native's (the delay then never ends).
        assert_eq!(LifeboneRegeneration { delay_add: -9.0, ..sooner }.apply(tick).delay_ms, u32::MAX - 499);
    }
}
