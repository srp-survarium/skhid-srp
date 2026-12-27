//! Medical skill decisions. Two unused profile modifiers transport exact
//! integers: 43 the tree's original ranks, 45 the combo skills' (Numb Legs,
//! Take Cover, Unflinching, Concentration, Second Wind, Sharp Eye, Fleet Foot). Two more, 9 and 10, are summed
//! from the kit's items like any modifier: their regeneration (the
//! Regeneration booster). No new world state or snapshot side table.
#![forbid(unsafe_code)]

use crate::vostok::{drug::Effect, effect};
use crate::vostok::{Context, Flow, NoExit, medical};

/// What the kit's items add to passive regeneration (the Regeneration
/// booster's built-in modifications 1290, 1300; regeneration-booster.md),
/// parsed once from the two sums of the kit's modifier lists.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Regeneration {
    /// Milliseconds off the delay after a hit, on top of Metabolism's.
    sooner_ms: u32,
    /// Fraction of the maximum added to the limit regeneration stops at.
    raise: f32,
}

impl Regeneration {
    /// `delay_s`: seconds added to the delay (only sooner, at most 60 s);
    /// `limit`: fraction added to the limit (0 or more). None otherwise.
    pub fn parse(delay_s: f32, limit: f32) -> Option<Self> {
        ((-60.0..=0.0).contains(&delay_s) && limit.is_finite() && limit >= 0.0).then(|| Self {
            sooner_ms: (-delay_s * 1000.0 + 0.5) as u32,
            raise: limit,
        })
    }

    /// Whether a pool's tick at `rate` (a second) regenerates at all; one
    /// that does not keeps its delay and limit whatever the modifiers.
    pub fn regenerates(rate: f32) -> bool {
        rate > 0.0
    }

    /// The delay (ms) and limit one tick of a pool's regeneration uses. A
    /// pool that does not regenerate (rate 0) keeps its own: raising its
    /// limit would only make the native heal it by nothing.
    pub fn apply(self, rate: f32, delay_ms: u32, limit: f32) -> (u32, f32) {
        if Self::regenerates(rate) {
            (delay_ms.saturating_sub(self.sooner_ms), limit.max((limit + self.raise).min(1.0)))
        } else {
            (delay_ms, limit)
        }
    }
}

/// Whether one of the player's painkillers is active: native set_active's
/// flag (+2B0h), the whole time its pain protection is linked. A medkit's
/// relief (`Source::Medkit`) is not one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Painkiller {
    Inactive,
    Active,
}

/// A drug's pain relief, the painkiller's effect (its pain protection), from
/// its data: a drug with a `damage_protection` record on the pain pool gives
/// it; one whose config also has `data/srp_painkiller_sec` (the Black Market
/// Medkit, content-edit medkit-painkiller-1) gives it only once its heal is
/// over, for that long, without the painkiller's skills (the owner,
/// 2026-12-03; docs/notes/medicines.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relief {
    None,
    /// The painkiller: from the press to its end, Potent Painkiller's.
    Painkiller,
    /// A medkit's, after its heal.
    AfterHeal(ReliefMs),
}

/// How long a medkit's relief lasts, ms, parsed once from its config's
/// seconds (the painkiller's active time, copied by the content build).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReliefMs(u32);

impl ReliefMs {
    /// `srp_painkiller_sec`: a number of seconds from 0 to an hour. Anything
    /// else gives no relief at all (the medkit heals as it did).
    pub fn parse(seconds: Option<f32>) -> Self {
        Self(seconds.filter(|s| (0.0..=3600.0).contains(s)).map_or(0, |s| (s * 1000.0 + 0.5) as u32))
    }
    pub fn ms(self) -> u32 {
        self.0
    }
}

/// A drug in use where its native timers have it (set_active's, both in
/// the world: a late joiner, a resync and a replay read the same), and the
/// whole active time medkit::tick measures them against (`Relief::active_ms`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Course {
    pub delay_ms: u32,
    pub remaining_ms: u32,
    pub active_ms: u32,
}

impl Course {
    /// Its active time has begun: the first active tick (remove_affects, the
    /// drug_activity node linked, 0x33D860) is behind it. set_active(0) and
    /// deserialize tell it by the same test (0x33D54F, 0x33DD99).
    fn begun(self) -> bool {
        self.delay_ms == 0 && self.remaining_ms != self.active_ms
    }
}

/// Who relieves a player's pain at a moment: the painkiller (its skills
/// apply), or a medkit after its heal (none do).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Painkiller,
    Medkit,
}

/// What a bullet that took health does to a drug in use (patch 84).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Nothing: a drug that heals no body (the painkiller, the antitoxin),
    /// or a medkit already in its relief.
    Keep,
    /// set_active(0): the heal ends, what it healed stays.
    Stop,
    /// A medkit's heal ends and its relief starts now: its course jumps to
    /// the relief's `ms` left, its drug_activity node linked first when its
    /// active time had not begun (`link`), as the first active tick links it.
    Relieve { ms: u32, link: bool },
}

impl Relief {
    /// The active time set_active, medkit::tick and deserialize take, from
    /// the configured one (after modifier 34): the painkiller's with Potent
    /// Painkiller, a medkit's heal with its relief after it.
    pub fn active_ms(self, native: f32, skills: Skills) -> f32 {
        match self {
            Relief::None => native,
            Relief::Painkiller => skills.pain_duration_ms(native),
            Relief::AfterHeal(relief) => native + relief.0 as f32,
        }
    }

    /// The relief this drug in use gives now: the painkiller's for its whole
    /// use (its protection is linked from the press, 0x33D638), a medkit's
    /// once its heal is over (the last `ms` of its course).
    pub fn source(self, delay_ms: u32, remaining_ms: u32) -> Option<Source> {
        match self {
            Relief::None => None,
            Relief::Painkiller => Some(Source::Painkiller),
            Relief::AfterHeal(relief) => (delay_ms == 0 && remaining_ms <= relief.0).then_some(Source::Medkit),
        }
    }

    /// The share of one heal tick's amount that falls in the heal: a
    /// medkit's relief heals nothing. `remaining_ms` is the course after the
    /// tick, `elapsed_s` the tick's active seconds (medkit::tick's ms x 0.001).
    pub fn heal_share(self, remaining_ms: u32, elapsed_s: f32) -> f32 {
        let Relief::AfterHeal(relief) = self else {
            return 1.0;
        };
        let elapsed = (elapsed_s * 1000.0 + 0.5) as u32;
        if elapsed == 0 {
            return 1.0;
        }
        let healing = remaining_ms.saturating_add(elapsed).saturating_sub(relief.0).min(elapsed);
        healing as f32 / elapsed as f32
    }

    /// What a bullet that took health does to this drug in use, `heals` the
    /// body or not (`drug::Effect::Heals`).
    pub fn cut(self, heals: bool, course: Course) -> Cut {
        match self {
            _ if !heals => Cut::Keep,
            Relief::AfterHeal(relief) if relief.0 > 0 => {
                if self.source(course.delay_ms, course.remaining_ms).is_some() {
                    Cut::Keep
                } else {
                    Cut::Relieve { ms: relief.0, link: !course.begun() }
                }
            }
            _ => Cut::Stop,
        }
    }
}

/// The pain relief running on a player, each source told apart: the
/// painkiller's skills ask for the painkiller's alone, and both at once is a
/// state of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relieved {
    None,
    Painkiller,
    Medkit,
    Both,
}

impl Relieved {
    pub fn with(self, source: Source) -> Self {
        match (self, source) {
            (Relieved::None, Source::Painkiller) => Relieved::Painkiller,
            (Relieved::None, Source::Medkit) => Relieved::Medkit,
            (Relieved::Painkiller, Source::Medkit) | (Relieved::Medkit, Source::Painkiller) => Relieved::Both,
            (same, _) => same,
        }
    }

