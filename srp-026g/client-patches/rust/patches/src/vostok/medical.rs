//! Medical hooks over generated typed native handles. A borrowed player lives
//! for the paused hook; a core lookup owns one reference until its guard drops.
use super::types::Place;
use super::{Context, GameCell, GameWorldUi, Lock, Thread, config::ConfigValue, drug::{self, DrugsInUse, Effect}, melee::DealingHit};
use super::log::{self, Piece};
use super::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use super::sound::{Emitter, Voice};
use super::clock::RealTime;
use crate::{
    medical_skills::{ActiveReliefs, Antitoxin, Course, Heartbeat, Overdose, OverdoseKeys, OverdoseLook, OverdoseShow, Warning, Painkiller, Regeneration, Relief,
                     ReliefMs, Relieved, Running, Skills, Source, Stance},
    raw,
    srp_modifiers::SrpModifier,
};
use super::effect::OwnedEffect;
use super::medkit::Medicine;
use super::player_tick::Ticked;
use engine_math::GameTime;
use game_core::medicine;
use srp_validate::Places;
use core::{
    ffi::CStr,
    sync::atomic::{AtomicU32, Ordering},
};

/// The modifiers of `player`'s current kit (the match profile's, as the static info gave it).
/// The player's current kit's modifiers: the kit the game links into, empties and reads (its +115h,
/// one of the profile's three).
pub(super) fn kit_modifiers(player: raw::Player) -> Option<raw::PlayerParamsModifiersContainer> {
    // SAFETY: a hook's live player: its kit byte.
    let kit = usize::from(unsafe { *player.kit() });
    if kit >= KITS {
        return None;
    }
    // SAFETY: the live player's match profile.
    let profile = unsafe { player.profile() }?;
    // SAFETY: the live profile's first kit.
    let first = unsafe { profile.kits() };
    // SAFETY: the profile has three kits, and kit is below that.
    let kit = unsafe { first.at(kit) };
    // SAFETY: the profile's live kit holds its modifiers.
    Some(unsafe { kit.modifiers() })
}

/// The kits a profile has (player_profile 0x2F7C50 makes three; late join's kit_count is at most 3).
const KITS: usize = 3;

