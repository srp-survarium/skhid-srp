//! Medical skill decisions. Two unused profile modifiers transport exact
//! integers: 43 the tree's original ranks, 45 the combo skills' (Numb Legs,
//! Take Cover, Unflinching, Concentration, Second Wind). Two more, 9 and 10, are summed
//! from the kit's items like any modifier: their regeneration (the
//! Regeneration booster). No new world state or snapshot side table.
#![forbid(unsafe_code)]

use crate::vostok::effect::{self, KeptEffect};
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag};
use crate::vostok::world::Player;
use crate::vostok::{Context, Flow, GameCell, NoExit, medical};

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

/// Being drunk (the owner, 2026-12-03: the painkiller and the Black Market
/// Medkit's relief at once, "you get heavily debuffed, but get a double
/// bonus too", STALKER's vodka at its strongest; "starts 2 seconds into
/// usage, so it has skill component to it"): the painkiller's config's
/// `data/srp_drunk`, parsed once. None of it: never drunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrunkKeys {
    /// From the overlap's start to the effect's.
    delay_ms: u32,
    /// Its rise after the delay and its fall before the overlap's end.
    fade_ms: u32,
    /// The aimed sway's and every shot's dispersion's factor at full strength.
    sway: f32,
    dispersion: f32,
    /// Where the game effect's track has its fall (its time, seconds).
    fall_track_s: f32,
}

impl DrunkKeys {
    /// The keys' numbers (seconds, factors): every one finite, the times
    /// from 0 to a minute, the factors from 1 to 20.
    pub fn parse(delay_s: f32, fade_s: f32, sway: f32, dispersion: f32, fall_track_s: f32) -> Option<Self> {
        let time = |s: f32| (0.0..=60.0).contains(&s).then_some((s * 1000.0 + 0.5) as u32);
        let factor = |f: f32| (1.0..=20.0).contains(&f).then_some(f);
        Some(Self {
            delay_ms: time(delay_s)?,
            fade_ms: time(fade_s)?,
            sway: factor(sway)?,
            dispersion: factor(dispersion)?,
            fall_track_s: (0.0..=600.0).contains(&fall_track_s).then_some(fall_track_s)?,
        })
    }

    /// The player's state in `overlap` (none: one relief or none).
    pub fn drunk(self, overlap: Option<Running>) -> Drunk {
        let Some(overlap) = overlap.filter(|o| o.elapsed_ms >= self.delay_ms && o.left_ms > 0) else {
            return Drunk::Sober;
        };
        let since = overlap.elapsed_ms - self.delay_ms;
        let ramp = |ms: u32| if self.fade_ms == 0 { 1.0 } else { (ms as f32 / self.fade_ms as f32).min(1.0) };
        let strength = ramp(since).min(ramp(overlap.left_ms));
        let track_s = if overlap.left_ms < self.fade_ms {
            self.fall_track_s + 1.0 - overlap.left_ms as f32 / self.fade_ms as f32
        } else {
            since as f32 / 1000.0
        };
        Drunk::Drunk { strength, track_s, keys: self }
    }
}

/// A player drunk or not, at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drunk {
    Sober,
    /// `strength` 0 to 1 (the rise and the fall), `track_s` the time of the
    /// game effect's track it shows.
    Drunk { strength: f32, track_s: f32, keys: DrunkKeys },
}

