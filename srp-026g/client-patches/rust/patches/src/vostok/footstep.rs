//! A player's step at the guard of
//! `player_equipment_sound_effect::on_player_sound_event` (0x2A6470; patch
//! 101, docs/notes/footsteps.md).
//!
//! A step is an animation event of the body's `player_sound_events`
//! channel: domain 0 or 1, one foot or the other. The body animates in the
//! simulation, so a re-simulated tick (a late input of another player, a
//! resync) fires its steps again. The game plays an event only when its
//! time is past the newest time already played once (core_world
//! `maximum_time`), so a step that first exists in a re-simulation (the
//! other player's real input put it there, the prediction did not) is
//! never heard. The site's view: the step's player, foot, time, and whether
//! its time is played for the first time.

use super::context::Context;
use super::types::GameTime;
use super::world::{read, Player};
use crate::raw;

/// A step's foot: the event's domain value 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foot {
    Left,
    Right,
}

impl Foot {
    /// The domain value; 2..4 are the rustles, no step.
    fn parse(domain: u8) -> Option<Foot> {
        match domain {
            0 => Some(Foot::Left),
            1 => Some(Foot::Right),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Foot::Left => 0,
            Foot::Right => 1,
        }
    }
}

/// A logic state's movement id (state +24h; the state constructors
/// 0x2FABB0..0x2FADCC): the row of the boots' foot materials a foot step
/// reads (`on_foot_step` 0x2A6545: the player's u16 at +0F2C4h + 4 x id +
/// 2 x third view; the eight start at +0F2C8h, ids 1..4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    /// 1..4: crouch_walk, stand_run, stand_sprint, stand_jump.
    Moving(u32),
    /// 0: stand_on_site, crouch_on_site, dead. No row: the read is the
    /// word before the table (a crash in step_manager::on_step, rev71).
    OnSite,
    /// Past the table: no state the game makes.
    Unknown(u32),
}

impl Movement {
    pub fn parse(id: u32) -> Movement {
        match id {
            0 => Movement::OnSite,
            1..=4 => Movement::Moving(id),
            _ => Movement::Unknown(id),
        }
    }

    /// The state's movement at `player_sound.foot_material`.
    pub fn at_foot_material(ctx: &Context<'_>) -> Movement {
        // SAFETY: the context is this site's: ECX the logic state's movement
        // id, read at 0x2A6532.
        Movement::parse(unsafe { raw::site::player_sound_foot_material::movement(ctx) })
    }

    pub fn id(self) -> u32 {
        match self {
            Movement::Moving(id) | Movement::Unknown(id) => id,
            Movement::OnSite => 0,
        }
    }

    /// Whether a foot step in this state has a foot material.
    pub fn has_foot_material(self) -> bool {
        matches!(self, Movement::Moving(_))
    }
}

/// Simulation milliseconds (the event's time, the core's times).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimTime(u32);

impl SimTime {
    #[cfg(test)]
    pub const fn at(ms: u32) -> SimTime {
        SimTime(ms)
    }

    /// Milliseconds from `earlier` to `self`, negative when `self` is
    /// earlier (wraps as the game's u32 clock does).
    pub fn since(self, earlier: SimTime) -> i32 {
        self.0.wrapping_sub(earlier.0) as i32
    }
}

/// Whose steps: the sound effect (the held item's +884h, one an item), or a
/// player for a patch's own steps ([`StepSource::player`]), as an identity
/// only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepSource(u32);

impl StepSource {
    #[cfg(test)]
    pub const fn at(address: u32) -> StepSource {
        StepSource(address)
    }

    /// A player's steps that a patch plays itself (a ladder's rungs): the
    /// player's address, no effect's.
    pub fn player(player: &Player<'_>) -> StepSource {
        StepSource(player.this.address())
    }
}

/// When the step's time is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// Past the newest time played: the game plays it.
    First,
    /// At or before it: a re-simulation; the game drops it. `newest` is the
    /// newest time played (core_world `maximum_time`).
    Again { newest: SimTime },
}