/// A player a hook reads (the artefact tree's aura too, vostok::artefact_skills).
#[derive(Clone, Copy)]
pub(super) struct Player<'t> {
    at: raw::Player,
    thread: &'t Thread,
}
impl<'t> Player<'t> {
    pub(super) fn new(thread: &'t Thread, at: raw::Player) -> Self {
        Self { at, thread }
    }
    pub(super) fn get(self) -> raw::Player {
        self.at
    }
    fn modifiers(self) -> Option<raw::PlayerParamsModifiersContainer> {
        kit_modifiers(self.at)
    }
    /// The same kit is asked many times a tick (how fast its player goes, what hits do to that, each drug), and a parse
    /// looks at sixteen ranks: the last one parsed is kept with what it came to.
    fn skills(self) -> Skills {
        let Some(modifiers) = self.modifiers() else { return Skills::default() };
        // SAFETY: generated modifier fields belong to the live current kit.
        let (medical, combo): (f32, f32) = unsafe { (*modifiers.medical_ranks(), *modifiers.combo_ranks()) };
        let ranks = (medical.to_bits(), combo.to_bits());
        if let Some((of, skills)) = PARSED.get(self.thread)
            && of == ranks
        {
            return skills;
        }
        let skills = Skills::parse(medical, combo).unwrap_or_default();
        PARSED.set(self.thread, Some((ranks, skills)));
        skills
    }
    /// The pain relief of its drugs in use, each source told apart.
    pub(super) fn relieved(self) -> Relieved {
        // SAFETY: a hook's player is alive on its thread; a drug in use is
        // its inventory's medkit, which owns its records and its timers.
        unsafe {
            DrugsInUse::of(self.thread, self.at)
                .filter_map(|drug| {
                    let item = drug.medkit();
                    relief(item).source(*item.delay_remaining(), *item.remaining())
                })
                .collect()
        }
    }
    /// A painkiller of its inventory relieving it (in use: set_active's
    /// +2B0h, the time its protection records are linked into the body
    /// parts, 0x33D638); a medkit's relief is none.
    fn painkiller(self) -> Painkiller {
        self.relieved().painkiller()
    }
    /// Its painkiller's relief and a medkit's at once or not, as their
    /// courses have them (in the world: every game, a late joiner and a
    /// replay agree), with the painkiller's `data/srp_overdose`.
    pub(super) fn overdose(self) -> Overdose {
        let mut active = ActiveReliefs::default();
        let mut keys = None;
        // SAFETY: a hook's player is alive on its thread; a drug in use is
        // its inventory's medkit, which owns its records, its timers and its
        // item's dictionary entry; its current kit as set_active reads it.
        unsafe {
            for drug in DrugsInUse::of(self.thread, self.at) {
                let item = drug.medkit();
                let relief = relief(item);
                let medicine = Medicine::of(item, self.thread);
                let course = course(&medicine);
                match (relief, relief.source(course.delay_ms, course.remaining_ms)) {
                    (_, Some(Source::Painkiller)) => {
                        // its relief runs from the press: its use time, then its active time
                        let used = medicine.delay();
                        active.record(Source::Painkiller, drug.effect(), Running {
                            elapsed_ms: used.saturating_sub(course.delay_ms) + course.active_ms.saturating_sub(course.remaining_ms),
                            left_ms: course.delay_ms + course.remaining_ms,
                        });
                        keys = overdose_keys(item);
                    }
                    (Relief::AfterHeal(after), Some(Source::Medkit)) => {
                        active.record(Source::Medkit, drug.effect(), Running {
                            elapsed_ms: after.ms().saturating_sub(course.remaining_ms),
                            left_ms: course.remaining_ms,
                        });
                    }
                    _ => {}
                }
            }
        }
        active.overdose(keys, || super::srp_modifiers::of(self.thread, self.at, SrpModifier::GreenMedkitStack))
    }
    /// Any antitoxin of its inventory in use, by the same flag.
    fn antitoxin(self) -> Antitoxin {
        // SAFETY: as painkiller.
        let active = unsafe {
            DrugsInUse::of(self.thread, self.at).any(|drug| drug.effect() == Effect::Antitoxin)
        };
        if active { Antitoxin::Active } else { Antitoxin::Inactive }
    }
    /// The controller's effective crouch (+201h): it stays set under a low
    /// ceiling after the crouch key is released (0x337830).
    pub(super) fn stance(self) -> Stance {
        // SAFETY: the player owns its controller wrapper and Bullet controller.
        let crouched = unsafe {
            self.at
                .character_controller()
                .and_then(|wrapper| wrapper.controller())
                .is_some_and(|controller| *controller.effective_crouch() != 0)
        };
        if crouched { Stance::Crouched } else { Stance::Standing }
    }
    fn damage(self) -> Option<raw::MedicalDamage> {
        // SAFETY: the model is bound before the initialization hook.
        unsafe { self.at.damage_model() }
    }
    fn team(self) -> Option<u32> {
        // SAFETY: the profile is owned by the live player.
        unsafe { Some(*self.at.profile()?.team()) }
    }
    pub(super) fn ally(self, other: Self) -> bool {
        self.allies()(other)
    }
    /// [`ally`](Self::ally) of this player, its team read once: the test of a whole roster.
    pub(super) fn allies(self) -> impl Fn(Self) -> bool {
        let team = self.team().filter(|team| matches!(team, 0 | 1));
        move |other| team.is_some() && self.at != other.at && other.team() == team
    }
    pub(super) fn active(self) -> bool {
        // The core lookup already checked the synchronized active roster.
        // +33F is a temporary insertion flag, cleared by native remove during
        // restoration; it is not serialized and cannot gate shared gameplay.
        // SAFETY: alive is the borrowed player's serialized simulation state.
        unsafe { *self.at.alive() != 0 }
    }
    pub(super) fn pool(self, name: &CStr) -> Option<raw::MedicalPool> {
        let name = name.as_ptr().cast::<u8>();
        // SAFETY: lookup borrows the model and the NUL-terminated name.
        unsafe { raw::engine_find_pool(Some(self.damage()?.pools()), &name) }
    }
    fn health(self) -> f32 {
        // SAFETY: successful lookup belongs to this player's model.
        self.pool(c"body")
            .map(|p| unsafe { *p.health() / *p.maximum() })
            .unwrap_or(1.0)
    }
    pub(super) fn refresh(self) {
        // SAFETY: native invalidation requests movement/item selection again.
        unsafe {
            *self.at.refresh_selection() = 1;
        }
    }
    pub(super) fn distance_squared(self, other: Self) -> f32 {
        // SAFETY: both translation fields have three contiguous floats.
        unsafe {
            let (a, b) = (self.at.feet(), other.at.feet());
            (0..3)
                .map(|i| {
                    let d = *a.add(i) - *b.add(i);
                    d * d
                })
                .sum()
        }
    }
    /// The player at `place` of this player's world (its active roster).
    pub(super) fn at_place(self, thread: &'t Thread, place: u8) -> Option<OwnedPlayer<'t>> {
        // SAFETY: the live player's world core.
        Self::in_core(thread, unsafe { self.at.world_core() }, place)
    }
    /// The player at `place` of `core`'s active roster (core_active_player: a departed place,
    /// one past the places or a place without a player is none).
    /// The active player at `place` of `core`'s world; none without a world core (a lobby's
    /// player: core_active_player reads through it unchecked, 0x2D0B12).
    pub(super) fn in_core(thread: &'t Thread, core: Option<raw::CoreWorld>, place: u8) -> Option<OwnedPlayer<'t>> {
        let core = core?;
        let mut out = None;
        // SAFETY: native lookup in this simulation world adds one reference.
        unsafe {
            raw::engine_core_active_player(Some(core), u32::from(place), &mut out);
        }
        out.map(|at| OwnedPlayer(Self::new(thread, at)))
    }
}
pub(super) struct OwnedPlayer<'t>(Player<'t>);
impl<'t> OwnedPlayer<'t> {
    pub(super) fn get(&self) -> Player<'t> {
        self.0
    }
}
impl Drop for OwnedPlayer<'_> {
    fn drop(&mut self) {
        // SAFETY: release exactly the one reference acquired by core lookup.
        unsafe {
            let count = self.0.at.references();
            if AtomicU32::from_ptr(count).fetch_sub(1, Ordering::AcqRel) == 1 {
                raw::engine_release_object(Some(self.0.at), count);
            }
        }
    }
}
// Native pool names have at most 15 bytes and a NUL terminator.
pub(super) unsafe fn name_equal(a: *const u8, b: *const u8) -> bool {
    if a.is_null() || b.is_null() {
        return false;
    }
    for i in 0..16 {
        // SAFETY: native names are terminated; stop at the first NUL.
        let (a, b) = unsafe { (*a.add(i), *b.add(i)) };
        if a != b {
            return false;
        }
        if a == 0 {
            return true;
        }
    }
    false
}
/// A drug's pain relief: a protection record on the pain pool, and its
/// config's `data/srp_painkiller_sec` for a medkit that relieves after its
/// heal (its item's dictionary entry's config, which the dictionary keeps for
/// the match).
///
/// # Safety
/// `item` is a live medkit (its vtable checked) on the hook's thread.
pub(super) unsafe fn relief(item: raw::Medkit) -> Relief {
    // SAFETY: item owns its declared array of protection records, each with
    // its pool's name inline.
    let pain = unsafe {
        item.protection().is_some_and(|first| {
            (0..usize::from(*item.protection_count()))
                .any(|i| name_equal(first.at(i).name(), c"pain".as_ptr().cast()))
        })
    };
    if !pain {
        return Relief::None;
    }
    // SAFETY: the item's dictionary entry and its config live for the match;
    // each value's type is read before its use.
    let seconds = unsafe {
        item.item().entry().and_then(|entry| entry.config()).and_then(|config| config.root()).and_then(|root| {
            let data = ConfigValue::read(root).ok()?.table().ok()?.get(c"data").ok()??.table().ok()?;
            Some(data.get(c"srp_painkiller_sec").ok()?.map(|value| value.number().unwrap_or(f32::NAN)))
        })
    };
    match seconds.flatten() {
        Some(seconds) => Relief::AfterHeal(ReliefMs::parse(Some(seconds))),
        None => Relief::Painkiller,
    }
}
/// A painkiller's `data/srp_overdose` (content-edit painkiller-overdose-1).
///
/// # Safety
/// As [`relief`].
unsafe fn overdose_keys(item: raw::Medkit) -> Option<OverdoseKeys> {
    // SAFETY: as relief's: the entry's config lives for the match.
    unsafe {
        let root = item.item().entry()?.config()?.root()?;
        let data = ConfigValue::read(root).ok()?.table().ok()?.get(c"data").ok()??.table().ok()?;
        let overdose = data.get(c"srp_overdose").ok()??.table().ok()?;
        OverdoseKeys::parse(overdose.get(c"toxic_per_sec").ok()??.number().ok()?)
    }
}
/// The hit kind of a toxic dose (survarium::hit_type: base_player::hit's
/// kind, hit +1Ch), as the gas zones' and Toxic Smoke's.
const TOXIC: u32 = 4;
/// Its armour piercing: above any armour, so the worn isolation takes
/// nothing off (hit_by_type 0x32A058: x (1 - clamp(armour - piercing, 0, 1))).
const PAST_ANY_ARMOUR: f32 = 1000.0;
/// The box a dose is taken on: the face, as Toxic Smoke's (its toxic
/// damage goes to the infection pool).
const FACE: &CStr = c"face";
/// A player's simulation tick: both reliefs at once, the infection pool's dose of the
/// overlap's time in this tick ([`Overdose::toxic_dose`]), a real toxic hit
/// with no attacker, as a gas zone's.
pub fn overdose_tick(tick: &Ticked<'_>) {
    let (at, thread) = (tick.player.this, tick.player.thread());
    // SAFETY: the live player's alive byte and its place.
    let (alive, place) = unsafe { (*at.alive() != 0, Place::new(u32::from(*at.place()))) };
    let overdose = if alive { Player::new(thread, at).overdose() } else { Overdose::None };
    if let Some(place) = place {
        OVERLAPS.put(thread, place.index(), overdose.warning());
    }
    let dose = overdose.toxic_dose(tick.elapsed);
    if dose <= 0.0 {
        return;
    }
    let mut part = raw::HitPartStorage::zeroed();
    DOSE.set(thread, Dose::Applying);
    // SAFETY: the game's own hit inside the player's tick, as Toxic Smoke
    // makes it (vostok::technical_smoke) and as a damage zone's
    // (damage_zone_core::hit_objects 0x319C8B..0x319CAA: no attacker, no
    // initiator, no source item; an item without an initiator ends the
    // game, hit_impl 0x2D9CD5): its receiver, the tick's time, a part named
    // face that lives for the call.
    unsafe {
        part.handle().set_name(FACE.as_ptr().cast_mut().cast());
        raw::engine_player_hit(Some(at.hit_receiver()), tick.now.0, None, Some(part.handle()), TOXIC, dose,
            PAST_ANY_ARMOUR, core::ptr::null::<core::ffi::c_void>(), None);
    }
    DOSE.set(thread, Dose::Idle);
}
/// An overdose's hit in flight: inside it (`engine_player_hit`, on the
/// simulation thread, which deals it to each part it reaches)
/// nothing takes any of it off (the owner: "it cannot be reduced").
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dose {
    Idle,
    Applying,
}
static DOSE: GameCell<Dose> = GameCell::new(Dose::Idle);
/// The ranks last parsed, by their two floats' bits, and the skills they are: what a parse is of and nothing else.
static PARSED: GameCell<Option<((u32, u32), Skills)>> = GameCell::new(None);
/// Whether the hit dealt now is an overdose's.
pub fn dose_in_flight(thread: &Thread) -> bool {
    DOSE.get(thread) == Dose::Applying
}