impl Drunk {
    fn factor(self, full: impl Fn(DrunkKeys) -> f32) -> f32 {
        match self {
            Drunk::Sober => 1.0,
            Drunk::Drunk { strength, keys, .. } => 1.0 + strength * (full(keys) - 1.0),
        }
    }
    /// The aimed sway's offsets' factor.
    pub fn sway(self) -> f32 {
        self.factor(|keys| keys.sway)
    }
    /// A shot's dispersion's factor.
    pub fn dispersion(self) -> f32 {
        self.factor(|keys| keys.dispersion)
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
/// Concentration three each, Second Wind and Sharp Eye two; every combination
/// below 16384. Take Cover left the tree (2026-11-19, to be rethought): its
/// field stays decoded.
const NUMB_LEGS: Field = Field::new(0, 2, 2);
const TAKE_COVER: Field = Field::new(2, 2, 2);
const UNFLINCHING: Field = Field::new(4, 3, 4);
const CONCENTRATION: Field = Field::new(7, 3, 3);
const SECOND_WIND: Field = Field::new(10, 2, 3);
const SHARP_EYE: Field = Field::new(12, 2, 3);

/// Concentration: reload speed added while an antitoxin is active, by rank.
const RELOAD_BONUS: [f32; 4] = [0.0, 0.10, 0.15, 0.20];
/// Second Wind: energy given as an antitoxin's active time begins, by rank.
const ENERGY: [f32; 4] = [0.0, 20.0, 30.0, 40.0];
/// Sharp Eye: aim time taken off while an antitoxin is active, by rank.
const AIM_BONUS: [f32; 4] = [0.0, 0.05, 0.10, 0.15];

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
}

impl Skills {
    /// Modifiers 43 and 45 of the kit; None when either is not a valid set.
    pub fn parse(medical: f32, combo: f32) -> Option<Self> {
        let medical = packed(medical, 24)?;
        let combo = packed(combo, 14)?;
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
        })
    }

    pub fn is_medic(self) -> bool {
        self.medic
    }
    pub fn has_adrenalin(self) -> bool {
        self.adrenalin != 0
    }
    pub fn use_time(self, native: f32) -> f32 {
        native * (1.0 - f32::from(self.bandaging) * 0.05)
    }

    /// Potent Painkiller: one percentage point of pain protection a rank,
    /// added (the hit's coefficient 0.9, 10%, becomes 0.87 at rank 3).
    pub fn pain_coefficient(self, native: f32) -> f32 {
        (native - f32::from(self.painkiller) * 0.01).max(0.0)
    }

    pub fn pain_duration_ms(self, native: f32) -> f32 {
        native + f32::from(self.painkiller) * 1500.0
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

    /// Second Wind: the stamina once an antitoxin's active time begins,
    /// `current` raised by the rank's energy, never past `maximum` (nor lowered).
    pub fn second_wind(self, current: f32, maximum: f32) -> f32 {
        current.max((current + ENERGY[usize::from(self.second_wind)]).min(maximum))
    }
}