/// A step the game would play but for its time: its own player's event,
/// the feet's positions read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub source: StepSource,
    pub foot: Foot,
    pub time: SimTime,
    pub pass: Pass,
}

impl Step {
    /// A step a patch plays itself (a ladder's rung: `source` the player's,
    /// `foot` a limb), made in the simulation's tick at `time`, the world
    /// core's newest played time `newest` (its `maximum_time`): played for
    /// the first time past it, by the game's rule (on_player_sound_event's
    /// unsigned compare, 0x2A6488).
    pub fn new(source: StepSource, foot: Foot, time: GameTime, newest: GameTime) -> Step {
        let pass = if time.0 > newest.0 { Pass::First } else { Pass::Again { newest: SimTime(newest.0) } };
        Step { source, foot, time: SimTime(time.0), pass }
    }

    /// The event at `player_sound.step_guard`; None for a rustle, another
    /// object's event or feet not read (the game's own rule decides those).
    pub fn at_guard(ctx: &Context<'_>) -> Option<Step> {
        use raw::site::player_sound_step_guard as site;
        // SAFETY: the context is this site's: the sound effect (ECX of the
        // handler, kept in EAX), the animation's callback parameters (the
        // handler's argument) and the effect's player's world core (tested
        // not 0 at 0x2A6483), all alive for the callback on the simulation's
        // thread.
        unsafe {
            let (effect, event, core) = (site::effect(ctx)?, site::event(ctx)?, site::core(ctx)?);
            let foot = Foot::parse(read(event.domain()))?;
            let player = effect.player()?;
            if read(event.object()) != player.address() || read(effect.feet()) == 0 {
                return None;
            }
            let time = read(event.time());
            let newest = read(core.maximum_time());
            let pass = if time > newest { Pass::First } else { Pass::Again { newest: SimTime(newest) } };
            Some(Step { source: StepSource(effect.address()), foot, time: SimTime(time), pass })
        }
    }
}


/// The step log's view (SKHID_STEP_LOG) of a body sound event as the guard
/// (`player_sound.step_guard`, 0x2A6485, before the time test) sees it,
/// whatever the guard then does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventLine {
    /// The event's domain: 0 and 1 a foot, 2..4 the rustles.
    pub domain: u8,
    pub time: u32,
    /// The core's `maximum_time`.
    pub newest: u32,
    /// The event's object is the effect's player.
    pub ours: bool,
    /// The effect's feet were read (+44h).
    pub feet: bool,
    /// The local player's.
    pub own: bool,
    /// The logic state's movement now.
    pub movement: Option<Movement>,
    /// The effect's address (the held item's +884h): two lines of one event
    /// with two addresses are two effects.
    pub effect: u32,
}

impl EventLine {
    /// `what` the guard let on, or what on_foot_step then does with a foot
    /// step in a state with no foot material
    /// (footsteps::on_foot_material).
    pub fn or_dropped(&self, what: &'static str) -> &'static str {
        let foot = Foot::parse(self.domain).is_some();
        if foot && self.ours && self.feet && self.movement.is_some_and(|m| !m.has_foot_material()) {
            "dropped (no foot material)"
        } else {
            what
        }
    }

    pub fn at_guard(ctx: &Context<'_>) -> Option<EventLine> {
        use raw::site::player_sound_step_guard as site;
        // SAFETY: the site's effect, event and core, alive for the call; the
        // player's world, game and network client alive for a match.
        unsafe {
            let (effect, event, core) = (site::effect(ctx)?, site::event(ctx)?, site::core(ctx)?);
            let player = effect.player()?;
            let local = player.game_world().and_then(|world| world.game()?.network_client()?.local_player());
            Some(EventLine {
                domain: read(event.domain()),
                time: read(event.time()),
                newest: read(core.maximum_time()),
                ours: read(event.object()) == player.address(),
                feet: read(effect.feet()) != 0,
                own: local == Some(player),
                movement: effect.logic().and_then(|logic| logic.state()).map(|state| Movement::parse(read(state.movement()))),
                effect: effect.address(),
            })
        }
    }
}

const MOVEMENT_CHANNELS: [&[u8]; 2] = [b"srp_movement_audio\0", b"srp_body_contacts\0"];

/// The three equally spaced knots on each unaltered 18-frame sprint pose.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SprintMarker {
    First,
    Second,
    Third,
}