/// Each place's latest overlap time and warning strength for the viewed player.
/// An expired course or a dead player has no warning.
static OVERLAPS: GameCell<[Option<Warning>; Place::COUNT]> = GameCell::new([None; Place::COUNT]);
/// The overdose's beats as the frames of the viewed player's overlap have
/// told them (the game's thread).
static LOOK: GameCell<OverdoseLook> = GameCell::new(OverdoseLook::Clear);
/// The overdose the next frames draw: the game's thread sets it at each beat
/// and at the end, the render thread's last post-process pass reads it.
#[derive(Clone, Copy)]
enum Feed {
    Clear,
    /// The last beat, at `beat` on the machine's clock, with how far the
    /// overlap had gone.
    Beating { beat: RealTime, cue: Heartbeat },
}
static FEED: Lock<Feed> = Lock::new(Feed::Clear);
/// The last pass of the frame being drawn (the render thread's): as the
/// game chose it, or with its aberration turned on for the overdose (the
/// environment's aberration then left out: none of it but the overdose).
#[derive(Clone, Copy, PartialEq, Eq)]
enum LastPass {
    Stock,
    Forced,
}
static LAST_PASS: Lock<LastPass> = Lock::new(LastPass::Stock);
/// The heartbeat: the breath hold's (sounds/collections/human/breath_hold/
/// default/heart_beat, nine takes of 1.2 s; 0.26g's own, nothing imported).
const HEARTBEAT: &CStr = c"human/breath_hold/default/heart_beat";
/// The beats still sounding: a take outlasts two beats at the fastest.
const SOUNDING: usize = 3;
enum Heart {
    Unasked,
    Asked,
    Ready { sound: Emitter, sounding: [Option<Voice>; SOUNDING] },
    /// Not in the game's data: no heartbeat this session.
    Missing,
}
static HEART: Lock<Heart> = Lock::new(Heart::Unasked);