/// The drunk's game effect, gameplay/effects/effect_srp_drunk.options
/// (content-edit painkiller-drunk-1: a post-process, its track in seconds
/// of being drunk, its fall at `fall_track_sec`): asked for at the first
/// player tick, kept for the process once it came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DrunkEffect {
    Unasked,
    Asked,
    Ready(KeptEffect),
    /// Not in the game's data: drunk without the picture this session.
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectEvent {
    Tick,
    Arrived(Option<KeptEffect>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectAction {
    Nothing,
    Ask,
    Show(KeptEffect),
    Report,
}

impl DrunkEffect {
    fn step(self, event: EffectEvent) -> (DrunkEffect, EffectAction) {
        match (self, event) {
            (DrunkEffect::Unasked, EffectEvent::Tick) => (DrunkEffect::Asked, EffectAction::Ask),
            (DrunkEffect::Ready(kept), EffectEvent::Tick) => (self, EffectAction::Show(kept)),
            (DrunkEffect::Asked, EffectEvent::Arrived(Some(kept))) => (DrunkEffect::Ready(kept), EffectAction::Nothing),
            (DrunkEffect::Asked, EffectEvent::Arrived(None)) => (DrunkEffect::Missing, EffectAction::Report),
            (DrunkEffect::Asked | DrunkEffect::Missing, EffectEvent::Tick)
            | (DrunkEffect::Unasked | DrunkEffect::Ready(_) | DrunkEffect::Missing, EffectEvent::Arrived(_)) => {
                (self, EffectAction::Nothing)
            }
        }
    }
}

static DRUNK_EFFECT: GameCell<DrunkEffect> = GameCell::new(DrunkEffect::Unasked);

/// Its name (gameplay/effects/effect_<name>.options).
const DRUNK_EFFECT_NAME: [&core::ffi::CStr; 1] = [c"srp_drunk"];

/// A player's simulation tick: drunk, its effect played when none of it
/// plays (so it is in the world's history, and a rollback keeps it); its
/// own calculator ends it when it is sober (`on_effect_clock`). Every
/// player's, as the game's own pain and intoxication effects.
pub fn on_drunk_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(player) = Player::at_tick(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let (state, action) = DRUNK_EFFECT.get(thread).step(EffectEvent::Tick);
    DRUNK_EFFECT.set(thread, state);
    match action {
        EffectAction::Ask => resources::query_effects(thread, &DRUNK_EFFECT_NAME, crate::vostok::medical_skills_on_drunk_loaded_entry()),
        EffectAction::Show(kept) => {
            if medical::drunk_of(&player) != Drunk::Sober && !player.plays_effect(kept) {
                player.hold_effect(kept);
            }
        }
        EffectAction::Nothing | EffectAction::Report => {}
    }
    Flow::Continue
}

/// The drunk effect's query came back.
pub fn on_drunk_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    let Arrived::Effects(arrived) = results.arrived(tag) else { return };
    let (state, action) = DRUNK_EFFECT.get(thread).step(EffectEvent::Arrived(arrived.get(0)));
    DRUNK_EFFECT.set(thread, state);
    if action == EffectAction::Report {
        log::line(&[Text("medical_skills: the drunk game effect (srp_drunk) did not load")]);
    }
}

/// Drunk, the aimed sway after Steady Breath's.
pub fn on_drunk_sway(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::drunk_sway(ctx);
    Flow::Continue
}

/// Drunk, a shot's dispersion after Steady Breath's.
pub fn on_drunk_dispersion(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::drunk_dispersion(ctx);
    Flow::Continue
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

/// The native profile getter has already added base, skills and equipment.
/// Cap both the number of pockets (15) and their capacity (17) at return.
pub fn on_pocket_count(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let maximum = match ctx.reg(crate::vostok::Reg::Esi) {
        15 => 6.0,
        17 => 5.0,
        _ => return Flow::Continue,
    };
    ctx.set_xmm_f32(0, ctx.xmm_f32(0).clamp(0.0, maximum));
    Flow::Continue
}

/// The shared activation glows (Cascade's, every kind): one activation reaches at most the 20
/// places of the roster, the source among them, each with an effect of its own.
pub fn on_effect_capacity(ctx: &mut Context<'_>) -> Flow<NoExit> {
    for name in [c"artefact_spring", c"artefact_lifebone", c"artefact_onyx"] {
        effect::effect_capacity(ctx, name, 20);
    }
    // a drunk player at each of the 20 places
    effect::effect_capacity(ctx, DRUNK_EFFECT_NAME[0], 20);
    Flow::Continue
}

/// Medic's shared actives end at their activation's length; the drunk
/// effect shows its track at the player's time of being drunk, and ends when
/// it is sober.
pub fn on_effect_clock(ctx: &mut Context<'_>) -> Flow<crate::vostok::MedicalSkillsOnEffectClockExit> {
    if effect::timed_clock(ctx) {
        return Flow::Exit(crate::vostok::MedicalSkillsOnEffectClockExit::Returned);
    }
    if let DrunkEffect::Ready(kept) = DRUNK_EFFECT.get(ctx.thread())
        && effect::kept_clock_at(ctx, kept, |player| match medical::drunk_of(player) {
            Drunk::Drunk { track_s, .. } => Some(track_s),
            Drunk::Sober => None,
        })
    {
        return Flow::Exit(crate::vostok::MedicalSkillsOnEffectClockExit::Returned);
    }
    Flow::Continue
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
        for (shift, most, width) in [(0, 2, 2), (2, 2, 2), (4, 4, 3), (7, 3, 3), (10, 3, 2), (12, 3, 2)] {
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
        for invalid in [-1.0, 0.5, f32::NAN, f32::INFINITY, 16384.0] {
            assert!(Skills::parse(0.0, invalid).is_none());
        }
        let ranks = medical(&[(3, 0), (2, 3), (3, 6), (3, 9), (3, 12), (1, 15), (5, 17), (1, 21)]);
        // The tree's full set: Numb Legs 2, Unflinching 4, Concentration 3,
        // Second Wind 3 and Sharp Eye 3, 2 + 4 x 16 + 3 x 128 + 3 x 1024 + 3 x 4096.
        let full = Skills::parse(ranks, 15810.0).unwrap();
        assert_eq!(
            (full.numb_legs, full.take_cover, full.unflinching, full.concentration, full.second_wind, full.sharp_eye),
            (2, 0, 4, 3, 3, 3)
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
        assert!((s.pain_coefficient(0.9) - 0.87).abs() < 0.000001);
        for (rank, want) in [(0, 0.9), (1, 0.89), (2, 0.88), (3, 0.87)] {
            let s = Skills { painkiller: rank, ..Skills::default() };
            assert!((s.pain_coefficient(0.9) - want).abs() < 1e-6, "{rank}");
        }
        // Never below no pain at all.
        assert_eq!(s.pain_coefficient(0.02), 0.0);
        assert_eq!(Skills::default().pain_coefficient(0.9), 0.9);
        assert_eq!(s.pain_duration_ms(10_000.0), 14_500.0);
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
        // B x (1 + S), then -0.05/-0.10/-0.15 added to S.
        for s in [0.0, -0.12] {
            let factor = 1.0 + s;
            for (rank, bonus) in [(0, 0.0), (1, 0.05), (2, 0.10), (3, 0.15)] {
                let skills = Skills { sharp_eye: rank, ..Skills::default() };
                let want = 0.4 * (factor - bonus);
                assert!((skills.aim_time(0.4 * factor, factor, Antitoxin::Active) - want).abs() < 1e-6, "{s} {rank}");
                assert_eq!(skills.aim_time(0.4 * factor, factor, Antitoxin::Inactive), 0.4 * factor);
            }
        }
        let top = Skills { sharp_eye: 3, ..Skills::default() };
        // Never below an instant aim; none or a stopped one stays.
        assert_eq!(top.aim_time(0.04, 0.1, Antitoxin::Active), 0.0);
        assert_eq!(top.aim_time(0.0, 1.0, Antitoxin::Active), 0.0);
        assert_eq!(top.aim_time(0.0, 0.0, Antitoxin::Active), 0.0);
        // Concentration is no Sharp Eye.
        let concentration = Skills { concentration: 3, ..Skills::default() };
        assert_eq!(concentration.aim_time(0.4, 1.0, Antitoxin::Active), 0.4);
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
        assert_eq!(Relief::Painkiller.active_ms(10_000.0, skills), 14_500.0);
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
    fn drunk_two_seconds_into_both_reliefs() {
        let keys = DrunkKeys::parse(2.0, 1.0, 3.0, 2.0, 20.0).unwrap();
        let at = |elapsed_ms, left_ms| keys.drunk(Some(Running { elapsed_ms, left_ms }));
        // One relief alone, or the overlap's first 2 s: sober.
        assert_eq!(keys.drunk(None), Drunk::Sober);
        assert_eq!(at(1_999, 6_000), Drunk::Sober);
        // Rising over a second, then full: the sway x3 and the dispersion x2.
        assert_eq!(at(2_500, 6_000).sway(), 2.0);
        assert_eq!(at(4_000, 6_000).sway(), 3.0);
        assert_eq!(at(4_000, 6_000).dispersion(), 2.0);
        // Falling over its last second, the track at its fall; at the end sober.
        let Drunk::Drunk { strength, track_s, .. } = at(9_000, 250) else { panic!() };
        assert_eq!((strength, track_s), (0.25, 20.75));
        let Drunk::Drunk { track_s, .. } = at(5_000, 3_000) else { panic!() };
        assert_eq!(track_s, 3.0);
        assert_eq!(at(9_000, 0), Drunk::Sober);
        // The overlap: since the later source began, until the earlier ends.
        let painkiller = Running { elapsed_ms: 6_000, left_ms: 5_000 };
        let medkit = Running { elapsed_ms: 1_000, left_ms: 9_000 };
        assert_eq!(painkiller.with(medkit), Running { elapsed_ms: 1_000, left_ms: 5_000 });
        assert!(DrunkKeys::parse(2.0, 1.0, 0.5, 2.0, 20.0).is_none(), "a factor below 1");
        assert!(DrunkKeys::parse(f32::NAN, 1.0, 3.0, 2.0, 20.0).is_none());
    }
}