    /// What Numb Legs and Unflinching ask: the painkiller's relief.
    pub fn painkiller(self) -> Painkiller {
        match self {
            Relieved::Painkiller | Relieved::Both => Painkiller::Active,
            Relieved::None | Relieved::Medkit => Painkiller::Inactive,
        }
    }
}

impl FromIterator<Source> for Relieved {
    fn from_iter<I: IntoIterator<Item = Source>>(sources: I) -> Self {
        sources.into_iter().fold(Relieved::None, Relieved::with)
    }
}

/// Whether one of the player's antitoxins is active (the same flag; an
/// antitoxin is a drug that heals the infection pool and nothing else).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Antitoxin {
    Inactive,
    Active,
}

/// One source of a player's relief as its drug's course has it: how long
/// it has relieved (a painkiller from its press, a medkit from its heal's
/// end) and how long it still will.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
    pub elapsed_ms: u32,
    pub left_ms: u32,
}

impl Running {
    /// The overlap of two sources: since the later one began, until the
    /// earlier one ends.
    pub fn with(self, other: Running) -> Running {
        Running { elapsed_ms: self.elapsed_ms.min(other.elapsed_ms), left_ms: self.left_ms.min(other.left_ms) }
    }
}

/// Rebuilt each tick from the two live courses. In this wardrobe only the
/// painkiller (#65) protects without healing, and only the green Black Market
/// medkit (#1196) relieves after its heal. A different or additional source
/// keeps the ordinary overdose rule. No state survives a kit change or load.
#[derive(Clone, Copy, Debug, Default)]
pub struct ActiveReliefs {
    painkiller: Option<Running>,
    medkit: Option<Running>,
    other: bool,
}

impl ActiveReliefs {
    pub fn record(&mut self, source: Source, effect: Effect, course: Running) {
        let (slot, expected) = match source {
            Source::Painkiller => (&mut self.painkiller, Effect::ProtectsOnly),
            Source::Medkit => (&mut self.medkit, Effect::Heals),
        };
        self.other |= slot.is_some() || effect != expected;
        *slot = Some(course);
    }

    /// The complete set grants one packed half-percent step as a flag.
    /// The set prevents infection loss while the two reliefs overlap.
    /// Their timers still drive a weaker warning on the viewed player.
    pub fn overdose(self, keys: Option<OverdoseKeys>, stack: impl FnOnce() -> f32) -> Overdose {
        let Some(keys) = keys else { return Overdose::None };
        let overlap = self.painkiller.zip(self.medkit).map(|(p, m)| p.with(m));
        match keys.overdose(overlap) {
            Overdose::Overlapping { elapsed_ms, .. } if !self.other && stack() == 0.005 => {
                Overdose::Protected { elapsed_ms }
            }
            ordinary => ordinary,
        }
    }
}

/// The overdose (the owner, 2026-12-03: "just every single second both are
/// active +20 intoxication damage", "in the same way anomalies make damage
/// (though it cannot be reduced)", growing linearly): the painkiller's
/// config's `data/srp_overdose`, parsed once. None of it: no overdose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverdoseKeys {
    /// The infection pool's loss a second of the overlap (`toxic_per_sec`).
    toxic_per_s: f32,
}

impl OverdoseKeys {
    /// The rate: finite, from 0 to the whole pool (1) a second.
    pub fn parse(toxic_per_s: f32) -> Option<Self> {
        (0.0..=1.0).contains(&toxic_per_s).then_some(Self { toxic_per_s })
    }

    /// The player's state in `overlap` (none: one relief or none).
    pub fn overdose(self, overlap: Option<Running>) -> Overdose {
        match overlap.filter(|o| o.left_ms > 0) {
            Some(overlap) => Overdose::Overlapping { elapsed_ms: overlap.elapsed_ms, keys: self },
            None => Overdose::None,
        }
    }
}

/// The painkiller's relief and a medkit's at once, or not, at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Overdose {
    None,
    /// An eligible pair in the complete Monolith set. No toxic rate.
    Protected { elapsed_ms: u32 },
    /// `elapsed_ms` since the later relief began.
    Overlapping { elapsed_ms: u32, keys: OverdoseKeys },
}

impl Overdose {
    /// Only timing and intensity cross into the display. They cannot cause a hit.
    pub fn warning(self) -> Option<Warning> {
        match self {
            Overdose::None => None,
            Overdose::Protected { elapsed_ms } => Some(Warning { elapsed_ms, intensity: Intensity::Mild }),
            Overdose::Overlapping { elapsed_ms, .. } => Some(Warning { elapsed_ms, intensity: Intensity::Full }),
        }
    }

    /// The infection pool's loss at a simulation tick of `tick_ms`: the rate
    /// x the overlap's time within the tick (the tick's whole length, or the
    /// overlap's elapsed time at its first tick), from the ms the drugs'
    /// timers count, so every game, a late joiner and a resync take the same
    /// dose at the same tick, as a continuous damage zone's tick x its rate;
    /// none without the overlap.
    pub fn toxic_dose(self, tick_ms: u32) -> f32 {
        match self {
            Overdose::None | Overdose::Protected { .. } => 0.0,
            Overdose::Overlapping { elapsed_ms, keys } => keys.toxic_per_s * elapsed_ms.min(tick_ms) as f32 / 1000.0,
        }
    }
}

/// A live overlap on the viewed player. A change of set takes effect on
/// the next frame, even when the previous heartbeat is still in progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Warning {
    elapsed_ms: u32,
    intensity: Intensity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intensity {
    Full,
    Mild,
}

impl Intensity {
    /// Milliseconds per beat at onset and after five seconds. The stock
    /// heartbeat rises from 92 to 150 bpm. Protection keeps it at 70–80.
    fn periods(self) -> (u32, u32) {
        match self {
            Self::Full => (650, 400),
            Self::Mild => (860, 750),
        }
    }
}

/// The overdose's look on the viewed player's screen (the owner, 2026-12-10:
/// "a heartbeat sound", "strong and debilitating", "it can even change
/// rendering to make lights more bright", not "half the screen w/black"): a
/// heartbeat from the overlap's first moment, faster as it goes on, each beat
/// heard and given to the last post-process pass with how far the overlap
/// has gone ([`OverdoseFrame`]); clear the moment it ends. Only the screen:
/// nothing a match computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverdoseLook {
    Clear,
    /// The overlap's ms at which the next beat comes.
    Beating { intensity: Intensity, next_ms: u32 },
}

/// What the screen does at a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverdoseShow {
    /// A heartbeat with the viewed player's display strength.
    Beat(Heartbeat),
    /// The overlap is over: the picture as it was.
    Clear,
}

/// A single beat from the game clock. The render thread only needs the
/// two strengths and its own time since this beat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heartbeat {
    level: f32,
    intensity: Intensity,
}

impl Heartbeat {
    pub fn frame(self, since_beat_ms: u32) -> OverdoseFrame {
        let mut frame = OverdoseFrame::at(self.level, since_beat_ms);
        if self.intensity == Intensity::Mild {
            // The shader uses the level for steady doubling and glare, and
            // the pulse separately for the thump. Scale both, including at 0 ms.
            frame.level *= 0.10;
            frame.pulse *= 0.25;
        }
        frame
    }
}

/// The overdose as one frame's last post-process pass draws it
/// (srp-026g/shaders/sm_4_0/aberration.ps's `overdose`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverdoseFrame {
    /// How far the overlap has gone, 0 to 1.
    level: f32,
    /// The last heartbeat's strength now, 0 to 1.
    pulse: f32,
}

impl OverdoseFrame {
    /// A beat's second thump after its first and its strength; how long
    /// each takes to fade (ms).
    const SECOND_MS: f32 = 170.0;
    const SECOND: f32 = 0.65;
    const FALL_MS: f32 = 300.0;

    /// One thump `t` ms after it: 1, falling to 0 at FALL_MS.
    fn thump(t: f32) -> f32 {
        let left = (1.0 - t / Self::FALL_MS).max(0.0);
        if t >= 0.0 { left * left } else { 0.0 }
    }