/// Every frame of a match (`player_icons.update_start`): the overlap of the
/// player the hud shows (its last tick's): at each beat the picture's feed
/// and the heartbeat, at its end the feed cleared. Nothing a match computes.
pub fn overdose_view(ctx: &Context<'_>) {
    let thread = ctx.thread();
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return };
    let overlap = ui.viewed_place().and_then(|place| OVERLAPS.get(thread)[place.index()]);
    let previous = LOOK.get(thread);
    let (next, show) = previous.frame(overlap);
    LOOK.set(thread, next);
    if next.stops_previous(previous) {
        stop_heartbeats(thread);
    }
    match show {
        Some(OverdoseShow::Beat(cue)) => {
            let beat = RealTime::now(thread);
            FEED.with(thread, |feed| *feed = Feed::Beating { beat, cue });
            heartbeat(thread, ui.game_world(thread));
        }
        Some(OverdoseShow::Clear) => FEED.with(thread, |feed| *feed = Feed::Clear),
        None => {}
    }
}

/// `postprocess.last_pass` (the render thread): while the overdose is fed,
/// the last pass runs with its aberration, whatever the environment and
/// the post-process quality ask.
pub fn overdose_last_pass(ctx: &Context<'_>) {
    let thread = ctx.thread();
    let beating = FEED.with(thread, |feed| matches!(feed, Feed::Beating { .. }));
    let last = if beating {
        // SAFETY: the site's ESP is stage_postprocess::execute's frame; its
        // byte +13h, the last pass's aberration since 0x1B3357, read next by
        // the replayed cmp.
        unsafe {
            raw::site::postprocess_last_pass::frame(ctx).map_or(LastPass::Stock, |frame| {
                let aberration = frame.aberration();
                if aberration.read() == 0 {
                    aberration.write(1);
                    LastPass::Forced
                } else {
                    LastPass::Stock
                }
            })
        }
    } else {
        LastPass::Stock
    };
    LAST_PASS.with(thread, |slot| *slot = last);
}