impl SprintMarker {
    fn parse(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::First),
            1 => Some(Self::Second),
            2 => Some(Self::Third),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::Third,
            Self::Third => Self::First,
        }
    }
}

/// A player's current body in a match place. A replacement kit can reuse that place.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SprintActor {
    pub place: u8,
    body: StepSource,
}

/// # Safety
/// The player lives for this callback.
unsafe fn sprint_actor(player: raw::Player) -> SprintActor {
    // SAFETY: the place is a byte in this live player.
    SprintActor { place: unsafe { read(player.place()) }, body: StepSource(player.address()) }
}

/// The same owner and animated object as the native player_sound_events subscription.
pub struct MovementSubscription<'t> {
    _thread: &'t super::Thread,
    item: raw::StepItem,
    player: raw::Player,
}

impl<'t> MovementSubscription<'t> {
    pub fn listening(ctx: &'t Context<'_>) -> Option<Self> {
        use raw::site::sprint_audio_listen as site;
        // SAFETY: EDI owns the active effect and EBP is its player through this call.
        unsafe { Some(Self { item: site::item(ctx)?, player: site::player(ctx)?, _thread: ctx.thread() }) }
    }

    pub fn removing(ctx: &'t Context<'_>) -> Option<Self> {
        // SAFETY: deactivate reads this same item's player immediately after the site.
        let item = unsafe { raw::site::sprint_audio_remove::item(ctx)? };
        Some(Self { item, player: unsafe { item.player()? }, _thread: ctx.thread() })
    }

    pub fn listen(&self, callback: super::hook::CallbackEntry<super::OrigPlayerSoundEvent>) {
        let mut functor = raw::EventFunctorStorage::zeroed();
        let mut resource = raw::EventResourceStorage::zeroed();
        // SAFETY: the tagged member functor is copied during subscribe, as at
        // 0x295658. The receiver lives inside the subscribing item. Its
        // deactivate removes the subscription before the item can be freed.
        unsafe {
            let made = functor.handle();
            *made.manager() = raw::image::EVENT_MEMBER_FUNCTOR | 1;
            *made.buffer().function() = callback.entry() as usize as u32;
            *made.buffer().adjust() = 0;
            *made.buffer().object() = self.item.equipment().address();
            for channel in MOVEMENT_CHANNELS {
                raw::engine_subscribe_event_channel(Some(self.player.event_channels()), channel.as_ptr(),
                    Some(made), self.item.address() as usize as *const _, resource.handle().resource(),
                    self.player.address());
            }
        }
    }

    pub fn remove(&self) {
        // SAFETY: same channel and item key passed to subscribe, as on native deactivate.
        unsafe {
            for channel in MOVEMENT_CHANNELS {
                raw::engine_unsubscribe_event_channel(channel.as_ptr(), Some(self.player.event_channels()),
                    self.item.address() as usize as *const _);
            }
        }
    }

    pub fn actor(&self) -> SprintActor {
        // SAFETY: the subscription borrows its live player through the hook.
        unsafe { sprint_actor(self.player) }
    }
}

/// A real entry into the sprint logic state, on the player's simulation clock.
pub fn sprint_start(ctx: &Context<'_>) -> Option<(SprintActor, SimTime)> {
    // SAFETY: EAX is the sprinting player until initialize returns.
    let player = unsafe { raw::site::sprint_audio_begin::player(ctx)? };
    // SAFETY: both fields belong to this live player.
    unsafe { Some((sprint_actor(player), SimTime(read(player.time())))) }
}