    /// The overdose `since_beat_ms` after a beat told with `level`.
    pub fn at(level: f32, since_beat_ms: u32) -> OverdoseFrame {
        let t = since_beat_ms as f32;
        let pulse = Self::thump(t) + Self::SECOND * Self::thump(t - Self::SECOND_MS);
        OverdoseFrame { level: level.clamp(0.0, 1.0), pulse: pulse.min(1.0) }
    }

    /// aberration_parameters.w: 1 + the level's thousandths + the pulse
    /// (its fraction, under 1); 0.26g's 0 is no overdose.
    pub fn carried(self) -> f32 {
        1.0 + (self.level * 1000.0 + 0.5) as u32 as f32 + self.pulse.min(0.999)
    }
}

impl OverdoseLook {
    /// The overlap's ms at which the look is at its full (5 s: a clean
    /// infection pool's whole at 20 a second).
    pub const FULL_MS: u32 = 5000;
    /// A sound take lasts longer than one beat. Stop the previous take
    /// on a switch between mild and full, or when the overlap ends.
    pub fn stops_previous(self, previous: Self) -> bool {
        match (previous, self) {
            (Self::Clear, _) => false,
            (_, Self::Clear) => true,
            (Self::Beating { intensity: from, .. }, Self::Beating { intensity: to, .. }) => from != to,
        }
    }

    /// No warning after expiry or death. An intensity change or rollback
    /// restarts the pulse at the current overlap time without moving a drug timer.
    pub fn frame(self, overlap: Option<Warning>) -> (OverdoseLook, Option<OverdoseShow>) {
        let Some(Warning { elapsed_ms, intensity }) = overlap else {
            let clear = (self != Self::Clear).then_some(OverdoseShow::Clear);
            return (Self::Clear, clear);
        };
        let (first, last) = intensity.periods();
        if let Self::Beating { intensity: old, next_ms } = self
            && old == intensity && elapsed_ms < next_ms && next_ms - elapsed_ms <= first
        {
            return (self, None);
        }
        let level = elapsed_ms.min(Self::FULL_MS) as f32 / Self::FULL_MS as f32;
        let period = first - ((first - last) as f32 * level) as u32;
        let next_ms = elapsed_ms.saturating_add(period);
        (Self::Beating { intensity, next_ms }, Some(OverdoseShow::Beat(Heartbeat { level, intensity })))
    }
}

/// The player's effective crouch (the controller's, which stays crouched
/// under a low ceiling), not the crouch key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Standing,
    Crouched,
}

/// A packed field: its first bit, its width and the most ranks it takes.
struct Field {
    shift: u32,
    bits: u32,
    most: u8,
}
impl Field {
    const fn new(shift: u32, bits: u32, most: u8) -> Self {
        Self { shift, bits, most }
    }
    fn rank(&self, packed: u32) -> Option<u8> {
        let rank = ((packed >> self.shift) & ((1 << self.bits) - 1)) as u8;
        (rank <= self.most).then_some(rank)
    }
    fn unlock(&self, packed: u32) -> Option<bool> {
        self.rank(packed).map(|rank| rank != 0)
    }
}

/// Modifier 43's layout, unchanged since the tree shipped (the five-rank
/// fields kept three bits when their skills went down to two or three ranks,
/// and Brothers in Arms its three as the one-rank unlock it is now).
const PAINKILLER: Field = Field::new(0, 3, 3);
const BANDAGING: Field = Field::new(3, 3, 2);
const METABOLISM: Field = Field::new(6, 3, 3);
const TRAINING: Field = Field::new(9, 3, 3);
const ADRENALIN: Field = Field::new(12, 3, 3);
const MEDICINE: Field = Field::new(15, 1, 1);
const BONES: Field = Field::new(17, 3, 5);
/// Medic left the tree (it returns in another one): its bit stays decoded.
const MEDIC: Field = Field::new(20, 1, 1);
const BROTHERS: Field = Field::new(21, 3, 1);
/// Modifier 45: Numb Legs and Take Cover two bits each, Unflinching and
/// Concentration three each, Second Wind, Sharp Eye and Fleet Foot two; every
/// combination below 65536. Take Cover left the tree (2026-11-19, to be
/// rethought): its field stays decoded.
const NUMB_LEGS: Field = Field::new(0, 2, 2);
const TAKE_COVER: Field = Field::new(2, 2, 2);
const UNFLINCHING: Field = Field::new(4, 3, 4);
const CONCENTRATION: Field = Field::new(7, 3, 3);
const SECOND_WIND: Field = Field::new(10, 2, 3);
const SHARP_EYE: Field = Field::new(12, 2, 3);
const FLEET_FOOT: Field = Field::new(14, 2, 3);
/// Modifier 45's width.
const COMBO_BITS: u32 = 16;

/// Potent Painkiller: ms added to the painkiller's active time, by rank (the
/// owner, 2026-12-10: "10 -> 15/16/17"; its protection the painkiller's own).
const PAIN_DURATION_MS: [f32; 4] = [0.0, 5000.0, 6000.0, 7000.0];
/// Concentration: reload speed added while an antitoxin is active, by rank.
const RELOAD_BONUS: [f32; 4] = [0.0, 0.10, 0.15, 0.20];
/// Second Wind: energy given as an antitoxin's active time begins, by rank.
const ENERGY: [f32; 4] = [0.0, 20.0, 30.0, 40.0];
/// Sharp Eye: aim time taken off while an antitoxin is active, by rank (the
/// owner, 2026-12-06: 12/15/18 %; 5/10/15 % before).
const AIM_BONUS: [f32; 4] = [0.0, 0.12, 0.15, 0.18];
/// Fleet Foot: movement speed added while an antitoxin is active, by rank (the
/// owner, 2026-12-06: "+3/+4/+5 speed bonus").
const SPEED_BONUS: [f32; 4] = [0.0, 0.03, 0.04, 0.05];

/// A packed modifier: an exact integer of `bits` bits, nothing else.
fn packed(value: f32, bits: u32) -> Option<u32> {
    let most = ((1u32 << bits) - 1) as f32;
    ((0.0..=most).contains(&value) && value == (value as u32) as f32).then_some(value as u32)
}

/// The ranks, parsed once from the profile, never an arbitrary float inside
/// the gameplay calculation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skills {
    painkiller: u8,
    bandaging: u8,
    metabolism: u8,
    training: u8,
    adrenalin: u8,
    medicine: bool,
    bones: u8,
    medic: bool,
    brothers: bool,
    numb_legs: u8,
    take_cover: u8,
    unflinching: u8,
    concentration: u8,
    second_wind: u8,
    sharp_eye: u8,
    fleet_foot: u8,
}

impl Skills {
    /// Modifiers 43 and 45 of the kit; None when either is not a valid set.
    pub fn parse(medical: f32, combo: f32) -> Option<Self> {
        let medical = packed(medical, 24)?;
        let combo = packed(combo, COMBO_BITS)?;
        Some(Self {
            painkiller: PAINKILLER.rank(medical)?,
            bandaging: BANDAGING.rank(medical)?,
            metabolism: METABOLISM.rank(medical)?,
            training: TRAINING.rank(medical)?,
            adrenalin: ADRENALIN.rank(medical)?,
            medicine: MEDICINE.unlock(medical)?,
            bones: BONES.rank(medical)?,
            medic: MEDIC.unlock(medical)?,
            brothers: BROTHERS.unlock(medical)?,
            numb_legs: NUMB_LEGS.rank(combo)?,
            take_cover: TAKE_COVER.rank(combo)?,
            unflinching: UNFLINCHING.rank(combo)?,
            concentration: CONCENTRATION.rank(combo)?,
            second_wind: SECOND_WIND.rank(combo)?,
            sharp_eye: SHARP_EYE.rank(combo)?,
            fleet_foot: FLEET_FOOT.rank(combo)?,
        })
    }