/// `postprocess.aberration_constant` (the render thread): the overdose in
/// aberration_parameters.w ([`crate::medical_skills::OverdoseFrame::carried`], in XMM0, which the
/// replayed movss stores there); a forced pass's aberration amounts 0.
pub fn overdose_constant(ctx: &mut Context<'_>) {
    let thread = ctx.thread();
    let last = LAST_PASS.with(thread, |slot| core::mem::replace(slot, LastPass::Stock));
    let frame = FEED.with(thread, |feed| match *feed {
        Feed::Beating { beat, cue } => Some(cue.frame(RealTime::now(thread).since(beat))),
        Feed::Clear => None,
    });
    if last == LastPass::Forced {
        // SAFETY: the site's ESP+0D8h is the float4 the pass sends next
        // (set_constant at 0x1B345A copies it), its own locals; x and y are
        // stored before the site.
        unsafe {
            if let Some(constant) = raw::site::postprocess_aberration_constant::frame(ctx) {
                constant.x().write(0.0);
                constant.y().write(0.0);
            }
        }
    }
    if let Some(frame) = frame {
        ctx.set_xmm_f32(0, frame.carried());
    }
}

/// A heartbeat heard (the first asks for the sound: silent until it loads).
fn heartbeat(thread: &Thread, world: Option<super::world::GameWorld<'_>>) {
    let ask = HEART.with(thread, |heart| match heart {
        Heart::Unasked => {
            *heart = Heart::Asked;
            true
        }
        Heart::Ready { sound, sounding } => {
            sounding.rotate_left(1);
            sounding[SOUNDING - 1] = world.and_then(|world| super::sound::play_once(world.this, thread, sound));
            false
        }
        Heart::Asked | Heart::Missing => false,
    });
    if ask {
        resources::query_collection(thread, HEARTBEAT, Serial::FIRST, crate::vostok::medical_skills_on_loaded_entry());
    }
}

/// The heartbeat's query came back (on the game's thread, which asked).
pub fn heartbeat_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Track(_, sound) = results.arrived(tag) else { return };
    let missing = sound.is_none();
    HEART.with(results.thread(), |heart| {
        *heart = sound.map_or(Heart::Missing, |sound| Heart::Ready { sound, sounding: [const { None }; SOUNDING] });
    });
    if missing {
        log::line(&[Piece::Text("medical_skills: the heartbeat did not load; the overdose is silent this session")]);
    }
}

/// The match's scene is left: its beats stopped (their voices let go on the
/// game's thread), the look to be told again to the next movie.
pub fn overdose_left(thread: &Thread) {
    LOOK.set(thread, OverdoseLook::Clear);
    FEED.with(thread, |feed| *feed = Feed::Clear);
    OVERLAPS.set(thread, [None; Place::COUNT]);
    stop_heartbeats(thread);
}