/// The native rifle and pistol sets both select the AK left-strafe clip.
pub enum MovementCue {
    Sprint(SprintMarker),
    LeftStrafe,
    Audio(Foot),
    Body(Foot),
}

/// # Safety
/// The state belongs to the player being animated through this callback.
unsafe fn rifle_contacts(state: raw::PlayerLogicState) -> bool {
    // SAFETY: 0x336901..0x336912 follows this selector and clip set. Its six
    // managed handles live with the set; a registered name lives with its
    // handle. The first is the forward sprint for this weapon family.
    let path = unsafe {
        state.animation_selector().and_then(|s| s.clips()).and_then(|clips| clips.sprint_forward())
            .and_then(|clip| clip.name_entry()).and_then(|entry| super::ui::c_string(entry.name(), 160))
    };
    path.is_some_and(|p| {
        let path = p.to_bytes();
        path.strip_suffix(b".b-spline").unwrap_or(path).ends_with(b"/ak/player/stand/3rd_view/sprint/sprint")
    })
}

/// The held item receiving the movement audio channels for its player.
pub struct MovementEffect<'t> {
    effect: Option<raw::PlayerEquipmentSoundEffect>,
    thread: &'t super::Thread,
}

impl<'t> MovementEffect<'t> {
    /// # Safety
    /// The generated member entry is called with the live receiver bound by listen.
    pub(in crate::vostok) unsafe fn from_raw(thread: &'t super::Thread, effect: Option<raw::PlayerEquipmentSoundEffect>) -> Self {
        Self { effect, thread }
    }

    pub fn pulse(&self, event: &super::reload::AnimationEvent<'_>) -> Option<MovementPulse<'_>> {
        let effect = self.effect?;
        let params = event.parameters()?;
        // SAFETY: both objects live through this synchronous callback. The native
        // sound handler uses this player identity test. Ignore outgoing blends
        // after leaving sprint, even if an old clip still signals a marker.
        unsafe {
            let player = effect.player()?;
            if read(params.object()) != player.address() {
                return None;
            }
            let state = effect.logic()?.state()?;
            let cue = match (read(state.movement()), read(params.domain())) {
                (3, domain @ 0..=2) => MovementCue::Sprint(SprintMarker::parse(domain)?),
                (1..=4, 5) => MovementCue::Audio(Foot::Left),
                (1..=4, 6) => MovementCue::Audio(Foot::Right),
                (1..=4, 7) => MovementCue::Body(Foot::Left),
                (1..=4, 8) => MovementCue::Body(Foot::Right),
                // Unknown sets retain the original 0.26 frame (14).
                (2, 3) if rifle_contacts(state) => MovementCue::LeftStrafe,
                (2, 4) if !rifle_contacts(state) => MovementCue::LeftStrafe,
                _ => return None,
            };
            Some(MovementPulse { actor: sprint_actor(player), time: SimTime(read(params.time())),
                cue, thread: self.thread, effect })
        }
    }

}

pub struct MovementPulse<'t> {
    pub actor: SprintActor,
    pub time: SimTime,
    pub cue: MovementCue,
    pub thread: &'t super::Thread,
    effect: raw::PlayerEquipmentSoundEffect,
}

impl MovementPulse<'_> {
    pub fn contact(&self, foot: Foot) {
        let mut params = raw::AnimationCallbackParamsStorage::zeroed();
        // SAFETY: the native handler only reads these three fields. Give it
        // private parameters so other subscribers always see the original pulse.
        unsafe {
            let p = params.handle();
            *p.object() = self.actor.body.0;
            *p.time() = self.time.0;
            *p.domain() = foot.index() as u8;
            raw::engine_player_sound_event(Some(self.effect), Some(p));
        }
    }
}