    pub fn is_medic(self) -> bool {
        self.medic
    }
    /// Additional Medicine (322): a pocket holds one more medicine.
    pub fn additional_medicine(self) -> bool {
        self.medicine
    }
    pub fn has_adrenalin(self) -> bool {
        self.adrenalin != 0
    }
    pub fn use_time(self, native: f32) -> f32 {
        native * (1.0 - f32::from(self.bandaging) * 0.05)
    }

    /// Potent Painkiller: the painkiller's active time, longer by its rank's
    /// [`PAIN_DURATION_MS`].
    pub fn pain_duration_ms(self, native: f32) -> f32 {
        native + PAIN_DURATION_MS[usize::from(self.painkiller)]
    }

    /// Metabolism: the delay after a hit before a pool regenerates, 0.5 s
    /// sooner a rank (the owner, 2026-12-02).
    pub fn regeneration_delay_ms(self, native: u32) -> u32 {
        native.saturating_sub(u32::from(self.metabolism) * 500)
    }

    pub fn movement_speed(self, native: f32, health: f32) -> f32 {
        if health > 0.0 && health < 0.3 {
            native * (1.0 + f32::from(self.adrenalin) * 0.05)
        } else {
            native
        }
    }

    pub fn limb_health(self, native: f32) -> f32 {
        native * (1.0 + f32::from(self.bones) * 0.1)
    }

    /// Brothers in Arms: a teammate's hit does half its damage.
    pub fn allied_damage(self, native: f32) -> f32 {
        if self.brothers { native * 0.5 } else { native }
    }

    /// Numb Legs: the sprint's stamina a second.
    pub fn sprint_cost(self, native: f32, painkiller: Painkiller) -> f32 {
        match painkiller {
            Painkiller::Active => native * (1.0 - f32::from(self.numb_legs) * 0.2),
            Painkiller::Inactive => native,
        }
    }

    /// Take Cover: what a first-aid kit or bandage heals at this tick.
    pub fn medicine_heal(self, native: f32, stance: Stance) -> f32 {
        match stance {
            Stance::Crouched => native * (1.0 + f32::from(self.take_cover) * 0.1),
            Stance::Standing => native,
        }
    }

    /// Unflinching: the recent hits' stopping power (the slow).
    pub fn stopping_power(self, native: f32, painkiller: Painkiller) -> f32 {
        match painkiller {
            Painkiller::Active => native * (1.0 - f32::from(self.unflinching) * 0.1),
            Painkiller::Inactive => native,
        }
    }

    /// Concentration: a reload's clip speed (a reload state's speed through
    /// modifier 13 reload_speed). The game gave `modified` = B x `factor`,
    /// `factor` = max(0, 1 + S), S the kit's reload bonuses; Concentration adds
    /// its bonus to S: B x (factor + bonus). A factor or a speed not above 0 stays.
    pub fn reload_speed(self, modified: f32, factor: f32, antitoxin: Antitoxin) -> f32 {
        let bonus = RELOAD_BONUS[usize::from(self.concentration)];
        match antitoxin {
            Antitoxin::Active if bonus > 0.0 && modified > 0.0 && factor > 0.0 => {
                modified / factor * (factor + bonus)
            }
            _ => modified,
        }
    }

    /// Sharp Eye: a sight's aim time, raising or lowering it (weapon_core's
    /// instant_aim_start / _end through modifier 49 aim_time). The game gave
    /// `modified` = B x `factor`, `factor` = max(0, 1 + S); Sharp Eye takes its
    /// bonus off S: B x max(0, factor - bonus). A factor or a time not above 0 stays.
    pub fn aim_time(self, modified: f32, factor: f32, antitoxin: Antitoxin) -> f32 {
        let bonus = AIM_BONUS[usize::from(self.sharp_eye)];
        match antitoxin {
            Antitoxin::Active if bonus > 0.0 && modified > 0.0 && factor > 0.0 => {
                modified / factor * (factor - bonus).max(0.0)
            }
            _ => modified,
        }
    }

    /// Fleet Foot: whether a change of `antitoxin` changes how fast the player
    /// moves (a selection of the movement's clips is asked then).
    pub fn has_fleet_foot(self) -> bool {
        self.fleet_foot != 0
    }

    /// Fleet Foot's points of movement speed now: added to modifier 4's sum S
    /// (movement_speed), as the gear's are, while an antitoxin is active.
    fn speed_bonus(self, antitoxin: Antitoxin) -> f32 {
        match antitoxin {
            Antitoxin::Active => SPEED_BONUS[usize::from(self.fleet_foot)],
            Antitoxin::Inactive => 0.0,
        }
    }

    /// Fleet Foot in base_player::movement_speed (the clips' speed): the game
    /// gave `modified` = `ratio` x max(0, 1 + S) (S4, and S20 aimed), before its
    /// floor; the bonus adds to S: `ratio` x (1 + S + bonus). A speed the kit
    /// stopped (0) stays.
    pub fn movement_ratio(self, modified: f32, ratio: f32, antitoxin: Antitoxin) -> f32 {
        let bonus = self.speed_bonus(antitoxin);
        if bonus > 0.0 && modified > 0.0 && ratio > 0.0 { modified + ratio * bonus } else { modified }
    }

    /// Fleet Foot in base_player::max_speed (the step's cap, `desired` x
    /// max(0, 1 + S4)): the desired speed scaled so that the game's multiply
    /// gives `desired` x (`factor` + bonus), `factor` its max(0, 1 + S4). A
    /// factor not above 0 stays.
    pub fn cap_desired(self, desired: f32, factor: f32, antitoxin: Antitoxin) -> f32 {
        let bonus = self.speed_bonus(antitoxin);
        if bonus > 0.0 && factor > 0.0 { desired / factor * (factor + bonus) } else { desired }
    }

    /// Second Wind: the stamina once an antitoxin's active time begins,
    /// `current` raised by the rank's energy, never past `maximum` (nor lowered).
    pub fn second_wind(self, current: f32, maximum: f32) -> f32 {
        current.max((current + ENERGY[usize::from(self.second_wind)]).min(maximum))
    }
}

/// A player's simulation tick: the painkiller's relief and a medkit's at
/// once, the overlap's toxic dose of this tick (`Overdose::toxic_dose`).
pub fn on_overdose_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::overdose_tick(ctx);
    Flow::Continue
}

/// Every frame of a match: the overdose's look on the player the hud shows
/// (its beats fed to the picture and heard), clear at the overlap's end.
pub fn on_overdose_view(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::overdose_view(ctx);
    Flow::Continue
}

/// The frame's last post-process pass chosen: with its aberration while the
/// overdose is fed.
pub fn on_last_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::overdose_last_pass(ctx);
    Flow::Continue
}

/// The last pass's aberration_parameters: the overdose in its w.
pub fn on_aberration_constant(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::overdose_constant(ctx);
    Flow::Continue
}

/// The heartbeat's query came back.
pub fn on_loaded(results: crate::vostok::resources::QueryResults<'_>, tag: crate::vostok::resources::QueryTag) {
    medical::heartbeat_loaded(results, tag);
}

/// The match's scene is left: the beats stopped.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::overdose_left(ctx.thread());
    Flow::Continue
}

/// A part's hit_by_type: the overdose's hit passes over its modifiers,
/// protectors (a worn oxygen tank's, a drug's) and armour (the owner: "it
/// cannot be reduced").
pub fn on_unreduced(ctx: &mut Context<'_>) -> Flow<crate::vostok::MedicalSkillsOnUnreducedExit> {
    if medical::dose_in_flight(ctx.thread()) {
        Flow::Exit(crate::vostok::MedicalSkillsOnUnreducedExit::Unreduced)
    } else {
        Flow::Continue
    }
}