fn stop_heartbeats(thread: &Thread) {
    HEART.with(thread, |heart| {
        if let Heart::Ready { sounding, .. } = heart {
            *sounding = [const { None }; SOUNDING];
        }
    });
}
/// # Safety
/// The player and medkit are live on this hook's simulation thread.
pub(super) unsafe fn adjusted_duration(
    thread: &Thread,
    player: raw::Player,
    item: raw::Medkit,
    native: f32,
) -> f32 {
    // SAFETY: callers supply the typed objects retained by the native hook.
    let relief = unsafe { relief(item) };
    relief.active_ms(native, Player::new(thread, player).skills())
}
/// A drug in use where its timers have it, and its whole active time.
pub(super) fn course(medicine: &Medicine<'_>) -> Course {
    let now = medicine.course();
    Course { delay_ms: now.delay, remaining_ms: now.activity, active_ms: medicine.activity() }
}
/// # Safety
/// Same live-object contract as adjusted_duration.
pub(super) unsafe fn adjusted_use_time(
    thread: &Thread,
    player: raw::Player,
    item: raw::Medkit,
    native: f32,
) -> f32 {
    // SAFETY: influences is the live medkit's healing-record count.
    if unsafe { *item.influences() != 0 } {
        Player::new(thread, player).skills().use_time(native)
    } else {
        native
    }
}
/// Fleet Foot begins or ends with its antitoxin. A movement state's clips take their speed when the animations are selected
/// (select_animations 0x2D9690), so the antitoxin asks for a selection (+33Eh), as a heal or a wound does for Adrenalin; the
/// step's cap reads it at every step.
///
/// # Safety
/// The player holds the medkit; both live on this hook's simulation thread.
pub(super) unsafe fn fleet_foot(thread: &Thread, player: raw::Player, item: raw::Medkit) {
    let holder = Player::new(thread, player);
    // SAFETY: the caller's: the live medkit's records.
    if holder.skills().has_fleet_foot() && unsafe { drug::effect(item) } == Effect::Antitoxin {
        holder.refresh();
    }
}
/// Numb Legs: what a second of sprinting costs.
///
/// # Safety
/// `stamina` is a live player's.
pub unsafe fn sprint(thread: &Thread, stamina: raw::PlayerStamina, cost: f32) -> f32 {
    // SAFETY: the stamina is embedded in its player (base_player +6C0h).
    let player = Player::new(thread, unsafe { stamina.player() });
    player.skills().sprint_cost(cost, player.painkiller())
}
/// What a medicine heals of a part of the body in a tick that leaves it `left` ms: a medkit's relief heals nothing (the
/// tick's part past its heal is taken off), then Take Cover.
///
/// # Safety
/// The player holds the medkit; both live on this hook's simulation thread.
pub(super) unsafe fn medicine_heal(thread: &Thread, player: raw::Player, item: raw::Medkit, left: u32, seconds: f32, amount: f32) -> f32 {
    // SAFETY: the caller's.
    let share = unsafe { relief(item) }.heal_share(left, seconds);
    let player = Player::new(thread, player);
    player.skills().medicine_heal(amount * share, player.stance())
}
/// What Unflinching leaves of the recent hits' stopping power, the sum of it.
///
/// # Safety
///
/// `at` is a live player, on the thread that ticks them.
pub(super) unsafe fn stopping(at: raw::Player, thread: &Thread, sum: f32) -> f32 {
    let player = Player::new(thread, at);
    let skills = player.skills();
    // Without Unflinching a painkiller leaves the sum as it is (times 1): the drugs in use are asked of who has it.
    if skills.has_unflinching() { skills.stopping_power(sum, player.painkiller()) } else { sum }
}
/// Modifier 13 `reload_speed`, which every reload state's clip speed takes.
const RELOAD_SPEED: u32 = 13;

/// Concentration at a reload state's get_weapon_lexeme, after apply_modifier
/// of reload_speed (13): XMM0 the clip's speed, B x max(0, 1 + S13).
///
/// # Safety
/// `state` is the site's reload state (EDI), live for the call.
unsafe fn reload_at(ctx: &mut Context<'_>, state: Option<raw::ReloadState>) {
    // SAFETY: the state's weapon and its user, the player whose kit the
    // native just read ([[EDI+120h]+8]), are live for the reload.
    let value = unsafe {
        let Some(at) = state.and_then(|state| state.weapon()).and_then(|weapon| weapon.user()) else {
            return;
        };
        let player = Player::new(ctx.thread(), at);
        let Some(modifiers) = player.modifiers() else {
            return;
        };
        let factor = raw::engine_apply_modifier(Some(modifiers), RELOAD_SPEED, 1.0, 1.0);
        player.skills().reload_speed(ctx.xmm_f32(0), factor, player.antitoxin())
    };
    ctx.set_xmm_f32(0, value);
}
pub fn reload(ctx: &mut Context<'_>) {
    // SAFETY: the declared site's EDI.
    unsafe { reload_at(ctx, raw::site::medical_reload::state(ctx)) }
}
pub fn reload_double(ctx: &mut Context<'_>) {
    // SAFETY: the declared site's EDI.
    unsafe { reload_at(ctx, raw::site::medical_reload_double::state(ctx)) }
}
pub fn reload_pistol(ctx: &mut Context<'_>) {
    // SAFETY: the declared site's EDI.
    unsafe { reload_at(ctx, raw::site::medical_reload_pistol::state(ctx)) }
}
pub fn reload_shotgun(ctx: &mut Context<'_>) {
    // SAFETY: the declared site's EDI.
    unsafe { reload_at(ctx, raw::site::medical_reload_shotgun::state(ctx)) }
}
/// Sharp Eye: how long a gun takes to the eye or down, `time` with the kit's kind 49 and `factor` what that makes of 1.
///
/// # Safety
/// `at` is live on `thread`.
pub(super) unsafe fn time_to_aim(at: raw::Player, thread: &Thread, time: f32, factor: f32) -> f32 {
    let player = Player::new(thread, at);
    player.skills().aim_time(time, factor, player.antitoxin())
}

