//! Medical hooks over generated typed native handles. A borrowed player lives
//! for the paused hook; a core lookup owns one reference until its guard drops.
use super::types::Place;
use super::{Context, GameCell, GameWorldUi, Lock, Reg, Thread, config::ConfigValue, drug::{self, DrugsInUse, Effect}};
use super::log::{self, Piece};
use super::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use super::sound::{Emitter, Voice};
use super::clock::RealTime;
use crate::{
    medical_skills::{Antitoxin, Course, Overdose, OverdoseFrame, OverdoseKeys, OverdoseLook, OverdoseShow, Painkiller, Regeneration, Relief,
                     ReliefMs, Relieved, Running, Skills, Source, Stance},
    raw,
};
use super::effect::OwnedEffect;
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
    fn skills(self) -> Skills {
        // SAFETY: generated modifier fields belong to the live current kit.
        self.modifiers()
            .and_then(|m| unsafe { Skills::parse(*m.medical_ranks(), *m.combo_ranks()) })
            .unwrap_or_default()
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
        let (mut painkiller, mut medkit, mut keys) = (None, None, None);
        // SAFETY: a hook's player is alive on its thread; a drug in use is
        // its inventory's medkit, which owns its records, its timers and its
        // item's dictionary entry; its current kit as set_active reads it.
        unsafe {
            for drug in DrugsInUse::of(self.thread, self.at) {
                let item = drug.medkit();
                let relief = relief(item);
                let course = course(self.thread, self.at, item);
                match (relief, relief.source(course.delay_ms, course.remaining_ms)) {
                    (_, Some(Source::Painkiller)) => {
                        // its relief runs from the press: its use time, then its active time
                        let used = raw::engine_apply_modifier(kit_modifiers(self.at), 33, *item.use_delay() as f32, 1.0) as u32;
                        painkiller = Some(Running {
                            elapsed_ms: used.saturating_sub(course.delay_ms) + course.active_ms.saturating_sub(course.remaining_ms),
                            left_ms: course.delay_ms + course.remaining_ms,
                        });
                        keys = overdose_keys(item);
                    }
                    (Relief::AfterHeal(after), Some(Source::Medkit)) => {
                        medkit = Some(Running {
                            elapsed_ms: after.ms().saturating_sub(course.remaining_ms),
                            left_ms: course.remaining_ms,
                        });
                    }
                    _ => {}
                }
            }
        }
        keys.map_or(Overdose::None, |keys: OverdoseKeys| keys.overdose(painkiller.zip(medkit).map(|(p, m)| p.with(m))))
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
    fn stance(self) -> Stance {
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
    fn pool(self, name: &CStr) -> Option<raw::MedicalPool> {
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
/// A player's simulation tick (`battery.carrier_tick`: EDI now, EBP the
/// tick's ms): both reliefs at once, the infection pool's dose of the
/// overlap's time in this tick ([`Overdose::toxic_dose`]), a real toxic hit
/// with no attacker, as a gas zone's.
pub fn overdose_tick(ctx: &Context<'_>) {
    use raw::site::battery_carrier_tick as site;
    // SAFETY: base_player::tick's live player.
    let Some(at) = (unsafe { site::player(ctx) }) else { return };
    let thread = ctx.thread();
    // SAFETY: as above: its alive byte and its place.
    let (alive, place) = unsafe { (*at.alive() != 0, Place::new(u32::from(*at.place()))) };
    let overdose = if alive { Player::new(thread, at).overdose() } else { Overdose::None };
    if let Some(place) = place {
        OVERLAPS.update(thread, |mut overlaps| {
            overlaps[place.index()] = match overdose {
                Overdose::Overlapping { elapsed_ms, .. } => Some(elapsed_ms),
                Overdose::None => None,
            };
            overlaps
        });
    }
    let dose = overdose.toxic_dose(ctx.reg(Reg::Ebp));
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
        raw::engine_player_hit(Some(at.hit_receiver()), ctx.reg(Reg::Edi), None, Some(part.handle()), TOXIC, dose,
            PAST_ANY_ARMOUR, core::ptr::null::<core::ffi::c_void>(), None);
    }
    DOSE.set(thread, Dose::Idle);
}
/// An overdose's hit in flight: inside it (`engine_player_hit`, on the
/// simulation thread, which runs hit_by_type for each part it reaches)
/// nothing takes any of it off (the owner: "it cannot be reduced").
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dose {
    Idle,
    Applying,
}
static DOSE: GameCell<Dose> = GameCell::new(Dose::Idle);
/// Whether the hit hit_by_type takes now is an overdose's.
pub fn dose_in_flight(thread: &Thread) -> bool {
    DOSE.get(thread) == Dose::Applying
}

/// Each place's overlap as its player's last tick had it (its ms; none: no
/// overlap, or a dead player), for the screen of the player the hud shows.
static OVERLAPS: GameCell<[Option<u32>; Place::COUNT]> = GameCell::new([None; Place::COUNT]);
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
    Beating { beat: RealTime, level: f32 },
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
    let (next, show) = LOOK.get(thread).frame(overlap);
    LOOK.set(thread, next);
    match show {
        Some(OverdoseShow::Beat(level)) => {
            let beat = RealTime::now(thread);
            FEED.with(thread, |feed| *feed = Feed::Beating { beat, level });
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
/// aberration_parameters.w ([`OverdoseFrame::carried`], in XMM0, which the
/// replayed movss stores there); a forced pass's aberration amounts 0.
pub fn overdose_constant(ctx: &mut Context<'_>) {
    let thread = ctx.thread();
    let last = LAST_PASS.with(thread, |slot| core::mem::replace(slot, LastPass::Stock));
    let frame = FEED.with(thread, |feed| match *feed {
        Feed::Beating { beat, level } => Some(OverdoseFrame::at(level, RealTime::now(thread).since(beat))),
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
/// A drug in use where its timers have it, its whole active time as
/// medkit::tick measures it (the current kit's modifier 34, then the relief).
///
/// # Safety
/// The player holds the medkit; both live on this hook's simulation thread.
pub(super) unsafe fn course(thread: &Thread, player: raw::Player, item: raw::Medkit) -> Course {
    // SAFETY: the caller's live objects: the medkit's own timers and the
    // player's current kit, as set_active reads them (0x33D3D5..0x33D416).
    unsafe {
        let native = raw::engine_apply_modifier(kit_modifiers(player), 34, *item.duration() as f32, *item.skill_weight());
        Course {
            delay_ms: *item.delay_remaining(),
            remaining_ms: *item.remaining(),
            active_ms: adjusted_duration(thread, player, item, native) as u32,
        }
    }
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
macro_rules! duration_hook {
    ($name:ident,$site:ident) => {
        pub fn $name(ctx: &mut Context<'_>) {
            use raw::site::$site as site;
            // SAFETY: these typed registers belong to the declared hook site.
            let value = unsafe {
                match (site::player(ctx), site::item(ctx)) {
                    (Some(player), Some(item)) => {
                        adjusted_duration(ctx.thread(), player, item, ctx.xmm_f32(0))
                    }
                    _ => return,
                }
            };
            ctx.set_xmm_f32(0, value);
        }
    };
}
/// medkit::set_active's duration (both ways, m_active already stored): its
/// active time, then Fleet Foot's start or end. A movement state's clips take
/// their speed when the animations are selected (select_animations 0x2D9690),
/// so an antitoxin turned on or off asks for a selection (+33Eh), as a heal or
/// a wound does for Adrenalin; the step's cap reads it at every step.
pub fn duration_start(ctx: &mut Context<'_>) {
    use raw::site::medical_duration_start as site;
    // SAFETY: set_active's medkit (EBP) and its holder (EBX) live for the call.
    let (Some(player), Some(item)) = (unsafe { site::player(ctx) }, unsafe { site::item(ctx) }) else {
        return;
    };
    // SAFETY: as above.
    let value = unsafe { adjusted_duration(ctx.thread(), player, item, ctx.xmm_f32(0)) };
    ctx.set_xmm_f32(0, value);
    let holder = Player::new(ctx.thread(), player);
    // SAFETY: as above: the live medkit's records.
    if holder.skills().has_fleet_foot() && unsafe { drug::effect(item) } == Effect::Antitoxin {
        holder.refresh();
    }
}
duration_hook!(duration_tick, medical_duration_tick);
duration_hook!(duration_restore, medical_duration_restore);
pub fn use_time(ctx: &mut Context<'_>) {
    use raw::site::medical_use_time as site;
    // SAFETY: set_active's native player and medicine remain live.
    let value = unsafe {
        match (site::player(ctx), site::item(ctx)) {
            (Some(player), Some(item)) => {
                adjusted_use_time(ctx.thread(), player, item, ctx.xmm_f32(0))
            }
            _ => return,
        }
    };
    ctx.set_xmm_f32(0, value);
}
/// Numb Legs at player_stamina::sprint: XMM0 the stamina a second.
pub fn sprint(ctx: &mut Context<'_>) {
    // SAFETY: the stamina is embedded in its live player (base_player+6C0h).
    let value = unsafe {
        let Some(stamina) = raw::site::medical_sprint::stamina(ctx) else {
            return;
        };
        let player = Player::new(ctx.thread(), stamina.player());
        player.skills().sprint_cost(ctx.xmm_f32(0), player.painkiller())
    };
    ctx.set_xmm_f32(0, value);
}
/// medkit::tick's heal amount (after drug_amount, which Medical Training
/// raises): XMM0 the amount of this influence. A medkit's relief heals
/// nothing (the tick's part past its heal is taken off), then Take Cover.
pub fn medicine_heal(ctx: &mut Context<'_>) {
    use raw::site::medical_medicine_heal as site;
    // SAFETY: medkit::tick's drug (EDI), its holder (EBP) and the tick's
    // frame are live for the tick; its remaining time is already the
    // tick's end (0x33D8AF).
    let value = unsafe {
        let (Some(at), Some(item), Some(frame)) = (site::player(ctx), site::item(ctx), site::frame(ctx)) else {
            return;
        };
        let share = relief(item).heal_share(*item.remaining(), *frame.elapsed());
        let player = Player::new(ctx.thread(), at);
        player.skills().medicine_heal(ctx.xmm_f32(0) * share, player.stance())
    };
    ctx.set_xmm_f32(0, value);
}
/// Unflinching, from patch 54's stagger after Spring's factor: the sum of
/// the recent hits' stopping power, written back to its argument.
pub fn stopping(ctx: &mut Context<'_>) {
    use raw::site::medical_stopping as site;
    // SAFETY: the caller's frame holds the staggered live player and the sum.
    unsafe {
        let Some(frame) = site::frame(ctx) else {
            return;
        };
        let Some(at) = frame.player() else {
            return;
        };
        let player = Player::new(ctx.thread(), at);
        *frame.sum() = player.skills().stopping_power(*frame.sum(), player.painkiller());
    }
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
/// Modifier 49 `aim_time`, which the sight's raising and lowering take.
const AIM_TIME: u32 = 49;

/// Sharp Eye at weapon_core::instant_aim_start / _end, after apply_modifier
/// of aim_time (49): XMM0 the sight's time, +5F8h x max(0, 1 + S49).
///
/// # Safety
/// `weapon` is the site's weapon (EDI), live for the call.
unsafe fn aim_at(ctx: &mut Context<'_>, weapon: Option<raw::Weapon>) {
    // SAFETY: the weapon's user, whose kit the native just read ([EDI+8]).
    let value = unsafe {
        let Some(at) = weapon.and_then(|weapon| weapon.user()) else {
            return;
        };
        let player = Player::new(ctx.thread(), at);
        let Some(modifiers) = player.modifiers() else {
            return;
        };
        let factor = raw::engine_apply_modifier(Some(modifiers), AIM_TIME, 1.0, 1.0);
        player.skills().aim_time(ctx.xmm_f32(0), factor, player.antitoxin())
    };
    ctx.set_xmm_f32(0, value);
}
pub fn aim_start(ctx: &mut Context<'_>) {
    // SAFETY: the declared site's EDI.
    unsafe { aim_at(ctx, raw::site::medical_aim_start::weapon(ctx)) }
}
pub fn aim_end(ctx: &mut Context<'_>) {
    // SAFETY: the declared site's EDI.
    unsafe { aim_at(ctx, raw::site::medical_aim_end::weapon(ctx)) }
}
/// Second Wind at medkit::tick's first tick of the active time (its use
/// delay over, remove_affects just called): an antitoxin's holder gets its
/// energy. Once a use: the native's test (remaining == the whole active time).
pub fn drug_begin(ctx: &mut Context<'_>) {
    use raw::site::medical_drug_begin as site;
    // SAFETY: medkit::tick's drug (EDI) and its holder (EBP) are live for the
    // tick; the stamina is embedded in the player.
    unsafe {
        let (Some(item), Some(at)) = (site::item(ctx), site::player(ctx)) else {
            return;
        };
        if drug::effect(item) != Effect::Antitoxin {
            return;
        }
        let stamina = at.stamina();
        *stamina.current() = Player::new(ctx.thread(), at).skills().second_wind(*stamina.current(), *stamina.maximum());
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

pub fn regenerate(ctx: &mut Context<'_>) {
    use raw::site::medical_regenerate as site;
    let delay = ctx.reg(Reg::Eax);
    // SAFETY: body_part::regenerate's pool, its model's owner (bound at the
    // constructor) and the frame's locals live for this hook.
    let delay = unsafe {
        let (Some(pool), Some(frame)) = (site::pool(ctx), site::frame(ctx)) else {
            return;
        };
        // A pool that does not regenerate keeps its delay and limit: its
        // owner's modifiers are not read (most parts, every tick).
        let rate = *frame.rate();
        if !Regeneration::regenerates(rate) {
            return;
        }
        let Some(at) = pool.model().and_then(|m| m.owner()) else {
            return;
        };
        let modifiers = Player::new(ctx.thread(), at).modifiers();
        if modifiers.is_none() {
            return;
        }
        let regeneration = Regeneration::parse(
            raw::engine_apply_modifier(modifiers, REGENERATION_DELAY, 0.0, 1.0),
            raw::engine_apply_modifier(modifiers, REGENERATION_LIMIT, 1.0, 1.0) - 1.0,
        )
        .unwrap_or_default();
        let (delay, limit) = regeneration.apply(rate, delay, *frame.limit());
        *frame.limit() = limit;
        delay
    };
    ctx.set_reg(Reg::Eax, delay);
}
pub fn movement(ctx: &mut Context<'_>) {
    // SAFETY: the movement epilogue retains the player and final speed.
    let speed = unsafe {
        let Some(at) = raw::site::medical_movement::player(ctx) else {
            return;
        };
        let player = Player::new(ctx.thread(), at);
        player
            .skills()
            .movement_speed(ctx.xmm_f32(0), player.health())
    };
    ctx.set_xmm_f32(0, speed);
}
/// Fleet Foot in base_player::movement_speed where its walked and aimed
/// branches join (0x2DBC84), before the floor of the minimal ratio: XMM0 the
/// ratio times the kit's movement factor, the frame's `ratio` the state's.
pub fn speed(ctx: &mut Context<'_>) {
    use raw::site::medical_speed as site;
    // SAFETY: movement_speed's live player (EBX) and its own frame (EBP),
    // whose third argument's slot holds the desired ratio from 0x2DBB9A.
    let (Some(at), Some(frame)) = (unsafe { site::player(ctx) }, unsafe { site::frame(ctx) }) else {
        return;
    };
    let player = Player::new(ctx.thread(), at);
    let skills = player.skills();
    if !skills.has_fleet_foot() {
        return;
    }
    // SAFETY: as above.
    let ratio = unsafe { *frame.ratio() };
    ctx.set_xmm_f32(0, skills.movement_ratio(ctx.xmm_f32(0), ratio, player.antitoxin()));
}
/// Modifier 4 `movement_speed`, which the step's cap takes.
const MOVEMENT_SPEED: u32 = 4;

/// Fleet Foot in base_player::max_speed (`movement.cap`, where its walk and
/// sprint picks join): the desired speed so that the cap is desired x (1 + S4
/// + the bonus), as the clips' speed.
pub fn movement_cap(ctx: &mut Context<'_>) {
    use raw::site::movement_cap as site;
    // SAFETY: max_speed's live player (ESI) and its own frame (ESP), whose two
    // locals hold the desired and minimal speeds until it returns.
    let (Some(at), Some(frame)) = (unsafe { site::player(ctx) }, unsafe { site::frame(ctx) }) else {
        return;
    };
    let player = Player::new(ctx.thread(), at);
    let skills = player.skills();
    if !skills.has_fleet_foot() {
        return;
    }
    let Some(modifiers) = player.modifiers() else {
        return;
    };
    // SAFETY: the native getter on the live player's current kit, as max_speed calls it next.
    let factor = unsafe { raw::engine_apply_modifier(Some(modifiers), MOVEMENT_SPEED, 1.0, 1.0) };
    let antitoxin = player.antitoxin();
    // SAFETY: as above.
    unsafe {
        *frame.desired() = skills.cap_desired(*frame.desired(), factor, antitoxin);
    }
}
fn refresh_pool(thread: &Thread, pool: Option<raw::MedicalPool>) {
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
pub fn heal(ctx: &mut Context<'_>) {
    // SAFETY: generated typed register at this declared pool-heal site.
    refresh_pool(ctx.thread(), unsafe { raw::site::medical_heal::pool(ctx) });
}
pub fn wound(ctx: &mut Context<'_>) {
    // SAFETY: generated typed register at this declared pool-hit site.
    refresh_pool(ctx.thread(), unsafe { raw::site::medical_wound::pool(ctx) });
}
pub fn hit(ctx: &mut Context<'_>) {
    use raw::site::medical_hit as site;
    // SAFETY: native model, hit and stack-local amount live for this hook.
    unsafe {
        let Some(at) = site::model(ctx).and_then(|m| m.owner()) else {
            return;
        };
        let Some(owner) = site::hit(ctx).and_then(|h| h.owner()) else {
            return;
        };
        let Ok(place) = u8::try_from(*owner.place()) else {
            return;
        };
        let Some(frame) = site::frame(ctx) else {
            return;
        };
        let player = Player::new(ctx.thread(), at);
        if let Some(source) = player.at_place(ctx.thread(), place)
            && player.ally(source.0)
        {
            *frame.amount() = player.skills().allied_damage(*frame.amount());
        }
    }
}
pub fn protect(ctx: &mut Context<'_>) {
    use raw::site::medical_protection as site;
    // SAFETY: replacement of medkit::reduce_damage's complete body. Entry
    // arguments and protection records are borrowed, pierce stays untouched.
    unsafe {
        let (Some(item), Some(frame)) = (site::item(ctx), site::frame(ctx)) else {
            return;
        };
        let Some(hit) = frame.hit() else {
            return;
        };
        let damage = frame.damage();
        if damage.is_null() {
            return;
        }
        let Some(first) = item.protection() else {
            return;
        };
        // A medkit's relief protects only once its heal is over, without the
        // painkiller's skills.
        let relief = relief(item);
        let source = relief.source(*item.delay_remaining(), *item.remaining());
        if relief != Relief::None && source.is_none() {
            return;
        }
        for i in 0..usize::from(*item.protection_count()) {
            let p = first.at(i);
            if *p.hit_kind() == *hit.kind() && name_equal(p.name(), hit.name()) {
                let threshold = *p.threshold();
                if *damage < threshold {
                    *damage = 0.0;
                    return;
                }
                let Some(holder) = item.item().inventory().and_then(|v| v.holder()) else {
                    return;
                };
                let player = Player::new(ctx.thread(), holder.player());
                let coefficient =
                    raw::engine_apply_modifier(player.modifiers(), 58, *p.coefficient(), 1.0);
                let coefficient = if source == Some(Source::Painkiller) && name_equal(hit.name(), c"pain".as_ptr().cast()) {
                    player.skills().pain_coefficient(coefficient)
                } else {
                    coefficient
                };
                *damage = (*damage - threshold) * coefficient;
                return;
            }
        }
    }
}
/// Cascade's share of an activation (Medic's, rev45, for Larkspur; every kind since the owner's
/// rev51 games, artefact-skills.md "Resonance or Cascade"): when a copy of a kind Cascade shares
/// becomes active and its holder has the share (Medic's bit, which skill 542 sets), each living
/// teammate within Cascade's reach plays the kind's own activation glow for the active's length (as
/// its holder does: Spring blue, Lifebone green, Onyx orange), and a Lifebone's also does to it what
/// its active does to its holder (the configured affects removed, every body part full). The
/// places reached are the copy's for its whole active (patch 109's aura gives a Spring's and an
/// Onyx's active to them where it is used, wherever they go, `artefact_skills::activate`); an
/// activation without the share reaches none.
pub fn share_active(ctx: &mut Context<'_>) {
    use raw::site::medical_artefact as site;
    // SAFETY: the actual activation owns this item and its inventory holder.
    // The visual effect helper is also called on restore and must not heal.
    unsafe {
        let Some(item) = site::item(ctx) else {
            return;
        };
        let artefact = item.item().artefact();
        let Some((kind, length_ms)) = super::artefact_skills::activated(artefact) else {
            return;
        };
        let source = item.item().inventory().and_then(|v| v.holder()).map(|holder| Player::new(ctx.thread(), holder.player()));
        let mut reached = Places::EMPTY;
        if let Some(source) = source.filter(|source| source.skills().is_medic()) {
            let time = ctx.reg(super::Reg::Edi);
            let reach = crate::artefact_skills::CASCADE_REACH * crate::artefact_skills::CASCADE_REACH;
            for place in 0..20 {
                let Some(target) = source.at_place(ctx.thread(), place) else {
                    continue;
                };
                if !target.0.active() || !source.ally(target.0) || source.distance_squared(target.0) > reach {
                    continue;
                }
                reached = Places::new(reached.bits() | 1 << place).unwrap_or(reached);
                if kind == crate::artefact_skills::Kind::Lifebone {
                    heal_as_lifebone(item, target.0, time);
                }
                if let Some(resource) = super::artefact_skills::worn_resource(ctx.thread(), artefact).or_else(|| item.active_resource()) {
                    OwnedEffect::emit(ctx.thread(), resource, Some(length_ms)).play_timed(ctx.thread(), target.0.at, time);
                }
            }
        }
        super::artefact_skills::activate(ctx.thread(), artefact, reached);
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