pub fn on_duration_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::duration_start(ctx);
    Flow::Continue
}
pub fn on_duration_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::duration_tick(ctx);
    Flow::Continue
}
pub fn on_duration_restore(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::duration_restore(ctx);
    Flow::Continue
}
pub fn on_use_time(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::use_time(ctx);
    Flow::Continue
}
pub fn on_initialize(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::initialize(ctx);
    Flow::Continue
}
/// One pool's regeneration, past its own regeneration modifiers: the kit's
/// Regeneration (on top of Metabolism's delay, set at initialization).
pub fn on_regenerate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::regenerate(ctx);
    Flow::Continue
}
pub fn on_wound(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::wound(ctx);
    Flow::Continue
}
pub fn on_movement(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::movement(ctx);
    Flow::Continue
}
/// Fleet Foot in movement_speed, where its two branches join before the floor.
pub fn on_speed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::speed(ctx);
    Flow::Continue
}
/// Fleet Foot in max_speed, the step's cap, before its modifier 4.
pub fn on_movement_cap(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::movement_cap(ctx);
    Flow::Continue
}
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::hit(ctx);
    Flow::Continue
}
pub fn on_heal(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::heal(ctx);
    Flow::Continue
}
pub fn on_artefact(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::share_active(ctx);
    Flow::Continue
}
pub fn on_protection(ctx: &mut Context<'_>) -> Flow<crate::vostok::MedicalSkillsOnProtectionExit> {
    medical::protect(ctx);
    Flow::Exit(crate::vostok::MedicalSkillsOnProtectionExit::Returned)
}

/// The most pockets a kit has.
pub const MAX_POCKETS: f32 = 6.0;

/// The native profile getter has already added base, skills and equipment.
/// Cap both the number of pockets (15) and their capacity (17) at return.
pub fn on_pocket_count(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let maximum = match ctx.reg(crate::vostok::Reg::Esi) {
        15 => MAX_POCKETS,
        17 => 5.0,
        _ => return Flow::Continue,
    };
    ctx.set_xmm_f32(0, ctx.xmm_f32(0).clamp(0.0, maximum));
    Flow::Continue
}

/// The shared activation glows (Cascade's, every kind): one activation reaches at most the 20
/// places of the roster, the source among them, each with an effect of its own.
pub fn on_effect_capacity(ctx: &mut Context<'_>) -> Flow<NoExit> {
    for name in [c"artefact_spring", c"artefact_lifebone", c"artefact_onyx", c"artefact_rattle"] {
        effect::effect_capacity(ctx, name, 20);
    }
    Flow::Continue
}

/// Medic's shared actives end at their activation's length.
pub fn on_effect_clock(ctx: &mut Context<'_>) -> Flow<crate::vostok::MedicalSkillsOnEffectClockExit> {
    if effect::timed_clock(ctx) {
        Flow::Exit(crate::vostok::MedicalSkillsOnEffectClockExit::Returned)
    } else {
        Flow::Continue
    }
}