/// Second Wind as an antitoxin's use delay is over: its holder gets its energy, once a use.
///
/// # Safety
/// The player holds the medkit; both live on this hook's simulation thread.
pub(super) unsafe fn second_wind(thread: &Thread, player: raw::Player, item: raw::Medkit) {
    // SAFETY: the caller's; the stamina is embedded in the player.
    unsafe {
        if drug::effect(item) != Effect::Antitoxin {
            return;
        }
        let stamina = player.stamina();
        *stamina.current() = Player::new(thread, player).skills().second_wind(*stamina.current(), *stamina.maximum());
    }
}
pub fn initialize(ctx: &mut Context<'_>) {
    // SAFETY: constructor bound the complete model, before first reset/load.
    unsafe {
        let Some(at) = raw::site::medical_initialize::player(ctx) else {
            return;
        };
        let player = Player::new(ctx.thread(), at);
        let skills = player.skills();
        for (i, name) in [
            c"body",
            c"head",
            c"pain",
            c"left_hand",
            c"right_hand",
            c"left_leg",
            c"right_leg",
        ]
        .into_iter()
        .enumerate()
        {
            let Some(pool) = player.pool(name) else {
                continue;
            };
            *pool.delay() = skills.regeneration_delay_ms(*pool.delay());
            if i >= 3 {
                *pool.maximum() = skills.limb_health(*pool.maximum());
                *pool.health() = skills.limb_health(*pool.health());
                *pool.previous_health() = skills.limb_health(*pool.previous_health());
            }
        }
    }
}
/// Kit modifiers the exe never reads (no getter call, no code reference, no
/// retail config), srp's regeneration ones, made from items' built-in
/// modifications as any modifier (docs/notes/regeneration-booster.md):
/// 10 engineer_success_chance, additive in the getter (table 0x927E08):
/// seconds added to the delay after a hit; 9 engineer_use_time,
/// multiplicative (the getter gives max(0, 1 + S)): the fraction of the
/// maximum added to the limit regeneration stops at.
const REGENERATION_DELAY: u32 = 10;
const REGENERATION_LIMIT: u32 = 9;

pub(super) fn regenerate(thread: &Thread, player: raw::Player, tick: &mut game_core::body::Regeneration) {
    // A part that does not regenerate keeps its delay and limit: its
    // owner's modifiers are not read (most parts, every tick).
    if !Regeneration::regenerates(tick.speed) {
        return;
    }
    let modifiers = Player::new(thread, player).modifiers();
    if modifiers.is_none() {
        return;
    }
    // SAFETY: the live player's current kit.
    let regeneration = unsafe {
        Regeneration::parse(
            raw::engine_apply_modifier(modifiers, REGENERATION_DELAY, 0.0, 1.0),
            raw::engine_apply_modifier(modifiers, REGENERATION_LIMIT, 1.0, 1.0) - 1.0,
        )
    }
    .unwrap_or_default();
    (tick.delay, tick.limit) = regeneration.apply(tick.speed, tick.delay, tick.limit);
}
/// What the skills make of how fast a player goes: what a drug in use adds, and the factor of what health they have.
///
/// # Safety
/// `at` is a live player, on the thread that ticks them.
pub(super) unsafe fn speed(at: raw::Player, thread: &Thread) -> (f32, f32) {
    let player = Player::new(thread, at);
    let skills = player.skills();
    // Without Adrenalin it is 1 at any health: the health, which is looked up by its part's name, is asked of who has it.
    let hurt = if skills.has_adrenalin() { skills.hurt_speed(player.health()) } else { 1.0 };
    (drug_speed_of(player, &skills), hurt)
}

/// The first of `speed`'s two alone: who asks only for what a drug adds does not look up the health for it.
///
/// # Safety
/// As `speed`'s.
pub(super) unsafe fn drug_speed(at: raw::Player, thread: &Thread) -> f32 {
    let player = Player::new(thread, at);
    drug_speed_of(player, &player.skills())
}

fn drug_speed_of(player: Player<'_>, skills: &Skills) -> f32 {
    if skills.has_fleet_foot() { skills.speed_bonus(player.antitoxin()) } else { 0.0 }
}