pub fn on_sprint(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::sprint(ctx);
    Flow::Continue
}
pub fn on_medicine_heal(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::medicine_heal(ctx);
    Flow::Continue
}
/// Patch 54's stagger calls this entry after Spring's factor: the one site.
pub fn on_stopping(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::stopping(ctx);
    Flow::Continue
}
/// Concentration at each reload state's clip speed, after its reload modifier.
pub fn on_reload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::reload(ctx);
    Flow::Continue
}
pub fn on_reload_double(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::reload_double(ctx);
    Flow::Continue
}
pub fn on_reload_pistol(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::reload_pistol(ctx);
    Flow::Continue
}
pub fn on_reload_shotgun(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::reload_shotgun(ctx);
    Flow::Continue
}
/// Sharp Eye as the sight comes up and goes down, after the aim-time modifier.
pub fn on_aim_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::aim_start(ctx);
    Flow::Continue
}
pub fn on_aim_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::aim_end(ctx);
    Flow::Continue
}
/// Second Wind as a drug's active time begins (its affects just removed).
pub fn on_drug_begin(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::drug_begin(ctx);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    fn medical(ranks: &[(u32, u32)]) -> f32 {
        ranks.iter().map(|&(rank, shift)| rank << shift).sum::<u32>() as f32
    }
    #[test]
    fn ranks_are_exact_and_invalid_profiles_are_refused() {
        // (shift, most) of modifier 43's ranked fields, then modifier 45's.
        for (shift, most) in [(0, 3), (3, 2), (6, 3), (9, 3), (12, 3), (17, 5), (21, 1)] {
            for rank in 0..=most {
                assert!(Skills::parse(medical(&[(rank, shift)]), 0.0).is_some());
            }
            for rank in most + 1..=7 {
                assert!(Skills::parse(medical(&[(rank, shift)]), 0.0).is_none(), "{shift} {rank}");
            }
        }
        // (shift, most, width) of modifier 45's fields; past the most is no
        // set, Unflinching's 5..7 and Concentration's 4..7 (its old fourth rank) too.
        for (shift, most, width) in [(0, 2, 2), (2, 2, 2), (4, 4, 3), (7, 3, 3), (10, 3, 2), (12, 3, 2), (14, 3, 2)] {
            for rank in 0..=most {
                assert!(Skills::parse(0.0, (rank << shift) as f32).is_some());
            }
            for rank in most + 1..1 << width {
                assert!(Skills::parse(0.0, (rank << shift) as f32).is_none(), "{shift} {rank}");
            }
        }
        for invalid in [-1.0, 0.5, f32::NAN, f32::INFINITY, 16_777_216.0] {
            assert!(Skills::parse(invalid, 0.0).is_none());
        }
        for invalid in [-1.0, 0.5, f32::NAN, f32::INFINITY, 65536.0] {
            assert!(Skills::parse(0.0, invalid).is_none());
        }
        let ranks = medical(&[(3, 0), (2, 3), (3, 6), (3, 9), (3, 12), (1, 15), (5, 17), (1, 21)]);
        // The tree's full set: Numb Legs 2, Unflinching 4, Concentration 3,
        // Second Wind 3, Sharp Eye 3 and Fleet Foot 3, 2 + 4 x 16 + 3 x 128 +
        // 3 x 1024 + 3 x 4096 + 3 x 16384.
        let full = Skills::parse(ranks, 64962.0).unwrap();
        assert_eq!(
            (full.numb_legs, full.take_cover, full.unflinching, full.concentration, full.second_wind, full.sharp_eye, full.fleet_foot),
            (2, 0, 4, 3, 3, 3, 3)
        );
        assert!(!full.is_medic());
    }
    #[test]
    fn top_rank_effects_and_thresholds() {
        let s = Skills {
            painkiller: 3,
            bandaging: 2,
            metabolism: 3,
            adrenalin: 3,
            bones: 5,
            brothers: true,
            ..Skills::default()
        };
        for (rank, want) in [(0, 10_000.0), (1, 15_000.0), (2, 16_000.0), (3, 17_000.0)] {
            assert_eq!(Skills { painkiller: rank, ..Skills::default() }.pain_duration_ms(10_000.0), want, "{rank}");
        }
        assert!((s.use_time(1000.0) - 900.0).abs() < 0.001);
        assert_eq!(s.regeneration_delay_ms(5_500), 4_000);
        assert_eq!(s.regeneration_delay_ms(1_000), 0);
        assert_eq!(Skills::default().regeneration_delay_ms(5_500), 5_500);
        assert_eq!(s.movement_speed(4.0, 0.3), 4.0);
        assert!((s.movement_speed(4.0, 0.299) - 4.6).abs() < 0.00001);
        assert!((s.movement_speed(4.0, 0.199) - 4.6).abs() < 0.00001);
        assert_eq!(s.movement_speed(4.0, 0.0), 4.0);
        assert_eq!(s.limb_health(0.5), 0.75);
        // Brothers in Arms' one rank: the half its two ranks of 25% gave.
        assert_eq!(s.allied_damage(0.6), 0.3);
        assert_eq!(Skills::default().allied_damage(0.6), 0.6);
    }
    #[test]
    fn regeneration_starts_sooner_and_goes_to_full_health() {
        // The booster: -2 s, +100 % of the limit; a Metabolism is
        // already in the pool's delay (5.5 s - 1.5 s).
        let booster = Regeneration::parse(-2.0, 1.0).unwrap();
        assert_eq!(booster.apply(0.03, 8_000, 0.5), (6_000, 1.0));
        assert_eq!(booster.apply(0.03, 5_500, 0.2), (3_500, 1.0));
        assert_eq!(booster.apply(0.1, 8_000, 1.0), (6_000, 1.0));
        assert_eq!(booster.apply(0.03, 1_000, 0.5), (0, 1.0));
        // A pool without regeneration keeps its own.
        assert_eq!(booster.apply(0.0, 0, 0.0), (0, 0.0));
        // No items: the native's.
        assert_eq!(Regeneration::parse(0.0, 0.0).unwrap().apply(0.03, 8_000, 0.2), (8_000, 0.2));
        assert_eq!(Regeneration::default().apply(0.03, 8_000, 0.5), (8_000, 0.5));
        // Two of them never pass full health; part of the way stays part.
        assert_eq!(Regeneration::parse(-4.0, 2.0).unwrap().apply(0.03, 8_000, 0.5), (4_000, 1.0));
        assert_eq!(Regeneration::parse(0.0, 0.25).unwrap().apply(0.03, 8_000, 0.5), (8_000, 0.75));
        for (delay, limit) in [(0.5, 0.0), (-61.0, 0.0), (f32::NAN, 0.0), (0.0, -0.1), (0.0, f32::INFINITY)] {
            assert!(Regeneration::parse(delay, limit).is_none(), "{delay} {limit}");
        }
    }
    #[test]
    fn combo_skills_need_their_condition() {
        for rank in 0..=2u8 {
            let s = Skills { numb_legs: rank, take_cover: rank, ..Skills::default() };
            let r = f32::from(rank);
            assert_eq!(s.sprint_cost(10.0, Painkiller::Inactive), 10.0);
            assert!((s.sprint_cost(10.0, Painkiller::Active) - 10.0 * (1.0 - 0.2 * r)).abs() < 1e-5);
            assert_eq!(s.medicine_heal(0.5, Stance::Standing), 0.5);
            assert!((s.medicine_heal(0.5, Stance::Crouched) - 0.5 * (1.0 + 0.1 * r)).abs() < 1e-6);
        }
        for rank in 0..=4u8 {
            let s = Skills { unflinching: rank, ..Skills::default() };
            let r = f32::from(rank);
            assert_eq!(s.stopping_power(0.4, Painkiller::Inactive), 0.4);
            assert!((s.stopping_power(0.4, Painkiller::Active) - 0.4 * (1.0 - 0.1 * r)).abs() < 1e-6);
        }
        // Four ranks of 10%: the same -40% the two ranks of 20% gave.
        let top = Skills { unflinching: 4, ..Skills::default() };
        assert!((top.stopping_power(1.0, Painkiller::Active) - 0.6).abs() < 1e-6);
    }
    #[test]
    fn concentration_adds_to_the_reload_bonuses_while_an_antitoxin_is_active() {
        // Clip speed B 0.8; S 0 (no gear) and S +0.12 (Quick Hands 3): the
        // game's B x (1 + S), then +0.10/+0.15/+0.20 added to S.
        for s in [0.0, 0.12] {
            let factor = 1.0 + s;
            for (rank, bonus) in [(0, 0.0), (1, 0.10), (2, 0.15), (3, 0.20)] {
                let skills = Skills { concentration: rank, ..Skills::default() };
                let want = 0.8 * (factor + bonus);
                assert!((skills.reload_speed(0.8 * factor, factor, Antitoxin::Active) - want).abs() < 1e-6, "{s} {rank}");
                assert_eq!(skills.reload_speed(0.8 * factor, factor, Antitoxin::Inactive), 0.8 * factor);
            }
        }
        let top = Skills { concentration: 3, ..Skills::default() };
        // A reload the kit stopped (factor 0) or a clip of no speed stays.
        assert_eq!(top.reload_speed(0.0, 0.0, Antitoxin::Active), 0.0);
        assert_eq!(top.reload_speed(0.0, 1.0, Antitoxin::Active), 0.0);
        assert!(top.reload_speed(f32::NAN, 1.0, Antitoxin::Active).is_nan());
        // Unflinching is no Concentration.
        let unflinching = Skills { unflinching: 4, ..Skills::default() };
        assert_eq!(unflinching.reload_speed(0.8, 1.0, Antitoxin::Active), 0.8);
    }
    #[test]
    fn sharp_eye_takes_off_the_aim_time_while_an_antitoxin_is_active() {
        // Aim time B 0.4 s; S 0 and S -0.12 (Accuracy 3): the game's
        // B x (1 + S), then -0.12/-0.15/-0.18 added to S.
        for s in [0.0, -0.12] {
            let factor = 1.0 + s;
            for (rank, bonus) in [(0, 0.0), (1, 0.12), (2, 0.15), (3, 0.18)] {
                let skills = Skills { sharp_eye: rank, ..Skills::default() };
                let want = 0.4 * (factor - bonus);
                assert!((skills.aim_time(0.4 * factor, factor, Antitoxin::Active) - want).abs() < 1e-6, "{s} {rank}");
                assert_eq!(skills.aim_time(0.4 * factor, factor, Antitoxin::Inactive), 0.4 * factor);
            }
        }
        let top = Skills { sharp_eye: 3, ..Skills::default() };
        // Never below an instant aim; none or a stopped one stays.
        assert_eq!(top.aim_time(0.04, 0.1, Antitoxin::Active), 0.0);
        assert!((top.aim_time(0.4, 1.0, Antitoxin::Active) - 0.328).abs() < 1e-6);
        assert_eq!(top.aim_time(0.0, 1.0, Antitoxin::Active), 0.0);
        assert_eq!(top.aim_time(0.0, 0.0, Antitoxin::Active), 0.0);
        // Concentration is no Sharp Eye.
        let concentration = Skills { concentration: 3, ..Skills::default() };
        assert_eq!(concentration.aim_time(0.4, 1.0, Antitoxin::Active), 0.4);
    }
    #[test]
    fn fleet_foot_adds_to_the_movement_bonuses_while_an_antitoxin_is_active() {
        // A state's ratio 1.2; S 0, S -0.1 (the weight) and S +0.15 (gear):
        // the game's ratio x (1 + S), then +0.03/+0.04/+0.05 added to S.
        for s in [0.0f32, -0.1, 0.15] {
            let factor = 1.0 + s;
            for (rank, bonus) in [(0u8, 0.0f32), (1, 0.03), (2, 0.04), (3, 0.05)] {
                let skills = Skills { fleet_foot: rank, ..Skills::default() };
                assert_eq!(skills.has_fleet_foot(), rank > 0);
                let want = 1.2 * (factor + bonus);
                let clip = skills.movement_ratio(1.2 * factor, 1.2, Antitoxin::Active);
                assert!((clip - want).abs() < 1e-6, "{s} {rank}");
                assert_eq!(skills.movement_ratio(1.2 * factor, 1.2, Antitoxin::Inactive), 1.2 * factor);
                // The cap: desired 3.5, which the game multiplies by the factor.
                let cap = skills.cap_desired(3.5, factor, Antitoxin::Active) * factor;
                assert!((cap - 3.5 * (factor + bonus)).abs() < 1e-5, "{s} {rank}");
                assert_eq!(skills.cap_desired(3.5, factor, Antitoxin::Inactive), 3.5);
            }
        }
        let top = Skills { fleet_foot: 3, ..Skills::default() };
        // A speed the kit stopped (S -1 or below) stays stopped.
        assert_eq!(top.movement_ratio(0.0, 1.2, Antitoxin::Active), 0.0);
        assert_eq!(top.cap_desired(3.5, 0.0, Antitoxin::Active), 3.5);
        // Sharp Eye is no Fleet Foot.
        let sharp = Skills { sharp_eye: 3, ..Skills::default() };
        assert_eq!(sharp.movement_ratio(1.2, 1.2, Antitoxin::Active), 1.2);
        assert!(!sharp.has_fleet_foot());
    }
    #[test]
    fn second_wind_gives_its_energy_up_to_the_maximum() {
        for (rank, energy) in [(0, 0.0), (1, 20.0), (2, 30.0), (3, 40.0)] {
            let s = Skills { second_wind: rank, ..Skills::default() };
            assert_eq!(s.second_wind(10.0, 100.0), 10.0 + energy, "{rank}");
        }
        let top = Skills { second_wind: 3, ..Skills::default() };
        assert_eq!(top.second_wind(80.0, 100.0), 100.0);
        assert_eq!(top.second_wind(100.0, 100.0), 100.0);
        // Above a lowered maximum it is not taken away.
        assert_eq!(top.second_wind(90.0, 70.0), 90.0);
    }
    #[test]
    fn a_medkits_relief_follows_its_heal() {
        // The Black Market Medkit: 1 s of heal, then the painkiller's 10 s.
        let relief = Relief::AfterHeal(ReliefMs::parse(Some(10.0)));
        let skills = Skills { painkiller: 3, ..Skills::default() };
        assert_eq!(relief.active_ms(1000.0, skills), 11_000.0, "no Potent Painkiller");
        assert_eq!(Relief::Painkiller.active_ms(10_000.0, skills), 17_000.0);
        // In its use time and its heal: no relief; then the medkit's, never the painkiller's.
        assert_eq!(relief.source(500, 11_000), None);
        assert_eq!(relief.source(0, 10_001), None);
        assert_eq!(relief.source(0, 10_000), Some(Source::Medkit));
        assert_eq!(Relief::Painkiller.source(500, 10_000), Some(Source::Painkiller));
        assert_eq!(Relief::None.source(0, 1), None);
        // A tick wholly in the heal heals all of it, one in the relief nothing, one across the
        // boundary its part (remaining after the tick, the tick's seconds).
        assert_eq!(relief.heal_share(10_500, 0.05), 1.0);
        assert_eq!(relief.heal_share(9_950, 0.05), 0.0);
        assert_eq!(relief.heal_share(9_980, 0.05), 0.6);
        assert_eq!(Relief::None.heal_share(0, 0.05), 1.0);
        // A config without a usable length: no relief, the heal whole.
        assert_eq!(ReliefMs::parse(None).ms(), 0);
        assert_eq!(ReliefMs::parse(Some(f32::NAN)).ms(), 0);
        assert_eq!(ReliefMs::parse(Some(-1.0)).ms(), 0);
    }
    #[test]
    fn a_bullet_turns_a_medkits_heal_into_its_relief() {
        let relief = Relief::AfterHeal(ReliefMs::parse(Some(10.0)));
        let course = |delay_ms, remaining_ms| Course { delay_ms, remaining_ms, active_ms: 11_000 };
        // In the use time, or its delay just over before the first active tick: the node is linked then.
        assert_eq!(relief.cut(true, course(800, 11_000)), Cut::Relieve { ms: 10_000, link: true });
        assert_eq!(relief.cut(true, course(0, 11_000)), Cut::Relieve { ms: 10_000, link: true });
        // In the heal: the node is linked already.
        assert_eq!(relief.cut(true, course(0, 10_400)), Cut::Relieve { ms: 10_000, link: false });
        // In the relief: as the painkiller, not stopped.
        assert_eq!(relief.cut(true, course(0, 10_000)), Cut::Keep);
        assert_eq!(Relief::Painkiller.cut(false, course(0, 5_000)), Cut::Keep);
        assert_eq!(Relief::None.cut(true, course(0, 5_000)), Cut::Stop);
        assert_eq!(Relief::AfterHeal(ReliefMs::parse(None)).cut(true, course(0, 500)), Cut::Stop);
    }
    #[test]
    fn the_painkiller_skills_see_the_painkillers_relief_alone() {
        use Source::{Medkit, Painkiller as Pk};
        assert_eq!([Medkit].into_iter().collect::<Relieved>(), Relieved::Medkit);
        assert_eq!([Medkit, Pk].into_iter().collect::<Relieved>(), Relieved::Both);
        assert_eq!([Pk, Pk].into_iter().collect::<Relieved>(), Relieved::Painkiller);
        assert_eq!(core::iter::empty().collect::<Relieved>(), Relieved::None);
        assert_eq!(Relieved::Medkit.painkiller(), Painkiller::Inactive);
        assert_eq!(Relieved::Both.painkiller(), Painkiller::Active);
    }
    #[test]
    fn an_overlap_beats_faster_as_it_goes_on_and_clears_at_its_end() {
        let full = |elapsed_ms| Some(Warning { elapsed_ms, intensity: Intensity::Full });
        let beat = |level| Some(OverdoseShow::Beat(Heartbeat { level, intensity: Intensity::Full }));
        let look = OverdoseLook::Clear;
        assert_eq!(look.frame(None), (OverdoseLook::Clear, None));
        // its first moment beats at once, at the slowest
        let (look, show) = look.frame(full(0));
        assert_eq!((look, show), (OverdoseLook::Beating { intensity: Intensity::Full, next_ms: 650 }, beat(0.0)));
        assert_eq!(look.frame(full(600)), (look, None));
        let (look, show) = look.frame(full(650));
        assert_eq!(show, beat(0.13));
        assert_eq!(look, OverdoseLook::Beating { intensity: Intensity::Full, next_ms: 650 + 618 });
        // at its full and past it: the fastest, the level 1
        assert_eq!(look.frame(full(6000)), (OverdoseLook::Beating { intensity: Intensity::Full, next_ms: 6400 }, beat(1.0)));
        // a rollback far before the next beat beats again from there
        let far = OverdoseLook::Beating { intensity: Intensity::Full, next_ms: 4000 };
        assert_eq!(far.frame(full(1000)).0, OverdoseLook::Beating { intensity: Intensity::Full, next_ms: 1000 + 600 });
        // the end, wherever it comes
        assert_eq!(look.frame(None), (OverdoseLook::Clear, Some(OverdoseShow::Clear)));
        // the beats over a whole 5 s overlap: about 9, each period shorter
        let (mut look, mut beats) = (OverdoseLook::Clear, vec![]);
        for at in (0..5000).step_by(50) {
            let (next, show) = look.frame(full(at));
            if let Some(OverdoseShow::Beat(_)) = show {
                beats.push(at);
            }
            look = next;
        }
        assert!((9..=10).contains(&beats.len()), "{beats:?}");
        assert!(beats.windows(3).all(|w| w[2] - w[1] <= w[1] - w[0]), "{beats:?}");
    }
    #[test]
    fn a_frame_carries_its_level_and_pulse_in_one_number() {
        let at = |level, ms| OverdoseFrame::at(level, ms).carried();
        // the beat's first thump, its fall, the second thump, the rest
        assert!((at(0.0, 0) - 1.999).abs() < 1e-4);
        assert!(at(0.0, 160) < at(0.0, 170), "the second thump");
        assert!(at(0.0, 2000) - 1.0 < 1e-3);
        // the level in whole thousandths, the pulse its fraction, as the shader reads them back
        let w = at(0.5, 100);
        assert_eq!((w - 1.0).floor(), 500.0);
        assert!(((w - w.floor()) - (1.0 - 100.0 / 300.0f32).powi(2)).abs() < 1e-3);
        assert_eq!((at(1.7, 0) - 1.0).floor(), 1000.0, "the level is at most 1");
        assert!(at(0.0, 0) > 0.5, "an overdose is never 0.26g's 0");
    }
    #[test]
    fn green_medkit_and_painkiller_keep_both_reliefs_in_either_order() {
        use crate::srp_modifiers::{SrpModifier, with_set};
        use srp_modifier_kinds::{SetLine, SetLines};
        let kind = SrpModifier::GreenMedkitStack;
        let marker = SetLine::new(kind, 0.005).unwrap();
        let other = SetLine::new(SrpModifier::QuietSteps, 0.10).unwrap();
        let keys = OverdoseKeys::parse(0.2);
        let green = Relief::AfterHeal(ReliefMs::parse(Some(10.0)));
        assert_eq!(green.source(1, 11_000), None);
        assert_eq!(green.source(0, 10_001), None);
        let g = (green.source(0, 9_000).unwrap(), Effect::Heals,
                 Running { elapsed_ms: 1_000, left_ms: 9_000 });
        let p = (Relief::Painkiller.source(0, 5_000).unwrap(), Effect::ProtectsOnly,
                 Running { elapsed_ms: 6_000, left_ms: 5_000 });
        for pair in [[p, g], [g, p]] {
            let mut active = ActiveReliefs::default();
            let mut relieved = Relieved::None;
            for (source, effect, course) in pair {
                active.record(source, effect, course);
                relieved = relieved.with(source);
            }
            assert_eq!(relieved, Relieved::Both);
            assert_eq!(relieved.painkiller(), Painkiller::Active);
            let from_kit = |lines: &[SetLine]| {
                let packed = SetLines::of(lines).unwrap().modifier();
                active.overdose(keys, || with_set(0.0, packed, kind))
            };
            for marked in [from_kit(&[marker]), from_kit(&[other, marker]), from_kit(&[marker, other])] {
                assert_eq!(marked, Overdose::Protected { elapsed_ms: 1_000 });
                assert_eq!(marked.toxic_dose(50), 0.0);
                assert_eq!(marked.warning(), Some(Warning { elapsed_ms: 1_000, intensity: Intensity::Mild }));
            }
            for ordinary in [from_kit(&[]), from_kit(&[other])] {
                assert_eq!(ordinary.warning(), Some(Warning { elapsed_ms: 1_000, intensity: Intensity::Full }));
                assert!((ordinary.toxic_dose(50) - 0.01).abs() < 1e-7);
                let (beating, show) = OverdoseLook::Clear.frame(ordinary.warning());
                assert_eq!(show, Some(OverdoseShow::Beat(Heartbeat { level: 0.2, intensity: Intensity::Full })));
                // A kit or spectator switch must replace even a pending beat immediately.
                let (mild, warning) = beating.frame(from_kit(&[marker]).warning());
                assert_eq!(warning, Some(OverdoseShow::Beat(Heartbeat { level: 0.2, intensity: Intensity::Mild })));
                assert_eq!(mild.frame(ordinary.warning()), (beating, show));
                assert!(mild.stops_previous(beating));
                assert!(beating.stops_previous(mild));
                assert!(OverdoseLook::Clear.stops_previous(mild));
            }
        }
    }

    #[test]
    fn protected_warning_has_a_slow_beat_and_two_reduced_thumps_but_never_a_hit() {
        let protected = |elapsed_ms| Overdose::Protected { elapsed_ms };
        let mut look = OverdoseLook::Clear;
        let mut beats = vec![];
        for ms in 0..=10_000 {
            let active = protected(ms);
            assert_eq!(active.toxic_dose(50), 0.0);
            let (next, change) = look.frame(active.warning());
            assert!(!next.stops_previous(look));
            if let Some(OverdoseShow::Beat(beat)) = change {
                beats.push(ms);
                let peak = beat.frame(0);
                assert!((0.0..=0.1).contains(&peak.level));
                assert_eq!(peak.pulse, 0.25);
                assert!(beat.frame(170).pulse > beat.frame(160).pulse);
                assert_eq!(beat.frame(470).pulse, 0.0);
                assert!((1.0..=101.25).contains(&peak.carried()));
                if ms >= 5_000 {
                    assert_eq!(peak.carried(), 101.25);
                }
            }
            look = next;
        }
        assert_eq!(beats[0..2], [0, 860]);
        assert!(beats.windows(2).all(|pair| (750..=860).contains(&(pair[1] - pair[0]))));
        assert_eq!((beats.len(), beats[beats.len() - 1] - beats[beats.len() - 2]), (13, 750));
        let (again, restarted) = look.frame(protected(0).warning());
        assert_eq!((again, restarted), OverdoseLook::Clear.frame(protected(0).warning()));
        assert_eq!(look.frame(Overdose::None.warning()), (OverdoseLook::Clear, Some(OverdoseShow::Clear)));
        assert_eq!(OverdoseLook::Clear.frame(None), (OverdoseLook::Clear, None));
    }

    #[test]
    fn no_new_overlap_for_missing_expired_or_unrelated_medicines() {
        let running = Running { elapsed_ms: 12, left_ms: 50 };
        let expired = Running { left_ms: 0, ..running };
        let keys = OverdoseKeys::parse(0.2);
        let mut active = ActiveReliefs::default();
        let unused = || panic!("a partial, invalid or expired course must not read the set");
        assert_eq!(active.overdose(keys, unused), Overdose::None);
        active.record(Source::Painkiller, Effect::ProtectsOnly, running);
        assert_eq!(active.overdose(keys, unused), Overdose::None);
        let mut both = active;
        both.record(Source::Medkit, Effect::Heals, running);
        assert_eq!(both.overdose(None, unused), Overdose::None);
        for value in [0.0, -0.005, f32::NAN, f32::INFINITY, 0.01] {
            let ordinary = both.overdose(keys, || value);
            assert!((ordinary.toxic_dose(50) - 0.0024).abs() < 1e-7);
        }
        let mut medkit = ActiveReliefs::default();
        medkit.record(Source::Medkit, Effect::Heals, running);
        assert_eq!(medkit.overdose(keys, unused), Overdose::None);
        medkit.record(Source::Painkiller, Effect::ProtectsOnly, expired);
        active.record(Source::Medkit, Effect::Heals, expired);
        for timed_out in [medkit, active] {
            assert_eq!(timed_out.overdose(keys, unused), Overdose::None);
        }
        for (killer, kit) in [(Effect::Heals, Effect::Heals),
                              (Effect::ProtectsOnly, Effect::Antitoxin),
                              (Effect::ProtectsOnly, Effect::ProtectsOnly)] {
            let mut unrelated = ActiveReliefs::default();
            unrelated.record(Source::Painkiller, killer, running);
            unrelated.record(Source::Medkit, kit, running);
            assert_eq!(unrelated.overdose(keys, unused).warning(), Some(Warning { elapsed_ms: 12, intensity: Intensity::Full }));
        }
        both.record(Source::Medkit, Effect::Heals, running);
        assert_eq!(both.overdose(keys, unused).warning(), Some(Warning { elapsed_ms: 12, intensity: Intensity::Full }));
    }

    #[test]
    fn an_overlap_costs_its_rate_a_second() {
        let keys = OverdoseKeys::parse(0.2).unwrap();
        let at = |elapsed_ms, left_ms| keys.overdose(Some(Running { elapsed_ms, left_ms }));
        // One relief alone, or the overlap over: nothing.
        assert_eq!(keys.overdose(None), Overdose::None);
        assert_eq!(at(3_000, 0), Overdose::None);
        assert_eq!(Overdose::None.toxic_dose(33), 0.0);
        // The first tick: the overlap's part of it; then each tick whole.
        assert!((at(10, 5_000).toxic_dose(33) - 0.002).abs() < 1e-7);
        assert!((at(1_010, 5_000).toxic_dose(50) - 0.01).abs() < 1e-7);
        // 2.9 s of 29 ticks of 100 ms: 58 of the pool's 100.
        let total: f32 = (1..=29).map(|tick| at(tick * 100, 2_900 - tick * 100 + 1).toxic_dose(100)).sum();
        assert!((total - 0.58).abs() < 1e-5, "{total}");
        // The overlap: since the later source began, until the earlier ends.
        let painkiller = Running { elapsed_ms: 6_000, left_ms: 5_000 };
        let medkit = Running { elapsed_ms: 1_000, left_ms: 9_000 };
        assert_eq!(painkiller.with(medkit), Running { elapsed_ms: 1_000, left_ms: 5_000 });
        for refused in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
            assert!(OverdoseKeys::parse(refused).is_none(), "{refused}");
        }
    }
}