pub(super) fn refresh_pool(thread: &Thread, pool: Option<raw::MedicalPool>) {
    // SAFETY: hit/heal's pool lives for the hook. Construction has no owner yet.
    unsafe {
        let Some(at) = pool.and_then(|p| p.model()).and_then(|m| m.owner()) else {
            return;
        };
        let player = Player::new(thread, at);
        if player.skills().has_adrenalin() {
            player.refresh();
        }
    }
}
/// Brothers in Arms (after the hand kill): a hit a teammate dealt, whatever it is (a bullet, the
/// gun's stock, a grenade, a trap, a Sponge), does what the victim's skill leaves of it. The
/// teammate is the hit's attacker, the place its kill would be credited to.
pub(super) fn hit(hit: &mut DealingHit<'_>) {
    let Some(attacker) = hit.attacker() else { return };
    let victim = Player::new(hit.thread(), hit.victim());
    if victim.at_place(hit.thread(), attacker.get()).is_some_and(|player| victim.ally(player.get())) {
        hit.set_damage(victim.skills().allied_damage(hit.damage()));
    }
}
/// Whether a medicine in use protects now: a medkit that relieves does once its heal is over, without the painkiller's
/// skills.
///
/// # Safety
/// `item` is a live medkit on the hook's thread.
pub(super) unsafe fn protects(item: raw::Medkit, course: medicine::Course) -> bool {
    // SAFETY: the caller's.
    let relief = unsafe { relief(item) };
    relief == Relief::None || relief.source(course.delay, course.activity).is_some()
}
/// Cascade's share of an activation (Medic's, rev45, for Larkspur; every kind since the owner's
/// rev51 games, artefact-skills.md "Resonance or Cascade"): when a copy of a kind Cascade shares
/// becomes active and its holder has the share (Medic's bit, which skill 542 sets), each living
/// teammate within Cascade's reach plays the kind's own activation glow for the active's length (as
/// its holder does, including Rattle's grey mist), and a Lifebone's also does to it what
/// its active does to its holder (the configured affects removed, every body part full). The
/// places reached are the copy's for its whole active (patch 109's aura gives a Spring's and an
/// Onyx's active to them where it is used, wherever they go, `artefact_skills::activate`); an
/// activation without the share reaches none.
pub(super) fn share_active(thread: &Thread, artefact: raw::Artefact, time: GameTime) {
    use crate::artefact_skills::{Kind, SharedKind};
    // SAFETY: the actual activation owns this item and its inventory holder.
    // The visual effect helper is also called on restore and must not heal.
    unsafe {
        let item = artefact.medical();
        let Some((kind, length_ms)) = super::artefact_skills::activated(artefact) else {
            return;
        };
        let source = item.item().inventory().and_then(|v| v.holder()).map(|holder| Player::new(thread, holder.player()));
        let mut reached = Places::EMPTY;
        if let Some(source) = source.filter(|source| source.skills().is_medic()) {
            let reach = crate::artefact_skills::CASCADE_REACH * crate::artefact_skills::CASCADE_REACH;
            for place in 0..20 {
                let Some(target) = source.at_place(thread, place) else {
                    continue;
                };
                if !target.0.active() || !source.ally(target.0) || source.distance_squared(target.0) > reach {
                    continue;
                }
                reached = Places::new(reached.bits() | 1 << place).unwrap_or(reached);
                if kind == SharedKind::Both(Kind::Lifebone) {
                    heal_as_lifebone(item, target.0, time.0);
                }
                if let Some(resource) = super::artefact_skills::worn_resource(thread, artefact).or_else(|| item.active_resource()) {
                    OwnedEffect::emit(thread, resource, Some(length_ms)).play_timed(thread, target.0.at, time.0);
                }
            }
        }
        super::artefact_skills::activate(thread, artefact, reached);
    }
}

/// A Lifebone's active on `target`: its configured affects removed and every body part full, as
/// patch 54 fills its holder's (artefacts_026g.asm `heals`; the limbs too since the owner's
/// 2026-11-14 report), each to its own maximum. `infection` is not a body part and is left.
///
/// # Safety
/// `item` is the activating Lifebone (its removed-affect records its own), `target` a live player
/// of its world, on the simulation thread.
unsafe fn heal_as_lifebone(item: raw::MedicalArtefact, target: Player<'_>, time: u32) {
    // SAFETY: the caller's contract.
    unsafe {
        if let (Some(first), Some(end)) = (item.removes(), item.removes_end()) {
            for i in 0..end.index_from(first).unwrap_or(0) {
                let remove = first.at(i);
                let name = remove.name() as *const u8;
                if let Some(model) = target.damage()
                    && let Some(pool) = raw::engine_find_pool(Some(model.pools()), &name)
                {
                    raw::engine_remove_affect(Some(pool), time, *remove.affect());
                }
            }
        }
        for name in [c"body", c"head", c"pain", c"left_hand", c"right_hand", c"left_leg", c"right_leg"] {
            if let Some(pool) = target.pool(name) {
                let missing = *pool.maximum() - *pool.health();
                raw::engine_increase_health(Some(pool), time, missing * super::artefact_skills::power(target.thread, item.item().artefact(), crate::artefact_skills::Phase::Active));
            }
        }
    }
}
